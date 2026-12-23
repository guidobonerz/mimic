//! The generic printer (`--option printer=on`) behind the machines' own
//! system software (ROMs user-supplied via `EMU_ROM_DIR`, else the user's
//! `~/.mimic/roms`): a line typed into each BASIC goes through the
//! machine's printer port and comes out as the print job's raw file.
//!
//!     cargo test -p mimic-tests --release --test printers -- --ignored --nocapture

use mimic_core::host::{lock, HostServices, MemFileHost, OpenMode, SharedFiles};
use mimic_core::input::{InputEvent, InputTarget, MachineKey, TimedInput};
use mimic_core::registry::MachineConfig;
use mimic_core::{Cycle, DebugHooks, Machine, StopReason};

/// The machine with a printer and a file area for its jobs.
fn machine(
    id: &str,
    model: Option<&str>,
    options: &[(&str, &str)],
) -> (Box<dyn Machine>, SharedFiles) {
    let dir = media_backends::roms::env_dir().expect("no ROM folder");
    let roms = media_backends::roms::load(&dir, id).expect("ROMs");
    machine_with(id, model, options, roms)
}

/// The same with these ROMs.
fn machine_with(
    id: &str,
    model: Option<&str>,
    options: &[(&str, &str)],
    roms: std::collections::BTreeMap<String, Vec<u8>>,
) -> (Box<dyn Machine>, SharedFiles) {
    let mut config = MachineConfig {
        model: model.map(String::from),
        roms,
        ..MachineConfig::default()
    };
    config.options.insert("printer".into(), "on".into());
    for (k, v) in options {
        config.options.insert((*k).into(), (*v).into());
    }
    let mut m = mimic_machines::registry().create(id, &config).unwrap();
    let mut fs = MemFileHost::new();
    mimic_core::host::FileHost::mkdir(&mut fs, "/Printer").unwrap();
    let host = HostServices::new(None, Some(Box::new(fs)));
    let files = host.files.clone().unwrap();
    m.attach_host(host);
    (m, files)
}

fn run(m: &mut dyn Machine, frames: usize) {
    let mut dbg = DebugHooks::new();
    for _ in 0..frames {
        assert_eq!(m.run_frame(&mut dbg), StopReason::FrameDone);
    }
}

/// Type `text` through the machine's own keys and run until it is typed.
fn type_text(m: &mut dyn Machine, text: &str) {
    let (events, end) = m.typed_keys(text, m.now()).expect("the machine types");
    for e in events {
        m.input(e);
    }
    while m.now() < end {
        run(m, 1);
    }
    run(m, 20);
}

/// Hold `keys` (machine key codes) for a few frames.
fn press(m: &mut dyn Machine, keys: &[u16], hold: u64) {
    let at = m.now();
    for (down, delay) in [(true, 0), (false, hold)] {
        for &k in keys {
            m.input(TimedInput {
                at: Cycle(at.0 + delay),
                target: InputTarget::Keyboard,
                event: InputEvent::Key {
                    machine_key: MachineKey(k),
                    down,
                },
            });
        }
    }
    run(m, 12);
}

/// The first print job's raw data, after the pause that ends a job.
fn printed(m: &mut dyn Machine, files: &SharedFiles) -> Vec<u8> {
    run(m, 400);
    let mut fs = lock(files);
    let mut out = Vec::new();
    if let Ok(h) = fs.open(
        "/Printer/print-001.prn",
        OpenMode {
            read: true,
            ..OpenMode::default()
        },
    ) {
        let mut buf = [0u8; 256];
        while let Ok(n @ 1..) = fs.read(h, &mut buf) {
            out.extend_from_slice(&buf[..n]);
        }
        fs.close(h);
    }
    assert!(
        fs.stat("/Printer/print-001-1.png").is_ok() || out.is_empty(),
        "a page picture comes with the data"
    );
    out
}

fn has(data: &[u8], text: &str) -> bool {
    data.windows(text.len()).any(|w| w == text.as_bytes())
}

/// Boot for `boot` frames, type `text`, expect `want` on the paper.
fn prints(
    id: &str,
    model: Option<&str>,
    options: &[(&str, &str)],
    boot: usize,
    text: &str,
    want: &str,
) {
    let (mut m, files) = machine(id, model, options);
    run(m.as_mut(), boot);
    // Line by line: a system busy with one line drops the next's keys.
    for line in text.split_inclusive('\n') {
        type_text(m.as_mut(), line);
        run(m.as_mut(), 60);
    }
    let data = printed(m.as_mut(), &files);
    let png = mimic_preview::encode_png(&m.framebuffer());
    let shot = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("printer-{id}-{}.png", model.unwrap_or("default")));
    std::fs::write(&shot, png).unwrap();
    assert!(
        has(&data, want),
        "{id} {model:?}: {:?}, see {}",
        String::from_utf8_lossy(&data),
        shot.display()
    );
}

#[test]
#[ignore = "needs the TRS-80 ROMs"]
fn trs80_lprint() {
    // Level II asks MEMORY SIZE? first.
    prints("trs80", None, &[], 120, "\nLPRINT \"MIMIC 1\"\n", "MIMIC 1");
    // Model III: BREAK held at power-on skips the disk boot; then Cass?
    // and Memory Size?.
    let (mut m, files) = machine("trs80", Some("3"), &[]);
    let m = m.as_mut();
    let brk = machine_trs80::keyboard::keys::BREAK.0;
    press(m, &[brk], 300_000);
    run(m, 60);
    for line in ["\n", "\n", "LPRINT \"MIMIC 3\"\n"] {
        type_text(m, line);
        run(m, 240);
    }
    let data = printed(m, &files);
    assert!(
        has(&data, "MIMIC 3"),
        "{:?}",
        String::from_utf8_lossy(&data)
    );
}

#[test]
#[ignore = "needs an MSX BIOS"]
fn msx_lprint() {
    prints(
        "msx",
        None,
        &[],
        400,
        // A disk ROM asks for the date first.
        "\nLPRINT \"MIMIC\"\n",
        "MIMIC",
    );
}

#[test]
#[ignore = "needs the BBC Micro ROMs"]
fn bbc_vdu_2() {
    for model in ["b", "bplus", "master"] {
        prints(
            "bbc",
            Some(model),
            &[],
            250,
            "*FX5,1\nVDU2\nPRINT \"MIMIC\"\nVDU3\n",
            "MIMIC",
        );
    }
}

#[test]
#[ignore = "needs the Apple II ROMs"]
fn apple2_pr_1() {
    for model in ["iiplus", "iie-unenhanced", "iie"] {
        prints(
            "apple2",
            Some(model),
            &[("slot6", "none")],
            200,
            "PR#1\nPRINT \"MIMIC\"\nPR#0\n",
            "MIMIC",
        );
    }
}

#[test]
#[ignore = "needs the Spectrum ROMs"]
fn spectrum_128_lprint() {
    for model in ["128k", "plus2"] {
        let (mut m, files) = machine("spectrum", Some(model), &[]);
        run(m.as_mut(), 150);
        // The menu: CAPS SHIFT + 6 (down) to 128 BASIC, ENTER.
        press(m.as_mut(), &[0, 24], 280_000);
        press(m.as_mut(), &[30], 280_000);
        run(m.as_mut(), 50);
        type_text(m.as_mut(), "lprint \"MIMIC\"\n");
        let data = printed(m.as_mut(), &files);
        assert!(
            has(&data, "MIMIC"),
            "{model}: {:?}",
            String::from_utf8_lossy(&data)
        );
    }
}

#[test]
#[ignore = "needs the Spectrum and Interface 1 ROMs"]
fn spectrum_48_prints_through_the_interface_1() {
    let (mut m, files) = machine("spectrum", Some("48k"), &[("if1", "on")]);
    let m = m.as_mut();
    run(m, 150);
    const HOLD: u64 = 280_000;
    let (caps, sym) = (0, 36);
    // OPEN # (E mode, SYMBOL SHIFT + 4) 3 ; " t " : LPRINT (E mode, C)
    // " M I M I C " ENTER, by the keys' matrix codes.
    let keys: [&[u16]; 20] = [
        &[caps, sym],
        &[sym, 18],
        &[17],
        &[sym, 26],
        &[sym, 25],
        &[14],
        &[sym, 25],
        &[sym, 1],
        &[caps, sym],
        &[3],
        &[sym, 25],
        &[caps, 37],
        &[caps, 27],
        &[caps, 37],
        &[caps, 27],
        &[caps, 3],
        &[sym, 25],
        &[30],
        &[],
        &[],
    ];
    for k in keys {
        press(m, k, HOLD);
    }
    let data = printed(m, &files);
    assert!(has(&data, "MIMIC"), "{:?}", String::from_utf8_lossy(&data));
}

#[test]
#[ignore = "needs a QL ROM (Minerva)"]
fn ql_prints_through_ser1() {
    let (mut m, files) = machine("ql", None, &[("rom", "minerva")]);
    let m = m.as_mut();
    // The RAM test, then F1 at the monitor/TV question.
    run(m, 500);
    press(m, &[machine_ql::keyboard::keys::F1.0], 600_000);
    run(m, 200);
    type_text(m, "OPEN #3,ser1: PRINT #3,\"MIMIC\": CLOSE #3\n");
    let data = printed(m, &files);
    assert!(has(&data, "MIMIC"), "{:?}", String::from_utf8_lossy(&data));
}

/// The MEGA65's official ROM (`mega65/official-*.rom`): device 4 on the
/// serial bus.
#[test]
#[ignore = "needs the official MEGA65 ROM"]
fn mega65_prints_on_the_serial_bus() {
    let dir = media_backends::roms::env_dir().expect("no ROM folder");
    let rom = std::fs::read_dir(dir.join("mega65"))
        .expect("the MEGA65's ROM folder")
        .filter_map(|e| Some(e.ok()?.path()))
        .find(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
            n.starts_with("official-") && n.ends_with(".rom")
        })
        .expect("no official MEGA65 ROM");
    let mut roms = media_backends::roms::load(&dir, "mega65").expect("ROMs");
    roms.insert("mega65-rom".into(), std::fs::read(rom).unwrap());
    let (mut m, files) = machine_with("mega65", None, &[], roms);
    run(m.as_mut(), 200);
    type_text(m.as_mut(), "OPEN 4,4:PRINT#4,\"MIMIC\";2^10:CLOSE 4\n");
    let data = printed(m.as_mut(), &files);
    let png = mimic_preview::encode_png(&m.framebuffer());
    let shot = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("printer-mega65.png");
    std::fs::write(&shot, png).unwrap();
    let text = String::from_utf8_lossy(&data).to_uppercase();
    assert!(text.contains("MIMIC 1024"), "{text:?}");
}
