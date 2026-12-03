//! The Channel F's three tones.
//!
//! Bits 7 and 6 of port 5 choose one of three signals that the picture's
//! counters provide anyway: the line rate divided by 16 ("1 kHz": 999 Hz
//! on NTSC, 977 Hz on PAL), by 32 ("500 Hz"), and for the third ("120 Hz")
//! the rate divided by 64 gated by the rate divided by 256: two pulses of
//! 2 ms, 4 ms apart, every 16 ms. The signal charges a capacitor when the
//! bits change to a tone, and the tone dies away with it: full volume at
//! once, half of it about every 9 ms. Writing the same bits again does not
//! start it anew; `00` is silence at once.
//!
//! Sampled every 16 periods of the processor's clock (a line is 112 or 128
//! of them, so every edge of a tone falls on a sample) and resampled to
//! the host's rate.
//!
//! Sources: the VES wiki, "Outputting Sound"; MAME's `channelf_a.cpp` read
//! for the taps and the measured decay, 2026-12-03 (see the crate doc).
//! Which counter exactly gives the taps on PAL machines is not verified.

use mimic_core::{Decimator, StateError, StateReader, StateWriter};

/// The envelope at full volume.
const FULL: u32 = 12_000 << 16;
/// The factor a sample: half the volume in 9 ms, as 0.32 fixed point.
/// PAL: 125 000 samples a second, NTSC: 111 861.
const DECAY_PAL: u64 = 4_292_321_800;
const DECAY_NTSC: u64 = 4_292_011_200;

#[derive(Clone, Debug)]
pub struct Sound {
    pal: bool,
    /// The two bits of port 5.
    mode: u8,
    /// The volume, 16.16.
    envelope: u32,
    /// Scan lines counted.
    lines: u32,
    out: Decimator,
}

impl Sound {
    /// `None` if the host's rate is above the sampling rate.
    pub fn new(pal: bool) -> Option<Self> {
        let rate = if pal { 125_000 } else { 111_861 };
        Some(Self {
            pal,
            mode: 0,
            envelope: 0,
            lines: 0,
            out: Decimator::new(rate, mimic_core::SAMPLE_RATE)?,
        })
    }

    pub fn power_on(&mut self) {
        self.mode = 0;
        self.envelope = 0;
    }

    /// Bits 7 and 6 of port 5 were written.
    pub fn set_mode(&mut self, mode: u8) {
        let mode = mode & 3;
        if mode != self.mode && mode != 0 {
            self.envelope = FULL;
        }
        self.mode = mode;
    }

    /// A scan line ended.
    pub fn line(&mut self) {
        self.lines = self.lines.wrapping_add(1);
    }

    /// The chosen signal's level now.
    fn level(&self) -> bool {
        match self.mode {
            1 => self.lines & 0x08 != 0,
            2 => self.lines & 0x10 != 0,
            3 => self.lines & 0xa0 == 0xa0,
            _ => false,
        }
    }

    /// The volume now (tests).
    pub fn volume(&self) -> u32 {
        if self.mode == 0 {
            0
        } else {
            self.envelope >> 16
        }
    }

    /// One sample (every 16 clock periods); the host's sample when one is
    /// due.
    pub fn sample(&mut self) -> Option<i16> {
        let volume = self.volume() as i32;
        let v = match (self.mode, self.level()) {
            (0, _) => 0,
            (_, true) => volume,
            (_, false) => -volume,
        };
        let decay = if self.pal { DECAY_PAL } else { DECAY_NTSC };
        self.envelope = ((u64::from(self.envelope) * decay) >> 32) as u32;
        self.out.push(v)
    }

    pub fn save(&self, w: &mut StateWriter) {
        w.chunk(*b"CHFS", 1, |w| {
            w.u8(self.mode);
            w.u32(self.envelope);
            w.u32(self.lines);
            self.out.save(w);
        });
    }

    pub fn load(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let (_, mut c) = r.chunk(*b"CHFS", 1)?;
        let mut n = self.clone();
        n.mode = c.u8()? & 3;
        n.envelope = c.u32()?.min(FULL);
        n.lines = c.u32()?;
        n.out.load(&mut c)?;
        *self = n;
        Ok(())
    }
}
