//! The instructions.
//!
//! Lengths in cycles (S short, L long; every instruction begins with the
//! short cycle that fetches it):
//!
//! | Opcodes | Instruction | Cycles |
//! | --- | --- | --- |
//! | `00`–`07` | LR A,KU … LR QL,A | S |
//! | `08`, `09` | LR K,P; LR P,K | S L L |
//! | `0A`, `0B` | LR A,IS; LR IS,A | S |
//! | `0C` | PK | S L L |
//! | `0D` | LR P0,Q | S L L |
//! | `0E`–`11` | LR Q,DC; LR DC,Q; LR DC,H; LR H,DC | S L L |
//! | `12`–`15` | SR 1, SL 1, SR 4, SL 4 | S |
//! | `16`, `17` | LM, ST | S L |
//! | `18`, `19` | COM, LNK | S |
//! | `1A`, `1B` | DI, EI | S S |
//! | `1C` | POP | S S |
//! | `1D` | LR W,J | S S |
//! | `1E`, `1F` | LR J,W; INC | S |
//! | `20`–`25` | LI, NI, OI, XI, AI, CI | S L |
//! | `26`, `27` | IN, OUT | S L L |
//! | `28` | PI | S L S L L |
//! | `29` | JMP | S L L L |
//! | `2A` | DCI | S L S L S |
//! | `2B` | NOP | S |
//! | `2C` | XDC | S S |
//! | `30`–`3E` | DS r | L (the fetch cycle is a long one) |
//! | `40`–`7F` | LR A,r; LR r,A; LISU; LISL; LIS | S |
//! | `80`–`87`, `90`–`9F` | BT, BF | S S L taken, S S S not |
//! | `88`–`8D` | AM, AMD, NM, OM, XM, CM | S L |
//! | `8E` | ADC | S L |
//! | `8F` | BR7 | S L taken, S S not |
//! | `A0`, `A1`, `B0`, `B1` | INS, OUTS of ports 0 and 1 | S S |
//! | `A4`–`AF`, `B4`–`BF` | INS, OUTS of ports 4 to 15 | S L L |
//! | `C0`–`CE`, `E0`–`EE`, `F0`–`FE` | AS, XS, NS | S |
//! | `D0`–`DE` | ASD | S S |
//!
//! The opcodes without an instruction (`2D`–`2F`, `3F`, `4F`, `5F`, `A2`,
//! `A3`, `B2`, `B3`, `CF`, `DF`, `EF`, `FF`) do nothing here in one short
//! cycle; what the real chip does with them is not documented.

use crate::flag::{C, I, O, S, Z};
use crate::{reg, F8Bus, F8, LONG, SHORT};

impl F8 {
    /// The scratchpad register an opcode's low four bits name, with ISAR's
    /// count; `None` for 15.
    fn operand(&mut self, n: u8) -> Option<usize> {
        let is = usize::from(self.isar);
        match n & 0x0f {
            n @ 0..=11 => Some(usize::from(n)),
            12 => Some(is),
            13 => {
                self.isar = self.isar & 0x38 | (self.isar.wrapping_add(1) & 7);
                Some(is)
            }
            14 => {
                self.isar = self.isar & 0x38 | (self.isar.wrapping_sub(1) & 7);
                Some(is)
            }
            _ => None,
        }
    }

    fn set_flags(&mut self, on: u8) {
        self.w = self.w & I | on;
    }

    /// SIGN and ZERO of a result.
    fn sz(v: u8) -> u8 {
        (if v == 0 { Z } else { 0 }) | (if v & 0x80 == 0 { S } else { 0 })
    }

    /// A result of a logic operation, a shift or an input: OVERFLOW and
    /// CARRY cleared.
    fn logic(&mut self, v: u8) -> u8 {
        self.set_flags(Self::sz(v));
        v
    }

    /// A binary add with all four flags.
    fn add(&mut self, a: u8, b: u8, carry: u8) -> u8 {
        let sum = u16::from(a) + u16::from(b) + u16::from(carry);
        let out = sum > 0xff;
        let into7 = (a & 0x7f) + (b & 0x7f) + carry > 0x7f;
        let v = sum as u8;
        self.set_flags(Self::sz(v) | if out { C } else { 0 } | if out != into7 { O } else { 0 });
        v
    }

    /// The decimal add (see the crate doc).
    fn add_decimal(&mut self, a: u8, b: u8) -> u8 {
        let low_carry = (a & 0x0f) + (b & 0x0f) > 0x0f;
        let sum = self.add(a, b, 0);
        let carry = self.w & C != 0;
        let low = if low_carry {
            sum & 0x0f
        } else {
            sum.wrapping_add(0x0a) & 0x0f
        };
        let high = if carry {
            sum & 0xf0
        } else {
            sum.wrapping_add(0xa0) & 0xf0
        };
        high | low
    }

    /// A long cycle that reads the byte DC0 points at and steps DC0.
    fn memory<B: F8Bus>(&mut self, bus: &mut B) -> u8 {
        self.cycle(bus, LONG);
        let v = bus.read(self.dc0);
        self.dc0 = self.dc0.wrapping_add(1);
        v
    }

    fn branch<B: F8Bus>(&mut self, bus: &mut B, taken: bool) {
        if taken {
            // The displacement counts from its own address.
            self.cycle(bus, LONG);
            let d = bus.read(self.pc0) as i8;
            self.pc0 = self.pc0.wrapping_add(d as u16);
        } else {
            self.cycle(bus, SHORT);
            self.pc0 = self.pc0.wrapping_add(1);
        }
    }

    fn input<B: F8Bus>(&mut self, bus: &mut B, port: u8) {
        if port < 2 {
            self.cycle(bus, SHORT);
        } else {
            self.cycle(bus, LONG);
            self.cycle(bus, LONG);
        }
        let v = bus.port_in(port);
        self.a = self.logic(v);
    }

    fn output<B: F8Bus>(&mut self, bus: &mut B, port: u8) {
        if port < 2 {
            self.cycle(bus, SHORT);
        } else {
            self.cycle(bus, LONG);
            self.cycle(bus, LONG);
        }
        bus.port_out(port, self.a);
        // Ports 0 and 1 are the processor's own: not privileged.
        self.privileged = port >= 2;
    }

    /// Two long cycles: the moves between the address registers and the
    /// scratchpad.
    fn two_long<B: F8Bus>(&mut self, bus: &mut B) {
        self.cycle(bus, LONG);
        self.cycle(bus, LONG);
    }

    pub(crate) fn execute<B: F8Bus>(&mut self, bus: &mut B, op: u8) {
        match op {
            0x00..=0x03 => self.a = self.r[reg::KU + usize::from(op)],
            0x04..=0x07 => self.r[reg::KU + usize::from(op & 3)] = self.a,
            0x08 => {
                self.two_long(bus);
                self.set_pair(reg::KU, self.pc1);
            }
            0x09 => {
                self.two_long(bus);
                self.pc1 = self.pair(reg::KU);
            }
            0x0a => self.a = self.isar,
            0x0b => self.isar = self.a & 0x3f,
            0x0c => {
                self.two_long(bus);
                self.pc1 = self.pc0;
                self.pc0 = self.pair(reg::KU);
                self.privileged = true;
            }
            0x0d => {
                self.two_long(bus);
                self.pc0 = self.pair(reg::QU);
            }
            0x0e => {
                self.two_long(bus);
                self.set_pair(reg::QU, self.dc0);
            }
            0x0f => {
                self.two_long(bus);
                self.dc0 = self.pair(reg::QU);
            }
            0x10 => {
                self.two_long(bus);
                self.dc0 = self.pair(reg::HU);
            }
            0x11 => {
                self.two_long(bus);
                self.set_pair(reg::HU, self.dc0);
            }
            0x12 => self.a = self.logic(self.a >> 1),
            0x13 => self.a = self.logic(self.a << 1),
            0x14 => self.a = self.logic(self.a >> 4),
            0x15 => self.a = self.logic(self.a << 4),
            0x16 => self.a = self.memory(bus),
            0x17 => {
                self.cycle(bus, LONG);
                bus.write(self.dc0, self.a);
                self.dc0 = self.dc0.wrapping_add(1);
            }
            0x18 => self.a = self.logic(!self.a),
            0x19 => self.a = self.add(self.a, 0, u8::from(self.w & C != 0)),
            0x1a => {
                self.cycle(bus, SHORT);
                self.w &= !I;
            }
            0x1b => {
                self.cycle(bus, SHORT);
                self.w |= I;
                self.privileged = true;
            }
            0x1c => {
                self.cycle(bus, SHORT);
                self.pc0 = self.pc1;
                self.privileged = true;
            }
            0x1d => {
                self.cycle(bus, SHORT);
                self.w = self.r[reg::J] & 0x1f;
                self.privileged = true;
            }
            0x1e => self.r[reg::J] = self.w,
            0x1f => self.a = self.add(self.a, 1, 0),
            0x20 => self.a = self.fetch(bus, LONG),
            0x21 => {
                let v = self.fetch(bus, LONG);
                self.a = self.logic(self.a & v);
            }
            0x22 => {
                let v = self.fetch(bus, LONG);
                self.a = self.logic(self.a | v);
            }
            0x23 => {
                let v = self.fetch(bus, LONG);
                self.a = self.logic(self.a ^ v);
            }
            0x24 => {
                let v = self.fetch(bus, LONG);
                self.a = self.add(self.a, v, 0);
            }
            0x25 => {
                // The operand minus A; A stays.
                let v = self.fetch(bus, LONG);
                self.add(!self.a, v, 1);
            }
            0x26 => {
                let port = self.fetch(bus, LONG);
                self.cycle(bus, LONG);
                let v = bus.port_in(port);
                self.a = self.logic(v);
            }
            0x27 => {
                let port = self.fetch(bus, LONG);
                self.cycle(bus, LONG);
                bus.port_out(port, self.a);
                self.privileged = true;
            }
            0x28 => {
                // The upper address byte goes through A.
                self.a = self.fetch(bus, LONG);
                self.cycle(bus, SHORT);
                let low = self.fetch(bus, LONG);
                self.cycle(bus, LONG);
                self.pc1 = self.pc0;
                self.pc0 = u16::from_be_bytes([self.a, low]);
                self.privileged = true;
            }
            0x29 => {
                self.a = self.fetch(bus, LONG);
                let low = self.fetch(bus, LONG);
                self.cycle(bus, LONG);
                self.pc0 = u16::from_be_bytes([self.a, low]);
                self.privileged = true;
            }
            0x2a => {
                let high = self.fetch(bus, LONG);
                self.cycle(bus, SHORT);
                let low = self.fetch(bus, LONG);
                self.cycle(bus, SHORT);
                self.dc0 = u16::from_be_bytes([high, low]);
            }
            0x2b => {}
            0x2c => {
                self.cycle(bus, SHORT);
                std::mem::swap(&mut self.dc0, &mut self.dc1);
            }
            0x30..=0x3e => {
                // The fetch cycle of DS is a long one.
                self.cycle(bus, LONG - SHORT);
                if let Some(i) = self.operand(op) {
                    self.r[i] = self.add(self.r[i], 0xff, 0);
                }
            }
            0x40..=0x4e => {
                if let Some(i) = self.operand(op) {
                    self.a = self.r[i];
                }
            }
            0x50..=0x5e => {
                if let Some(i) = self.operand(op) {
                    self.r[i] = self.a;
                }
            }
            0x60..=0x67 => self.isar = self.isar & 0x07 | (op & 7) << 3,
            0x68..=0x6f => self.isar = self.isar & 0x38 | op & 7,
            0x70..=0x7f => self.a = op & 0x0f,
            0x80..=0x87 => {
                self.cycle(bus, SHORT);
                let taken = self.w & op & 7 != 0;
                self.branch(bus, taken);
            }
            0x88 => {
                let v = self.memory(bus);
                self.a = self.add(self.a, v, 0);
            }
            0x89 => {
                let v = self.memory(bus);
                self.a = self.add_decimal(self.a, v);
            }
            0x8a => {
                let v = self.memory(bus);
                self.a = self.logic(self.a & v);
            }
            0x8b => {
                let v = self.memory(bus);
                self.a = self.logic(self.a | v);
            }
            0x8c => {
                let v = self.memory(bus);
                self.a = self.logic(self.a ^ v);
            }
            0x8d => {
                let v = self.memory(bus);
                self.add(!self.a, v, 1);
            }
            0x8e => {
                // A is a signed displacement.
                self.cycle(bus, LONG);
                self.dc0 = self.dc0.wrapping_add(self.a as i8 as u16);
            }
            0x8f => {
                let taken = self.isar & 7 != 7;
                self.branch(bus, taken);
            }
            0x90..=0x9f => {
                self.cycle(bus, SHORT);
                let taken = self.w & op & 0x0f == 0;
                self.branch(bus, taken);
            }
            0xa0 | 0xa1 | 0xa4..=0xaf => self.input(bus, op & 0x0f),
            0xb0 | 0xb1 | 0xb4..=0xbf => self.output(bus, op & 0x0f),
            0xc0..=0xce => {
                if let Some(i) = self.operand(op) {
                    self.a = self.add(self.a, self.r[i], 0);
                }
            }
            0xd0..=0xde => {
                self.cycle(bus, SHORT);
                if let Some(i) = self.operand(op) {
                    self.a = self.add_decimal(self.a, self.r[i]);
                }
            }
            0xe0..=0xee => {
                if let Some(i) = self.operand(op) {
                    self.a = self.logic(self.a ^ self.r[i]);
                }
            }
            0xf0..=0xfe => {
                if let Some(i) = self.operand(op) {
                    self.a = self.logic(self.a & self.r[i]);
                }
            }
            // No instruction.
            _ => {}
        }
    }
}
