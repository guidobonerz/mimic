//! Recording a machine's picture and sound into a video file.
//!
//! A [`Recorder`] is fed once per emulated field: the frame
//! ([`Recorder::frame`]) and the sound of that field ([`Recorder::audio`]).
//! Time in the file is emulated time — a picture every field at the
//! signal's field rate, the samples as the machine made them — so a
//! recording is the same whether the host ran slow, at warp speed or
//! headless.
//!
//! **Picture.** The machine's raw frame, never a monitor's picture (the
//! user's decision of 2026-12-12: recordings show what the machine put
//! out): the pixels enlarged to the signal's pixel aspect (sharp lines,
//! columns blended where a pixel falls between two) at [`Settings::scale`]
//! rows per field line. The size is fixed by the first
//! frame; a machine that changes its picture size later is centred in it
//! (cropped or with black bars).
//!
//! **Threads.** A [`Recorder`] does its work where it is called (the
//! headless run: as fast as it goes). A [`Control`] — what a frontend with
//! a window shares between its emulation loop, its buttons and the debug
//! protocol — copies each frame and hands it to a thread of its own, so
//! that scaling and encoding do not slow the machine; when that thread
//! falls behind, the emulation waits for it rather than lose a frame.
//!
//! **Encoding.** H.264 and AAC in an MP4 (`.mp4`, `.m4a`), Matroska
//! (`.mkv`, `.mka`) or FLV file, by the file name's ending. The encoders
//! are FFmpeg's, behind the small C library `mimicrec` (`shim/mimicrec.c`,
//! built by `tools/build-mimicrec.sh` from a static FFmpeg build with
//! libx264), which [`ffi`] loads at run time: without it everything else
//! works and [`Recorder::start`] says what is missing. That library is GPL
//! (FFmpeg with x264) and never part of the repository.
//!
//! Sources: FFmpeg's API documentation (see the shim); the field rate from
//! `mimic_core::frame::SignalInfo`.
#![deny(unsafe_code)]

mod ffi;

use std::path::{Path, PathBuf};

use mimic_core::frame::{FrameRef, PixelData, VideoStandard};
use mimic_core::AudioFormat;

/// What goes into the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tracks {
    /// Picture and sound.
    #[default]
    Both,
    Video,
    Audio,
}

impl Tracks {
    /// `av` (or `both`), `video`, `audio`.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "av" | "both" => Some(Self::Both),
            "video" => Some(Self::Video),
            "audio" => Some(Self::Audio),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Both => "av",
            Self::Video => "video",
            Self::Audio => "audio",
        }
    }

    pub fn video(self) -> bool {
        self != Self::Audio
    }

    pub fn audio(self) -> bool {
        self != Self::Video
    }

    /// The ending of a file named for the user.
    pub fn extension(self) -> &'static str {
        if self == Self::Audio {
            "m4a"
        } else {
            "mp4"
        }
    }
}

/// How to record.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub tracks: Tracks,
    /// Rows per field line (2 is the natural TV size).
    pub scale: u32,
    /// H.264 quality: 0 the best, 51 the worst.
    pub crf: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tracks: Tracks::Both,
            scale: 2,
            crf: 18,
        }
    }
}

/// What a finished recording holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    pub frames: u64,
    /// Sample frames of sound.
    pub samples: u64,
    /// Emulated seconds.
    pub seconds: f64,
}

/// The folder recordings go to when the user names none:
/// `~/.mimic/recordings`.
pub fn default_dir() -> PathBuf {
    ["USERPROFILE", "HOME"]
        .iter()
        .find_map(|k| std::env::var_os(k).filter(|v| !v.is_empty()))
        .map_or_else(PathBuf::new, PathBuf::from)
        .join(".mimic")
        .join("recordings")
}

/// The next free `<machine>-NNN.<ext>` in `dir`.
pub fn next_path(dir: &Path, machine: &str, tracks: Tracks) -> PathBuf {
    let ext = tracks.extension();
    (1..10_000u32)
        .map(|n| dir.join(format!("{machine}-{n:03}.{ext}")))
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(format!("{machine}.{ext}")))
}

/// The size a frame is recorded at: `scale` rows per field line, the
/// width by the signal's pixel aspect.
fn output_size(frame: &FrameRef<'_>, scale: u32) -> (usize, usize) {
    let width = (f64::from(frame.width) * f64::from(scale) * video_crt::cpu::pixel_aspect(frame))
        .round()
        .max(1.0) as usize;
    (width, (frame.height * scale) as usize)
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// The field rate of a signal as a fraction; 50 or 60000/1001 when the
/// machine gives no timing.
pub fn field_rate(frame: &FrameRef<'_>) -> (u32, u32) {
    let s = &frame.signal;
    let num = u64::from(s.pixel_clock_hz);
    let den = u64::from(s.total_pixels) * u64::from(s.lines_per_field);
    if num == 0 || den == 0 {
        return match s.standard {
            VideoStandard::Pal => (50, 1),
            VideoStandard::Ntsc => (60_000, 1001),
        };
    }
    let g = gcd(num, den);
    let (mut num, mut den) = (num / g, den / g);
    // Keep both inside what the container's time base takes.
    while num > 1 << 30 || den > 1 << 30 {
        num /= 2;
        den = (den / 2).max(1);
    }
    (num as u32, den as u32)
}

/// Put an RGB picture into an RGBA canvas of another size, centred: cropped
/// where it is larger, black where it is smaller.
fn fit(rgb: &[u8], w: usize, h: usize, canvas: &mut [u8], cw: usize, ch: usize) {
    for px in canvas.as_chunks_mut::<4>().0 {
        px.copy_from_slice(&[0, 0, 0, 255]);
    }
    let copy_w = w.min(cw);
    let copy_h = h.min(ch);
    let (sx, sy) = ((w - copy_w) / 2, (h - copy_h) / 2);
    let (dx, dy) = ((cw - copy_w) / 2, (ch - copy_h) / 2);
    for y in 0..copy_h {
        let src = (sy + y) * w * 3 + sx * 3;
        let dst = (dy + y) * cw * 4 + dx * 4;
        let (Some(src), Some(dst)) = (
            rgb.get(src..src + copy_w * 3),
            canvas.get_mut(dst..dst + copy_w * 4),
        ) else {
            return;
        };
        for (d, s) in dst
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(src.as_chunks::<3>().0)
        {
            d[..3].copy_from_slice(s);
        }
    }
}

/// Enlarges raw frames: lines repeated, columns blended linearly.
#[derive(Default)]
struct RawScaler {
    /// One source line as RGB.
    line: Vec<u8>,
    /// Per output column: the left source pixel's byte offset and the
    /// right one's share in 1/256.
    taps: Vec<(usize, u32)>,
    /// The widths `taps` was made for.
    key: (usize, usize),
}

impl RawScaler {
    fn scale(&mut self, frame: &FrameRef<'_>, ow: usize, oh: usize, out: &mut Vec<u8>) {
        let (w, h) = (frame.width as usize, frame.height as usize);
        out.clear();
        out.resize(ow * oh * 3, 0);
        if w == 0 || h == 0 || ow == 0 || oh == 0 {
            return;
        }
        if self.key != (w, ow) {
            self.key = (w, ow);
            self.taps.clear();
            self.taps.extend((0..ow).map(|ox| {
                let fx = ((ox as f64 + 0.5) * w as f64 / ow as f64 - 0.5).max(0.0);
                let x0 = (fx as usize).min(w - 1);
                let t = if x0 + 1 >= w {
                    0
                } else {
                    ((fx - x0 as f64) * 256.0) as u32
                };
                (x0 * 3, t)
            }));
            self.line.clear();
            self.line.resize(w * 3, 0);
        }
        let mut last = usize::MAX;
        for oy in 0..oh {
            let sy = (oy * h / oh).min(h - 1);
            let (done, rest) = out.split_at_mut(oy * ow * 3);
            let row = &mut rest[..ow * 3];
            if sy == last {
                row.copy_from_slice(&done[(oy - 1) * ow * 3..]);
                continue;
            }
            last = sy;
            match frame.pixels {
                PixelData::Indexed { pixels, palette } => {
                    let src = pixels.get(sy * w..(sy + 1) * w).unwrap_or(&[]);
                    for (d, &p) in self.line.as_chunks_mut::<3>().0.iter_mut().zip(src) {
                        let c = palette.get(usize::from(p)).copied().unwrap_or_default();
                        d.copy_from_slice(&[c.r, c.g, c.b]);
                    }
                }
                PixelData::Rgb(pixels) => {
                    let src = pixels.get(sy * w..(sy + 1) * w).unwrap_or(&[]);
                    for (d, c) in self.line.as_chunks_mut::<3>().0.iter_mut().zip(src) {
                        d.copy_from_slice(&[c.r, c.g, c.b]);
                    }
                }
            }
            for (o, &(x0, t)) in row.as_chunks_mut::<3>().0.iter_mut().zip(&self.taps) {
                if t == 0 {
                    o.copy_from_slice(&self.line[x0..x0 + 3]);
                } else {
                    for c in 0..3 {
                        let a = u32::from(self.line[x0 + c]);
                        let b = u32::from(self.line[x0 + 3 + c]);
                        o[c] = ((a * (256 - t) + b * t) >> 8) as u8;
                    }
                }
            }
        }
    }
}

/// A copy of a frame, for the recording thread.
struct OwnedFrame {
    width: u32,
    height: u32,
    indexed: Option<(Vec<u8>, Vec<mimic_core::frame::Rgb8>)>,
    rgb: Vec<mimic_core::frame::Rgb8>,
    luma_chroma: Option<Vec<mimic_core::frame::LumaChroma>>,
    signal: mimic_core::frame::SignalInfo,
}

impl OwnedFrame {
    fn new(f: &FrameRef<'_>) -> Self {
        let (indexed, rgb) = match f.pixels {
            PixelData::Indexed { pixels, palette } => {
                (Some((pixels.to_vec(), palette.to_vec())), Vec::new())
            }
            PixelData::Rgb(pixels) => (None, pixels.to_vec()),
        };
        Self {
            width: f.width,
            height: f.height,
            indexed,
            rgb,
            luma_chroma: f.luma_chroma.map(<[_]>::to_vec),
            signal: f.signal,
        }
    }

    fn as_ref(&self) -> FrameRef<'_> {
        FrameRef {
            width: self.width,
            height: self.height,
            pixels: match &self.indexed {
                Some((pixels, palette)) => PixelData::Indexed { pixels, palette },
                None => PixelData::Rgb(&self.rgb),
            },
            luma_chroma: self.luma_chroma.as_deref(),
            signal: self.signal,
        }
    }
}

/// A running recording.
pub struct Recorder {
    enc: ffi::Encoder,
    path: PathBuf,
    tracks: Tracks,
    scaler: RawScaler,
    rgb: Vec<u8>,
    scale: u32,
    width: usize,
    height: usize,
    canvas: Vec<u8>,
    stereo: Vec<i16>,
    fps: (u32, u32),
    frames: u64,
    samples: u64,
}

impl Recorder {
    /// Begin a recording into `path`; `first` is the machine's picture now
    /// (it fixes the size and the field rate, and is not recorded itself).
    pub fn start(path: &Path, settings: &Settings, first: &FrameRef<'_>) -> Result<Self, String> {
        let scale = settings.scale.clamp(1, 8);
        let (width, height) = output_size(first, scale);
        // H.264 with 4:2:0 colour takes even sizes only.
        let (width, height) = (width & !1, height & !1);
        if settings.tracks.video() && (width == 0 || height == 0) {
            return Err("the machine has no picture to record".into());
        }
        let fps = field_rate(first);
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let name = path
            .to_str()
            .ok_or_else(|| "the file name is not valid UTF-8".to_string())?;
        let enc = ffi::Encoder::open(
            name,
            &ffi::Params {
                video: settings.tracks.video(),
                audio: settings.tracks.audio(),
                width: width as u32,
                height: height as u32,
                fps_num: fps.0,
                fps_den: fps.1,
                crf: settings.crf.min(51),
                sample_rate: mimic_core::SAMPLE_RATE,
                channels: 2,
            },
        )?;
        Ok(Self {
            enc,
            path: path.to_path_buf(),
            tracks: settings.tracks,
            scaler: RawScaler::default(),
            rgb: Vec::new(),
            scale,
            width,
            height,
            canvas: vec![0; width * height * 4],
            stereo: Vec::new(),
            fps,
            frames: 0,
            samples: 0,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn tracks(&self) -> Tracks {
        self.tracks
    }

    /// The field just finished.
    pub fn frame(&mut self, frame: &FrameRef<'_>) -> Result<(), String> {
        if !self.tracks.video() {
            self.frames += 1;
            return Ok(());
        }
        let (w, h) = output_size(frame, self.scale);
        self.scaler.scale(frame, w, h, &mut self.rgb);
        fit(&self.rgb, w, h, &mut self.canvas, self.width, self.height);
        self.enc.video(&self.canvas)?;
        self.frames += 1;
        Ok(())
    }

    /// The sound of the field just finished, as the machine gave it.
    pub fn audio(&mut self, samples: &[i16], format: AudioFormat) -> Result<(), String> {
        if !self.tracks.audio() || samples.is_empty() {
            return Ok(());
        }
        let frames = if format.channels >= 2 {
            let ch = usize::from(format.channels);
            if ch == 2 {
                self.enc.audio(samples)?;
            } else {
                self.stereo.clear();
                self.stereo
                    .extend(samples.chunks_exact(ch).flat_map(|f| [f[0], f[1]]));
                self.enc.audio(&self.stereo)?;
            }
            samples.len() / ch
        } else {
            self.stereo.clear();
            self.stereo.extend(samples.iter().flat_map(|&s| [s, s]));
            self.enc.audio(&self.stereo)?;
            samples.len()
        };
        self.samples += frames as u64;
        Ok(())
    }

    /// What has been recorded so far.
    pub fn summary(&self) -> Summary {
        let seconds = if self.tracks.video() || self.samples == 0 {
            self.frames as f64 * f64::from(self.fps.1) / f64::from(self.fps.0)
        } else {
            self.samples as f64 / f64::from(mimic_core::SAMPLE_RATE)
        };
        Summary {
            frames: if self.tracks.video() { self.frames } else { 0 },
            samples: self.samples,
            seconds,
        }
    }

    /// Finish the file.
    pub fn finish(self) -> Result<Summary, String> {
        let summary = self.summary();
        self.enc.close()?;
        Ok(summary)
    }
}

/// The state of a recording, for status lines and the debug protocol.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub active: bool,
    pub path: PathBuf,
    pub tracks: Tracks,
    pub frames: u64,
    pub seconds: f64,
}

/// What the emulation loop sends the recording thread.
enum Msg {
    Frame(OwnedFrame),
    Audio(Vec<i16>, AudioFormat),
}

/// Frames the recording thread may be behind before the emulation waits.
const QUEUE: usize = 8;

/// A recording and its thread.
struct Running {
    tx: std::sync::mpsc::SyncSender<Msg>,
    worker: std::thread::JoinHandle<Result<Summary, String>>,
    path: PathBuf,
    tracks: Tracks,
    fps: (u32, u32),
    /// Fields and sample frames handed over so far.
    frames: u64,
    samples: u64,
    /// The field last recorded (the beam's frame counter, else the clock).
    last_field: Option<u64>,
}

impl Running {
    fn status(&self, active: bool) -> Status {
        let seconds = if self.tracks.video() || self.samples == 0 {
            self.frames as f64 * f64::from(self.fps.1) / f64::from(self.fps.0)
        } else {
            self.samples as f64 / f64::from(mimic_core::SAMPLE_RATE)
        };
        Status {
            active,
            path: self.path.clone(),
            tracks: self.tracks,
            frames: if self.tracks.video() { self.frames } else { 0 },
            seconds,
        }
    }

    /// Let the thread finish the file.
    fn finish(self) -> Result<Status, String> {
        let status = self.status(false);
        drop(self.tx);
        match self.worker.join() {
            Ok(Ok(_)) => Ok(status),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("the recording thread failed".into()),
        }
    }
}

#[derive(Default)]
struct Shared {
    running: Option<Running>,
    /// Why the last recording ended by itself.
    error: Option<String>,
}

/// A recording that several parts of a frontend share: the emulation loop
/// feeds it every field ([`Control::feed`]), a key, a button or the debug
/// protocol starts and stops it. Scaling and encoding run on a thread of
/// their own. Cheap while nothing is recorded.
#[derive(Clone)]
pub struct Control {
    machine: String,
    shared: std::sync::Arc<std::sync::Mutex<Shared>>,
}

impl Control {
    /// `machine`: the machine's id, for the names of files the user did
    /// not name.
    pub fn new(machine: &str) -> Self {
        Self {
            machine: machine.to_string(),
            shared: std::sync::Arc::default(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        // A panic while recording must not take the emulator with it.
        self.shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Begin a recording; `path` `None`: the next free file in
    /// [`default_dir`]. `first`: the machine's picture now.
    pub fn start(
        &self,
        path: Option<&Path>,
        settings: &Settings,
        first: &FrameRef<'_>,
    ) -> Result<Status, String> {
        let mut g = self.lock();
        if g.running.is_some() {
            return Err("a recording is already running".into());
        }
        let path = match path {
            Some(p) => p.to_path_buf(),
            None => next_path(&default_dir(), &self.machine, settings.tracks),
        };
        // Opened here, so that a missing library or a bad file name is
        // this call's error; then it moves to its thread.
        let mut rec = Recorder::start(&path, settings, first)?;
        let fps = rec.fps;
        let (tx, rx) = std::sync::mpsc::sync_channel::<Msg>(QUEUE);
        let worker = std::thread::Builder::new()
            .name("mimic-record".into())
            .spawn(move || {
                for msg in rx {
                    match msg {
                        Msg::Frame(f) => rec.frame(&f.as_ref())?,
                        Msg::Audio(samples, format) => rec.audio(&samples, format)?,
                    }
                }
                rec.finish()
            })
            .map_err(|e| format!("recording thread: {e}"))?;
        let running = Running {
            tx,
            worker,
            path,
            tracks: settings.tracks,
            fps,
            frames: 0,
            samples: 0,
            last_field: None,
        };
        let status = running.status(true);
        g.running = Some(running);
        g.error = None;
        Ok(status)
    }

    /// [`Control::start`] from names, as a command line or the debug
    /// protocol gives them: `tracks` (`av`, `video`, `audio`), `scale`
    /// (rows per field line); `None` takes [`Settings::default`]'s.
    pub fn start_named(
        &self,
        path: Option<&str>,
        tracks: Option<&str>,
        scale: Option<u32>,
        first: &FrameRef<'_>,
    ) -> Result<Status, String> {
        let mut settings = Settings::default();
        if let Some(t) = tracks {
            settings.tracks =
                Tracks::parse(t).ok_or_else(|| format!("tracks '{t}' (av, video, audio)"))?;
        }
        if let Some(scale) = scale {
            settings.scale = scale;
        }
        self.start(path.map(Path::new), &settings, first)
    }

    /// Finish the recording: waits until its thread has written the file.
    pub fn stop(&self) -> Result<Status, String> {
        let running = {
            let mut g = self.lock();
            match g.running.take() {
                Some(r) => r,
                None => {
                    return Err(match g.error.take() {
                        Some(e) => format!("the recording ended with an error: {e}"),
                        None => "no recording is running".into(),
                    })
                }
            }
        };
        running.finish()
    }

    pub fn active(&self) -> bool {
        self.lock().running.is_some()
    }

    pub fn status(&self) -> Option<Status> {
        self.lock().running.as_ref().map(|r| r.status(true))
    }

    /// The error that ended the last recording, once.
    pub fn take_error(&self) -> Option<String> {
        self.lock().error.take()
    }

    /// After a frame of the emulation loop: the sound the machine made
    /// since the last call and, when `field` (the count of fields the
    /// machine has finished: the beam's frame counter) has moved on, its
    /// picture. Waits while the recording thread is [`QUEUE`] frames
    /// behind. An encoder error ends the recording (see
    /// [`Control::take_error`]).
    pub fn feed(&self, frame: &FrameRef<'_>, field: u64, samples: &[i16], format: AudioFormat) {
        let mut g = self.lock();
        let Some(r) = &mut g.running else {
            return;
        };
        let mut alive = true;
        if r.tracks.audio() && !samples.is_empty() {
            r.samples += (samples.len() / usize::from(format.channels.max(1))) as u64;
            alive = r.tx.send(Msg::Audio(samples.to_vec(), format)).is_ok();
        }
        if alive && r.last_field != Some(field) {
            r.last_field = Some(field);
            r.frames += 1;
            if r.tracks.video() {
                alive = r.tx.send(Msg::Frame(OwnedFrame::new(frame))).is_ok();
            }
        }
        if !alive {
            // The thread gave up: its error is the reason.
            if let Some(r) = g.running.take() {
                g.error = Some(r.finish().err().unwrap_or_else(|| "stopped".into()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mimic_core::frame::{FieldParity, OutputType, PixelData, Rgb8, SignalInfo};

    fn signal(clock: u32, total: u32, lines: u32) -> SignalInfo {
        SignalInfo {
            pixel_clock_hz: clock,
            active_pixels: 4,
            total_pixels: total,
            lines_per_field: lines,
            standard: VideoStandard::Pal,
            output: OutputType::Rgb,
            field: FieldParity::Progressive,
        }
    }

    fn frame<'a>(px: &'a [Rgb8], w: u32, h: u32, signal: SignalInfo) -> FrameRef<'a> {
        FrameRef {
            width: w,
            height: h,
            pixels: PixelData::Rgb(px),
            luma_chroma: None,
            signal,
        }
    }

    #[test]
    fn field_rate_is_the_signals_reduced_fraction() {
        let px = [Rgb8::default(); 4];
        // The C64's PAL timing: 7.88 MHz dots, 504 a line, 312 lines.
        let f = frame(&px, 2, 2, signal(7_881_984, 504, 312));
        let (n, d) = field_rate(&f);
        assert!((f64::from(n) / f64::from(d) - 50.1245).abs() < 0.001);
        assert_eq!(gcd(u64::from(n), u64::from(d)), 1);
        // No timing: the standard's rate.
        assert_eq!(field_rate(&frame(&px, 2, 2, signal(0, 0, 0))), (50, 1));
    }

    #[test]
    fn fit_centres_crops_and_pads() {
        // 2 x 1 into 4 x 3: black around it.
        let rgb = [1, 2, 3, 4, 5, 6];
        let mut canvas = vec![9; 4 * 3 * 4];
        fit(&rgb, 2, 1, &mut canvas, 4, 3);
        let px = |x: usize, y: usize| canvas[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4].to_vec();
        assert_eq!(px(0, 0), [0, 0, 0, 255]);
        assert_eq!(px(1, 1), [1, 2, 3, 255]);
        assert_eq!(px(2, 1), [4, 5, 6, 255]);
        assert_eq!(px(3, 2), [0, 0, 0, 255]);
        // 4 x 1 into 2 x 1: the middle two.
        let rgb = [1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 4];
        let mut canvas = vec![0; 2 * 4];
        fit(&rgb, 4, 1, &mut canvas, 2, 1);
        assert_eq!(canvas, [2, 2, 2, 255, 3, 3, 3, 255]);
    }

    #[test]
    fn the_raw_scaler_repeats_lines_and_blends_columns() {
        let px = [
            Rgb8 { r: 0, g: 0, b: 0 },
            Rgb8 {
                r: 200,
                g: 100,
                b: 50,
            },
            Rgb8 {
                r: 10,
                g: 20,
                b: 30,
            },
            Rgb8 {
                r: 10,
                g: 20,
                b: 30,
            },
        ];
        let f = frame(&px, 2, 2, signal(0, 0, 0));
        let mut out = Vec::new();
        let mut s = RawScaler::default();
        // Twice the size: every pixel twice, every line twice; between the
        // two source columns a blend.
        s.scale(&f, 4, 4, &mut out);
        assert_eq!(out.len(), 4 * 4 * 3);
        assert_eq!(out[0..3], [0, 0, 0]);
        assert_eq!(out[9..12], [200, 100, 50]);
        assert!(out[3] > 0 && out[3] < 200, "a blend: {}", out[3]);
        assert_eq!(out[..12], out[12..24], "the line repeated");
        assert_eq!(out[24..27], [10, 20, 30]);
        // The same size: a plain copy.
        s.scale(&f, 2, 2, &mut out);
        assert_eq!(out, [0, 0, 0, 200, 100, 50, 10, 20, 30, 10, 20, 30]);
    }

    #[test]
    fn tracks_and_file_names() {
        assert_eq!(Tracks::parse("av"), Some(Tracks::Both));
        assert_eq!(Tracks::parse("audio"), Some(Tracks::Audio));
        assert_eq!(Tracks::parse("x"), None);
        assert!(Tracks::Video.video() && !Tracks::Video.audio());
        let dir = std::env::temp_dir().join(format!("mimic-record-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = next_path(&dir, "c64", Tracks::Both);
        assert_eq!(first.file_name().unwrap(), "c64-001.mp4");
        std::fs::write(&first, b"x").unwrap();
        assert_eq!(
            next_path(&dir, "c64", Tracks::Both).file_name().unwrap(),
            "c64-002.mp4"
        );
        assert_eq!(
            next_path(&dir, "c64", Tracks::Audio).file_name().unwrap(),
            "c64-001.m4a"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn control_without_a_recording_is_quiet() {
        let c = Control::new("c64");
        assert!(!c.active());
        assert_eq!(c.status(), None);
        assert!(c.stop().unwrap_err().contains("no recording"));
        let px = [Rgb8::default(); 4];
        let format = AudioFormat {
            sample_rate: mimic_core::SAMPLE_RATE,
            channels: 2,
        };
        c.feed(&frame(&px, 2, 2, signal(0, 0, 0)), 1, &[0, 0], format);
        assert_eq!(c.take_error(), None);
    }

    /// Needs the mimicrec library (`tools/build-mimicrec.sh`; found next
    /// to the test program, in `~/.mimic/lib` or by `MIMIC_RECORD_LIB`).
    #[test]
    #[ignore]
    fn records_a_short_clip_with_the_library() {
        let dir = std::env::temp_dir().join(format!("mimic-record-clip-{}", std::process::id()));
        let path = dir.join("clip.mp4");
        let mut px = vec![Rgb8::default(); 64 * 48];
        let sig = signal(1_000_000, 100, 200);
        let mut rec =
            Recorder::start(&path, &Settings::default(), &frame(&px, 64, 48, sig)).unwrap();
        let format = AudioFormat {
            sample_rate: mimic_core::SAMPLE_RATE,
            channels: 1,
        };
        for i in 0..50u32 {
            for (n, p) in px.iter_mut().enumerate() {
                *p = Rgb8 {
                    r: (n as u32 + i * 4) as u8,
                    g: (i * 5) as u8,
                    b: 128,
                };
            }
            rec.frame(&frame(&px, 64, 48, sig)).unwrap();
            let tone: Vec<i16> = (0..960)
                .map(|s| if (s / 48) % 2 == 0 { 8000 } else { -8000 })
                .collect();
            rec.audio(&tone, format).unwrap();
        }
        let s = rec.finish().unwrap();
        assert_eq!(s.frames, 50);
        assert_eq!(s.samples, 48_000);
        assert!((s.seconds - 1.0).abs() < 1e-9);
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() > 1000);
        assert_eq!(&bytes[4..8], b"ftyp", "an MP4 file");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
