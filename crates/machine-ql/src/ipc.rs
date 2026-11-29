//! The IPC, the QL's second processor (an 8049 that scans the keyboard,
//! makes the sound and receives from the serial ports), as a model of
//! its command protocol rather than an emulated 8049 (its ROM is not
//! needed).
//!
//! **The link** (ZX8302 `$18003` and `$18020`, read from the JS ROM's
//! routines at `$2F7C`–`$2FAC`): each write of `%11x0` to `$18003` puts the
//! bit x on the line; while the IPC is busy taking it, `$18020` bit 6 is
//! set. To read a bit the 68008 sends a 1 (`%1110`: the line is wired
//! AND) and finds the IPC's bit in `$18020` bit 7. A write with bit 0 set
//! releases the line and sends nothing. A command is four bits, then its
//! parameters, then the reply, each most significant bit first; a byte
//! goes as two nibbles, the high one first.
//!
//! **Commands** (QL Technical Guide 18.12 for the numbers; parameters and
//! replies as the IPC ROM's disassembly shows them, from jonsole/
//! ql-emulator `docs/ipc.md`):
//!
//! | # | Command | Takes | Replies |
//! | --- | --- | --- | --- |
//! | 0 | reset | – | – |
//! | 1 | status | – | a byte: bit 0 a key buffered or held, bit 1 sound playing, bit 3 a key held |
//! | 2–5 | open/close RS-232 channel 1/2 | – | – |
//! | 6, 7 | read RS-232 channel 1/2 | – | a count byte and that many bytes (always 0 here) |
//! | 8 | read keyboard | – | a nibble (bit 3 held, bits 2–0 the count), then per key a nibble (bit 3 keys lost, 2 SHIFT, 1 CTRL, 0 ALT) and the keycode |
//! | 9 | keyrow | a nibble (the row) | the row's byte |
//! | 10 | start sound | 8 bytes | – |
//! | 11 | kill sound | – | – |
//! | 12 | microdrive reduced sensitivity | a nibble | – |
//! | 13 | baud rate | a nibble | – |
//! | 14 | random number | – | 2 bytes |
//! | 15 | test | a byte | the same byte |
//!
//! **The scan** (as described from the IPC ROM, jonsole `docs/ipc.md`;
//! this implementation is own): every [`SCAN_CLOCKS`] the matrix is read.
//! A key has to be the only one down for [`DEBOUNCE`] scans before it is
//! buffered (once); from the scan after that it is held, which is what
//! QDOS's auto-repeat looks at. A scan that finds SHIFT, CTRL or ALT
//! changed does nothing else, and keys stay ignored until a scan finds
//! none down. Two keys down: neither counts. The buffer takes 7 keys; an
//! 8th is lost and marked in the last one's nibble.
//!
//! Not modelled: the IPC's interrupt lines (CTRL-ALT-7's level 5), its
//! time to notice a command (it answers at once), the serial receivers.
//! The sound is [`crate::sound`].

use mimic_core::{StateError, StateReader, StateWriter};
use std::collections::VecDeque;

use crate::keyboard::{keycode, MODIFIERS};
use crate::sound::Sound;

/// CPU clocks between keyboard scans (the IPC's idle loop, ~2400 a second).
pub const SCAN_CLOCKS: u64 = 3150;
/// Scans a key must be down alone before it is buffered.
pub const DEBOUNCE: u8 = 6;
/// CPU clocks the IPC is busy with a bit (about 25 µs).
pub const BIT_CLOCKS: u64 = 188;
const BUFFER: usize = 7;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ipc {
    /// The keys down, by row.
    pub matrix: [u8; 8],
    /// The joysticks' lines as keys (CTL1 in row 1, CTL2 in row 0).
    pub joy: [u8; 8],
    /// Command being received: number (None before its 4 bits) and the
    /// parameter bits still to come.
    cmd: Option<u8>,
    bits: u32,
    nbits: u8,
    need: u8,
    params: Vec<u8>,
    reply: VecDeque<bool>,
    /// The bit on the line for the 68008 ($18020 bit 7).
    pub comdata: bool,
    busy_until: u64,
    // The scan.
    pub next_scan: u64,
    last_mods: u8,
    shut: bool,
    candidate: Option<(usize, usize)>,
    count: u8,
    held: bool,
    buffer: VecDeque<(u8, u8)>,
    lost: bool,
    // Sound and the rest.
    pub sound: Sound,
    baud: u8,
    mdv_sens: u8,
}

impl Default for Ipc {
    fn default() -> Self {
        Self::new()
    }
}

impl Ipc {
    pub fn new() -> Self {
        Self {
            matrix: [0; 8],
            joy: [0; 8],
            cmd: None,
            bits: 0,
            nbits: 0,
            need: 4,
            params: Vec::new(),
            reply: VecDeque::new(),
            comdata: true,
            busy_until: 0,
            next_scan: SCAN_CLOCKS,
            last_mods: 0,
            shut: false,
            candidate: None,
            count: 0,
            held: false,
            buffer: VecDeque::new(),
            lost: false,
            sound: Sound::new(0),
            baud: 0,
            mdv_sens: 0,
        }
    }

    /// Command 0 and the QL's reset: everything but the matrix, the scan
    /// clock and the sound timer (the sound stops).
    pub fn reset(&mut self) {
        let (matrix, next_scan) = (self.matrix, self.next_scan);
        let mut sound = std::mem::take(&mut self.sound);
        sound.kill();
        *self = Self::new();
        self.matrix = matrix;
        self.next_scan = next_scan;
        self.sound = sound;
        self.last_mods = matrix[7] & MODIFIERS;
    }

    pub fn busy(&self, now: u64) -> bool {
        now < self.busy_until
    }

    /// A write to `$18003` at clock `now`.
    pub fn link_write(&mut self, v: u8, now: u64) {
        if v & 1 != 0 {
            return;
        }
        let bit = v & 2 != 0;
        self.busy_until = now + BIT_CLOCKS;
        if let Some(b) = self.reply.pop_front() {
            self.comdata = b && bit;
            return;
        }
        self.comdata = bit;
        self.bits = self.bits << 1 | u32::from(bit);
        self.nbits += 1;
        if self.nbits < self.need {
            return;
        }
        let value = self.bits;
        self.bits = 0;
        self.nbits = 0;
        match self.cmd {
            None => {
                let cmd = value as u8 & 15;
                self.need = match cmd {
                    9 | 12 | 13 => 4,
                    10 => 8,
                    15 => 8,
                    _ => 0,
                };
                self.params.clear();
                if self.need == 0 {
                    self.execute(cmd);
                } else {
                    self.cmd = Some(cmd);
                }
            }
            Some(cmd) => {
                self.params.push(value as u8);
                let more = cmd == 10 && self.params.len() < 8;
                if !more {
                    self.cmd = None;
                    self.execute(cmd);
                }
            }
        }
        if self.cmd.is_none() {
            self.need = 4;
        }
    }

    fn put(&mut self, v: u32, bits: u8) {
        for i in (0..bits).rev() {
            self.reply.push_back(v >> i & 1 != 0);
        }
    }

    fn execute(&mut self, cmd: u8) {
        match cmd {
            0 => self.reset(),
            1 => {
                let key = !self.buffer.is_empty() || self.held;
                let v = u8::from(key) | u8::from(self.sound.on) << 1 | u8::from(self.held) << 3;
                self.put(v.into(), 8);
            }
            6 | 7 => self.put(0, 8),
            8 => {
                let n = self.buffer.len() as u32;
                self.put(u32::from(self.held) << 3 | n, 4);
                let keys: Vec<_> = self.buffer.drain(..).collect();
                for (i, (mods, code)) in keys.iter().enumerate() {
                    let lost = self.lost && i + 1 == keys.len();
                    self.put(u32::from(*mods | u8::from(lost) << 3), 4);
                    self.put((*code).into(), 8);
                }
                self.lost = false;
            }
            9 => {
                let row = usize::from(self.params[0] & 7);
                self.put(self.row(row).into(), 8);
            }
            10 => {
                let mut p = [0u8; 8];
                p.copy_from_slice(&self.params[..8]);
                self.sound.start(p);
            }
            11 => self.sound.kill(),
            12 => self.mdv_sens = self.params[0],
            13 => self.baud = self.params[0],
            14 => {
                self.sound.next_random();
                let r = self.sound.random;
                self.put(u32::from(r & 0xff), 8);
                self.put(u32::from(r >> 8), 8);
            }
            15 => {
                let v = self.params[0];
                self.put(v.into(), 8);
            }
            _ => {}
        }
    }

    /// One keyboard scan; at its end a sound whose duration is over ends.
    pub fn scan(&mut self) {
        self.scan_keys();
        self.sound.scan_done();
    }

    /// A row as the IPC reads it: the keys and the joysticks.
    pub fn row(&self, r: usize) -> u8 {
        self.matrix[r] | self.joy[r]
    }

    fn scan_keys(&mut self) {
        let mods = self.row(7) & MODIFIERS;
        if mods != self.last_mods {
            self.last_mods = mods;
            self.shut = true;
            self.candidate = None;
            self.count = 0;
            self.held = false;
            return;
        }
        let mut down = None;
        let mut many = false;
        for row in 0..8 {
            let bits = self.row(row);
            let bits = if row == 7 { bits & !MODIFIERS } else { bits };
            for bit in 0..8 {
                if bits & 1 << bit != 0 {
                    many |= down.is_some();
                    down = Some((row, bit));
                }
            }
        }
        if self.shut {
            if down.is_none() {
                self.shut = false;
            }
            return;
        }
        let Some(k) = down.filter(|_| !many) else {
            self.candidate = None;
            self.count = 0;
            self.held = false;
            return;
        };
        if self.candidate == Some(k) {
            self.count = self.count.saturating_add(1);
        } else {
            self.candidate = Some(k);
            self.count = 1;
            self.held = false;
        }
        if self.count == DEBOUNCE {
            // SHIFT (bit 0) → nibble bit 2, CTRL → 1, ALT (bit 2) → 0.
            let m = (mods & 1) << 2 | (mods & 2) | (mods >> 2 & 1);
            let code = keycode(k.0, k.1);
            if self.buffer.len() < BUFFER {
                self.buffer.push_back((m, code));
            } else {
                self.lost = true;
            }
        } else if self.count > DEBOUNCE {
            self.held = true;
        }
    }

    pub fn save(&self, w: &mut StateWriter) {
        w.chunk(*b"QIPC", 1, |w| {
            w.raw(&self.matrix);
            w.raw(&self.joy);
            w.u8(self.cmd.unwrap_or(0xff));
            w.u32(self.bits);
            w.u8(self.nbits);
            w.u8(self.need);
            w.bytes(&self.params);
            w.u16(self.reply.len() as u16);
            for &b in &self.reply {
                w.bool(b);
            }
            w.bool(self.comdata);
            w.u64(self.busy_until);
            w.u64(self.next_scan);
            w.u8(self.last_mods);
            w.bool(self.shut);
            let (r, b) = self.candidate.unwrap_or((0xff, 0xff));
            w.u8(r as u8);
            w.u8(b as u8);
            w.u8(self.count);
            w.bool(self.held);
            w.u8(self.buffer.len() as u8);
            for &(m, c) in &self.buffer {
                w.u8(m);
                w.u8(c);
            }
            w.bool(self.lost);
            w.u8(self.baud);
            w.u8(self.mdv_sens);
        });
        self.sound.save(w);
    }

    pub fn load(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let (_, mut c) = r.chunk(*b"QIPC", 1)?;
        let mut s = Self::new();
        s.matrix.copy_from_slice(c.raw(8)?);
        s.joy.copy_from_slice(c.raw(8)?);
        s.cmd = match c.u8()? {
            0xff => None,
            v if v < 16 => Some(v),
            _ => return Err(StateError::Invalid("ipc command")),
        };
        s.bits = c.u32()?;
        s.nbits = c.u8()?;
        s.need = c.u8()?;
        s.params = c.bytes()?.to_vec();
        if s.nbits > 32 || s.need > 32 || s.params.len() > 8 {
            return Err(StateError::Invalid("ipc link"));
        }
        if s.cmd == Some(10) && s.params.len() >= 8 {
            return Err(StateError::Invalid("ipc sound parameters"));
        }
        let n = c.u16()?;
        if n > 256 {
            return Err(StateError::Invalid("ipc reply"));
        }
        for _ in 0..n {
            s.reply.push_back(c.bool()?);
        }
        s.comdata = c.bool()?;
        s.busy_until = c.u64()?;
        s.next_scan = c.u64()?;
        s.last_mods = c.u8()?;
        s.shut = c.bool()?;
        let (row, bit) = (c.u8()?, c.u8()?);
        s.candidate = match (row, bit) {
            (0xff, 0xff) => None,
            (r, b) if r < 8 && b < 8 => Some((r.into(), b.into())),
            _ => return Err(StateError::Invalid("ipc key")),
        };
        s.count = c.u8()?;
        s.held = c.bool()?;
        let n = c.u8()?;
        if usize::from(n) > BUFFER {
            return Err(StateError::Invalid("ipc buffer"));
        }
        for _ in 0..n {
            s.buffer.push_back((c.u8()? & 7, c.u8()? & 0x3f));
        }
        s.lost = c.bool()?;
        s.baud = c.u8()?;
        s.mdv_sens = c.u8()?;
        s.sound.load(r)?;
        *self = s;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Send a command's bits and its parameters as the ROM does, then read
    /// `reply` bits back.
    fn talk(ipc: &mut Ipc, bits: &[(u32, u8)], reply: u8) -> u32 {
        let mut t = 0;
        for &(v, n) in bits {
            for i in (0..n).rev() {
                ipc.link_write(0x0c | ((v >> i & 1) as u8) << 1, t);
                t += BIT_CLOCKS;
            }
        }
        let mut v = 0;
        for _ in 0..reply {
            ipc.link_write(0x0e, t);
            t += BIT_CLOCKS;
            v = v << 1 | u32::from(ipc.comdata);
        }
        v
    }

    #[test]
    fn test_command_echoes() {
        let mut ipc = Ipc::new();
        assert_eq!(talk(&mut ipc, &[(15, 4), (0xa5, 8)], 8), 0xa5);
        assert_eq!(talk(&mut ipc, &[(15, 4), (0x3c, 8)], 8), 0x3c);
    }

    #[test]
    fn keys_debounce_and_buffer() {
        let mut ipc = Ipc::new();
        ipc.matrix[4] = 0x10; // A
        for _ in 0..DEBOUNCE {
            ipc.scan();
        }
        assert_eq!(talk(&mut ipc, &[(1, 4)], 8), 0x01, "a key buffered");
        ipc.scan();
        assert_eq!(talk(&mut ipc, &[(1, 4)], 8), 0x09, "and held");
        // One key: nibble 1 | held, then mods 0 and $1C.
        assert_eq!(talk(&mut ipc, &[(8, 4)], 16), 0x901c);
        // KEYROW 4.
        assert_eq!(talk(&mut ipc, &[(9, 4), (4, 4)], 8), 0x10);
        ipc.matrix[4] = 0;
        ipc.scan();
        assert_eq!(talk(&mut ipc, &[(1, 4)], 8), 0x00);
    }

    #[test]
    fn a_modifier_change_shuts_keys_out() {
        let mut ipc = Ipc::new();
        // SHIFT and A together: A is ignored until let go.
        ipc.matrix[7] = 0x01;
        ipc.matrix[4] = 0x10;
        for _ in 0..20 {
            ipc.scan();
        }
        assert_eq!(talk(&mut ipc, &[(1, 4)], 8), 0);
        ipc.matrix[4] = 0;
        ipc.scan();
        ipc.matrix[4] = 0x10;
        for _ in 0..DEBOUNCE {
            ipc.scan();
        }
        // SHIFT in the nibble.
        assert_eq!(talk(&mut ipc, &[(8, 4)], 16), 0x141c);
    }

    #[test]
    fn savestate_round_trip() {
        let mut ipc = Ipc::new();
        ipc.matrix[2] = 0x40;
        for _ in 0..DEBOUNCE {
            ipc.scan();
        }
        ipc.link_write(0x0e, 0); // half a command
        let mut w = StateWriter::new();
        ipc.save(&mut w);
        let s = w.into_bytes();
        let mut other = Ipc::new();
        other.load(&mut StateReader::new(&s)).unwrap();
        assert_eq!(other, ipc);
        assert!(Ipc::new()
            .load(&mut StateReader::new(&s[..s.len() - 1]))
            .is_err());
    }
}
