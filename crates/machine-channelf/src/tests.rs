use super::*;
use mimic_core::input::MachineKey;
use mimic_core::media::{Media, MediaBackend, MediaError};
use mimic_core::ControlId;

/// A medium held in memory.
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
    fn write(&mut self, offset: u64, data: &[u8]) -> Result<(), MediaError> {
        let at = offset as usize;
        self.0[at..at + data.len()].copy_from_slice(data);
        Ok(())
    }
    fn set_len(&mut self, len: u64) -> Result<(), MediaError> {
        self.0.resize(len as usize, 0);
        Ok(())
    }
    fn commit(&mut self) -> Result<(), MediaError> {
        Ok(())
    }
}

fn config(model: Option<&str>) -> MachineConfig {
    let mut config = MachineConfig {
        model: model.map(str::to_string),
        ..MachineConfig::default()
    };
    config.options.insert("roms".into(), "stub".into());
    config
}

fn machine(model: Option<&str>) -> ChannelF {
    ChannelF::new(&config(model)).unwrap()
}

fn insert(m: &mut ChannelF, rom: Vec<u8>) {
    let media = Media {
        name: "test".into(),
        kind: MediaKind::Cartridge,
        backend: Box::new(Image(rom)),
    };
    m.media_slot(SLOT_CARTRIDGE).unwrap().insert(media).unwrap();
}

fn frames(m: &mut ChannelF, n: u32) {
    let mut dbg = DebugHooks::new();
    for _ in 0..n {
        assert_eq!(m.run_frame(&mut dbg), StopReason::FrameDone);
    }
}

fn send(m: &mut ChannelF, target: InputTarget, event: InputEvent) {
    let at = m.now();
    m.input(TimedInput { at, target, event });
}

fn pixels(m: &ChannelF) -> (Vec<u8>, usize, usize) {
    let f = m.framebuffer();
    let PixelData::Indexed { pixels, palette } = f.pixels else {
        panic!("indexed");
    };
    assert_eq!(palette.len(), 8);
    (pixels.to_vec(), f.width as usize, f.height as usize)
}

/// The demo has drawn its picture when it reads the buttons.
fn run_demo(model: Option<&str>) -> ChannelF {
    let mut m = machine(model);
    frames(&mut m, 80);
    m
}

#[test]
fn the_stub_draws_its_picture_on_both_standards() {
    for (model, lines) in [(None, 5), (Some("channelf"), 4)] {
        let m = run_demo(model);
        // The video RAM: palette columns green, the square red, a blue cell.
        assert_eq!((cell(&m, 125, 0), cell(&m, 126, 63)), (3, 3));
        assert_eq!((cell(&m, 10, 10), cell(&m, 13, 13)), (2, 2));
        assert_eq!(
            (cell(&m, 9, 10), cell(&m, 14, 13), cell(&m, 10, 14)),
            (0, 0, 0)
        );
        assert_eq!((cell(&m, 4, 4), cell(&m, 5, 4)), (1, 0));
        // The picture: columns 4–105, rows 4–61, every row on 4 or 5 lines.
        let (p, w, h) = pixels(&m);
        assert_eq!((w, h), (102, 58 * lines));
        assert_eq!(p.len(), w * h);
        assert_eq!((p[0], p[1]), (4, 6), "blue, then the light green ground");
        assert_eq!((p[(lines - 1) * w], p[lines * w]), (4, 6));
        let y = 6 * lines;
        assert_eq!(p[y * w + 5..y * w + 11], [6, 2, 2, 2, 2, 6]);
        assert_eq!(p[(y - 1) * w + 6], 6);
        assert_eq!(p[(y + 4 * lines - 1) * w + 6], 2);
        assert_eq!(p[(y + 4 * lines) * w + 6], 6);
        assert_eq!(m.frame_row(4 * lines as u16), Some(0));
        assert_eq!(m.frame_row(4 * lines as u16 - 1), None);
        assert_eq!(m.frame_row(62 * lines as u16), None);
    }
}

#[test]
fn the_palette_follows_columns_125_and_126() {
    let mut m = run_demo(None);
    // Row 4 (the picture's first lines): the four palettes.
    for (c125, c126, ground, cell1) in [(0, 0, 0, 1), (2, 0, 7, 4), (0, 2, 5, 4), (3, 3, 6, 4)] {
        m.poke(VRAM_SPACE, 4 * 128 + 125, Size::Byte, c125);
        m.poke(VRAM_SPACE, 4 * 128 + 126, Size::Byte, c126);
        frames(&mut m, 1);
        let (p, _, _) = pixels(&m);
        assert_eq!((p[0], p[1]), (cell1, ground), "cells {c125} and {c126}");
    }
    // Blue (cell value 1) in the two columns chooses nothing.
    m.poke(VRAM_SPACE, 4 * 128 + 125, Size::Byte, 1);
    m.poke(VRAM_SPACE, 4 * 128 + 126, Size::Byte, 1);
    frames(&mut m, 1);
    assert_eq!(pixels(&m).0[1], 0);
}

#[test]
fn a_frame_takes_its_clocks() {
    for (model, clocks) in [(None, 128 * 312), (Some("channelf2"), 112 * 264)] {
        let mut m = machine(model);
        frames(&mut m, 2);
        let before = m.now().0;
        frames(&mut m, 50);
        let per_frame = (m.now().0 - before) as f64 / 50.0;
        assert!((per_frame - f64::from(clocks)).abs() < 2.0, "{per_frame}");
    }
    assert_eq!(machine(Some("videoplay2")).model(), Model::Videoplay2);
    assert_eq!(machine(None).model(), Model::Videoplay);
    let s = machine(Some("channelf")).signal();
    assert_eq!((s.standard, s.lines_per_field), (VideoStandard::Ntsc, 264));
    assert_eq!(s.pixel_clock_hz, 2_045_453);
    assert_eq!(machine(None).signal().pixel_clock_hz, 2_000_000);
}

#[test]
fn buttons_and_controllers_reach_the_ports() {
    let mut m = run_demo(None);
    assert_eq!(
        (
            scratch(&m, stub::BUTTONS),
            scratch(&m, stub::RIGHT),
            scratch(&m, stub::LEFT)
        ),
        (0, 0, 0)
    );
    send(
        &mut m,
        InputTarget::Keyboard,
        InputEvent::Key {
            machine_key: MachineKey(keys::BUTTON2),
            down: true,
        },
    );
    send(
        &mut m,
        InputTarget::Panel,
        InputEvent::Control {
            id: ControlId(4),
            value: 1,
        },
    );
    send(
        &mut m,
        InputTarget::Port(PORT_RIGHT),
        InputEvent::Digital {
            dirs: Dirs::UP | Dirs::LEFT,
            buttons: 0x02,
        },
    );
    send(
        &mut m,
        InputTarget::Port(PORT_LEFT),
        InputEvent::Digital {
            dirs: Dirs::DOWN | Dirs::RIGHT,
            buttons: 0x0c,
        },
    );
    frames(&mut m, 1);
    // The keyboard's keys for the right controller add to the stick.
    for (key, bit) in [(keys::TWIST_CW, stick::TWIST_CW), (keys::PUSH, stick::PUSH)] {
        send(
            &mut m,
            InputTarget::Keyboard,
            InputEvent::Key {
                machine_key: MachineKey(key),
                down: true,
            },
        );
        frames(&mut m, 1);
        assert_eq!(
            scratch(&m, stub::RIGHT),
            stick::FORWARD | stick::LEFT | stick::PULL | bit
        );
        send(
            &mut m,
            InputTarget::Keyboard,
            InputEvent::Key {
                machine_key: MachineKey(key),
                down: false,
            },
        );
        frames(&mut m, 1);
    }
    assert_eq!(scratch(&m, stub::BUTTONS), 0x0a);
    assert_eq!(
        scratch(&m, stub::RIGHT),
        stick::FORWARD | stick::LEFT | stick::PULL
    );
    assert_eq!(
        scratch(&m, stub::LEFT),
        stick::BACK | stick::RIGHT | stick::TWIST_CCW | stick::TWIST_CW
    );
    assert_eq!(m.controls()[4].value, 1);
    assert_eq!(m.controls()[2].value, 1);
    // A read gives the latch ORed with the open switches.
    assert_eq!(m.board.port_peek(0) & 0x0f, 0x05);
    // Bit 6 of port 0 takes the controllers away: port 4 wholly, of port
    // 1 the upper two bits.
    m.board.sticks = [0xff, 0xff];
    m.board.latch = [0x40, 0, 0, 0];
    assert_eq!((m.board.port_peek(1), m.board.port_peek(4)), (0xc0, 0x00));
    m.board.latch[0] = 0;
    assert_eq!((m.board.port_peek(1), m.board.port_peek(4)), (0x00, 0x00));
    m.board.latch[1] = 0x81;
    assert_eq!(m.board.port_peek(1), 0x81, "a latched one stays a one");
    assert_eq!(m.board.port_peek(9), 0xff, "no such port");
    // Releasing.
    send(
        &mut m,
        InputTarget::Keyboard,
        InputEvent::Key {
            machine_key: MachineKey(keys::BUTTON2),
            down: false,
        },
    );
    frames(&mut m, 1);
    assert_eq!(m.board.buttons, 0x08);
}

#[test]
fn the_tone_sounds_while_the_controller_is_pushed_and_dies_away() {
    let mut m = run_demo(None);
    let mut out = Vec::new();
    m.audio(&mut out);
    out.clear();
    frames(&mut m, 5);
    let format = m.audio(&mut out);
    assert_eq!((format.sample_rate, format.channels), (48_000, 1));
    // A field is 19.968 ms.
    assert!((out.len() as i32 - 4792).abs() < 3, "{} samples", out.len());
    assert!(out.iter().all(|s| *s == 0), "silence");
    send(
        &mut m,
        InputTarget::Port(PORT_RIGHT),
        InputEvent::Digital {
            dirs: Dirs::NONE,
            buttons: 0x01,
        },
    );
    out.clear();
    frames(&mut m, 1);
    m.audio(&mut out);
    let loud = out.iter().map(|s| i32::from(*s).abs()).max().unwrap();
    assert!(loud > 8000, "the tone starts at full volume: {loud}");
    // 1 kHz (977 Hz on PAL): about 39 edges in a field of 20 ms.
    let crossings = out
        .windows(2)
        .filter(|w| (w[0] < 0) != (w[1] < 0) && w[0] != 0 && w[1] != 0)
        .count();
    assert!((30..=42).contains(&crossings), "{crossings} edges");
    // Half the volume about every 9 ms: after five more fields nothing.
    frames(&mut m, 5);
    assert!(m.board.sound.volume() < 10);
    assert_eq!(m.board.latch[3] >> 6, 1, "the bits are still set");
}

#[test]
fn the_envelope_halves_in_nine_milliseconds() {
    for pal in [true, false] {
        let mut s = Sound::new(pal).unwrap();
        s.set_mode(2);
        let full = s.volume();
        let rate = if pal { 125_000 } else { 111_861 };
        for _ in 0..rate * 9 / 1000 {
            s.sample();
        }
        let half = s.volume();
        assert!(
            (half as i32 - full as i32 / 2).abs() < 20,
            "{half} of {full}"
        );
        // The same bits again change nothing; other bits start anew.
        s.set_mode(2);
        assert_eq!(s.volume(), half);
        s.set_mode(3);
        assert_eq!(s.volume(), full);
        s.set_mode(0);
        assert_eq!(s.volume(), 0);
    }
}

#[test]
fn the_test_cartridge_uses_its_ram_and_its_lamp() {
    let mut m = machine(None);
    assert!(m.lights().is_empty());
    insert(&mut m, stub::cartridge());
    frames(&mut m, 2);
    assert_eq!(
        m.peek(CPU_SPACE, 0x2800, Size::Byte),
        Some(u32::from(stub::CART_BYTE))
    );
    assert_eq!(
        m.peek(CART_RAM_SPACE, 0, Size::Byte),
        Some(u32::from(stub::CART_BYTE))
    );
    assert_eq!(m.peek(ROM_SPACE, 0, Size::Word), Some(0x552b));
    assert_eq!(scratch(&m, stub::CART_BIT), 0x80, "the 2102's bit");
    assert_eq!(cell(&m, 20, 20), 2);
    let lights = m.lights();
    assert_eq!(lights.len(), 1);
    assert_ne!(lights[0].leds[0].r, 0, "the lamp is lit");
    send(
        &mut m,
        InputTarget::Port(PORT_RIGHT),
        InputEvent::Digital {
            dirs: Dirs::RIGHT,
            buttons: 0,
        },
    );
    frames(&mut m, 1);
    assert_eq!(scratch(&m, stub::RIGHT), stick::RIGHT);
    // RESET starts the program again; the cartridge's RAM keeps its byte.
    m.poke(CART_RAM_SPACE, 1, Size::Byte, 0x77);
    send(
        &mut m,
        InputTarget::Panel,
        InputEvent::Control {
            id: ControlId(0),
            value: 1,
        },
    );
    frames(&mut m, 2);
    assert_eq!(m.peek(CART_RAM_SPACE, 1, Size::Byte), Some(0x77));
    // Taking the cartridge out is a power cycle into the demo.
    m.media_slot(SLOT_CARTRIDGE).unwrap().eject();
    frames(&mut m, 80);
    assert_eq!((cell(&m, 20, 20), cell(&m, 10, 10)), (0, 2));
    assert_eq!(m.peek(CPU_SPACE, 0x0800, Size::Byte), Some(0xff));
}

#[test]
fn savestates_restore_the_run() {
    let mut m = machine(None);
    insert(&mut m, stub::cartridge());
    frames(&mut m, 3);
    send(
        &mut m,
        InputTarget::Port(PORT_RIGHT),
        InputEvent::Digital {
            dirs: Dirs::LEFT,
            buttons: 0,
        },
    );
    m.audio(&mut Vec::new());
    let state = m.save_state();
    let run = |m: &mut ChannelF| {
        frames(m, 4);
        let mut audio = Vec::new();
        m.audio(&mut audio);
        (m.now(), m.cpu.clone(), pixels(m).0, audio.len())
    };
    let first = run(&mut m);
    m.load_state(&state).unwrap();
    let second = run(&mut m);
    assert_eq!(second.0, first.0);
    assert_eq!(second.1, first.1);
    assert!(second.2 == first.2, "the picture");
    assert_eq!(second.3, first.3);
    // Another model, no cartridge, or cut data: refused, nothing changed.
    let before = m.save_state();
    assert!(m.load_state(&state[..state.len() / 2]).is_err());
    assert!(m.load_state(&[]).is_err());
    assert_eq!(m.save_state(), before);
    assert!(machine(Some("channelf")).load_state(&state).is_err());
    assert!(machine(None).load_state(&state).is_err());
}

#[test]
fn the_debugger_sees_registers_memory_and_breakpoints() {
    let mut m = run_demo(None);
    let names: Vec<_> = m.devices();
    assert_eq!(names, [CPU]);
    assert_eq!(m.memory_spaces().len(), 5);
    let t = m.debug_target(CPU).unwrap();
    assert!(t.regs().0.iter().any(|r| r.name == "PC0"));
    assert_eq!(t.disassemble(0).to_string(), "DCI $0800");
    assert_eq!(t.peek(CPU_SPACE, 0, Size::Word), Some(0x2a08));
    assert!(t.poke(SCRATCH_SPACE, 5, Size::Byte, 0x42));
    assert_eq!(t.peek(SCRATCH_SPACE, 5, Size::Byte), Some(0x42));
    assert!(!t.poke(CPU_SPACE, 0, Size::Byte, 0), "the BIOS is ROM");
    assert_eq!(t.peek(VRAM_SPACE, 0x2000, Size::Byte), None);
    assert_eq!(m.chips().len(), 2);
    // A breakpoint on the demo's loop.
    let main = (0..0x100u32)
        .find(|a| m.disassemble(*a).to_string() == "INS 0")
        .unwrap();
    let mut dbg = DebugHooks::new();
    dbg.add_breakpoint(mimic_core::BreakpointKind::Exec {
        space: CPU_SPACE,
        addr: main,
    });
    assert!(matches!(
        m.run_frame(&mut dbg),
        StopReason::Breakpoint { .. }
    ));
    assert_eq!(u32::from(m.cpu.pc0), main);
    assert_eq!(m.step_cycle(), StopReason::StepDone);
    assert_eq!(u32::from(m.cpu.pc0), main + 1);
    let beam = m.beam().unwrap();
    assert!(beam.line < 312 && beam.cycle < 128 && beam.hpos < 102);
}

#[test]
fn the_real_bios_is_two_roms_and_must_be_there() {
    let mut config = MachineConfig::default();
    assert_eq!(
        ChannelF::new(&config).err(),
        Some(ConfigError::MissingRom("sl90025".into()))
    );
    config.model = Some("channelf".into());
    assert_eq!(
        ChannelF::new(&config).err(),
        Some(ConfigError::MissingRom("sl31253".into()))
    );
    // Either first ROM does for every model.
    config.roms.insert("sl90025".into(), vec![0x2b; 0x400]);
    assert_eq!(
        ChannelF::new(&config).err(),
        Some(ConfigError::MissingRom("sl31254".into()))
    );
    config.roms.insert("sl31254".into(), vec![0x1a; 0x400]);
    let m = ChannelF::new(&config).unwrap();
    assert_eq!(m.peek(CPU_SPACE, 0x03ff, Size::Word), Some(0x2b1a));
    config.roms.insert("sl31253".into(), vec![0x70; 0x400]);
    let m = ChannelF::new(&config).unwrap();
    assert_eq!(
        m.peek(CPU_SPACE, 0, Size::Byte),
        Some(0x70),
        "its own first"
    );
    config.roms.insert("sl31254".into(), vec![0; 0x3ff]);
    assert!(matches!(
        ChannelF::new(&config),
        Err(ConfigError::Invalid(_))
    ));
    let mut config = self::config(Some("vcs"));
    assert_eq!(
        ChannelF::new(&config).err(),
        Some(ConfigError::UnknownModel("vcs".into()))
    );
    config.model = None;
    config.options.insert("speed".into(), "fast".into());
    assert!(matches!(
        ChannelF::new(&config),
        Err(ConfigError::Invalid(_))
    ));
}
