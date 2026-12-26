//! The MEGA65 with the user's ROM (`~/.mimic/roms/mega65/mega65.rom` or
//! `EMU_ROM_DIR`): the Open ROMs (LGPL-3), later the official 920xxx ROM.
//!
//!     cargo test -p mimic-tests --release --test mega65_boot -- --ignored

use mimic_core::input::{InputEvent, InputTarget, MachineKey, TimedInput};
use mimic_core::registry::MachineConfig;
use mimic_core::{DebugHooks, DeviceId, Machine, MemSpaceId, Size};

fn mega65() -> Box<dyn Machine> {
    let dir = media_backends::roms::env_dir().expect("no ROM folder");
    let config = MachineConfig {
        roms: media_backends::roms::load(&dir, "mega65").expect("ROMs"),
        ..MachineConfig::default()
    };
    mimic_machines::registry()
        .create("mega65", &config)
        .unwrap()
}

fn run(m: &mut dyn Machine, frames: u32) {
    let mut dbg = DebugHooks::new();
    for _ in 0..frames {
        m.run_frame(&mut dbg);
    }
}

const PHYS: MemSpaceId = MemSpaceId(1);

fn phys(m: &mut dyn Machine, a: u32, n: u32) -> Vec<u8> {
    let cpu = m.debug_target(DeviceId("cpu")).unwrap();
    (0..n)
        .map(|i| cpu.peek(PHYS, a + i, Size::Byte).unwrap() as u8)
        .collect()
}

/// The screen's text (screen codes) at the VIC-IV's screen pointer
/// (`$D060`–`$D062`), `$D058` bytes a row.
fn screen(m: &mut dyn Machine) -> String {
    let regs = phys(m, 0x0ffd_3058, 0x0b);
    let step = u32::from(regs[0]) | u32::from(regs[1]) << 8;
    let base = u32::from(regs[8]) | u32::from(regs[9]) << 8 | u32::from(regs[10]) << 16;
    let mut out = String::new();
    let rows = u32::from(phys(m, 0x0ffd_307b, 1)[0]).clamp(1, 50);
    for row in 0..rows {
        for &c in &phys(m, base + row * step, step.min(80)) {
            let c = c & 0x7f;
            out.push(match c {
                0 => '@',
                1..=26 => (b'A' + c - 1) as char,
                0x20..=0x3f => c as char,
                _ => ' ',
            });
        }
        out.push('\n');
    }
    out
}

/// The Open ROMs (release 2021-08-24) start in direct start: their banner,
/// the system summary and READY. on the 80 x 50 screen.
#[test]
#[ignore = "needs the MEGA65 ROM (mega65/mega65.rom)"]
fn open_roms_boot_to_ready() {
    let mut m = mega65();
    let m = m.as_mut();
    run(m, 200);
    let t = screen(m);
    assert!(t.contains("OPEN ROMS BASIC & KERNAL"), "{t}");
    assert!(t.contains("BASIC BYTES FREE"), "{t}");
    assert!(t.contains("VIDEO    : 80X50 PAL"), "{t}");
    assert!(t.contains("READY."), "{t}");
    assert!(
        t.contains("BOARD    : MEGA65 R3"),
        "the model ID at $D629: {t}"
    );
}

/// FNV-1a over the picture's RGB bytes.
fn picture_hash(m: &dyn Machine) -> u64 {
    let f = m.framebuffer();
    let mimic_core::frame::PixelData::Rgb(pixels) = f.pixels else {
        panic!("RGB frame")
    };
    pixels
        .iter()
        .flat_map(|p| [p.r, p.g, p.b])
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        })
}

/// The Open ROMs' start screen against its reference picture (checked by
/// eye: the MEGA logo with its colour bars, the banner, the system
/// summary and READY. with the cursor, white on blue, in the 640 × 400
/// area of the 720 × 576 frame; then fixed by its hash).
/// `EMU_SNAPSHOT_DIR` saves it as `mega65-open-roms.png`.
#[test]
#[ignore = "needs the MEGA65 ROM (mega65/mega65.rom)"]
fn open_roms_start_screen_matches_its_reference() {
    let mut m = mega65();
    let m = m.as_mut();
    run(m, 200);
    let hash = picture_hash(m);
    if let Ok(d) = std::env::var("EMU_SNAPSHOT_DIR") {
        let png = mimic_preview::encode_png(&m.framebuffer());
        std::fs::write(std::path::Path::new(&d).join("mega65-open-roms.png"), png).unwrap();
        eprintln!("picture hash {hash:016x}");
    }
    assert_eq!(hash, OPEN_ROMS_REFERENCE, "picture hash {hash:016x}");
}

/// The reference picture's hash (2026-12-22: H640 text 2 pixels further left).
const OPEN_ROMS_REFERENCE: u64 = 0x24d4_a4c5_ade9_9a95;

/// The C65 matrix keys (column × 8 + row) that type `c`, with SHIFT first
/// where needed.
fn keys(c: char) -> Vec<u16> {
    const LSHIFT: u16 = 15;
    let k = |col: u16, row: u16| col * 8 + row;
    let letters = [
        (1, 2),
        (3, 4),
        (2, 4),
        (2, 2),
        (1, 6),
        (2, 5),
        (3, 2),
        (3, 5),
        (4, 1),
        (4, 2),
        (4, 5),
        (5, 2),
        (4, 4),
        (4, 7),
        (4, 6),
        (5, 1),
        (7, 6),
        (2, 1),
        (1, 5),
        (2, 6),
        (3, 6),
        (3, 7),
        (1, 1),
        (2, 7),
        (3, 1),
        (1, 4),
    ];
    let digits = [
        (4, 3),
        (7, 0),
        (7, 3),
        (1, 0),
        (1, 3),
        (2, 0),
        (2, 3),
        (3, 0),
        (3, 3),
        (4, 0),
    ];
    match c {
        'A'..='Z' => {
            let (col, row) = letters[(c as u8 - b'A') as usize];
            vec![k(col, row)]
        }
        '0'..='9' => {
            let (col, row) = digits[(c as u8 - b'0') as usize];
            vec![k(col, row)]
        }
        ' ' => vec![k(7, 4)],
        '\n' => vec![k(0, 1)],
        '+' => vec![k(5, 0)],
        '-' => vec![k(5, 3)],
        '*' => vec![k(6, 1)],
        '=' => vec![k(6, 5)],
        ':' => vec![k(5, 5)],
        ';' => vec![k(6, 2)],
        ',' => vec![k(5, 7)],
        '.' => vec![k(5, 4)],
        '/' => vec![k(6, 7)],
        '"' => vec![LSHIFT, k(7, 3)],
        '$' => vec![LSHIFT, k(1, 3)],
        '(' => vec![LSHIFT, k(3, 3)],
        ')' => vec![LSHIFT, k(4, 0)],
        _ => panic!("no key for {c:?}"),
    }
}

fn type_text(m: &mut dyn Machine, text: &str) {
    for c in text.chars() {
        let ks = keys(c);
        for (down, list) in [
            (true, ks.clone()),
            (false, ks.iter().rev().copied().collect()),
        ] {
            let now = m.now().0;
            for k in list {
                m.input(TimedInput {
                    at: mimic_core::Cycle(now),
                    target: InputTarget::Keyboard,
                    event: InputEvent::Key {
                        machine_key: MachineKey(k),
                        down,
                    },
                });
            }
            run(m, 3);
        }
    }
}

/// Typing through the keyboard matrix ($D614/$D613, the Open ROMs' own
/// keyboard handler): a program line, LIST and RUN. (The Open ROMs of
/// 2021-08-24 answer numbers, `PRINT 3` or `A=1`, with their own
/// "?NOT IMPLEMENTED ERROR"; strings work.)
#[test]
#[ignore = "needs the MEGA65 ROM (mega65/mega65.rom)"]
fn open_roms_type_list_and_run() {
    let mut m = mega65();
    let m = m.as_mut();
    run(m, 200);
    type_text(m, "PRINT \"HI\"\n");
    run(m, 10);
    type_text(m, "10 PRINT \"MIMIC\"\n");
    type_text(m, "LIST\n");
    run(m, 10);
    type_text(m, "RUN\n");
    run(m, 20);
    if let Ok(d) = std::env::var("EMU_SNAPSHOT_DIR") {
        let png = mimic_preview::encode_png(&m.framebuffer());
        std::fs::write(std::path::Path::new(&d).join("mega65-typed.png"), png).unwrap();
    }
    let t = screen(m);
    let lines: Vec<&str> = t.lines().map(str::trim_end).collect();
    assert!(lines.contains(&"HI"), "{t}");
    assert_eq!(
        lines.iter().filter(|l| **l == "10 PRINT \"MIMIC\"").count(),
        2,
        "typed and listed: {t}"
    );
    assert!(lines.contains(&"MIMIC"), "{t}");
}

/// A machine with a disk in drive 8.
fn mega65_with_disk(image: Vec<u8>, name: &str) -> Box<dyn Machine> {
    use mimic_core::media::{Media, MediaKind};
    let mut m = mega65();
    let slot = m
        .media_slots()
        .into_iter()
        .find(|s| s.name.starts_with("drive 8"))
        .expect("drive 8");
    m.media_slot(slot.id)
        .unwrap()
        .insert(Media {
            name: name.into(),
            kind: MediaKind::Disk,
            backend: Box::new(media_backends::image::MemoryBackend { data: image }),
        })
        .unwrap();
    m
}

/// A D64 with a BASIC program "HELLO": 10 PRINT "IEC OK".
fn hello_d64() -> Vec<u8> {
    let mut d = media::d64::D64::blank(b"MIMIC", *b"65");
    // Load address $2001 (the Open ROMs' BASIC start), one line, the end.
    let line: &[u8] = &[
        0x99, 0x20, 0x22, b'I', b'E', b'C', b' ', b'O', b'K', 0x22, 0x00,
    ];
    let mut prg = vec![0x01, 0x20];
    let next = 0x2001 + 4 + line.len() as u16;
    prg.extend_from_slice(&next.to_le_bytes());
    prg.extend_from_slice(&10u16.to_le_bytes());
    prg.extend_from_slice(line);
    prg.extend_from_slice(&[0, 0]);
    d.write_file(b"HELLO", 2, &prg).unwrap();
    d.to_bytes()
}

/// The serial bus with a 1541 (true drive, its DOS ROM from the ROM
/// folder's `drives`): the directory and a program load and run.
#[test]
#[ignore = "needs the MEGA65 ROM and the 1541 DOS ROM"]
fn open_roms_load_from_a_1541() {
    let mut m = mega65_with_disk(hello_d64(), "hello.d64");
    let m = m.as_mut();
    assert!(m.devices().iter().any(|d| d.0 == "drive8"), "a true 1541");
    run(m, 200);
    type_text(m, "LOAD \"$\",8\n");
    run(m, 600);
    type_text(m, "LIST\n");
    run(m, 30);
    let t = screen(m);
    assert!(t.contains("\"MIMIC "), "{t}");
    assert!(t.contains("\"HELLO\""), "{t}");
    type_text(m, "LOAD \"HELLO\",8\n");
    run(m, 600);
    type_text(m, "RUN\n");
    run(m, 30);
    if let Ok(d) = std::env::var("EMU_SNAPSHOT_DIR") {
        let png = mimic_preview::encode_png(&m.framebuffer());
        std::fs::write(std::path::Path::new(&d).join("mega65-1541.png"), png).unwrap();
    }
    let t = screen(m);
    assert!(t.lines().any(|l| l.trim_end() == "IEC OK"), "{t}");
}

/// The official ROM: `EMU_MEGA65_ROM`, else the folder's first
/// `mega65/official-*.rom`; `disk` goes into the internal drive.
fn official(options: &[(&str, &str)], disk: Option<Vec<u8>>) -> Box<dyn Machine> {
    let dir = media_backends::roms::env_dir().expect("no ROM folder");
    let path = std::env::var_os("EMU_MEGA65_ROM")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            let mut found: Vec<_> = std::fs::read_dir(dir.join("mega65"))
                .ok()?
                .filter_map(|e| Some(e.ok()?.path()))
                .filter(|p| {
                    let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
                    n.starts_with("official-") && n.ends_with(".rom")
                })
                .collect();
            found.sort();
            found.pop()
        })
        .expect("no official MEGA65 ROM");
    let mut roms = media_backends::roms::load(&dir, "mega65").expect("ROMs");
    roms.insert("mega65-rom".into(), std::fs::read(path).unwrap());
    let mut config = MachineConfig {
        roms,
        ..MachineConfig::default()
    };
    for (k, v) in options {
        // Not an option of the machine, but part of its configuration.
        if *k == "videoformat" {
            config.video_format = mimic_core::frame::VideoStandard::from_arg(v).unwrap();
        } else {
            config.options.insert((*k).into(), (*v).into());
        }
    }
    let mut m = mimic_machines::registry()
        .create("mega65", &config)
        .unwrap();
    if let Some(data) = disk {
        insert(m.as_mut(), "drive 0", data);
    }
    m
}

/// Put a disk image into the slot whose name starts with `slot`.
fn insert(m: &mut dyn Machine, slot: &str, data: Vec<u8>) {
    use mimic_core::media::{Media, MediaKind};
    let slot = m
        .media_slots()
        .into_iter()
        .find(|s| s.name.starts_with(slot))
        .expect("the drive");
    m.media_slot(slot.id)
        .unwrap()
        .insert(Media {
            name: "test".into(),
            kind: MediaKind::Disk,
            backend: Box::new(media_backends::image::MemoryBackend { data }),
        })
        .unwrap();
}

/// Run until `text` is on the screen, `limit` frames at most; whether it is.
fn run_until(m: &mut dyn Machine, text: &str, limit: u32) -> bool {
    for _ in 0..limit.div_ceil(5) {
        if screen(m).contains(text) {
            return true;
        }
        run(m, 5);
    }
    screen(m).contains(text)
}

/// Type `text` and run until it is typed, then `after` frames more.
fn enter(m: &mut dyn Machine, text: &str, after: u32) {
    let (events, end) = m.typed_keys(text, m.now()).expect("typed keys");
    for e in events {
        m.input(e);
    }
    while m.now() < end {
        run(m, 1);
    }
    run(m, after);
}

/// Save the picture under `EMU_SNAPSHOT_DIR`.
fn snapshot(m: &dyn Machine, name: &str) {
    if let Ok(d) = std::env::var("EMU_SNAPSHOT_DIR") {
        let png = mimic_preview::encode_png(&m.framebuffer());
        std::fs::write(std::path::Path::new(&d).join(name), png).unwrap();
    }
}

/// BASIC 65 from the official ROM: numbers, a program listed and run, saved
/// to and loaded from the internal drive's D81; the clock in TI$ and DT$.
#[test]
#[ignore = "needs the official MEGA65 ROM (mega65/official-*.rom)"]
fn official_rom_runs_basic_65_and_uses_a_d81() {
    let disk = media::d64::D64::blank_d81(b"MIMIC", *b"65").to_bytes();
    let mut m = official(&[("rtc", "2026-12-22T10:20:30")], Some(disk));
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    run(m, 5);
    enter(m, "PRINT 2^10;DT$;JOY(2)\n", 5);
    let t = screen(m);
    assert!(t.contains(" 1024 22-DEC-2026  0"), "{t}");
    enter(m, "10 PRINT 5/2\nDSAVE \"T\"\n", 30);
    assert!(screen(m).contains("SAVING 0:T"), "{}", screen(m));
    enter(m, "NEW\nSCNCLR\nDIR\n", 30);
    let t = screen(m);
    assert!(t.contains("\"T\" ") && t.contains("BLOCKS FREE"), "{t}");
    enter(m, "SCNCLR\nRUN \"T\"\n", 40);
    let t = screen(m);
    assert!(t.lines().any(|l| l.trim_end() == " 2.5"), "{t}");
}

/// A BASIC 65 graphics screen (640 × 400, three bitplanes in banks 4 and
/// 5) against its reference picture: a box, a circle and the diagonal from
/// corner to corner, checked by eye, then fixed by its hash.
#[test]
#[ignore = "needs the official MEGA65 ROM (mega65/official-*.rom)"]
fn official_rom_graphics_match_their_reference() {
    let mut m = official(&[], None);
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    run(m, 5);
    enter(
        m,
        "10 SCREEN 640,400,3:LINE 0,0,639,399\n\
         20 PEN 2:CIRCLE 320,200,150\n\
         30 PEN 3:BOX 40,240,200,360,1\n\
         40 GETKEY A$:SCREEN CLOSE\nRUN\n",
        60,
    );
    snapshot(m, "mega65-basic65-screen.png");
    let hash = picture_hash(m);
    assert_eq!(hash, BASIC65_REFERENCE, "picture hash {hash:016x}");
    // A savestate goes on the same way: the key closes the screen.
    let state = m.save_state();
    enter(m, " ", 30);
    let after = (picture_hash(m), m.save_state());
    m.load_state(&state).unwrap();
    enter(m, " ", 30);
    assert!(after == (picture_hash(m), m.save_state()), "the same again");
    assert!(after.0 != hash, "the text screen is back");
}

const BASIC65_REFERENCE: u64 = 0x1d76_575d_eeaa_5bf5;

/// The C64 mode: GO64, its question, BASIC V2 runs a program.
#[test]
#[ignore = "needs the official MEGA65 ROM (mega65/official-*.rom)"]
fn official_rom_goes_64() {
    let mut m = official(&[], None);
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    run(m, 5);
    enter(m, "GO64\n", 5);
    assert!(screen(m).contains("ARE YOU SURE?"), "{}", screen(m));
    enter(m, "Y\n", 5);
    assert!(run_until(m, "38911 BASIC BYTES FREE", 300), "{}", screen(m));
    assert!(run_until(m, "READY.", 50), "{}", screen(m));
    enter(m, "10 PRINT PEEK(53281)AND15;7*6\nRUN\n", 10);
    let t = screen(m);
    assert!(t.lines().any(|l| l.trim_end() == " 6  42"), "{t}");
}

/// The serial bus from BASIC 65: units 8 and 9 are the internal drives;
/// `SET DISK 8 TO 10` gives unit 8 to the true 1541, which lists a D64 and loads
/// its program.
#[test]
#[ignore = "needs the official MEGA65 ROM and the 1541 DOS ROM"]
fn official_rom_loads_from_a_1541() {
    let mut m = official(&[("drive8", "1541")], None);
    insert(m.as_mut(), "drive 8", hello_d64());
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    run(m, 5);
    enter(m, "SET DISK 8 TO 10\nSCNCLR\nDIR\n", 0);
    assert!(run_until(m, "BLOCKS FREE", 500), "{}", screen(m));
    assert!(screen(m).contains("\"HELLO\""), "{}", screen(m));
    enter(m, "SCNCLR\nRUN \"HELLO\"\n", 0);
    assert!(run_until(m, "\nIEC OK", 500), "{}", screen(m));
}

/// BASIC 65 and the 8 MB attic RAM: POKE and PEEK, a DMA copy of the screen
/// there and back, a file loaded to and saved from it.
#[test]
#[ignore = "needs the official MEGA65 ROM"]
fn official_rom_uses_the_attic_ram() {
    let disk = media::d64::D64::blank_d81(b"MIMIC", *b"65").to_bytes();
    let mut m = official(&[], Some(disk));
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    run(m, 5);
    enter(m, "POKE $8000000,65:POKE $87FFFFF,66\n", 5);
    enter(m, "PRINT PEEK($8000000);PEEK($87FFFFF)\n", 5);
    assert!(screen(m).contains(" 65  66"), "{}", screen(m));
    enter(m, "SCNCLR:PRINT \"ATTIC\":EDMA 0,4000,$0800,$8100000\n", 5);
    enter(m, "SCNCLR\n", 5);
    assert!(!screen(m).contains("ATTIC"));
    enter(m, "EDMA 0,160,$8100000,$0800\n", 5);
    assert!(screen(m).contains("ATTIC"), "{}", screen(m));
    assert_eq!(phys(m, 0x0810_0000, 2), phys(m, 0x0800, 2));
    enter(m, "SCNCLR:BSAVE \"A\",P($8100000) TO P($8100100)\n", 60);
    enter(m, "BLOAD \"A\",P($8200000)\n", 60);
    let t = screen(m);
    assert_eq!(phys(m, 0x0820_0000, 256), phys(m, 0x0810_0000, 256), "{t}");
}

/// An enhanced DMA list poked from BASIC 65: a line of slope 1/2 (options
/// `$87`–`$8F`) into the attic RAM, over columns of 8 cells (512 bytes).
#[test]
#[ignore = "needs the official MEGA65 ROM"]
fn official_rom_draws_a_line_by_dma() {
    let mut m = official(&[], None);
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    run(m, 5);
    enter(m, "NEW\n", 5);
    enter(
        m,
        "10 DATA 11,129,128,135,248,136,1,139,0,140,128,143,128,0\n",
        5,
    );
    enter(m, "20 DATA 3,32,0,7,0,0,0,0,0,0,0,0\n", 5);
    enter(m, "30 FOR I=0 TO 25:READ A:POKE $1600+I,A:NEXT\n", 5);
    enter(m, "40 POKE $D702,0:POKE $D701,$16:POKE $D705,0\n", 5);
    enter(m, "RUN\n", 60);
    // 32 bytes: the first pixel three times, then 29 more.
    let got: Vec<usize> = (0..0x1000)
        .zip(phys(m, 0x0800_0000, 0x1000))
        .filter(|&(_, v)| v == 7)
        .map(|(a, _)| a)
        .collect();
    let mut want: Vec<usize> = (0..30usize)
        .map(|x| x / 8 * 512 + x % 8 + 8 * x.div_ceil(2))
        .collect();
    want.sort_unstable();
    assert_eq!(got, want, "{}", screen(m));
}

/// The Display Address Translator reads what BASIC 65 drew: a line from
/// (40, 19) to (47, 19) is byte column 5, and a byte written there shows.
#[test]
#[ignore = "needs the official MEGA65 ROM"]
fn official_rom_bitplanes_through_the_address_translator() {
    let mut m = official(&[], None);
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    run(m, 5);
    enter(m, "NEW\n", 5);
    enter(m, "10 SCREEN 320,200,2:PEN 1:LINE 40,19,47,19\n", 5);
    enter(
        m,
        "20 POKE $D03C,5,19:A=PEEK($D040):POKE $D03D,18:B=PEEK($D040)\n",
        5,
    );
    enter(
        m,
        "30 POKE $D03D,30:POKE $D040,$F0:C=PIXEL(43,30):D=PIXEL(44,30)\n",
        5,
    );
    enter(m, "40 SCREEN CLOSE:PRINT A;B;C;D\n", 5);
    enter(m, "RUN\n", 120);
    assert!(screen(m).contains("255  0  1  0"), "{}", screen(m));
}

/// Layers by GOTOX and alpha blending set up from BASIC 65 (40 columns):
/// a full-colour character over text, seen through, and a blended one.
#[test]
#[ignore = "needs the official MEGA65 ROM"]
fn official_rom_shows_layers_and_blends() {
    let mut m = official(&[], None);
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    run(m, 5);
    for line in [
        // Character $1000 at $40000: columns 0 (yellow, 7) and 4 (half).
        "10 GRAPHIC CLR:S=$50000:FOR I=0 TO 63:POKE $40000+I,0:NEXT",
        "20 FOR I=0 TO 7:POKE $40000+I*8,7:POKE $40004+I*8,128:NEXT",
        "30 FOR I=0 TO 1999:POKE S+I,0:POKE $FF82000+I,0:NEXT",
        // Cells: a full one, GOTOX 0 (transparent), the character, the same
        // blended, GOTOX 320, a space.
        "50 FOR I=0 TO 11:READ A,B:POKE S+I,A:POKE $FF82000+I,B:NEXT",
        "60 DATA 160,0,0,1,0,144,0,0,0,0,16,0,0,32,16,1,64,16,1,0,32,0,0,1",
        "70 BORDER 0:BACKGROUND 0",
        // $D031 first: a hot register, it sets the pointers (and the text to
        // X 42: the ROM leaves XSCROLL at 1 for its 80 columns).
        "80 POKE $D031,PEEK($D031) AND 127:WPOKE $D060,0:POKE $D062,5",
        "90 WPOKE $D064,$2000:WPOKE $D058,80:POKE $D054,$C5",
        "95 GOTO 95",
    ] {
        enter(m, &format!("{line}\n"), 5);
    }
    enter(m, "RUN\n", 600);
    snapshot(m, "mega65-layers.png");
    let fb = m.framebuffer();
    let mimic_core::frame::PixelData::Rgb(px) = fb.pixels else {
        panic!("an RGB picture");
    };
    let at = |i: usize| {
        let p = px[90 * fb.width as usize + 42 + 2 * i];
        (p.r, p.g, p.b)
    };
    let (white, black) = (at(1), (0, 0, 0));
    assert_eq!(white, (239, 239, 239), "{}", screen(m));
    // White is 240 in the ROM's palette, opaque is 255/256.
    // The layer's yellow pixel; white by 7/256 and by half; nothing.
    assert_eq!([at(8), at(12), at(9)], [(6, 6, 6), (120, 120, 120), black]);
    let yellow = at(0);
    assert!(yellow.0 > 200 && yellow.2 < 100, "{yellow:?}");
}

/// Audio DMA from BASIC 65: a looping square wave of 32 bytes at frequency
/// 13255 (40.5 MHz * 13255 / 2^24 / 32 = 1000 Hz) on the left.
#[test]
#[ignore = "needs the official MEGA65 ROM"]
fn official_rom_plays_a_sample_by_dma() {
    let mut m = official(&[], None);
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    run(m, 5);
    enter(m, "NEW\n", 5);
    enter(
        m,
        "10 FOR I=0 TO 15:POKE $1600+I,64:POKE $1610+I,192:NEXT\n",
        5,
    );
    enter(m, "20 DATA 0,22,0,199,51,0,32,22,255,0,22,0\n", 5);
    enter(m, "30 FOR I=1 TO 12:READ A:POKE $D720+I,A:NEXT\n", 5);
    enter(m, "40 POKE $D711,128:POKE $D720,$C2\n", 5);
    enter(m, "RUN\n", 60);
    let mut sound = Vec::new();
    m.audio(&mut sound);
    sound.clear();
    run(m, 50);
    m.audio(&mut sound);
    let left: Vec<i16> = sound.iter().step_by(2).copied().collect();
    // Half of peak to peak: the SIDs add a constant level.
    let ends = |v: &[i16]| {
        let (lo, hi) = (v.iter().min().unwrap(), v.iter().max().unwrap());
        (i32::from(*lo), i32::from(*hi))
    };
    let level = |v: &[i16]| (ends(v).1 - ends(v).0) / 2;
    let middle = (ends(&left).0 + ends(&left).1) / 2;
    let high = |s: i16| i32::from(s) >= middle;
    let rises = left
        .windows(2)
        .filter(|w| !high(w[0]) && high(w[1]))
        .count();
    assert!((998..=1002).contains(&rises), "{rises}: {}", screen(m));
    let right: Vec<i16> = sound.iter().skip(1).step_by(2).copied().collect();
    // The mixer: $BEBE on the left, $4040 on the right.
    assert!((11_500..13_000).contains(&level(&left)), "{}", level(&left));
    assert!((3_800..4_600).contains(&level(&right)), "{}", level(&right));
}

/// BASIC 65 in NTSC: 480 lines a frame, the text at the top of the display
/// area, a sprite at the C64's position; C64 mode; and the switch to PAL and
/// back that the user guide's example makes with `$D06F`.
#[test]
#[ignore = "needs the official MEGA65 ROM"]
fn official_rom_runs_in_ntsc() {
    let mut m = official(&[("videoformat", "ntsc")], None);
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    assert_eq!(m.framebuffer().height, 480);
    run(m, 5);
    enter(m, "PRINT PEEK($D06F) AND 128;PEEK($D048);PEEK($D04A)\n", 20);
    assert!(screen(m).contains("128  42  185"), "{}", screen(m));
    snapshot(m, "mega65-ntsc.png");
    enter(m, "POKE $D06F,PEEK($D06F) XOR 128\n", 20);
    assert_eq!(m.framebuffer().height, 576);
    enter(m, "PRINT PEEK($D06F) AND 128;PEEK($D048)\n", 20);
    snapshot(m, "mega65-ntsc-to-pal.png");
    enter(m, "POKE $D06F,PEEK($D06F) XOR 128\n", 20);
    assert_eq!(m.framebuffer().height, 480);
    snapshot(m, "mega65-ntsc-again.png");
    enter(m, "GO64\n", 60);
    enter(m, "Y\n", 0);
    run(m, 200);
    snapshot(m, "mega65-ntsc-c64.png");
    assert_eq!(m.framebuffer().height, 480);
}

/// tools/mega65_hwdisk.py's disk (`EMU_M65_HWDISK=hw.d81`) run in mimic: it
/// measures and saves its results onto the disk, which is kept as
/// target/tmp/mega65-hwdisk.d81 for `python tools/mega65_hwdisk.py results
/// IN.d81 --against …` next to a real MEGA65's.
#[test]
#[ignore = "needs the official MEGA65 ROM and EMU_M65_HWDISK"]
fn hardware_disk_measures_and_saves() {
    let Ok(path) = std::env::var("EMU_M65_HWDISK") else {
        eprintln!("EMU_M65_HWDISK not set");
        return;
    };
    let mut m = official(&[], Some(std::fs::read(path).expect("EMU_M65_HWDISK")));
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    run(m, 5);
    enter(m, "RUN \"MEASURE\"\n", 0);
    let done = run_until(m, "SAVED AS RESULTS", 3000);
    eprintln!("{}", screen(m));
    assert!(
        done,
        "PC {:?}",
        m.debug_target(DeviceId("cpu")).unwrap().regs().get("PC")
    );
    let slot = m
        .media_slots()
        .into_iter()
        .find(|s| s.name.starts_with("drive 0"))
        .unwrap();
    let slot = m.media_slot(slot.id).unwrap();
    slot.flush().expect("flush");
    let mut media = slot.eject().expect("the disk");
    let mut data = vec![0u8; media.backend.len() as usize];
    media.backend.read(0, &mut data).unwrap();
    let disk = media::d64::D64::parse(&data).unwrap();
    let (_, results) = disk.read_file(b"RESULTS").expect("no results");
    assert_eq!(&results[2..10], b"MIMICM65");
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("mega65-hwdisk.d81");
    std::fs::write(&out, &data).unwrap();
    eprintln!("saved {}", out.display());
}

/// Tool: type `M65_TYPE` (lines split at `|`; `~N` alone waits N frames)
/// into the official ROM and print the screen after each line.
#[test]
#[ignore = "tool; needs the official MEGA65 ROM"]
fn official_session() {
    let Ok(script) = std::env::var("M65_TYPE") else {
        return;
    };
    let disk = match std::env::var("M65_D81") {
        Ok(f) if !f.is_empty() => std::fs::read(f).unwrap(),
        _ => media::d64::D64::blank_d81(b"MIMIC", *b"65").to_bytes(),
    };
    let mut m = official(&[], Some(disk));
    let m = m.as_mut();
    assert!(run_until(m, "READY.", 400), "{}", screen(m));
    run(m, 5);
    for (i, line) in script.split('|').enumerate() {
        if let Some(n) = line.strip_prefix('~') {
            run(m, n.parse().unwrap());
        } else {
            enter(m, &format!("{line}\n"), 30);
        }
        let cpu = m.debug_target(DeviceId("cpu")).unwrap();
        eprintln!("--- {i} {line} (PC ${:04X})", cpu.regs().get("PC").unwrap());
        if std::env::var_os("M65_REGS").is_some() {
            for (k, row) in phys(m, 0x0ffd_3000, 0x80).chunks(16).enumerate() {
                eprintln!("D0{k}0 {row:02x?}");
            }
        }
        let t = screen(m);
        for l in t.lines().filter(|l| !l.trim().is_empty()) {
            eprintln!("|{}", l.trim_end());
        }
        let tag = std::env::var("M65_TAG").unwrap_or_else(|_| "m65".into());
        snapshot(m, &format!("{tag}-{i}.png"));
    }
}

/// A folder as the SD card for the real hypervisor, removed at the end.
struct Card(std::path::PathBuf);

impl Card {
    /// With the official ROM as `MEGA65.ROM`, the freezer, and two D81
    /// images; the start's `MEGA65.D81` and `OTHER.D81`.
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("mimic-hyppo-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        let roms = media_backends::roms::env_dir().unwrap().join("mega65");
        let put = |to: &str, data: Vec<u8>| std::fs::write(p.join(to), data).unwrap();
        put(
            "MEGA65.ROM",
            std::fs::read(roms.join("official-920413.rom")).expect("the official ROM"),
        );
        if let Ok(f) = std::fs::read(roms.join("FREEZER.M65")) {
            put("FREEZER.M65", f);
        }
        let d81 = |n: &[u8]| media::d64::D64::blank_d81(n, *b"65").to_bytes();
        put("MEGA65.D81", d81(b"FIRST"));
        put("OTHER.D81", d81(b"SECOND"));
        Self(p)
    }

    /// The machine started by Hyppo from this card, at BASIC's READY.
    fn boot(&self) -> Box<dyn Machine> {
        // The built-in ROM is the Open ROMs' (as the FPGA has it): the
        // official one can only come from the card.
        let dir = media_backends::roms::env_dir().expect("no ROM folder");
        let config = MachineConfig {
            roms: media_backends::roms::load(&dir, "mega65").expect("ROMs"),
            options: [("boot".to_string(), "hyppo".to_string())].into(),
            ..MachineConfig::default()
        };
        let mut m = mimic_machines::registry()
            .create("mega65", &config)
            .unwrap();
        let path = self.0.to_string_lossy();
        media_backends::block::insert_all(m.as_mut(), "mega65", Some(&path), &[]).unwrap();
        assert!(
            run_until(m.as_mut(), "BASIC 65 V920413", 600),
            "{}",
            screen(m.as_mut())
        );
        run(m.as_mut(), 30);
        m
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Hyppo starts the machine from the card: the ROM, `MEGA65.D81` in drive
/// 8, a file saved to it, another image mounted by BASIC's MOUNT (Hyppo's
/// file services), and all of it back in the folder.
#[test]
#[ignore = "needs HICKUP.M65 and the official MEGA65 ROM"]
fn hyppo_boots_from_a_folder_and_mounts_its_images() {
    let card = Card::new("boot");
    let mut m = card.boot();
    let m = m.as_mut();
    snapshot(m, "mega65-hyppo.png");
    let pal = m.framebuffer().height == 576;
    assert!(pal, "the configuration sector's video standard");
    enter(m, "10 PRINT 5/2\nDSAVE \"T\"\nSCNCLR\nDIR\n", 60);
    let t = screen(m);
    assert!(t.contains("FIRST") && t.contains("\"T\" "), "{t}");
    enter(m, "SCNCLR\nMOUNT \"OTHER.D81\"\nDIR\n", 60);
    let t = screen(m);
    assert!(t.contains("SECOND") && !t.contains("\"T\" "), "{t}");
    // A state taken now goes on the same way.
    let state = m.save_state();
    enter(m, "PRINT 6*7\n", 10);
    let after = m.save_state();
    m.load_state(&state).unwrap();
    enter(m, "PRINT 6*7\n", 10);
    assert!(m.save_state() == after, "deterministic after loading");
    // The machine writes a quiet card back by itself.
    run(m, 130);
    let d = std::fs::read(card.0.join("MEGA65.D81")).unwrap();
    // The first directory entry's name (track 40, sector 3).
    assert_eq!(d[0x61b05..0x61b07], [b'T', 0xa0]);
}

/// RESTORE held for half a second: Hyppo saves the machine to the card's
/// system partition and starts the freezer.
#[test]
#[ignore = "needs HICKUP.M65, FREEZER.M65 and the official MEGA65 ROM"]
fn restore_held_starts_the_freezer() {
    let card = Card::new("freeze");
    let mut m = card.boot();
    let m = m.as_mut();
    enter(m, "SCNCLR\nPRINT 6*7\n", 10);
    press(m, 72, 25);
    assert!(run_until_wide(m, "PAUSED STATE", 700), "{}", wide(m));
    run(m, 50);
    snapshot(m, "mega65-freezer.png");
    let t = wide(m);
    assert!(t.contains("IMAGE:D81"), "{t}");
    // F3 goes on where BASIC was, twice.
    press(m, 5, 5);
    run(m, 200);
    assert!(screen(m).contains(" 42 "), "{}", screen(m));
    enter(m, "PRINT 5*5\n", 10);
    let t = screen(m);
    assert!(t.contains(" 42 ") && t.contains(" 25 "), "{t}");
    // Tapped, RESTORE does not freeze.
    press(m, 72, 3);
    run(m, 60);
    assert!(screen(m).contains(" 25 "), "{}", screen(m));
    // The state is in the card's slot 0 with the picture's thumbnail: a
    // sector of the screen's blue (and the 8 columns beyond the 720 pixels).
    // The machine writes a quiet card back by itself.
    run(m, 130);
    let file = std::fs::read(card.0.join(media_backends::mega65_card::FILE)).unwrap();
    assert!(file.len() > 900 * 512, "{} bytes", file.len());
    assert!(file.chunks(512).any(
        |s| s.iter().all(|b| [0, 3].contains(b)) && s.iter().filter(|b| **b == 3).count() > 400
    ));
}

/// The freezer's screen: two bytes a character, read as one without the
/// zero bytes between, and without the spaces it spreads titles with.
fn wide(m: &mut dyn Machine) -> String {
    let t: String = screen(m).chars().filter(|c| !"\n@".contains(*c)).collect();
    t.replace("  ", "\u{1}")
        .replace(' ', "")
        .replace('\u{1}', " ")
}

fn run_until_wide(m: &mut dyn Machine, text: &str, limit: u32) -> bool {
    for _ in 0..limit.div_ceil(10) {
        if wide(m).contains(text) {
            return true;
        }
        run(m, 10);
    }
    false
}

/// Hold a key for `frames`.
fn press(m: &mut dyn Machine, key: u16, frames: u32) {
    for down in [true, false] {
        m.input(TimedInput {
            at: m.now(),
            target: InputTarget::Keyboard,
            event: InputEvent::Key {
                machine_key: MachineKey(key),
                down,
            },
        });
        run(m, if down { frames } else { 1 });
    }
}
