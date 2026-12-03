//! Disassembler with the mnemonics of Fairchild's *F8 Guide to
//! Programming*; the branches on a single flag carry their short names
//! (BP, BC, BZ, BM, BNC, BNZ, BNO, BR).

use mimic_core::{Bus, Flow, Instr, Size};

/// The scratchpad operand of an opcode's low four bits.
fn operand(n: u8) -> String {
    match n & 0x0f {
        9 => "J".into(),
        10 => "HU".into(),
        11 => "HL".into(),
        12 => "S".into(),
        13 => "I".into(),
        14 => "D".into(),
        n => n.to_string(),
    }
}

pub(crate) fn disassemble(bus: &dyn Bus, addr: u32) -> Instr {
    let at = |i: u32| bus.peek(addr.wrapping_add(i) & 0xffff, Size::Byte) as u8;
    let op = at(0);
    let d8 = format!("${:02X}", at(1));
    let word = u16::from_be_bytes([at(1), at(2)]);
    let a16 = format!("${word:04X}");
    // A displacement counts from its own address.
    let rel = (addr.wrapping_add(1) as u16).wrapping_add(at(1) as i8 as u16);
    let e8 = format!("${rel:04X}");
    let n = |m: &str, o: &str, len: u32| (m.to_string(), o.to_string(), len, Flow::Normal, None);
    let branch = |m: &str, o: String| {
        let flow = if m == "BR" { Flow::Jump } else { Flow::Branch };
        (m.to_string(), o, 2, flow, Some(u32::from(rel)))
    };
    let r = operand(op);
    let (mnemonic, operand, len, flow, target) = match op {
        0x00 => n("LR", "A,KU", 1),
        0x01 => n("LR", "A,KL", 1),
        0x02 => n("LR", "A,QU", 1),
        0x03 => n("LR", "A,QL", 1),
        0x04 => n("LR", "KU,A", 1),
        0x05 => n("LR", "KL,A", 1),
        0x06 => n("LR", "QU,A", 1),
        0x07 => n("LR", "QL,A", 1),
        0x08 => n("LR", "K,P", 1),
        0x09 => n("LR", "P,K", 1),
        0x0a => n("LR", "A,IS", 1),
        0x0b => n("LR", "IS,A", 1),
        0x0c => ("PK".into(), String::new(), 1, Flow::Call, None),
        0x0d => ("LR".into(), "P0,Q".into(), 1, Flow::Jump, None),
        0x0e => n("LR", "Q,DC", 1),
        0x0f => n("LR", "DC,Q", 1),
        0x10 => n("LR", "DC,H", 1),
        0x11 => n("LR", "H,DC", 1),
        0x12 => n("SR", "1", 1),
        0x13 => n("SL", "1", 1),
        0x14 => n("SR", "4", 1),
        0x15 => n("SL", "4", 1),
        0x16 => n("LM", "", 1),
        0x17 => n("ST", "", 1),
        0x18 => n("COM", "", 1),
        0x19 => n("LNK", "", 1),
        0x1a => n("DI", "", 1),
        0x1b => n("EI", "", 1),
        0x1c => ("POP".into(), String::new(), 1, Flow::Return, None),
        0x1d => n("LR", "W,J", 1),
        0x1e => n("LR", "J,W", 1),
        0x1f => n("INC", "", 1),
        0x20 => n("LI", &d8, 2),
        0x21 => n("NI", &d8, 2),
        0x22 => n("OI", &d8, 2),
        0x23 => n("XI", &d8, 2),
        0x24 => n("AI", &d8, 2),
        0x25 => n("CI", &d8, 2),
        0x26 => n("IN", &d8, 2),
        0x27 => n("OUT", &d8, 2),
        0x28 => ("PI".into(), a16, 3, Flow::Call, Some(u32::from(word))),
        0x29 => ("JMP".into(), a16, 3, Flow::Jump, Some(u32::from(word))),
        0x2a => n("DCI", &a16, 3),
        0x2b => n("NOP", "", 1),
        0x2c => n("XDC", "", 1),
        0x30..=0x3e => n("DS", &r, 1),
        0x40..=0x4e => n("LR", &format!("A,{r}"), 1),
        0x50..=0x5e => n("LR", &format!("{r},A"), 1),
        0x60..=0x67 => n("LISU", &(op & 7).to_string(), 1),
        0x68..=0x6f => n("LISL", &(op & 7).to_string(), 1),
        0x70 => n("CLR", "", 1),
        0x71..=0x7f => n("LIS", &format!("${:X}", op & 0x0f), 1),
        0x80..=0x87 => match op & 7 {
            1 => branch("BP", e8),
            2 => branch("BC", e8),
            4 => branch("BZ", e8),
            t => branch("BT", format!("{t},{e8}")),
        },
        0x88 => n("AM", "", 1),
        0x89 => n("AMD", "", 1),
        0x8a => n("NM", "", 1),
        0x8b => n("OM", "", 1),
        0x8c => n("XM", "", 1),
        0x8d => n("CM", "", 1),
        0x8e => n("ADC", "", 1),
        0x8f => branch("BR7", e8),
        0x90..=0x9f => match op & 0x0f {
            0 => branch("BR", e8),
            1 => branch("BM", e8),
            2 => branch("BNC", e8),
            4 => branch("BNZ", e8),
            8 => branch("BNO", e8),
            t => branch("BF", format!("${t:X},{e8}")),
        },
        0xa0 | 0xa1 | 0xa4..=0xaf => n("INS", &(op & 0x0f).to_string(), 1),
        0xb0 | 0xb1 | 0xb4..=0xbf => n("OUTS", &(op & 0x0f).to_string(), 1),
        0xc0..=0xce => n("AS", &r, 1),
        0xd0..=0xde => n("ASD", &r, 1),
        0xe0..=0xee => n("XS", &r, 1),
        0xf0..=0xfe => n("NS", &r, 1),
        _ => n("???", &format!("${op:02X}"), 1),
    };
    Instr {
        addr,
        bytes: (0..len).map(at).collect(),
        mnemonic,
        operand,
        target,
        flow,
    }
}
