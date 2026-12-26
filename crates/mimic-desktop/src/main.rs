//! Desktop frontend: a window with the machine's picture through the CRT
//! shader, sound, keyboard and gamepads. No menus yet; everything comes
//! from the command line.
//!
//!     mimic-desktop --machine c64 --disk game.d64 --autostart
//!
//! Keys use the positional keymap of `mimic-input` (see `--help`); the
//! numeric keypad and the first gamepad act as the joystick in port 2.

// A GUI program on Windows: no console window of its own; the terminal it
// was started from is attached in `console` (the crate's only `unsafe`).
#![cfg_attr(windows, windows_subsystem = "windows")]
#![deny(unsafe_code)]

mod audio;
mod camera;
mod console;
mod emu;
mod footer;
mod gfx;
mod host;
mod pads;
mod panel;
mod picker;
mod render;
mod side;

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mimic_core::media::{MediaKind, SlotId};
use mimic_core::registry::MachineConfig;
use mimic_core::Machine;
use mimic_debug::{DebugServer, ServerConfig};
use mimic_input::{Axis, Button, HostEvent, JoyKeys, Mapper, Profile as InputProfile};
use mimic_preview::server::{FrameTap, InputSink, PreviewConfig, PreviewServer};
use video_crt::field::Deinterlace;
use video_crt::{Profile, VectorColor};
use winit::application::ApplicationHandler;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Icon, Window, WindowId};

use emu::Shared;
use render::{Renderer, Strip};

/// The mimic logo (16×14 RGBA), shown as the window icon.
const ICON_PNG: &[u8] = include_bytes!("../assets/mimic-icon.png");

/// Decodes the logo and centres it on a square canvas, since some window
/// managers stretch non-square icons. `None` (no icon) if decoding fails.
/// macOS ignores window icons; there the Dock shows the app bundle's icon.
fn window_icon() -> Option<Icon> {
    let mut decoder = png::Decoder::new(ICON_PNG);
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    let (w, h) = (info.width as usize, info.height as usize);
    let side = w.max(h);
    let (dx, dy) = ((side - w) / 2, (side - h) / 2);
    let mut rgba = vec![0; side * side * 4];
    for y in 0..h {
        let src = &buf[y * info.line_size..][..w * 4];
        let dst = ((y + dy) * side + dx) * 4;
        rgba[dst..dst + w * 4].copy_from_slice(src);
    }
    Icon::from_rgba(rgba, side as u32, side as u32).ok()
}

const USAGE: &str = "\
usage: mimic-desktop [options]

  --profile NAME        start profile from profiles.yaml (./ or the user's
                        config folder; --profiles FILE for another file);
                        flags given here override it. Without --machine and
                        --profile the window lists the profiles to choose
  --list-profiles       list the profiles and exit
  --save-profile NAME   store this command line's setup as a profile
  --machine ID          machine id (default: c64)
  --model NAME          model variant (Atari: 130xe, Amiga: 1200 ...)
  --videoformat FORMAT  pal, ntsc or auto (machine default; Atari 2600: detect)
  --prg FILE            program (PRG/T64, Atari XEX) to load and run
  --sd PATH             Ultimate 64 Elite II, MEGA65: the SD card, an image or a
                        folder (shown as a FAT32 volume, changes written back)
  --usb PATH            Ultimate 64 Elite II: a USB stick, the same; repeat for
                        the hub's ports 2 and 3
  --disk FILE           disk image for drive 8 (Atari: ATR for D1:, Amiga: DF0:,
                        Apple II: DSK/DO/PO/NIB/WOZ for slot 6 drive 1; Mac:
                        400K/800K DSK or DiskCopy 4.2, hard disk images to
                        SCSI); repeat for the next drives (a drive refusing
                        an image passes it on), extra disks are swapped
                        into the first drive with Ctrl+D
  --tape FILE           TAP image for the datasette, CAS for the Atari program
                        recorder, WAV for the Apple II cassette (a PRG is
                        recorded in the machine's tape format)
  --cart FILE           cartridge: CRT image, or a raw VIC-20 (load address
                        + ROM) or C16/Plus/4 (16/32 KB) dump; Atari CAR or
                        raw 8/16 KB ROM; ColecoVision or MSX ROM; NES iNES file;
                        SNES .sfc/.smc; Vectrex .vec/.bin
  --cart-write          what the machine writes into the cartridge's flash
                        (EasyFlash) is saved into the CRT file; without it
                        only the side panel's save does that
  --overlay FILE|none   picture in front of the screen (PNG; the Vectrex's
                        sheets); default: the cartridge's own from
                        ~/.mimic/overlays/<machine>/<cartridge name>.png
  --autostart           load and run the disk (C64) or tape (Spectrum) after boot
  --record FILE         record a video from the start: H.264 and AAC in an
                        .mp4 or .mkv file (sound only: .m4a, .mka), a picture
                        every emulated frame whatever the speed, always the
                        raw picture (no monitor effects); Ctrl+E or
                        the footer's record button finishes it and starts
                        the next ones (~/.mimic/recordings/<machine>-NNN.mp4).
                        Needs the mimicrec library (tools/build-mimicrec.sh)
  --record-tracks WHAT  what recordings hold: av (default), video or audio
  --rom-dir DIR         ROM folder (default: settings.roms of profiles.yaml,
                        then $EMU_ROM_DIR, then ~/.mimic/roms)
  --rom ROLE=FILE       a single ROM image for a role (repeatable)
  --speed TIMES         start at 1 to 10 times real time, or -2 to -4 for
                        that many times slower (-2: half speed); warp: as
                        fast as this computer can, muted
  --warp-load on|off    at 1x run as fast as possible (muted) while a disk
                        drive works and the machine has been silent for a
                        second, e.g. during LOAD (default on)
  --option KEY=VALUE    machine option (repeatable)
  --net on|off          the host network for the C64's WiC64 (--option
                        userport=wic64) and Ultimate command interface
                        (--option uci=on); default on, off: no network
  --uci-dir DIR         the Ultimate command interface's DOS folder (default
                        ~/.mimic/ultimate, created on the first write)
  --uci-mount NAME=DIR  hang host folder DIR into the UCI file system as
                        /NAME, like the Ultimate's drives: SD, Usb0, Usb1,
                        Flash, Temp (repeatable)
  --sd2iec-dir DIR      the C64 SD2IEC's card (--option sd2iec=on or
                        drive8=sd2iec); default ~/.mimic/sd2iec, created at
                        start
  --crt PROFILE         monitor: raw, lite, 1702, 1084s, 1084s-rgb, tv, pal-tv,
                        ntsc-tv, pet-white, pet-green, ctm644, gt65, mac or a
                        .toml file, re-read when it changes (default: the
                        machine's own monitor)
  --glass AMOUNT        the monitor's front glass mirrors the room, 0 (none)
                        to 1; over the monitor profile's own `glass`
  --vector-color NAME   vector displays (Vectrex): the lines' colour: phosphor
                        (the machine's own), white, yellow, amber, turquoise,
                        light-blue, light-green; also on the console panel
  --afterglow SETTING   vector displays: the phosphor's afterglow: off, short
                        (6 ms, the profile's own), medium (25 ms), long
                        (60 ms) or a time in ms; also on the console panel
  --glass-camera N      the glass mirrors what camera N sees (0 = the first
                        camera) instead of the built-in room; without
                        --glass and without `glass` in the profile at 0.3
  --scale N             initial window size in rows per line (default 2;
                        less if the window would not fit the screen)
  --deinterlace MODE    interlaced pictures (Amiga LACE): weave (default, both
                        fields interleaved) or bob (the current field's lines
                        doubled, no combing); Ctrl+I switches at run time
  --debug [ADDR]        serve the debug protocol (default 127.0.0.1:6510)
  --preview [ADDR]      serve the live preview in the browser
                        (default 127.0.0.1:6580)
  --vice [ADDR]         serve the VICE binary monitor protocol for VS64 & co.
                        (default 127.0.0.1:6502); implies --debug
  --rewind-mb N         memory for rewinding with Ctrl+R (default 128; 0 = off)
  --cheats DIR          cheat database: DIR/<machine>/<crc32>.toml applies to
                        the images inserted (default: $EMU_CHEATS_DIR, else
                        ./cheats if it exists)
  --cheat FILE          load a cheat file: .toml, POKE list (.pokes/.bas),
                        VICE monitor commands (.mon), address/value codes
                        (.txt) (repeatable)
  --input FILE          joystick mapping profile (TOML); default: the one
                        saved with SAVE MAPPING (<user folder>/input/<machine>.toml)
  --footer              start with the status footer shown (Ctrl+Space)
  --printer-dir DIR     where --option printer=on writes its jobs (default
                        ./printer): print-001.prn, print-001-1.png …
  --host-printer NAME   also send each finished page to this printer of
                        the host; default = the default printer
  --no-panel            start with the console panel closed (Shift+Alt+Left)
  --media-panel         start with the media side panel open (Shift+Alt+Right)
  --joykeys KEYS        keys that play the joystick: cursor (cursor keys,
                        Space fires; default on the Atari 2600), numpad
                        (8/2/4/6, 0 or right Ctrl fire; default elsewhere)
                        or off; also a switch on the console panel
  --joyport N           the port the joysticks (keys and gamepad) play,
                        1-based (default: the machine's game port); also a
                        switch on the panel when there are several ports
  --version             print the version and exit
  --help

C64 keys by position on a PC keyboard: Esc = RUN/STOP, Tab = CTRL,
left Ctrl = C=, Insert = £, Delete = ↑, Page Up = RESTORE, Home = CLR/HOME,
F2/F4/F6/F8 = shifted F1/F3/F5/F7. Joystick (port 2): numeric keypad
8/2/4/6 + 0 or right Ctrl (or cursor keys + Space, see --joykeys), or the
first gamepad.

Atari 800XL keys by position: < > on - =, - = on [ ], + * on ' \\, Tab, Esc,
CapsLock, right Alt = Atari key, arrows = CONTROL + - = + *; F2 START,
F3 SELECT, F4 OPTION, F5 RESET, F6 HELP, F7/Pause BREAK.

Atari 2600 console: F1 SELECT, F2 RESET, F3 colour/black-and-white,
F4/F5 left/right difficulty A/B. Keypads (--option port1=keypad, port2):
left 1 2 3 / Q W E / A S D / Z X C, right 8 9 0 / I O P / K L ; / , . /.

BBC Micro: F1–F9 = f1–f9, F10 = f0, Pause = BREAK (Shift+Pause boots a
disc), End = COPY, Backspace = DELETE, left Alt = SHIFT LOCK; the numeric
keypad is the Master's keypad.

F12 switches between a machine's screens (C128: 40-column VIC and
80-column VDC; the window starts on the one the 40/80 key selects).
Datasette: the Play, Rec, Stop and Rew buttons of its slot in the media panel.
Ctrl+R (held) runs the machine backwards at twice real speed through the
last frames kept in memory (--rewind-mb); on release it runs on from there.
Disks: Ctrl+D puts the next disk of the --disk list into the first drive;
dropping an image file onto the window inserts it there.
Shift+Alt+Right or a click on the handle at the right edge opens the media panel:
every drive, datasette and cartridge slot with its image, one button that
mounts (green, file dialog) or ejects (red), and Save. Writes stay in memory until Save puts
them into the image file; without it they end with the program.
The Ctrl hotkeys take the left Ctrl key; the right Ctrl and AltGr reach the
machine (Spectrum: SYMBOL SHIFT, so AltGr+P types \").
Shift+Alt+Left or a click on the handle at the left edge opens or closes
the console panel: the machine's buttons and switches one under the other (power, reset, Atari console switches, RESTORE …); click a button
(held while the mouse button is down) or a switch position. Its PAUSE
button stops the whole machine and lets it run again (lit while stopped,
also by a debugger; the title bar shows where). Its JOY KEYS
switch picks the keys that play the joystick: CURSOR (cursor keys, Space
fires), NUMPAD or OFF; JOY PORT (machines with several joystick ports)
moves the joysticks to another port; PAD FIRE picks the gamepad button that
fires (SOUTH = A on Xbox pads); SAVE MAPPING keeps these three for the
machine. Debug overlays appear as OFF/ON switches: BEAM, RASTER LINES
(every 8th line, numbered every 32nd) and the machine's own (sprite boxes,
bad lines …), drawn over the picture. Cheats (from --cheat, the cheat
database or the debugger) appear as OFF/ON switches.
Ctrl+Space shows or hides the status footer: a speed slider (click a step
or drag the knob: -4x (a quarter) to 10x real time, then warp: as fast
as this computer can; sound is muted off 1x), a snapshot button (saves the picture as <machine>-NNN.png in
settings.snapshots of profiles.yaml, else the working folder), a record button (Ctrl+E: starts a video
recording into ~/.mimic/recordings/<machine>-NNN.mp4 and finishes it; see --record), emulated time since power-on (m:ss.t) and frame count, mouse
pointer position in frame pixels, joystick directions and drive
activity/errors.
With --option port1=mouse1351 (or paddles, driving, also port2) a click into the
window captures the mouse for the machine; the middle button releases it.
With a light pen (--option port1=lightpen on the C64/C128/Atari 8-bit,
port0=lightpen on the Amiga, expansion=lightpen on the CPC) or a Zapper /
Super Scope the pointer over the picture aims it, the left button is its button.

EMU_DESKTOP_DEBUG=1 prints frame and audio statistics every 5 s.

On Windows mimic-desktop is a window program: no console opens with it.
Started from a terminal, its messages go to that terminal (after the
prompt, as the shell does not wait for a window program); started by a
double-click, errors and --help appear in a dialog instead.";

struct Args {
    machine: String,
    config: MachineConfig,
    rom_dir: Option<PathBuf>,
    prg: Option<String>,
    /// `--record FILE`: record from the start; `--record-tracks`: what
    /// the record button and Ctrl+E record.
    record: Option<String>,
    record_tracks: mimic_record::Tracks,
    disk: Vec<String>,
    /// `--sd`, `--usb`: block media (Ultimate 64 Elite II).
    sd: Option<String>,
    usb: Vec<String>,
    /// Disks the first drive swaps through (Ctrl+D), filled by
    /// `build_machine`.
    disk_swap: Vec<String>,
    /// Images put into slots at start, for the side panel.
    mounted: Vec<(u8, String)>,
    tape: Option<String>,
    cart: Option<String>,
    /// `--cart-write`: flash writes go into the cartridge's file.
    cart_write: bool,
    /// `--overlay FILE|none`.
    overlay: Option<String>,
    crt: Option<String>,
    look: Look,
    deinterlace: Deinterlace,
    rewind_mb: u32,
    cheats_dir: Option<PathBuf>,
    /// `--net off`: the devices see no network.
    net_off: bool,
    /// `--uci-dir`.
    uci_dir: Option<PathBuf>,
    /// `--uci-mount NAME=DIR`.
    uci_mounts: Vec<(String, PathBuf)>,
    printer_dir: Option<PathBuf>,
    host_printer: Option<String>,
    /// Filled by `build_machine`: the machine's host-service journal.
    host_journal: Option<mimic_core::host::Journal>,
    cheat: Vec<String>,
    input: Option<PathBuf>,
    scale: u32,
    debug: Option<SocketAddr>,
    vice: Option<SocketAddr>,
    preview: Option<SocketAddr>,
    footer: bool,
    panel: bool,
    media_panel: bool,
    joykeys: Option<JoyKeys>,
    joyport: Option<u8>,
    /// Single ROM files by role (`--rom`).
    rom: Vec<(String, String)>,
    /// Start speed in times real time (negative: times slower).
    speed: Option<i32>,
    /// `--warp-load off`.
    no_warp_load: bool,
}

const DEFAULT_DEBUG_ADDR: &str = "127.0.0.1:6510";
const DEFAULT_VICE_ADDR: &str = "127.0.0.1:6502";
const DEFAULT_PREVIEW_ADDR: &str = "127.0.0.1:6580";

fn parse_args(argv: Vec<String>) -> Result<Option<Args>, String> {
    let mut a = Args {
        machine: "c64".into(),
        config: MachineConfig::default(),
        rom_dir: None,
        prg: None,
        record: None,
        record_tracks: mimic_record::Tracks::Both,
        disk: Vec::new(),
        sd: None,
        usb: Vec::new(),
        disk_swap: Vec::new(),
        mounted: Vec::new(),
        tape: None,
        cart: None,
        cart_write: false,
        overlay: None,
        crt: None,
        look: Look::default(),
        deinterlace: Deinterlace::Weave,
        rewind_mb: mimic_debug::session::DEFAULT_BUDGET_MB,
        cheats_dir: None,
        net_off: false,
        uci_dir: None,
        uci_mounts: Vec::new(),
        printer_dir: None,
        host_printer: None,
        host_journal: None,
        cheat: Vec::new(),
        input: None,
        scale: 2,
        debug: None,
        vice: None,
        preview: None,
        footer: false,
        panel: true,
        media_panel: false,
        joykeys: None,
        joyport: None,
        rom: Vec::new(),
        speed: None,
        no_warp_load: false,
    };
    let mut it = argv.into_iter().peekable();
    while let Some(flag) = it.next() {
        let mut value = |n: &str| it.next().ok_or_else(|| format!("{n} needs a value"));
        match flag.as_str() {
            "--machine" => a.machine = value("--machine")?,
            "--model" => a.config.model = Some(value("--model")?),
            "--videoformat" => {
                a.config.video_format =
                    mimic_core::frame::VideoStandard::from_arg(&value("--videoformat")?)?;
            }
            "--prg" => a.prg = Some(value("--prg")?),
            "--record" => a.record = Some(value("--record")?),
            "--record-tracks" => {
                let v = value("--record-tracks")?;
                a.record_tracks = mimic_record::Tracks::parse(&v)
                    .ok_or_else(|| format!("bad --record-tracks '{v}' (av, video, audio)"))?;
            }
            "--disk" => a.disk.push(value("--disk")?),
            "--sd" => a.sd = Some(value("--sd")?),
            "--usb" => a.usb.push(value("--usb")?),
            "--tape" => a.tape = Some(value("--tape")?),
            "--cart" => a.cart = Some(value("--cart")?),
            "--cart-write" => a.cart_write = true,
            "--overlay" => a.overlay = Some(value("--overlay")?),
            "--footer" => a.footer = true,
            "--no-panel" => a.panel = false,
            "--media-panel" => a.media_panel = true,
            "--net" => {
                a.net_off = match value("--net")?.as_str() {
                    "on" => false,
                    "off" => true,
                    other => return Err(format!("--net on|off, got '{other}'")),
                }
            }
            "--uci-dir" => a.uci_dir = Some(PathBuf::from(value("--uci-dir")?)),
            "--printer-dir" => a.printer_dir = Some(PathBuf::from(value("--printer-dir")?)),
            "--host-printer" => a.host_printer = Some(value("--host-printer")?),
            "--uci-mount" => a
                .uci_mounts
                .push(media_backends::parse_mount(&value("--uci-mount")?)?),
            "--sd2iec-dir" => a
                .uci_mounts
                .push(("SD2IEC".into(), PathBuf::from(value("--sd2iec-dir")?))),
            "--joyport" => {
                let v = value("--joyport")?;
                let n = v
                    .parse::<u8>()
                    .ok()
                    .filter(|&n| n >= 1)
                    .ok_or_else(|| format!("--joyport {v}: a port number from 1"))?;
                a.joyport = Some(n - 1);
            }
            "--joykeys" => {
                let v = value("--joykeys")?;
                a.joykeys = Some(
                    JoyKeys::from_name(&v)
                        .ok_or_else(|| format!("--joykeys {v}: cursor, numpad or off"))?,
                );
            }
            "--autostart" => {
                a.config.options.insert("autostart".into(), "on".into());
            }
            "--rom-dir" => a.rom_dir = Some(value("--rom-dir")?.into()),
            "--rom" => {
                let kv = value("--rom")?;
                let (k, v) = kv
                    .split_once('=')
                    .ok_or_else(|| format!("--rom expects ROLE=FILE, got '{kv}'"))?;
                a.rom.push((k.into(), v.into()));
            }
            "--warp-load" => {
                a.no_warp_load = match value("--warp-load")?.as_str() {
                    "on" => false,
                    "off" => true,
                    v => return Err(format!("--warp-load {v}: on or off")),
                };
            }
            "--speed" => {
                let v = value("--speed")?;
                let times: i32 = if v == "warp" {
                    footer::WARP
                } else {
                    v.parse()
                        .map_err(|_| format!("--speed {v}: 1 to 10, -2 to -4 or warp"))?
                };
                a.speed = Some(times);
            }
            "--option" => {
                let kv = value("--option")?;
                let (k, v) = kv
                    .split_once('=')
                    .ok_or_else(|| format!("--option expects KEY=VALUE, got '{kv}'"))?;
                a.config.options.insert(k.into(), v.into());
            }
            "--crt" => a.crt = Some(value("--crt")?),
            "--glass" => {
                let v = value("--glass")?;
                a.look.glass = Some(
                    v.parse::<f32>()
                        .ok()
                        .filter(|g| (0.0..=1.0).contains(g))
                        .ok_or_else(|| format!("--glass {v}: 0 to 1"))?,
                );
            }
            "--vector-color" => {
                let v = value("--vector-color")?;
                a.look.vector_color = Some(VectorColor::parse(&v).ok_or_else(|| {
                    format!(
                        "--vector-color {v}: {}",
                        VectorColor::ALL.map(VectorColor::name).join(", ")
                    )
                })?);
            }
            "--afterglow" => {
                let v = value("--afterglow")?;
                a.look.afterglow_ms = Some(video_crt::beam::afterglow_ms(&v).ok_or_else(|| {
                    format!("--afterglow {v}: off, short, medium, long or milliseconds")
                })?);
            }
            "--glass-camera" => {
                let v = value("--glass-camera")?;
                a.look.camera =
                    Some(v.parse().map_err(|_| {
                        format!("--glass-camera {v}: a camera number, 0 = the first")
                    })?);
            }
            "--deinterlace" => {
                let v = value("--deinterlace")?;
                a.deinterlace = match v.as_str() {
                    "weave" => Deinterlace::Weave,
                    "bob" => Deinterlace::Bob,
                    _ => return Err(format!("--deinterlace {v}: weave or bob")),
                };
            }
            "--cheats" => a.cheats_dir = Some(PathBuf::from(value("--cheats")?)),
            "--cheat" => a.cheat.push(value("--cheat")?),
            "--input" => a.input = Some(PathBuf::from(value("--input")?)),
            "--rewind-mb" => {
                let v = value("--rewind-mb")?;
                a.rewind_mb = v.parse().map_err(|_| format!("bad --rewind-mb '{v}'"))?;
            }
            "--scale" => {
                let v = value("--scale")?;
                a.scale = v.parse().map_err(|_| format!("bad scale '{v}'"))?;
            }
            flag @ ("--debug" | "--vice" | "--preview") => {
                let default = match flag {
                    "--debug" => DEFAULT_DEBUG_ADDR,
                    "--vice" => DEFAULT_VICE_ADDR,
                    _ => DEFAULT_PREVIEW_ADDR,
                };
                let addr = match it.peek() {
                    Some(v) if !v.starts_with("--") => it.next().unwrap_or_default(),
                    _ => default.to_string(),
                };
                let addr: SocketAddr = addr
                    .parse()
                    .map_err(|_| format!("bad {flag} address '{addr}'"))?;
                match flag {
                    "--debug" => a.debug = Some(addr),
                    "--vice" => a.vice = Some(addr),
                    _ => a.preview = Some(addr),
                }
            }
            "--help" | "-h" => return Ok(None),
            "--version" | "-V" => {
                println!("{}", mimic_core::version::banner());
                std::process::exit(0);
            }
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    if a.vice.is_some() && a.debug.is_none() {
        a.debug = DEFAULT_DEBUG_ADDR.parse().ok();
    }
    Ok(Some(a))
}

/// What the command line and the console panel set over the monitor
/// profile's own: the front glass (`--glass`, `--glass-camera`) and a vector
/// display's line colour and afterglow (`--vector-color`, `--afterglow`, the
/// panel's LINE COLOR and AFTERGLOW switches).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Look {
    glass: Option<f32>,
    camera: Option<u32>,
    vector_color: Option<VectorColor>,
    afterglow_ms: Option<f32>,
}

impl Look {
    /// With a camera and nothing said about the glass: this much.
    const WITH_CAMERA: f32 = 0.3;

    /// The profile as the command line and the panel want it.
    fn apply(self, mut profile: Profile) -> Profile {
        if let Some(g) = self.glass {
            profile.glass = g;
        } else if self.camera.is_some() && profile.glass <= 0.0 {
            profile.glass = Self::WITH_CAMERA;
        }
        if let Some(c) = self.vector_color {
            profile.vector_color = c;
        }
        if let Some(ms) = self.afterglow_ms {
            profile.phosphor_ms = ms;
        }
        profile
    }
}

/// A `--crt` profile file, re-read when it changes so a profile can be
/// edited live. Polled from the window side about once a second; the
/// emulation never waits for it.
struct CrtWatch {
    path: PathBuf,
    modified: Option<std::time::SystemTime>,
    checked: std::time::Instant,
}

impl CrtWatch {
    fn new(path: PathBuf) -> Self {
        Self {
            modified: Self::modified(&path),
            path,
            checked: std::time::Instant::now(),
        }
    }

    fn modified(path: &Path) -> Option<std::time::SystemTime> {
        std::fs::metadata(path).and_then(|m| m.modified()).ok()
    }

    /// The profile again when the file changed since the last look (at most
    /// one look a second).
    fn poll(&mut self) -> Option<Result<Profile, String>> {
        if self.checked.elapsed() < std::time::Duration::from_secs(1) {
            return None;
        }
        self.checked = std::time::Instant::now();
        let modified = Self::modified(&self.path);
        if modified.is_none() || modified == self.modified {
            return None;
        }
        self.modified = modified;
        Some(load_profile(&self.path.to_string_lossy()))
    }
}

fn load_profile(name: &str) -> Result<Profile, String> {
    if let Some(p) = Profile::preset(name) {
        return Ok(p);
    }
    let text =
        std::fs::read_to_string(name).map_err(|_| format!("unknown monitor profile '{name}'"))?;
    Profile::from_toml(&text).map_err(|e| format!("{name}: {e}"))
}

fn insert(m: &mut dyn Machine, kind: MediaKind, path: &str) -> Result<(), String> {
    let slot: SlotId = m
        .media_slots()
        .into_iter()
        .find(|s| s.kind == kind)
        .map(|s| s.id)
        .ok_or_else(|| format!("no slot for {kind:?} media (DOS ROM missing?)"))?;
    insert_into(m, slot, path)
}

fn insert_into(m: &mut dyn Machine, slot: SlotId, path: &str) -> Result<(), String> {
    let media = media_backends::image::open(Path::new(path)).map_err(|e| format!("{path}: {e}"))?;
    m.media_slot(slot)
        .ok_or("no such slot")?
        .insert(media)
        .map_err(|e| format!("{path}: {e}"))
}

fn build_machine(args: &mut Args) -> Result<Box<dyn Machine>, String> {
    let specs = media_backends::roms::specs(&args.machine);
    let explicit: Vec<(String, Vec<u8>)> = args
        .rom
        .iter()
        .map(|(role, path)| {
            std::fs::read(path)
                .map(|d| (role.clone(), d))
                .map_err(|e| format!("--rom {role}={path}: {e}"))
        })
        .collect::<Result<_, _>>()?;
    // the ROMs given one by one (--rom) first: the folder is only read for the roles still missing, so a
    // machine whose ROM the folder names otherwise starts with --rom alone (as with mimic-headless)
    args.config.roms.extend(explicit.iter().cloned());
    let missing = specs.iter().any(|s| !args.config.roms.contains_key(s.role));
    if missing && !args.config.options.contains_key("roms") {
        let dir = args.rom_dir.clone().or_else(media_backends::roms::env_dir);
        match dir {
            Some(dir) => {
                let found =
                    media_backends::roms::load(&dir, &args.machine).map_err(|e| e.to_string())?;
                for (role, data) in found {
                    args.config.roms.entry(role).or_insert(data);
                }
            }
            // Machines whose ROMs are all optional (the SNES's sound boot
            // ROM) run without a ROM folder.
            // Single ROM files (--rom) without a folder: just those.
            None if specs.iter().all(|s| s.optional) || !explicit.is_empty() => {}
            None => {
                return Err(
                    "put the machine's ROMs in ~/.mimic/roms, or set EMU_ROM_DIR or --rom-dir"
                        .into(),
                )
            }
        }
    }
    let mut m = mimic_machines::registry()
        .create(&args.machine, &args.config)
        .map_err(|e| e.to_string())?;
    // Network and folder for the devices that reach outside (UCI, WiC64),
    // in a journal the debugger's recordings carry.
    // With the Ultimate command interface the folders are there from the
    // start (otherwise they appear on the first write).
    let uci_dir = args
        .uci_dir
        .clone()
        .unwrap_or_else(media_backends::default_uci_dir);
    if args.config.options.get("uci").is_some_and(|v| v == "on") {
        media_backends::create_host_folders(Some(&uci_dir), &args.uci_mounts)?;
    }
    media_backends::create_sd2iec_folder(&args.config.options, &mut args.uci_mounts)?;
    let printer = media_backends::host_print::PrinterOutput::for_options(
        args.config.options.get("printer").map(String::as_str),
        args.printer_dir.clone(),
        args.host_printer.clone(),
    );
    let journal = media_backends::host_journal_with_printer(
        !args.net_off,
        Some(uci_dir),
        &args.uci_mounts,
        printer,
    )?;
    m.attach_host(journal.services());
    args.host_journal = Some(journal);
    if let Some(p) = &args.prg {
        insert(m.as_mut(), MediaKind::Program, p)?;
    }
    // Each --disk goes into the next drive; the rest wait for Ctrl+D in
    // the first drive's swap list.
    if !args.disk.is_empty() {
        let drives: Vec<SlotId> = m
            .media_slots()
            .into_iter()
            .filter(|s| s.kind == MediaKind::Disk)
            .map(|s| s.id)
            .collect();
        if drives.is_empty() {
            return Err(format!(
                "{} has no disk drive (DOS ROM missing?)",
                args.machine
            ));
        }
        // A drive that refuses an image's format (a Mac floppy drive and a
        // hard disk image) passes it on to the next free one.
        let mut free = drives.clone();
        for path in args.disk.iter().take(drives.len()) {
            let mut first_err = None;
            let pos = free
                .iter()
                .position(|&slot| match insert_into(m.as_mut(), slot, path) {
                    Ok(()) => {
                        args.mounted.push((slot.0, path.clone()));
                        true
                    }
                    Err(e) => {
                        first_err.get_or_insert(e);
                        false
                    }
                });
            match pos {
                Some(i) => {
                    free.remove(i);
                }
                None => return Err(first_err.unwrap_or_else(|| format!("{path}: no free drive"))),
            }
        }
        args.disk_swap = std::iter::once(args.disk[0].clone())
            .chain(args.disk.iter().skip(drives.len()).cloned())
            .collect();
    }
    media_backends::block::insert_all(m.as_mut(), &args.machine, args.sd.as_deref(), &args.usb)?;
    if let Some(t) = &args.tape {
        let slot = m
            .media_slots()
            .into_iter()
            .find(|s| s.kind == MediaKind::Tape)
            .map(|s| s.id)
            .ok_or_else(|| format!("{} has no datasette", args.machine))?;
        let media = media_backends::image::open_tape(Path::new(t), &args.machine)
            .map_err(|e| format!("{t}: {e}"))?;
        m.media_slot(slot)
            .ok_or("no such slot")?
            .insert(media)
            .map_err(|e| format!("{t}: {e}"))?;
        args.mounted.push((slot.0, t.clone()));
    }
    if let Some(c) = &args.cart {
        let slot = m
            .media_slots()
            .into_iter()
            .find(|s| s.kind == MediaKind::Cartridge)
            .map(|s| s.id)
            .ok_or_else(|| format!("{} has no expansion port", args.machine))?;
        let media =
            media_backends::image::open_cart(Path::new(c)).map_err(|e| format!("{c}: {e}"))?;
        m.media_slot(slot)
            .ok_or("no such slot")?
            .insert(media)
            .map_err(|e| format!("{c}: {e}"))?;
        args.mounted.push((slot.0, c.clone()));
        media_backends::image::attach_battery_ram(m.as_mut(), Path::new(c))
            .map_err(|e| format!("{c}: battery RAM file: {e}"))?;
    }
    Ok(m)
}

fn gamepad_button(b: gilrs::Button) -> Option<Button> {
    use gilrs::Button as G;
    Some(match b {
        G::South => Button::South,
        G::East => Button::East,
        G::West => Button::West,
        G::North => Button::North,
        G::LeftTrigger => Button::LeftShoulder,
        G::RightTrigger => Button::RightShoulder,
        G::Select => Button::Select,
        G::Start => Button::Start,
        G::DPadUp => Button::DPadUp,
        G::DPadDown => Button::DPadDown,
        G::DPadLeft => Button::DPadLeft,
        G::DPadRight => Button::DPadRight,
        _ => return None,
    })
}

struct App {
    title: String,
    /// What the title bar shows now (title plus stop status).
    shown_title: String,
    profile: Profile,
    /// The `--crt` file to re-read when it changes.
    crt_watch: Option<CrtWatch>,
    look: Look,
    scale: u32,
    shared: Arc<Shared>,
    input: Sender<HostEvent>,
    gilrs: Option<gilrs::Gilrs>,
    /// Which host gamepad is pad 0, 1 … (by first use, [`pads`]).
    pads: pads::PadSlots,
    window: Option<Arc<Window>>,
    /// The render thread, once there is a window.
    render: Option<Renderer>,
    error: Option<String>,
    /// A shift key is down (Shift+Alt+arrows open the panels).
    shift: bool,
    /// A port device wants the host mouse.
    wants_mouse: bool,
    /// A light pen or light gun is plugged in: the pointer over the picture
    /// aims it (no capture), with these buttons (bit 0 left, bit 1 right).
    has_pad: bool,
    wants_pointer: bool,
    pointer_buttons: u8,
    /// The host mouse is captured for the machine.
    mouse_captured: bool,
    /// Host mouse buttons while captured (bit 0 left, bit 1 right).
    mouse_buttons: u8,
    /// The left Ctrl key is down without AltGr: the emulator's hotkeys
    /// (Ctrl+Space = status footer, Ctrl+D, Ctrl+R …). The right Ctrl
    /// and AltGr (which Windows sends with a left Ctrl of its own) stay
    /// keys of the machine, e.g. the Spectrum's SYMBOL SHIFT.
    ctrl: bool,
    /// The left Ctrl key is down.
    ctrl_left: bool,
    /// AltGr (right Alt) is down.
    alt_gr: bool,
    /// The left Alt key is down (Shift+Alt+← / → open and close the panels).
    alt_left: bool,
    /// The Space of a Ctrl+Space is down; its release is not sent either.
    swallow_space: bool,
    footer_on: bool,
    /// The arrow of a Shift+Alt+← / → is down; its release is not sent
    /// either.
    swallow_arrow: bool,
    swallow_i: bool,
    /// The D of a Ctrl+D is down; its release is not sent either.
    swallow_d: bool,
    swallow_v: bool,
    /// Text taken from the clipboard, waiting for Ctrl to go up.
    pending_paste: Option<String>,
    /// The media side panel is open.
    side_open: bool,
    /// Its clickable areas and left edge (window pixels); width 0: none.
    side_hits: Vec<side::Hit>,
    side_left: f64,
    side_width: u32,
    /// Lines scrolled off its top, and how many can be.
    side_scroll: usize,
    side_max_scroll: usize,
    /// The picture last sent, to send only a changed one.
    side_shown: Vec<u8>,
    /// The R of a Ctrl+R is held (rewinding); its release is not sent either.
    swallow_r: bool,
    /// The console panel at the left edge is open.
    panel_on: bool,
    /// Its clickable areas (rows as shown), row height, width (0: not
    /// drawn yet) and where its handle starts (window pixels).
    panel_hits: Vec<panel::Hit>,
    panel_row: f64,
    panel_width: u32,
    panel_handle_x0: f64,
    /// Lines scrolled off its top, and how many can be.
    panel_scroll: usize,
    panel_max_scroll: usize,
    /// The picture last sent, to send only a changed one.
    panel_shown: Vec<u8>,
    /// The top of the strip under the picture (the footer), window pixels.
    strip_top: f64,
    /// The panel button held with the mouse.
    panel_held: Option<u16>,
    /// Host pointer in window pixels, while over the window.
    cursor: Option<(f64, f64)>,
    /// Captured mouse movement summed since the capture (footer).
    mouse_sum: (i32, i32),
    /// The footer's speed slider and the footer's top (window pixels),
    /// while the footer is shown.
    speed_slider: Option<footer::Slider>,
    /// The footer's snapshot button, while the footer is shown.
    snapshot_button: Option<footer::Button>,
    /// The footer's record button, likewise.
    record_button: Option<footer::Button>,
    /// The E of a Ctrl+E is down; its release is not sent either.
    swallow_e: bool,
    footer_top: f64,
    /// The slider's knob is being dragged.
    speed_drag: bool,
    /// The started machine's thread and servers (none while the picker
    /// shows).
    running: Option<Running>,
    /// The profile picker, while no machine runs yet.
    picker: Option<picker::Picker>,
    /// The command line, for starting a picked profile.
    raw_args: Vec<String>,
}

/// What must be shut down when the window closes.
struct Running {
    emu: std::thread::JoinHandle<()>,
    /// The sound output; playing stops when it is dropped.
    _audio: Option<cpal::Stream>,
    server: Option<DebugServer>,
    preview: Option<PreviewServer>,
}

/// A started machine: what the window needs.
struct Started {
    title: String,
    profile: Profile,
    /// `--crt` named a profile file (not a preset).
    crt_file: Option<PathBuf>,
    look: Look,
    scale: u32,
    shared: Arc<Shared>,
    input: Sender<HostEvent>,
    wants_mouse: bool,
    wants_pointer: bool,
    /// The machine has a gamepad joystick (the panel offers PAD FIRE).
    has_pad: bool,
    footer: bool,
    panel: bool,
    media_panel: bool,
    running: Running,
}

impl App {
    /// The window size for the first frame waiting (through the monitor
    /// profile, at the largest scale up to `--scale` that fits the screen).
    fn window_size(&mut self, event_loop: &ActiveEventLoop) -> (u32, u32) {
        // Size from the machine's first frame through the monitor profile,
        // at the largest scale up to `--scale` that fits the screen (90 % of
        // its height); a picture too tall even at scale 1 (the Vectrex's)
        // gets a proportionally smaller window.
        let screen_h = event_loop
            .primary_monitor()
            .map(|m| m.size().to_logical::<f64>(m.scale_factor()).height * 0.9);
        let first = self
            .shared
            .frames
            .lock()
            .ok()
            .and_then(|q| q.front().map(|f| (f.width, f.height, f.signal)));
        let size = match first {
            Some((width, height, signal)) => {
                let r = mimic_core::FrameRef {
                    width,
                    height,
                    pixels: mimic_core::frame::PixelData::Rgb(&[]),
                    luma_chroma: None,
                    signal,
                };
                if let Some(max_h) = screen_h {
                    while self.scale > 1 && f64::from(height * self.scale) > max_h {
                        self.scale -= 1;
                    }
                }
                let (w, h) = video_crt::cpu::output_size(&r, &self.profile, self.scale);
                match screen_h {
                    Some(max_h) if f64::from(h) > max_h => {
                        let k = max_h / f64::from(h);
                        (
                            (f64::from(w) * k).round() as u32,
                            (f64::from(h) * k).round() as u32,
                        )
                    }
                    _ => (w, h),
                }
            }
            None => (768, 576),
        };
        // The side panels take their width next to the picture.
        let mut size = size;
        let scale = event_loop
            .primary_monitor()
            .map_or(1.0, |m| m.scale_factor());
        let font = footer::font_size(scale);
        let left = if self.panel_on {
            panel::open_width(font)
        } else {
            panel::handle_width(font)
        };
        size.0 += (f64::from(left) / scale).round() as u32;
        if self.shared.has_media.load(Ordering::Relaxed) {
            let width = if self.side_open {
                side::open_width(font)
            } else {
                side::handle_width(font)
            };
            size.0 += (f64::from(width) / scale).round() as u32;
        }
        size
    }

    /// Lock emulation to the display when its refresh matches the
    /// machine's frame rate.
    fn lock_display(&mut self, window: &Window) {
        // Lock emulation to the display when its refresh matches the
        // machine's frame rate within 1 % (the audio rate control absorbs
        // the difference); otherwise run on the wall clock.
        let machine_hz = self.shared.frames.lock().ok().and_then(|q| {
            q.front().map(|f| {
                let s = f.signal;
                f64::from(s.pixel_clock_hz)
                    / (f64::from(s.lines_per_field) * f64::from(s.total_pixels)).max(1.0)
            })
        });
        let display_hz = window
            .current_monitor()
            .and_then(|m| m.refresh_rate_millihertz())
            .map(|mhz| f64::from(mhz) / 1000.0);
        if let (Some(machine), Some(display)) = (machine_hz, display_hz) {
            let locked = (display / machine - 1.0).abs() < 0.01;
            if locked {
                let nominal = (1e9 / display) as u64;
                self.shared
                    .nominal_period_ns
                    .store(nominal, Ordering::Relaxed);
                self.shared
                    .display_period_ns
                    .store(nominal, Ordering::Relaxed);
            }
            eprintln!(
                "display {display:.2} Hz, machine {machine:.2} Hz: {}",
                if locked {
                    "emulating at the display rate (smooth)"
                } else {
                    "wall clock (rates differ: motion is uneven unless the display runs at the machine's rate)"
                }
            );
        }
    }

    /// Start the machine of a picked profile in this window.
    fn pick(&mut self, index: usize, event_loop: &ActiveEventLoop) {
        let Some(name) = self
            .picker
            .as_ref()
            .and_then(|p| p.entries.get(index))
            .map(|(n, _)| n.clone())
        else {
            return;
        };
        let mut argv = self.raw_args.clone();
        argv.extend(["--profile".to_string(), name.clone()]);
        let started = start_from(&argv);
        match started {
            Ok(Some(st)) => self.attach(st, event_loop),
            Ok(None) => {}
            Err(e) => {
                if let Some(p) = &mut self.picker {
                    p.error = Some(format!("{name}: {e}"));
                }
                self.show_picker();
            }
        }
    }

    /// Take over a started machine: its frames, input and window size.
    fn attach(&mut self, st: Started, event_loop: &ActiveEventLoop) {
        self.title = st.title;
        self.profile = st.profile;
        self.crt_watch = st.crt_file.map(CrtWatch::new);
        self.look = st.look;
        self.scale = st.scale;
        self.shared = st.shared;
        self.input = st.input;
        self.wants_mouse = st.wants_mouse;
        self.wants_pointer = st.wants_pointer;
        self.has_pad = st.has_pad;
        self.pointer_buttons = 0;
        self.footer_on = st.footer;
        self.panel_on = st.panel;
        self.side_open = st.media_panel;
        // A new render thread has none of the panels' pictures yet.
        self.panel_shown.clear();
        self.side_shown.clear();
        self.running = Some(st.running);
        self.picker = None;
        let size = self.window_size(event_loop);
        if let Some(w) = self.window.clone() {
            let _ = w.request_inner_size(winit::dpi::LogicalSize::new(size.0, size.1));
            self.render = None;
            match Renderer::start(
                w.clone(),
                self.profile.clone(),
                self.shared.clone(),
                self.scale,
                self.look.camera,
            ) {
                Ok(r) => self.render = Some(r),
                Err(e) => {
                    self.error = Some(e);
                    event_loop.exit();
                    return;
                }
            }
            self.lock_display(&w);
        }
    }

    /// Put the picker's picture up.
    fn show_picker(&self) {
        if let (Some(p), Ok(mut q)) = (&self.picker, self.shared.frames.lock()) {
            q.clear();
            q.push_back(p.frame());
        }
        self.shared.wake_render();
    }

    /// The picker row under the pointer.
    fn picker_row(&self) -> Option<usize> {
        let (x, y) = self.cursor?;
        let (_, fy) = self.render.as_ref()?.frame_pos(x, y)?;
        self.picker.as_ref()?.row_at(fy)
    }

    /// Is the pointer over the console panel (handle included)?
    fn over_panel_area(&self) -> bool {
        self.panel_width > 0
            && self
                .cursor
                .is_some_and(|(x, y)| x < f64::from(self.panel_width) && y < self.strip_top)
    }

    /// Is the pointer over the console panel's handle?
    fn over_panel_handle(&self) -> bool {
        self.over_panel_area() && self.cursor.is_some_and(|(x, _)| x >= self.panel_handle_x0)
    }

    /// The panel control under the pointer, if the panel is open.
    fn over_panel(&self) -> Option<panel::Hit> {
        let (x, y) = self.cursor?;
        if !self.panel_on || !self.over_panel_area() {
            return None;
        }
        let row = (y / self.panel_row) as usize;
        panel::hit(&self.panel_hits, row, x as usize)
    }

    /// Open or close the console panel; the window grows to the left by
    /// what the panel takes, so the picture keeps its size and its place
    /// on the screen.
    fn toggle_panel(&mut self) {
        self.panel_on = !self.panel_on;
        self.shared.panel_on.store(self.panel_on, Ordering::Relaxed);
        let Some(window) = self.window.clone() else {
            return;
        };
        let font = footer::font_size(window.scale_factor());
        let extra = panel::open_width(font) - panel::handle_width(font);
        let size = window.inner_size();
        let (width, shift) = if self.panel_on {
            (size.width + extra, -(extra as i32))
        } else {
            let width = size.width.saturating_sub(extra);
            (width, (size.width - width) as i32)
        };
        // A maximised or full-screen window keeps its place.
        if !window.is_maximized() && window.fullscreen().is_none() {
            if let Ok(pos) = window.outer_position() {
                window.set_outer_position(winit::dpi::PhysicalPosition::new(pos.x + shift, pos.y));
            }
        }
        let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(width, size.height));
    }

    /// Is the pointer over the footer's speed slider?
    fn over_speed(&self) -> bool {
        match (self.cursor, self.speed_slider) {
            (Some((x, y)), Some(s)) => self.footer_on && y >= self.footer_top && s.contains(x),
            _ => false,
        }
    }

    /// Is the pointer over the footer's snapshot button?
    fn over_snapshot(&self) -> bool {
        match (self.cursor, self.snapshot_button) {
            (Some((x, y)), Some(b)) => self.footer_on && y >= self.footer_top && b.contains(x),
            _ => false,
        }
    }

    /// Is the pointer over the footer's record button?
    fn over_record(&self) -> bool {
        match (self.cursor, self.record_button) {
            (Some((x, y)), Some(b)) => self.footer_on && y >= self.footer_top && b.contains(x),
            _ => false,
        }
    }

    /// Set the speed from the pointer's column on the slider.
    fn speed_from_pointer(&self) {
        if let (Some((x, _)), Some(s)) = (self.cursor, self.speed_slider) {
            self.shared
                .speed
                .store(s.step_at(x) as u8, Ordering::Relaxed);
        }
    }

    /// Take the clipboard's text for the machine to type (Ctrl+V, PASTE).
    /// It waits in `pending_paste` until Ctrl is up again: held down it
    /// would turn the first characters into the machine's control codes.
    fn paste_clipboard(&mut self) {
        let text = arboard::Clipboard::new().and_then(|mut c| c.get_text());
        match text {
            Ok(text) if !text.is_empty() => self.pending_paste = Some(text),
            Ok(_) => self.say("paste: the clipboard is empty"),
            Err(e) => self.say(&format!("paste: {e}")),
        }
    }

    /// Hand the text taken from the clipboard to the emulation thread.
    fn send_paste(&mut self) {
        if let Some(text) = self.pending_paste.take() {
            if let Ok(mut p) = self.shared.paste.lock() {
                *p = Some(text);
            }
        }
    }

    /// A line for the footer's status.
    fn say(&self, text: &str) {
        *self.shared.status.lock().unwrap_or_else(|p| p.into_inner()) = Some(text.into());
    }

    fn panel_send(&mut self, id: u16, value: u8) {
        if id == panel::PAUSE {
            // A press toggles; the release is nothing.
            if value != 0 {
                self.shared.pause_toggle.store(true, Ordering::Relaxed);
            }
            return;
        }
        if id == panel::JOY_KEYS {
            self.shared.joy_keys.store(value, Ordering::Relaxed);
            return;
        }
        if id == panel::JOY_PORT {
            self.shared.joy_port.store(value, Ordering::Relaxed);
            return;
        }
        if id == panel::LINE_COLOR || id == panel::AFTERGLOW {
            if id == panel::LINE_COLOR {
                self.look.vector_color = VectorColor::ALL.get(usize::from(value)).copied();
            } else {
                self.look.afterglow_ms = video_crt::beam::AFTERGLOW
                    .get(usize::from(value))
                    .map(|(_, ms)| *ms);
            }
            self.set_look();
            return;
        }
        if id == panel::PAD_FIRE {
            self.shared.pad_fire.store(value, Ordering::Relaxed);
            return;
        }
        if id == panel::SAVE_MAPPING {
            if value != 0 {
                self.shared.save_mapping.store(true, Ordering::Relaxed);
            }
            return;
        }
        if id == panel::PASTE {
            if value != 0 {
                self.paste_clipboard();
                self.send_paste();
            }
            return;
        }
        if (panel::OVERLAY_BASE..panel::CHEAT_BASE).contains(&id) {
            let i = usize::from(id - panel::OVERLAY_BASE);
            let wanted = self
                .shared
                .overlay_list
                .lock()
                .ok()
                .and_then(|l| l.get(i).map(|(id, _)| id.clone()));
            if let (Some(wanted), Ok(mut on)) = (wanted, self.shared.overlays_on.lock()) {
                on.retain(|o| *o != wanted);
                if value == 1 {
                    on.push(wanted);
                }
            }
            return;
        }
        if id >= panel::CHEAT_BASE {
            let i = usize::from(id - panel::CHEAT_BASE);
            let row = self
                .shared
                .cheats
                .lock()
                .ok()
                .and_then(|c| c.get(i).cloned());
            if let (Some(row), Ok(mut clicks)) = (row, self.shared.cheat_clicks.lock()) {
                clicks.push((row.id, value == 1));
            }
            return;
        }
        if let Ok(mut e) = self.shared.panel_events.lock() {
            e.push((id, value));
        }
    }

    fn capture_mouse(&mut self, on: bool) {
        let Some(w) = &self.window else { return };
        if on {
            let grabbed = w
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| w.set_cursor_grab(CursorGrabMode::Confined));
            if grabbed.is_err() {
                return;
            }
        } else {
            let _ = w.set_cursor_grab(CursorGrabMode::None);
        }
        w.set_cursor_visible(!on);
        self.mouse_captured = on;
        self.mouse_buttons = 0;
        self.mouse_sum = (0, 0);
    }

    /// Where the pointer is over the picture (frame pixels) and its
    /// buttons, for a light pen or light gun.
    fn send_pointer(&self) {
        let pos = self
            .cursor
            .and_then(|(x, y)| self.render.as_ref()?.frame_pos(x, y))
            .map(|(x, y)| (x.min(0xfffe) as u16, y.min(0xfffe) as u16));
        let _ = self.input.send(HostEvent::Pointer {
            pos,
            buttons: self.pointer_buttons,
        });
    }

    fn send_mouse(&self, dx: i16, dy: i16) {
        let _ = self.input.send(HostEvent::Mouse {
            dx,
            dy,
            buttons: self.mouse_buttons,
        });
    }
}

impl App {
    /// The panel changed the look: the profile with it, for the render
    /// thread.
    fn set_look(&mut self) {
        let p = self.look.apply(self.profile.clone());
        if let Some(r) = &self.render {
            r.set_profile(p.clone());
        }
        self.profile = p;
    }

    /// Live profile editing: take over the `--crt` file when it changed.
    fn reload_crt_profile(&mut self) {
        match self.crt_watch.as_mut().and_then(CrtWatch::poll) {
            Some(Ok(p)) => {
                let p = self.look.apply(p);
                eprintln!("monitor profile '{}' reloaded", p.name);
                if let Some(r) = &self.render {
                    r.set_profile(p.clone());
                }
                self.profile = p;
            }
            // Keep the last good profile while the file does not parse.
            Some(Err(e)) => eprintln!("monitor profile: {e}"),
            None => {}
        }
    }

    /// Is the pointer over the side panel?
    fn over_side(&self) -> bool {
        self.side_width > 0
            && self
                .cursor
                .is_some_and(|(x, y)| x >= self.side_left && y < self.strip_top)
    }

    /// Open or close the side panel; the window grows by what the panel
    /// takes, so the picture keeps its size.
    fn toggle_side(&mut self) {
        self.side_open = !self.side_open;
        let Some(window) = self.window.clone() else {
            return;
        };
        let font = footer::font_size(window.scale_factor());
        let extra = side::open_width(font) - side::handle_width(font);
        let size = window.inner_size();
        let width = if self.side_open {
            size.width + extra
        } else {
            size.width.saturating_sub(extra)
        };
        let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(width, size.height));
    }

    /// A click on the side panel.
    fn side_click(&mut self) {
        let Some((x, y)) = self.cursor else { return };
        let action = side::hit(&self.side_hits, (x - self.side_left) as usize, y as usize);
        let command = match action {
            Some(side::Action::Toggle) => return self.toggle_side(),
            Some(side::Action::Mount(slot, kind)) => return self.choose_image(slot, kind),
            Some(side::Action::Eject(slot)) => emu::MediaCommand::Eject { slot },
            Some(side::Action::Save(slot)) => emu::MediaCommand::Save { slot },
            Some(side::Action::Tape(slot, key)) => emu::MediaCommand::Tape { slot, key },
            Some(side::Action::Autostart(slot)) => {
                if let Ok(mut on) = self.shared.autostart_slots.lock() {
                    if !on.remove(&slot) {
                        on.insert(slot);
                    }
                }
                return;
            }
            None => return,
        };
        if let Ok(mut c) = self.shared.media_commands.lock() {
            c.push(command);
        }
    }

    /// The file dialog for a slot, on a thread of its own: the window and
    /// the machine go on meanwhile.
    fn choose_image(&self, slot: u8, kind: mimic_core::media::MediaKind) {
        if self.shared.dialog_open.swap(true, Ordering::Relaxed) {
            return;
        }
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let mut dialog = rfd::FileDialog::new()
                .set_title("Mount an image")
                .add_filter("images", side::extensions(kind))
                .add_filter("all files", &["*"]);
            if let Some(folder) = shared.last_folder.lock().ok().and_then(|f| f.clone()) {
                dialog = dialog.set_directory(folder);
            }
            let picked = dialog.pick_file();
            shared.dialog_open.store(false, Ordering::Relaxed);
            let Some(path) = picked else { return };
            if let Ok(mut folder) = shared.last_folder.lock() {
                *folder = path.parent().map(Path::to_path_buf);
            }
            if let Ok(mut c) = shared.media_commands.lock() {
                c.push(emu::MediaCommand::Mount {
                    slot,
                    kind,
                    path: path.to_string_lossy().into_owned(),
                });
            }
        });
    }

    /// Draw the side panel for the render thread, `rows` above the window's
    /// bottom.
    fn update_side(&mut self, window: &Window, rows: u32) {
        let Some(render) = &self.render else { return };
        if !self.shared.has_media.load(Ordering::Relaxed) {
            if self.side_width > 0 {
                render.set_side(None);
                self.side_width = 0;
            }
            return;
        }
        let font = footer::font_size(window.scale_factor());
        let size = window.inner_size();
        let height = size.height.saturating_sub(rows).max(1);
        let mut slots = self
            .shared
            .footer
            .lock()
            .map(|f| f.slots.clone())
            .unwrap_or_default();
        if let Ok(names) = self.shared.media_names.lock() {
            for s in &mut slots {
                s.file = names.get(&s.id).cloned();
            }
        }
        if let Ok(on) = self.shared.autostart_slots.lock() {
            for s in &mut slots {
                if let Some(a) = &mut s.autostart {
                    *a = on.contains(&s.id);
                }
            }
        }
        let p = side::render(&slots, self.side_open, self.side_scroll, height, font);
        self.side_hits = p.hits;
        self.side_max_scroll = p.max_scroll;
        self.side_scroll = self.side_scroll.min(p.max_scroll);
        self.side_width = p.width;
        self.side_left = f64::from(size.width.saturating_sub(p.width));
        if p.rgba != self.side_shown {
            self.side_shown.clone_from(&p.rgba);
            render.set_side(Some(Strip {
                rgba: p.rgba,
                width: p.width,
                rows: p.height,
            }));
        }
    }

    /// Draw the console panel at the left edge for the render thread,
    /// `rows` above the window's bottom: the machine's controls, then the
    /// frontend's own (PAUSE first), the cheats and the machine's lamps
    /// (an LED strip). Called every few milliseconds; the picture goes to
    /// the render thread only when it changed.
    fn update_left(&mut self, window: &Window, rows: u32) {
        let Some(render) = &self.render else { return };
        let mut controls = vec![panel::pause_control(
            self.shared.paused.load(Ordering::Relaxed),
        )];
        if let Ok(c) = self.shared.controls.lock() {
            controls.extend(c.iter().cloned());
        }
        controls.push(panel::joy_keys_control(
            self.shared.joy_keys.load(Ordering::Relaxed),
        ));
        let ports = self.shared.joy_ports.load(Ordering::Relaxed);
        if ports > 1 {
            controls.push(panel::joy_port_control(
                ports,
                self.shared.joy_port.load(Ordering::Relaxed),
            ));
        }
        if self.shared.vector_display.load(Ordering::Relaxed) {
            controls.push(panel::line_color_control(self.profile.vector_color));
            controls.push(panel::afterglow_control(self.profile.phosphor_ms));
        }
        if self.has_pad {
            controls.push(panel::pad_fire_control(
                self.shared.pad_fire.load(Ordering::Relaxed),
            ));
        }
        controls.push(panel::save_mapping_control());
        if self.shared.can_type.load(Ordering::Relaxed) {
            controls.push(panel::paste_control());
        }
        let mut items: Vec<panel::Item> = controls.iter().map(panel::Item::from).collect();
        if let (Ok(list), Ok(on)) = (
            self.shared.overlay_list.lock(),
            self.shared.overlays_on.lock(),
        ) {
            items.extend(
                list.iter()
                    .enumerate()
                    .map(|(i, (id, name))| panel::overlay_item(i, name, on.contains(id))),
            );
        }
        if let Ok(cheats) = self.shared.cheats.lock() {
            items.extend(cheats.iter().enumerate().map(|(i, c)| panel::Item {
                id: panel::CHEAT_BASE + i as u16,
                name: c.label.clone(),
                positions: vec!["OFF".into(), "ON".into()],
                value: u8::from(c.enabled),
            }));
        }
        let font = footer::font_size(window.scale_factor());
        let height = window.inner_size().height.saturating_sub(rows).max(1);
        // The machine's lamps, as the emulation last published them.
        let lights = self
            .shared
            .lights
            .lock()
            .map(|l| l.clone())
            .unwrap_or_default();
        let p = panel::render_side(
            &items,
            &lights,
            self.panel_on,
            self.panel_scroll,
            height,
            font,
        );
        self.panel_hits = p.hits;
        self.panel_max_scroll = p.max_scroll;
        self.panel_scroll = self.panel_scroll.min(p.max_scroll);
        self.panel_width = p.width;
        self.panel_handle_x0 = p.handle_x0 as f64;
        if p.rgba != self.panel_shown {
            self.panel_shown.clone_from(&p.rgba);
            render.set_left(Some(Strip {
                rgba: p.rgba,
                width: p.width,
                rows: p.height,
            }));
        }
    }

    /// Compose the panel and footer rows under the picture for the render
    /// thread and refresh the title bar.
    fn update_strip(&mut self) {
        self.reload_crt_profile();
        let Some(window) = self.window.clone() else {
            return;
        };
        let size = footer::font_size(window.scale_factor());
        let width = window.inner_size().width.max(1);
        let row = footer::height(size);
        // The strip under the picture: the footer.
        let mut strip = Vec::new();
        let mut rows = 0;
        if self.footer_on {
            let mouse = if self.mouse_captured {
                footer::Mouse::Captured(self.mouse_sum.0, self.mouse_sum.1)
            } else {
                self.cursor
                    .and_then(|(x, y)| self.render.as_ref()?.frame_pos(x, y))
                    .map_or(footer::Mouse::Outside, |(x, y)| footer::Mouse::At(x, y))
            };
            let info = self
                .shared
                .footer
                .lock()
                .map(|f| f.clone())
                .unwrap_or_default();
            let speed = usize::from(self.shared.speed.load(Ordering::Relaxed));
            let recording = self.shared.recording.load(Ordering::Relaxed);
            let (rgba, slider, button, record) = footer::render(
                &footer::segments(&info, mouse),
                speed,
                recording,
                width,
                size,
            );
            strip.extend_from_slice(&rgba);
            rows += row;
            self.speed_slider = Some(slider);
            self.snapshot_button = Some(button);
            self.record_button = Some(record);
        } else {
            self.speed_slider = None;
            self.snapshot_button = None;
            self.record_button = None;
            self.speed_drag = false;
        }
        if let Some(r) = &self.render {
            if rows == 0 {
                r.set_strip(None);
            } else {
                r.set_strip(Some(Strip {
                    rgba: strip,
                    width,
                    rows,
                }));
            }
        }
        let window_height = window.inner_size().height;
        self.strip_top = f64::from(window_height.saturating_sub(rows));
        self.panel_row = f64::from(row);
        self.footer_top = f64::from(window_height.saturating_sub(row));
        self.update_left(&window, rows);
        self.update_side(&window, rows);
        if let (Some(w), Ok(status)) = (&self.window, self.shared.status.lock()) {
            let title = match status.as_ref() {
                Some(s) => format!("{} — {s}", self.title),
                None => self.title.clone(),
            };
            if title != self.shown_title {
                w.set_title(&title);
                self.shown_title = title;
            }
        }
    }

    fn poll_gamepads(&mut self) {
        let Some(g) = &mut self.gilrs else { return };
        while let Some(ev) = g.next_event() {
            let id = usize::from(ev.id);
            // A device becomes a pad when it is first worked: gilrs also
            // counts HID devices that are no controller.
            let worked = match ev.event {
                gilrs::EventType::ButtonPressed(..) => true,
                gilrs::EventType::AxisChanged(_, v, _) => v.abs() >= pads::CLAIM_AXIS,
                _ => false,
            };
            let known = self.pads.slot(id, false).is_some();
            let Some(pad) = self.pads.slot(id, worked) else {
                continue;
            };
            if !known {
                eprintln!(
                    "gamepad {id} ({}) plays as pad {pad}",
                    g.gamepad(ev.id).name()
                );
            }
            let host = match ev.event {
                gilrs::EventType::ButtonPressed(b, _) => {
                    gamepad_button(b).map(|button| HostEvent::Button {
                        pad,
                        button,
                        down: true,
                    })
                }
                gilrs::EventType::ButtonReleased(b, _) => {
                    gamepad_button(b).map(|button| HostEvent::Button {
                        pad,
                        button,
                        down: false,
                    })
                }
                gilrs::EventType::AxisChanged(gilrs::Axis::LeftStickX, v, _) => {
                    Some(HostEvent::Axis {
                        pad,
                        axis: Axis::LeftX,
                        value: v,
                    })
                }
                // gilrs: up is positive; mimic-input: down is positive.
                gilrs::EventType::AxisChanged(gilrs::Axis::LeftStickY, v, _) => {
                    Some(HostEvent::Axis {
                        pad,
                        axis: Axis::LeftY,
                        value: -v,
                    })
                }
                gilrs::EventType::Connected => {
                    eprintln!("gamepad {pad} connected: {}", g.gamepad(ev.id).name());
                    None
                }
                gilrs::EventType::Disconnected => {
                    eprintln!("gamepad {pad} disconnected");
                    None
                }
                _ => None,
            };
            if let Some(h) = host {
                let _ = self.input.send(h);
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let size = self.window_size(event_loop);
        let attrs = Window::default_attributes()
            .with_title(&self.title)
            .with_window_icon(window_icon())
            .with_inner_size(winit::dpi::LogicalSize::new(size.0, size.1));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.error = Some(format!("window: {e}"));
                event_loop.exit();
                return;
            }
        };
        match Renderer::start(
            window.clone(),
            self.profile.clone(),
            self.shared.clone(),
            self.scale,
            self.look.camera,
        ) {
            Ok(r) => self.render = Some(r),
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
                return;
            }
        }
        if self.picker.is_none() {
            self.lock_display(&window);
        }
        self.window = Some(window);
    }

    fn device_event(&mut self, _el: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            if self.mouse_captured {
                let c = |v: f64| v.round().clamp(-32768.0, 32767.0) as i16;
                self.mouse_sum.0 = self.mouse_sum.0.wrapping_add(i32::from(c(dx)));
                self.mouse_sum.1 = self.mouse_sum.1.wrapping_add(i32::from(c(dy)));
                self.send_mouse(c(dx), c(dy));
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            // The profile picker: hover highlights, a click starts.
            WindowEvent::CursorMoved { position, .. } if self.picker.is_some() => {
                self.cursor = Some((position.x, position.y));
                let row = self.picker_row();
                if let Some(p) = &mut self.picker {
                    if p.hover != row {
                        p.hover = row;
                        self.show_picker();
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if self.picker.is_some() => {
                if let Some(i) = self.picker_row() {
                    self.pick(i, event_loop);
                }
            }
            WindowEvent::KeyboardInput { .. } if self.picker.is_some() => {}
            // The media side panel takes its clicks and the wheel.
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if !self.mouse_captured && self.over_side() => self.side_click(),
            WindowEvent::MouseWheel { delta, .. } if self.over_side() => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                    MouseScrollDelta::PixelDelta(p) => p.y / 20.0,
                };
                let down = (-lines * 2.0).round() as isize;
                self.side_scroll = self
                    .side_scroll
                    .saturating_add_signed(down)
                    .min(self.side_max_scroll);
            }
            WindowEvent::MouseWheel { delta, .. } if self.over_panel_area() => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                    MouseScrollDelta::PixelDelta(p) => p.y / 20.0,
                };
                let down = (-lines * 2.0).round() as isize;
                self.panel_scroll = self
                    .panel_scroll
                    .saturating_add_signed(down)
                    .min(self.panel_max_scroll);
            }
            // The footer's snapshot button: save the picture on a click.
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } if !self.mouse_captured && !self.speed_drag && self.over_snapshot() => {
                if state == ElementState::Pressed {
                    self.shared.snapshot.store(true, Ordering::Relaxed);
                }
            }
            // The footer's record button: start or finish a recording.
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } if !self.mouse_captured && !self.speed_drag && self.over_record() => {
                if state == ElementState::Pressed {
                    self.shared.record.store(true, Ordering::Relaxed);
                }
            }
            // The footer's speed slider: click a step or drag the knob.
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } if !self.mouse_captured && (self.speed_drag || self.over_speed()) => {
                self.speed_drag = state == ElementState::Pressed;
                if self.speed_drag {
                    self.speed_from_pointer();
                }
            }
            // The console panel: a button is held while the mouse button
            // is down, a switch position is set by a click.
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } if !self.mouse_captured && (self.panel_held.is_some() || self.over_panel_area()) => {
                if state == ElementState::Pressed {
                    if self.over_panel_handle() {
                        self.toggle_panel();
                    } else if let Some(h) = self.over_panel() {
                        if h.position.is_none() {
                            self.panel_held = Some(h.id);
                        }
                        self.panel_send(h.id, h.position.unwrap_or(1));
                    }
                } else if let Some(id) = self.panel_held.take() {
                    self.panel_send(id, 0);
                }
            }
            // A light pen / light gun: the buttons over the picture.
            WindowEvent::MouseInput { state, button, .. }
                if self.wants_pointer
                    && !self.mouse_captured
                    && matches!(button, MouseButton::Left | MouseButton::Right) =>
            {
                let bit = if button == MouseButton::Left { 1 } else { 2 };
                if state == ElementState::Pressed {
                    self.pointer_buttons |= bit;
                } else {
                    self.pointer_buttons &= !bit;
                }
                self.send_pointer();
            }
            WindowEvent::MouseInput { state, button, .. } if self.wants_mouse => {
                let down = state == ElementState::Pressed;
                match (self.mouse_captured, button) {
                    (false, MouseButton::Left) if down => self.capture_mouse(true),
                    (true, MouseButton::Middle) if down => self.capture_mouse(false),
                    (true, MouseButton::Left | MouseButton::Right) => {
                        let bit = if button == MouseButton::Left { 1 } else { 2 };
                        if down {
                            self.mouse_buttons |= bit;
                        } else {
                            self.mouse_buttons &= !bit;
                        }
                        self.send_mouse(0, 0);
                    }
                    _ => {}
                }
            }
            // Keys released in another window (Alt+Tab) never arrive here.
            WindowEvent::Focused(false) => {
                self.alt_left = false;
                self.alt_gr = false;
                self.ctrl_left = false;
                self.ctrl = false;
                if self.mouse_captured {
                    self.capture_mouse(false);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some((position.x, position.y));
                if self.speed_drag {
                    self.speed_from_pointer();
                }
                if self.wants_pointer {
                    self.send_pointer();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                if self.wants_pointer {
                    self.send_pointer();
                }
            }
            WindowEvent::DroppedFile(path) => {
                if let Ok(mut d) = self.shared.dropped_disks.lock() {
                    d.push(path.to_string_lossy().into_owned());
                }
            }
            WindowEvent::Resized(s) => {
                if let Some(r) = &self.render {
                    r.resize(s.width, s.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                // F12 switches between the machine's screens (C128 VIC/VDC).
                if event.physical_key == PhysicalKey::Code(KeyCode::F12) {
                    if event.state == ElementState::Pressed && !event.repeat {
                        self.shared.next_screen.store(true, Ordering::Relaxed);
                    }
                    return;
                }
                // Ctrl+Space shows or hides the status footer; the Space
                // does not reach the machine (the Ctrl key does).
                if event.physical_key == PhysicalKey::Code(KeyCode::Space)
                    && (self.ctrl || self.swallow_space)
                {
                    if event.state == ElementState::Pressed {
                        if !event.repeat {
                            self.footer_on = !self.footer_on;
                            self.shared
                                .footer_on
                                .store(self.footer_on, Ordering::Relaxed);
                        }
                        self.swallow_space = true;
                    } else {
                        self.swallow_space = false;
                    }
                    return;
                }
                // Shift+Alt+← opens or closes the console panel at the left,
                // Shift+Alt+→ the media panel at the right.
                if let PhysicalKey::Code(arrow @ (KeyCode::ArrowLeft | KeyCode::ArrowRight)) =
                    event.physical_key
                {
                    if (self.shift && self.alt_left) || self.swallow_arrow {
                        if event.state == ElementState::Pressed {
                            if !event.repeat {
                                if arrow == KeyCode::ArrowLeft {
                                    self.toggle_panel();
                                } else if self.side_width > 0 {
                                    self.toggle_side();
                                }
                            }
                            self.swallow_arrow = true;
                        } else {
                            self.swallow_arrow = false;
                        }
                        return;
                    }
                }
                // Ctrl+I switches between weave and bob deinterlacing.
                if event.physical_key == PhysicalKey::Code(KeyCode::KeyI)
                    && (self.ctrl || self.swallow_i)
                {
                    if event.state == ElementState::Pressed {
                        if !event.repeat {
                            if let Ok(mut fields) = self.shared.fields.lock() {
                                fields.mode = match fields.mode {
                                    Deinterlace::Weave => Deinterlace::Bob,
                                    Deinterlace::Bob => Deinterlace::Weave,
                                };
                            }
                        }
                        self.swallow_i = true;
                    } else {
                        self.swallow_i = false;
                    }
                    return;
                }
                // Ctrl+V: the machine types the clipboard's text;
                // Ctrl+Shift+V drops what is not typed yet.
                if event.physical_key == PhysicalKey::Code(KeyCode::KeyV)
                    && (self.ctrl || self.swallow_v)
                {
                    if event.state == ElementState::Pressed {
                        if !event.repeat {
                            if self.shift {
                                self.pending_paste = None;
                                self.shared.paste_cancel.store(true, Ordering::Relaxed);
                            } else {
                                self.paste_clipboard();
                            }
                        }
                        self.swallow_v = true;
                    } else {
                        self.swallow_v = false;
                    }
                    return;
                }
                // Ctrl+E starts a video recording or finishes the running
                // one.
                if event.physical_key == PhysicalKey::Code(KeyCode::KeyE)
                    && (self.ctrl || self.swallow_e)
                {
                    if event.state == ElementState::Pressed {
                        if !event.repeat {
                            self.shared.record.store(true, Ordering::Relaxed);
                        }
                        self.swallow_e = true;
                    } else {
                        self.swallow_e = false;
                    }
                    return;
                }
                // Ctrl+D swaps the next disk into the first drive.
                if event.physical_key == PhysicalKey::Code(KeyCode::KeyD)
                    && (self.ctrl || self.swallow_d)
                {
                    if event.state == ElementState::Pressed {
                        if !event.repeat {
                            self.shared.next_disk.store(true, Ordering::Relaxed);
                        }
                        self.swallow_d = true;
                    } else {
                        self.swallow_d = false;
                    }
                    return;
                }
                // Ctrl+R held rewinds.
                if event.physical_key == PhysicalKey::Code(KeyCode::KeyR)
                    && (self.ctrl || self.swallow_r)
                {
                    let down = event.state == ElementState::Pressed;
                    self.swallow_r = down;
                    self.shared.rewinding.store(down, Ordering::Relaxed);
                    return;
                }
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::ControlLeft) => {
                        self.ctrl_left = event.state == ElementState::Pressed;
                    }
                    PhysicalKey::Code(KeyCode::AltRight) => {
                        self.alt_gr = event.state == ElementState::Pressed;
                    }
                    PhysicalKey::Code(KeyCode::AltLeft) => {
                        self.alt_left = event.state == ElementState::Pressed;
                    }
                    _ => {}
                }
                self.ctrl = self.ctrl_left && !self.alt_gr;
                if !self.ctrl_left {
                    self.send_paste();
                }
                if let PhysicalKey::Code(KeyCode::ShiftLeft | KeyCode::ShiftRight) =
                    event.physical_key
                {
                    self.shift = event.state == ElementState::Pressed;
                }
                if let PhysicalKey::Code(code) = event.physical_key {
                    // winit names its key codes after W3C KeyboardEvent.code.
                    let _ = self.input.send(HostEvent::Key {
                        code: format!("{code:?}"),
                        down: event.state == ElementState::Pressed,
                    });
                }
            }
            // The OS wants the window drawn (exposed): the render thread
            // redraws by itself; only the strip is refreshed here.
            WindowEvent::RedrawRequested => {
                if self.picker.is_some() {
                    self.show_picker();
                }
                self.update_strip();
            }
            _ => {}
        }
    }

    /// Between events: gamepads and the strip, every 8 ms. The event loop
    /// never blocks on the display (the render thread does), so input
    /// reaches the machine as it comes.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.poll_gamepads();
        self.update_strip();
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(8),
        ));
    }
}

/// Build and start the machine of `args`: the emulation thread, sound and
/// the servers asked for.
fn start(mut args: Args, settings: &mimic_profile::Settings) -> Result<Started, String> {
    let machine = build_machine(&mut args)?;
    let profile = match &args.crt {
        Some(name) => load_profile(name)?,
        None => Profile::default_for(&args.machine),
    };
    let profile = args.look.apply(profile);
    // A mouse or paddles in a control port: the captured host mouse drives
    // them (click the window to capture, middle button to release); a light
    // pen or light gun: the host pointer over the picture aims it (no
    // capture), the left button is its button.
    let mut input_profile = InputProfile::for_options(&args.machine, &args.config.options);
    // A saved mapping (SAVE MAPPING) or --input replaces the joysticks; the
    // devices the options plug in keep their mouse and pointer.
    let saved = args.input.clone().or_else(|| {
        mimic_profile::user_dir()
            .map(|d| d.join("input").join(format!("{}.toml", args.machine)))
            .filter(|p| p.is_file())
    });
    if let Some(path) = saved {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut p =
            InputProfile::from_toml(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if p.machine != args.machine {
            return Err(format!("{}: a mapping for {}", path.display(), p.machine));
        }
        p.mouse = input_profile.mouse;
        p.pointer = input_profile.pointer;
        input_profile = p;
    }
    let wants_pointer = !input_profile.pointer.is_empty();
    let wants_mouse = !input_profile.mouse.is_empty();
    let mut mapper = Mapper::new(input_profile);
    if let Some(keys) = args.joykeys {
        mapper.set_joy_keys(keys, mimic_core::Cycle(0));
    }
    // Joystick ports of the machine (not the user port, IEC …). --joyport
    // and the panel's switch count them; their ids may have gaps.
    let joy_port_ids = panel::joystick_port_ids(&machine.ports());
    let joy_ports = joy_port_ids.len() as u8;
    if let Some(pos) = args.joyport {
        let Some(&port) = joy_port_ids.get(usize::from(pos)) else {
            return Err(format!(
                "--joyport {}: the machine has {joy_ports} joystick port(s)",
                pos + 1
            ));
        };
        mapper.set_joy_port(port, mimic_core::Cycle(0));
    }
    // The position of the joysticks' port; 0xff when it is none of the
    // joystick ports (then the emulation thread leaves it alone).
    let joy_port = mapper
        .joy_port()
        .and_then(|p| joy_port_ids.iter().position(|&id| id == p))
        .map_or(0xff, |pos| pos as u8);
    let joy_keys = JoyKeys::ALL
        .iter()
        .position(|&k| k == mapper.joy_keys())
        .unwrap_or(0) as u8;

    let shared = Arc::new(Shared::new());
    if let Ok(mut n) = shared.snapshot_name.lock() {
        *n = args.machine.clone();
    }
    if let Ok(mut fields) = shared.fields.lock() {
        fields.mode = args.deinterlace;
    }
    if let Ok(mut o) = shared.overlay.lock() {
        match args.overlay.as_deref() {
            Some("none") => o.fixed = true,
            Some(file) => {
                let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
                o.current = Some(Arc::new(
                    video_crt::overlay::Overlay::from_png(&bytes)
                        .map_err(|e| format!("{file}: {e}"))?,
                ));
                o.fixed = true;
            }
            None => o.current = emu::OverlayChoice::find(&args.machine, args.cart.as_deref()),
        }
    }
    shared.rewind_mb.store(args.rewind_mb, Ordering::Relaxed);
    shared.footer_on.store(args.footer, Ordering::Relaxed);
    shared.panel_on.store(args.panel, Ordering::Relaxed);
    shared.joy_keys.store(joy_keys, Ordering::Relaxed);
    shared.joy_port.store(joy_port, Ordering::Relaxed);
    shared.joy_ports.store(joy_ports, Ordering::Relaxed);
    for (slot, &id) in shared.joy_port_ids.iter().zip(&joy_port_ids) {
        slot.store(id, Ordering::Relaxed);
    }
    let has_pad = mapper.pad_fire().is_some();
    let pad_fire = mapper
        .pad_fire()
        .and_then(|b| panel::PAD_FIRE_BUTTONS.iter().position(|&x| x == b))
        .unwrap_or(0) as u8;
    shared.pad_fire.store(pad_fire, Ordering::Relaxed);
    // Cheats: files from --cheat now (to report errors before the window
    // opens), the database and the start images on the emulation thread.
    let main_space = machine
        .memory_spaces()
        .first()
        .map_or("cpu", |s| s.name)
        .to_string();
    let mut cheat_files = Vec::new();
    for path in &args.cheat {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let file =
            mimic_cheats::import::import(mimic_cheats::format_for_path(path), &text, &main_space)
                .map_err(|e| format!("{path}: {e}"))?;
        cheat_files.push(file);
    }
    if let Ok(mut c) = shared.startup_cheats.lock() {
        *c = cheat_files;
    }
    if let Ok(mut d) = shared.cheats_dir.lock() {
        *d = args.cheats_dir.clone().or_else(mimic_cheats::default_dir);
    }
    if let Ok(mut j) = shared.host_journal.lock() {
        *j = args.host_journal.take();
    }
    if let Ok(mut i) = shared.startup_images.lock() {
        *i = args
            .disk
            .iter()
            .chain(&args.prg)
            .chain(&args.tape)
            .chain(&args.cart)
            .cloned()
            .collect();
    }
    let (tx, rx) = mpsc::channel();
    let audio_stream = audio::start(shared.clone());
    if audio_stream.is_none() {
        eprintln!("no audio device: running silent, paced by the clock");
    }
    let mut server = None;
    let debug = match args.debug {
        Some(bind) => {
            let config = ServerConfig {
                bind,
                vice: args.vice,
                run: true,
                realtime: true,
            };
            let (s, endpoint) = DebugServer::start_attached(config, &args.machine)
                .map_err(|e| format!("debug server: {e}"))?;
            eprintln!("debug server listening on {}", s.addr());
            if let Some(vice) = s.vice_addr() {
                eprintln!("VICE binary monitor listening on {vice}");
            }
            server = Some(s);
            Some((endpoint, args.machine.clone()))
        }
        None => None,
    };
    let mut preview = None;
    let tap = match args.preview {
        Some(bind) => {
            let tap = FrameTap::new();
            // Viewer input joins the window's own keys and gamepads.
            let input = tx.clone();
            let panel = shared.clone();
            let sink: InputSink = Arc::new(move |ev| {
                if let mimic_preview::server::RemoteInput::Control { id, value } = ev {
                    if let Ok(mut e) = panel.panel_events.lock() {
                        e.push((id, value));
                    }
                } else if let Some(ev) = host::host_event(ev) {
                    let _ = input.send(ev);
                }
            });
            let p = PreviewServer::start(
                PreviewConfig { bind },
                &args.machine,
                tap.clone(),
                Some(sink),
            )
            .map_err(|e| format!("preview server: {e}"))?;
            eprintln!("live preview on http://{}/", p.addr());
            preview = Some(p);
            Some(tap)
        }
        None => None,
    };
    if let Ok(mut l) = shared.disk_swap.lock() {
        l.clone_from(&args.disk_swap);
    }
    if let Ok(mut names) = shared.media_names.lock() {
        for (slot, path) in &args.mounted {
            let name = Path::new(path)
                .file_name()
                .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
            names.insert(*slot, name);
        }
    }
    if let Ok(mut id) = shared.machine_id.lock() {
        id.clone_from(&args.machine);
    }
    shared
        .has_media
        .store(!machine.media_slots().is_empty(), Ordering::Relaxed);
    let emu = emu::spawn(machine, mapper, rx, shared.clone(), debug, tap);

    // Wait briefly for the first frame so the window opens at the right size.
    for _ in 0..100 {
        if shared.frames.lock().is_ok_and(|q| !q.is_empty()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    if let Ok(mut d) = shared.snapshot_dir.lock() {
        *d = settings.snapshots.as_ref().map(PathBuf::from);
    }
    shared
        .warp_load
        .store(!args.no_warp_load, Ordering::Relaxed);
    shared.cart_write.store(args.cart_write, Ordering::Relaxed);
    if let Ok(mut r) = shared.record_request.lock() {
        *r = emu::RecordRequest {
            path: args.record.clone(),
            tracks: args.record_tracks,
        };
    }
    shared
        .record
        .store(args.record.is_some(), Ordering::Relaxed);
    if let Some(speed) = args.speed {
        shared
            .speed
            .store(footer::speed_step(speed) as u8, Ordering::Relaxed);
    }
    let crt_file = args
        .crt
        .as_deref()
        .filter(|name| Profile::preset(name).is_none())
        .map(PathBuf::from);
    Ok(Started {
        title: format!("mimic — {}", args.machine),
        profile,
        crt_file,
        look: args.look,
        scale: args.scale,
        shared,
        input: tx,
        wants_mouse,
        wants_pointer,
        has_pad,
        footer: args.footer,
        panel: args.panel,
        media_panel: args.media_panel,
        running: Running {
            emu,
            _audio: audio_stream,
            server,
            preview,
        },
    })
}

/// Profiles, then the command line, then the machine: `None` when there is
/// nothing to run (`--list-profiles`, `--help`).
fn start_from(raw: &[String]) -> Result<Option<Started>, String> {
    let mut notes = Vec::new();
    let (argv, settings) =
        match mimic_profile::prepare(raw, mimic_profile::Frontend::Desktop, &mut notes)? {
            mimic_profile::Prepared::Run(a, s) => (a, s),
            mimic_profile::Prepared::Done(text) => {
                console::report("mimic", text.trim_end(), false);
                return Ok(None);
            }
        };
    for n in notes {
        eprintln!("{n}");
    }
    let Some(args) = parse_args(argv)? else {
        if console::has_terminal() {
            println!(
                "{}
{USAGE}",
                mimic_core::version::banner()
            );
        } else {
            console::report(
                "mimic",
                &format!(
                    "{}\n\nStart mimic-desktop from a terminal to read the option list \
                     (--help); as a window program it has no console of its own.",
                    mimic_core::version::banner()
                ),
                false,
            );
        }
        return Ok(None);
    };
    start(args, &settings).map(Some)
}

/// The picker's list when the command line names no machine and no
/// profile and a profile file has profiles.
fn picker_for(raw: &[String]) -> Option<picker::Picker> {
    // Only a bare start (at most `--profiles FILE`) lists the profiles;
    // any other argument is a command line to run or to report on.
    let explicit = match raw {
        [] => None,
        [flag, file] if flag == "--profiles" => Some(PathBuf::from(file)),
        _ => return None,
    };
    // The user's file (if any) and the profiles mimic ships.
    let path = mimic_profile::find_file(explicit.as_deref());
    let file = match &path {
        Some(p) => mimic_profile::ProfileFile::load(p).ok()?,
        None => mimic_profile::ProfileFile::default(),
    }
    .with_builtin();
    if file.profiles.is_empty() {
        return None;
    }
    Some(picker::Picker {
        entries: file
            .profiles
            .iter()
            .map(|(n, p)| {
                let what = p.description.clone().unwrap_or_else(|| {
                    format!(
                        "{} {}",
                        p.machine.as_deref().unwrap_or("?"),
                        p.model.as_deref().unwrap_or("")
                    )
                });
                (n.clone(), what)
            })
            .collect(),
        file: path.map_or_else(|| "built-in profiles".into(), |p| p.display().to_string()),
        hover: None,
        error: None,
    })
}

fn run() -> Result<(), String> {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let picker = picker_for(&raw);
    let (st, picker) = match picker {
        Some(p) => {
            // A window without a machine: the list of profiles.
            let (tx, _) = mpsc::channel();
            let shared = Arc::new(Shared::new());
            let st = Started {
                title: "mimic — choose a profile".into(),
                profile: Profile::preset("raw").unwrap_or_default(),
                crt_file: None,
                look: Look::default(),
                scale: 1,
                shared,
                input: tx,
                wants_mouse: false,
                wants_pointer: false,
                has_pad: false,
                footer: false,
                panel: false,
                media_panel: false,
                running: Running {
                    emu: std::thread::spawn(|| {}),
                    _audio: None,
                    server: None,
                    preview: None,
                },
            };
            if let Ok(mut q) = st.shared.frames.lock() {
                q.push_back(p.frame());
            }
            (st, Some(p))
        }
        None => match start_from(&raw)? {
            Some(st) => (st, None),
            None => return Ok(()),
        },
    };
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    let mut app = App {
        title: st.title,
        shown_title: String::new(),
        profile: st.profile,
        crt_watch: st.crt_file.map(CrtWatch::new),
        look: st.look,
        scale: st.scale,
        shared: st.shared,
        input: st.input,
        gilrs: gilrs::Gilrs::new().ok().inspect(|g| {
            for (id, pad) in g.gamepads() {
                eprintln!("gamepad {}: {}", usize::from(id), pad.name());
            }
        }),
        pads: pads::PadSlots::default(),
        window: None,
        render: None,
        error: None,
        shift: false,
        wants_mouse: st.wants_mouse,
        wants_pointer: st.wants_pointer,
        has_pad: st.has_pad,
        pointer_buttons: 0,
        mouse_captured: false,
        mouse_buttons: 0,
        ctrl: false,
        ctrl_left: false,
        alt_gr: false,
        swallow_space: false,
        footer_on: st.footer,
        alt_left: false,
        swallow_arrow: false,
        swallow_i: false,
        swallow_d: false,
        swallow_v: false,
        pending_paste: None,
        side_open: st.media_panel,
        side_hits: Vec::new(),
        side_left: 0.0,
        side_width: 0,
        side_scroll: 0,
        side_max_scroll: 0,
        side_shown: Vec::new(),
        swallow_r: false,
        panel_on: st.panel,
        panel_hits: Vec::new(),
        panel_row: 1.0,
        panel_width: 0,
        panel_handle_x0: 0.0,
        panel_scroll: 0,
        panel_max_scroll: 0,
        panel_shown: Vec::new(),
        strip_top: 0.0,
        panel_held: None,
        cursor: None,
        mouse_sum: (0, 0),
        speed_slider: None,
        snapshot_button: None,
        record_button: None,
        swallow_e: false,
        footer_top: 0.0,
        speed_drag: false,
        running: Some(st.running),
        picker,
        raw_args: raw,
    };
    let result = event_loop.run_app(&mut app).map_err(|e| e.to_string());
    app.shared.quit.store(true, Ordering::Relaxed);
    // The render thread first: it holds the GPU surface of the window.
    drop(app.render.take());
    if let Some(r) = app.running.take() {
        let _ = r.emu.join();
        if let Some(s) = r.server {
            s.shutdown();
        }
        if let Some(p) = r.preview {
            p.shutdown();
        }
    }
    result?;
    app.error.map_or(Ok(()), Err)
}

fn main() -> ExitCode {
    console::attach_parent();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if console::has_terminal() {
                eprintln!("error: {e}\n\n{USAGE}");
            } else {
                console::report(
                    "mimic",
                    &format!("{e}\n\nmimic-desktop --help (in a terminal) lists the options."),
                    true,
                );
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_icon_decodes() {
        assert!(super::window_icon().is_some());
    }

    /// The `--crt` file is looked at once a second and re-read when its
    /// modification time changed; a broken file reports an error.
    #[test]
    fn crt_profile_file_is_reloaded_when_it_changes() {
        let dir = std::env::temp_dir().join(format!("mimic-crt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("monitor.toml");
        std::fs::write(&path, "base = \"1702\"\n").unwrap();
        let mut watch = super::CrtWatch::new(path.clone());
        let past = std::time::Instant::now() - std::time::Duration::from_secs(2);
        watch.checked = past;
        assert!(watch.poll().is_none(), "unchanged");
        std::fs::write(&path, "base = \"1702\"\nbloom = 0.5\n").unwrap();
        // A change within the second waits for the next look.
        watch.modified = None;
        watch.checked = std::time::Instant::now();
        assert!(watch.poll().is_none());
        watch.checked = past;
        let p = watch.poll().expect("changed").unwrap();
        assert_eq!(p.bloom, 0.5);
        std::fs::write(&path, "bloom = \"x\"\n").unwrap();
        watch.modified = None;
        watch.checked = past;
        assert!(watch.poll().expect("changed").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
