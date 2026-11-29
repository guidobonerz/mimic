use super::*;

fn machine(options: &[(&str, &str)]) -> Ql {
    let mut config = MachineConfig::default();
    config.options.insert("roms".into(), "stub".into());
    for (k, v) in options {
        config.options.insert((*k).into(), (*v).into());
    }
    Ql::new(&config).unwrap()
}

fn frames(m: &mut Ql, n: usize) {
    let mut dbg = DebugHooks::default();
    for _ in 0..n {
        assert_eq!(m.run_frame(&mut dbg), StopReason::FrameDone);
    }
}

#[test]
fn the_stub_fills_the_screen_and_counts_frames() {
    let mut m = machine(&[]);
    frames(&mut m, 5);
    assert_eq!(m.display_control(), zx8301::ctrl::MODE8);
    assert!(m.pixels().iter().all(|&p| p == 3), "magenta everywhere");
    let count = |m: &Ql| {
        let i = (stub::COUNTER - RAM_BASE) as usize;
        u16::from_be_bytes([m.ram()[i], m.ram()[i + 1]])
    };
    let before = count(&m);
    frames(&mut m, 10);
    assert_eq!(count(&m) - before, 10, "one interrupt a frame");
    // 312 lines of 480 clocks.
    let t = m.now().0;
    frames(&mut m, 1);
    assert_eq!(m.now().0 - t, zx8301::FRAME_CLOCKS, "{}", m.now().0 - t);
}

#[test]
fn the_8_bit_bus_and_the_screen_slow_the_cpu() {
    // Filling 32 KB of screen with move.w d1,(a0)+ / dbra: 16384 rounds of
    // a word write (two byte cycles) and the loop's prefetches.
    let mut m = machine(&[]);
    while m.cpu.pc() != 0x116 {
        m.step_cycle();
    }
    let start = m.now().0;
    while m.cpu.pc() != 0x11c {
        m.step_cycle();
        assert!(m.now().0 - start < 50 * zx8301::FRAME_CLOCKS, "no end");
    }
    let per = (m.now().0 - start) as f64 / 16384.0;
    // A 68000 with no waits: 8 + 10 clocks a round. The 68008 moves the
    // word write and the three prefetch words in byte cycles (34), and the
    // write's bytes wait for free slots inside the picture's fetch (41.8).
    assert!((40.0..44.0).contains(&per), "{per} clocks a round");
}

#[test]
fn memory_map_and_mirrors() {
    let mut m = machine(&[]);
    let b = &mut m.board;
    b.write(0x2_0000, Size::Long, 0x1234_5678);
    assert_eq!(b.peek(0x2_0000, Size::Long), 0x1234_5678);
    assert_eq!(b.peek(0x12_0000, Size::Word), 0x1234, "1 MB wraps");
    b.write(0x4_0000, Size::Byte, 0x55);
    assert_eq!(b.peek(0x4_0000, Size::Byte), 0, "no expansion RAM");
    b.write(0x0_0100, Size::Byte, 0x55);
    assert_eq!(b.peek(0x0_0100, Size::Byte), 0x13, "ROM takes no write");
    // $18063 and a mirror of it.
    b.write(0x1_8063, Size::Byte, 0x80);
    assert_eq!(b.control, 0x80);
    b.write(0x1_9043, Size::Byte, 0x08);
    assert_eq!(b.control, 0x08);
    let mut m = machine(&[("ram", "640k")]);
    m.board.write(0xb_fffe, Size::Word, 0xbeef);
    assert_eq!(m.board.peek(0xb_fffe, Size::Word), 0xbeef);
}

#[test]
fn keys_reach_the_ipc() {
    let mut m = machine(&[]);
    m.type_text("A");
    let mut seen = false;
    let mut dbg = DebugHooks::default();
    for _ in 0..10 {
        m.run_frame(&mut dbg);
        let mx = m.board.zx.ipc.matrix;
        seen |= mx[4] == 0x10 && mx[7] == 0x01;
    }
    assert!(seen, "A with SHIFT");
    assert_eq!(m.board.zx.ipc.matrix, [0; 8]);
}

#[test]
fn joysticks_are_keys_to_the_ipc() {
    use mimic_core::port::PortKind;
    let mut m = machine(&[]);
    for p in [PORT_CTL1, PORT_CTL2] {
        m.connect(p, Box::new(devices_input::Joystick::new(PortKind::QlJoy)))
            .unwrap();
    }
    use mimic_core::input::Dirs;
    let digital = |port: PortId, dirs, buttons| TimedInput {
        at: Cycle(0),
        target: InputTarget::Port(port),
        event: InputEvent::Digital { dirs, buttons },
    };
    m.input(digital(PORT_CTL1, Dirs::LEFT, 1));
    m.input(digital(PORT_CTL2, Dirs::UP, 0));
    frames(&mut m, 1);
    // CTL1: SPACE and ←; CTL2: F4.
    assert_eq!(m.board.zx.ipc.row(1), 0x40 | 0x02);
    assert_eq!(m.board.zx.ipc.row(0), 0x01);
    assert_eq!(m.board.zx.ipc.matrix, [0; 8], "the keys themselves are up");
    assert!(m
        .connect(
            PORT_CTL1,
            Box::new(devices_input::Joystick::new(PortKind::QlJoy))
        )
        .is_err());
    let s = m.save_state();
    let mut n = machine(&[]);
    assert!(
        n.load_state(&s).is_err(),
        "no joysticks in the other machine"
    );
}

#[test]
fn the_ipc_sound_reaches_the_audio() {
    let mut m = machine(&[]);
    m.board.zx.ipc.sound.start([30, 0, 0, 0, 0, 0, 0, 0]);
    frames(&mut m, 25);
    let mut out = Vec::new();
    m.audio(&mut out);
    assert!(out.len() > 20_000, "{}", out.len());
    let flips = out
        .windows(2)
        .filter(|w| (w[0] >= 0) != (w[1] >= 0))
        .count() as f64;
    let secs = out.len() as f64 / 48_000.0;
    // 11457 / (30 + 9) ≈ 294 Hz.
    let hz = flips / 2.0 / secs;
    assert!((280.0..310.0).contains(&hz), "{hz} Hz");
}

#[test]
fn savestate_round_trip() {
    let mut m = machine(&[]);
    frames(&mut m, 5);
    let state = m.save_state();
    frames(&mut m, 5);
    let (pc, now, ram) = (m.cpu.pc(), m.now(), m.board.ram.clone());
    let mut n = machine(&[]);
    n.load_state(&state).unwrap();
    assert_eq!(n.save_state(), state);
    frames(&mut n, 5);
    assert_eq!((n.cpu.pc(), n.now()), (pc, now));
    assert_eq!(n.board.ram, ram);
    for cut in [0, 10, state.len() / 2, state.len() - 1] {
        assert!(n.load_state(&state[..cut]).is_err());
    }
    let mut other = machine(&[("ram", "640k")]);
    assert!(other.load_state(&state).is_err());
}

#[test]
fn the_debugger_reads_without_side_effects() {
    let mut m = machine(&[]);
    frames(&mut m, 2);
    assert_eq!(
        DebugTarget::peek(&m, CPU_SPACE, 0x68, Size::Long),
        Some(0x200)
    );
    assert_eq!(DebugTarget::peek(&m, ROM_SPACE, 0xc000, Size::Byte), None);
    assert!(DebugTarget::poke(
        &mut m,
        RAM_SPACE,
        0x10,
        Size::Word,
        0xabcd
    ));
    assert_eq!(m.board.peek(0x2_0010, Size::Word), 0xabcd);
    assert!(!DebugTarget::poke(&mut m, CPU_SPACE, 0x100, Size::Byte, 0));
    assert_eq!(m.disassemble(0x116).mnemonic.to_lowercase(), "move.w");
}
