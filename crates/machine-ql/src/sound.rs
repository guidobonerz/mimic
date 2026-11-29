//! The IPC's sound: one loudspeaker line (8049 P2.1) the IPC's timer
//! interrupt flips, with the pitch stepping, wrapping, randomness and fuzz
//! of SuperBASIC's BEEP.
//!
//! **Time base**: the 8049 runs at 11 MHz, a machine cycle is 15 clocks
//! and its timer counts once every 32 machine cycles: a tick is 43.64 µs
//! (3600/11 CPU clocks of the 68008).
//!
//! **Parameters** (IPC command 10, QL Technical Guide 13.0, MT.IPCOM):
//! pitch 1, pitch 2, the interval between steps (16 bits, low byte first),
//! the duration (16 bits), a byte with the step (high nibble, signed) and
//! the wrap count (low nibble), and a byte with the randomness (high
//! nibble) and the fuzz (low nibble).
//!
//! **Each timer interrupt** (the IPC ROM at `$327`–`$421`, read in JV's
//! commented disassembly of 1997-07-15): with the sound off the line goes
//! low and the timer runs a full 256 ticks (a new sound starts at the end
//! of such a pass); with it on:
//!
//! 1. A duration other than 0 counts the half period (in ticks, plus the
//!    routine's own running time) into a 16-bit counter; once it reaches
//!    the duration the sound ends after the next keyboard scan.
//! 2. The same time counts towards the step interval; when it is reached
//!    the pitch moves by the step. Outside pitch 1 … pitch 2 (exclusive)
//!    it starts again at its end of the range as long as the wrap count
//!    allows (15: for ever), else the step changes sign. With randomness
//!    8–15 a random number masked to 1–8 bits is added to the pitch.
//! 3. The line flips; with fuzz 8–15 a masked random number is added to
//!    the pitch for this half period only; the timer is loaded with it (0
//!    means 256 ticks).
//!
//! The routine keeps an estimate of its own running time in ticks (4,
//! plus 2 with a duration, 3 for a step, 2 at the range's end, 7 for each
//! random number), which it counts into the duration and the step
//! interval; it is used here as the time the routine takes, the timer
//! being stopped meanwhile. For a plain note that gives 9 ticks over the
//! pitch (11 with a duration), so f ≈ 11457 / (pitch + 9) Hz, a few per
//! cent above the 11447 / (pitch + 10.6) usually quoted (the difference
//! would be time the routine does not count, such as the interrupt's
//! latency; not added, for want of a measurement). A duration runs long
//! by the step's costs, which the counter does not see (the BEEP manual:
//! "the length of the sound is also somewhat dependent on the pitch").
//!
//! The random generator (`$73A`): r_hi·$8D added as a 16-bit number to
//! (r_lo, r_hi) with r_hi replaced by the product's high byte, then $8B
//! added; the register the routine multiplies with as high byte is taken
//! as 0 (the IPC clears it only at reset; serial input changes it).
//!
//! Sources: JV, "IPC 8049, Sinclair QL" commented disassembly (1997),
//! <https://sinclairql.net/djw/docs/disassem/ipc8049.zip>; QL Technical
//! Guide; the SBASIC/SuperBASIC Reference Manual's BEEP page. The
//! implementation is this project's own.

use mimic_core::{StateError, StateReader, StateWriter};

/// CPU clocks per tick, times 11.
pub const TICK_CLOCKS_X11: u64 = 3600;
/// The idle timer's pass.
const IDLE_TICKS: u64 = 256;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sound {
    /// The 8 parameters ($3A–$41).
    pub params: [u8; 8],
    /// IPCSTAT bit 1.
    pub on: bool,
    /// IOSTAT bit 5: the duration is over (ends at the next scan).
    pub over: bool,
    /// The loudspeaker line (P2.1).
    pub line: bool,
    /// $42 the pitch, $43 with the step's randomness, $44 with the fuzz.
    pitch: u8,
    pitch_r: u8,
    half: u8,
    /// $45/$46 the step counter, $47/$48 the duration counter, $49 the
    /// wrap counter.
    step_count: u16,
    dur_count: u16,
    wraps: u8,
    /// The random number ($25, $26).
    pub random: u16,
    /// The next timer expiry, in 1/11 CPU clocks.
    next_x11: u64,
}

impl Sound {
    pub fn new(now: u64) -> Self {
        Self {
            next_x11: now * 11 + IDLE_TICKS * TICK_CLOCKS_X11,
            ..Self::default()
        }
    }

    /// The CPU clock of the next timer expiry.
    pub fn next_event(&self) -> u64 {
        self.next_x11.div_ceil(11)
    }

    fn step_nibble(&self) -> u8 {
        self.params[6] >> 4
    }

    /// "Choose pitch": pitch 2 while the step is negative, else pitch 1.
    fn start_pitch(&mut self) {
        self.pitch = if self.params[6] & 0x80 != 0 {
            self.params[1]
        } else {
            self.params[0]
        };
    }

    /// IPC command 10.
    pub fn start(&mut self, params: [u8; 8]) {
        self.params = params;
        self.start_pitch();
        self.pitch_r = self.pitch;
        self.half = self.pitch;
        self.step_count = 0;
        self.dur_count = 0;
        self.wraps = 0;
        self.on = true;
        self.over = false;
    }

    /// IPC command 11.
    pub fn kill(&mut self) {
        self.on = false;
    }

    /// The end of a keyboard scan: a duration that is over ends the sound.
    pub fn scan_done(&mut self) {
        if self.over {
            self.on = false;
        }
    }

    /// One step of the IPC's random generator (also IPC command 14).
    pub fn next_random(&mut self) -> u8 {
        let [lo, hi] = self.random.to_le_bytes();
        let p = u16::from(hi) * 0x8d;
        let [p_lo, p_hi] = p.to_le_bytes();
        let r = u16::from_le_bytes([lo, p_hi]).wrapping_add(u16::from(p_lo));
        self.random = r.wrapping_add(0x8b);
        self.random as u8
    }

    /// A masked random number for a nibble of 8–15 (else 0) and the
    /// routine's time for it.
    fn randomness(&mut self, nibble: u8, cost: &mut u64) -> u8 {
        if nibble & 8 == 0 {
            return 0;
        }
        *cost += 7;
        let mask = ((2u16 << (nibble & 7)) - 1) as u8;
        self.next_random() & mask
    }

    /// The timer expired at `now` (CPU clocks): run the interrupt routine.
    pub fn expire(&mut self) {
        let now_x11 = self.next_x11;
        if !self.on {
            self.line = false;
            self.over = false;
            self.next_x11 = now_x11 + IDLE_TICKS * TICK_CLOCKS_X11;
            return;
        }
        let mut cost = 4u64;
        let mut flip_only = true;
        {
            let half = if self.half == 0 { 0xff } else { self.half };
            let duration = u16::from_le_bytes([self.params[4], self.params[5]]);
            if duration != 0 {
                cost += 2;
                self.dur_count = self
                    .dur_count
                    .wrapping_add(u16::from(half))
                    .wrapping_add(cost as u16);
                if self.dur_count >= duration {
                    self.over = true;
                }
            }
            let interval = u16::from_le_bytes([self.params[2], self.params[3]]);
            self.step_count = self
                .step_count
                .wrapping_add(u16::from(half))
                .wrapping_add(cost as u16);
            if self.step_count >= interval {
                flip_only = false;
                cost += 3;
                self.step_count = 0;
                self.step(&mut cost);
            }
        }
        if !flip_only {
            let nibble = self.params[7] >> 4;
            let r = self.randomness(nibble, &mut cost);
            self.pitch_r = self.pitch.wrapping_add(r);
        }
        self.line = !self.line;
        let fuzz = self.params[7] & 15;
        let f = self.randomness(fuzz, &mut cost);
        self.half = self.pitch_r.wrapping_add(f);
        let ticks = if self.half == 0 {
            256
        } else {
            u64::from(self.half)
        };
        self.next_x11 = now_x11 + (ticks + cost) * TICK_CLOCKS_X11;
    }

    /// The pitch moves by the step; at the range's ends it wraps or turns.
    fn step(&mut self, cost: &mut u64) {
        let s = self.step_nibble();
        let delta = if s & 8 != 0 { s | 0xf0 } else { s };
        self.pitch = self.pitch.wrapping_add(delta);
        let (p1, p2) = (self.params[0], self.params[1]);
        if p1 < self.pitch && self.pitch < p2 {
            return;
        }
        *cost += 2;
        let wrap = self.params[6] & 15;
        if wrap == 15 || (wrap != 0 && self.wraps < wrap) {
            self.wraps = self.wraps.wrapping_add(1);
            self.start_pitch();
            return;
        }
        self.wraps = 0;
        let neg = s.wrapping_neg() & 15;
        self.params[6] = neg << 4 | wrap;
    }

    pub fn save(&self, w: &mut StateWriter) {
        w.chunk(*b"QSND", 1, |w| {
            w.raw(&self.params);
            w.bool(self.on);
            w.bool(self.over);
            w.bool(self.line);
            w.u8(self.pitch);
            w.u8(self.pitch_r);
            w.u8(self.half);
            w.u16(self.step_count);
            w.u16(self.dur_count);
            w.u8(self.wraps);
            w.u16(self.random);
            w.u64(self.next_x11);
        });
    }

    pub fn load(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let (_, mut c) = r.chunk(*b"QSND", 1)?;
        let mut s = Self::default();
        s.params.copy_from_slice(c.raw(8)?);
        s.on = c.bool()?;
        s.over = c.bool()?;
        s.line = c.bool()?;
        s.pitch = c.u8()?;
        s.pitch_r = c.u8()?;
        s.half = c.u8()?;
        s.step_count = c.u16()?;
        s.dur_count = c.u16()?;
        s.wraps = c.u8()?;
        s.random = c.u16()?;
        s.next_x11 = c.u64()?;
        *self = s;
        Ok(())
    }
}

/// The loudspeaker line into 48 kHz samples: each sample the mean level
/// over its time, then a high-pass of about 20 Hz (the speaker's
/// coupling).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Speaker {
    level: bool,
    /// Accumulated up to this CPU clock, times 4.
    pos_x4: u64,
    /// The current sample ends here (times 4).
    end_x4: u64,
    /// High clocks in the current sample, times 4.
    high_x4: u64,
    dc: [i32; 2],
    pub samples: Vec<i16>,
}

/// CPU clocks a 48 kHz sample takes, times 4 (156.25).
const SAMPLE_X4: u64 = 4 * crate::CPU_HZ as u64 / mimic_core::SAMPLE_RATE as u64;
const LEVEL: i32 = 9000;

impl Speaker {
    pub fn new(now: u64) -> Self {
        Self {
            pos_x4: 4 * now,
            end_x4: 4 * now + SAMPLE_X4,
            ..Self::default()
        }
    }

    /// Bring the output up to CPU clock `now`.
    pub fn run_to(&mut self, now: u64) {
        let to = 4 * now;
        while self.pos_x4 < to {
            let step_end = to.min(self.end_x4);
            if self.level {
                self.high_x4 += step_end - self.pos_x4;
            }
            self.pos_x4 = step_end;
            if self.pos_x4 == self.end_x4 {
                let v = (2 * self.high_x4 as i64 - SAMPLE_X4 as i64) * i64::from(LEVEL)
                    / SAMPLE_X4 as i64;
                let x = (v as i32) << 8;
                let [px, py] = self.dc;
                let y = x - px + ((i64::from(py) * 65_264) >> 16) as i32;
                self.dc = [x, y];
                self.samples
                    .push((y >> 8).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16);
                self.high_x4 = 0;
                self.end_x4 += SAMPLE_X4;
            }
        }
    }

    /// The line changes at `now`.
    pub fn set(&mut self, now: u64, level: bool) {
        self.run_to(now);
        self.level = level;
    }

    pub fn save(&self, w: &mut StateWriter) {
        w.chunk(*b"QSPK", 1, |w| {
            w.bool(self.level);
            w.u64(self.pos_x4);
            w.u64(self.end_x4);
            w.u64(self.high_x4);
            w.u32(self.dc[0] as u32);
            w.u32(self.dc[1] as u32);
        });
    }

    pub fn load(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let (_, mut c) = r.chunk(*b"QSPK", 1)?;
        let level = c.bool()?;
        let pos_x4 = c.u64()?;
        let end_x4 = c.u64()?;
        let high_x4 = c.u64()?;
        let dc = [c.u32()? as i32, c.u32()? as i32];
        if end_x4 < pos_x4 || end_x4 - pos_x4 > SAMPLE_X4 || high_x4 > SAMPLE_X4 {
            return Err(StateError::Invalid("ql speaker"));
        }
        *self = Self {
            level,
            pos_x4,
            end_x4,
            high_x4,
            dc,
            samples: Vec::new(),
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run the engine for `clocks` and count the line's flips.
    fn flips(s: &mut Sound, clocks: u64) -> u32 {
        let end = s.next_event() + clocks;
        let mut n = 0;
        while s.next_event() < end {
            let before = s.line;
            s.expire();
            n += u32::from(s.line != before);
        }
        n
    }

    #[test]
    fn a_plain_note_has_the_quoted_frequency() {
        let mut s = Sound::new(0);
        // Pitch 40, no duration, no steps.
        s.start([40, 0, 0, 0, 0, 0, 0, 0]);
        let n = flips(&mut s, u64::from(crate::CPU_HZ));
        let hz = f64::from(n) / 2.0;
        // The routine counts 9 ticks of its own for a plain note: 11457 /
        // 49 = 234 Hz; the quoted formula's 10.6 would be 226 Hz (time the
        // routine does not count, such as the interrupt's latency).
        let quoted = 11447.0 / (40.0 + 10.6);
        assert!((hz - 233.8).abs() < 1.0, "{hz} Hz");
        assert!(
            (hz - quoted).abs() / quoted < 0.05,
            "{hz} Hz, quoted {quoted}"
        );
    }

    #[test]
    fn the_duration_ends_the_sound_at_the_next_scan() {
        let mut s = Sound::new(0);
        // 2000 ticks: 87 ms.
        s.start([20, 0, 0, 0, 0xd0, 0x07, 0, 0]);
        let mut t = 0;
        while !s.over {
            s.expire();
            t = s.next_event();
        }
        // 87 ms nominal; the counter adds the routine's time before the
        // step's costs (6 of its 11 ticks a half period), so the note runs
        // long, as on the IPC ("the length of the sound is also somewhat
        // dependent on the pitch", the BEEP manual).
        let ms = t as f64 / f64::from(crate::CPU_HZ) * 1000.0;
        assert!((105.0..125.0).contains(&ms), "{ms} ms");
        assert!(s.on);
        s.scan_done();
        assert!(!s.on);
        s.expire();
        assert!(!s.line, "the line goes low");
    }

    #[test]
    fn steps_bounce_between_the_pitches() {
        let mut s = Sound::new(0);
        // BEEP 0,20,40,interval 0,step 2: the pitch goes 20 → 40 and back.
        s.start([20, 40, 0, 0, 0, 0, 0x20, 0]);
        let mut seen = Vec::new();
        for _ in 0..40 {
            s.expire();
            seen.push(s.pitch);
        }
        assert!(seen.contains(&38) && seen.contains(&22), "{seen:?}");
        assert!(seen.iter().all(|&p| (20..=42).contains(&p)), "{seen:?}");
    }

    #[test]
    fn the_speaker_makes_a_square_wave() {
        let mut sp = Speaker::new(0);
        for i in 0..200u64 {
            sp.set(i * 750, i % 2 == 0); // 5 kHz
        }
        sp.run_to(200 * 750);
        assert!(sp.samples.len() > 900, "{}", sp.samples.len());
        let loud = sp.samples.iter().filter(|s| s.abs() > 4000).count();
        assert!(loud > sp.samples.len() / 2);
    }
}
