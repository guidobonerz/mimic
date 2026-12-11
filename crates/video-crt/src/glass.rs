//! The tube's front glass as a mirror (`Profile::glass`): the room in front
//! of the monitor shows faintly in the picture, most in its dark parts.
//!
//! The model, the same in the CPU path, `crt.wgsl` and the web's GLSL
//! shader (change all three together):
//!
//! - What the glass shows is a picture of the room, a [`Room`]: already
//!   mirrored, as a viewer in front of the tube sees it. Without anything
//!   else that is [`Room::builtin`] (a dim room with a window and a lamp);
//!   a frontend may put a live camera's picture there instead (the
//!   desktop's `--glass-camera`, the web's "Camera" box). The CPU path
//!   always shows the built-in room, so its output stays a function of the
//!   frame and the profile alone.
//! - The glass is slightly convex, so it shows the room like a weak convex
//!   mirror: with `c` the flat screen position (−1…1, before the picture's
//!   curvature) and `g = BULGE`, the room is read at
//!   `0.5 + 0.5 · c · (1 + g·|c|²) / (1 + 2g)` ([`mirror_uv`]): the whole
//!   room picture fits the glass, its middle a little enlarged. The
//!   picture's `curvature` does not bend the mirror image (the user's
//!   wish, 2026-12-11: the camera picture hardly distorted; the first
//!   version had `g = 0.25 + 2 · curvature`).
//!   Linear interpolation between the room's pixels, the rim repeated.
//! - Glass reflects more at a flat angle, which a curved face shows towards
//!   its rim: the reflection's share is `glass · (0.125 + 0.0625·|c|²)`
//!   ([`amount`]: an eighth of `glass` in the middle, a quarter in the
//!   corners; glass mirrors only a few per cent of the light, and the
//!   first, four times stronger version was far too strong for the user,
//!   2026-12-11).
//! - The reflection is added to the picture's light after the vignette,
//!   before the clamp and the gamma, and only where the picture is: it
//!   fades with the picture's soft edge and the dark corners a curved
//!   picture leaves stay dark (the user's wish, 2026-12-11: nothing of the
//!   camera at the rim of the tube).
//!
//! Sources: see `docs/sources.md` ("CRT stage: glass").

use std::sync::OnceLock;

/// How much the glass bulges as a mirror: hardly.
pub const BULGE: f32 = 0.04;

/// A picture of the room as the glass shows it: RGBA, row 0 at the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Where in the room picture (0…1, origin top left) the glass shows the
/// room at the flat screen position `c` (−1…1).
#[inline(always)]
pub fn mirror_uv(c: [f32; 2]) -> [f32; 2] {
    let g = BULGE;
    let f = (1.0 + g * (c[0] * c[0] + c[1] * c[1])) / (1.0 + 2.0 * g);
    [0.5 + 0.5 * c[0] * f, 0.5 + 0.5 * c[1] * f]
}

/// The reflection's share at `r2` = |c|² for a profile's `glass`.
#[inline(always)]
pub fn amount(glass: f32, r2: f32) -> f32 {
    glass * (0.125 + 0.0625 * r2)
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Room {
    /// Size of the built-in room picture.
    pub const BUILTIN_SIZE: (u32, u32) = (160, 120);

    /// The room shown without a camera: dim walls a little lighter towards
    /// the ceiling, a window with a cross bar up on the left (daylight,
    /// soft edges) and the glow of a lamp low on the right. Plain
    /// arithmetic, the same picture everywhere.
    pub fn builtin() -> &'static Room {
        static ROOM: OnceLock<Room> = OnceLock::new();
        ROOM.get_or_init(|| {
            let (w, h) = Self::BUILTIN_SIZE;
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32;
                    let v = (y as f32 + 0.5) / h as f32;
                    // walls
                    let wall = 0.03 + 0.05 * (1.0 - v);
                    let mut c = [wall, wall, wall * 1.1];
                    // window: 0.10…0.40 wide, 0.12…0.60 high, bars at its
                    // middle
                    let soft = 0.02;
                    let inside = smooth(0.10, 0.10 + soft, u)
                        * (1.0 - smooth(0.40 - soft, 0.40, u))
                        * smooth(0.12, 0.12 + soft, v)
                        * (1.0 - smooth(0.60 - soft, 0.60, v));
                    let bar_v = 1.0 - smooth(0.004, 0.012, (u - 0.25).abs());
                    let bar_h = 1.0 - smooth(0.004, 0.012, (v - 0.36).abs());
                    let pane = inside * (1.0 - 0.85 * bar_v.max(bar_h));
                    // the sky is brighter at the top of the window
                    let sky = 0.75 + 0.25 * (1.0 - smooth(0.12, 0.60, v));
                    c[0] += pane * sky * 0.86;
                    c[1] += pane * sky * 0.93;
                    c[2] += pane * sky;
                    // lamp: a warm round glow
                    let (du, dv) = ((u - 0.80) * 4.0 / 3.0, v - 0.72);
                    let lamp = 1.0 - smooth(0.0, 0.18, (du * du + dv * dv).sqrt());
                    c[0] += lamp * lamp * 0.50;
                    c[1] += lamp * lamp * 0.38;
                    c[2] += lamp * lamp * 0.20;
                    for ch in c {
                        rgba.push((ch.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
                    }
                    rgba.push(255);
                }
            }
            Room {
                width: w,
                height: h,
                rgba,
            }
        })
    }

    /// A camera's (or any) RGBA picture as the room: mirrored left to
    /// right, since a camera looking out of the screen sees the viewer's
    /// right hand on its left, a mirror shows it on the right. `None` when
    /// the size and the data do not fit.
    pub fn mirrored(width: u32, height: u32, rgba: &[u8]) -> Option<Room> {
        let row = width as usize * 4;
        if width == 0 || height == 0 || rgba.len() != row * height as usize {
            return None;
        }
        let mut out = Vec::with_capacity(rgba.len());
        for line in rgba.chunks_exact(row) {
            for px in line.as_chunks::<4>().0.iter().rev() {
                out.extend_from_slice(px);
            }
        }
        Some(Room {
            width,
            height,
            rgba: out,
        })
    }

    /// The room's light (0…255 per channel) at `uv` (0…1): linear between
    /// the pixels' centres, the rim repeated.
    #[inline(always)]
    pub fn sample(&self, uv: [f32; 2]) -> [f32; 3] {
        let (w, h) = (self.width as usize, self.height as usize);
        let fx = (uv[0] * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let fy = (uv[1] * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (fx as usize, fy as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let at = |x: usize, y: usize, ch: usize| f32::from(self.rgba[(y * w + x) * 4 + ch]);
        let mut out = [0f32; 3];
        for (ch, o) in out.iter_mut().enumerate() {
            let top = at(x0, y0, ch) * (1.0 - tx) + at(x1, y0, ch) * tx;
            let bottom = at(x0, y1, ch) * (1.0 - tx) + at(x1, y1, ch) * tx;
            *o = top * (1.0 - ty) + bottom * ty;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builtin_room_has_a_window_and_dark_walls() {
        let room = Room::builtin();
        assert_eq!((room.width, room.height), Room::BUILTIN_SIZE);
        assert_eq!(room.rgba.len(), 160 * 120 * 4);
        let window = room.sample([0.18, 0.25]);
        let wall = room.sample([0.6, 0.3]);
        let bar = room.sample([0.25, 0.25]);
        assert!(window[2] > 200.0, "{window:?}");
        assert!(wall[0] < 30.0, "{wall:?}");
        assert!(bar[1] < window[1] / 2.0, "the cross bar is dark: {bar:?}");
        assert!(room.sample([0.8, 0.72])[0] > 100.0, "the lamp");
    }

    #[test]
    fn the_mirror_shows_the_whole_room_and_enlarges_its_middle() {
        {
            assert_eq!(mirror_uv([0.0, 0.0]), [0.5, 0.5]);
            let corner = mirror_uv([1.0, 1.0]);
            assert!((corner[0] - 1.0).abs() < 1e-6 && (corner[1] - 1.0).abs() < 1e-6);
            let corner = mirror_uv([-1.0, -1.0]);
            assert!(corner[0].abs() < 1e-6 && corner[1].abs() < 1e-6);
            // half way out the room has moved a little less than half way
            let half = mirror_uv([0.5, 0.0])[0];
            assert!((0.72..0.75).contains(&half), "{half}");
        }
        assert_eq!(amount(0.4, 0.0), 0.05);
        assert_eq!(amount(0.4, 2.0), 0.1);
    }

    #[test]
    fn a_camera_picture_is_mirrored() {
        let rgba = [1, 2, 3, 255, 4, 5, 6, 255];
        let room = Room::mirrored(2, 1, &rgba).unwrap();
        assert_eq!(room.rgba, [4, 5, 6, 255, 1, 2, 3, 255]);
        assert!(Room::mirrored(2, 2, &rgba).is_none());
        assert!(Room::mirrored(0, 0, &[]).is_none());
    }
}
