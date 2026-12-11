//! Sinclair QL (Phase 21) with the user's QDOS ROMs (`EMU_ROM_DIR` or
//! `~/.mimic/roms`, folder `ql`, `sinclair` or `zx81`: `ql_js.rom`,
//! `ql_jm.rom`, `minerva.rom`, 48 KB each). Each test passes over a ROM
//! that is missing.
//!
//!     cargo test -p mimic-tests --release --test ql_boot -- --ignored --nocapture

use machine_ql::keyboard::keys;
use machine_ql::Ql;
use mimic_core::machine::Machine;
use mimic_core::registry::MachineConfig;
use mimic_core::{DebugHooks, StopReason};

const SECOND: usize = 50;

fn machine(rom: &str, options: &[(&str, &str)]) -> Option<Ql> {
    let dir = media_backends::roms::env_dir()?;
    let roms = media_backends::roms::load(&dir, "ql").expect("ROMs");
    let role = format!("ql-{rom}");
    if !roms.contains_key(&role) && !roms.contains_key(rom) {
        eprintln!("no {role} ROM, skipped");
        return None;
    }
    let mut config = MachineConfig {
        roms,
        ..MachineConfig::default()
    };
    config.options.insert("rom".into(), rom.into());
    for (k, v) in options {
        config.options.insert((*k).into(), (*v).into());
    }
    Some(Ql::new(&config).expect("machine"))
}

fn run(m: &mut Ql, frames: usize) {
    let mut dbg = DebugHooks::new();
    for _ in 0..frames {
        assert_eq!(m.run_frame(&mut dbg), StopReason::FrameDone);
    }
}

/// The picture as a PNG in `target/` (for a failed test).
fn dump(m: &Ql, name: &str) -> std::path::PathBuf {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target")
        .join(format!("ql-{name}.png"));
    let pal = machine_ql::zx8301::PALETTE;
    let rgb: Vec<u8> = m
        .pixels()
        .iter()
        .flat_map(|&p| {
            let c = pal[usize::from(p)];
            [c.r, c.g, c.b]
        })
        .collect();
    let f = std::fs::File::create(&path).expect("png file");
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), 512, 256);
    e.set_color(png::ColorType::Rgb);
    e.write_header()
        .and_then(|mut w| w.write_image_data(&rgb))
        .expect("png");
    path
}

fn wait_for(m: &mut Ql, want: &str, frames: usize) {
    let mut dbg = DebugHooks::new();
    for _ in 0..frames {
        m.run_frame(&mut dbg);
        if m.screen_has(want) {
            return;
        }
    }
    let path = dump(m, &want.replace(|c: char| !c.is_ascii_alphanumeric(), "_"));
    panic!(
        "no '{want}' on the screen after {frames} frames (pc {:05x}), picture {}",
        m.cpu().pc(),
        path.display()
    );
}

/// RAM test, F1/F2, SuperBASIC, and a line typed and run.
fn boots_to_superbasic(rom: &str) {
    let Some(mut m) = machine(rom, &[]) else {
        return;
    };
    wait_for(&mut m, "F1", 10 * SECOND);
    run(&mut m, SECOND);
    dump(&m, &format!("{rom}-prompt"));
    m.press(keys::F1);
    run(&mut m, SECOND);
    dump(&m, &format!("{rom}-after-f1"));
    assert_eq!(m.display_control() & 0x08, 0, "mode 4 for the monitor");
    run(&mut m, 5 * SECOND);
    m.type_text("print 7*6\n");
    wait_for(&mut m, "print 7*6", 20 * SECOND);
    wait_for(&mut m, "42", 10 * SECOND);
    dump(&m, &format!("{rom}-42"));
}

/// A blank cartridge in MDV1: FORMAT, SAVE, NEW, LOAD, RUN, and the image
/// written back opened again in a fresh machine.
fn microdrive_round_trip(rom: &str) {
    let Some(mut m) = machine(rom, &[]) else {
        return;
    };
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target")
        .join(format!("ql-{rom}-blank.mdv"));
    std::fs::write(&path, vec![0u8; media::qlmdv::IMAGE_LEN]).expect("image");
    let insert = |m: &mut Ql| {
        let media = media_backends::image::open(&path).expect("open");
        m.media_slot(machine_ql::SLOT_MDV1)
            .expect("mdv1")
            .insert(media)
            .expect("insert");
    };
    insert(&mut m);
    wait_for(&mut m, "F1", 10 * SECOND);
    run(&mut m, SECOND);
    m.press(keys::F1);
    run(&mut m, 5 * SECOND);
    m.type_text("format mdv1_mimic\n");
    wait_for(&mut m, " sectors", 120 * SECOND);
    // A header and a data block for each sector the blank tape holds
    // (about 230, as on a real cartridge).
    let blocks = m.microdrive(0).unwrap().blocks().len();
    assert!((440..480).contains(&blocks), "{blocks} blocks");
    dump(&m, &format!("{rom}-formatted"));
    m.type_text("10 print \"hello ql\"\nsave mdv1_prog\n");
    run(&mut m, 20 * SECOND);
    m.type_text("new\n");
    run(&mut m, 2 * SECOND);
    m.type_text("load mdv1_prog\n");
    run(&mut m, 20 * SECOND);
    m.type_text("cls#1:run\n");
    wait_for(&mut m, "hello ql", 10 * SECOND);
    m.type_text("dir mdv1_\n");
    wait_for(&mut m, "prog", 30 * SECOND);
    dump(&m, &format!("{rom}-dir"));
    // The motor stops after the DIR: the image is written back.
    run(&mut m, 5 * SECOND);
    m.media_slot(machine_ql::SLOT_MDV1)
        .unwrap()
        .flush()
        .unwrap();
    let Some(mut n) = machine(rom, &[]) else {
        return;
    };
    insert(&mut n);
    wait_for(&mut n, "F1", 10 * SECOND);
    run(&mut n, SECOND);
    n.press(keys::F1);
    run(&mut n, 5 * SECOND);
    n.type_text("lrun mdv1_prog\n");
    wait_for(&mut n, "hello ql", 30 * SECOND);
}

/// The MDV images in `QL_MDV_DIR` (none set: passed over): each one's
/// directory is listed from MDV2, then it boots from MDV1 after F1
/// (pictures in `target/ql-boot-<name>.png`).
#[test]
#[ignore]
fn js_reads_and_boots_mdv_images() {
    // QL_ROM=jm|minerva for another ROM.
    let rom = std::env::var("QL_ROM").unwrap_or_else(|_| "js".into());
    let Some(dir) = std::env::var_os("QL_MDV_DIR") else {
        eprintln!("QL_MDV_DIR not set, skipped");
        return;
    };
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .expect("QL_MDV_DIR")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mdv")))
        .collect();
    paths.sort();
    let mut failed = Vec::new();
    for path in &paths {
        let stem = path.file_stem().unwrap().to_string_lossy().to_lowercase();
        let bytes = std::fs::read(path).expect("image");
        // The medium name in the first sector's header.
        let name = String::from_utf8_lossy(&bytes[14..24])
            .trim_end()
            .to_string();
        let Some(mut m) = machine(&rom, &[]) else {
            return;
        };
        let open = || {
            // A copy, so the user's file stays as it is.
            let copy = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../target")
                .join(format!("ql-copy-{stem}.mdv"));
            std::fs::copy(path, &copy).expect("copy");
            media_backends::image::open(&copy).expect("open")
        };
        m.media_slot(machine_ql::SLOT_MDV2)
            .unwrap()
            .insert(open())
            .expect("insert");
        wait_for(&mut m, "F1", 10 * SECOND);
        run(&mut m, SECOND);
        m.press(keys::F1);
        run(&mut m, 5 * SECOND);
        m.type_text("dir mdv2_\n");
        let mut dbg = DebugHooks::new();
        let mut ok = false;
        for _ in 0..40 * SECOND {
            m.run_frame(&mut dbg);
            if m.screen_has("/") && m.screen_has(&name) && m.screen_has("sectors") {
                ok = true;
                break;
            }
        }
        dump(&m, &format!("dir-{stem}"));
        let Some(mut b) = machine(&rom, &[]) else {
            return;
        };
        b.media_slot(machine_ql::SLOT_MDV1)
            .unwrap()
            .insert(open())
            .expect("insert");
        wait_for(&mut b, "F1", 10 * SECOND);
        run(&mut b, SECOND);
        b.press(keys::F1);
        let seconds = std::env::var("QL_BOOT_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(40);
        run(&mut b, seconds * SECOND);
        dump(&b, &format!("boot-{stem}"));
        eprintln!(
            "{stem:10} medium {name:10} dir {}, after the boot pc {:05x} mdv select {:02x}",
            if ok { "ok" } else { "FAILED" },
            b.cpu().pc(),
            b.zx8302().select
        );
        if !ok {
            failed.push(stem);
        }
    }
    assert!(failed.is_empty(), "no directory: {failed:?}");
}

/// BEEP sounds through the IPC; KEYROW sees CTL1's fire button.
#[test]
#[ignore]
fn js_beep_and_joystick() {
    let Some(mut m) = machine("js", &[]) else {
        return;
    };
    wait_for(&mut m, "F1", 10 * SECOND);
    run(&mut m, SECOND);
    m.press(keys::F1);
    run(&mut m, 5 * SECOND);
    let mut out = Vec::new();
    m.audio(&mut out);
    out.clear();
    m.type_text("beep 20000,30\n");
    run(&mut m, 3 * SECOND);
    m.audio(&mut out);
    let loud: Vec<i16> = out.iter().copied().filter(|s| s.abs() > 2000).collect();
    let secs = loud.len() as f64 / 48_000.0;
    let flips = loud.windows(2).filter(|w| (w[0] > 0) != (w[1] > 0)).count() as f64;
    let hz = flips / 2.0 / secs.max(1e-9);
    eprintln!("BEEP 20000,30: {secs:.2} s of sound at {hz:.0} Hz");
    assert!((0.5..2.5).contains(&secs), "{secs} s");
    // 11457 / (30 + 11) = 279 Hz with a duration.
    assert!((250.0..310.0).contains(&hz), "{hz} Hz");
    assert!(!m.zx8302().ipc.sound.on, "over");

    m.connect(
        machine_ql::PORT_CTL1,
        mimic_machines::create_device("joystick", mimic_core::port::PortKind::QlJoy)
            .expect("a joystick fits CTL1"),
    )
    .unwrap();
    // The loop first: with SPACE held by the button no typed key counts.
    m.type_text("cls#1:repeat a:if keyrow(1)=64:print#1;\"row 64\":exit a:end if:end repeat a\n");
    run(&mut m, 15 * SECOND);
    m.input(mimic_core::input::TimedInput {
        at: m.now(),
        target: mimic_core::input::InputTarget::Port(machine_ql::PORT_CTL1),
        event: mimic_core::input::InputEvent::Digital {
            dirs: mimic_core::input::Dirs::NONE,
            buttons: 1,
        },
    });
    wait_for(&mut m, "row 64", 10 * SECOND);
}

#[test]
#[ignore]
fn js_microdrive_format_save_load() {
    microdrive_round_trip("js");
}

#[test]
#[ignore]
fn jm_microdrive_format_save_load() {
    microdrive_round_trip("jm");
}

#[test]
#[ignore]
fn js_boots_to_superbasic() {
    boots_to_superbasic("js");
}

#[test]
#[ignore]
fn minerva_boots_to_superbasic() {
    boots_to_superbasic("minerva");
}

#[test]
#[ignore]
fn minerva_microdrive_format_save_load() {
    microdrive_round_trip("minerva");
}

#[test]
#[ignore]
fn jm_boots_to_superbasic() {
    boots_to_superbasic("jm");
}

/// The picture for the README gallery and the user guide: SuperBASIC
/// with a small program listed and run (`target/ql-gallery.png`, 512 × 256;
/// `docs/screenshots/ql.png` is this picture scaled to 4:3).
#[test]
#[ignore = "needs a QL ROM in EMU_ROM_DIR"]
fn gallery_picture() {
    let Some(mut m) = ["js", "minerva", "jm"]
        .into_iter()
        .find_map(|rom| machine(rom, &[]))
    else {
        return;
    };
    wait_for(&mut m, "F1", 10 * SECOND);
    run(&mut m, SECOND);
    m.press(keys::F1);
    run(&mut m, 6 * SECOND);
    for line in [
        "10 PRINT \"Sinclair QL in mimic\"\n",
        "20 FOR i=1 TO 12: INK 4+(i MOD 2)*3: CIRCLE 60,48,i*3\n",
        "30 INK 4: FOR i=0 TO 8: LINE 5,5+i*10 TO 115,85-i*10\n",
        "40 INK 7: PRINT 355/113\n",
        "RUN\n",
    ] {
        m.type_text(line);
        run(&mut m, 8 * SECOND);
    }
    wait_for(&mut m, "3.14159", 10 * SECOND);
    eprintln!("{}", dump(&m, "gallery").display());
}
