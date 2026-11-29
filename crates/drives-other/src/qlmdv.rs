//! Sinclair QL Microdrive: an endless tape loop the ZX8302 reads and
//! writes a byte at a time ([`media::qlmdv`] images).
//!
//! The tape is modelled as what passes the head, one position per byte
//! time (the ZX8302 takes a byte every 40 µs, the two tracks' bits
//! interleaved): each position holds a byte or is erased. Erased
//! positions are the gaps the drive's gap line reports. An image is laid
//! out as its sectors were recorded: [`GAP_LEN`] erased positions, the
//! 28-byte header block, another gap, the 658-byte data block (a sector of
//! zeros stays erased, unformatted tape; an image of nothing but zeros is
//! a blank cartridge of a real one's length, [`BLANK_TAPE_LEN`]). Writing
//! puts the byte under the
//! head; erasing (the erase head on without writing) erases it. So a
//! sector QDOS rewrites lands wherever QDOS's timing puts it, and FORMAT
//! lays out a new tape, as on the real one. When written back the blocks
//! are read off the tape again in order: each header block with the data
//! block after it makes a sector of the image.
//!
//! The drive does not decide anything else: the machine moves the tape
//! while the drive is selected (its motor) and asks for the byte under the
//! head.
//!
//! Sources: the MiST QL core's `mdv.v` (GPL; gap lengths of 70 bytes and
//! the 200 kbit/s rate, facts only); QL Service Manual section 7 (the
//! erase head, the select chain). The implementation is this project's
//! own.

use media::qlmdv::{Cartridge, DATA_LEN, HEADER_LEN, SECTOR_LEN};
use mimic_core::media::{DriveStatus, Media, MediaError, MediaKind, MediaSlot};
use mimic_core::{Savestate, StateError, StateReader, StateWriter};

/// Erased tape between blocks, in byte times (2.8 ms).
pub const GAP_LEN: usize = 70;
/// Tape positions a sector takes.
pub const PERIOD: usize = GAP_LEN + HEADER_LEN + GAP_LEN + DATA_LEN;
const ERASED: u16 = 0x100;
/// The splice where the tape loop is joined: positions 0 to this one
/// record nothing and read as gap, so a sector written across it is lost
/// (Minerva's FORMAT fails a tape on which it finds no such sector). It
/// lies inside the first gap of a laid-out image. Its length (2.4 ms) is a
/// choice; the real one depends on the cartridge.
pub const SPLICE_LEN: usize = 60;
/// Tape positions a sector takes when QDOS formats (header, gap, its long
/// format block, gap: measured on the JS and Minerva FORMATs here).
pub const FORMAT_PERIOD: usize = 794;
/// The length of a blank cartridge's loop: room for 230 formatted sectors,
/// as on a real cartridge (about 200–250; Minerva's FORMAT fails a tape on
/// which sector 254 or 255 survives as "running far too slow", and one on
/// which no sector is bad as "the splice hasn't been seen").
pub const BLANK_TAPE_LEN: usize = 230 * FORMAT_PERIOD + FORMAT_PERIOD / 3;
/// Blocks shorter than this are headers.
const HEADER_MAX: usize = 200;

#[derive(Default)]
pub struct QlMicrodrive {
    media: Option<Media>,
    /// Sectors in the image (written back as many).
    sectors: usize,
    tape: Vec<u16>,
    pos: usize,
    /// Index of the byte under the head in its block.
    offset: usize,
    motor: bool,
    dirty: bool,
    protected: bool,
}

impl QlMicrodrive {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn has_cartridge(&self) -> bool {
        self.media.is_some()
    }

    pub fn motor(&self) -> bool {
        self.motor
    }

    /// The motor stops: what was written goes back to the image.
    pub fn set_motor(&mut self, on: bool) {
        if self.motor && !on {
            let _ = self.write_back();
        }
        self.motor = on;
    }

    /// The tape as recorded from a cartridge.
    fn lay_out(c: &Cartridge) -> Vec<u16> {
        let mut tape = Vec::with_capacity(c.sectors.len() * PERIOD);
        let block = |tape: &mut Vec<u16>, bytes: &[u8]| {
            tape.extend(std::iter::repeat_n(ERASED, GAP_LEN));
            if bytes.iter().all(|&b| b == 0) {
                tape.extend(std::iter::repeat_n(ERASED, bytes.len()));
            } else {
                tape.extend(bytes.iter().map(|&b| u16::from(b)));
            }
        };
        for s in &c.sectors {
            block(&mut tape, &s[..HEADER_LEN]);
            block(&mut tape, &s[HEADER_LEN..]);
        }
        tape
    }

    /// The blocks recorded on the tape: where each starts and its bytes, in
    /// tape order from the first gap (none on tape without a gap).
    pub fn blocks(&self) -> Vec<(usize, Vec<u8>)> {
        let n = self.tape.len();
        let Some(start) = self.tape.iter().position(|&t| t == ERASED) else {
            return Vec::new();
        };
        let mut blocks = Vec::new();
        let mut cur: Option<(usize, Vec<u8>)> = None;
        for i in 0..n {
            let at = (start + i) % n;
            let t = self.tape[at];
            if t == ERASED {
                blocks.extend(cur.take());
            } else {
                cur.get_or_insert_with(|| (at, Vec::new())).1.push(t as u8);
            }
        }
        blocks.extend(cur);
        blocks
    }

    /// The blocks on the tape, read back into sectors (in tape order from
    /// the first gap after the start), padded to `count` sectors.
    fn collect(&self, count: usize) -> Cartridge {
        let mut sectors = Vec::new();
        let blocks = self.blocks();
        let mut it = blocks.into_iter().map(|(_, b)| b).peekable();
        while let Some(b) = it.next() {
            if b.len() >= HEADER_MAX {
                continue;
            }
            let mut s = [0u8; SECTOR_LEN];
            let h = b.len().min(HEADER_LEN);
            s[..h].copy_from_slice(&b[..h]);
            if let Some(d) = it.next_if(|d| d.len() >= HEADER_MAX) {
                let l = d.len().min(DATA_LEN);
                s[HEADER_LEN..HEADER_LEN + l].copy_from_slice(&d[..l]);
            }
            sectors.push(s);
        }
        sectors.truncate(count.max(1));
        sectors.resize(count.max(sectors.len()), [0; SECTOR_LEN]);
        Cartridge { sectors }
    }

    /// The byte under the head and its index in its block; `None` in a
    /// gap or without a cartridge.
    pub fn under_head(&self) -> Option<(u8, usize)> {
        let t = *self.tape.get(self.pos)?;
        (t != ERASED).then_some((t as u8, self.offset))
    }

    /// The gap line: set in a gap and without a cartridge.
    pub fn gap(&self) -> bool {
        self.under_head().is_none()
    }

    /// The tape moves on by a byte.
    pub fn advance(&mut self) {
        if self.tape.is_empty() {
            return;
        }
        let was = self.tape[self.pos] != ERASED;
        self.pos = (self.pos + 1) % self.tape.len();
        self.offset = if was { self.offset + 1 } else { 0 };
    }

    /// The write head records `v` here (not on the splice).
    pub fn write(&mut self, v: u8) {
        if !self.protected && self.pos >= SPLICE_LEN && self.pos < self.tape.len() {
            self.tape[self.pos] = u16::from(v);
            self.dirty = true;
        }
    }

    /// The erase head clears what is here.
    pub fn erase(&mut self) {
        if !self.protected && !self.tape.is_empty() && self.tape[self.pos] != ERASED {
            self.tape[self.pos] = ERASED;
            self.dirty = true;
        }
    }

    fn write_back(&mut self) -> Result<(), MediaError> {
        if !std::mem::take(&mut self.dirty) {
            return Ok(());
        }
        let bytes = self.collect(self.sectors).to_bytes();
        match &mut self.media {
            Some(media) => {
                let len = media.backend.len() as usize;
                media.backend.write(0, &bytes[..len.min(bytes.len())])
            }
            None => Ok(()),
        }
    }
}

impl MediaSlot for QlMicrodrive {
    fn insert(&mut self, mut media: Media) -> Result<(), MediaError> {
        if media.kind != MediaKind::Disk {
            return Err(MediaError::Unsupported(media.kind));
        }
        let len = media.backend.len() as usize;
        if len > media::qlmdv::IMAGE_LEN {
            return Err(MediaError::Format(format!("MDV: {len} bytes")));
        }
        let mut bytes = vec![0; len];
        media.backend.read(0, &mut bytes)?;
        let mut cart = Cartridge::parse(&bytes)?;
        // On the tape only: the file changes when the QL writes.
        cart.repair_block_headers();
        let _ = self.eject();
        self.sectors = cart.sectors.len();
        // A blank cartridge is a real one's length; a formatted image keeps
        // all its sectors (images hold up to 255, more than a real tape).
        self.tape = if cart.sectors.iter().all(|s| s.iter().all(|&b| b == 0)) {
            vec![ERASED; BLANK_TAPE_LEN]
        } else {
            Self::lay_out(&cart)
        };
        self.media = Some(media);
        self.pos = 0;
        self.offset = 0;
        self.protected = false;
        Ok(())
    }

    fn eject(&mut self) -> Option<Media> {
        let _ = self.write_back();
        self.tape.clear();
        self.pos = 0;
        self.media.take()
    }

    fn write_protect(&mut self, on: bool) {
        self.protected = on;
    }

    fn flush(&mut self) -> Result<(), MediaError> {
        self.write_back()?;
        match &mut self.media {
            Some(media) => media.backend.commit(),
            None => Ok(()),
        }
    }

    fn dirty(&self) -> bool {
        self.dirty || self.media.as_ref().is_some_and(|m| m.backend.dirty())
    }

    /// Active while the motor runs; the "track" is the sector slot under
    /// the head (1-based).
    fn status(&self) -> DriveStatus {
        DriveStatus {
            active: self.motor && self.media.is_some(),
            error: false,
            track: self
                .media
                .as_ref()
                .map(|_| (self.pos / PERIOD + 1).min(255) as u8),
        }
    }
}

const TAG: [u8; 4] = *b"QMDV";

impl Savestate for QlMicrodrive {
    /// The cartridge is media: a savestate keeps the motor and the head's
    /// place.
    fn save(&self, w: &mut StateWriter) {
        w.chunk(TAG, 1, |w| {
            w.bool(self.motor);
            w.u32(self.pos as u32);
            w.u32(self.offset as u32);
        });
    }

    fn load(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let (_, mut c) = r.chunk(TAG, 1)?;
        let motor = c.bool()?;
        let pos = c.u32()? as usize;
        let offset = c.u32()? as usize;
        if pos >= self.tape.len().max(1) || offset > self.tape.len() {
            return Err(StateError::Invalid("microdrive position"));
        }
        (self.motor, self.pos, self.offset) = (motor, pos, offset);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mimic_core::media::MediaBackend;
    use std::sync::{Arc, Mutex};

    struct Shared(Arc<Mutex<Vec<u8>>>);

    impl MediaBackend for Shared {
        fn len(&self) -> u64 {
            self.0.lock().unwrap().len() as u64
        }
        fn read(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), MediaError> {
            let d = self.0.lock().unwrap();
            buf.copy_from_slice(&d[offset as usize..offset as usize + buf.len()]);
            Ok(())
        }
        fn write(&mut self, offset: u64, data: &[u8]) -> Result<(), MediaError> {
            let mut d = self.0.lock().unwrap();
            d[offset as usize..offset as usize + data.len()].copy_from_slice(data);
            Ok(())
        }
        fn commit(&mut self) -> Result<(), MediaError> {
            Ok(())
        }
    }

    fn drive(c: &Cartridge) -> (QlMicrodrive, Arc<Mutex<Vec<u8>>>) {
        let bytes = Arc::new(Mutex::new(c.to_bytes()));
        let mut d = QlMicrodrive::new();
        d.insert(Media {
            name: "c.mdv".into(),
            kind: MediaKind::Disk,
            backend: Box::new(Shared(bytes.clone())),
        })
        .unwrap();
        d.set_motor(true);
        (d, bytes)
    }

    fn sector(n: u8) -> [u8; SECTOR_LEN] {
        let mut s = [0u8; SECTOR_LEN];
        s[10] = 0xff;
        s[11] = 0xff;
        s[12] = 0xff;
        s[13] = n;
        for (i, b) in s[HEADER_LEN..].iter_mut().enumerate() {
            *b = (i as u8) | 1;
        }
        s
    }

    #[test]
    fn gaps_and_blocks_pass_the_head() {
        let c = Cartridge {
            sectors: vec![sector(7), sector(6)],
        };
        let (mut d, _) = drive(&c);
        assert!(d.gap());
        for _ in 0..GAP_LEN {
            d.advance();
        }
        assert_eq!(d.under_head(), Some((0, 0)), "the header's preamble");
        for _ in 0..13 {
            d.advance();
        }
        assert_eq!(d.under_head(), Some((7, 13)), "sector number");
        for _ in 13..HEADER_LEN {
            d.advance();
        }
        assert!(d.gap());
        for _ in 0..GAP_LEN {
            d.advance();
        }
        assert_eq!(d.under_head(), Some((1, 0)), "the data block");
        // Round the loop.
        for _ in 0..(2 * PERIOD - (2 * GAP_LEN + HEADER_LEN)) {
            d.advance();
        }
        assert!(d.gap(), "back at the start");
        assert_eq!(d.pos, 0);
    }

    #[test]
    fn unformatted_tape_is_all_gap_and_written_blocks_come_back() {
        let (mut d, bytes) = drive(&Cartridge {
            sectors: vec![[0; SECTOR_LEN]; 3],
        });
        let mut gaps = 0;
        for _ in 0..3 * PERIOD {
            gaps += usize::from(d.gap());
            d.advance();
        }
        assert_eq!(gaps, 3 * PERIOD);
        // Write a header block and, after a gap, a data block.
        for _ in 0..50 {
            d.advance();
        }
        for i in 0..HEADER_LEN {
            d.write(sector(9)[i]);
            d.advance();
        }
        for _ in 0..60 {
            d.advance();
        }
        for i in 0..DATA_LEN {
            d.write(sector(9)[HEADER_LEN + i]);
            d.advance();
        }
        d.set_motor(false);
        let c = Cartridge::parse(&bytes.lock().unwrap()).unwrap();
        assert_eq!(c.sectors.len(), 3);
        assert_eq!(c.sectors[0], sector(9));
        assert_eq!(c.sectors[1], [0; SECTOR_LEN]);
    }

    #[test]
    fn erasing_makes_a_gap_and_protection_keeps_the_tape() {
        let (mut d, _) = drive(&Cartridge {
            sectors: vec![sector(1)],
        });
        for _ in 0..GAP_LEN {
            d.advance();
        }
        d.erase();
        assert!(d.gap());
        d.write_protect(true);
        d.write(0x55);
        assert!(d.gap(), "protected");
        assert!(QlMicrodrive::new().gap(), "no cartridge: the gap stands");
    }

    #[test]
    fn a_blank_cartridge_is_a_real_ones_length_with_a_splice() {
        let (mut d, _) = drive(&Cartridge::blank());
        assert_eq!(d.tape.len(), BLANK_TAPE_LEN);
        // The splice takes no recording.
        d.write(0x11);
        assert!(d.gap());
        for _ in 0..SPLICE_LEN {
            d.advance();
        }
        d.write(0x22);
        assert_eq!(d.under_head(), Some((0x22, 0)));
        // A formatted image keeps its layout (the splice in its first gap).
        let (d, _) = drive(&Cartridge {
            sectors: vec![sector(1); 3],
        });
        assert_eq!(d.tape.len(), 3 * PERIOD);
        const { assert!(SPLICE_LEN < GAP_LEN) };
    }

    #[test]
    fn savestate_round_trip() {
        let (mut d, _) = drive(&Cartridge {
            sectors: vec![sector(1)],
        });
        for _ in 0..100 {
            d.advance();
        }
        let mut w = StateWriter::new();
        d.save(&mut w);
        let s = w.into_bytes();
        let (mut e, _) = drive(&Cartridge {
            sectors: vec![sector(1)],
        });
        e.load(&mut StateReader::new(&s)).unwrap();
        assert_eq!((e.pos, e.offset, e.motor), (d.pos, d.offset, d.motor));
    }
}
