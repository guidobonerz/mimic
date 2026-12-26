//! Headless runner: run a machine for N frames, write snapshots and
//! savestates, or serve it to a debugger. No window, no audio.

#![forbid(unsafe_code)]

mod hardware;
mod host;

use std::fs;
use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use mimic_core::media::{MediaKind, SlotId};
use mimic_core::registry::MachineConfig;
use mimic_core::{DebugHooks, Machine, StopReason};
use mimic_debug::{DebugServer, ServerConfig, Session};
use mimic_input::{Mapper, Profile as InputProfile};
use mimic_preview::server::{FrameTap, InputSink, PreviewConfig, PreviewServer, RemoteInput};

const USAGE: &str = "\
usage: mimic-headless [options]

  --profile NAME        start profile from profiles.yaml (./ or the user's
                        config folder; --profiles FILE for another file);
                        flags given here override it
  --list-profiles       list the profiles and exit
  --save-profile NAME   store this command line's setup as a profile
  --machine ID          machine id (default: sim6502); see --list
  --model NAME          model variant
  --videoformat FORMAT  pal, ntsc or auto (machine default; Atari 2600: detect)
  --prg FILE            program (PRG/T64, Atari XEX) into the machine's program slot,
                        or as its \"program\" ROM role (sim6502)
  --disk FILE           disk image into the first disk drive (drive 8, Atari D1: ATR;
                        Amiga ADF, HD ADF, extended ADF or DMS; Apple II DSK/DO/PO,
                        NIB or WOZ in slot 6; Mac 400K/800K DSK or DiskCopy 4.2,
                        hard disk images to SCSI); repeat for the next drives
                        (Amiga DF1: with --option drives=2); a drive refusing an
                        image passes it on to the next
  --sd PATH             Ultimate 64 Elite II, MEGA65: the SD card, an image or a
                        folder (shown as a FAT32 volume, changes written back)
  --usb PATH            Ultimate 64 Elite II: a USB stick, the same; repeat for
                        the hub's ports 2 and 3
  --tape FILE           TAP image into the datasette, CAS into the Atari
                        program recorder, WAV into the Apple II cassette
                        (PLAY pressed); a PRG is recorded
                        in the machine's tape format first
  --cart FILE           cartridge: CRT image, or a raw VIC-20 (load address
                        + ROM) or C16/Plus/4 (16/32 KB) dump; Atari CAR or
                        raw 8/16 KB ROM; ColecoVision or MSX ROM; NES iNES file;
                        SNES .sfc/.smc; Vectrex .vec/.bin
  --cart-write          what the machine writes into the cartridge's flash
                        (EasyFlash) is saved into the CRT file; without it
                        such writes are gone when the run ends
  --overlay FILE|auto   snapshots with a picture in front of the screen (PNG;
                        the Vectrex's sheets); auto: the cartridge's own from
                        ~/.mimic/overlays/<machine>/<cartridge name>.png
  --vector-color NAME   vector displays with --crt: the lines' colour (phosphor,
                        white, yellow, amber, turquoise, light-blue,
                        light-green)
  --afterglow SETTING   vector displays with --crt: off, short (6 ms), medium
                        (25 ms), long (60 ms) or a time in ms
  --autostart           load and run the disk (C64) or tape (Spectrum) after boot
  --type TEXT           type TEXT on the machine's keyboard (\\n = RETURN,
                        \\\\ = \\); repeatable, the pieces follow each other
  --type-file FILE      type the text in FILE (a BASIC listing), line by line
  --type-at N           start typing after N frames (default 0; give the
                        machine time to boot); with --debug the text is
                        typed as soon as the machine runs
  --rom ROLE=FILE       ROM image for a role, e.g. kernal=kernal.bin (repeatable)
  --rom-dir DIR         find the machine's ROMs in DIR (default: $EMU_ROM_DIR,
                        then ~/.mimic/roms)
  --option KEY=VALUE    machine option (repeatable)
  --net on|off          the host network for devices that use it (C64 WiC64:
                        --option userport=wic64, Ultimate command interface:
                        --option uci=on); default on, off: they report \"no
                        network\"
  --uci-dir DIR         the folder the Ultimate command interface's DOS
                        targets work in (default ~/.mimic/ultimate, created
                        on the first write; paths cannot leave it)
  --printer-dir DIR     where --option printer=on writes its jobs (default
                        ./printer): print-001.prn, print-001-1.png
  --host-printer NAME   also send each finished page to this printer of
                        the host; default = the default printer
  --uci-mount NAME=DIR  hang host folder DIR into the UCI file system as
                        /NAME, like the Ultimate's drives: SD, Usb0, Usb1,
                        Flash, Temp (repeatable)
  --sd2iec-dir DIR      the C64 SD2IEC's card (--option sd2iec=on or
                        drive8=sd2iec); default ~/.mimic/sd2iec, created at
                        start
  --frames N            frames to run (default: 1)
  --snapshot FILE.png   write the last frame as PNG
  --snapshot-every N    with --snapshot: also write FILE-<frame>.png every N frames
  --wav FILE.wav        write the audio of the run (16-bit PCM)
  --record FILE         record the run as a video: H.264 and AAC in an .mp4 or
                        .mkv file (sound only: .m4a, .mka), a picture every
                        frame in emulated time; always the raw picture
                        (right aspect, 2 rows per line; --crt does not
                        apply). Needs the mimicrec library
                        (tools/build-mimicrec.sh)
  --record-tracks WHAT  av (default), video or audio
  --screen NAME         snapshot this screen (C128: vic or vdc; default: main)
  --crt PROFILE[:N]     snapshot through a monitor profile (raw, lite, 1702,
                        1084s, 1084s-rgb, tv, pal-tv, ntsc-tv, pet-white,
                        pet-green, ctm644, gt65, mac or a .toml file, e.g.
                        one saved by the preview's /crt editor) at N rows per line
                        (default 2)
  --cheats DIR          per-game cheat database: DIR/<machine>/<crc32>.toml
                        applies to the images given (default: $EMU_CHEATS_DIR,
                        else ./cheats if it exists)
  --cheat FILE          load a cheat file: .toml, or POKE list (.pokes/.bas),
                        VICE monitor commands (.mon/.vice), address/value
                        codes (.txt/.codes) (repeatable)
  --load-state FILE     restore a savestate before running
  --save-state FILE     write a savestate after running
  --debug [ADDR]        serve the debug protocol instead of running frames
                        (default 127.0.0.1:6510; loopback only)
  --preview [ADDR]      serve the live preview: viewer page, /snapshot.png,
                        the /preview WebSocket stream and the raw /stream
                        with audio (default 127.0.0.1:6580);
                        implies --debug, and --run unless --debug is given
  --vice [ADDR]         also serve the VICE binary monitor protocol (VS64,
                        C64 Studio …; default 127.0.0.1:6502); implies --debug
  --run                 with --debug: start running instead of paused
  --no-realtime         with --debug: run as fast as possible
  --list                list machines and exit
  --version             print the version and exit
  --help                show this help";

#[derive(Debug, Default, PartialEq, Eq)]
struct Args {
    machine: String,
    config: MachineConfig,
    rom_dir: Option<String>,
    prg: Option<String>,
    disk: Vec<String>,
    /// `--sd`, `--usb`: block media (Ultimate 64 Elite II).
    sd: Option<String>,
    usb: Vec<String>,
    tape: Option<String>,
    cart: Option<String>,
    /// `--cart-write`: flash writes go into the cartridge's file.
    cart_write: bool,
    /// `--type` and `--type-file`, in the order given.
    type_text: String,
    /// `--type-at`: the frame the typing starts at.
    type_at: u64,
    /// `--overlay FILE|auto|none`.
    overlay: Option<String>,
    /// `--vector-color NAME` and `--afterglow SETTING` (checked when read).
    vector_color: Option<String>,
    afterglow: Option<String>,
    frames: u64,
    snapshot: Option<String>,
    snapshot_every: u64,
    wav: Option<String>,
    record: Option<String>,
    record_tracks: mimic_record::Tracks,
    crt: Option<(String, u32)>,
    screen: Option<String>,
    load_state: Option<String>,
    save_state: Option<String>,
    cheats_dir: Option<String>,
    cheat: Vec<String>,
    debug: Option<SocketAddr>,
    vice: Option<SocketAddr>,
    preview: Option<SocketAddr>,
    run: bool,
    realtime: bool,
    list: bool,
    help: bool,
    version: bool,
    /// Greaseweazle and OpenCBM (see `hardware`).
    hw: hardware::HardwareArgs,
    /// `--net off`.
    net_off: bool,
    uci_dir: Option<String>,
    uci_mounts: Vec<(String, std::path::PathBuf)>,
    printer_dir: Option<std::path::PathBuf>,
    host_printer: Option<String>,
}

const DEFAULT_DEBUG_ADDR: &str = "127.0.0.1:6510";
const DEFAULT_VICE_ADDR: &str = "127.0.0.1:6502";
const DEFAULT_PREVIEW_ADDR: &str = "127.0.0.1:6580";

fn key_value(s: &str, flag: &str) -> Result<(String, String), String> {
    s.split_once('=')
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .ok_or_else(|| format!("{flag} expects KEY=VALUE, got '{s}'"))
}

fn read(path: &str) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))
}

fn parse_args(argv: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut args = Args {
        machine: "sim6502".into(),
        frames: 1,
        realtime: true,
        ..Args::default()
    };
    let mut it = argv.into_iter().peekable();
    while let Some(flag) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{name} needs a value"));
        match flag.as_str() {
            "--machine" => args.machine = value("--machine")?,
            "--model" => args.config.model = Some(value("--model")?),
            "--videoformat" => {
                args.config.video_format =
                    mimic_core::frame::VideoStandard::from_arg(&value("--videoformat")?)?;
            }
            "--prg" => args.prg = Some(value("--prg")?),
            "--disk" => args.disk.push(value("--disk")?),
            "--sd" => args.sd = Some(value("--sd")?),
            "--usb" => args.usb.push(value("--usb")?),
            "--tape" => args.tape = Some(value("--tape")?),
            "--cart" => args.cart = Some(value("--cart")?),
            "--cart-write" => args.cart_write = true,
            "--overlay" => args.overlay = Some(value("--overlay")?),
            "--vector-color" => {
                let v = value("--vector-color")?;
                video_crt::VectorColor::parse(&v).ok_or_else(|| {
                    format!(
                        "--vector-color {v}: {}",
                        video_crt::VectorColor::ALL
                            .map(video_crt::VectorColor::name)
                            .join(", ")
                    )
                })?;
                args.vector_color = Some(v);
            }
            "--afterglow" => {
                let v = value("--afterglow")?;
                video_crt::beam::afterglow_ms(&v).ok_or_else(|| {
                    format!("--afterglow {v}: off, short, medium, long or milliseconds")
                })?;
                args.afterglow = Some(v);
            }
            "--type" => args.type_text.push_str(&unescape(&value("--type")?)),
            "--type-file" => {
                let path = value("--type-file")?;
                let text = String::from_utf8_lossy(&read(&path)?).into_owned();
                args.type_text.push_str(&text);
            }
            "--type-at" => {
                let n = value("--type-at")?;
                args.type_at = n.parse().map_err(|_| format!("bad frame count '{n}'"))?;
            }
            "--autostart" => {
                args.config.options.insert("autostart".into(), "on".into());
            }
            "--rom" => {
                let (role, path) = key_value(&value("--rom")?, "--rom")?;
                args.config.roms.insert(role, read(&path)?);
            }
            "--rom-dir" => args.rom_dir = Some(value("--rom-dir")?),
            "--option" => {
                let (k, v) = key_value(&value("--option")?, "--option")?;
                args.config.options.insert(k, v);
            }
            "--frames" => {
                let n = value("--frames")?;
                args.frames = n.parse().map_err(|_| format!("bad frame count '{n}'"))?;
            }
            "--snapshot" => args.snapshot = Some(value("--snapshot")?),
            "--snapshot-every" => {
                let n = value("--snapshot-every")?;
                args.snapshot_every = n.parse().map_err(|_| format!("bad frame count '{n}'"))?;
            }
            "--wav" => args.wav = Some(value("--wav")?),
            "--record" => args.record = Some(value("--record")?),
            "--record-tracks" => {
                let v = value("--record-tracks")?;
                args.record_tracks = mimic_record::Tracks::parse(&v)
                    .ok_or_else(|| format!("bad --record-tracks '{v}' (av, video, audio)"))?;
            }
            "--screen" => args.screen = Some(value("--screen")?),
            "--crt" => {
                let v = value("--crt")?;
                let (name, scale) = match v.rsplit_once(':') {
                    Some((n, s)) => (
                        n.to_string(),
                        s.parse().map_err(|_| format!("bad CRT scale '{s}'"))?,
                    ),
                    None => (v, 2),
                };
                args.crt = Some((name, scale));
            }
            "--load-state" => args.load_state = Some(value("--load-state")?),
            "--cheats" => args.cheats_dir = Some(value("--cheats")?),
            "--cheat" => args.cheat.push(value("--cheat")?),
            "--save-state" => args.save_state = Some(value("--save-state")?),
            flag @ ("--debug" | "--vice" | "--preview") => {
                let default = match flag {
                    "--debug" => DEFAULT_DEBUG_ADDR,
                    "--vice" => DEFAULT_VICE_ADDR,
                    _ => DEFAULT_PREVIEW_ADDR,
                };
                let addr = match it.peek() {
                    Some(a) if !a.starts_with("--") => it.next().unwrap_or_default(),
                    _ => default.to_string(),
                };
                let addr: SocketAddr = addr
                    .parse()
                    .map_err(|_| format!("bad {flag} address '{addr}'"))?;
                match flag {
                    "--debug" => args.debug = Some(addr),
                    "--vice" => args.vice = Some(addr),
                    _ => args.preview = Some(addr),
                }
            }
            "--run" => args.run = true,
            "--no-realtime" => args.realtime = false,
            "--net" => {
                args.net_off = match value("--net")?.as_str() {
                    "on" => false,
                    "off" => true,
                    other => return Err(format!("--net on|off, got '{other}'")),
                }
            }
            "--uci-dir" => args.uci_dir = Some(value("--uci-dir")?),
            "--printer-dir" => args.printer_dir = Some(value("--printer-dir")?.into()),
            "--host-printer" => args.host_printer = Some(value("--host-printer")?),
            "--uci-mount" => args
                .uci_mounts
                .push(media_backends::parse_mount(&value("--uci-mount")?)?),
            "--sd2iec-dir" => args
                .uci_mounts
                .push(("SD2IEC".into(), value("--sd2iec-dir")?.into())),
            "--list" => args.list = true,
            "--help" | "-h" => args.help = true,
            "--version" | "-V" => args.version = true,
            other if hardware::takes_value(other) => {
                let v = value(other)?;
                args.hw.set(other, v)?;
            }
            other if hardware::is_switch(other) => args.hw.switch(other),
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    if args.preview.is_some() && args.debug.is_none() && args.vice.is_none() {
        // Just watching: run instead of showing a paused machine.
        args.run = true;
    }
    if (args.vice.is_some() || args.preview.is_some()) && args.debug.is_none() {
        args.debug = DEFAULT_DEBUG_ADDR.parse().ok();
    }
    Ok(args)
}

/// Fill in ROMs the machine needs from --rom-dir or EMU_ROM_DIR, unless
/// given individually or replaced by stubs.
fn with_rom_dir(args: &Args) -> Result<MachineConfig, String> {
    let mut config = args.config.clone();
    let specs = media_backends::roms::specs(&args.machine);
    let missing = specs.iter().any(|s| !config.roms.contains_key(s.role));
    if !missing || config.options.contains_key("roms") {
        return Ok(config);
    }
    let dir = match (&args.rom_dir, media_backends::roms::env_dir()) {
        (Some(d), _) => std::path::PathBuf::from(d),
        (None, Some(d)) => d,
        (None, None) => return Ok(config),
    };
    let found = media_backends::roms::load(&dir, &args.machine).map_err(|e| e.to_string())?;
    for (role, data) in found {
        config.roms.entry(role).or_insert(data);
    }
    Ok(config)
}

/// The overlay `--overlay` asks for: a file, `auto` (the cartridge's own
/// from the overlay folder) or `none`.
fn load_overlay(args: &Args) -> Result<Option<video_crt::overlay::Overlay>, String> {
    let path = match args.overlay.as_deref() {
        None | Some("none") => return Ok(None),
        Some("auto") => match media_backends::overlays::find(&args.machine, args.cart.as_deref()) {
            Some(p) => p,
            None => return Ok(None),
        },
        Some(file) => std::path::PathBuf::from(file),
    };
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    video_crt::overlay::Overlay::from_png(&bytes)
        .map(Some)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The snapshot's picture; `glow`: the phosphor stage's picture of a
/// vector display, in place of the machine's own; `overlay` in front of
/// the main screen.
fn snapshot_png(
    machine: &dyn Machine,
    args: &Args,
    glow: Option<&[mimic_core::frame::Rgb8]>,
    overlay: Option<&video_crt::overlay::Overlay>,
) -> Result<Vec<u8>, String> {
    let frame = match &args.screen {
        None => {
            let f = machine.framebuffer();
            match glow {
                Some(px) => mimic_core::FrameRef {
                    pixels: mimic_core::frame::PixelData::Rgb(px),
                    ..f
                },
                None => f,
            }
        }
        Some(name) => {
            let screens = machine.screens();
            let id = screens.iter().find(|s| s.name == name).map(|s| s.id);
            id.and_then(|id| machine.screen(id)).ok_or_else(|| {
                let names: Vec<_> = screens.iter().map(|s| s.name).collect();
                format!("no screen '{name}' (this machine has {})", names.join(", "))
            })?
        }
    };
    let covered: Vec<mimic_core::frame::Rgb8>;
    let frame = match overlay.filter(|_| args.screen.is_none()) {
        Some(o) => {
            covered = {
                let mut px: Vec<_> = (0..frame.height)
                    .flat_map(|y| (0..frame.width).map(move |x| (x, y)))
                    .map(|(x, y)| frame.rgb_at(x, y).unwrap_or_default())
                    .collect();
                o.apply(frame.width, frame.height, &mut px);
                px
            };
            mimic_core::FrameRef {
                pixels: mimic_core::frame::PixelData::Rgb(&covered),
                luma_chroma: None,
                ..frame
            }
        }
        None => frame,
    };
    Ok(match &args.crt {
        Some((name, scale)) => {
            let profile = load_profile(name)?;
            mimic_preview::encode_png_crt(&frame, &profile, *scale)
        }
        None => mimic_preview::encode_png(&frame),
    })
}

/// A built-in monitor profile by name, or a TOML profile file.
fn load_profile(name: &str) -> Result<video_crt::Profile, String> {
    if let Some(p) = video_crt::Profile::preset(name) {
        return Ok(p);
    }
    let text = fs::read_to_string(name).map_err(|_| {
        format!(
            "unknown monitor profile '{name}' (presets: {})",
            video_crt::Profile::PRESETS.join(", ")
        )
    })?;
    video_crt::Profile::from_toml(&text).map_err(|e| format!("{name}: {e}"))
}

fn slot_of(m: &dyn Machine, kind: MediaKind) -> Option<SlotId> {
    m.media_slots()
        .into_iter()
        .find(|s| s.kind == kind)
        .map(|s| s.id)
}

fn insert(m: &mut dyn Machine, slot: SlotId, path: &str) -> Result<(), String> {
    let media = media_backends::image::open(std::path::Path::new(path))
        .map_err(|e| format!("{path}: {e}"))?;
    m.media_slot(slot)
        .ok_or("no such slot")?
        .insert(media)
        .map_err(|e| format!("{path}: {e}"))
}

/// The images given on the command line (cheat database keys).
fn images(args: &Args) -> Vec<&str> {
    let mut list: Vec<&str> = args.disk.iter().map(String::as_str).collect();
    list.extend(
        [&args.prg, &args.tape, &args.cart]
            .into_iter()
            .flatten()
            .map(String::as_str),
    );
    list
}

/// The cheats for this run: files from --cheat and the database entries
/// of the images.
fn cheat_files(args: &Args, main_space: &str) -> Result<Vec<mimic_cheats::CheatFile>, String> {
    let mut files = Vec::new();
    for path in &args.cheat {
        let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let file =
            mimic_cheats::import::import(mimic_cheats::format_for_path(path), &text, main_space)
                .map_err(|e| format!("{path}: {e}"))?;
        files.push(file);
    }
    let dir = args
        .cheats_dir
        .as_ref()
        .map(std::path::PathBuf::from)
        .or_else(mimic_cheats::default_dir);
    if let Some(dir) = dir {
        for image in images(args) {
            let Ok(data) = fs::read(image) else { continue };
            if let Some(file) = mimic_cheats::lookup(&dir, &args.machine, &data)? {
                eprintln!(
                    "cheats for {}: {}",
                    image,
                    file.game.as_deref().unwrap_or("(unnamed)")
                );
                files.push(file);
            }
        }
    }
    Ok(files)
}

fn run(mut args: Args) -> Result<ExitCode, String> {
    let registry = mimic_machines::registry();
    if args.list {
        for e in registry.entries() {
            println!(
                "{:<10} {} (models: {}; video formats: {})",
                e.id,
                e.name,
                e.models.join(", "),
                e.video_formats.join(", ")
            );
        }
        return Ok(ExitCode::SUCCESS);
    }

    if args.hw.tool_requested() {
        args.hw.run_tool()?;
        return Ok(ExitCode::SUCCESS);
    }

    let mut config = with_rom_dir(&args)?;
    let mut machine = registry
        .create(&args.machine, &config)
        .map_err(|e| e.to_string())?;
    if let Some(path) = &args.prg {
        match slot_of(machine.as_ref(), MediaKind::Program) {
            Some(slot) => insert(machine.as_mut(), slot, path)?,
            None => {
                // Machines without a program slot take it as a ROM role.
                config.roms.insert("program".into(), read(path)?);
                machine = registry
                    .create(&args.machine, &config)
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    // Each --disk goes into the next disk drive.
    let drives: Vec<SlotId> = machine
        .media_slots()
        .into_iter()
        .filter(|s| s.kind == MediaKind::Disk)
        .map(|s| s.id)
        .collect();
    let real_drive = args.hw.real_drive_media()?;
    let wanted = args.disk.len() + usize::from(real_drive.is_some());
    if wanted > drives.len() {
        return Err(if drives.is_empty() {
            format!("{} has no disk drive (DOS ROM missing?)", args.machine)
        } else {
            format!(
                "{} disks for {} drive(s) of {} (more drives: e.g. --option drives=N)",
                wanted,
                drives.len(),
                args.machine
            )
        });
    }
    // A drive that refuses an image's format (a Mac floppy drive and a
    // hard disk image) passes it on to the next free one.
    let mut free = drives;
    // A real drive (OpenCBM) goes into the first one.
    if let Some(media) = real_drive {
        let slot = free.remove(0);
        machine
            .media_slot(slot)
            .ok_or("no such slot")?
            .insert(media)
            .map_err(|e| format!("real drive: {e}"))?;
    }
    for path in &args.disk {
        let mut first_err = None;
        let mut used = None;
        for (i, &slot) in free.iter().enumerate() {
            match insert(machine.as_mut(), slot, path) {
                Ok(()) => {
                    used = Some(i);
                    break;
                }
                Err(e) => {
                    first_err.get_or_insert(e);
                }
            }
        }
        match used {
            Some(i) => {
                free.remove(i);
            }
            None => return Err(first_err.unwrap_or_else(|| format!("{path}: no free drive"))),
        }
    }
    media_backends::block::insert_all(
        machine.as_mut(),
        &args.machine,
        args.sd.as_deref(),
        &args.usb,
    )?;
    if let Some(path) = &args.tape {
        let slot = slot_of(machine.as_ref(), MediaKind::Tape)
            .ok_or_else(|| format!("{} has no datasette", args.machine))?;
        let media = media_backends::image::open_tape(std::path::Path::new(path), &args.machine)
            .map_err(|e| format!("{path}: {e}"))?;
        machine
            .media_slot(slot)
            .ok_or("no such slot")?
            .insert(media)
            .map_err(|e| format!("{path}: {e}"))?;
    }
    if let Some(path) = &args.cart {
        let slot = slot_of(machine.as_ref(), MediaKind::Cartridge)
            .ok_or_else(|| format!("{} has no expansion port", args.machine))?;
        let media = media_backends::image::open_cart(std::path::Path::new(path))
            .map_err(|e| format!("{path}: {e}"))?;
        machine
            .media_slot(slot)
            .ok_or("no such slot")?
            .insert(media)
            .map_err(|e| format!("{path}: {e}"))?;
        media_backends::image::attach_battery_ram(machine.as_mut(), std::path::Path::new(path))
            .map_err(|e| format!("{path}: battery RAM file: {e}"))?;
    }
    // Network and folder for the devices that reach outside (UCI, WiC64),
    // through a journal so debugger recordings replay exactly.
    // With the Ultimate command interface the folders are there from the
    // start (otherwise they appear on the first write).
    let uci_dir = args
        .uci_dir
        .as_deref()
        .map_or_else(media_backends::default_uci_dir, std::path::PathBuf::from);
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
    machine.attach_host(journal.services());
    if let Some(path) = &args.load_state {
        machine
            .load_state(&read(path)?)
            .map_err(|e| format!("{path}: {e}"))?;
    }

    let main_space = machine
        .memory_spaces()
        .first()
        .map_or("cpu", |s| s.name)
        .to_string();
    let cheats = cheat_files(&args, &main_space)?;

    if let Some(bind) = args.debug {
        let mut session = Session::new(machine, args.machine.clone());
        session.set_cheats_dir(
            args.cheats_dir
                .as_ref()
                .map(std::path::PathBuf::from)
                .or_else(mimic_cheats::default_dir),
        );
        for file in &cheats {
            session.apply_cheat_file(file)?;
        }
        // Recording (`--record`, the protocol's `capture_*` commands): fed
        // by the frame hook below.
        let capture = mimic_record::Control::new(&args.machine);
        session.set_host(Box::new(host::FrontendHost {
            capture: Some(capture.clone()),
        }));
        if let Some(path) = &args.record {
            capture
                .start_named(
                    Some(path),
                    Some(args.record_tracks.name()),
                    None,
                    &session.machine().framebuffer(),
                )
                .map_err(|e| format!("--record: {e}"))?;
        }
        session.set_host_journal(journal.clone());
        // Only with `--type`: a machine without a keyboard (2600, NES …)
        // cannot type, and --debug would refuse to start on it.
        if !args.type_text.is_empty() {
            session.type_text(&args.type_text)?;
        }
        let tap = args.preview.map(|_| {
            let tap = FrameTap::new();
            tap.publish(session.machine(), args.run);
            let idle_tap = tap.clone();
            session.set_overlay_wants(tap.overlay_wants());
            session.set_idle_hook(Box::new(move |m| idle_tap.idle(m)));
            tap
        });
        {
            // No audio device here: the samples go to the preview's raw
            // streams and to a recording. They are taken every frame even
            // when nobody wants them, so that a recording begun later
            // starts with the sound of its first frame.
            let hook_tap = tap.clone();
            let feed = capture.clone();
            let mut samples = Vec::new();
            session.set_frame_hook(Box::new(move |m, running| {
                if let Some(tap) = &hook_tap {
                    tap.frame(m, running);
                }
                samples.clear();
                let format = m.audio(&mut samples);
                if let Some(tap) = &hook_tap {
                    tap.publish_audio(&samples, format);
                }
                if feed.active() {
                    let field = m.beam().map_or(m.now().0, |b| b.frame);
                    feed.feed(&m.framebuffer(), field, &samples, format);
                }
            }));
        }
        let server = DebugServer::start(
            session,
            ServerConfig {
                bind,
                vice: args.vice,
                run: args.run,
                realtime: args.realtime,
            },
        )
        .map_err(|e| format!("debug server: {e}"))?;
        let preview = match (args.preview, tap) {
            (Some(bind), Some(tap)) => {
                // Viewer input is mapped like local keys and gamepads, on the
                // emulation thread.
                let mapper = Arc::new(Mutex::new(Mapper::new(InputProfile::default_for(
                    &args.machine,
                ))));
                let control = server.control();
                let sink: InputSink = Arc::new(move |input| {
                    if let RemoteInput::Control { id, value } = input {
                        control.exec(move |s| {
                            let at = s.machine().now();
                            s.input(mimic_core::input::TimedInput {
                                at,
                                target: mimic_core::input::InputTarget::Panel,
                                event: mimic_core::input::InputEvent::Control {
                                    id: mimic_core::ControlId(id),
                                    value,
                                },
                            });
                        });
                        return;
                    }
                    let Some(ev) = host::host_event(input) else {
                        return;
                    };
                    let mapper = mapper.clone();
                    control.exec(move |s| {
                        let now = s.machine().now();
                        let events = mapper.lock().map(|mut m| m.handle(&ev, now));
                        for e in events.unwrap_or_default() {
                            s.input(e);
                        }
                    });
                });
                let p =
                    PreviewServer::start(PreviewConfig { bind }, &args.machine, tap, Some(sink))
                        .map_err(|e| format!("preview server: {e}"))?;
                Some(p)
            }
            _ => None,
        };
        eprintln!(
            "debug server for '{}' listening on {} ({})",
            args.machine,
            server.addr(),
            if args.run { "running" } else { "paused" }
        );
        if let Some(vice) = server.vice_addr() {
            eprintln!("VICE binary monitor listening on {vice}");
        }
        if let Some(p) = &preview {
            eprintln!("live preview on http://{}/", p.addr());
        }
        server.wait();
        if capture.active() {
            match capture.stop() {
                Ok(s) => eprintln!("recorded {}: {:.1} s", s.path.display(), s.seconds),
                Err(e) => eprintln!("recording: {e}"),
            }
        }
        if let Some(p) = preview {
            p.shutdown();
        }
        return Ok(ExitCode::SUCCESS);
    }

    let mut dbg = DebugHooks::new();
    for file in &cheats {
        mimic_cheats::apply(file, machine.as_mut(), &mut dbg)?;
    }
    // A vector display through a profile with a phosphor decay: every
    // frame goes through the phosphor stage, so a snapshot shows the
    // afterglow of the ones before.
    let (decay, color) = match &args.crt {
        Some((name, _)) => {
            let p = load_profile(name)?;
            (
                args.afterglow
                    .as_deref()
                    .and_then(video_crt::beam::afterglow_ms)
                    .unwrap_or(p.phosphor_ms),
                args.vector_color
                    .as_deref()
                    .and_then(video_crt::VectorColor::parse)
                    .unwrap_or(p.vector_color),
            )
        }
        None => (0.0, video_crt::VectorColor::Phosphor),
    };
    let mut phosphor = video_crt::phosphor::VectorPhosphor::new();
    let overlay = load_overlay(&args)?;
    let mut glow: Option<Vec<mimic_core::frame::Rgb8>> = None;
    let mut code = ExitCode::SUCCESS;
    let mut frames = 0;
    let mut audio = Vec::new();
    let mut format = None;
    // `--type`: the text goes in line by line once its frame has come.
    let mut feed = mimic_core::input::TextFeed::new();
    let mut to_type = Some(args.type_text.as_str()).filter(|t| !t.is_empty());
    if to_type.is_some() && machine.typed_keys("", machine.now()).is_none() {
        return Err(format!("{} cannot type text", args.machine));
    }
    let mut cart_save = media_backends::image::CartAutosave::default();
    // `--record`: begun here, fed after every frame, finished at the end.
    let mut recorder = match &args.record {
        Some(path) => {
            let settings = mimic_record::Settings {
                tracks: args.record_tracks,
                ..mimic_record::Settings::default()
            };
            Some(
                mimic_record::Recorder::start(
                    std::path::Path::new(path),
                    &settings,
                    &machine.framebuffer(),
                )
                .map_err(|e| format!("--record: {e}"))?,
            )
        }
        None => None,
    };
    let mut chunk = Vec::new();
    while frames < args.frames {
        if frames >= args.type_at {
            if let Some(text) = to_type.take() {
                if feed.push(text) == 0 {
                    return Err("--type: too much text".into());
                }
            }
            for ev in feed.feed(machine.as_mut()) {
                machine.input(ev);
            }
        }
        let stop = machine.run_frame(&mut dbg);
        if args.wav.is_some() || recorder.is_some() {
            chunk.clear();
            let f = machine.audio(&mut chunk);
            format = Some(f);
            if args.wav.is_some() {
                audio.extend_from_slice(&chunk);
            }
            if let Some(r) = &mut recorder {
                r.audio(&chunk, f).map_err(|e| format!("--record: {e}"))?;
            }
        }
        match stop {
            StopReason::FrameDone => {
                frames += 1;
                if let Some(r) = &mut recorder {
                    r.frame(&machine.framebuffer())
                        .map_err(|e| format!("--record: {e}"))?;
                }
                if args.cart_write {
                    cart_saved(cart_save.frame(machine.as_mut()), &args)?;
                }
                if (decay > 0.0 || color != video_crt::VectorColor::Phosphor)
                    && args.screen.is_none()
                {
                    if let Some(v) = machine.vectors() {
                        let f = machine.framebuffer();
                        let px = phosphor.process(&v, f.width, f.height, decay, color).2;
                        glow = Some(px.to_vec());
                    }
                }
                if let (Some(path), true) = (&args.snapshot, args.snapshot_every > 0) {
                    if frames % args.snapshot_every == 0 {
                        let p = std::path::Path::new(path);
                        let stem = p
                            .file_stem()
                            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                        let file = p.with_file_name(format!("{stem}-{frames:05}.png"));
                        let png = snapshot_png(
                            machine.as_ref(),
                            &args,
                            glow.as_deref(),
                            overlay.as_ref(),
                        )?;
                        fs::write(&file, png)
                            .map_err(|e| format!("cannot write {}: {e}", file.display()))?;
                    }
                }
            }
            other => {
                eprintln!("stopped after {frames} frame(s): {other:?}");
                code = ExitCode::from(2);
                break;
            }
        }
    }

    if args.cart_write {
        cart_saved(cart_save.finish(machine.as_mut()), &args)?;
    }
    if let Some(path) = &args.snapshot {
        let png = snapshot_png(machine.as_ref(), &args, glow.as_deref(), overlay.as_ref())?;
        fs::write(path, png).map_err(|e| format!("cannot write {path}: {e}"))?;
    }
    if let (Some(path), Some(format)) = (&args.wav, format) {
        fs::write(path, wav(&audio, format)).map_err(|e| format!("cannot write {path}: {e}"))?;
    }
    if let Some(r) = recorder {
        let path = r.path().display().to_string();
        let s = r.finish().map_err(|e| format!("--record: {e}"))?;
        eprintln!("recorded {path}: {:.1} s, {} frame(s)", s.seconds, s.frames);
    }
    if let Some(path) = &args.save_state {
        fs::write(path, machine.save_state()).map_err(|e| format!("cannot write {path}: {e}"))?;
    }
    match machine.beam() {
        Some(b) => println!(
            "{}: {frames} frame(s), beam at frame {} line {} cycle {}",
            args.machine, b.frame, b.line, b.cycle
        ),
        None => println!("{}: {frames} frame(s)", args.machine),
    }
    Ok(code)
}

/// `--cart-write`: says that the cartridge's flash went into its file, or
/// why it did not.
fn cart_saved(
    done: Option<Result<String, mimic_core::media::MediaError>>,
    args: &Args,
) -> Result<(), String> {
    let file = args.cart.as_deref().unwrap_or("the cartridge");
    match done {
        None => Ok(()),
        Some(Ok(_)) => {
            eprintln!("{file}: flash saved");
            Ok(())
        }
        Some(Err(e)) => Err(format!("{file}: flash not saved: {e}")),
    }
}

/// A RIFF/WAVE file with 16-bit PCM samples.
fn wav(samples: &[i16], format: mimic_core::AudioFormat) -> Vec<u8> {
    let channels = u16::from(format.channels.max(1));
    let data_len = (samples.len() * 2) as u32;
    let byte_rate = format.sample_rate * u32::from(channels) * 2;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&channels.to_le_bytes());
    v.extend_from_slice(&format.sample_rate.to_le_bytes());
    v.extend_from_slice(&byte_rate.to_le_bytes());
    v.extend_from_slice(&(channels * 2).to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        v.extend_from_slice(&s.to_le_bytes());
    }
    v
}

fn main() -> ExitCode {
    // Start profiles (profiles.yaml) become flags in front of the others.
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut notes = Vec::new();
    let argv = match mimic_profile::prepare(&raw, mimic_profile::Frontend::Headless, &mut notes) {
        Ok(mimic_profile::Prepared::Run(a, _)) => a,
        Ok(mimic_profile::Prepared::Done(text)) => {
            print!("{text}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    for n in notes {
        eprintln!("{n}");
    }
    let args = match parse_args(argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    if args.version {
        println!("{}", mimic_core::version::banner());
        return ExitCode::SUCCESS;
    }
    if args.help {
        println!(
            "{}
{USAGE}

{}",
            mimic_core::version::banner(),
            hardware::USAGE
        );
        return ExitCode::SUCCESS;
    }
    run(args).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    })
}

/// `--type`'s text: `\n` is RETURN, `\\` a backslash.
fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Result<Args, String> {
        parse_args(s.split_whitespace().map(String::from))
    }

    #[test]
    fn wav_header() {
        let w = wav(
            &[1, -1],
            mimic_core::AudioFormat {
                sample_rate: 48_000,
                channels: 1,
            },
        );
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(w.len(), 48);
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 48_000);
        assert_eq!(&w[44..], &[1, 0, 0xff, 0xff]);
    }

    #[test]
    fn defaults() {
        let a = parse("").unwrap();
        assert_eq!(a.machine, "sim6502");
        assert_eq!(a.frames, 1);
        assert!(a.realtime);
        assert_eq!(a.debug, None);
    }

    #[test]
    fn options_and_debug_address() {
        let a = parse("--machine c64 --frames 300 --option start=0810 --debug --run").unwrap();
        assert_eq!(a.machine, "c64");
        assert_eq!(a.frames, 300);
        assert_eq!(a.config.options["start"], "0810");
        assert_eq!(a.debug, Some(DEFAULT_DEBUG_ADDR.parse().unwrap()));
        assert!(a.run);
        let a = parse("--debug 127.0.0.1:7000").unwrap();
        assert_eq!(a.debug, Some("127.0.0.1:7000".parse().unwrap()));
    }

    #[test]
    fn errors() {
        assert!(parse("--frames").is_err());
        assert!(parse("--frames x").is_err());
        assert!(parse("--option novalue").is_err());
        assert!(parse("--bogus").is_err());
        assert!(parse("--disk").is_err());
        assert!(parse("--tape").is_err());
        assert_eq!(
            parse("--cart c.crt --cart-write")
                .map(|a| a.cart.filter(|_| a.cart_write))
                .unwrap()
                .as_deref(),
            Some("c.crt")
        );
        assert_eq!(
            parse("--tape t.tap").unwrap().tape.as_deref(),
            Some("t.tap")
        );
        assert!(parse("--wav").is_err());
        assert_eq!(parse("--crt 1702").unwrap().crt, Some(("1702".into(), 2)));
        assert_eq!(
            parse("--crt pal-tv:3").unwrap().crt,
            Some(("pal-tv".into(), 3))
        );
        assert!(parse("--crt 1702:x").is_err());
        let a = parse("--disk x.d64 --autostart").unwrap();
        assert_eq!(a.disk, ["x.d64"]);
        assert_eq!(a.config.options["autostart"], "on");
        let a = parse("--disk a.adf --disk b.adf").unwrap();
        assert_eq!(a.disk, ["a.adf", "b.adf"]);
    }
}
