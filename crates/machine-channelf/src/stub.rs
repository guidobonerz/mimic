//! A tiny built-in BIOS for tests and for running without Fairchild's
//! ROMs (`--option roms=stub`), and a test cartridge.
//!
//! **The BIOS.** A cartridge whose first byte is `$55` starts at once at
//! `$0802`, as under the real BIOS (games that call BIOS routines need the
//! real one). Otherwise a demo: the screen filled with the light green
//! palette, a red square of four by four cells at column and row 10, a
//! blue cell at column and row 4 (the first one a television shows); then,
//! for ever, the console's buttons and the two hand controllers are read
//! into the scratchpad ([`BUTTONS`], [`RIGHT`], [`LEFT`]; a set bit is a
//! pressed button) and the 1 kHz tone sounds while the right controller is
//! pushed down.
//!
//! **The test cartridge** ([`cartridge`]) writes [`CART_BYTE`] into the
//! RAM at `$2800`, stores a one in the 2102 and reads it back
//! ([`CART_BIT`]: `$80`), lights Schach's lamp, draws one red cell at
//! column and row 20, and then reads the right controller into [`RIGHT`].
//!
//! Hand-assembled with the small assembler below (opcodes from the *F8
//! Guide to Programming*; the ports are the Channel F's, see the crate
//! doc).

/// Scratchpad registers the programs write.
pub const BUTTONS: usize = 0o20;
pub const RIGHT: usize = 0o21;
pub const LEFT: usize = 0o22;
/// The test cartridge: what it read from the 2102.
pub const CART_BIT: usize = 0o23;
/// The byte the test cartridge leaves at `$2800`.
pub const CART_BYTE: u8 = 0xa5;

/// A minimal assembler: bytes, labels, branches and absolute addresses.
struct Asm {
    code: Vec<u8>,
    origin: u16,
    labels: Vec<(&'static str, u16)>,
    /// (position, label, relative)
    fixups: Vec<(usize, &'static str, bool)>,
}

impl Asm {
    fn new(origin: u16) -> Self {
        Self {
            code: Vec::new(),
            origin,
            labels: Vec::new(),
            fixups: Vec::new(),
        }
    }

    fn b(&mut self, bytes: &[u8]) -> &mut Self {
        self.code.extend_from_slice(bytes);
        self
    }

    fn label(&mut self, name: &'static str) -> &mut Self {
        let at = self.origin + self.code.len() as u16;
        self.labels.push((name, at));
        self
    }

    /// A branch opcode to a label.
    fn br(&mut self, op: u8, to: &'static str) -> &mut Self {
        self.code.push(op);
        self.fixups.push((self.code.len(), to, true));
        self.code.push(0);
        self
    }

    /// PI, JMP or DCI with a label.
    fn abs(&mut self, op: u8, to: &'static str) -> &mut Self {
        self.code.push(op);
        self.fixups.push((self.code.len(), to, false));
        self.code.extend([0, 0]);
        self
    }

    fn finish(mut self, size: usize) -> Vec<u8> {
        for (at, name, relative) in &self.fixups {
            let target = self
                .labels
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, a)| *a)
                .expect("label");
            if *relative {
                // A displacement counts from its own address.
                let from = self.origin + *at as u16;
                let d = i32::from(target) - i32::from(from);
                assert!((-128..=127).contains(&d), "branch to {name} too far");
                self.code[*at] = d as i8 as u8;
            } else {
                self.code[*at..*at + 2].copy_from_slice(&target.to_be_bytes());
            }
        }
        assert!(self.code.len() <= size);
        self.code.resize(size, 0xff);
        self.code
    }
}

// Branch opcodes.
const BR: u8 = 0x90;
const BZ: u8 = 0x84;
const BNZ: u8 = 0x94;
const BC: u8 = 0x82;
const PI: u8 = 0x28;

/// The subroutine `plot`: the cell at column r0, row r1 takes the colour
/// in r2 (port 1's bits); the write strobe goes up and down again.
fn plot(a: &mut Asm) {
    a.label("plot")
        .b(&[0x42, 0xb1]) // LR A,2; OUTS 1
        .b(&[0x40, 0x18, 0xb4]) // LR A,0; COM; OUTS 4
        .b(&[0x41, 0x18, 0x21, 0x3f, 0xb5]) // LR A,1; COM; NI $3F; OUTS 5
        .b(&[0x20, 0x60, 0xb0]) // LI $60; OUTS 0
        .b(&[0x70, 0xb0]) // CLR; OUTS 0
        .b(&[0x1c]); // POP
}

/// The loop that reads the right controller into [`RIGHT`] for ever
/// (label `pad`).
fn read_right(a: &mut Asm) {
    a.label("pad")
        .b(&[0x70, 0xb0, 0xb1]) // CLR; OUTS 0; OUTS 1
        .b(&[0xa1, 0x18]) // INS 1; COM
        .b(&[0x62, 0x69, 0x5c]) // LISU 2; LISL 1; LR S,A
        .br(BR, "pad");
}

/// The stub BIOS: 2 KB at `$0000`.
pub fn rom() -> Vec<u8> {
    let mut a = Asm::new(0);
    // A cartridge? DCI $0800; LM; CI $55.
    a.b(&[0x2a, 0x08, 0x00, 0x16, 0x25, 0x55])
        .br(BNZ, "demo")
        .b(&[0x29, 0x08, 0x02]); // JMP $0802
    a.label("demo");
    // Every cell, rows 63 to 0, columns 127 to 0: background, but green
    // in columns 125 and 126, which choose the palette.
    a.b(&[0x20, 0x3f, 0x51]); // LI 63; LR 1,A
    a.label("row").b(&[0x20, 0x7f, 0x50]); // LI 127; LR 0,A
    a.label("col")
        .b(&[0x40, 0x25, 125]) // LR A,0; CI 125
        .br(BZ, "green")
        .b(&[0x25, 126]) // CI 126
        .br(BZ, "green")
        .b(&[0x20, 0xc0]) // LI $C0
        .br(BR, "set");
    a.label("green").b(&[0x70]); // CLR
    a.label("set")
        .b(&[0x52]) // LR 2,A
        .abs(PI, "plot")
        .b(&[0x30]) // DS 0
        .br(BC, "col")
        .b(&[0x31]) // DS 1
        .br(BC, "row");
    // The red square: rows and columns 13 to 10.
    a.b(&[0x20, 0x40, 0x52]); // LI $40; LR 2,A
    a.b(&[0x7d, 0x51]); // LIS 13; LR 1,A
    a.label("square-row").b(&[0x7d, 0x50]); // LIS 13; LR 0,A
    a.label("square-col")
        .abs(PI, "plot")
        .b(&[0x30, 0x40, 0x25, 9]) // DS 0; LR A,0; CI 9
        .br(BNZ, "square-col")
        .b(&[0x31, 0x41, 0x25, 9]) // DS 1; LR A,1; CI 9
        .br(BNZ, "square-row");
    // The blue cell at 4, 4.
    a.b(&[0x20, 0x80, 0x52, 0x74, 0x50, 0x51]) // LI $80; LR 2,A; LIS 4; LR 0,A; LR 1,A
        .abs(PI, "plot");
    // Buttons and controllers, for ever.
    a.label("main")
        .b(&[0x70, 0xb0, 0xb1, 0xb4]) // CLR; OUTS 0; OUTS 1; OUTS 4
        .b(&[0xa0, 0x18, 0x21, 0x0f]) // INS 0; COM; NI $0F
        .b(&[0x62, 0x68, 0x5d]) // LISU 2; LISL 0; LR I,A
        .b(&[0xa1, 0x18, 0x5d]) // INS 1; COM; LR I,A
        .b(&[0xa4, 0x18, 0x5c]) // INS 4; COM; LR S,A
        .b(&[0x69, 0x4c, 0x21, 0x80]) // LISL 1; LR A,S; NI $80
        .br(BZ, "quiet")
        .b(&[0x20, 0x40]) // LI $40: the 1 kHz tone
        .br(BR, "sound");
    a.label("quiet").b(&[0x70]); // CLR
    a.label("sound")
        .b(&[0xb5]) // OUTS 5
        .br(BR, "main");
    plot(&mut a);
    a.finish(0x800)
}

/// The test cartridge: 2 KB at `$0800`.
pub fn cartridge() -> Vec<u8> {
    let mut a = Asm::new(0x0800);
    a.b(&[0x55, 0x2b]);
    // The RAM at $2800: DCI $2800; LI CART_BYTE; ST.
    a.b(&[0x2a, 0x28, 0x00, 0x20, CART_BYTE, 0x17]);
    // The 2102, cell 0: write a one (OUT $25 with 0, OUT $24 with data
    // and write), then read (OUT $24 with 0; IN $24).
    a.b(&[0x70, 0x27, 0x25]) // CLR; OUT $25
        .b(&[0x20, 0x09, 0x27, 0x24]) // LI 9; OUT $24
        .b(&[0x70, 0x27, 0x24]) // CLR; OUT $24
        .b(&[0x26, 0x24]) // IN $24
        .b(&[0x62, 0x6b, 0x5c]); // LISU 2; LISL 3; LR S,A
                                 // The lamp: DCI $8000; ST.
    a.b(&[0x2a, 0x80, 0x00, 0x17]);
    // A red cell at 20, 20.
    a.b(&[0x20, 0x40, 0x52, 0x20, 20, 0x50, 0x51]) // LI $40; LR 2,A; LI 20; LR 0,A; LR 1,A
        .abs(PI, "plot");
    read_right(&mut a);
    plot(&mut a);
    a.finish(0x800)
}
