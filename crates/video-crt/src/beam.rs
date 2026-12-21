//! Vector display on the GPU: the beam's segments of a frame
//! ([`mimic_core::VectorFrame`]) drawn as anti-aliased light at the
//! resolution of the window, with the phosphor's afterglow, a tube colour
//! ([`VectorColor`]) and the overlay in front of the screen. The desktop
//! draws vector machines (the Vectrex) with it instead of scaling the
//! machine's own 800 × 1000 picture, whose one-pixel lines break up when
//! the window shows fewer rows than the picture has.
//!
//! **Model** (the same as [`crate::phosphor`], which draws on the CPU):
//! the beam gives a segment the energy intensity × colour × cycles, spread
//! evenly along its path and over a Gaussian spot of `sigma` picture
//! pixels; the phosphor turns the energy a pixel gathers in a frame into
//! brightness with `1 − e^(−E/scale)`. With afterglow (decay time τ) a
//! segment drawn at time t of a frame of F seconds gives
//! `1 − e^(−(F−t)/τ)` of its energy as light in this frame and keeps the
//! rest as excitation, which gives `1 − e^(−F/τ)` of itself in each later
//! frame ([`BeamStage::prepare`]). Frames not shown let the excitation
//! decay unseen; an earlier frame number (a savestate, rewind) starts
//! without it. τ = 0: no afterglow.
//!
//! The spot's `sigma` and `scale` per [`Style`] are chosen so that a line
//! is as bright in its middle as in the machine's own picture
//! ([`mimic_core::vector::Raster`]); the spot is at least
//! [`MIN_SIGMA_PX`] window pixels wide (narrower lines alias), and where
//! it had to grow `scale` shrinks with it, so lines keep their brightness
//! in a small window.
//!
//! The shader is [`SHADER`]; the renderer that runs it with wgpu is
//! [`gpu::BeamRenderer`] (feature `gpu`). The stage is frontend state,
//! never machine state (golden rule 9).

use mimic_core::vector::{Style, VectorFrame};

use crate::profile::VectorColor;

/// WGSL source: `vs_full` with `fs_carry` and `fs_resolve`, `vs_line`
/// with `fs_line`.
pub const SHADER: &str = include_str!("shaders/beam.wgsl");

/// Floats per segment in the instance buffer: the ends (x0, y0, x1, y1 in
/// picture pixels), the light's energy (r, g, b, 0) and the kept
/// excitation's (r, g, b, 0).
pub const INSTANCE_FLOATS: usize = 12;

/// Size of the shader's `Params` uniform in bytes.
pub const PARAMS_SIZE: u64 = 48;

/// The narrowest spot in window pixels (standard deviation).
pub const MIN_SIGMA_PX: f32 = 0.55;

/// The afterglow settings the desktop offers: name and decay time in ms.
/// `short` is the Vectrex monitor profile's own phosphor.
pub const AFTERGLOW: [(&str, f32); 4] = [
    ("off", 0.0),
    ("short", 6.0),
    ("medium", 25.0),
    ("long", 60.0),
];

/// The decay time of an afterglow setting: a name of [`AFTERGLOW`] or a
/// number of milliseconds.
pub fn afterglow_ms(setting: &str) -> Option<f32> {
    let s = setting.trim().to_ascii_lowercase();
    if let Some((_, ms)) = AFTERGLOW
        .iter()
        .find(|(n, _)| *n == s || (s == "on" && *n == "short"))
    {
        return Some(*ms);
    }
    s.trim_end_matches("ms")
        .parse::<f32>()
        .ok()
        .filter(|ms| ms.is_finite() && (0.0..=10_000.0).contains(ms))
}

/// The position in [`AFTERGLOW`] nearest to a decay time.
pub fn afterglow_index(ms: f32) -> usize {
    AFTERGLOW
        .iter()
        .enumerate()
        .min_by(|a, b| {
            (a.1 .1 - ms)
                .abs()
                .partial_cmp(&(b.1 .1 - ms).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map_or(0, |(i, _)| i)
}

/// The spot (standard deviation in picture pixels) and the phosphor's
/// energy scale of a [`Style`].
///
/// The machine's raster puts a line's energy density ρ (per pixel of
/// length) into its centre pixel with a weight of 1.24 (fine: the core and
/// two faint neighbours) or 1.9 (soft) and reaches 1 − 1/e at 0.28 or
/// 0.15; a Gaussian spot of σ gives the centre ρ / (√(2π) σ). Equal
/// brightness: `scale = raster_scale / (√(2π) σ · weight)`.
pub fn spot(style: Style) -> (f32, f32) {
    let (sigma, weight, raster_scale) = match style {
        Style::Fine => (0.6, 1.24, 0.28),
        Style::Soft => (0.9, 1.9, 0.15),
    };
    let peak = 1.0 / ((2.0 * std::f32::consts::PI).sqrt() * sigma);
    (sigma, raster_scale * peak / weight)
}

/// One frame ready for the GPU.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BeamFrame {
    /// [`INSTANCE_FLOATS`] floats per segment.
    pub instances: Vec<f32>,
    /// The machine picture's size: the coordinate space of `instances`.
    pub ref_size: (f32, f32),
    pub style: Style,
    /// The share of the old excitation given off as light in this frame,
    /// and the share kept.
    pub carry_light: f32,
    pub carry_keep: f32,
}

impl BeamFrame {
    pub fn segments(&self) -> usize {
        self.instances.len() / INSTANCE_FLOATS
    }
}

/// The stage's memory between frames: which frame came last.
#[derive(Clone, Debug, Default)]
pub struct BeamStage {
    last: Option<u64>,
}

impl BeamStage {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forget the glow's history (the next frame starts without it).
    pub fn reset(&mut self) {
        self.last = None;
    }

    /// `frame` for the GPU, its coordinates in pixels of the machine's
    /// `picture` (its own raster's size), with afterglow `tau_ms` (0:
    /// none) and lines in `color`. `None`: the same frame again (a paused
    /// machine), nothing new to draw. A frame number before the last one
    /// starts without glow (`carry_*` 0).
    pub fn prepare(
        &mut self,
        frame: &VectorFrame<'_>,
        picture: (u32, u32),
        tau_ms: f32,
        color: VectorColor,
    ) -> Option<BeamFrame> {
        if self.last == Some(frame.frame) {
            return None;
        }
        let missed = match self.last {
            Some(l) if frame.frame > l => Some((frame.frame - l - 1).min(1000) as f32),
            _ => None,
        };
        self.last = Some(frame.frame);
        let hz = frame.cycle_hz.max(1) as f32;
        let f = frame.frame_cycles as f32 / hz;
        let tau = (tau_ms / 1000.0).max(1e-6);
        let keep = (-f / tau).exp();
        let (carry_light, carry_keep) = match missed {
            Some(m) => {
                let lost = (-m * f / tau).exp();
                (lost * (1.0 - keep), lost * keep)
            }
            None => (0.0, 0.0),
        };
        let unit = (frame.width as f32 / picture.0.max(1) as f32).max(1e-6);
        let mut instances = Vec::with_capacity(frame.segments.len() * INSTANCE_FLOATS);
        for s in frame.segments {
            if s.intensity == 0 || s.cycles == 0 {
                continue;
            }
            let c = color.map(s.color, frame.phosphor);
            let e = f32::from(s.intensity) / 255.0 * s.cycles as f32;
            let rgb = [c.r, c.g, c.b].map(|v| f32::from(v) / 255.0 * e);
            // Without afterglow everything is light at once (a segment
            // ending exactly at the frame's end too).
            let left = if tau_ms > 0.0 {
                (-(f - (s.mid() / hz).min(f)) / tau).exp()
            } else {
                0.0
            };
            instances.extend_from_slice(&[
                s.x0 as f32 / unit,
                s.y0 as f32 / unit,
                s.x1 as f32 / unit,
                s.y1 as f32 / unit,
                rgb[0] * (1.0 - left),
                rgb[1] * (1.0 - left),
                rgb[2] * (1.0 - left),
                0.0,
                rgb[0] * left,
                rgb[1] * left,
                rgb[2] * left,
                0.0,
            ]);
        }
        Some(BeamFrame {
            instances,
            ref_size: (picture.0 as f32, picture.1 as f32),
            style: frame.style,
            carry_light,
            carry_keep,
        })
    }
}

/// The `Params` uniform for drawing `frame` into a `target` of window
/// pixels (12 floats, [`PARAMS_SIZE`] bytes).
pub fn params(frame: &BeamFrame, target: (u32, u32), overlay: bool) -> [f32; 12] {
    let (sigma, scale) = spot(frame.style);
    let rows = frame.ref_size.1.max(1.0);
    let min = MIN_SIGMA_PX * rows / target.1.max(1) as f32;
    let wide = sigma.max(min);
    [
        frame.ref_size.0,
        frame.ref_size.1,
        target.0 as f32,
        target.1 as f32,
        wide,
        scale * sigma / wide,
        frame.carry_light,
        frame.carry_keep,
        crate::overlay::AMBIENT,
        if overlay { 1.0 } else { 0.0 },
        0.0,
        0.0,
    ]
}

/// [`params`] as the bytes to upload.
pub fn params_bytes(frame: &BeamFrame, target: (u32, u32), overlay: bool) -> Vec<u8> {
    params(frame, target, overlay)
        .iter()
        .flat_map(|f| f.to_le_bytes())
        .collect()
}

#[cfg(feature = "gpu")]
pub mod gpu;

#[cfg(test)]
mod tests {
    use super::*;
    use mimic_core::frame::Rgb8;
    use mimic_core::vector::Segment;

    const WHITE: Rgb8 = Rgb8 {
        r: 255,
        g: 255,
        b: 255,
    };

    fn seg(at: u32) -> Segment {
        Segment {
            x0: 0,
            y0: 40,
            x1: 400,
            y1: 40,
            intensity: 255,
            color: WHITE,
            cycles: 100,
            at,
        }
    }

    fn frame(segs: &[Segment], n: u64) -> VectorFrame<'_> {
        VectorFrame {
            width: 800,
            height: 1000,
            segments: segs,
            phosphor: WHITE,
            cycle_hz: 1_500_000,
            frame_cycles: 30_000,
            frame: n,
            style: Style::Fine,
        }
    }

    #[test]
    fn the_shader_validates() {
        let module = naga::front::wgsl::parse_str(SHADER).expect("WGSL parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("WGSL validates");
        let params = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Params"))
            .expect("Params");
        let naga::TypeInner::Struct { span, .. } = &params.1.inner else {
            panic!("Params is a struct");
        };
        assert_eq!(u64::from(*span), PARAMS_SIZE);
    }

    #[test]
    fn energy_splits_into_light_now_and_glow_later() {
        let mut st = BeamStage::new();
        let segs = [seg(0), seg(29_000)];
        let b = st
            .prepare(&frame(&segs, 1), (800, 1000), 25.0, VectorColor::Phosphor)
            .unwrap();
        assert_eq!(b.segments(), 2);
        assert_eq!(b.instances[2], 400.0, "picture pixels");
        let total = 100.0;
        for i in 0..2 {
            let s = &b.instances[i * INSTANCE_FLOATS..][..INSTANCE_FLOATS];
            assert!((s[4] + s[8] - total).abs() < 1e-3, "energy kept: {s:?}");
        }
        let (early, late) = (b.instances[8], b.instances[INSTANCE_FLOATS + 8]);
        assert!(late > early, "a late line glows more into the next frame");
        assert_eq!(
            (b.carry_light, b.carry_keep),
            (0.0, 0.0),
            "first frame: no glow"
        );
        let next = st
            .prepare(&frame(&[], 2), (800, 1000), 25.0, VectorColor::Phosphor)
            .unwrap();
        let keep = (-0.02f32 / 0.025).exp();
        assert!((next.carry_keep - keep).abs() < 1e-5);
        assert!((next.carry_light - (1.0 - keep)).abs() < 1e-5);
        assert!(st
            .prepare(&frame(&[], 2), (800, 1000), 25.0, VectorColor::Phosphor)
            .is_none());
        let back = st
            .prepare(&frame(&[], 1), (800, 1000), 25.0, VectorColor::Phosphor)
            .unwrap();
        assert_eq!(back.carry_keep, 0.0, "back in time: no glow");
    }

    #[test]
    fn without_afterglow_everything_is_light() {
        let mut st = BeamStage::new();
        let segs = [seg(29_999)];
        let b = st
            .prepare(&frame(&segs, 1), (800, 1000), 0.0, VectorColor::Phosphor)
            .unwrap();
        assert!((b.instances[4] - 100.0).abs() < 1e-3);
        assert_eq!(b.instances[8], 0.0);
        let n = st
            .prepare(&frame(&segs, 2), (800, 1000), 0.0, VectorColor::Phosphor)
            .unwrap();
        assert_eq!(n.carry_keep, 0.0);
    }

    #[test]
    fn the_tube_colour_tints_plain_lines() {
        let mut st = BeamStage::new();
        let segs = [seg(0)];
        let b = st
            .prepare(&frame(&segs, 1), (800, 1000), 0.0, VectorColor::Amber)
            .unwrap();
        let (r, g, bl) = (b.instances[4], b.instances[5], b.instances[6]);
        assert!(r > g && g > bl, "{r} {g} {bl}");
    }

    #[test]
    fn afterglow_settings() {
        assert_eq!(afterglow_ms("off"), Some(0.0));
        assert_eq!(afterglow_ms("on"), Some(6.0));
        assert_eq!(afterglow_ms("Long"), Some(60.0));
        assert_eq!(afterglow_ms("40ms"), Some(40.0));
        assert_eq!(afterglow_ms("bright"), None);
        assert_eq!(afterglow_index(25.0), 2);
        assert_eq!(afterglow_index(0.0), 0);
    }

    #[test]
    fn a_small_window_widens_the_spot_and_keeps_the_brightness() {
        let b = BeamFrame {
            ref_size: (800.0, 1000.0),
            ..Default::default()
        };
        let big = params(&b, (800, 1000), false);
        let small = params(&b, (400, 500), false);
        assert!(small[4] > big[4]);
        let peak = |p: [f32; 12]| 1.0 / (p[4] * p[5]);
        assert!((peak(big) - peak(small)).abs() / peak(big) < 1e-4);
    }
}
