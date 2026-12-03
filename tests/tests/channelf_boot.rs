//! Channel F / Saba Videoplay with Fairchild's BIOS (user-supplied: the
//! ROM folder's `channelf/` or `videoplay/` subfolder with `sl90025.bin`
//! or `sl31253.bin`, and `sl31254.bin`), and optionally cartridges.
//!
//!     cargo test -p mimic-tests --release --test channelf_boot -- --ignored --nocapture
//!
//! `EMU_CHANNELF_CARTS=/path` runs every `.bin`/`.chf` there for a few
//! seconds, presses button 4 (START) on the way, and saves a picture of
//! each in the test's temporary folder (Phase 43 gate: "user-supplied
//! cartridges run"); `EMU_FRAMES=n` the length (default 600 fields).

use mimic_core::input::{InputEvent, InputTarget, MachineKey, TimedInput};
use mimic_core::machine::Machine;
use mimic_core::media::{Media, MediaBackend, MediaError, MediaKind, SlotId};
use mimic_core::registry::MachineConfig;
use mimic_core::{DebugHooks, StopReason};

const MODELS: [&str; 4] = ["videoplay", "videoplay2", "channelf", "channelf2"];

fn machine(model: &str) -> Box<dyn Machine> {
    let dir = media_backends::roms::env_dir().expect("no ROM folder");
    let config = MachineConfig {
        model: Some(model.into()),
        roms: media_backends::roms::load(&dir, "channelf").expect("ROMs"),
        ..MachineConfig::default()
    };
    mimic_machines::registry()
        .create("channelf", &config)
        .unwrap()
}

fn run(m: &mut dyn Machine, fields: usize) {
    let mut dbg = DebugHooks::new();
    for _ in 0..fields {
        assert_eq!(m.run_frame(&mut dbg), StopReason::FrameDone);
    }
}

fn snapshot(m: &dyn Machine, name: &str) -> String {
    let png = mimic_preview::encode_png(&m.framebuffer());
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&out, png).unwrap();
    out.display().to_string()
}

/// Distinct colours in the picture.
fn colours(m: &dyn Machine) -> usize {
    let f = m.framebuffer();
    let mut set = std::collections::BTreeSet::new();
    for y in 0..f.height {
        for x in 0..f.width {
            let c = f.rgb_at(x, y).unwrap();
            set.insert((c.r, c.g, c.b));
        }
    }
    set.len()
}

fn key(m: &mut dyn Machine, key: u16, down: bool) {
    let at = m.now();
    m.input(TimedInput {
        at,
        target: InputTarget::Keyboard,
        event: InputEvent::Key {
            machine_key: MachineKey(key),
            down,
        },
    });
}

/// Without a cartridge the BIOS clears the screen and asks for a game
/// ("G?"): a ground colour and the letters' colour.
#[test]
#[ignore = "needs the Channel F BIOS in the ROM folder"]
fn bios_asks_for_a_game_without_a_cartridge() {
    for model in MODELS {
        let mut m = machine(model);
        run(m.as_mut(), 150);
        let file = snapshot(m.as_ref(), &format!("channelf-{model}.png"));
        println!("{model}: {} colours, {file}", colours(m.as_ref()));
        assert!(colours(m.as_ref()) >= 2, "{model}: an empty screen");
        let pc = m
            .debug_target(m.devices()[0])
            .unwrap()
            .regs()
            .0
            .iter()
            .find(|r| r.name == "PC0")
            .unwrap()
            .value;
        assert!(
            pc < 0x0800,
            "{model}: the BIOS left its ROM (PC0 ${pc:04X})"
        );
    }
}

struct Image(Vec<u8>);

impl MediaBackend for Image {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }
    fn read(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), MediaError> {
        let at = offset as usize;
        buf.copy_from_slice(&self.0[at..at + buf.len()]);
        Ok(())
    }
    fn write(&mut self, _offset: u64, _data: &[u8]) -> Result<(), MediaError> {
        Ok(())
    }
    fn set_len(&mut self, _len: u64) -> Result<(), MediaError> {
        Ok(())
    }
    fn commit(&mut self) -> Result<(), MediaError> {
        Ok(())
    }
}

#[test]
#[ignore = "needs the Channel F BIOS and EMU_CHANNELF_CARTS"]
fn user_cartridges_show_a_picture() {
    let Ok(dir) = std::env::var("EMU_CHANNELF_CARTS") else {
        println!("EMU_CHANNELF_CARTS not set: nothing to run");
        return;
    };
    let fields = std::env::var("EMU_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("cartridge folder")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "bin" | "chf"))
        })
        .collect();
    files.sort();
    let mut shown = 0;
    for path in &files {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let mut m = machine("videoplay");
        let media = Media {
            name: name.clone(),
            kind: MediaKind::Cartridge,
            backend: Box::new(Image(std::fs::read(path).unwrap())),
        };
        if let Err(e) = m.media_slot(SlotId(0)).unwrap().insert(media) {
            println!("{name}: {e}");
            continue;
        }
        run(m.as_mut(), fields / 2);
        // Button 4: START.
        key(m.as_mut(), 3, true);
        run(m.as_mut(), 10);
        key(m.as_mut(), 3, false);
        run(m.as_mut(), fields / 2);
        let n = colours(m.as_ref());
        let file = snapshot(m.as_ref(), &format!("channelf-cart-{name}.png"));
        println!("{name}: {n} colours, {file}");
        if n >= 2 {
            shown += 1;
        }
    }
    println!("{shown} of {} cartridges show a picture", files.len());
    assert!(files.is_empty() || shown > 0);
}

/// The built-in games: button 1 at "G?" chooses the first game, the BIOS
/// asks for its settings ("S?"), button 4 starts it.
#[test]
#[ignore = "needs the Channel F BIOS in the ROM folder"]
fn a_built_in_game_starts() {
    let mut m = machine("videoplay");
    run(m.as_mut(), 150);
    let prompt = m.framebuffer().rgb_at(0, 0);
    let press = |m: &mut dyn Machine, k: u16, name: &str| {
        key(m, k, true);
        run(m, 20);
        key(m, k, false);
        run(m, 150);
        let file = snapshot(m, &format!("channelf-game-{name}.png"));
        println!("{name}: {} colours, {file}", colours(m));
    };
    press(m.as_mut(), 0, "chosen");
    press(m.as_mut(), 3, "started");
    assert_ne!(
        m.framebuffer().rgb_at(0, 0),
        prompt,
        "the playfield's ground"
    );
}
