//! Fairchild F8: the 3850 CPU together with the address registers that the
//! real chip set keeps in its memory chips (3851 PSU, 3853 SMI …).
//!
//! The 3850 itself holds the accumulator A, the status register W, the
//! 6-bit ISAR and 64 bytes of scratchpad RAM, and no address register at
//! all: the program counter PC0, the stack register PC1 and the data
//! counters DC0 and DC1 live in every memory chip, kept in step by the five
//! ROMC lines. For an emulator they are one set, kept here.
//!
//! **Registers.** A; W (bit 0 SIGN, set when bit 7 of a result is 0; bit 1
//! CARRY; bit 2 ZERO; bit 3 OVERFLOW; bit 4 ICB, the interrupt enable);
//! ISAR (two octal digits: the upper selects one of eight blocks of the
//! scratchpad, the lower a byte in it); scratchpad 0–63, of which 9 is J,
//! 10/11 H (HU, HL), 12/13 K (KU, KL) and 14/15 Q (QU, QL); PC0, PC1, DC0,
//! DC1 (16 bits each).
//!
//! **Scratchpad operands.** The low four bits of many opcodes name a
//! register: 0–11 directly, 12 the byte ISAR points at (`S`), 13 the same
//! and then the lower octal digit of ISAR counts up (`I`), 14 the same and
//! it counts down (`D`); the digit wraps in itself. 15 is no operand.
//!
//! **Timing.** The processor works in cycles of two lengths: short (four
//! periods of the clock Φ) and long (six). [`F8::step`] runs one
//! instruction and reports every cycle to the [`F8Bus`] before the access
//! that belongs to it, so a machine advances its other chips by that many
//! clocks. Lengths in short cycles (a long one is 1.5): see [`exec`].
//!
//! **Interrupts.** With ICB set and the request line active the processor
//! takes the interrupt before the next instruction, unless the instruction
//! before was one of the privileged ones (PK, PI, POP, JMP, LR W,J, EI,
//! OUT, OUTS of ports 4 to 15): PC1 takes PC0, PC0 the vector the interrupting chip gives,
//! ICB is cleared; three long cycles.
//!
//! **Decimal add (ASD, AMD).** The program first adds `$66` to one operand
//! in binary; the instruction then adds the other in binary, sets the
//! flags from that sum, and corrects each digit that produced no carry by
//! adding ten to it (`$A`), without a carry from the low digit into the
//! high one.
//!
//! Sources: Fairchild, *F8 Guide to Programming* (1977: the instruction
//! set, the flags of each instruction, cycle counts, ROMC states,
//! interrupts, the decimal add); Fairchild, *F3850 CPU* data sheet (table
//! 3: the cycles of every instruction; the interrupt sequence; the
//! privileged instructions); the VES wiki's opcode page
//! (<https://channelf.se/veswiki/index.php?title=Opcode>). The
//! implementation is this project's own.

#![forbid(unsafe_code)]

mod disasm;
pub mod exec;
#[cfg(test)]
mod tests;

use mimic_core::{
    Bus, Cpu, CycleResult, Instr, Register, RegisterSet, Savestate, Size, StateError, StateReader,
    StateWriter,
};

/// The bits of W.
pub mod flag {
    /// Bit 7 of the result is 0 (the number is not negative).
    pub const S: u8 = 0x01;
    pub const C: u8 = 0x02;
    pub const Z: u8 = 0x04;
    pub const O: u8 = 0x08;
    /// ICB: interrupts are enabled.
    pub const I: u8 = 0x10;
}

/// Scratchpad registers with a name.
pub mod reg {
    pub const J: usize = 9;
    pub const HU: usize = 10;
    pub const HL: usize = 11;
    pub const KU: usize = 12;
    pub const KL: usize = 13;
    pub const QU: usize = 14;
    pub const QL: usize = 15;
}

/// Clock periods of a short and of a long cycle.
pub const SHORT: u32 = 4;
pub const LONG: u32 = 6;

/// On a plain [`Bus`] ([`Cpu::tick`]) I/O port `n` is at `IO_BASE + n`.
pub const IO_BASE: u32 = 0x1_0000;

/// The processor's bus.
pub trait F8Bus {
    /// A cycle of `clocks` periods of Φ passes (4 or 6; 2 for the half
    /// cycle DS adds). Called before the access the cycle makes.
    fn cycle(&mut self, clocks: u32);
    fn read(&mut self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, v: u8);
    /// What a read of I/O port `port` gives (the machine keeps the
    /// latches, also those of ports 0 and 1 inside the 3850).
    fn port_in(&mut self, port: u8) -> u8;
    fn port_out(&mut self, port: u8, v: u8);
    /// The interrupt request line is active.
    fn irq(&self) -> bool {
        false
    }
    /// The interrupt is taken: the vector of the chip that asked, which
    /// drops its request.
    fn irq_vector(&mut self) -> u16 {
        0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct F8 {
    pub a: u8,
    /// The status register, five bits.
    pub w: u8,
    /// The indirect scratchpad address register, six bits.
    pub isar: u8,
    /// The scratchpad.
    pub r: [u8; 64],
    pub pc0: u16,
    pub pc1: u16,
    pub dc0: u16,
    pub dc1: u16,
    /// The instruction before was privileged: no interrupt now.
    pub(crate) privileged: bool,
    /// Clock periods of the instruction running.
    pub(crate) clocks: u32,
    /// [`Cpu::tick`]: clocks left of the instruction it ran.
    left: u32,
}

impl Default for F8 {
    fn default() -> Self {
        Self::new()
    }
}

impl F8 {
    /// The processor after power-on and reset. What the real chip holds in
    /// A, W, ISAR and the scratchpad then is not defined; here it is 0.
    pub fn new() -> Self {
        Self {
            a: 0,
            w: 0,
            isar: 0,
            r: [0; 64],
            pc0: 0,
            pc1: 0,
            dc0: 0,
            dc1: 0,
            privileged: false,
            clocks: 0,
            left: 0,
        }
    }

    /// The reset line: PC1 takes PC0, PC0 becomes 0, ICB is cleared;
    /// everything else stays.
    pub fn reset(&mut self) {
        self.pc1 = self.pc0;
        self.pc0 = 0;
        self.w &= !flag::I;
        self.privileged = false;
        self.left = 0;
    }

    /// A pair of scratchpad registers as a word (H: 10, K: 12, Q: 14).
    pub fn pair(&self, upper: usize) -> u16 {
        u16::from_be_bytes([self.r[upper], self.r[upper + 1]])
    }

    pub fn set_pair(&mut self, upper: usize, v: u16) {
        [self.r[upper], self.r[upper + 1]] = v.to_be_bytes();
    }

    /// One instruction, or the taking of an interrupt; returns its clock
    /// periods.
    pub fn step<B: F8Bus>(&mut self, bus: &mut B) -> u32 {
        self.clocks = 0;
        let privileged = std::mem::take(&mut self.privileged);
        if self.w & flag::I != 0 && !privileged && bus.irq() {
            self.cycle(bus, LONG);
            self.cycle(bus, LONG);
            let vector = bus.irq_vector();
            self.cycle(bus, LONG);
            self.pc1 = self.pc0;
            self.pc0 = vector;
            self.w &= !flag::I;
            return self.clocks;
        }
        let op = self.fetch(bus, SHORT);
        self.execute(bus, op);
        self.clocks
    }

    pub(crate) fn cycle<B: F8Bus>(&mut self, bus: &mut B, clocks: u32) {
        self.clocks += clocks;
        bus.cycle(clocks);
    }

    /// A cycle that reads the byte at PC0 and steps over it.
    pub(crate) fn fetch<B: F8Bus>(&mut self, bus: &mut B, clocks: u32) -> u8 {
        self.cycle(bus, clocks);
        let v = bus.read(self.pc0);
        self.pc0 = self.pc0.wrapping_add(1);
        v
    }
}

/// [`F8Bus`] over a plain [`Bus`], for [`Cpu::tick`]: no interrupts.
struct PlainBus<'a>(&'a mut dyn Bus);

impl F8Bus for PlainBus<'_> {
    fn cycle(&mut self, _clocks: u32) {}
    fn read(&mut self, addr: u16) -> u8 {
        self.0.read(u32::from(addr), Size::Byte) as u8
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.0.write(u32::from(addr), Size::Byte, u32::from(v));
    }
    fn port_in(&mut self, port: u8) -> u8 {
        self.0.read(IO_BASE + u32::from(port), Size::Byte) as u8
    }
    fn port_out(&mut self, port: u8, v: u8) {
        self.0
            .write(IO_BASE + u32::from(port), Size::Byte, u32::from(v));
    }
}

impl Cpu for F8 {
    /// The whole instruction runs on its first clock; the others only
    /// count. A machine uses [`F8::step`] with its own [`F8Bus`].
    fn tick(&mut self, bus: &mut dyn Bus) -> CycleResult {
        if self.left == 0 {
            self.left = self.step(&mut PlainBus(bus));
        }
        self.left -= 1;
        if self.left == 0 {
            CycleResult::InstrDone {
                next_pc: u32::from(self.pc0),
            }
        } else {
            CycleResult::Busy
        }
    }

    fn regs(&self) -> RegisterSet {
        let r = |name, value: u32, bits| Register { name, value, bits };
        RegisterSet(vec![
            r("PC0", u32::from(self.pc0), 16),
            r("PC1", u32::from(self.pc1), 16),
            r("DC0", u32::from(self.dc0), 16),
            r("DC1", u32::from(self.dc1), 16),
            r("A", u32::from(self.a), 8),
            r("W", u32::from(self.w), 5),
            r("IS", u32::from(self.isar), 6),
            r("J", u32::from(self.r[reg::J]), 8),
            r("H", u32::from(self.pair(reg::HU)), 16),
            r("K", u32::from(self.pair(reg::KU)), 16),
            r("Q", u32::from(self.pair(reg::QU)), 16),
        ])
    }

    fn set_reg(&mut self, name: &str, v: u32) {
        match name.to_ascii_uppercase().as_str() {
            "PC0" | "PC" => self.pc0 = v as u16,
            "PC1" => self.pc1 = v as u16,
            "DC0" | "DC" => self.dc0 = v as u16,
            "DC1" => self.dc1 = v as u16,
            "A" => self.a = v as u8,
            "W" => self.w = v as u8 & 0x1f,
            "IS" | "ISAR" => self.isar = v as u8 & 0x3f,
            "J" => self.r[reg::J] = v as u8,
            "H" => self.set_pair(reg::HU, v as u16),
            "K" => self.set_pair(reg::KU, v as u16),
            "Q" => self.set_pair(reg::QU, v as u16),
            _ => {}
        }
    }

    fn disassemble(&self, bus: &dyn Bus, addr: u32) -> Instr {
        disasm::disassemble(bus, addr)
    }
}

const STATE_TAG: [u8; 4] = *b"F8CP";

impl Savestate for F8 {
    fn save(&self, w: &mut StateWriter) {
        w.chunk(STATE_TAG, 1, |w| {
            w.u8(self.a);
            w.u8(self.w);
            w.u8(self.isar);
            w.bytes(&self.r);
            for v in [self.pc0, self.pc1, self.dc0, self.dc1] {
                w.u16(v);
            }
            w.bool(self.privileged);
            w.u32(self.left);
        });
    }

    fn load(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let (_, mut c) = r.chunk(STATE_TAG, 1)?;
        let mut n = self.clone();
        n.a = c.u8()?;
        n.w = c.u8()? & 0x1f;
        n.isar = c.u8()? & 0x3f;
        let pad = c.bytes()?;
        if pad.len() != n.r.len() {
            return Err(StateError::Invalid("scratchpad size"));
        }
        n.r.copy_from_slice(pad);
        n.pc0 = c.u16()?;
        n.pc1 = c.u16()?;
        n.dc0 = c.u16()?;
        n.dc1 = c.u16()?;
        n.privileged = c.bool()?;
        // No instruction is longer than 26 clocks.
        n.left = c.u32()?.min(32);
        *self = n;
        Ok(())
    }
}
