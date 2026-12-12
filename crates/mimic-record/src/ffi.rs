//! The mimicrec library (`shim/mimicrec.c`: FFmpeg's muxers, libx264 and
//! the AAC encoder behind five C functions), loaded at run time or, with
//! the `static` feature, linked into the program (`build.rs`).
//!
//! The only file of the workspace's frontends with `unsafe` code besides
//! the OpenCBM layer: loading the library and calling into it. Every call
//! is wrapped so that the rest of the crate cannot pass a bad pointer or a
//! short buffer:
//!
//! - `mimicrec_open` gets a NUL-terminated copy of the path and an error
//!   buffer with its length; it returns NULL or an object that stays valid
//!   until `mimicrec_close`.
//! - `mimicrec_video` reads `stride * height` bytes: [`Encoder::video`]
//!   checks the slice against the size given at open.
//! - `mimicrec_audio` reads `frames * channels` samples: computed from the
//!   slice's length.
//! - `mimicrec_close` frees the object; [`Encoder`] calls it exactly once
//!   (in `close` or on drop) and forgets the pointer.
//!
//! The object has no thread affinity and is only reached through `&mut`,
//! so an [`Encoder`] may move to another thread (`Send`), not be shared.
//!
//! The library contains FFmpeg and x264 (GPL); it is built by
//! `tools/build-mimicrec.sh` and never committed. Calling convention: the
//! C default (`extern "C"`).
#![allow(unsafe_code)]

use std::ffi::{c_char, c_int, c_void, CString};
#[cfg(not(feature = "static"))]
use std::path::PathBuf;

#[cfg(not(feature = "static"))]
use libloading::Library;

/// The interface version this file is written for (`MIMICREC_VERSION`).
const VERSION: c_int = 1;

pub const FLAG_VIDEO: c_int = 1;
pub const FLAG_AUDIO: c_int = 2;

type Version = unsafe extern "C" fn() -> c_int;
#[allow(clippy::type_complexity)]
type Open = unsafe extern "C" fn(
    *const c_char,
    c_int,
    c_int,
    c_int,
    c_int,
    c_int,
    c_int,
    c_int,
    c_int,
    *mut c_char,
    c_int,
) -> *mut c_void;
type Video = unsafe extern "C" fn(*mut c_void, *const u8, c_int) -> c_int;
type Audio = unsafe extern "C" fn(*mut c_void, *const i16, c_int) -> c_int;
type Close = unsafe extern "C" fn(*mut c_void, *mut c_char, c_int) -> c_int;

fn file_name() -> &'static str {
    if cfg!(windows) {
        "mimicrec.dll"
    } else if cfg!(target_os = "macos") {
        "libmimicrec.dylib"
    } else {
        "libmimicrec.so"
    }
}

#[cfg(not(feature = "static"))]
/// Where the library is looked for, in order: `MIMIC_RECORD_LIB`, next to
/// the program, `~/.mimic/lib`, then the system's search path.
fn candidates() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("MIMIC_RECORD_LIB")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
    {
        v.push(dir.join(file_name()));
    }
    if let Some(home) = ["USERPROFILE", "HOME"]
        .iter()
        .find_map(|k| std::env::var_os(k).filter(|v| !v.is_empty()))
    {
        v.push(
            PathBuf::from(home)
                .join(".mimic")
                .join("lib")
                .join(file_name()),
        );
    }
    v.push(PathBuf::from(file_name()));
    v
}

fn message(buf: &[u8]) -> String {
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// The library's functions and what keeps them valid.
struct Fns {
    version: Version,
    open: Open,
    video: Video,
    audio: Audio,
    close: Close,
    lib: Lib,
}

/// The loaded library; nothing when it is part of the program.
#[cfg(not(feature = "static"))]
type Lib = Library;
#[cfg(feature = "static")]
type Lib = ();

#[cfg(feature = "static")]
extern "C" {
    fn mimicrec_version() -> c_int;
    fn mimicrec_open(
        path: *const c_char,
        flags: c_int,
        width: c_int,
        height: c_int,
        fps_num: c_int,
        fps_den: c_int,
        crf: c_int,
        sample_rate: c_int,
        channels: c_int,
        err: *mut c_char,
        errlen: c_int,
    ) -> *mut c_void;
    fn mimicrec_video(r: *mut c_void, rgba: *const u8, stride: c_int) -> c_int;
    fn mimicrec_audio(r: *mut c_void, samples: *const i16, frames: c_int) -> c_int;
    fn mimicrec_close(r: *mut c_void, err: *mut c_char, errlen: c_int) -> c_int;
}

impl Fns {
    /// The `static` feature: the shim and FFmpeg are linked into the
    /// program (`build.rs`); the declarations above are shim/mimicrec.c's.
    #[cfg(feature = "static")]
    fn get() -> Result<Self, String> {
        Ok(Self {
            version: mimicrec_version,
            open: mimicrec_open,
            video: mimicrec_video,
            audio: mimicrec_audio,
            close: mimicrec_close,
            lib: (),
        })
    }

    /// Load the library from one of [`candidates`].
    #[cfg(not(feature = "static"))]
    fn get() -> Result<Self, String> {
        let mut tried = Vec::new();
        let mut lib = None;
        for c in candidates() {
            // SAFETY: loading runs the library's initialisers; mimicrec has
            // none of its own and FFmpeg's are plain C start-up code.
            match unsafe { Library::new(&c) } {
                Ok(l) => {
                    lib = Some(l);
                    break;
                }
                Err(_) => tried.push(c.display().to_string()),
            }
        }
        let Some(lib) = lib else {
            return Err(format!(
                "the recorder library {} was not found (build it with tools/build-mimicrec.sh; looked at: {})",
                file_name(),
                tried.join(", ")
            ));
        };
        // SAFETY: the symbols are looked up by the names and with the
        // signatures of shim/mimicrec.c; the version check in
        // `Encoder::open` refuses a library with another interface before
        // anything else is called.
        let (version, open, video, audio, close) = unsafe {
            let get = |e: libloading::Error| format!("{}: {e}", file_name());
            (
                *lib.get::<Version>(b"mimicrec_version\0").map_err(get)?,
                *lib.get::<Open>(b"mimicrec_open\0").map_err(get)?,
                *lib.get::<Video>(b"mimicrec_video\0").map_err(get)?,
                *lib.get::<Audio>(b"mimicrec_audio\0").map_err(get)?,
                *lib.get::<Close>(b"mimicrec_close\0").map_err(get)?,
            )
        };
        Ok(Self {
            version,
            open,
            video,
            audio,
            close,
            lib,
        })
    }
}

/// What an [`Encoder`] is opened with.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub video: bool,
    pub audio: bool,
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub crf: u32,
    pub sample_rate: u32,
    pub channels: u8,
}

/// An open recording.
pub struct Encoder {
    raw: *mut c_void,
    video: Video,
    audio: Audio,
    close: Close,
    height: usize,
    row: usize,
    channels: usize,
    // Dropped last: the function pointers above point into it.
    _lib: Lib,
}

// SAFETY: the C object is not tied to the thread that made it and holds no
// thread-local state; all access goes through `&mut self` or `self`.
unsafe impl Send for Encoder {}

impl Encoder {
    /// Find the library (loaded at run time, or linked in with the
    /// `static` feature) and begin a recording into `path`.
    pub fn open(path: &str, p: &Params) -> Result<Self, String> {
        let Fns {
            version,
            open,
            video,
            audio,
            close,
            lib,
        } = Fns::get()?;
        // SAFETY: no arguments, returns a number.
        let found = unsafe { version() };
        if found != VERSION {
            return Err(format!(
                "{} has interface version {found}, this program needs {VERSION} (rebuild it)",
                file_name()
            ));
        }
        let int = |v: u32, what: &str| c_int::try_from(v).map_err(|_| format!("{what} too large"));
        let c_path = CString::new(path).map_err(|_| "the file name contains a NUL".to_string())?;
        let mut err = [0u8; 256];
        let flags = if p.video { FLAG_VIDEO } else { 0 } | if p.audio { FLAG_AUDIO } else { 0 };
        // SAFETY: `c_path` is NUL-terminated and lives across the call; the
        // error buffer is passed with its length and is NUL-terminated by
        // the library (snprintf).
        let raw = unsafe {
            open(
                c_path.as_ptr(),
                flags,
                int(p.width, "width")?,
                int(p.height, "height")?,
                int(p.fps_num, "frame rate")?,
                int(p.fps_den, "frame rate")?,
                int(p.crf, "quality")?,
                int(p.sample_rate, "sample rate")?,
                c_int::from(p.channels),
                err.as_mut_ptr().cast::<c_char>(),
                err.len() as c_int,
            )
        };
        if raw.is_null() {
            return Err(message(&err));
        }
        Ok(Self {
            raw,
            video,
            audio,
            close,
            height: p.height as usize,
            row: p.width as usize * 4,
            channels: usize::from(p.channels.max(1)),
            _lib: lib,
        })
    }

    /// One picture: RGBA, rows of `width * 4` bytes, the size given at open.
    pub fn video(&mut self, rgba: &[u8]) -> Result<(), String> {
        if rgba.len() < self.row * self.height {
            return Err("picture smaller than the recording".into());
        }
        // SAFETY: the library reads `row * height` bytes, which the check
        // above guarantees; `raw` is valid until close.
        let e = unsafe { (self.video)(self.raw, rgba.as_ptr(), self.row as c_int) };
        if e < 0 {
            Err(format!("video encoder error {e}"))
        } else {
            Ok(())
        }
    }

    /// Sound: interleaved samples, a whole number of frames.
    pub fn audio(&mut self, samples: &[i16]) -> Result<(), String> {
        let frames = samples.len() / self.channels;
        let Ok(n) = c_int::try_from(frames) else {
            return Err("too much sound at once".into());
        };
        if n == 0 {
            return Ok(());
        }
        // SAFETY: the library reads `frames * channels` samples, at most
        // the slice's length.
        let e = unsafe { (self.audio)(self.raw, samples.as_ptr(), n) };
        if e < 0 {
            Err(format!("audio encoder error {e}"))
        } else {
            Ok(())
        }
    }

    /// Finish the file.
    pub fn close(mut self) -> Result<(), String> {
        self.finish()
    }

    fn finish(&mut self) -> Result<(), String> {
        if self.raw.is_null() {
            return Ok(());
        }
        let raw = std::mem::replace(&mut self.raw, std::ptr::null_mut());
        let mut err = [0u8; 256];
        // SAFETY: `raw` came from mimicrec_open and is closed exactly once
        // (it is nulled above); the error buffer is passed with its length.
        let e = unsafe { (self.close)(raw, err.as_mut_ptr().cast::<c_char>(), err.len() as c_int) };
        if e < 0 {
            Err(message(&err))
        } else {
            Ok(())
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // A recording dropped without `close` still gets its trailer.
        let _ = self.finish();
    }
}
