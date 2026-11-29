//! The QL's keyboard: an 8 × 8 matrix the IPC scans ([`crate::ipc`]).
//! [`MachineKey`] = row · 8 + bit, the row and bit KEYROW reports.
//!
//! | Row | bit 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
//! | --- | --- | --- | --- | --- | --- | --- | --- | --- |
//! | 0 | F4 | F1 | 5 | F2 | F3 | F5 | 4 | 7 |
//! | 1 | ENTER | ← | ↑ | ESC | → | \ | SPACE | ↓ |
//! | 2 | ] | Z | . | C | B | £ | M | ' |
//! | 3 | [ | CAPS LOCK | K | S | F | = | G | ; |
//! | 4 | L | 3 | H | 1 | A | P | D | J |
//! | 5 | 9 | W | I | TAB | R | - | Y | O |
//! | 6 | 8 | 2 | 6 | Q | E | 0 | T | U |
//! | 7 | SHIFT | CTRL | ALT | X | V | / | N | , |
//!
//! The keycode the IPC sends for a key is `(7 − row) · 8 + bit`; SHIFT,
//! CTRL and ALT have none, they travel in each key's modifier nibble.
//! Checked against the translation tables of the JS and JM ROMs (all 47
//! printing keys at the place this rule gives).
//!
//! The UK layout: shifted digits `! @ # $ % ^ & * ( )`, `- = [ ] ; ' , . /
//! \` give `_ + { } : " < > ? |`, the £ key gives the QL's code $60 (`` ` ``
//! here) and `~` with SHIFT.
//!
//! Sources: the matrix is MAME's QL driver's (`src/mame/sinclair/ql.cpp`,
//! BSD-3-Clause), which is the QL User Guide's KEYROW table; the keycode
//! rule from jonsole/ql-emulator `docs/ipc.md` (read off the IPC ROM's
//! disassembly), verified on the user's ROMs.

use mimic_core::input::{InputEvent, InputTarget, MachineKey, TimedInput};
use mimic_core::Cycle;

pub const fn key(row: u16, bit: u16) -> u16 {
    row * 8 + bit
}

pub mod keys {
    use mimic_core::input::MachineKey;

    pub const F1: MachineKey = MachineKey(super::key(0, 1));
    pub const F2: MachineKey = MachineKey(super::key(0, 3));
    pub const F3: MachineKey = MachineKey(super::key(0, 4));
    pub const F4: MachineKey = MachineKey(super::key(0, 0));
    pub const F5: MachineKey = MachineKey(super::key(0, 5));
    pub const ENTER: MachineKey = MachineKey(super::key(1, 0));
    pub const LEFT: MachineKey = MachineKey(super::key(1, 1));
    pub const UP: MachineKey = MachineKey(super::key(1, 2));
    pub const ESC: MachineKey = MachineKey(super::key(1, 3));
    pub const RIGHT: MachineKey = MachineKey(super::key(1, 4));
    pub const SPACE: MachineKey = MachineKey(super::key(1, 6));
    pub const DOWN: MachineKey = MachineKey(super::key(1, 7));
    pub const CAPS: MachineKey = MachineKey(super::key(3, 1));
    pub const TAB: MachineKey = MachineKey(super::key(5, 3));
    pub const SHIFT: MachineKey = MachineKey(super::key(7, 0));
    pub const CTRL: MachineKey = MachineKey(super::key(7, 1));
    pub const ALT: MachineKey = MachineKey(super::key(7, 2));
}

/// Row 7's modifier bits.
pub const MODIFIERS: u8 = 0x07;

/// The characters of the matrix without SHIFT, row by row (`\0`: no
/// character).
const PLAIN: [&[u8; 8]; 8] = [
    b"\0\x005\0\0\x0047",
    b"\0\0\0\0\0\\ \0",
    b"]z.cb`m'",
    b"[\0ksf=g;",
    b"l3h1apdj",
    b"9wi\0r-yo",
    b"826qe0tu",
    b"\0\0\0xv/n,",
];

/// The IPC's keycode for a matrix position.
pub fn keycode(row: usize, bit: usize) -> u8 {
    (((7 - row) << 3) | bit) as u8
}

/// The key for a character and whether it needs SHIFT.
pub fn key_for_char(c: char) -> Option<(MachineKey, bool)> {
    let plain = |c: char| {
        let c = u8::try_from(c).ok().filter(|&b| b != 0)?;
        PLAIN.iter().enumerate().find_map(|(row, cols)| {
            cols.iter()
                .position(|&x| x == c)
                .map(|bit| MachineKey(key(row as u16, bit as u16)))
        })
    };
    match c {
        '\n' | '\r' => return Some((keys::ENTER, false)),
        '\t' => return Some((keys::TAB, false)),
        '\x1b' => return Some((keys::ESC, false)),
        _ => {}
    }
    if let Some(k) = plain(c) {
        return Some((k, false));
    }
    let base = match c {
        'A'..='Z' => c.to_ascii_lowercase(),
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        ')' => '0',
        '_' => '-',
        '+' => '=',
        '{' => '[',
        '}' => ']',
        ':' => ';',
        '"' => '\'',
        '<' => ',',
        '>' => '.',
        '?' => '/',
        '|' => '\\',
        '~' => '`',
        _ => return None,
    };
    plain(base).map(|k| (k, true))
}

/// Key events that type `text`: SHIFT goes down `lead` clocks before its
/// key (the IPC ignores a key that arrives with a modifier change), each
/// key is held `hold` clocks, then `gap` clocks up. Returns the events and
/// the clock after the last release.
pub fn typed_events(
    text: &str,
    from: u64,
    lead: u64,
    hold: u64,
    gap: u64,
) -> (Vec<TimedInput>, u64) {
    let press = |key: MachineKey, down: bool, at: u64| TimedInput {
        at: Cycle(at),
        target: InputTarget::Keyboard,
        event: InputEvent::Key {
            machine_key: key,
            down,
        },
    };
    let mut events = Vec::new();
    let mut t = from;
    for c in text.chars() {
        let Some((key, shift)) = key_for_char(c) else {
            continue;
        };
        if shift {
            events.push(press(keys::SHIFT, true, t));
            t += lead;
        }
        events.push(press(key, true, t));
        events.push(press(key, false, t + hold));
        if shift {
            events.push(press(keys::SHIFT, false, t + hold + lead));
            t += lead;
        }
        t += hold + gap;
    }
    (events, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chars_and_codes() {
        assert_eq!(key_for_char('a'), Some((MachineKey(key(4, 4)), false)));
        assert_eq!(key_for_char('A'), Some((MachineKey(key(4, 4)), true)));
        assert_eq!(key_for_char('7'), Some((MachineKey(key(0, 7)), false)));
        assert_eq!(key_for_char('*'), Some((MachineKey(key(6, 0)), true)));
        assert_eq!(key_for_char(' '), Some((keys::SPACE, false)));
        assert_eq!(key_for_char('"'), Some((MachineKey(key(2, 7)), true)));
        assert_eq!(key_for_char('~'), Some((MachineKey(key(2, 5)), true)));
        assert_eq!(key_for_char('\u{e9}'), None);
        // A is $1C (the ROM's table has 'a' there).
        assert_eq!(keycode(4, 4), 0x1c);
        assert_eq!(keycode(1, 0), 0x30);
    }
}
