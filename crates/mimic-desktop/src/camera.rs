//! A live camera for the monitor's front glass (`--glass-camera N`): what
//! the camera sees becomes the room the glass mirrors
//! (`video_crt::glass::Room`), in place of the built-in room. A host
//! effect only: the pictures go to the renderer, never to the machine,
//! and nothing is stored or sent anywhere.
//!
//! A thread of its own opens the camera (the capture handle stays on that
//! thread), asks for an uncompressed format near 640 × 480 (YUYV, NV12,
//! grey or raw RGB; a camera that offers only MJPEG is not used: no JPEG
//! decoder is linked) and keeps the newest picture, reduced to at most
//! [`MAX_WIDTH`] pixels a line and mirrored, for the render thread to
//! pick up. Any error is printed once and ends the thread; the glass then
//! keeps the built-in room.
//!
//! Without the cargo feature `camera` (on by default) [`Camera::start`]
//! only says so.
//!
//! Sources: `docs/sources.md` ("CRT stage: glass").

// Without the camera library only the tests use the conversion.
#![cfg_attr(not(feature = "camera"), allow(dead_code))]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use video_crt::glass::Room;

/// The room picture's width at most: a mirror image in glass is soft, and
/// the shader interpolates.
pub const MAX_WIDTH: u32 = 320;

/// Handle of the camera thread; dropping it stops the camera.
pub struct Camera {
    latest: Arc<Mutex<Option<Room>>>,
    stop: Arc<AtomicBool>,
}

impl Camera {
    /// The newest picture since the last call, if there is one.
    pub fn take(&self) -> Option<Room> {
        self.latest.lock().ok()?.take()
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        // The thread ends after its next picture; it is not waited for.
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// An uncompressed camera picture's layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Y0 U Y1 V per two pixels.
    Yuyv,
    /// A plane of Y, then a half-size plane of U V pairs.
    Nv12,
    Gray,
    Rgb,
    Bgr,
}

/// Y′CbCr (BT.601, video range 16…235 / 16…240) to RGB.
fn yuv(y: u8, u: u8, v: u8) -> [u8; 3] {
    let c = (f32::from(y) - 16.0) * 1.164;
    let (d, e) = (f32::from(u) - 128.0, f32::from(v) - 128.0);
    [
        (c + 1.596 * e).clamp(0.0, 255.0) as u8,
        (c - 0.392 * d - 0.813 * e).clamp(0.0, 255.0) as u8,
        (c + 2.017 * d).clamp(0.0, 255.0) as u8,
    ]
}

/// A camera picture of `width` × `height` as the room: every n-th pixel
/// (so that at most [`MAX_WIDTH`] remain a line), mirrored left to right.
/// `None` when the data is too short for the layout.
pub fn room_from(layout: Layout, width: u32, height: u32, data: &[u8]) -> Option<Room> {
    let (w, h) = (width as usize, height as usize);
    let need = match layout {
        Layout::Yuyv => w * h * 2,
        Layout::Nv12 => w * h + (w * h) / 2,
        Layout::Gray => w * h,
        Layout::Rgb | Layout::Bgr => w * h * 3,
    };
    if w < 2 || h < 2 || data.len() < need {
        return None;
    }
    let step = w.div_ceil(MAX_WIDTH as usize).max(1);
    let (ow, oh) = (w / step, h / step);
    let mut rgba = Vec::with_capacity(ow * oh * 4);
    for oy in 0..oh {
        let y = oy * step;
        // right to left: the mirror
        for ox in (0..ow).rev() {
            let x = ox * step;
            let [r, g, b] = match layout {
                Layout::Yuyv => {
                    let pair = (y * w + (x & !1)) * 2;
                    yuv(data[(y * w + x) * 2], data[pair + 1], data[pair + 3])
                }
                Layout::Nv12 => {
                    let uv = w * h + (y / 2) * w + (x & !1);
                    yuv(data[y * w + x], data[uv], data[uv + 1])
                }
                Layout::Gray => [data[y * w + x]; 3],
                Layout::Rgb => {
                    let i = (y * w + x) * 3;
                    [data[i], data[i + 1], data[i + 2]]
                }
                Layout::Bgr => {
                    let i = (y * w + x) * 3;
                    [data[i + 2], data[i + 1], data[i]]
                }
            };
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    Some(Room {
        width: ow as u32,
        height: oh as u32,
        rgba,
    })
}

#[cfg(feature = "camera")]
mod capture {
    use super::*;
    use nokhwa::utils::{
        CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType,
    };

    const RAW: [FrameFormat; 5] = [
        FrameFormat::YUYV,
        FrameFormat::NV12,
        FrameFormat::RAWRGB,
        FrameFormat::RAWBGR,
        FrameFormat::GRAY,
    ];

    /// How well a format suits the glass: uncompressed, a usable rate,
    /// near 640 × 480 (smaller is better; the lowest wins).
    fn badness(f: &CameraFormat) -> u64 {
        let slow = u64::from(f.frame_rate() < 15);
        let far = u64::from(f.width().abs_diff(640)) + u64::from(f.height().abs_diff(480));
        let rate = u64::from(f.frame_rate().abs_diff(30));
        slow << 40 | far << 8 | rate.min(255)
    }

    fn open(index: u32) -> Result<nokhwa::Camera, String> {
        // Any uncompressed format to get the camera, then the best of the
        // formats it lists (the library's own choice by closeness takes
        // odd rates).
        let request = RequestedFormat::with_formats(RequestedFormatType::None, &RAW);
        let mut camera =
            nokhwa::Camera::new(CameraIndex::Index(index), request).map_err(|e| e.to_string())?;
        let formats = camera.compatible_camera_formats().unwrap_or_default();
        if std::env::var_os("MIMIC_CAMERA_FORMATS").is_some() {
            for f in &formats {
                eprintln!("glass camera {index}: offers {f}");
            }
        }
        let best = formats
            .iter()
            .filter(|f| RAW.contains(&f.format()))
            .min_by_key(|f| badness(f));
        if let Some(best) = best {
            if *best != camera.camera_format() {
                // nokhwa marks this deprecated in favour of a request that
                // is matched against the formats again; the exact format
                // chosen above is what is wanted here.
                #[allow(deprecated)]
                let set = camera.set_camera_format(*best);
                set.map_err(|e| format!("{best}: {e}"))?;
            }
        }
        Ok(camera)
    }

    pub fn run(index: u32, latest: &Mutex<Option<Room>>, stop: &AtomicBool) -> Result<(), String> {
        let mut camera = open(index)?;
        camera.open_stream().map_err(|e| e.to_string())?;
        eprintln!(
            "glass camera {index}: {} ({})",
            camera.info().human_name(),
            camera.camera_format()
        );
        while !stop.load(Ordering::Relaxed) {
            let frame = camera.frame().map_err(|e| e.to_string())?;
            let layout = match frame.source_frame_format() {
                FrameFormat::YUYV => Layout::Yuyv,
                FrameFormat::NV12 => Layout::Nv12,
                FrameFormat::GRAY => Layout::Gray,
                FrameFormat::RAWRGB => Layout::Rgb,
                FrameFormat::RAWBGR => Layout::Bgr,
                FrameFormat::MJPEG => return Err("only MJPEG pictures, which are not read".into()),
            };
            let size = frame.resolution();
            if let Some(room) = room_from(layout, size.width(), size.height(), frame.buffer()) {
                if let Ok(mut slot) = latest.lock() {
                    *slot = Some(room);
                }
            }
        }
        let _ = camera.stop_stream();
        Ok(())
    }
}

impl Camera {
    /// Start camera number `index` (0 = the system's first). The pictures
    /// arrive later, or never when the camera cannot be opened (printed).
    pub fn start(index: u32) -> Result<Camera, String> {
        #[cfg(feature = "camera")]
        {
            let camera = Camera {
                latest: Arc::default(),
                stop: Arc::default(),
            };
            let (latest, stop) = (camera.latest.clone(), camera.stop.clone());
            std::thread::Builder::new()
                .name("glass camera".into())
                .spawn(move || {
                    if let Err(e) = capture::run(index, &latest, &stop) {
                        eprintln!("glass camera {index}: {e}; the glass shows the built-in room");
                    }
                })
                .map_err(|e| format!("camera thread: {e}"))?;
            Ok(camera)
        }
        #[cfg(not(feature = "camera"))]
        {
            let _ = index;
            Err("--glass-camera: this build has no camera support (cargo feature `camera`)".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yuv_video_range_maps_to_full_rgb() {
        assert_eq!(yuv(16, 128, 128), [0, 0, 0]);
        assert_eq!(yuv(235, 128, 128), [254, 254, 254]);
        let red = yuv(81, 90, 240);
        assert!(red[0] > 240 && red[1] < 20 && red[2] < 20, "{red:?}");
    }

    #[test]
    fn a_yuyv_picture_becomes_a_mirrored_room() {
        // 4 × 2: a dark left half, a bright right half
        let line = [16, 128, 16, 128, 235, 128, 235, 128];
        let data = [line, line].concat();
        let room = room_from(Layout::Yuyv, 4, 2, &data).unwrap();
        assert_eq!((room.width, room.height), (4, 2));
        assert_eq!(&room.rgba[..4], &[254, 254, 254, 255], "bright is left");
        assert_eq!(&room.rgba[12..16], &[0, 0, 0, 255]);
        assert!(room_from(Layout::Yuyv, 4, 2, &data[..15]).is_none());
    }

    #[test]
    fn large_pictures_are_reduced() {
        let data = vec![128u8; 1280 * 720 * 3 / 2];
        let room = room_from(Layout::Nv12, 1280, 720, &data).unwrap();
        assert_eq!((room.width, room.height), (320, 180));
        let rgb = vec![7u8; 640 * 480 * 3];
        let room = room_from(Layout::Bgr, 640, 480, &rgb).unwrap();
        assert_eq!((room.width, room.height), (320, 240));
        assert_eq!(&room.rgba[..4], &[7, 7, 7, 255]);
    }
}
