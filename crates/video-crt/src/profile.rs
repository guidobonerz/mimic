//! Monitor profiles: which connection and how strong each CRT effect is.
//! Built-in presets; users override any field in TOML.
//!
//! ```toml
//! name = "my 1084s"
//! base = "1084s"        # start from a preset
//! scanlines = 0.6
//! mask = "aperture"     # none | shadow | aperture | slot
//! mask_strength = 0.3
//! curvature = 0.05
//! persistence = 0.4     # desktop and stateful renderers only
//! phosphor_ms = 6.0     # vector displays: the phosphor's decay time
//! vector_color = "amber" # vector displays: the lines' colour
//! glass = 0.3           # the front glass mirrors the room
//! ```

use mimic_core::frame::Rgb8;
use serde::Deserialize;

/// The connection a profile models (see [`crate::signal`]). PAL or NTSC
/// decoding follows the frame's video standard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Signal {
    /// Clean RGB: no signal stage.
    #[default]
    Rgb,
    #[serde(alias = "composite-pal", alias = "composite-ntsc")]
    Composite,
    SVideo,
    /// Luma only, coloured by `tint`.
    Monochrome,
}

/// The phosphor arrangement of the tube (see [`crate::cpu`] for the model).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mask {
    /// No mask: monochrome tubes, sharp output.
    #[default]
    None,
    /// Shadow mask (delta-gun dot triads): rows of R, G, B dots, every
    /// second row shifted by half a triad.
    Shadow,
    /// Aperture grille (Trinitron): continuous vertical R, G, B stripes.
    Aperture,
    /// Slot mask (in-line guns): vertical stripes cut into slots, the
    /// slots of neighbouring triads staggered by half a slot.
    Slot,
}

impl Mask {
    /// The shader's code for the mask kind (`Params.mask_kind`).
    pub fn code(self) -> f32 {
        match self {
            Mask::None => 0.0,
            Mask::Shadow => 1.0,
            Mask::Aperture => 2.0,
            Mask::Slot => 3.0,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Mask::None => "none",
            Mask::Shadow => "shadow",
            Mask::Aperture => "aperture",
            Mask::Slot => "slot",
        }
    }
}

/// The colour a vector display's lines glow in (`Profile::vector_color`):
/// the machine's own phosphor, or a tube of another colour. Lines the
/// machine colours itself (seen through the Vectrex 3D Imager's wheel)
/// keep their colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VectorColor {
    #[default]
    Phosphor,
    White,
    Yellow,
    Amber,
    Turquoise,
    LightBlue,
    LightGreen,
}

impl VectorColor {
    /// Every colour in the order of the desktop's switch.
    pub const ALL: [Self; 7] = [
        Self::Phosphor,
        Self::White,
        Self::Yellow,
        Self::Amber,
        Self::Turquoise,
        Self::LightBlue,
        Self::LightGreen,
    ];

    /// The name in profiles and on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Phosphor => "phosphor",
            Self::White => "white",
            Self::Yellow => "yellow",
            Self::Amber => "amber",
            Self::Turquoise => "turquoise",
            Self::LightBlue => "light-blue",
            Self::LightGreen => "light-green",
        }
    }

    /// The colour of that name (`lightblue` and `light_blue` too).
    pub fn parse(name: &str) -> Option<Self> {
        let want: String = name
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|c| c.name().replace('-', "") == want)
    }

    /// The tube's colour at full brightness; `None` for the machine's own.
    pub fn rgb(self) -> Option<Rgb8> {
        let (r, g, b) = match self {
            Self::Phosphor => return None,
            Self::White => (255, 255, 255),
            Self::Yellow => (255, 236, 64),
            Self::Amber => (255, 168, 0),
            Self::Turquoise => (48, 224, 200),
            Self::LightBlue => (110, 180, 255),
            Self::LightGreen => (110, 255, 110),
        };
        Some(Rgb8 { r, g, b })
    }

    /// The colour a segment of colour `seen` glows in on a machine whose
    /// phosphor is `phosphor`: this tube's colour for the machine's plain
    /// lines, `seen` for lines the machine coloured itself.
    pub fn map(self, seen: Rgb8, phosphor: Rgb8) -> Rgb8 {
        match self.rgb() {
            Some(c) if seen == phosphor => c,
            _ => seen,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub signal: Signal,
    /// Correct the pixel aspect ratio from the signal timing.
    pub aspect: bool,
    /// Scanline darkness 0.0 (none) – 1.0 (black gaps); dark pixels get
    /// thinner beams than bright ones.
    pub scanlines: f32,
    /// Display gamma applied on output (1.0 = unchanged).
    pub gamma: f32,
    /// Tint for monochrome monitors (linear RGB multipliers).
    pub tint: [f32; 3],
    /// Luma bandwidth in MHz (0 = unlimited).
    pub luma_bandwidth: f32,
    /// Chroma bandwidth in MHz.
    pub chroma_bandwidth: f32,
    /// PAL decoders average chroma with the previous line.
    pub delay_line: bool,
    /// Colour knob: chroma gain after decoding.
    pub saturation: f32,
    /// Phosphor mask of the tube.
    pub mask: Mask,
    /// How dark the mask makes the other phosphors' places, 0.0 – 1.0.
    pub mask_strength: f32,
    /// Output pixels per phosphor triad (any value ≥ 1, e.g. 3.0).
    pub mask_pitch: f32,
    /// Halation 0.0 – 1.0: bright areas glow into their neighbours and
    /// into the gaps between scanlines.
    pub bloom: f32,
    /// Glow 0.0 – 1.0: the same blur as `bloom`, added linearly (twice the
    /// blur at 1.0), so thin
    /// bright lines glow too (a phosphor screen's glow; `bloom` alone
    /// lights only bright areas).
    pub glow: f32,
    /// Barrel distortion of the picture 0.0 – 0.25 (curved glass).
    pub curvature: f32,
    /// Darkening towards the corners 0.0 – 1.0.
    pub vignette: f32,
    /// Phosphor decay 0.0 – 1.0: the fraction of the previous output kept
    /// per frame (a slow phosphor leaves trails). Only stateful renderers
    /// ([`crate::Crt`], the desktop) keep a frame history;
    /// [`crate::render`] ignores it.
    pub persistence: f32,
    /// Vector displays (the Vectrex): the phosphor's decay time constant
    /// in milliseconds; above 0 the stateful vector stage
    /// ([`crate::phosphor`]) draws the machine's beam segments with each
    /// one's afterglow from the moment it was drawn. 0 = the machine's
    /// own picture.
    pub phosphor_ms: f32,
    /// Vector displays: the colour the lines glow in ([`VectorColor`];
    /// `phosphor`, the machine's own, by default).
    pub vector_color: VectorColor,
    /// The front glass as a mirror 0.0 (none) – 1.0: how much of the room
    /// in front of the tube shows in the picture ([`crate::glass`]): the
    /// built-in room, or a frontend's live camera.
    pub glass: f32,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "raw".into(),
            signal: Signal::Rgb,
            aspect: false,
            scanlines: 0.0,
            gamma: 1.0,
            tint: [1.0; 3],
            luma_bandwidth: 0.0,
            chroma_bandwidth: 1.3,
            delay_line: true,
            saturation: 1.0,
            mask: Mask::None,
            mask_strength: 0.0,
            mask_pitch: 3.0,
            bloom: 0.0,
            glow: 0.0,
            curvature: 0.0,
            vignette: 0.0,
            persistence: 0.0,
            phosphor_ms: 0.0,
            vector_color: VectorColor::Phosphor,
            glass: 0.0,
        }
    }
}

impl Profile {
    pub fn preset(name: &str) -> Option<Self> {
        let base = Self {
            name: name.into(),
            ..Self::default()
        };
        Some(match name {
            // Sharp pixels, no correction: what regression tests compare.
            "raw" => base,
            // For weak hardware and WASM: aspect and light scanlines only.
            "lite" => Self {
                aspect: true,
                scanlines: 0.25,
                ..base
            },
            // Commodore 1702 (JVC tube, in-line guns): slot mask, a fairly
            // flat face.
            "1702" => Self {
                signal: Signal::SVideo,
                aspect: true,
                scanlines: 0.35,
                gamma: 1.1,
                mask: Mask::Slot,
                mask_strength: 0.25,
                bloom: 0.15,
                curvature: 0.04,
                vignette: 0.15,
                ..base
            },
            // Commodore 1084S (Philips tube): fine dot mask.
            "1084s" => Self {
                signal: Signal::SVideo,
                aspect: true,
                scanlines: 0.45,
                gamma: 1.1,
                mask: Mask::Shadow,
                mask_strength: 0.25,
                bloom: 0.15,
                curvature: 0.04,
                vignette: 0.15,
                ..base
            },
            // RGB input of the 1084S (C128 VDC, Amiga).
            "1084s-rgb" => Self {
                aspect: true,
                scanlines: 0.45,
                gamma: 1.1,
                mask: Mask::Shadow,
                mask_strength: 0.25,
                bloom: 0.12,
                curvature: 0.04,
                vignette: 0.15,
                ..base
            },
            // A TV on composite (or RF); PAL or NTSC decoding follows the
            // frame. "tv" is the Atari 8-bit default. Coarser dot mask,
            // more curvature and glow than a monitor.
            "pal-tv" | "ntsc-tv" | "tv" => Self {
                signal: Signal::Composite,
                aspect: true,
                scanlines: 0.25,
                gamma: 1.15,
                luma_bandwidth: 4.2,
                mask: Mask::Shadow,
                mask_strength: 0.3,
                mask_pitch: 3.5,
                bloom: 0.25,
                curvature: 0.08,
                vignette: 0.25,
                ..base
            },
            // PET built-in monitors: white phosphor (2001), green (later,
            // a long-persistence P39-like phosphor).
            "pet-white" => Self {
                signal: Signal::Monochrome,
                aspect: true,
                scanlines: 0.3,
                tint: [0.85, 0.92, 1.0],
                bloom: 0.15,
                curvature: 0.06,
                vignette: 0.2,
                persistence: 0.1,
                ..base
            },
            "pet-green" => Self {
                signal: Signal::Monochrome,
                aspect: true,
                scanlines: 0.3,
                tint: [0.26, 1.0, 0.0],
                bloom: 0.2,
                curvature: 0.06,
                vignette: 0.2,
                persistence: 0.5,
                ..base
            },
            // Amstrad CTM644 colour monitor (RGB, the CPC's default): a
            // coarse stripe-like mask.
            "ctm644" => Self {
                aspect: true,
                scanlines: 0.4,
                gamma: 1.1,
                mask: Mask::Aperture,
                mask_strength: 0.25,
                bloom: 0.15,
                curvature: 0.05,
                vignette: 0.15,
                ..base
            },
            // Amstrad GT64/GT65 green monitor: the luminance of the RGB
            // picture on long-persistence green phosphor.
            "gt65" => Self {
                signal: Signal::Monochrome,
                aspect: true,
                scanlines: 0.3,
                tint: [0.2, 1.0, 0.25],
                bloom: 0.15,
                curvature: 0.05,
                vignette: 0.15,
                persistence: 0.45,
                ..base
            },
            // The Logophor 16's monitor (a fictional machine, SPEC.md 8.1):
            // an RGB tube with clearly drawn lines and a little glow.
            "logophor" => Self {
                scanlines: 0.55,
                gamma: 1.05,
                mask: Mask::Aperture,
                mask_strength: 0.12,
                bloom: 0.12,
                curvature: 0.02,
                vignette: 0.12,
                ..base
            },
            // The same monitor switched to its green phosphor tube (VMODE
            // bit 13, Panorama's oscilloscope theme): bright lines glow
            // and fade slowly, the raster barely shows.
            "logophor-scope" => Self {
                signal: Signal::Monochrome,
                scanlines: 0.1,
                tint: [0.25, 1.0, 0.35],
                bloom: 0.5,
                glow: 0.8,
                curvature: 0.03,
                vignette: 0.2,
                persistence: 0.5,
                ..base
            },
            // The compact Macintosh's built-in 9" white monitor (square
            // pixels, a sharp picture).
            "mac" => Self {
                signal: Signal::Monochrome,
                scanlines: 0.15,
                tint: [0.92, 0.95, 1.0],
                bloom: 0.05,
                curvature: 0.03,
                vignette: 0.1,
                ..base
            },
            // The Vectrex's own tube: a vector display with a white
            // phosphor, glowing lines, a slightly curved face; the decay
            // time is a look, not a measurement (no data on the tube's
            // phosphor found).
            "vectrex" => Self {
                glow: 0.35,
                curvature: 0.02,
                vignette: 0.15,
                phosphor_ms: 6.0,
                ..base
            },
            _ => return None,
        })
    }

    pub const PRESETS: [&'static str; 16] = [
        "raw",
        "lite",
        "1702",
        "1084s",
        "1084s-rgb",
        "tv",
        "pal-tv",
        "ntsc-tv",
        "pet-white",
        "pet-green",
        "ctm644",
        "gt65",
        "mac",
        "logophor",
        "logophor-scope",
        "vectrex",
    ];

    /// Parse a TOML profile; `base = "<preset>"` starts from a preset.
    /// The whole profile as TOML (every field, so it loads without `base`);
    /// what the profile editor saves.
    pub fn to_toml(&self) -> String {
        toml::to_string(&Serialized::from(self)).unwrap_or_default()
    }

    pub fn from_toml(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct WithBase {
            base: Option<String>,
        }
        let table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
        let base: WithBase = table
            .clone()
            .try_into()
            .map_err(|e: toml::de::Error| e.to_string())?;
        let mut merged = match &base.base {
            Some(b) => {
                let p = Self::preset(b).ok_or_else(|| format!("unknown base profile '{b}'"))?;
                toml::Table::try_from(Serialized::from(&p)).map_err(|e| e.to_string())?
            }
            None => toml::Table::new(),
        };
        for (k, v) in table {
            if k != "base" {
                merged.insert(k, v);
            }
        }
        merged
            .try_into()
            .map_err(|e: toml::de::Error| e.to_string())
    }

    /// The monitor a machine shipped with (desktop default).
    pub fn default_for(machine: &str) -> Self {
        let name = match machine {
            "c64" | "ultimate64" | "c128" | "vic20" | "c16" | "plus4" => "1702",
            "pet" => "pet-green",
            "atari8" | "atari2600" | "zx81" | "spectrum" | "apple2" | "msx" => "tv",
            "cpc" => "ctm644",
            // The SNES has an RGB output (a composite TV shows colour
            // fringes on its hard edges: `--crt tv`).
            "amiga" | "snes" | "archimedes" | "bbc" => "1084s-rgb",
            "mac" => "mac",
            "vectrex" => "vectrex",
            "logophor16" => "logophor",
            // Digital video (HDMI/VGA) on a flat panel: the 576p pixel
            // aspect, light scanlines as its PALEMU option.
            "mega65" => "lite",
            _ => "raw",
        };
        Self::preset(name).unwrap_or_default()
    }

    /// A monitor that follows the machine's switch between its tubes: the
    /// profile to take for a frame of `output`, when it is not this one.
    /// Only the Logophor 16's pair does (its RGB tube and its green
    /// phosphor tube, chosen by the program); every other profile stays.
    pub fn for_output(&self, output: mimic_core::frame::OutputType) -> Option<Self> {
        use mimic_core::frame::OutputType;
        let want = match (self.name.as_str(), output) {
            ("logophor", OutputType::Monochrome) => "logophor-scope",
            ("logophor-scope", o) if o != OutputType::Monochrome => "logophor",
            _ => return None,
        };
        Self::preset(want)
    }
}

/// Serializable mirror of [`Profile`] for merging TOML over presets.
#[derive(serde::Serialize)]
struct Serialized<'a> {
    name: &'a str,
    signal: &'static str,
    aspect: bool,
    scanlines: f32,
    gamma: f32,
    tint: [f32; 3],
    luma_bandwidth: f32,
    chroma_bandwidth: f32,
    delay_line: bool,
    saturation: f32,
    mask: &'static str,
    mask_strength: f32,
    mask_pitch: f32,
    bloom: f32,
    glow: f32,
    curvature: f32,
    vignette: f32,
    persistence: f32,
    phosphor_ms: f32,
    vector_color: &'static str,
    glass: f32,
}

impl<'a> From<&'a Profile> for Serialized<'a> {
    fn from(p: &'a Profile) -> Self {
        Self {
            name: &p.name,
            signal: match p.signal {
                Signal::Rgb => "rgb",
                Signal::Composite => "composite",
                Signal::SVideo => "s-video",
                Signal::Monochrome => "monochrome",
            },
            aspect: p.aspect,
            scanlines: p.scanlines,
            gamma: p.gamma,
            tint: p.tint,
            luma_bandwidth: p.luma_bandwidth,
            chroma_bandwidth: p.chroma_bandwidth,
            delay_line: p.delay_line,
            saturation: p.saturation,
            mask: p.mask.name(),
            mask_strength: p.mask_strength,
            mask_pitch: p.mask_pitch,
            bloom: p.bloom,
            glow: p.glow,
            curvature: p.curvature,
            vignette: p.vignette,
            persistence: p.persistence,
            phosphor_ms: p.phosphor_ms,
            vector_color: p.vector_color.name(),
            glass: p.glass,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logophor_monitor_follows_its_tube_switch() {
        use mimic_core::frame::OutputType;
        let rgb = Profile::default_for("logophor16");
        assert_eq!(rgb.name, "logophor");
        assert!(rgb.for_output(OutputType::Rgb).is_none());
        let scope = rgb.for_output(OutputType::Monochrome).unwrap();
        assert_eq!(scope.name, "logophor-scope");
        assert!(scope.bloom > rgb.bloom && scope.persistence > 0.0);
        assert!(scope.for_output(OutputType::Monochrome).is_none());
        assert_eq!(scope.for_output(OutputType::Rgb).unwrap().name, "logophor");
        // other monitors stay what the user chose
        assert!(Profile::preset("1084s")
            .unwrap()
            .for_output(OutputType::Monochrome)
            .is_none());
    }

    #[test]
    fn presets_exist_and_differ() {
        for name in Profile::PRESETS {
            assert_eq!(Profile::preset(name).unwrap().name, name);
        }
        assert!(Profile::preset("nope").is_none());
        assert_eq!(Profile::default_for("c64").name, "1702");
    }

    #[test]
    fn toml_overrides_a_preset() {
        let p = Profile::from_toml("name = \"mine\"\nbase = \"1084s\"\nscanlines = 0.9\n").unwrap();
        assert_eq!(p.name, "mine");
        assert_eq!(p.scanlines, 0.9);
        assert!(p.aspect, "inherited from 1084s");
        assert!(Profile::from_toml("scanline = 1").is_err(), "typo");
        assert!(Profile::from_toml("base = \"x\"").is_err());
        let p = Profile::from_toml(
            "signal = \"composite-ntsc\"
delay_line = false",
        )
        .unwrap();
        assert_eq!(p.signal, Signal::Composite, "old names still parse");
        assert!(!p.delay_line);
    }

    #[test]
    fn crt_fields_parse_and_inherit() {
        let p = Profile::from_toml(
            "base = \"1702\"
mask = \"aperture\"
bloom = 0.5
",
        )
        .unwrap();
        assert_eq!(p.mask, Mask::Aperture);
        assert_eq!(p.bloom, 0.5);
        assert_eq!(p.curvature, 0.04, "inherited");
        // Old profiles without the CRT fields still load, effect-free.
        let p = Profile::from_toml(
            "scanlines = 0.5
",
        )
        .unwrap();
        assert_eq!((p.mask, p.bloom, p.persistence), (Mask::None, 0.0, 0.0));
        assert_eq!(p.glass, 0.0);
        let p = Profile::from_toml("base = \"1702\"\nglass = 0.3\n").unwrap();
        assert_eq!((p.glass, p.mask), (0.3, Mask::Slot));
        assert_eq!(Profile::from_toml(&p.to_toml()).unwrap(), p);
        assert!(Profile::from_toml("mask = \"triad\"").is_err());
        // Every preset survives the TOML round trip through `base`.
        for name in Profile::PRESETS {
            let p = Profile::from_toml(&format!("base = \"{name}\"")).unwrap();
            assert_eq!(p, Profile::preset(name).unwrap(), "{name}");
        }
    }

    #[test]
    fn raw_and_lite_are_effect_free() {
        for name in ["raw", "lite"] {
            let p = Profile::preset(name).unwrap();
            assert_eq!(p.mask, Mask::None, "{name}");
            assert_eq!(
                (p.bloom, p.curvature, p.vignette, p.persistence, p.glass),
                (0.0, 0.0, 0.0, 0.0, 0.0),
                "{name}"
            );
        }
    }
}
