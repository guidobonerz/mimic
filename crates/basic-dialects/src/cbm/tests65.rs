//! BASIC 65 against an image laid out like a MEGA65's: the interpreter at
//! `$2000` in the CPU's view, 128 KB of chip RAM as a space of its own, the
//! program and the variables in bank 0, arrays and strings in bank 1.

use mimic_core::cpu::{Flow, Instr, RegisterSet};

use super::*;

const CPU: MemSpaceId = MemSpaceId(0);
const RAM: MemSpaceId = MemSpaceId(1);
const BANK1: usize = 0x1_0000;

struct Mem {
    rom: Vec<u8>,
    ram: Vec<u8>,
}

impl DebugTarget for Mem {
    fn regs(&self) -> RegisterSet {
        RegisterSet(Vec::new())
    }

    fn set_reg(&mut self, _name: &str, _v: u32) {}

    fn peek(&self, space: MemSpaceId, addr: u32, _size: Size) -> Option<u32> {
        let a = addr as usize;
        Some(u32::from(match space {
            CPU if (0x2000..0xc000).contains(&a) => self.rom[a],
            CPU => self.ram[a & 0xffff],
            _ => self.ram[a & 0x1ffff],
        }))
    }

    fn poke(&mut self, _space: MemSpaceId, addr: u32, _size: Size, v: u32) -> bool {
        self.ram[addr as usize & 0x1ffff] = v as u8;
        true
    }

    fn disassemble(&self, addr: u32) -> Instr {
        Instr {
            addr,
            bytes: vec![0],
            mnemonic: String::new(),
            operand: String::new(),
            target: None,
            flow: Flow::Normal,
        }
    }
}

fn put(mem: &mut [u8], at: usize, bytes: &[u8]) {
    mem[at..at + bytes.len()].copy_from_slice(bytes);
}

/// ```text
/// 10 FOR KL=1:BANK 5
/// 20 GOSUB 10
/// ```
fn machine() -> Mem {
    let mut rom = vec![0u8; 0x1_0000];
    // The keyword tables: 127 tokens of one byte, then $FE nn, then $CE nn.
    let mut words = vec!["END", "FOR", "NEXT"];
    words.resize(0x0d, "X");
    words.push("GOSUB");
    words.push("RETURN");
    words.push("REM");
    let mut table = Vec::new();
    for list in [&words[..], &["BANK", "FILTER"], &["POT", "BUMP"]] {
        for w in list {
            table.extend(w.bytes());
            *table.last_mut().unwrap() |= 0x80;
        }
        table.push(0);
    }
    put(&mut rom, 0x24cc, &table);
    // The loop's jump and the line step.
    put(&mut rom, 0x2d29, &[0x6c, 0x08, 0x03, 0x38]);
    put(
        &mut rom,
        0x2da8,
        &[
            0xea, 0xb2, 0x3b, 0x85, 0x39, 0xe3, 0x3b, 0xea, 0xb2, 0x3b, 0x85, 0x3a,
        ],
    );
    // The line search, CLR and the variable search.
    put(
        &mut rom,
        0x32d8,
        &[
            0xa9, 0x01, 0xa2, 0x20, 0xa3, 0x00, 0x64, 0x7a, 0x64, 0x7b, 0x85, 0x78,
        ],
    );
    let mut at = 0x363b;
    for (zp, v) in [
        (0x35u8, 0xf6c4u16),
        (0x7c, 0x05ff),
        (0x33, 0x2000),
        (0x47, 0xf740),
    ] {
        let [lo, hi] = v.to_le_bytes();
        put(&mut rom, at, &[0xa9, lo, 0xa0, hi, 0x85, zp, 0x84, zp + 1]);
        at += 8;
    }
    put(
        &mut rom,
        0x5333,
        &[0xa0, 0xfd, 0xa5, 0x2e, 0xc9, 0x20, 0xd0, 0x2f],
    );

    let mut ram = vec![0u8; 0x2_0000];
    put(&mut ram, 0x0308, &[0x2c, 0x2d]);
    put(&mut ram, 0x2001, b"\x10\x20\x0a\x00\x81KL=1:\xfe\x025\0");
    put(&mut ram, 0x2010, b"\x18\x20\x14\x00\x8d10\0\0\0");
    // Variables with two characters, behind the reserved ones.
    let b = BANK1;
    put(&mut ram, 0xf700, b"DS\"\0\0\0\0\0");
    put(&mut ram, 0xf740, b"KL\"\x81\0\0\0\0");
    put(&mut ram, 0xf748, b"GH&\xc8\0\0\0\0");
    put(&mut ram, 0xf750, b"A1%\xff\xfe\0\0\0");
    // A = 2 (float), Z% = 3, B$ = "HEY", C& = 7.
    put(&mut ram, 0xfe00, &[0x82, 0, 0, 0, 0]);
    put(&mut ram, 0xfd20 + 50, &[0, 3]);
    put(&mut ram, 0xfd60 + 3, &[3, 0x00, 0xf0]);
    put(&mut ram, b + 0xf000, b"HEY");
    put(&mut ram, 0xfd02, &[7]);
    // DIM Q&(1,2): 6 bytes, the sizes last dimension first.
    put(&mut ram, b + 0x2000, b"Q &\x10\0\x02\0\x03\0\x02");
    put(&mut ram, b + 0x200a, &[1, 2, 3, 4, 5, 6]);
    for (zp, v) in [
        (0x33usize, 0x2010u16),
        (0x35, 0xf000),
        (0x47, 0xf758),
        (0x7c, 0x05ff),
        (0x39, 10),
        (0x3b, 0x2004),
    ] {
        put(&mut ram, zp, &v.to_le_bytes());
    }
    Mem { rom, ram }
}

fn decoder(m: &Mem) -> CbmBasic {
    CbmBasic::new(CPU)
        .with_ram(RAM, BANK1 as u32)
        .scan_from(0x2000)
        .rescan(m)
        .expect("BASIC found")
}

#[test]
fn finds_basic_65_and_its_memory() {
    let m = machine();
    let basic = decoder(&m);
    let rom = basic.rom.as_ref().unwrap();
    assert_eq!((rom.dispatch, rom.txtptr), (0x2d29, 0x3b));
    assert_eq!(
        rom.stack,
        Stack::Own {
            tos: 0x7c,
            top: 0x05ff
        }
    );
    assert_eq!(
        rom.b65,
        Some(Layout65 {
            text: 0x2001,
            arrays: 0x2000,
            strend: 0x33,
            vars: 0xf740,
            varend: 0x47,
            fretop: 0x35,
            fast: 0xfd,
        })
    );
    assert_eq!(basic.info().dialect, "BASIC 65");
    assert!(basic.rescan(&m).is_none());
}

#[test]
fn lists_the_program_and_finds_the_place() {
    let mut m = machine();
    let basic = decoder(&m);
    let p = basic.program(&m);
    assert_eq!(p.len(), 2);
    assert_eq!((p[0].number, p[0].text.as_str()), (10, "FORKL=1:BANK5"));
    assert_eq!(p[0].statements, [0, 8]);
    assert_eq!((p[1].number, p[1].text.as_str()), (20, "GOSUB10"));
    let s = basic.state(&m);
    assert_eq!(s.mode, BasicMode::Running);
    assert_eq!(
        s.pos,
        Some(BasicPos {
            line: 10,
            statement: 0
        })
    );
    put(&mut m.ram, 0x3b, &[0x00, 0x02]);
    assert_eq!(basic.state(&m).mode, BasicMode::Direct);
}

#[test]
fn variables_of_every_kind() {
    let mut m = machine();
    let basic = decoder(&m);
    let vars: Vec<(String, Option<BasicValue>)> = basic
        .variables(&m)
        .into_iter()
        .map(|v| (v.name, v.value))
        .collect();
    let want = [
        ("A", Some(BasicValue::Float(2.0))),
        ("Z%", Some(BasicValue::Int(3))),
        ("B$", Some(BasicValue::Str("HEY".into()))),
        ("C&", Some(BasicValue::Int(7))),
        ("KL", Some(BasicValue::Float(1.0))),
        ("GH&", Some(BasicValue::Int(200))),
        ("A1%", Some(BasicValue::Int(-2))),
        ("Q&", None),
    ]
    .map(|(n, v)| (n.to_string(), v));
    assert_eq!(vars, want);
    let q = basic.variables(&m).pop().unwrap();
    assert_eq!((q.dims, q.addr), (vec![2, 3], 0x1_2000));
    assert_eq!(
        basic.array(&m, "Q&", 4, 9),
        Ok(vec![BasicValue::Int(5), BasicValue::Int(6)])
    );

    // A variable that is still zero is not listed, but can be set.
    let set = |m: &Mem, name: &str, index, v| basic.plan_set(m, name, index, &v);
    assert_eq!(
        set(&m, "D&", None, BasicValue::Int(255)),
        Ok(vec![(0xfd03, 255)])
    );
    assert_eq!(
        set(&m, "Q&", Some(5), BasicValue::Int(9)),
        Ok(vec![(0x1_200f, 9)])
    );
    for v in [256, -1] {
        assert_eq!(
            set(&m, "GH&", None, BasicValue::Int(v)),
            Err(BasicError::OutOfRange)
        );
    }
    assert_eq!(
        set(&m, "DS", None, BasicValue::Int(1)),
        Err(BasicError::NoSuchVariable)
    );
    for (at, b) in set(&m, "B$", None, BasicValue::Str("YOU".into())).unwrap() {
        m.poke(RAM, at, Size::Byte, u32::from(b));
    }
    assert_eq!(&m.ram[BANK1 + 0xf000..BANK1 + 0xf003], b"YOU");
}

#[test]
fn frames_name_both_kinds_of_loop_variables() {
    let mut m = machine();
    let basic = decoder(&m);
    // GOSUB in line 20 inside FOR KL, inside FOR A, both in line 10.
    let gosub = [0x8d, 20, 0, 0x14, 0x20];
    let for_frame = |var: u16| {
        let [lo, hi] = var.to_le_bytes();
        [
            0x81, lo, hi, 0x81, 0x80, 0, 0, 0, 0, 0x83, 0x20, 0, 0, 0, 10, 0, 0x20, 0x0a,
        ]
    };
    let mut at = 0x05ff - 5 - 36;
    put(&mut m.ram, 0x7c, &(at as u16).to_le_bytes());
    put(&mut m.ram, at, &gosub);
    at += 5;
    put(&mut m.ram, at, &for_frame(0xf743));
    put(&mut m.ram, at + 18, &for_frame(0xfe00));
    let from = |line| BasicPos { line, statement: 0 };
    let looped = |var: &str| BasicFrame::For {
        var: var.into(),
        limit: BasicValue::Float(5.0),
        step: BasicValue::Float(1.0),
        from: from(10),
    };
    assert_eq!(
        basic.stack(&m),
        [
            BasicFrame::Gosub { from: from(20) },
            looped("KL"),
            looped("A")
        ]
    );
    assert_eq!(basic.state(&m).depth, 1);
}

#[test]
fn garbage_does_not_panic() {
    let mut m = machine();
    let basic = decoder(&m);
    for seed in 0..8u32 {
        for (a, b) in m.ram.iter_mut().enumerate() {
            *b = ((a as u32).wrapping_mul(2_654_435_761) >> 13).wrapping_add(seed * 977) as u8;
        }
        basic.state(&m);
        basic.program(&m);
        basic.variables(&m);
        basic.stack(&m);
        let _ = basic.array(&m, "A", 0, 100);
        let _ = basic.plan_set(&m, "A", Some(3), &BasicValue::Int(1));
    }
}
