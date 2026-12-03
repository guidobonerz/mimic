use super::*;
use crate::flag::{C, I, O, S, Z};
use mimic_core::Flow;

/// 64 KB of RAM and 256 ports that record the cycles and accesses.
struct Ram {
    m: Vec<u8>,
    ports: [u8; 256],
    /// The lengths of the cycles.
    cycles: Vec<u32>,
    /// 'r', 'w', 'i' (port in), 'o' (port out) and the address.
    accesses: Vec<(char, u16)>,
    irq: bool,
    vector: u16,
}

impl Ram {
    fn with(code: &[u8]) -> Self {
        let mut m = vec![0; 0x10000];
        m[..code.len()].copy_from_slice(code);
        Self {
            m,
            ports: [0; 256],
            cycles: Vec::new(),
            accesses: Vec::new(),
            irq: false,
            vector: 0,
        }
    }
}

impl F8Bus for Ram {
    fn cycle(&mut self, clocks: u32) {
        self.cycles.push(clocks);
    }
    fn read(&mut self, addr: u16) -> u8 {
        self.accesses.push(('r', addr));
        self.m[usize::from(addr)]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.accesses.push(('w', addr));
        self.m[usize::from(addr)] = v;
    }
    fn port_in(&mut self, port: u8) -> u8 {
        self.accesses.push(('i', u16::from(port)));
        self.ports[usize::from(port)]
    }
    fn port_out(&mut self, port: u8, v: u8) {
        self.accesses.push(('o', u16::from(port)));
        self.ports[usize::from(port)] = v;
    }
    fn irq(&self) -> bool {
        self.irq
    }
    fn irq_vector(&mut self) -> u16 {
        self.irq = false;
        self.vector
    }
}

impl Bus for Ram {
    fn read(&mut self, addr: u32, _s: Size) -> u32 {
        u32::from(self.m[addr as usize & 0xffff])
    }
    fn peek(&self, addr: u32, _s: Size) -> u32 {
        u32::from(self.m[addr as usize & 0xffff])
    }
    fn write(&mut self, addr: u32, _s: Size, v: u32) {
        self.m[addr as usize & 0xffff] = v as u8;
    }
    fn addr_bits(&self) -> u8 {
        16
    }
}

fn run(code: &[u8], steps: usize) -> (F8, Ram) {
    let mut ram = Ram::with(code);
    let mut cpu = F8::new();
    for _ in 0..steps {
        cpu.step(&mut ram);
    }
    (cpu, ram)
}

/// Clock periods per opcode in half short cycles (2 = one short cycle of
/// four clocks, 3 = a long one), branches not taken (BF 0 always is).
#[rustfmt::skip]
const HALVES: [u8; 256] = [
    2,2,2,2,2,2,2,2, 8,8,2,2,8,8,8,8,
    8,8,2,2,2,2,5,5, 2,2,4,4,4,4,2,2,
    5,5,5,5,5,5,8,8, 13,11,12,2,4,2,2,2,
    3,3,3,3,3,3,3,3, 3,3,3,3,3,3,3,2,
    2,2,2,2,2,2,2,2, 2,2,2,2,2,2,2,2,
    2,2,2,2,2,2,2,2, 2,2,2,2,2,2,2,2,
    2,2,2,2,2,2,2,2, 2,2,2,2,2,2,2,2,
    2,2,2,2,2,2,2,2, 2,2,2,2,2,2,2,2,
    6,6,6,6,6,6,6,6, 5,5,5,5,5,5,5,4,
    7,6,6,6,6,6,6,6, 6,6,6,6,6,6,6,6,
    4,4,2,2,8,8,8,8, 8,8,8,8,8,8,8,8,
    4,4,2,2,8,8,8,8, 8,8,8,8,8,8,8,8,
    2,2,2,2,2,2,2,2, 2,2,2,2,2,2,2,2,
    4,4,4,4,4,4,4,4, 4,4,4,4,4,4,4,2,
    2,2,2,2,2,2,2,2, 2,2,2,2,2,2,2,2,
    2,2,2,2,2,2,2,2, 2,2,2,2,2,2,2,2,
];

#[test]
fn every_opcode_takes_its_cycles() {
    for op in 0..=255u8 {
        let mut ram = Ram::with(&[op, 0x10, 0x20]);
        let mut cpu = F8::new();
        // No branch is taken: BT finds no flag, BF finds them all, BR7
        // finds the digit at 7.
        cpu.w = if op & 0xf0 == 0x90 { S | C | Z | O } else { 0 };
        cpu.isar = 0x07;
        let clocks = cpu.step(&mut ram);
        assert_eq!(
            clocks,
            2 * u32::from(HALVES[usize::from(op)]),
            "opcode ${op:02X}"
        );
        assert_eq!(
            ram.cycles.iter().sum::<u32>(),
            clocks,
            "opcode ${op:02X}: on the bus"
        );
    }
}

#[test]
fn branches_taken_are_half_a_cycle_longer() {
    for (op, w, isar) in [(0x84u8, Z, 0), (0x98, 0, 0), (0x94, 0, 0), (0x8f, 0, 3)] {
        let mut ram = Ram::with(&[op, 0x10]);
        let mut cpu = F8::new();
        cpu.w = w;
        cpu.isar = isar;
        let clocks = cpu.step(&mut ram);
        assert_eq!(clocks, 2 * u32::from(HALVES[usize::from(op)]) + 2);
        // The displacement counts from its own address.
        assert_eq!(cpu.pc0, 0x0011, "opcode ${op:02X}");
    }
    // Backwards, and not taken.
    let (cpu, _) = run(&[0x2b, 0x2b, 0x90, 0xfe], 3);
    assert_eq!(cpu.pc0, 0x0001);
    let (cpu, _) = run(&[0x70, 0x94, 0x10], 2);
    assert_eq!(cpu.pc0, 0x0012, "CLR sets no flags: BNZ branches");
    let (cpu, _) = run(&[0x20, 0xff, 0x1f, 0x94, 0x10], 3);
    assert_eq!((cpu.a, cpu.pc0), (0, 0x0005), "INC to 0: BNZ falls through");
}

#[test]
fn adds_set_all_four_flags() {
    // LI $7F; INC: overflow into the sign.
    let (cpu, _) = run(&[0x20, 0x7f, 0x1f], 2);
    assert_eq!((cpu.a, cpu.w), (0x80, O));
    // LI $FF; AI 1: carry and zero, positive.
    let (cpu, _) = run(&[0x20, 0xff, 0x24, 0x01], 2);
    assert_eq!((cpu.a, cpu.w), (0x00, C | Z | S));
    // LI $80; AI $80: carry, overflow, zero.
    let (cpu, _) = run(&[0x20, 0x80, 0x24, 0x80], 2);
    assert_eq!((cpu.a, cpu.w), (0x00, C | Z | S | O));
    // LNK adds the carry.
    let (cpu, _) = run(&[0x20, 0xff, 0x24, 0x02, 0x19], 3);
    assert_eq!((cpu.a, cpu.w), (0x02, S));
    // AS 3 with the scratchpad.
    let mut ram = Ram::with(&[0xc3]);
    let mut cpu = F8::new();
    cpu.a = 0x12;
    cpu.r[3] = 0x34;
    cpu.step(&mut ram);
    assert_eq!((cpu.a, cpu.w), (0x46, S));
}

#[test]
fn compares_subtract_a_from_the_operand() {
    // CI: operand − A; A stays.
    for (a, operand, w) in [
        (0x10u8, 0x10u8, C | Z | S),
        (0x10, 0x20, C | S),
        (0x20, 0x10, 0),
        (0x01, 0x80, C | S | O),
    ] {
        let (cpu, _) = run(&[0x20, a, 0x25, operand], 2);
        assert_eq!((cpu.a, cpu.w), (a, w), "CI ${operand:02X} with A=${a:02X}");
    }
    // CM does the same with memory and steps DC0.
    let (cpu, _) = run(&[0x2a, 0x00, 0x10, 0x20, 0x00, 0x8d], 3);
    assert_eq!((cpu.w, cpu.dc0), (C | Z | S, 0x0011));
}

#[test]
fn logic_and_shifts_clear_carry_and_overflow() {
    let (cpu, _) = run(&[0x20, 0xf0, 0x21, 0x0f], 2);
    assert_eq!((cpu.a, cpu.w), (0x00, Z | S), "NI");
    let (cpu, _) = run(&[0x20, 0xf0, 0x22, 0x0f], 2);
    assert_eq!((cpu.a, cpu.w), (0xff, 0), "OI");
    let (cpu, _) = run(&[0x20, 0xf0, 0x23, 0xff], 2);
    assert_eq!((cpu.a, cpu.w), (0x0f, S), "XI");
    let (cpu, _) = run(&[0x20, 0x0f, 0x18], 2);
    assert_eq!((cpu.a, cpu.w), (0xf0, 0), "COM");
    let (cpu, _) = run(&[0x20, 0x81, 0x12], 2);
    assert_eq!((cpu.a, cpu.w), (0x40, S), "SR 1");
    let (cpu, _) = run(&[0x20, 0x81, 0x13], 2);
    assert_eq!((cpu.a, cpu.w), (0x02, S), "SL 1");
    let (cpu, _) = run(&[0x20, 0x8f, 0x14], 2);
    assert_eq!((cpu.a, cpu.w), (0x08, S), "SR 4");
    let (cpu, _) = run(&[0x20, 0x18, 0x15], 2);
    assert_eq!((cpu.a, cpu.w), (0x80, 0), "SL 4");
    // The carry of an add before is gone after a logic operation.
    let (cpu, _) = run(&[0x20, 0xff, 0x24, 0x02, 0x21, 0xff], 3);
    assert_eq!(cpu.w, S);
}

#[test]
fn decimal_add_corrects_the_digits_without_a_carry() {
    // 25 + 38 = 63: LI $25; AI $66; ASD 0 with r0 = $38.
    let add = |a: u8, b: u8| {
        let mut ram = Ram::with(&[0x20, a, 0x24, 0x66, 0xd0]);
        let mut cpu = F8::new();
        cpu.r[0] = b;
        for _ in 0..3 {
            cpu.step(&mut ram);
        }
        (cpu.a, cpu.w & C != 0)
    };
    assert_eq!(add(0x25, 0x38), (0x63, false));
    assert_eq!(add(0x99, 0x01), (0x00, true));
    assert_eq!(add(0x45, 0x55), (0x00, true));
    assert_eq!(add(0x12, 0x34), (0x46, false));
    assert_eq!(add(0x08, 0x09), (0x17, false));
    // Every pair of two-digit numbers.
    for x in 0..100u8 {
        for y in 0..100u8 {
            let bcd = |n: u8| ((n / 10) << 4) | (n % 10);
            let (sum, carry) = add(bcd(x), bcd(y));
            assert_eq!(sum, bcd((x + y) % 100), "{x} + {y}");
            assert_eq!(carry, x + y > 99, "{x} + {y}: carry");
        }
    }
    // AMD takes the operand from memory.
    let (cpu, _) = run(&[0x2a, 0x00, 0x10, 0x20, 0x19, 0x24, 0x66, 0x89], 4);
    assert_eq!(cpu.a, 0x19, "19 + 00");
}

#[test]
fn isar_addresses_the_scratchpad_and_counts_in_its_low_digit() {
    // LISU 3; LISL 6; LIS 5; LR I,A; LR I,A; LR I,A: the digit wraps.
    let (cpu, _) = run(&[0x63, 0x6e, 0x75, 0x5d, 0x5d, 0x5d], 6);
    assert_eq!(cpu.isar, 0o31);
    assert_eq!((cpu.r[0o36], cpu.r[0o37], cpu.r[0o30]), (5, 5, 5));
    // LR D,A counts down and wraps too.
    let (cpu, _) = run(&[0x62, 0x69, 0x73, 0x5e, 0x5e, 0x5e], 6);
    assert_eq!(cpu.isar, 0o26);
    assert_eq!((cpu.r[0o21], cpu.r[0o20], cpu.r[0o27]), (3, 3, 3));
    // LR A,IS and LR IS,A (six bits).
    let (cpu, _) = run(&[0x20, 0xff, 0x0b, 0x70, 0x0a], 4);
    assert_eq!((cpu.isar, cpu.a), (0x3f, 0x3f));
    // DS S counts a register down with flags; LR A,S reads it.
    let (cpu, _) = run(&[0x71, 0x5c, 0x3c, 0x4c], 4);
    assert_eq!((cpu.a, cpu.w), (0, C | Z | S));
    // BR7 loops over a block: seven branches, then it falls through.
    let mut ram = Ram::with(&[0x67, 0x68, 0x7a, 0x5d, 0x8f, 0xfe, 0x2b]);
    let mut cpu = F8::new();
    while cpu.pc0 != 6 {
        cpu.step(&mut ram);
    }
    assert_eq!(&cpu.r[0o70..0o77], &[10; 7]);
    assert_eq!((cpu.r[0o77], cpu.isar), (0, 0o77), "the last one is left");
}

#[test]
fn address_registers_move_through_the_scratchpad() {
    // DCI $1234; LR Q,DC; LR H,DC; XDC; LR DC,Q.
    let (cpu, _) = run(&[0x2a, 0x12, 0x34, 0x0e, 0x11, 0x2c, 0x0f], 5);
    assert_eq!(cpu.pair(reg::QU), 0x1234);
    assert_eq!(cpu.pair(reg::HU), 0x1234);
    assert_eq!((cpu.dc0, cpu.dc1), (0x1234, 0x1234));
    // PI $0010 … there: LR K,P; POP.
    let mut code = vec![0x28, 0x00, 0x10, 0x2b];
    code.resize(0x10, 0x2b);
    code.extend([0x08, 0x1c]);
    let (cpu, _) = run(&code, 3);
    assert_eq!(cpu.pair(reg::KU), 0x0003);
    assert_eq!((cpu.pc0, cpu.pc1), (0x0003, 0x0003));
    assert_eq!(cpu.a, 0x00, "PI leaves the upper address byte in A");
    // JMP leaves it there too.
    let (cpu, _) = run(&[0x29, 0x12, 0x34], 1);
    assert_eq!((cpu.pc0, cpu.a), (0x1234, 0x12));
    // PK: call the address in K; LR P0,Q: jump to Q; LR P,K.
    let mut ram = Ram::with(&[0x0c, 0x0d, 0x09]);
    let mut cpu = F8::new();
    cpu.set_pair(reg::KU, 0x0001);
    cpu.set_pair(reg::QU, 0x0002);
    cpu.step(&mut ram);
    assert_eq!((cpu.pc0, cpu.pc1), (0x0001, 0x0001));
    cpu.step(&mut ram);
    assert_eq!(cpu.pc0, 0x0002);
    cpu.set_pair(reg::KU, 0xbeef);
    cpu.step(&mut ram);
    assert_eq!(cpu.pc1, 0xbeef);
    // ADC adds A as a signed number.
    let (cpu, _) = run(&[0x2a, 0x10, 0x00, 0x20, 0xfe, 0x8e], 3);
    assert_eq!((cpu.dc0, cpu.w), (0x0ffe, 0));
}

#[test]
fn memory_goes_through_dc0() {
    // DCI $0100; LI $5A; ST; ST; DCI $0100; LM; AM.
    let (cpu, ram) = run(
        &[
            0x2a, 0x01, 0x00, 0x20, 0x5a, 0x17, 0x17, 0x2a, 0x01, 0x00, 0x70, 0x16, 0x88,
        ],
        8,
    );
    assert_eq!(&ram.m[0x100..0x102], &[0x5a, 0x5a]);
    assert_eq!((cpu.a, cpu.dc0), (0xb4, 0x0102));
    assert_eq!(cpu.w, O, "$5A + $5A overflows");
}

#[test]
fn ports_read_and_write_with_flags_from_the_input() {
    let mut ram = Ram::with(&[0xa5, 0xb1, 0x26, 0x30, 0x70, 0x27, 0x31, 0xa0]);
    ram.ports[5] = 0x80;
    ram.ports[0x30] = 0x00;
    let mut cpu = F8::new();
    cpu.step(&mut ram);
    assert_eq!((cpu.a, cpu.w), (0x80, 0), "INS 5");
    cpu.step(&mut ram);
    assert_eq!(ram.ports[1], 0x80, "OUTS 1");
    cpu.step(&mut ram);
    assert_eq!((cpu.a, cpu.w), (0x00, Z | S), "IN $30");
    cpu.step(&mut ram);
    cpu.step(&mut ram);
    assert_eq!(ram.ports[0x31], 0x00, "OUT $31");
    assert_eq!(
        ram.accesses
            .iter()
            .filter(|a| a.0 == 'i' || a.0 == 'o')
            .copied()
            .collect::<Vec<_>>(),
        [('i', 5), ('o', 1), ('i', 0x30), ('o', 0x31)]
    );
}

#[test]
fn status_moves_through_j() {
    // LI $FF; AI 1 (C, Z, S); LR J,W; CLR; AI 1 … LR W,J.
    let (cpu, _) = run(&[0x20, 0xff, 0x24, 0x01, 0x1e, 0x70, 0x24, 0x01, 0x1d], 6);
    assert_eq!(cpu.r[reg::J], C | Z | S);
    assert_eq!(cpu.w, C | Z | S);
    // Only five bits of J reach W.
    let mut ram = Ram::with(&[0x1d]);
    let mut cpu = F8::new();
    cpu.r[reg::J] = 0xff;
    cpu.step(&mut ram);
    assert_eq!(cpu.w, 0x1f);
}

#[test]
fn interrupts_wait_for_icb_and_for_privileged_instructions() {
    // EI; NOP; NOP …; at $0100: DI.
    let mut code = vec![0x2b, 0x1b, 0x2b, 0x2b];
    code.resize(0x100, 0x2b);
    code.push(0x1a);
    let mut ram = Ram::with(&code);
    ram.irq = true;
    ram.vector = 0x0100;
    let mut cpu = F8::new();
    cpu.step(&mut ram);
    assert_eq!(cpu.pc0, 1, "ICB clear: no interrupt");
    cpu.step(&mut ram);
    assert_eq!(cpu.w & I, I);
    cpu.step(&mut ram);
    assert_eq!(cpu.pc0, 3, "the instruction after EI still runs");
    let clocks = cpu.step(&mut ram);
    assert_eq!((cpu.pc0, cpu.pc1), (0x0100, 0x0003));
    assert_eq!((clocks, cpu.w & I), (3 * LONG, 0));
    assert!(!ram.irq, "the vector's read acknowledges");
    cpu.step(&mut ram);
    assert_eq!(cpu.pc0, 0x0101);
}

#[test]
fn reset_keeps_the_old_pc_in_pc1() {
    let (mut cpu, _) = run(&[0x1b, 0x2b, 0x2b], 3);
    cpu.reset();
    assert_eq!((cpu.pc0, cpu.pc1, cpu.w & I), (0, 3, 0));
}

#[test]
fn tick_counts_the_clocks_of_an_instruction() {
    let mut ram = Ram::with(&[0x20, 0x12, 0x2b]);
    let mut cpu = F8::new();
    let mut clocks = 0;
    loop {
        clocks += 1;
        if let CycleResult::InstrDone { next_pc } = Cpu::tick(&mut cpu, &mut ram) {
            assert_eq!(next_pc, 2);
            break;
        }
    }
    assert_eq!((clocks, cpu.a), (SHORT + LONG, 0x12));
}

#[test]
fn savestate_round_trip() {
    let (mut cpu, _) = run(&[0x63, 0x6e, 0x75, 0x5d, 0x2a, 0x12, 0x34, 0x1b], 6);
    // Not part of the state: the count of the instruction running.
    cpu.clocks = 0;
    let mut w = StateWriter::new();
    cpu.save(&mut w);
    let data = w.into_bytes();
    let mut other = F8::new();
    other.load(&mut StateReader::new(&data)).unwrap();
    assert_eq!(other, cpu);
    assert!(other.load(&mut StateReader::new(&data[..10])).is_err());
}

#[test]
fn disassembly() {
    let ram = Ram::with(&[
        0x28, 0x01, 0x07, 0x94, 0xfe, 0x5d, 0x3a, 0x20, 0x55, 0xb5, 0x1c, 0x67, 0x8f, 0x02, 0x2f,
    ]);
    let cpu = F8::new();
    let mut at = 0;
    let mut text = Vec::new();
    let mut flows = Vec::new();
    while at < 15 {
        let i = cpu.disassemble(&ram, at);
        text.push(i.to_string());
        flows.push((i.flow, i.target));
        at += i.bytes.len() as u32;
    }
    assert_eq!(
        text,
        [
            "PI $0107",
            "BNZ $0002",
            "LR I,A",
            "DS HU",
            "LI $55",
            "OUTS 5",
            "POP",
            "LISU 7",
            "BR7 $000F",
            "??? $2F"
        ]
    );
    assert_eq!(flows[0], (Flow::Call, Some(0x0107)));
    assert_eq!(flows[1], (Flow::Branch, Some(0x0002)));
    assert_eq!(flows[6], (Flow::Return, None));
}
