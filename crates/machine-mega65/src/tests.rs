//! The MEGA65 with the stub ROM: banking, the I/O personalities, colour
//! RAM, the ROM protection, speeds, raster interrupts, savestates.

use super::*;
use crate::vic::Personality;
use cpu_45gs02::flag;

const LINES: u32 = vic::PAL.lines;

fn stub() -> Mega65 {
    let mut config = MachineConfig::default();
    config.options.insert("roms".into(), "stub".into());
    Mega65::new(&config).unwrap()
}

fn frames(m: &mut Mega65, n: u32) {
    let mut dbg = DebugHooks::new();
    for _ in 0..n {
        assert_eq!(m.run_frame(&mut dbg), StopReason::FrameDone);
    }
}

/// An unmapped CPU access.
fn cpu(a: u16) -> u32 {
    UNMAPPED | u32::from(a)
}

#[test]
fn the_stub_rom_boots_through_the_c64_kernal_vector() {
    let mut m = stub();
    frames(&mut m, 2);
    assert_eq!(m.cpu.pc, stub::DONE);
    assert_eq!(m.screen_text(0x0800, 5), "MIMIC");
    assert_eq!(m.board.vic.personality, Personality::Mega65);
    assert_eq!(m.board.vic.regs[0x20], 2);
    assert_eq!(
        m.framebuffer().rgb_at(0, 0),
        Some(Rgb8 { r: 255, g: 0, b: 0 }),
        "the border colour"
    );
}

#[test]
fn fields_are_50_hz_of_the_master_clock() {
    let mut m = stub();
    frames(&mut m, 1);
    let start = m.now().0;
    frames(&mut m, 10);
    assert_eq!((m.now().0 - start) / 10, u64::from(2596 * LINES));
}

fn stub_ntsc() -> Mega65 {
    let mut config = MachineConfig {
        video_format: Some(VideoStandard::Ntsc),
        ..Default::default()
    };
    config.options.insert("roms".into(), "stub".into());
    Mega65::new(&config).unwrap()
}

/// Master clocks of the next field.
fn field_clocks(m: &mut Mega65) -> u64 {
    let start = m.now().0;
    frames(m, 1);
    m.now().0 - start
}

#[test]
fn ntsc_has_its_own_frame() {
    let mut m = stub_ntsc();
    frames(&mut m, 1);
    assert_eq!(field_clocks(&mut m), 263 * 2574);
    let f = m.framebuffer();
    assert_eq!((f.width, f.height), (720, 480));
    assert_eq!(f.signal.standard, VideoStandard::Ntsc);
    let v = &m.board.vic;
    assert_eq!((v.regs[0x6f], v.regs[0x72]), (0x87, 24));
    // The display area is a line short of 400, its first raster 27.
    assert_eq!((v.reg16(0x48), v.reg16(0x4a)), (42, 441));
    assert_eq!(v.reg16(0x4e), 42, "YSCROLL 3");
    assert_eq!((v.row(27), v.row(6)), (42, 0));
    // The reset button keeps the standard.
    m.reset(ResetKind::Soft);
    frames(&mut m, 1);
    assert_eq!(m.framebuffer().height, 480);
}

#[test]
fn every_visible_line_of_both_standards_is_drawn_once() {
    for t in [vic::PAL, vic::NTSC] {
        let mut v = vic::Vic::new(t.ntsc);
        v.lines = t.lines as u16;
        let mut rows: Vec<u16> = (0..t.lines as u16)
            .flat_map(|r| [v.row(r), v.row(r) + 1])
            .collect();
        rows.sort_unstable();
        assert!(rows.iter().copied().eq(0..2 * t.lines as u16));
        assert!(t.first_row + t.height <= 2 * t.lines);
    }
}

#[test]
fn palntsc_switches_with_the_next_frame() {
    let mut m = stub();
    frames(&mut m, 2);
    m.board.vic.personality = Personality::Mega65;
    m.board.write(cpu(0xd06f), 0x80);
    assert_eq!(m.board.peek(cpu(0xd06f)), 0x87, "RASLINE0 follows");
    assert_eq!(m.framebuffer().height, 576, "the running frame stays");
    assert_eq!(field_clocks(&mut m), 312 * 2596);
    assert_eq!(field_clocks(&mut m), 263 * 2574);
    assert_eq!(m.framebuffer().height, 480);
    // The vertical positions wait for a hot register.
    assert_eq!(m.board.vic.reg16(0x48), 104);
    m.board.write(cpu(0xd011), 0x1b);
    assert_eq!(m.board.vic.reg16(0x48), 42);
    // A state goes into a machine that runs the other standard.
    let state = m.save_state();
    let mut n = stub();
    n.load_state(&state).unwrap();
    assert_eq!(n.framebuffer().height, 480);
    frames(&mut m, 3);
    frames(&mut n, 3);
    assert_eq!((m.now(), m.cpu.clone()), (n.now(), n.cpu.clone()));
    assert_eq!(m.save_state(), n.save_state());
    // And back.
    n.board.write(cpu(0xd06f), 0x00);
    frames(&mut n, 1);
    assert_eq!(field_clocks(&mut n), 312 * 2596);
    assert_eq!(n.framebuffer().height, 576);
    assert_eq!(n.board.vic.regs[0x72], 0);
}

#[test]
fn ntsc_sprites_keep_the_c64s_y() {
    let mut m = stub_ntsc();
    let b = &mut m.board;
    b.vic.regs[0x20] = 0;
    b.vic.regs[0x21] = 6;
    b.vic.regs[0x15] = 1;
    b.vic.regs[0x00] = 24;
    b.vic.regs[0x01] = 50;
    b.vic.regs[0x27] = 1;
    b.vic.regs[0x11] = 0x1b;
    b.vic.regs[0x6c..0x6f].copy_from_slice(&[0x00, 0x30, 0]);
    b.chip[0x3000] = 0x80;
    b.chip[0x2000] = 0x80;
    let mut out = vec![Rgb8::default(); 720];
    let mut lit = Vec::new();
    for row in 0..480 {
        render::line(&m.board, row, true, &mut out);
        if out[40] == rom_colour(1) {
            lit.push(row);
        }
    }
    assert_eq!(lit, [42, 43], "the display area's first two lines");
}

#[test]
fn old_states_positions_move_to_the_vics_coordinates() {
    let mut v = vic::Vic::new(false);
    for (reg, old) in [
        (0x48, 88u16),
        (0x4a, 488),
        (0x4c, 40),
        (0x4e, 88),
        (0x5c, 40),
    ] {
        v.regs[reg] = old as u8;
        v.regs[reg + 1] = (v.regs[reg + 1] & 0xf0) | (old >> 8) as u8;
    }
    (v.border_left, v.border_right) = (40, 40);
    v.from_visible_frame();
    assert_eq!(v, vic::Vic::new(false));
}

#[test]
fn attic_ram_is_reached_flat_by_map_and_by_dma() {
    let mut m = stub();
    let b = &mut m.board;
    b.write(0x0800_0000, 0x11);
    b.write(0x087f_ffff, 0x22);
    b.write(0x0880_0000, 0x33); // no cellar RAM
    assert_eq!(
        [0x0800_0000, 0x087f_ffff, 0x0880_0000, 0x0800_1000].map(|a| b.peek(a)),
        [0x11, 0x22, 0, 0]
    );
    // MAP: $2000 to $8002000.
    b.write(0x0800_2000, 0x44);
    let mut map = m.cpu.map;
    map.set(0x80, 0x0f, 0, 0);
    map.set(0x00, 0x20, 0, 0);
    assert_eq!(m.board.peek(map.translate(0x2000)), 0x44);
    // Enhanced DMA: 4 bytes from $4_0000 to $8123456 and back to $5_0000.
    let b = &mut m.board;
    b.chip[0x4_0000..0x4_0004].copy_from_slice(&[1, 2, 3, 4]);
    let lists: [&[u8]; 2] = [
        &[
            0x0b, 0x81, 0x81, 0, 0, 4, 0, 0, 0, 4, 0x56, 0x34, 2, 0, 0, 0,
        ],
        &[
            0x0b, 0x80, 0x81, 0, 0, 4, 0, 0x56, 0x34, 2, 0, 0, 5, 0, 0, 0,
        ],
    ];
    for list in lists {
        b.chip[0x3000..0x3000 + list.len()].copy_from_slice(list);
        b.devices[0x100..0x105].copy_from_slice(&[0, 0x30, 0, 1, 0]);
        let (map, mut pc) = (m.cpu.map, 0);
        dma::run(b, dma::Trigger::Enhanced, &map, &mut pc);
    }
    assert_eq!(b.peek(0x0812_3457), 2);
    assert_eq!(b.chip[0x5_0000..0x5_0004], [1, 2, 3, 4]);
}

#[test]
fn attic_ram_makes_the_cpu_wait() {
    // 100 times LDA [$10],Z (flat) from chip and from attic RAM.
    let clocks = |addr: u32, prefetch: u8| {
        let mut m = stub();
        frames(&mut m, 1);
        let b = &mut m.board;
        b.devices[0x1fe] = prefetch;
        b.chip[0x10..0x14].copy_from_slice(&addr.to_le_bytes());
        for i in 0..100 {
            // NOP-prefixed LDA (zp),Z, then INZ.
            b.chip[0x2000 + 4 * i..0x2004 + 4 * i].copy_from_slice(&[0xea, 0xb2, 0x10, 0x1b]);
        }
        let end = 0x2000 + 400;
        m.cpu.pc = 0x2000;
        m.cpu.z = 0;
        let start = m.now().0;
        while m.cpu.pc != end {
            m.step_cycle();
        }
        // The last access's wait.
        while m.stall > 0 {
            m.step_cycle();
        }
        m.now().0 - start
    };
    let chip = clocks(0x4_0000, 0);
    // 13 lines of 8 bytes, 87 reads within one.
    let close = |a: u64, b: u32| a.abs_diff(chip + u64::from(b)) <= 1;
    assert!(close(clocks(0x0800_0000, 0), 13 * 20 + 87 * 4));
    assert!(close(clocks(0x0800_0000, 1), 13 * 20));
}

#[test]
fn attic_ram_is_saved_by_used_pages() {
    let mut m = stub();
    frames(&mut m, 1);
    let empty = m.save_state();
    m.board.write(0x0812_3456, 0x77);
    m.board.waits = 0;
    let state = m.save_state();
    assert_eq!(state.len(), empty.len() + 2 + 0x1000);
    let mut n = stub();
    n.board.write(0x0800_0000, 1);
    n.board.waits = 0;
    n.load_state(&state).unwrap();
    assert_eq!(
        (n.board.peek(0x0812_3456), n.board.peek(0x0800_0000)),
        (0x77, 0)
    );
    assert_eq!(n.save_state(), state);
    // Zeroed again it saves as never used; the debugger's poke is free.
    n.poke(PHYS_SPACE, 0x0812_3456, Size::Byte, 0);
    assert_eq!(n.board.waits, 0);
    assert_eq!(n.save_state(), empty);
    // The reset button keeps it, power on clears it.
    n.board.write(0x0800_0000, 9);
    n.reset(ResetKind::Soft);
    assert_eq!(n.board.peek(0x0800_0000), 9);
    n.reset(ResetKind::Hard);
    assert_eq!(n.board.peek(0x0800_0000), 0);
}

#[test]
fn c64_banking_follows_the_port() {
    let mut m = stub();
    let b = &mut m.board;
    b.chip[0x2a000] = 0xba;
    b.chip[0x2e000] = 0x4b;
    b.chip[0x2d000] = 0xc4;
    b.chip[0xa000] = 0x11;
    // Port inputs pulled up: BASIC, KERNAL, I/O in.
    assert_eq!(b.peek(cpu(0xa000)), 0xba);
    assert_eq!(b.peek(cpu(0xe000)), 0x4b);
    // DDR all out, $36: BASIC out.
    b.write(cpu(0x0000), 0x2f);
    b.write(cpu(0x0001), 0x36);
    assert_eq!(b.peek(cpu(0xa000)), 0x11);
    assert_eq!(b.peek(cpu(0xe000)), 0x4b);
    // $33: the character ROM at $D000.
    b.write(cpu(0x0001), 0x33);
    assert_eq!(b.peek(cpu(0xd000)), 0xc4);
    // $30: all RAM.
    b.write(cpu(0x0001), 0x30);
    b.chip[0xe000] = 0x22;
    assert_eq!(b.peek(cpu(0xe000)), 0x22);
    // Writes under ROM go to RAM.
    b.write(cpu(0x0001), 0x37);
    b.write(cpu(0xa000), 0x33);
    assert_eq!(b.chip[0xa000], 0x33);
    assert_eq!(b.chip[0x2a000], 0xba);
}

#[test]
fn d030_maps_the_c65_rom() {
    let mut m = stub();
    let b = &mut m.board;
    b.chip[0x38000] = 0x38;
    b.chip[0x3a000] = 0x3a;
    b.chip[0x2c000] = 0x2c;
    b.chip[0x3e000] = 0x3e;
    // In the C64 personality $D030 is the C128's 2 MHz bit.
    b.write(cpu(0xd030), 0xb8);
    assert!(!b.vic.c128_fast && b.vic.regs[0x30] == 0);
    b.write(cpu(0xd02f), 0xa5);
    b.write(cpu(0xd02f), 0x96);
    assert_eq!(b.vic.personality, Personality::C65);
    b.write(cpu(0xd030), 0xb8);
    assert_eq!(
        [0x8000, 0xa000, 0xc000, 0xe000].map(|a| b.peek(cpu(a))),
        [0x38, 0x3a, 0x2c, 0x3e]
    );
    // Back to the C64 personality: the bits stay in force.
    b.write(cpu(0xd02f), 0x00);
    assert_eq!(b.vic.personality, Personality::C64);
    assert_eq!(b.peek(cpu(0x8000)), 0x38);
}

#[test]
fn the_rom_area_is_write_protected_and_mapped_writes_reach_ram() {
    let mut m = stub();
    let b = &mut m.board;
    let old = b.chip[0x2e000];
    b.write(0x2e000, !old);
    assert_eq!(b.chip[0x2e000], old);
    b.rom_protect = false;
    b.write(0x2e000, !old);
    assert_eq!(b.chip[0x2e000], !old);
    // Banks 4 and 5 are RAM.
    b.write(0x5_ffff, 0x77);
    assert_eq!(b.peek(0x5_ffff), 0x77);
    assert_eq!(b.peek(0x6_0000), 0, "nothing above 384 KB yet");
}

#[test]
fn colour_ram_is_mirrored_at_1f800_and_cram2k_covers_the_cias() {
    let mut m = stub();
    let b = &mut m.board;
    b.write(cpu(0xd800), 0x0e);
    assert_eq!(b.peek(0x0ff8_0000), 0x0e);
    assert_eq!(b.chip[0x1f800], 0x0e);
    b.write(0x1_f801, 0x05);
    assert_eq!(b.peek(cpu(0xd801)), 0x05);
    b.write(0x0ff8_0400, 0x09);
    // CRAM2K in the C65/MEGA65 personality: $DC00 is colour RAM $400.
    b.write(cpu(0xd02f), 0x47);
    b.write(cpu(0xd02f), 0x53);
    b.write(cpu(0xd030), 0x01);
    assert_eq!(b.peek(cpu(0xdc00)), 0x09);
    b.write(cpu(0xd030), 0x00);
    assert_ne!(b.peek(cpu(0xdc00)), 0x09, "the CIA again");
}

#[test]
fn the_io_personalities_are_reachable_by_their_28_bit_addresses() {
    let mut m = stub();
    let b = &mut m.board;
    // The palette is in the C65/MEGA65 personality only.
    b.write(0x0ffd_3100 + 6, 0x0f);
    assert_eq!(b.vic.palette[0][0][6], 0x0f);
    b.write(0x0ffd_0100 + 6, 0x99);
    assert_eq!(
        b.vic.palette[0][0][6], 0x0f,
        "C64: $D106 is a VIC-II mirror"
    );
    // KEY knocks in a row.
    b.write(cpu(0xd02f), 0x45);
    b.write(cpu(0xd02f), 0x54);
    assert_eq!(b.vic.personality, Personality::Ethernet);
    b.write(cpu(0xd02f), 0x47);
    assert_eq!(b.vic.personality, Personality::C64);
}

#[test]
fn speeds_follow_fast_vfast_c128_and_the_port() {
    let mut m = stub();
    let b = &mut m.board;
    assert_eq!(b.speed(), Speed::Mhz40, "as the hypervisor leaves it");
    b.write(cpu(0xd02f), 0x47);
    b.write(cpu(0xd02f), 0x53);
    b.write(cpu(0xd054), 0x00);
    assert_eq!(b.speed(), Speed::Mhz3_5);
    b.write(cpu(0xd031), 0x00);
    assert_eq!(b.speed(), Speed::Mhz1);
    b.write(cpu(0xd02f), 0x00);
    b.write(cpu(0xd030), 0x01);
    assert_eq!(b.speed(), Speed::Mhz2);
    b.write(cpu(0x0000), 65);
    assert_eq!(b.speed(), Speed::Mhz40);
    b.write(cpu(0x0000), 64);
    assert_eq!(b.speed(), Speed::Mhz2);
}

#[test]
fn cpu_cycles_a_frame_follow_the_speed() {
    let mut m = stub();
    // Count CPU ticks over one field at each speed (the stub sits in its
    // loop: JMP takes 3 cycles at every speed).
    let mut per_field = |speed: Speed| {
        frames(&mut m, 1);
        m.cpu.set_speed(speed);
        let regs = &mut m.board.vic.regs;
        let (d031, d054) = match speed {
            Speed::Mhz40 => (0x40, 0x40),
            Speed::Mhz3_5 => (0x40, 0),
            _ => (0, 0),
        };
        regs[0x31] = d031;
        regs[0x54] = d054;
        frames(&mut m, 1);
        let mut n = 0u64;
        while m.step(None).is_none() {
            n += 1;
        }
        n + 1
    };
    assert_eq!(per_field(Speed::Mhz1), u64::from(63 * LINES));
    assert_eq!(per_field(Speed::Mhz3_5), u64::from(221 * LINES));
    assert_eq!(per_field(Speed::Mhz40), u64::from(2596 * LINES));
}

#[test]
fn raster_compare_raises_the_vic_irq() {
    let mut m = stub();
    let b = &mut m.board;
    b.write(cpu(0xd012), 100);
    b.write(cpu(0xd01a), 1);
    for line in 0..LINES as u16 {
        b.vic.line(line);
    }
    assert!(b.vic.irq());
    assert_eq!(b.peek(cpu(0xd019)) & 0x81, 0x81);
    b.write(cpu(0xd019), 1);
    assert!(!b.vic.irq());
}

#[test]
fn savestates_are_deterministic() {
    let mut m = stub();
    frames(&mut m, 3);
    m.board.chip[0x4_0000] = 0x5a;
    let state = m.save_state();
    frames(&mut m, 5);
    let later = (m.now(), m.cpu.clone(), m.board.chip.clone());
    let mut n = stub();
    n.load_state(&state).unwrap();
    assert_eq!(n.board.chip[0x4_0000], 0x5a);
    frames(&mut n, 5);
    assert_eq!((n.now(), n.cpu.clone(), n.board.chip.clone()), later);
    assert!(n.load_state(&state[..state.len() / 2]).is_err());
}

#[test]
fn the_debugger_sees_the_cpu_view_and_the_physical_space() {
    let mut m = stub();
    frames(&mut m, 1);
    let t = m.debug_target(CPU).unwrap();
    assert_eq!(t.peek(CPU_SPACE, 0xfffc, Size::Word), Some(0xe000));
    assert_eq!(t.peek(PHYS_SPACE, 0x2fffc, Size::Word), Some(0xe000));
    assert!(t.poke(PHYS_SPACE, 0x4_1234, Size::Byte, 0x42));
    assert_eq!(t.peek(PHYS_SPACE, 0x4_1234, Size::Byte), Some(0x42));
    assert_eq!(t.disassemble(0xe000).to_string(), "SEI");
}

/// Put `list` at `$0700` and start it with `trigger_reg` ($D700 or $D705).
fn dma_job(m: &mut Mega65, list: &[u8], trigger_reg: u16) -> u32 {
    m.board.chip[0x700..0x700 + list.len()].copy_from_slice(list);
    let b = &mut m.board;
    b.write(cpu(0xd02f), 0x47);
    b.write(cpu(0xd02f), 0x53);
    // The tests' F018 lists have 11 bytes.
    b.write(cpu(0xd703), 0x00);
    b.write(cpu(0xd702), 0x00);
    b.write(cpu(0xd701), 0x07);
    b.write(cpu(trigger_reg), 0x00);
    let t = b.dma.take().unwrap();
    let map = m.cpu.map;
    let mut pc = m.cpu.pc;
    dma::run(&mut m.board, t, &map, &mut pc)
}

#[test]
fn dma_fills_and_copies_after_the_guides_examples() {
    let mut m = stub();
    // F018 (11 bytes): FILL+CHAIN 2000 x $20 at $0800, then FILL colour
    // RAM at $1F800 with 1.
    dma_job(
        &mut m,
        &[
            0x07, 0xd0, 0x07, 0x20, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, //
            0x03, 0xd0, 0x07, 0x01, 0x00, 0x00, 0x00, 0xf8, 0x01, 0x00, 0x00,
        ],
        0xd700,
    );
    assert!(m.board.chip[0x800..0x800 + 2000].iter().all(|&v| v == 0x20));
    assert_eq!(m.board.chip[0x800 + 2000], 0);
    assert_eq!(m.board.colour[1999], 1, "through the $1F800 mirror");
    // Copy the character set from $2D000 to $5000.
    m.board.chip[0x2d000..0x2e000].fill(0x3c);
    dma_job(
        &mut m,
        &[
            0x00, 0x00, 0x10, 0x00, 0xd0, 0x02, 0x00, 0x50, 0x00, 0x00, 0x00,
        ],
        0xd700,
    );
    assert!(m.board.chip[0x5000..0x6000].iter().all(|&v| v == 0x3c));
}

#[test]
fn enhanced_dma_with_megabyte_options_and_hold_reaches_the_io_area() {
    let mut m = stub();
    m.board.chip[0x900..0x904].copy_from_slice(&[1, 2, 3, 4]);
    // $81 $FF: destination megabyte $FF; copy 4 bytes from $0900 to
    // $FFD3020 with HOLD (bank $D | $10): the border colour gets 4.
    dma_job(
        &mut m,
        &[
            0x81, 0xff, 0x00, 0x00, 0x04, 0x00, 0x00, 0x09, 0x00, 0x20, 0x30, 0x1d, 0x00, 0x00,
        ],
        0xd705,
    );
    assert_eq!(m.board.vic.regs[0x20], 4);
    assert_eq!(m.board.devices[0x104], 0, "$D702 cleared the megabyte");
}

#[test]
fn f018b_lists_take_their_directions_from_the_command() {
    let mut m = stub();
    m.board.chip[0x900..0x904].copy_from_slice(&[1, 2, 3, 4]);
    // $0B: F018B. Command $20: the destination counts down, so the four
    // bytes at $0900 arrive mirrored below $0A03.
    dma_job(
        &mut m,
        &[
            0x0b, 0x00, 0x20, 0x04, 0x00, 0x00, 0x09, 0x00, 0x03, 0x0a, 0x00, 0x00, 0x00, 0x00,
        ],
        0xd705,
    );
    assert_eq!(m.board.chip[0xa00..0xa04], [4, 3, 2, 1]);
    // Command $10: the source counts down. Bank bit 6 is no direction here
    // but 4 megabytes: $FC and 4 make megabyte 0.
    dma_job(
        &mut m,
        &[
            0x0b, 0x81, 0xfc, 0x00, 0x10, 0x04, 0x00, 0x03, 0x09, 0x00, 0x00, 0x0b, 0x40, 0x00,
            0x00, 0x00,
        ],
        0xd705,
    );
    assert_eq!(m.board.chip[0xb00..0xb04], [4, 3, 2, 1]);
    // An F018 list: bank bit 6 of the destination.
    dma_job(
        &mut m,
        &[
            0x00, 0x04, 0x00, 0x00, 0x09, 0x00, 0x03, 0x0c, 0x40, 0x00, 0x00,
        ],
        0xd700,
    );
    assert_eq!(m.board.chip[0xc00..0xc04], [4, 3, 2, 1]);
}

/// The pixels of value `v` in full-colour columns of 4 cells at $4_0000
/// (32 lines each), sorted by `(x, y)`.
fn column_pixels(m: &Mega65, v: u8) -> Vec<(usize, usize)> {
    (0..8 * 256)
        .filter(|&i| m.board.chip[0x4_0000 + i] == v)
        .map(|i| (i / 256 * 8 + i % 8, i % 256 / 8))
        .collect()
}

#[test]
fn dma_draws_lines() {
    // From (x, y) = (5, 6), slope 1/2, 14 bytes: 12 pixels, the first one
    // three times. X offset 256 - 8 to the next column of 4 cells.
    let line = |mode: u8, start: u16, colour: u8| {
        let mut m = stub();
        let [lo, hi] = start.to_le_bytes();
        dma_job(
            &mut m,
            &[
                0x0a, 0x87, 0xf8, 0x88, 0x00, 0x8b, 0x00, 0x8c, 0x80, 0x8f, mode, 0x00, //
                0x03, 14, 0, colour, 0, 0, lo, hi, 0x04, 0, 0,
            ],
            0xd705,
        );
        column_pixels(&m, colour)
    };
    let half = |i: usize| i.div_ceil(2);
    let sorted = |mut v: Vec<(usize, usize)>| {
        v.sort_by_key(|&(x, y)| (x / 8, y, x));
        v
    };
    // After the wait of two steps one carry is in: the minor axis moves at
    // steps 3, 5, 7 …, the major one from step 3 on.
    let x_down = sorted((0..12).map(|i| (5 + i, 6 + half(i))).collect());
    assert_eq!(line(0x80, 6 * 8 + 5, 9), x_down);
    let x_up = sorted((0..12).map(|i| (5 + i, 20 - half(i))).collect());
    assert_eq!(line(0xa0, 20 * 8 + 5, 9), x_up);
    let y_right = sorted((0..12).map(|i| (5 + half(i), 6 + i)).collect());
    assert_eq!(line(0xc0, 6 * 8 + 5, 9), y_right);
    let y_left = sorted((0..12).map(|i| (10 - half(i), 6 + i)).collect());
    assert_eq!(line(0xe0, 256 + 6 * 8 + 2, 9), y_left);
}

#[test]
fn line_modes_y_offset_needs_address_bit_6_clear() {
    // Y major, slope 0, Y offset $100, 14 bytes from line 0 of a cell.
    let line = |start: u8| {
        let mut m = stub();
        dma_job(
            &mut m,
            &[
                0x0a, 0x89, 0x00, 0x8a, 0x01, 0x8f, 0xc0, 0x00, //
                0x03, 14, 0, 9, 0, 0, start, 0, 0x04, 0, 0,
            ],
            0xd705,
        );
        (0..0x400)
            .filter(|&i| m.board.chip[0x4_0000 + i] == 9)
            .collect::<Vec<_>>()
    };
    let rows = |from: usize, n: usize| (0..n).map(move |i| from + 8 * i);
    assert!(rows(0, 8).chain(rows(0x140, 4)).eq(line(0)));
    assert!(rows(0x40, 12).eq(line(0x40)), "no edge where bit 6 is set");
}

#[test]
fn dma_scales_and_slants_textures() {
    let mut m = stub();
    for i in 0..64 {
        m.board.chip[0x900 + i] = i as u8 + 1;
    }
    // Source step 1/2, destination 8 bytes: each texel two pixels high.
    dma_job(
        &mut m,
        &[
            0x0a, 0x82, 0x80, 0x83, 0x00, 0x84, 0x00, 0x85, 0x08, 0x00, //
            0x00, 6, 0, 0x00, 0x09, 0, 0x00, 0x00, 0x04, 0, 0,
        ],
        0xd705,
    );
    let column: Vec<u8> = (0..7).map(|y| m.board.chip[0x4_0000 + 8 * y]).collect();
    assert_eq!(column, [1, 1, 2, 2, 3, 3, 0]);
    // The source along X with slope 1/2 downwards ($9B–$9F): the first
    // texel three times.
    dma_job(
        &mut m,
        &[
            0x0a, 0x9b, 0x00, 0x9c, 0x80, 0x9f, 0x80, 0x00, //
            0x00, 6, 0, 0x00, 0x09, 0, 0x00, 0x0a, 0x00, 0, 0,
        ],
        0xd705,
    );
    assert_eq!(m.board.chip[0xa00..0xa06], [1, 1, 1, 10, 11, 20]);
    // A textured line: the destination's major axis moves at once.
    dma_job(
        &mut m,
        &[
            0x0a, 0x8f, 0xc0, 0x00, //
            0x00, 4, 0, 0x00, 0x09, 0, 0x00, 0x00, 0x05, 0, 0,
        ],
        0xd705,
    );
    let column: Vec<u8> = (0..5).map(|y| m.board.chip[0x5_0000 + 8 * y]).collect();
    assert_eq!(column, [1, 2, 3, 4, 0]);
}

#[test]
fn f018b_banks_reach_other_megabytes_and_hold_is_in_the_command() {
    let mut m = stub();
    m.board.chip[0x900..0x904].copy_from_slice(&[1, 2, 3, 4]);
    // Megabyte $7F and bank $14: $8040000; no hold.
    dma_job(
        &mut m,
        &[
            0x0b, 0x81, 0x7f, 0x00, 0x00, 4, 0, 0x00, 0x09, 0, 0x00, 0x00, 0x14, 0, 0, 0,
        ],
        0xd705,
    );
    let got: Vec<u8> = (0..4).map(|i| m.board.peek(0x0804_0000 + i)).collect();
    assert_eq!(got, [1, 2, 3, 4]);
    // Command bits 9 and 11 hold: the source, then the destination.
    for (hi, want) in [(0x02, [1, 1, 1, 1]), (0x08, [4, 0, 0, 0])] {
        m.board.chip[0xb00..0xb04].fill(0);
        dma_job(
            &mut m,
            &[
                0x0b, 0x00, 0x00, 4, 0, 0x00, 0x09, 0, 0x00, 0x0b, 0, hi, 0, 0,
            ],
            0xd705,
        );
        assert_eq!(m.board.chip[0xb00..0xb04], want);
    }
}

#[test]
fn dma_lengths_operations_and_times() {
    let mut m = stub();
    // $90: 65536 + 2 bytes; the option is gone in the chained job.
    let clocks = dma_job(
        &mut m,
        &[
            0x0a, 0x90, 1, 0x00, 0x07, 2, 0, 0x55, 0, 0, 0x00, 0x00, 0x04, 0, 0, //
            0x00, 0x03, 3, 0, 0x66, 0, 0, 0x00, 0x0c, 0x00, 0, 0,
        ],
        0xd705,
    );
    assert_eq!(m.board.chip[0x5_0001], 0x55);
    assert_eq!(m.board.chip[0x5_0002], 0);
    assert_eq!(m.board.chip[0xc02..0xc04], [0x66, 0]);
    assert_eq!(clocks, (2 + 4 + 11 + 0x1_0002) + (2 + 1 + 11 + 3));
    // The guide's raster bars: 619 bytes copied with $81 $FF. With the loop
    // around it (38 clocks) that is 1294, half a PAL raster.
    let clocks = dma_job(
        &mut m,
        &[
            0x81, 0xff, 0x00, 0x00, 0x6b, 0x02, 0x00, 0x09, 0x00, 0x20, 0x00, 0x1d, 0, 0,
        ],
        0xd705,
    );
    assert_eq!(clocks, 2 * 619 + 18);
    // Swap does nothing and ends the chain.
    dma_job(
        &mut m,
        &[
            0x06, 1, 0, 0x02, 0x0c, 0, 0x00, 0x0d, 0, 0, 0, //
            0x03, 1, 0, 0x77, 0, 0, 0x10, 0x0d, 0, 0, 0,
        ],
        0xd700,
    );
    assert_eq!((m.board.chip[0xd00], m.board.chip[0xd10]), (0, 0));
    // A fill writes the transparent value, a copy leaves it out.
    m.board.chip[0xe00..0xe04].copy_from_slice(&[7, 0x33, 7, 0x33]);
    dma_job(
        &mut m,
        &[
            0x0a, 0x86, 0x33, 0x07, 0x00, 0x04, 4, 0, 0x00, 0x0e, 0, 0x00, 0x0f, 0, 0, 0, //
            0x00, 0x03, 1, 0, 0x33, 0, 0, 0x04, 0x0f, 0, 0, 0,
        ],
        0xd705,
    );
    assert_eq!(m.board.chip[0xf00..0xf05], [7, 0, 7, 0, 0x33]);
}

#[test]
fn inline_dma_runs_the_list_after_the_instruction() {
    // A program at $2000: STA $D707, an inline FILL of 10 bytes with $AA
    // at $3000, then INC $D020.
    let mut m = stub();
    let prog = [
        0x8d, 0x07, 0xd7, // STA $D707
        0x00, 0x03, 0x0a, 0x00, 0xaa, 0x00, 0x00, 0x00, 0x30, 0x00, 0x00, 0x00, 0x00, //
        0xee, 0x20, 0xd0, // INC $D020
        0x4c, 0x13, 0x20, // JMP *
    ];
    m.board.chip[0x2000..0x2000 + prog.len()].copy_from_slice(&prog);
    m.board.write(cpu(0xd02f), 0x47);
    m.board.write(cpu(0xd02f), 0x53);
    m.board.vic.regs[0x20] = 0;
    m.cpu.pc = 0x2000;
    frames(&mut m, 1);
    assert!(m.board.chip[0x3000..0x300a].iter().all(|&v| v == 0xaa));
    assert_eq!(m.board.chip[0x300a], 0);
    assert_eq!(m.board.vic.regs[0x20], 1, "the CPU went on after the list");
    assert_eq!(m.cpu.pc, 0x2013);
}

#[test]
#[ignore = "timing probe"]
fn zz_speed_probe() {
    let mut m = stub();
    let t = std::time::Instant::now();
    frames(&mut m, 200);
    eprintln!("200 fields of the stub: {:?}", t.elapsed());
    m.board.vic.regs[0x31] = 0;
    let t = std::time::Instant::now();
    frames(&mut m, 200);
    eprintln!("200 fields at 1 MHz: {:?}", t.elapsed());
}

/// A stub machine with the MEGA65 personality open, the screen at $0400,
/// the character ROM's row 0 of character 1 set to $80 (a dot at the left).
fn video() -> Mega65 {
    let mut m = stub();
    let b = &mut m.board;
    b.write(cpu(0xd02f), 0x47);
    b.write(cpu(0xd02f), 0x53);
    // The stub ROM is $FF: start from an empty character ROM.
    b.charrom.fill(0);
    b.charrom[8] = 0x80;
    b.vic.regs[0x21] = 6;
    b.vic.regs[0x20] = 14;
    m
}

/// Render visible line `y`.
fn render_line(m: &Mega65, y: u16) -> Vec<Rgb8> {
    let mut out = vec![Rgb8::default(); vic::WIDTH];
    render::line(&m.board, y + 16, true, &mut out);
    out
}

fn rom_colour(i: usize) -> Rgb8 {
    vic::Vic::new(false).colours(0)[i]
}

#[test]
fn hot_registers_set_the_display_geometry() {
    let mut m = video();
    let v = &m.board.vic;
    assert_eq!((v.reg16(0x48), v.reg16(0x4a)), (104, 504));
    assert_eq!((v.border_left, v.border_right), (80, 80));
    assert_eq!(
        (v.reg16(0x4c), v.reg16(0x4e)),
        (80, 104),
        "XSCROLL 0, YSCROLL 3"
    );
    assert_eq!((v.regs[0x58], v.regs[0x5e], v.regs[0x7b]), (40, 40, 24));
    assert_eq!(v.addr24(0x60), 0x0400);
    assert_eq!(v.addr24(0x68) & 0xffff, 0x1000);
    // 24 rows, 38 columns.
    m.board.write(cpu(0xd011), 0x13);
    m.board.write(cpu(0xd016), 0xc0);
    let v = &m.board.vic;
    assert_eq!((v.reg16(0x48), v.reg16(0x4a)), (112, 496));
    assert_eq!((v.border_left, v.border_right), (94, 97));
    // H640 and V400: 80 columns, 50 rows.
    m.board.write(cpu(0xd031), 0x88);
    let v = &m.board.vic;
    assert_eq!((v.regs[0x58], v.regs[0x5e], v.regs[0x7b]), (80, 80, 49));
    assert_eq!(v.reg16(0x4c), 78, "2 pixels left with XSCROLL 0");
    // HOTREG clear: no update until it is set again.
    m.board.write(cpu(0xd05d), 0x00);
    m.board.write(cpu(0xd018), 0x25);
    assert_eq!(m.board.vic.addr24(0x60), 0x0400);
    m.board.write(cpu(0xd05d), 0x80);
    assert_eq!(m.board.vic.addr24(0x60), 0x0800);
    // The VIC bank from CIA 2: bank 1 ($4000).
    m.board.write(cpu(0xdd02), 0x03);
    m.board.write(cpu(0xdd00), 0x02);
    assert_eq!(m.board.vic.addr24(0x60), 0x4800);
}

#[test]
fn text_pixels_in_40_and_80_columns() {
    let mut m = video();
    m.board.chip[0x0400] = 1;
    m.board.colour[0] = 1;
    let l = render_line(&m, 88);
    assert_eq!(l[0], rom_colour(14), "border");
    assert_eq!(
        (l[40], l[41], l[42]),
        (rom_colour(1), rom_colour(1), rom_colour(6))
    );
    // Row 0's second pixel row is empty; line 89 is still pixel row 0.
    assert_eq!(render_line(&m, 89)[40], rom_colour(1));
    assert_eq!(render_line(&m, 90)[40], rom_colour(6));
    // H640: one physical pixel a character pixel; V400: a line a row.
    m.board.write(cpu(0xd016), 0xc9);
    m.board.write(cpu(0xd031), 0x88);
    let l = render_line(&m, 88);
    assert_eq!((l[40], l[41]), (rom_colour(1), rom_colour(6)));
    assert_eq!(render_line(&m, 89)[40], rom_colour(6));
    // The display blanked: border only.
    m.board.write(cpu(0xd011), 0x0b);
    assert_eq!(render_line(&m, 200)[300], rom_colour(14));
}

#[test]
fn vic_iii_attributes_reverse_and_underline() {
    let mut m = video();
    m.board.chip[0x0400] = 1;
    m.board.write(cpu(0xd031), 0x20);
    m.board.colour[0] = 0x20 | 1; // reverse, white
    let l = render_line(&m, 88);
    assert_eq!((l[40], l[42]), (rom_colour(6), rom_colour(1)), "reversed");
    m.board.colour[0] = 0x80 | 1; // underline: pixel row 7 all set
    assert_eq!(render_line(&m, 88 + 14)[46], rom_colour(1));
}

#[test]
fn multicolour_extended_background_and_bitmap() {
    let mut m = video();
    let b = &mut m.board;
    b.charrom[8] = 0b0110_1100; // pairs 01 10 11 00
    b.chip[0x0400] = 1;
    b.colour[0] = 0x08 | 5;
    b.vic.regs[0x22] = 2;
    b.vic.regs[0x23] = 7;
    b.write(cpu(0xd016), 0xd8);
    let l = render_line(&m, 88);
    assert_eq!([l[40], l[44], l[48], l[52]], [2, 7, 5, 6].map(rom_colour));
    // ECM: code bits 6-7 pick the background ($D022 for 01).
    let b = &mut m.board;
    b.write(cpu(0xd016), 0xc8);
    b.write(cpu(0xd011), 0x5b);
    b.chip[0x0400] = 0x41;
    b.charrom[8] = 0x80;
    b.colour[0] = 1;
    let l = render_line(&m, 88);
    assert_eq!((l[40], l[42]), (rom_colour(1), rom_colour(2)));
    // Hires bitmap at $2000 (CB bit 3): colours from the screen nybbles.
    let b = &mut m.board;
    b.write(cpu(0xd011), 0x3b);
    b.write(cpu(0xd018), 0x18);
    b.chip[0x2000] = 0x80;
    b.chip[0x0400] = 0x27; // fg 2, bg 7
    let l = render_line(&m, 88);
    assert_eq!((l[40], l[42]), (rom_colour(2), rom_colour(7)));
}

#[test]
fn sixteen_bit_full_colour_characters_and_gotox() {
    let mut m = video();
    let b = &mut m.board;
    b.write(cpu(0xd054), 0x45); // VFAST, CHR16, FCLRHI
                                // Character $100: 64 bytes at $4000, pixel 0 colour 3, pixel 1 transparent.
    b.chip[0x4000] = 3;
    b.chip[0x4002] = 0xff; // $FF: the colour RAM colour
    b.chip[0x0400] = 0x00;
    b.chip[0x0401] = 0x01;
    b.colour[1] = 5;
    let l = render_line(&m, 88);
    assert_eq!([l[40], l[42], l[44]], [3, 6, 5].map(rom_colour));
    // GOTOX in the first cell: the next one starts at X 16 (32 pixels on).
    let b = &mut m.board;
    b.chip[0x0400..0x0404].copy_from_slice(&[16, 0, 0x00, 0x01]);
    b.colour[0..4].copy_from_slice(&[0x10, 0, 0, 5]);
    let l = render_line(&m, 88);
    assert_eq!((l[40], l[72]), (rom_colour(6), rom_colour(3)));
}

/// Chars of 16 bits, 40 columns: the cells (screen word, colour bytes) at the
/// start of row 0, then a GOTOX to 320 and an empty cell.
fn rrb(m: &mut Mega65, cells: &[(u16, u8, u8)]) {
    let b = &mut m.board;
    b.vic.regs[0x54] |= 0x05;
    b.vic.regs[0x58] = 80;
    let mut all = cells.to_vec();
    all.extend([(320, 0x10, 0), (0x20, 0, 0)]);
    b.chip[0x0400..0x0c00].fill(0);
    for (i, (s, c0, c1)) in all.into_iter().enumerate() {
        b.chip[0x0400 + 2 * i..0x0402 + 2 * i].copy_from_slice(&s.to_le_bytes());
        b.colour[2 * i..2 * i + 2].copy_from_slice(&[c0, c1]);
    }
}

#[test]
fn gotox_layers_transparency_and_priority() {
    let mut m = video();
    // Character $100: colour 3 in the even pixels, $101 all 5.
    for i in 0..64 {
        m.board.chip[0x4000 + i] = if i % 2 == 0 { 3 } else { 0 };
        m.board.chip[0x4040 + i] = 5;
    }
    let c = rom_colour;
    let px = |m: &Mega65, y, x: usize| render_line(m, y)[40 + 2 * x];
    rrb(&mut m, &[(0x101, 0, 0), (0, 0x90, 0), (0x100, 0, 0)]);
    assert_eq!(
        [0, 1, 2].map(|x| px(&m, 88, x)),
        [3, 5, 3].map(c),
        "seen through"
    );
    rrb(&mut m, &[(0x101, 0, 0), (0, 0x10, 0), (0x100, 0, 0)]);
    assert_eq!([0, 1].map(|x| px(&m, 88, x)), [3, 6].map(c), "covered");
    // To the left of the edge: 1020 is -4.
    rrb(&mut m, &[(1020, 0x10, 0), (0x101, 0, 0)]);
    assert_eq!([0, 3, 4].map(|x| px(&m, 88, x)), [5, 5, 6].map(c));
    m.board.vic.regs[0x7c] |= 8;
    assert_eq!(px(&m, 88, 0), c(6), "NORRBWRAP");
    m.board.vic.regs[0x7c] = 0;
    // Trimmed by 5; the display ends with the pixel painted last.
    rrb(
        &mut m,
        &[
            (0xa101, 0, 0),
            (0x101, 0, 0),
            (8, 0x10, 0),
            (0xe101, 0, 0),
            (0xffff, 0, 0),
        ],
    );
    assert_eq!([2, 3, 8, 9].map(|x| px(&m, 88, x)), [5, 5, 5, 6].map(c));
    // $FFFF ended row 0 after 5 cells: row 1 starts behind it.
    m.board.chip[0x040a..0x040c].copy_from_slice(&[1, 1]);
    m.board.colour[10] = 0;
    assert_eq!(px(&m, 104, 0), c(5));

    // A sprite behind the foreground: hidden by transparent pixels too, until
    // a GOTOX (without the foreground flag); characters as background.
    let sprite = [(0x00, 24), (0x01, 50), (0x27, 2), (0x1b, 1), (0x15, 1)];
    for (r, v) in sprite {
        m.board.vic.regs[r] = v;
    }
    let show = |m: &mut Mega65, cells: &[(u16, u8, u8)]| {
        rrb(m, cells);
        m.board.chip[0x07f8] = 0x30;
        m.board.chip[0x0c00] = 0xff;
        [0, 1].map(|x| px(m, 88, x))
    };
    assert_eq!(show(&mut m, &[(0x100, 0, 0)]), [3, 6].map(c));
    assert_eq!(show(&mut m, &[(0, 0x10, 0), (0x100, 0, 0)]), [3, 2].map(c));
    assert_eq!(show(&mut m, &[(0, 0x14, 0), (0x100, 0, 0)]), [3, 6].map(c));
    assert_eq!(show(&mut m, &[(0, 0x50, 0), (0x100, 0, 0)]), [2, 2].map(c));
}

#[test]
fn gotox_row_offset_mask_and_palette() {
    let mut m = video();
    // Two characters below each other: row n has colour n.
    for i in 0..128 {
        m.board.chip[0x4000 + i] = (i / 8) as u8;
    }
    m.board.chip[0x4000..0x4008].fill(9);
    let c = rom_colour;
    let rows = |m: &Mega65| [0u16, 1, 7].map(|r| render_line(m, 88 + 2 * r)[40]);
    rrb(&mut m, &[(3 << 13, 0x10, 0), (0x100, 0, 0)]);
    assert_eq!(rows(&m), [3, 4, 10].map(c));
    rrb(&mut m, &[(1 << 13 | 0x1000, 0x10, 0), (0x101, 0, 0)]);
    assert_eq!(rows(&m), [7, 8, 14].map(c), "upwards");
    rrb(&mut m, &[(0, 0x18, 0x82), (0x100, 0, 0)]);
    assert_eq!(rows(&m), [6, 1, 7].map(c), "rows 1 and 7 only");
    // Bold and reverse select the other palette for what follows.
    m.board.vic.palette[1][0][0x40] = 0x0a;
    m.board.vic.regs[0x70] = 1;
    m.board.chip[0x4000] = 0x40;
    rrb(&mut m, &[(0, 0x10, 0x60), (0x100, 0, 0)]);
    assert_eq!(render_line(&m, 88)[40].r, 0xa0);
    rrb(&mut m, &[(0, 0x10, 0), (0x100, 0, 0)]);
    assert_eq!(render_line(&m, 88)[40].r, 0);
}

#[test]
fn attributes_blink_and_the_colours_of_16_bit_characters() {
    let mut m = video();
    let c = rom_colour;
    m.board.vic.regs[0x31] |= 0x20;
    m.board.chip[0x0400] = 1; // pixel 0 set, 1 clear
    let two = |m: &Mega65, blink| {
        let mut out = vec![Rgb8::default(); vic::WIDTH];
        render::line(&m.board, 104, blink, &mut out);
        [out[40], out[42]]
    };
    m.board.colour[0] = 0x11;
    assert_eq!(
        (two(&m, true), two(&m, false)),
        ([1, 6].map(c), [6, 6].map(c))
    );
    // With reverse only that blinks.
    m.board.colour[0] = 0x31;
    assert_eq!(
        (two(&m, true), two(&m, false)),
        ([6, 1].map(c), [1, 6].map(c))
    );
    // 16 bits: the attributes are in the second colour byte; without them
    // it is 4 bits of colour, 8 in multicolour mode with FCOLMCM.
    rrb(&mut m, &[(1, 0, 0x21)]);
    assert_eq!(two(&m, true), [6, 1].map(c));
    m.board.vic.regs[0x31] &= !0x20;
    assert_eq!(two(&m, true), [1, 6].map(c));
    m.board.vic.palette[0][0][0x21] = 0x0b;
    m.board.vic.regs[0x16] |= 0x10;
    assert_eq!(two(&m, true), [1, 6].map(c));
    m.board.vic.regs[0x63] |= 0x40;
    assert_eq!(two(&m, true)[0].r, 0xb0);
}

#[test]
fn bitmaps_with_16_bit_cells_take_two_colour_bytes() {
    let mut m = video();
    let c = rom_colour;
    let b = &mut m.board;
    b.write(cpu(0xd011), 0x3b);
    b.write(cpu(0xd018), 0x18); // the bitmap at $2000
    b.vic.regs[0x54] |= 1;
    b.chip[0x0400..0x0404].copy_from_slice(&[2, 7, 5, 3]);
    b.chip[0x2000] = 0b1010_0000;
    b.chip[0x2010] = 0x80; // card 1: two cells on
    let l = render_line(&m, 88);
    assert_eq!(
        [0, 1, 2, 8, 9].map(|x| l[40 + 2 * x]),
        [2, 7, 2, 5, 3].map(c)
    );
    // Row 1: 40 cells on in the bitmap, 80 bytes in the screen.
    m.board.chip[0x0450..0x0452].copy_from_slice(&[4, 1]);
    m.board.chip[0x2000 + 40 * 8] = 0x80;
    let l = render_line(&m, 104);
    assert_eq!([0, 1].map(|x| l[40 + 2 * x]), [4, 1].map(c));
    // Multicolour: pair 01 the first byte, 10 the second, 11 the second
    // colour RAM byte.
    m.board.vic.regs[0x16] |= 0x10;
    m.board.chip[0x2000] = 0b0110_1100;
    m.board.colour[1] = 5;
    let l = render_line(&m, 88);
    assert_eq!([0, 2, 4, 6].map(|x| l[40 + 2 * x]), [2, 7, 5, 6].map(c));
}

#[test]
fn full_colour_characters_from_the_attic_ram() {
    let mut m = video();
    let c = rom_colour;
    for i in 0..8 {
        m.board.write(0x0800_4000 + i, 1 + i as u8);
        m.board.write(0x0800_4040 + i, 0x21);
    }
    m.board.chip[0x4000] = 9;
    let px = |m: &Mega65, n: usize| {
        let l = render_line(m, 88);
        (0..n).map(|x| l[40 + 2 * x]).collect::<Vec<_>>()
    };
    rrb(&mut m, &[(0x100, 0, 0)]);
    assert_eq!(px(&m, 1), [c(9)]);
    m.board.vic.regs[0x63] |= 0x80;
    assert_eq!(px(&m, 3), [1, 2, 3].map(c));
    rrb(&mut m, &[(0x100, 0x40, 0)]);
    assert_eq!(px(&m, 3), [8, 7, 6].map(c), "flipped");
    // Nybbles: the flip leaves their order in the byte.
    rrb(&mut m, &[(0x101, 0x08, 0)]);
    assert_eq!(px(&m, 2), [1, 2].map(c));
    rrb(&mut m, &[(0x101, 0x48, 0)]);
    assert_eq!(px(&m, 2), [1, 2].map(c));
}

#[test]
fn output_filters_smooth_and_darken() {
    let mut m = video();
    let grey = |v: u8| Rgb8 { r: v, g: v, b: v };
    let run = |m: &Mega65, y| {
        let mut row = [0, 0, 0, 200, 0, 0, 0, 80].map(grey);
        assert_eq!(
            render::filtered(&m.board),
            m.board.vic.regs[0x54] & 0x28 != 0
        );
        render::filter(&m.board, y, &mut row);
        row.map(|p| p.g)
    };
    assert_eq!(run(&m, 0), [0, 0, 0, 200, 0, 0, 0, 80]);
    m.board.vic.regs[0x54] |= 0x08;
    assert_eq!(run(&m, 0), [0, 0, 50, 50, 50, 50, 20, 40]);
    m.board.vic.regs[0x54] = 0x60;
    let mut row = [grey(255); 2];
    render::filter(&m.board, 0, &mut row);
    assert_eq!(row, [grey(254), grey(239)]);
    let mut row = [grey(255); 2];
    render::filter(&m.board, 1, &mut row);
    assert_eq!(row, [grey(127), grey(111)]);
    m.board.vic.regs[0x53] |= 0x40;
    let mut row = [grey(255); 2];
    render::filter(&m.board, 1, &mut row);
    assert_eq!(row, [grey(127), grey(95)]);
    // Not with 400 lines, except with DBLRR.
    m.board.vic.regs[0x31] |= 0x08;
    assert_eq!(run(&m, 1)[3], 200);
    m.board.vic.regs[0x51] |= 0x40;
    assert_eq!(run(&m, 1)[3], 75);
}

/// Plain text has a short way of its own; CHARY16 (without an effect on
/// characters from RAM) takes the long one.
#[test]
fn plain_text_is_drawn_the_same_both_ways() {
    let mut m = video();
    let b = &mut m.board;
    for i in 0..0x800u32 {
        let v = i.wrapping_mul(0x9e37_79b1) >> 13;
        b.chip[0x0400 + i as usize] = v as u8;
        b.chip[0x3000 + i as usize] = (v >> 3) as u8;
        b.colour[i as usize] = (v >> 5) as u8;
    }
    for i in 0..256 {
        b.vic.palette[1][0][i] = 255 - i as u8;
    }
    for d031 in [0x40, 0x60, 0xe0, 0xe8] {
        m.board.write(cpu(0xd031), d031);
        m.board.vic.regs[0x69] = 0x30;
        m.board.vic.regs[0x70] = 1;
        m.board.vic.regs[0x53] = (d031 & 8) << 1; // BOLDISALT
        for blink in [false, true] {
            for y in 100..200 {
                let mut out = [(); 2].map(|_| vec![Rgb8::default(); vic::WIDTH]);
                for (out, way) in out.iter_mut().zip([0, 0x10]) {
                    m.board.vic.regs[0x7a] = way;
                    render::line(&m.board, y, blink, out);
                }
                assert!(out[0] == out[1], "$D031 {d031:02x}, line {y}");
            }
        }
    }
}

#[test]
fn text_scales_in_both_directions() {
    let mut m = video();
    let c = rom_colour;
    let b = &mut m.board;
    b.charrom[8..16].copy_from_slice(&[0x80, 0x40, 0x80, 0x40, 0x80, 0x40, 0x80, 0xc0]);
    b.chip[0x0400] = 1;
    b.colour[0] = 1;
    // CHRXSCL 60: twice as wide; 240: half.
    b.vic.regs[0x5a] = 60;
    let l = render_line(&m, 88);
    assert_eq!([l[40], l[43], l[44]], [1, 1, 6].map(c));
    m.board.vic.regs[0x5a] = 240;
    let l = render_line(&m, 90);
    assert_eq!([l[40], l[41], l[42]], [6, 1, 6].map(c));
    m.board.vic.regs[0x5a] = 120;
    // Lines of each pixel row by CHRYSCL, with 200 and 400 lines.
    let mut rows = |v400: bool, yscl: u8, dbl: bool| {
        m.board.vic.regs[0x31] = if v400 { 0x48 } else { 0x40 };
        m.board.vic.regs[0x5b] = yscl;
        m.board.vic.regs[0x51] = if dbl { 0xc0 } else { 0x80 };
        let row = |y| {
            let l = render_line(&m, y);
            (l[40] == c(1), l[42] == c(1))
        };
        let mut runs = vec![0; 1];
        for y in 88..88 + 64 {
            if y > 88 && row(y) != row(y - 1) {
                runs.push(0);
            }
            *runs.last_mut().unwrap() += 1;
        }
        runs[..7].to_vec()
    };
    assert_eq!(rows(false, 1, false), [2; 7]);
    assert_eq!(rows(true, 0, false), [1; 7]);
    assert_eq!(rows(true, 1, false), [2; 7]);
    assert_eq!(rows(false, 3, false), [4; 7]);
    assert_eq!(rows(true, 2, false)[..4], [3, 3, 2, 3]);
    // DBLRR: the buffer lasts two lines.
    assert_eq!(rows(false, 0, true), [2; 7]);
}

#[test]
fn alpha_blends_with_the_background() {
    let mut m = video();
    let c = rom_colour;
    m.board.chip[0x4000..0x4004].copy_from_slice(&[0x80, 0x00, 0xff, 0x40]);
    m.board.chip[0x4040] = 0x91; // nybbles 1 ($1F) and 9 ($9F)
    rrb(&mut m, &[(0x100, 0x20, 1), (0x101, 0x28, 1)]);
    let mix = |a: u32| {
        let f = |x: u8, y: u8| ((u32::from(x) * a + u32::from(y) * (256 - a)) >> 8) as u8;
        let (t, u) = (c(1), c(6));
        Rgb8 {
            r: f(t.r, u.r),
            g: f(t.g, u.g),
            b: f(t.b, u.b),
        }
    };
    let at = |m: &Mega65| {
        let l = render_line(m, 88);
        [0, 1, 2, 3, 8, 9].map(|x| l[40 + 2 * x])
    };
    // Without ALPHEN the colour of all that is not 0.
    assert_eq!(at(&m), [1, 6, 1, 1, 1, 1].map(c));
    m.board.vic.regs[0x54] |= 0x80;
    assert_eq!(
        at(&m),
        [mix(0x80), c(6), mix(0xff), mix(0x40), mix(0x1f), mix(0x9f)]
    );
    // A sprite with SPRENALPHA by SPRALPHAVAL, over the text too.
    m.board.chip[0x07f8] = 0x30;
    m.board.chip[0x0c00] = 0xff;
    let regs = [
        (0x00, 24),
        (0x01, 50),
        (0x27, 1),
        (0x15, 1),
        (0x74, 1),
        (0x75, 0x60),
    ];
    for (r, v) in regs {
        m.board.vic.regs[r] = v;
    }
    assert_eq!(at(&m)[..3], [mix(0x60); 3]);
    m.board.vic.regs[0x74] = 0;
    assert_eq!(at(&m)[..2], [mix(0x80), mix(0xff)], "the text's value");
}

#[test]
fn sprites_position_expand_priority_and_collide() {
    let mut m = video();
    let b = &mut m.board;
    // Sprite 0 at X 24, Y 50: the display's top left; its image at $0C00
    // (pointer $30 at $07F8); row 0 = $80 00 00.
    b.chip[0x07f8] = 0x30;
    b.chip[0x0c00] = 0x80;
    b.vic.regs[0x00] = 24;
    b.vic.regs[0x01] = 50;
    b.vic.regs[0x27] = 2;
    b.vic.regs[0x15] = 1;
    let l = render_line(&m, 88);
    assert_eq!(
        (l[40], l[41], l[42]),
        (rom_colour(2), rom_colour(2), rom_colour(6))
    );
    assert_eq!(
        render_line(&m, 86)[40],
        rom_colour(14),
        "the line before: border"
    );
    // X expanded: 4 pixels.
    m.board.vic.regs[0x1d] = 1;
    assert_eq!(render_line(&m, 88)[43], rom_colour(2));
    // Behind the foreground: the text dot wins, the collision is seen.
    let b = &mut m.board;
    b.chip[0x0400] = 1;
    b.colour[0] = 1;
    b.vic.regs[0x1b] = 1;
    let mut out = vec![Rgb8::default(); vic::WIDTH];
    let (ss, sd) = render::line(&m.board, 104, true, &mut out);
    assert_eq!(out[40], rom_colour(1));
    assert_eq!(out[42], rom_colour(2));
    assert_eq!((ss, sd), (0, 1));
    m.board.vic.collide(ss, sd);
    assert_eq!(m.board.vic.irq_flags & 2, 2);
    assert_eq!(m.board.read(cpu(0xd01f)), 1);
    assert_eq!(m.board.read(cpu(0xd01f)), 0, "cleared by the read");
}

#[test]
fn palette_ram_banks_and_the_rom_colours() {
    let mut m = video();
    let b = &mut m.board;
    // Bank 1 mapped for the CPU, red of colour 5 = $F0 swapped: 15 -> 255?
    b.write(cpu(0xd070), 0x40);
    b.write(cpu(0xd105), 0x0f);
    b.write(cpu(0xd205), 0x80);
    b.write(cpu(0xd305), 0x00);
    assert_eq!(b.vic.palette[1][0][5], 0x0f);
    assert_eq!(b.vic.palette[0][0][5], 0);
    // Shown from bank 1 with PAL set: the nybbles swapped.
    b.write(cpu(0xd070), 0x10);
    b.write(cpu(0xd030), 0x04);
    let c = b.vic.colours(1)[5];
    assert_eq!((c.r, c.g, c.b), (0xf0, 0x08, 0x00));
    // Without PAL colours 0-15 come from the ROM.
    b.write(cpu(0xd030), 0x00);
    assert_eq!(b.vic.colours(1)[5], rom_colour(5));
}

#[test]
fn vic_iii_bitplanes_combine_planes_in_cells() {
    let mut m = video();
    let b = &mut m.board;
    // BPM, 320 x 200; planes 0 and 1 on; plane 0 at $2000 (block 1), plane 1
    // at $10000 + $4000 (block 2); palette from the ROM.
    b.write(cpu(0xd031), 0x10);
    b.write(cpu(0xd032), 0x03);
    b.write(cpu(0xd033), 0x02);
    b.write(cpu(0xd034), 0x04);
    b.chip[0x2000] = 0xc0; // plane 0: pixels 0, 1
    b.chip[0x1_4000] = 0x60; // plane 1: pixels 1, 2
                             // Row 1 of the first cell: the next byte.
    b.chip[0x2001] = 0x80;
    let l = render_line(&m, 88);
    assert_eq!([l[40], l[42], l[44], l[46]], [1, 3, 2, 0].map(rom_colour));
    assert_eq!(render_line(&m, 90)[40], rom_colour(1));
    // The complement register turns plane 3 on everywhere (+8).
    m.board.write(cpu(0xd03b), 0x08);
    assert_eq!(render_line(&m, 88)[46], rom_colour(8));
}

#[test]
fn bitplanes_move_over_the_border_and_lie_behind_sprites() {
    let mut m = video();
    let b = &mut m.board;
    b.write(cpu(0xd031), 0x10);
    b.write(cpu(0xd032), 0x05);
    b.chip[0..0x2000].fill(0);
    b.chip[0x2000] = 0x80;
    b.chip[0x2000 + 7 * 320 + 7] = 0x80; // line 63
    b.write(cpu(0xd033), 0x02); // plane 0 at $2000
    b.write(cpu(0xd035), 0x04); // plane 2 at $4000: all set
    b.chip[0x4000..0x6000].fill(0xff);
    let c = rom_colour;
    assert_eq!(render_line(&m, 88)[39..43], [c(14), c(5), c(5), c(4)]);
    // Two pixels left and one line up: over both borders, and what they
    // leave free has the border's colour.
    b_write(&mut m, 0xd03e, 0xfe);
    b_write(&mut m, 0xd03f, 0xff);
    let l = render_line(&m, 86);
    assert_eq!([l[35], l[36], l[38]], [c(14), c(5), c(4)]);
    assert_eq!([l[675], l[676]], [c(4), c(14)]);
    assert_eq!(render_line(&m, 84)[36], c(14));
    assert_eq!(render_line(&m, 88 + 2 * 62)[36], c(5));
    assert_eq!(render_line(&m, 86 + 2 * 200)[36], c(14));
    // The text scroll does not move them.
    m.board.vic.regs[0x4c] += 3;
    m.board.vic.regs[0x4e] += 3;
    assert_eq!(render_line(&m, 86)[36], c(5));
    // A sprite behind the foreground: in front of the planes all the same,
    // without a collision.
    let b = &mut m.board;
    b.chip[0x07f8] = 0x30;
    b.chip[0x0c00] = 0x80;
    for (r, v) in [(0x00, 24), (0x01, 50), (0x27, 2), (0x1b, 1), (0x15, 1)] {
        b.vic.regs[r] = v;
    }
    let mut out = vec![Rgb8::default(); vic::WIDTH];
    assert_eq!(render::line(&m.board, 104, true, &mut out), (0, 0));
    assert_eq!([out[40], out[42]], [c(2), c(4)]);
}

fn b_write(m: &mut Mega65, reg: u16, v: u8) {
    m.board.write(cpu(reg), v);
}

#[test]
fn sprites_modify_the_colours_below() {
    let mut m = video();
    let b = &mut m.board;
    b.chip[0x07f8..0x07fa].copy_from_slice(&[0x30, 0x31]);
    b.chip[0x0c00] = 0xb0; // pixels 0, 2, 3
    b.chip[0x0c40] = 0xff;
    // A text dot in the first pixel, colour 1 on 6; sprite 1 from X 25 on.
    b.chip[0x0400] = 1;
    b.colour[0] = 1;
    for (r, v) in [
        (0x00, 24),
        (0x01, 50),
        (0x02, 26),
        (0x03, 50),
        (0x28, 2),
        (0x15, 3),
        (0x1b, 1),
        (0x49, 0x10),
    ] {
        b.vic.regs[r] = v;
    }
    let c = rom_colour;
    let mut out = vec![Rgb8::default(); vic::WIDTH];
    // Bit 0 inverted: the text 1 -> 0, sprite 1's colour 2 -> 3; behind the
    // foreground means nothing; both collisions are seen.
    assert_eq!(render::line(&m.board, 104, true, &mut out), (3, 1));
    assert_eq!([40, 42, 44, 46, 48].map(|x| out[x]), [0, 6, 3, 3, 2].map(c));
    // Multicolour: pairs %10 and %11 on bits 0 and 1.
    m.board.vic.regs[0x15] = 1;
    m.board.vic.regs[0x1c] = 1;
    let l = render_line(&m, 88);
    assert_eq!([40, 42, 44, 46, 48].map(|x| l[x]), [3, 4, 5, 5, 6].map(c));
    // Over the border too (14 ^ 1), without collisions.
    m.board.vic.regs[0x1c] = 0;
    m.board.vic.regs[0x00] = 10;
    assert_eq!(render_line(&m, 88)[12], c(15));
    // Sprite 6 in multicolour changes bits 4 and 5: colour 6 -> $36.
    let b = &mut m.board;
    b.chip[0x07fe] = 0x31;
    b.vic.palette[0][0][0x36] = 0x0a;
    for (r, v) in [
        (0x0c, 24),
        (0x0d, 50),
        (0x15, 0x40),
        (0x1c, 0x40),
        (0x4b, 0x40),
    ] {
        b.vic.regs[r] = v;
    }
    assert_eq!(render_line(&m, 88)[42].r, 0xa0);
}

#[test]
fn the_display_address_translator_reaches_the_bitplanes() {
    let mut m = video();
    // 320 x 200, plane 0 at $4000, plane 3 at $16000 (both line fields).
    for (r, v) in [(0xd033, 0x44), (0xd036, 0x66), (0xd03c, 5), (0xd03d, 19)] {
        b_write(&mut m, r, v);
    }
    let at = 2 * 320 + 3 + 5 * 8;
    b_write(&mut m, 0xd040, 0xa5);
    b_write(&mut m, 0xd043, 0x5a);
    assert_eq!(m.board.chip[0x4000 + at], 0xa5);
    assert_eq!(m.board.chip[0x1_6000 + at], 0x5a);
    m.board.chip[0x4000 + at] = 0x11;
    assert_eq!(m.board.read(cpu(0xd040)), 0x11);
    assert_eq!(m.board.peek(0x0ffd_3040), 0x11);
    // H640, the 128 KB from $40000; the C64 personality has no ports.
    b_write(&mut m, 0xd031, 0x80);
    m.board.vic.regs[0x7c] = 2;
    b_write(&mut m, 0xd040, 0x77);
    assert_eq!(m.board.chip[0x4_4000 + 2 * 640 + 3 + 40], 0x77);
    b_write(&mut m, 0xd02f, 0);
    b_write(&mut m, 0xd040, 0x99);
    assert_eq!(m.board.chip[0x4_4000 + 2 * 640 + 3 + 40], 0x77);
}

/// BASIC 65's screens: planes in banks 4 and 5 (BITPBANK 2), 400 lines
/// from two blocks.
#[test]
fn bitplanes_from_another_128k_with_even_and_odd_blocks() {
    let mut m = video();
    let b = &mut m.board;
    b.vic.regs[0x31] = 0x99; // H640, BPM, V400, INT
    b.vic.regs[0x16] = 0xc9;
    b.vic.regs[0x32] = 0x81;
    b.vic.regs[0x33] = 0xc8; // odd lines block 6, even ones 4
    b.vic.regs[0x3a] = 0xc8; // plane 7: H640 shows all eight
    b.vic.regs[0x7c] = 2;
    b.vic.hot();
    b.chip[0x4_8000] = 0x80;
    b.chip[0x5_8000] = 0x80;
    b.chip[0x4_c000] = 0x40;
    b.vic.palette[0][0][0x81] = 0x01;
    let even = render_line(&m, 88);
    assert_eq!(even[40].r, 0x10, "colour $81");
    assert_eq!(even[41], rom_colour(0));
    let odd = render_line(&m, 89);
    assert_eq!([odd[40], odd[41]], [0, 1].map(rom_colour));
}

#[test]
fn viciv_sprites_16_colours_sizes_tiles_and_native_pixels() {
    let mut m = video();
    let b = &mut m.board;
    // Sprite 1, 16-bit pointer to $4_0000, 16 colours, colour 0
    // transparent, its own palette bank 1.
    b.vic.regs[0x6c..0x6f].copy_from_slice(&[0x00, 0x30, 0x80]);
    b.chip[0x3002..0x3004].copy_from_slice(&[0x00, 0x10]);
    b.chip[0x4_0000..0x4_0008].copy_from_slice(&[0x12, 0x03, 0, 0, 0, 0, 0, 0x04]);
    b.chip[0x4_0008] = 0x50; // row 1
    b.vic.regs[0x70] = 0x04;
    b.vic.palette[1][0][0x10..0x16].copy_from_slice(&[0, 1, 2, 3, 4, 5]);
    b.vic.regs[0x02] = 24;
    b.vic.regs[0x03] = 50;
    b.vic.regs[0x6b] = 2;
    b.vic.regs[0x15] = 2;
    let red = |l: &[Rgb8], x: usize| l[x].r >> 4;
    let l = render_line(&m, 88);
    assert_eq!([40, 42, 46, 70].map(|x| red(&l, x)), [1, 2, 3, 4]);
    assert_eq!((l[44], l[72]), (rom_colour(6), rom_colour(6)), "background");
    assert_eq!(red(&render_line(&m, 90), 40), 5);
    // Tiled: again 16 pixels on.
    m.board.vic.regs[0x4d] = 0x20;
    let l = render_line(&m, 88);
    assert_eq!([72, 74, 104].map(|x| red(&l, x)), [1, 2, 1]);
    // Physical pixels and lines: the counters of the whole frame.
    let r = &mut m.board.vic.regs;
    r[0x4d] = 0;
    r[0x54] |= 0x10;
    r[0x76] = 2;
    r[0x02] = 79;
    r[0x03] = 104;
    let l = render_line(&m, 88);
    assert_eq!([40, 41, 43, 55].map(|x| red(&l, x)), [1, 2, 3, 4]);
    assert_eq!(red(&render_line(&m, 89), 40), 5);
    // One row high.
    let r = &mut m.board.vic.regs;
    r[0x55] = 2;
    r[0x56] = 1;
    assert_eq!(render_line(&m, 89)[40], rom_colour(6));
    // 64 pixels wide in one colour.
    let r = &mut m.board.vic.regs;
    r[0x6b] = 0;
    r[0x57] = 2;
    r[0x28] = 0x15;
    m.board.vic.personality = vic::Personality::Mega65;
    m.board.chip[0x4_0007] = 0x01;
    assert_eq!(red(&render_line(&m, 88), 40 + 63), 5);
}

#[test]
fn the_clock_reads_through_the_bus_and_survives_a_reset() {
    let mut config = MachineConfig::default();
    config.options.insert("roms".into(), "stub".into());
    config
        .options
        .insert("rtc".into(), "2026-12-22T10:20:30".into());
    let mut m = Mega65::new(&config).unwrap();
    m.board.write(0x0ffd_7140, 0x55);
    m.reset(ResetKind::Hard);
    assert_eq!(m.board.read(0x0ffd_7114), 0x12);
    assert_eq!(m.board.read(0x0ffd_7112), 0x90);
    assert_eq!(m.board.read(0x0ffd_7140), 0x55);
    let mut dbg = DebugHooks::new();
    for _ in 0..51 {
        m.run_frame(&mut dbg);
    }
    assert_eq!(m.board.read(0x0ffd_7110), 0x31);
    let state = m.save_state();
    let mut n = Mega65::new(&config).unwrap();
    n.load_state(&state).unwrap();
    assert_eq!(n.board.rtc, m.board.rtc);
    config.options.insert("rtc".into(), "2026-13-01".into());
    assert!(Mega65::new(&config).is_err());
}

fn key(m: &mut Mega65, k: u16, down: bool) {
    m.apply_input(TimedInput {
        at: m.now(),
        target: InputTarget::Keyboard,
        event: InputEvent::Key {
            machine_key: mimic_core::input::MachineKey(k),
            down,
        },
    });
}

#[test]
fn the_matrix_reads_through_cia1_and_the_column_8_line() {
    use keyboard::keys;
    let mut m = video();
    key(&mut m, keys::RETURN, true);
    let b = &mut m.board;
    // Column 0 driven low: row 1 (RETURN) reads low.
    b.write(cpu(0xdc02), 0xff);
    b.write(cpu(0xdc00), 0xfe);
    assert_eq!(b.read(cpu(0xdc01)), 0xfd);
    b.write(cpu(0xdc00), 0xfd);
    assert_eq!(b.read(cpu(0xdc01)), 0xff);
    // ALT is column 8, row 2: seen only with $D607 bit 1 driven low.
    key(&mut m, keys::RETURN, false);
    key(&mut m, keys::ALT, true);
    let b = &mut m.board;
    b.write(cpu(0xdc00), 0xff);
    assert_eq!(b.read(cpu(0xdc01)), 0xff);
    b.write(cpu(0xd608), 0x02);
    b.write(cpu(0xd607), 0x00);
    assert_eq!(b.read(cpu(0xdc01)), 0xfb);
    // The matrix registers: $D614 column, $D613 rows.
    b.write(cpu(0xd614), 8);
    assert_eq!(b.read(cpu(0xd613)), 0xfb);
    assert_eq!(b.read(cpu(0xd611)) & 0x10, 0x10, "ALT in the modifiers");
}

#[test]
fn the_typing_queue_gives_ascii_petscii_and_dequeues() {
    use keyboard::keys;
    let mut m = video();
    let a = keys::key(1, 2);
    key(&mut m, a, true);
    key(&mut m, a, false);
    key(&mut m, keys::LSHIFT, true);
    key(&mut m, a, true);
    key(&mut m, a, false);
    key(&mut m, keys::LSHIFT, false);
    let b = &mut m.board;
    assert_eq!(b.read(cpu(0xd610)), b'a');
    assert_eq!(b.read(cpu(0xd619)), 0x41, "PETSCII unshifted letter");
    assert_eq!(b.read(cpu(0xd60a)), 0x80, "queue not empty, no modifiers");
    b.write(cpu(0xd610), 0);
    assert_eq!(b.read(cpu(0xd610)), b'A');
    assert_eq!(b.read(cpu(0xd619)), 0xc1);
    assert_eq!(b.read(cpu(0xd60a)), 0x81, "left SHIFT held");
    b.write(cpu(0xd619), 0);
    assert_eq!(b.read(cpu(0xd610)), 0, "empty");
    // CAPS LOCK capitalises and shows on the C65's port bit 6.
    key(&mut m, keyboard::CAPS_LOCK, true);
    key(&mut m, keyboard::CAPS_LOCK, false);
    key(&mut m, a, true);
    assert_eq!(m.board.read(cpu(0xd610)), b'A');
    assert_eq!(m.board.read(cpu(0x0001)) & 0x40, 0);
}

#[test]
fn separate_cursor_keys_virtual_keys_and_restore() {
    use keyboard::keys;
    let mut m = video();
    key(&mut m, keyboard::CRSR_LEFT, true);
    let b = &mut m.board;
    assert_eq!(b.read(cpu(0xd60f)) & 3, 1);
    // For C64 software: right SHIFT and CRSR right in the matrix.
    b.write(cpu(0xd614), 0);
    assert_eq!(b.read(cpu(0xd613)), !0x04);
    b.write(cpu(0xd614), 6);
    assert_eq!(b.read(cpu(0xd613)), !0x10);
    key(&mut m, keyboard::CRSR_LEFT, false);
    // A virtual key: RUN/STOP (column 7, row 7) held until $7F.
    let b = &mut m.board;
    b.write(cpu(0xd615), keys::RUN_STOP as u8);
    b.write(cpu(0xd614), 7);
    assert_eq!(b.read(cpu(0xd613)), 0x7f);
    b.write(cpu(0xd615), 0x7f);
    assert_eq!(b.read(cpu(0xd613)), 0xff);
    // RESTORE pulls the NMI line.
    key(&mut m, keyboard::RESTORE, true);
    m.board.chip[0x2000..0x2003].copy_from_slice(&[0x4c, 0x00, 0x20]);
    m.cpu.pc = 0x2000;
    frames(&mut m, 1);
    assert_eq!(m.cpu.pc, stub::DONE, "the stub's NMI vector");
}

/// A joystick held in one position (for the port tests).
struct Stick(u32);

impl PortDevice for Stick {
    fn kind(&self) -> mimic_core::port::PortKind {
        mimic_core::port::PortKind::CbmControl
    }
    fn read_lines(&self, _now: Cycle) -> mimic_core::port::PortLines {
        mimic_core::port::PortLines {
            pulled_low: self.0,
            analog: [0, u16::MAX],
        }
    }
    fn write_lines(&mut self, _lines: mimic_core::port::PortLines, _now: Cycle) {}
    fn input(&mut self, _ev: &InputEvent) {}
    fn save_state(&self) -> Vec<u8> {
        Vec::new()
    }
    fn load_state(&mut self, _s: &[u8]) -> Result<(), StateError> {
        Ok(())
    }
}

#[test]
fn joysticks_on_cia1_and_paddles_on_the_sids() {
    let mut m = video();
    // Port 2 holds the default joystick; replaced by one held up with
    // fire (bits 0 and 5 of the lines), seen on CIA 1 port A.
    assert!(m.ports()[1].connected);
    assert!(m.disconnect(PortId(1)).is_some());
    m.connect(PortId(1), Box::new(Stick(0x21))).unwrap();
    let b = &mut m.board;
    b.write(cpu(0xdc02), 0x00);
    assert_eq!(b.read(cpu(0xdc00)) & 0x1f, 0x1e & !0x10);
    // Port 1 on port B.
    m.connect(PortId(0), Box::new(Stick(0x08))).unwrap();
    let b = &mut m.board;
    b.write(cpu(0xdc03), 0x00);
    assert_eq!(b.read(cpu(0xdc01)) & 0x0f, 0x07);
    assert!(
        m.connect(PortId(0), Box::new(Stick(0))).is_err(),
        "occupied"
    );
    // POTX of port 1 when PA6 selects it: the SIDs measure it.
    let b = &mut m.board;
    b.write(cpu(0xdc02), 0xff);
    b.write(cpu(0xdc00), 0x40);
    for _ in 0..1024 {
        b.clock_audio();
    }
    assert_eq!(b.read(cpu(0xd419)), 0);
    assert_eq!(b.read(cpu(0xd41a)), 0xff);
    // $D620-$D623 need no switching.
    b.vic.personality = vic::Personality::Mega65;
    assert_eq!(
        [0, 1, 2, 3].map(|i| b.read(cpu(0xd620 + i))),
        [0, 0xff, 0, 0xff]
    );
}

#[test]
fn four_sids_mix_to_left_and_right() {
    let mut m = video();
    let b = &mut m.board;
    // A sawtooth on the left SID #1 ($D440) only.
    b.write(cpu(0xd440 + 1), 0x40);
    b.write(cpu(0xd440 + 5), 0x00);
    b.write(cpu(0xd440 + 6), 0xf0);
    b.write(cpu(0xd440 + 24), 0x0f);
    b.write(cpu(0xd440 + 4), 0x21);
    b.samples.clear();
    for _ in 0..vic::PAL.slow_hz / 10 {
        b.clock_audio();
    }
    let (mut l, mut r) = (0i64, 0i64);
    for pair in b.samples.chunks(2) {
        l += i64::from(pair[0]).abs();
        r += i64::from(pair[1]).abs();
    }
    // The hypervisor's mixer setting: $BEBE of the own side, $4040 of the
    // other.
    let share = r as f64 / l as f64;
    assert!(
        (share - 0x4040 as f64 / 0xbebe as f64).abs() < 0.01,
        "{share}"
    );
    // $D440 mirrors at $D4C0; $D63C selects the 8580 per SID.
    assert_eq!(b.peek(cpu(0xd4c0 + 1)), b.peek(cpu(0xd440 + 1)));
    b.write(cpu(0xd63c), 0x04);
    assert_eq!(b.sids[2].model(), chips_cbm::sid::SidModel::Mos8580);
    assert_eq!(b.sids[0].model(), chips_cbm::sid::SidModel::Mos6581);
    assert_eq!(m.audio(&mut Vec::new()).channels, 2);
}

/// A machine at 40 MHz with channel `ch` set up: control, loop address and
/// address `$4_0000`, `n` bytes, a sample every 1 MHz cycle or two, volume
/// `$80`, digital audio on.
fn audio_channel(ch: u16, control: u8, data: &[u8]) -> Mega65 {
    let mut m = video();
    m.board.chip[0x4_0000..0x4_0000 + data.len()].copy_from_slice(data);
    let b = &mut m.board;
    b.force_fast = true;
    let r = 0xd720 + 0x10 * ch;
    let end = data.len() as u16;
    for (i, v) in [
        (1, 0),
        (2, 0),
        (3, 4), // the loop address
        (4, 0),
        (5, 0),
        (6, 4), // every 64 clocks
        (7, end as u8),
        (8, (end >> 8) as u8),
        (9, 0x80),
        (10, 0),
        (11, 0),
        (12, 4),
        (0, control),
    ] {
        b.write(cpu(r + i), v);
    }
    b.write(cpu(0xd711), 0x80);
    m
}

/// No 40 MHz any more.
fn slow_cpu(m: &mut Mega65) {
    m.board.force_fast = false;
    m.board.vic.regs[0x54] &= !0x40;
    assert_ne!(m.board.speed(), Speed::Mhz40);
}

/// The digital audio, left and right, after each 1 MHz cycle, without
/// repeats.
fn heard(m: &mut Mega65, cycles: u32) -> Vec<(i16, i16)> {
    let mut v = Vec::new();
    for _ in 0..cycles {
        m.board.clock_audio();
        let [l, r] = m.board.digital_audio();
        v.push((l, r));
    }
    v.dedup();
    v
}

#[test]
fn audio_dma_plays_all_widths_and_stops() {
    // Signed bytes; the last one's end stops the channel.
    let mut m = audio_channel(0, 0x82, &[0x10, 0x7f, 0x80]);
    assert_eq!(m.board.peek(cpu(0xd720)), 0x82);
    assert_eq!(heard(&mut m, 20), [(0, 0), (0x800, 0), (0x3f80, 0), (0, 0)]);
    assert_eq!(
        m.board.peek(cpu(0xd720)),
        0x0e,
        "stopped, a sample is there"
    );
    let at: Vec<u8> = (0xa..0xd).map(|i| m.board.peek(cpu(0xd720 + i))).collect();
    assert_eq!(at, [3, 0, 4]);
    // At the end address it cannot be turned on.
    m.board.write(cpu(0xd720), 0x82);
    assert_eq!(m.board.peek(cpu(0xd720)) & 0x88, 0x08);
    // Bit 5: unsigned bytes. Channel 2 is on the right.
    let mut m = audio_channel(2, 0xe2, &[0x80, 0xc0, 0x00]);
    let v = heard(&mut m, 14);
    assert_eq!(v[..4], [(0, 0), (0, 0x2000), (0, -0x4000), (0, 0)], "loops");
    // 16 bits, low byte first.
    let mut m = audio_channel(1, 0xc3, &[0x34, 0x12, 0xfe, 0xff]);
    assert_eq!(heard(&mut m, 6), [(0, 0), (0x91a, 0), (-1, 0), (0x91a, 0)]);
    // The nybbles.
    for (control, want) in [(0xc0, 0x1000), (0xc1, -0x1000)] {
        let mut m = audio_channel(3, control, &[0xe2, 0xe2]);
        assert_eq!(heard(&mut m, 6), [(0, 0), (0, want)]);
    }
    // The sine wave, at the bus speed the DMA would not get.
    let mut m = audio_channel(0, 0xd2, &[0; 32]);
    slow_cpu(&mut m);
    let v = heard(&mut m, 60);
    assert_eq!(v.iter().map(|p| p.0).max(), Some(0x3fbf));
    assert_eq!(v.iter().map(|p| p.0).min(), Some(-0x4000 + 0xc0));
}

#[test]
fn audio_dma_keeps_its_rate_and_needs_40_mhz() {
    // Frequency $1000: 40.5 MHz / 4096 = 9887 samples a second.
    for t in [vic::PAL, vic::NTSC] {
        let mut m = audio_channel(0, 0xc2, &[1; 100]);
        let b = &mut m.board;
        b.set_audio_timing(&t);
        b.write(cpu(0xd727), 0xff);
        b.write(cpu(0xd728), 0xff);
        for (i, v) in [(4, 0), (5, 0x10), (6, 0)] {
            b.write(cpu(0xd720 + i), v);
        }
        for _ in 0..t.slow_hz {
            b.clock_audio();
        }
        let n = b.audio_dma.channels[0].addr - 0x4_0000;
        assert!((9886..=9889).contains(&n), "{n}");
    }
    // At 1 MHz one sample waits (BLKD).
    let mut m = audio_channel(0, 0xc2, &[0x10, 0x20]);
    slow_cpu(&mut m);
    assert_eq!(heard(&mut m, 50), [(0, 0)]);
    assert_eq!(m.board.peek(cpu(0xd711)), 0xc0);
    m.board.force_fast = true;
    assert_eq!(heard(&mut m, 1), [(0x800, 0)]);
    assert_eq!(m.board.peek(cpu(0xd711)), 0x80);
}

#[test]
fn audio_dma_volumes_overflow_and_mixer() {
    let mut m = audio_channel(0, 0xc2, &[0x40, 0x40]);
    // The other side's volume, and the sides swapped.
    m.board.write(cpu(0xd71c), 0x10);
    assert_eq!(heard(&mut m, 5).last(), Some(&(0x2000, 0x400)));
    m.board.write(cpu(0xd712), 3);
    assert_eq!(m.board.digital_audio(), [0x400, 0x2000]);
    m.board.write(cpu(0xd712), 1);
    // Channel 1 as loud as channel 0: with full volumes $3FC0 twice fits,
    // with bytes of $7F it does not, and saturation gives silence.
    for (byte, sum, mode) in [(0x40, 0x7f80, 1), (0x7f, 0, 0x81)] {
        m.board.chip[0x4_0000..0x4_0002].fill(byte);
        for r in [0xd720, 0xd730] {
            for (i, v) in [(7, 2), (3, 4), (6, 4), (9, 0xff), (12, 4), (0, 0xc2)] {
                m.board.write(cpu(r + i), v);
            }
        }
        heard(&mut m, 5);
        assert_eq!(m.board.digital_audio()[0], sum);
        assert_eq!(m.board.peek(cpu(0xd712)), mode);
    }
    // The registers instead of the channels, through the mixer.
    m.board.write(cpu(0xd711), 0);
    m.board.write(cpu(0xd6f8), 0x00);
    m.board.write(cpu(0xd6f9), 0x40);
    assert_eq!(m.board.digital_audio(), [0x4000, 0]);
    let a = &m.board.audio_dma;
    assert_eq!(a.mix([0, 0], [0x4000, 0]), [0x2fae, 0x100f]);
    // Coefficient $10/$11 of the left output to 0.
    for r in [0x10, 0x11] {
        m.board.write(cpu(0xd6f4), r);
        assert_eq!(m.board.peek(cpu(0xd6f5)), 0xbe);
        m.board.write(cpu(0xd6f5), 0);
    }
    let a = &m.board.audio_dma;
    assert_eq!(a.mix([0, 0], [0x4000, 0]), [0, 0x100f]);
}

#[test]
fn audio_dma_goes_through_a_savestate_and_a_reset() {
    let data: Vec<u8> = (0..200).collect();
    let mut a = audio_channel(0, 0xc2, &data);
    heard(&mut a, 33);
    a.board.write(cpu(0xd72a), 0x77);
    let state = a.save_state();
    let mut b = video();
    b.load_state(&state).unwrap();
    assert_eq!(b.save_state(), state);
    assert_eq!(heard(&mut a, 100), heard(&mut b, 100));
    a.reset(ResetKind::Soft);
    assert_eq!(a.board.peek(0x0ffd_3720) & 0x80, 0);
    assert!(!a.board.audio_dma.active());
}

/// Run `code` at $2000 (MEGA65 I/O open) up to its final `JMP *`.
fn run_program(code: &[u8]) -> Mega65 {
    let mut m = video();
    let mut prog = code.to_vec();
    let end = 0x2000 + prog.len() as u16;
    prog.extend_from_slice(&[0x4c, end as u8, (end >> 8) as u8]);
    m.board.chip[0x2000..0x2000 + prog.len()].copy_from_slice(&prog);
    m.cpu.pc = 0x2000;
    frames(&mut m, 2);
    assert_eq!(m.cpu.pc, end, "the program ran to its end");
    m
}

#[test]
fn hypervisor_traps_getversion_errors_and_the_rom_protection() {
    use cpu_45gs02::flag::C;
    // LDA #$00, STA $D640, CLV: getversion.
    let m = run_program(&[0xa9, 0x00, 0x8d, 0x40, 0xd6, 0xb8]);
    assert_eq!((m.cpu.a, m.cpu.x, m.cpu.y, m.cpu.z), (1, 2, 1, 2));
    assert_ne!(m.cpu.p & C, 0);
    assert_eq!(m.board.traps, 1);
    // An unknown service: C clear, A $FF; geterrorcode returns it.
    let m = run_program(&[
        0xa9, 0x9a, 0x8d, 0x40, 0xd6, 0xb8, 0x85, 0x10, 0xa9, 0x38, 0x8d, 0x40, 0xd6, 0xb8,
    ]);
    assert_eq!(m.board.chip[0x10], 0xff);
    assert_eq!(m.cpu.a, 0xff);
    // rom_writeenable ($D641 A=2), then a flat write to $2E000 sticks.
    let mut m = run_program(&[0xa9, 0x02, 0x8d, 0x41, 0xd6, 0xb8]);
    assert!(!m.board.rom_protect);
    m.board.write(0x2e000, 0x5a);
    assert_eq!(m.board.chip[0x2e000], 0x5a);
    // toggle_rom_writeprotect: protected again, A bit 2.
    let m = run_program(&[
        0xa9, 0x02, 0x8d, 0x41, 0xd6, 0xb8, 0xa9, 0x70, 0x8d, 0x40, 0xd6, 0xb8,
    ]);
    assert!(m.board.rom_protect);
    assert_eq!(m.cpu.a & 0x04, 0x04);
    // In the C64 personality $D640 is no trap.
    let mut m = video();
    m.board.write(cpu(0xd02f), 0x00);
    m.board.write(cpu(0xd640), 0x00);
    assert!(m.board.trap.is_none());
}

#[test]
fn hypervisor_get_and_set_mapping() {
    // MAP with A=$80 X=$8D (lower: offset $D80, block 3), Y=$00 Z=$14
    // (upper: offset $400, block 4), EOM; LDY #$30, LDA #$74, STA $D640.
    let m = run_program(&[
        0xa9, 0x80, 0xa2, 0x8d, 0xa0, 0x00, 0xa3, 0x14, 0x5c, 0xea, 0xa0, 0x30, 0xa9, 0x74, 0x8d,
        0x40, 0xd6, 0xb8,
    ]);
    assert_eq!(
        &m.board.chip[0x3000..0x3006],
        &[0x8d, 0x80, 0x14, 0x00, 0x00, 0x00]
    );
    // set_mapping from $3100: lower half mapped $1000 bytes up for block 1.
    let mut m = video();
    m.board.chip[0x3100..0x3106].copy_from_slice(&[0x20, 0x10, 0x00, 0x00, 0x00, 0x00]);
    let prog = [
        0xa0, 0x31, 0xa9, 0x76, 0x8d, 0x40, 0xd6, 0xb8, 0x4c, 0x08, 0x20,
    ];
    m.board.chip[0x2000..0x2000 + prog.len()].copy_from_slice(&prog);
    m.cpu.pc = 0x2000;
    frames(&mut m, 1);
    assert_eq!(m.cpu.map.lo_mask, 0x2);
    assert_eq!(m.cpu.map.translate(0x2000), 0x3000);
}

#[test]
fn the_math_unit_multiplies_and_divides() {
    let mut m = video();
    let b = &mut m.board;
    for (i, v) in 100_000u32.to_le_bytes().into_iter().enumerate() {
        b.write(cpu(0xd770 + i as u16), v);
    }
    for (i, v) in 7u32.to_le_bytes().into_iter().enumerate() {
        b.write(cpu(0xd774 + i as u16), v);
    }
    let read64 = |b: &mut board::Board, at: u16| {
        u64::from_le_bytes(std::array::from_fn(|i| b.read(cpu(at + i as u16))))
    };
    assert_eq!(read64(b, 0xd778), 700_000);
    let q = read64(b, 0xd768);
    assert_eq!(q >> 32, 14_285, "the whole part");
    // 32.32 fixed point: q × 7 falls just short of 100000.
    assert_eq!(((u128::from(q) * 7) >> 32) as u64, 99_999);
    assert_eq!(b.read(cpu(0xd70f)) & 0xc0, 0, "never busy");
}

#[test]
fn framecount_goes_up_once_a_field() {
    let mut m = video();
    frames(&mut m, 1);
    let start = m.board.peek(cpu(0xd7fa));
    frames(&mut m, 3);
    assert_eq!(m.board.peek(cpu(0xd7fa)), start.wrapping_add(3));
    // Writes do not change it.
    m.board.write(cpu(0xd7fa), 0x80);
    assert_eq!(m.board.peek(cpu(0xd7fa)), start.wrapping_add(3));
    // The savestate keeps it.
    let state = m.save_state();
    frames(&mut m, 2);
    m.load_state(&state).unwrap();
    assert_eq!(m.board.peek(cpu(0xd7fa)), start.wrapping_add(3));
}

/// An image in memory (the frontends' backends live outside the machine).
struct Mem(Vec<u8>);

impl mimic_core::media::MediaBackend for Mem {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }
    fn read(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), mimic_core::media::MediaError> {
        let o = offset as usize;
        buf.copy_from_slice(&self.0[o..o + buf.len()]);
        Ok(())
    }
    fn write(&mut self, offset: u64, data: &[u8]) -> Result<(), mimic_core::media::MediaError> {
        let o = offset as usize;
        self.0[o..o + data.len()].copy_from_slice(data);
        Ok(())
    }
    fn commit(&mut self) -> Result<(), mimic_core::media::MediaError> {
        Ok(())
    }
}

fn insert(m: &mut Mega65, slot: SlotId, name: &str, data: Vec<u8>) {
    use mimic_core::media::{Media, MediaKind};
    m.media_slot(slot)
        .unwrap()
        .insert(Media {
            name: name.into(),
            kind: MediaKind::Disk,
            backend: Box::new(Mem(data)),
        })
        .unwrap();
}

/// A blank D81 named MIMIC.
fn d81() -> Vec<u8> {
    media::d64::D64::blank_d81(b"MIMIC", *b"65").to_bytes()
}

#[test]
fn the_f011_reads_and_writes_d81_sectors() {
    let mut m = video();
    let image = d81();
    insert(&mut m, SLOT_FLOPPY0, "test.d81", image.clone());
    let b = &mut m.board;
    // Motor on, drive 0; the 1581 header (logical 40/0) is physical track
    // 39, side 0, sector 1. Read with the buffer pointers cleared.
    b.write(cpu(0xd080), 0x60);
    assert_eq!(b.read(cpu(0xd083)) & 0x08, 0x08, "disk in");
    b.write(cpu(0xd084), 39);
    b.write(cpu(0xd085), 1);
    b.write(cpu(0xd086), 0);
    b.write(cpu(0xd081), 0x41);
    assert_eq!(b.read(cpu(0xd082)) & 0xf0, 0x60, "not busy, DRQ, EQ, found");
    assert_eq!(b.read(cpu(0xd083)) & 0x80, 0x80, "RDREQ");
    let at = 39 * 2 * 10 * 512;
    let sector: Vec<u8> = (0..512).map(|_| b.read(cpu(0xd087))).collect();
    assert_eq!(&sector[..], &image[at..at + 512]);
    assert_eq!(&sector[4..9], b"MIMIC");
    // The same buffer at $FFD6C00 (BUFSEL 0).
    assert_eq!(b.read(0x0ffd_6c04), b'M');
    // Write: fill the buffer through $D087, write side 1 sector 10 of
    // track 0.
    b.write(cpu(0xd081), 0x01);
    for i in 0..512u16 {
        b.write(cpu(0xd087), i as u8);
    }
    b.write(cpu(0xd084), 0);
    b.write(cpu(0xd085), 10);
    b.write(cpu(0xd086), 1);
    b.write(cpu(0xd081), 0x80);
    assert_eq!(b.read(cpu(0xd083)) & 0x40, 0x40, "WTREQ");
    let slot = m.media_slot(SLOT_FLOPPY0).unwrap();
    assert!(slot.dirty());
    slot.flush().unwrap();
    let mut back = m.media_slot(SLOT_FLOPPY0).unwrap().eject().unwrap();
    let mut data = vec![0; storage::D81_SIZE];
    back.backend.read(0, &mut data).unwrap();
    let at = (10 + 9) * 512;
    assert_eq!(data[at + 3], 3);
    assert_eq!(data[at + 300], 44);
}

#[test]
fn f011_drive_swap_missing_sectors_and_steps() {
    let mut m = video();
    insert(&mut m, SLOT_FLOPPY1, "one.d81", d81());
    let b = &mut m.board;
    // Drive 0 is empty: not found, no disk.
    b.write(cpu(0xd080), 0x20);
    b.write(cpu(0xd085), 1);
    b.write(cpu(0xd081), 0x40);
    assert_eq!(b.read(cpu(0xd082)) & 0x10, 0x10);
    assert_eq!(b.read(cpu(0xd083)) & 0x08, 0);
    // $D689 bit 5 swaps the drives: drive 0 is now the one with a disk.
    b.write(cpu(0xd689), 0x20);
    b.write(cpu(0xd081), 0x40);
    assert_eq!(b.read(cpu(0xd082)) & 0x10, 0);
    // Sector 11 does not exist.
    b.write(cpu(0xd085), 11);
    b.write(cpu(0xd081), 0x40);
    assert_eq!(b.read(cpu(0xd082)) & 0x10, 0x10);
    // Steps: track 0 flag.
    assert_eq!(b.read(cpu(0xd082)) & 1, 1);
    b.write(cpu(0xd081), 0x18);
    assert_eq!(b.read(cpu(0xd082)) & 1, 0);
    b.write(cpu(0xd081), 0x10);
    assert_eq!(b.read(cpu(0xd082)) & 1, 1);
    // A wrong image size is refused.
    use mimic_core::media::{Media, MediaKind};
    assert!(m
        .media_slot(SLOT_FLOPPY0)
        .unwrap()
        .insert(Media {
            name: "x.d81".into(),
            kind: MediaKind::Disk,
            backend: Box::new(Mem(vec![0; 1000])),
        })
        .is_err());
}

#[test]
fn the_sd_card_reads_and_writes_sectors_through_its_buffer() {
    let mut m = video();
    let mut card = vec![0u8; 4 * 512];
    card[2 * 512..3 * 512].fill(0xab);
    insert(&mut m, SLOT_SDCARD, "card.img", card);
    let b = &mut m.board;
    // Sector 2, read; BUFSEL 1 shows the SD buffer, mapped at $DE00.
    b.write(cpu(0xd681), 2);
    b.write(cpu(0xd680), 0x02);
    b.write(cpu(0xd689), 0x80);
    b.write(cpu(0xd680), 0x81);
    assert_eq!(b.read(cpu(0xd680)) & 0x08, 0x08, "mapped");
    assert_eq!(b.read(cpu(0xde00)), 0xab);
    assert_eq!(b.read(0x0ffd_6e10), 0xab);
    // A write without the gate fails; with $57 it goes in.
    b.write(cpu(0xde00), 0x11);
    b.write(cpu(0xd681), 1);
    b.write(cpu(0xd680), 0x03);
    assert_eq!(b.read(cpu(0xd680)) & 0x40, 0x40, "error");
    b.write(cpu(0xd680), 0x57);
    b.write(cpu(0xd680), 0x03);
    assert_eq!(b.read(cpu(0xd680)) & 0x40, 0);
    // Sector 0 needs its own gate ($4D); fill mode writes $D686.
    b.write(cpu(0xd681), 0);
    b.write(cpu(0xd686), 0x5a);
    b.write(cpu(0xd680), 0x83);
    b.write(cpu(0xd680), 0x57);
    b.write(cpu(0xd680), 0x03);
    assert_eq!(b.read(cpu(0xd680)) & 0x40, 0x40, "the MBR gate is another");
    b.write(cpu(0xd680), 0x4d);
    b.write(cpu(0xd680), 0x03);
    b.write(cpu(0xd680), 0x84);
    let mut back = m.media_slot(SLOT_SDCARD).unwrap().eject().unwrap();
    let mut data = vec![0; 4 * 512];
    back.backend.read(0, &mut data).unwrap();
    assert_eq!(data[512], 0x11);
    assert_eq!(data[0], 0x5a);
    assert_eq!(data[511], 0x5a);
}

#[test]
fn savestates_keep_the_floppy_and_leave_the_media_in_place() {
    let mut m = video();
    insert(&mut m, SLOT_FLOPPY0, "test.d81", d81());
    m.board.write(cpu(0xd080), 0x20);
    m.board.write(cpu(0xd084), 39);
    m.board.write(cpu(0xd085), 1);
    m.board.write(cpu(0xd081), 0x41);
    let state = m.save_state();
    m.board.write(cpu(0xd081), 0x01);
    m.load_state(&state).unwrap();
    assert_eq!(m.board.read(cpu(0xd087)), 0x28, "the header's first byte");
    assert!(
        m.media_slot(SLOT_FLOPPY0).unwrap().eject().is_some(),
        "the medium stayed"
    );
}

#[test]
fn gfx_views_show_the_screen_charset_sprites_and_palette() {
    let mut m = video();
    m.board.chip[0x0400] = 1;
    m.board.colour[0] = 1;
    m.board.chip[0x07f8] = 0x30;
    m.board.chip[0x0c00] = 0xff;
    m.board.vic.regs[0x15] = 1;
    m.board.vic.regs[0x27] = 2;
    let views = m.gfx_views();
    assert_eq!(views.len(), 4);
    let opts = mimic_core::GfxOptions::new();
    let before = m.save_state();
    for v in &views {
        let g = m.gfx_view(v.id, &opts).unwrap();
        assert!(g.width > 0 && g.height > 0, "{}", v.id);
    }
    assert_eq!(m.save_state(), before, "views change nothing");
    let screen = m.gfx_view("screen", &opts).unwrap();
    assert_eq!((screen.width, screen.height), (640, 400));
    assert_eq!(
        screen.frame().rgb_at(0, 0),
        Some(rom_colour(1)),
        "the dot of character 1"
    );
    let charset = m.gfx_view("charset", &opts).unwrap();
    assert_eq!(
        charset.raw[8], 0x80,
        "character 1, row 0 from the character ROM"
    );
    let s = m
        .gfx_view("sprites", &mimic_core::GfxOptions::new().with("index", 0))
        .unwrap();
    assert_eq!((s.width, s.height), (24, 21));
    assert_eq!(s.frame().rgb_at(0, 0), Some(rom_colour(2)));
    let p = m.gfx_view("palette", &opts).unwrap();
    assert_eq!(p.param("count"), Some(256));
    let names: Vec<&str> = m.chips().iter().map(|c| c.name).collect();
    for n in [
        "vic",
        "cia1",
        "sid_l1",
        "f011",
        "sdcard",
        "dmagic",
        "math",
        "keyboard",
        "hypervisor",
    ] {
        assert!(names.contains(&n), "{n}");
    }
}

#[test]
fn a_printer_on_the_serial_bus_answers_atn() {
    let mut config = MachineConfig::default();
    config.options.insert("roms".into(), "stub".into());
    config.options.insert("printer".into(), "on".into());
    let mut m = Mega65::new(&config).unwrap();
    m.board.cia2.write(2, 0x3f);
    m.board.cia2.write(0, 0);
    frames(&mut m, 1);
    assert!(!m.board.iec.data);
    // ATN out on CIA 2 PA3: every device on the bus pulls DATA.
    m.board.cia2.write(0, 0x08);
    frames(&mut m, 1);
    assert!(m.board.iec.data, "the printer answers ATN");
    let s = m.save_state();
    m.load_state(&s).unwrap();
    // The job comes out after a pause without data, also in the loop that
    // runs without a debugger.
    let host = mimic_core::host::HostServices::new(
        None,
        Some(Box::new(mimic_core::host::MemFileHost::new())),
    );
    let files = host.files.clone().unwrap();
    m.attach_host(host);
    let _ = mimic_core::host::lock(&files).mkdir("/Printer");
    m.printer.as_mut().unwrap().printer.feed(b'X');
    frames(&mut m, 200);
    assert!(mimic_core::host::lock(&files)
        .stat("/Printer/print-001.prn")
        .is_ok());
    // Without a printer (and without a drive) nobody answers.
    let mut m = stub();
    frames(&mut m, 1);
    m.board.cia2.write(2, 0x3f);
    m.board.cia2.write(0, 0x08);
    frames(&mut m, 1);
    assert!(!m.board.iec.data);
}

/// The machine with `code` as the hypervisor (from `$8000`; its reset trap
/// at `$8100`), power-on done, no instruction run yet.
fn with_hypervisor(code: &[(usize, &[u8])]) -> Mega65 {
    let mut h = vec![0xea; hyppo::SIZE];
    for (at, bytes) in code {
        h[at - 0x8000..at - 0x8000 + bytes.len()].copy_from_slice(bytes);
    }
    let mut config = MachineConfig::default();
    config.options.insert("roms".into(), "stub".into());
    config.options.insert("boot".into(), "hyppo".into());
    assert!(matches!(
        Mega65::new(&config),
        Err(ConfigError::MissingRom(_))
    ));
    config.roms.insert("mega65-hickup".into(), h);
    Mega65::new(&config).unwrap()
}

fn cycles(m: &mut Mega65, n: u32) {
    for _ in 0..n {
        m.step_cycle();
    }
}

const JMP_SELF: [u8; 3] = [0x4c, 0x00, 0x81];
/// STA `$D67F`: back to the program.
const LEAVE: [u8; 3] = [0x8d, 0x7f, 0xd6];

#[test]
fn power_on_enters_the_hypervisor_through_the_reset_trap() {
    let mut m = with_hypervisor(&[(0x8100, &JMP_SELF)]);
    assert!(m.cpu.hyper && m.board.hyper());
    assert_eq!((m.cpu.pc, m.cpu.sp, m.cpu.b), (0x8100, 0xbeff, 0xbf));
    assert_eq!(m.board.speed(), Speed::Mhz40);
    let b = &mut m.board;
    // I/O is the MEGA65's whatever $D02F says, the ROM can be written.
    b.vic.personality = Personality::C64;
    assert_eq!(b.peek(cpu(0xd67f)), b'H');
    b.rom_protect = true;
    b.write(0x2_1234, 0x5a);
    assert_eq!(b.peek(0x2_1234), 0x5a);
    // A write sets "upgraded", kept by a reset, not by power-on.
    assert_eq!(b.peek(cpu(0xd67e)), 0x60);
    b.write(cpu(0xd67e), 0);
    m.reset(ResetKind::Soft);
    assert_eq!(m.board.peek(cpu(0xd67e)), 0xe0);
    assert_eq!(m.cpu.pc, 0x8100);
    m.reset(ResetKind::Hard);
    assert_eq!(m.board.peek(cpu(0xd67e)), 0x60);
}

/// Leave the reset trap for a program at `$2000`.
fn program_under_hypervisor(trap: &[(usize, &[u8])], code: &[u8]) -> Mega65 {
    let mut all = vec![(0x8100, &LEAVE[..])];
    all.extend_from_slice(trap);
    let mut m = with_hypervisor(&all);
    let h = m.board.hyppo.as_mut().unwrap();
    h.regs[0x08..0x0a].copy_from_slice(&[0x00, 0x20]);
    h.regs[0x0a..0x10].fill(0);
    h.regs[0x07] = flag::E | flag::I;
    h.regs[0x05..0x07].copy_from_slice(&[0xff, 0x01]);
    h.regs[0x10..0x13].copy_from_slice(&[0x3f, 0x35, 3]);
    m.board.chip[0x2000..0x2000 + code.len()].copy_from_slice(code);
    while m.cpu.hyper {
        m.step_cycle();
    }
    m
}

#[test]
fn a_trap_saves_the_cpu_and_returns_with_the_registers() {
    // The trap: INC $D641 (the program's X), LDA #$77, return.
    let mut m = program_under_hypervisor(
        &[(0x8004, &[0xee, 0x41, 0xd6, 0xa9, 0x77, 0x8d, 0x7f, 0xd6])],
        // LDA #$11, LDX #$22, LDY #$33, SED, STA $D641, CLV, JMP *
        &[
            0xa9, 0x11, 0xa2, 0x22, 0xa0, 0x33, 0xf8, 0x8d, 0x41, 0xd6, 0xb8, 0x4c, 0x0b, 0x20,
        ],
    );
    while !m.cpu.hyper {
        m.step_cycle();
    }
    let r = m.board.hyppo.as_ref().unwrap().regs;
    assert_eq!(r[..5], [0x11, 0x22, 0x33, 0, 0]);
    assert_eq!((r[0x05], r[0x06], r[0x08], r[0x09]), (0xff, 1, 0x0a, 0x20));
    assert_ne!(r[0x07] & flag::D, 0);
    assert_eq!(m.cpu.p & flag::D, 0);
    assert_eq!(m.cpu.pc, 0x8004);
    // Halfway through, a savestate goes on alike.
    let mut n = with_hypervisor(&[]);
    n.load_state(&m.save_state()).unwrap();
    assert!(n.cpu.hyper);
    for m in [&mut m, &mut n] {
        cycles(m, 200);
        assert!(!m.cpu.hyper);
        assert_eq!((m.cpu.a, m.cpu.x, m.cpu.y), (0x11, 0x23, 0x33));
        assert_ne!(m.cpu.p & flag::D, 0);
        assert_eq!(m.board.port_data, 0x35);
        // The program does not see the hypervisor's memory; peek does.
        assert_eq!(m.board.read(hyppo::BASE + 4), 0);
        assert_eq!(m.board.peek(hyppo::BASE + 4), 0xee);
        m.board.write(hyppo::BASE + 4, 0);
        assert_eq!(m.board.peek(hyppo::BASE + 4), 0xee);
    }
    assert_eq!(m.save_state(), n.save_state());
}

#[test]
fn an_nmi_waits_for_the_hypervisors_return() {
    let mut m = with_hypervisor(&[(0x8100, &JMP_SELF)]);
    m.cpu.set_nmi_pending(true);
    cycles(&mut m, 3000);
    assert!((0x8100..0x8103).contains(&m.cpu.pc));
    assert_eq!(m.board.peek(cpu(0xd67d)) & 0x80, 0x80);
    // Written 0, it is gone.
    m.board.write(cpu(0xd67d), 0x14);
    assert_eq!(m.board.peek(cpu(0xd67d)), 0x14);
    cycles(&mut m, 1);
    assert!(!m.cpu.nmi_pending() && m.board.rom_protect && m.board.force_fast);
}

#[test]
fn restore_is_an_nmi_when_tapped_and_the_freezer_when_held() {
    let jmp: [u8; 3] = [0x4c, 0x00, 0x20];
    for (held, trapped) in [(3, false), (25, true), (200, false)] {
        let mut m = program_under_hypervisor(&[(0x8108, &[0x4c, 0x08, 0x81])], &jmp);
        // The trap for RESTORE stays where it is; an NMI goes to $3000.
        m.board.port_data = 0x34;
        m.board.remap();
        m.board.chip[0xfffa..0xfffc].copy_from_slice(&[0x00, 0x30]);
        m.board.chip[0x3000..0x3003].copy_from_slice(&[0x4c, 0x00, 0x30]);
        key(&mut m, keyboard::RESTORE, true);
        frames(&mut m, held);
        assert!((0x2000..0x2003).contains(&m.cpu.pc), "nothing while down");
        key(&mut m, keyboard::RESTORE, false);
        frames(&mut m, 2);
        assert_eq!(m.cpu.hyper, trapped, "{held} frames");
        let nmi = (0x3000..0x3003).contains(&m.cpu.pc);
        assert_eq!(nmi, held == 3, "{held} frames");
    }
}

#[test]
fn the_f011_reads_and_writes_images_on_the_card() {
    let mut m = with_hypervisor(&[(0x8100, &JMP_SELF)]);
    // A D81 at sector 100; its track 2, side 1, sector 3 is 40 + 12 on.
    let mut card = vec![0; 512 * 2000];
    card[512 * 152..512 * 153].fill(0xa7);
    let slot = m
        .media_slots()
        .into_iter()
        .find(|s| s.name == "SD card")
        .unwrap();
    insert(&mut m, slot.id, "card", card);
    let b = &mut m.board;
    let w = |b: &mut Board, reg: u16, v: u8| b.write(cpu(reg), v);
    assert_eq!(b.peek(cpu(0xd6a1)), 4, "drive 0 on the card");
    w(b, 0xd68c, 100);
    w(b, 0xd68b, 0x03);
    // Motor, side 1; track 2, sector 3; read.
    w(b, 0xd080, 0x68);
    w(b, 0xd084, 2);
    w(b, 0xd085, 3);
    w(b, 0xd086, 1);
    w(b, 0xd081, 0x40);
    assert_eq!(b.peek(0x0ffd_6c00), 0xa7);
    assert_eq!(b.peek(cpu(0xd082)) & 0x10, 0, "found");
    assert_eq!(b.peek(cpu(0xd083)) & 0x08, 0x08, "a disk");
    // Write protected until bit 2.
    b.write(0x0ffd_6c01, 0x55);
    w(b, 0xd081, 0x84);
    assert_eq!(b.peek(cpu(0xd082)) & 0x10, 0x10);
    w(b, 0xd68b, 0x07);
    w(b, 0xd081, 0x84);
    assert_eq!(b.peek(cpu(0xd082)) & 0x10, 0);
    b.write(0x0ffd_6c01, 0);
    w(b, 0xd081, 0x40);
    assert_eq!(b.peek(0x0ffd_6c01), 0x55);
    // The rest of the buffer memory is the hypervisor's own.
    b.write(0x0ffd_6123, 0x99);
    assert_eq!(b.peek(0x0ffd_6123), 0x99);
}
