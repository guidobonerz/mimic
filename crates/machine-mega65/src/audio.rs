//! Audio DMA (four sample channels in the 45GS02) and the audio mixer.
//!
//! **Channels** at `$D720`, `$D730`, `$D740`, `$D750`, 16 registers each:
//! `+0` control (bit 7 on, 6 loop, 5 samples are unsigned, 4 the built-in
//! sine wave, 3 stopped, 2 a sample is there (read only), 1–0 the width: 0
//! the low nybble, 1 the high nybble, 2 a byte, 3 two bytes low first),
//! `+1`–`+3` loop address, `+4`–`+6` frequency, `+7`/`+8` the low 16 bits
//! of the address after the last byte, `+9` volume, `+A`–`+C` the address
//! now, `+D`–`+F` the frequency counter now (these two are taken over by
//! the write of their last byte). Every master clock adds the frequency to
//! the 24-bit counter; when it overflows, the next sample is due. (The guide
//! calls bit 5 "signed"; the core inverts the sign bit when it is set, and
//! programs use it for unsigned samples.)
//!
//! **Stopping.** Whenever the address's low 16 bits are the end address, a
//! looping channel goes to its loop address, another one stops: bit 3 is set
//! and holds bit 7 at 0 until a write to `+0` clears it.
//!
//! **Output.** Channels 0 and 1 play left, 2 and 3 right, with a second
//! volume for the other side at `$D71C`–`$D71F`. `$D712` bit 1 swaps the
//! sides, bit 0 is the saturation. As in the core it looks at the first two
//! channels of a side only, and an overflow gives silence (0 or −1), not
//! full level. `$D711` bit 7 puts the channels in the place of the digital
//! audio registers `$D6F8`–`$D6FB`; they run without it as well.
//!
//! **Mixer.** `$D6F4` selects a byte, `$D6F5` is it: for each of 8 outputs
//! (`$20` apart) a 16-bit coefficient for each source. Here are the outputs
//! 0 and 1 (the speakers and HDMI, left and right) with the sources left
//! SIDs, right SIDs (0, 1) and digital audio left, right (8, 9); the
//! coefficient of source 15 is the output's master volume. The hypervisor
//! sets them to `$BEBE` for the same side, `$4040` for the other, `$FFFF`
//! for the master.
//!
//! Simplified: the channels advance once in a 1 MHz cycle (the counters are
//! exact, the fetches up to a microsecond late); fetches take no time from
//! the CPU or the DMAgic, and a loop without idle bus cycles does not starve
//! them. As in the core they need the CPU at 40 MHz. NOMIX (`$D711` bit 4)
//! changes nothing: it concerns the headphone jack, not HDMI. Not built: the
//! mixer's read-back (`$D6FC`/`$D6FD`), its other sources and outputs.
//!
//! Sources: the MEGA65 user guide, `appendix-dmagic.tex` ("Audio DMA"); read
//! for facts: the MEGA65 core's `gs4510.vhdl`, `audio_mixer.vhdl`,
//! `audio_complex.vhdl`, `sdcardio.vhdl`, the hypervisor's `audiomix.asm`
//! (the coefficients), mega65-tools' `modplay.c` (bit 5's use).

use mimic_core::{StateError, StateReader, StateWriter};

const ON: u8 = 0x80;
const LOOP: u8 = 0x40;
const UNSIGNED: u8 = 0x20;
const SINE: u8 = 0x10;
const STOPPED: u8 = 0x08;

/// A quarter of the built-in sine wave (32 samples a period), from 0 to the
/// peak; the negative half lies one lower, except its peak.
const QUARTER: [i8; 9] = [0, 24, 48, 70, 89, 105, 117, 124, 127];

fn sine(i: u32) -> i8 {
    let i = (i & 31) as usize;
    let v = QUARTER[if i & 15 <= 8 { i & 15 } else { 16 - (i & 15) }];
    match i {
        0..=16 => v,
        _ => (-v - 1).max(-127),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Channel {
    /// Bits 7–3 and 1–0 of the control register.
    control: u8,
    pub base: u32,
    pub freq: u32,
    pub top: u16,
    pub volume: u8,
    pub addr: u32,
    addr_set: u32,
    count: u32,
    count_set: u32,
    /// A sample is due that the CPU's speed holds back.
    pending: bool,
    valid: bool,
    value: i16,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            // The address is at the end (0), so the channel has stopped.
            control: STOPPED,
            base: 0x05_0000,
            freq: 0,
            top: 0,
            volume: 0,
            addr: 0x05_0000,
            addr_set: 0,
            count: 0,
            count_set: 0,
            pending: false,
            valid: false,
            value: 0,
        }
    }
}

/// Byte `n` of `r`.
fn byte(r: u32, n: u8) -> u8 {
    (r >> (8 * n)) as u8
}

fn set_byte(r: &mut u32, n: u8, v: u8) {
    *r = *r & !(0xff << (8 * n)) | u32::from(v) << (8 * n);
}

impl Channel {
    pub fn read(&self, reg: u8) -> u8 {
        match reg & 15 {
            0 => self.control | u8::from(self.valid) << 2,
            r @ 1..=3 => byte(self.base, r - 1),
            r @ 4..=6 => byte(self.freq, r - 4),
            7 => self.top as u8,
            8 => (self.top >> 8) as u8,
            9 => self.volume,
            r @ 10..=12 => byte(self.addr, r - 10),
            r => byte(self.count, r - 13),
        }
    }

    fn write(&mut self, reg: u8, v: u8) {
        match reg & 15 {
            0 => self.control = v & !4,
            r @ 1..=3 => set_byte(&mut self.base, r - 1, v),
            r @ 4..=6 => set_byte(&mut self.freq, r - 4, v),
            7 => self.top = self.top & 0xff00 | u16::from(v),
            8 => self.top = self.top & 0x00ff | u16::from(v) << 8,
            9 => self.volume = v,
            r @ 10..=12 => {
                set_byte(&mut self.addr_set, r - 10, v);
                if r == 12 {
                    self.addr = self.addr_set;
                }
            }
            r => {
                set_byte(&mut self.count_set, r - 13, v);
                if r == 15 {
                    self.count = self.count_set;
                }
            }
        }
        self.check_end();
    }

    fn check_end(&mut self) {
        if self.addr as u16 == self.top {
            if self.control & LOOP != 0 {
                self.addr = self.base;
            } else {
                self.control |= STOPPED;
            }
        }
        if self.control & STOPPED != 0 {
            self.control &= !ON;
        }
    }

    fn step_addr(&mut self) {
        self.addr = (self.addr + 1) & 0xff_ffff;
        self.check_end();
    }

    /// Fetch the next sample from chip RAM.
    fn fetch(&mut self, chip: &[u8]) {
        let next = |c: &mut Self| {
            let v = chip.get(c.addr as usize).copied().unwrap_or(0);
            c.step_addr();
            v
        };
        let mut low = self.value as u8;
        let high = match self.control & 3 {
            0 => {
                low = 0;
                next(self) << 4
            }
            1 => {
                low = 0;
                next(self) & 0xf0
            }
            2 => next(self),
            _ => {
                low = next(self);
                next(self)
            }
        };
        let sign = if self.control & UNSIGNED != 0 {
            0x80
        } else {
            0
        };
        self.value = i16::from_le_bytes([low, high ^ sign]);
        self.valid = true;
    }

    /// `clocks` master clocks on; `fetches` while the CPU leaves the bus.
    fn run(&mut self, clocks: u32, fetches: bool, chip: &[u8]) {
        if self.control & ON != 0 {
            let sum = u64::from(self.count) + u64::from(self.freq) * u64::from(clocks);
            self.count = sum as u32 & 0xff_ffff;
            for _ in 0..sum >> 24 {
                if self.control & ON == 0 {
                    break;
                }
                if self.control & SINE != 0 {
                    let v = sine(self.addr);
                    self.value = i16::from_le_bytes([v as u8; 2]);
                    self.valid = true;
                    self.step_addr();
                } else if fetches {
                    self.pending = false;
                    self.fetch(chip);
                } else {
                    self.pending = true;
                }
            }
        }
        if self.pending && fetches {
            self.pending = false;
            self.fetch(chip);
        }
    }

    /// The sample at volume `v`.
    fn at(&self, v: u8) -> i16 {
        ((i32::from(self.value) * i32::from(v)) >> 8) as i16
    }
}

#[derive(Clone, Debug)]
pub struct Audio {
    pub channels: [Channel; 4],
    /// The mixer's coefficients, low byte first.
    mixer: [u8; 256],
    /// Master clocks × 1 MHz cycles a line not yet given to the channels.
    rest: u32,
}

impl Default for Audio {
    fn default() -> Self {
        let mut mixer = [0; 256];
        for out in 0..2 {
            let m = &mut mixer[0x20 * out..][..0x20];
            m[0x1e..].fill(0xff);
            for source in [0, 8] {
                m[2 * (source + out)..][..2].fill(0xbe);
                m[2 * (source + 1 - out)..][..2].fill(0x40);
            }
        }
        Self {
            channels: [Channel::default(); 4],
            mixer,
            rest: 0,
        }
    }
}

impl Audio {
    /// `$D720`–`$D75F`, `reg` from `$D720`.
    pub fn read(&self, reg: u16) -> u8 {
        self.channels[usize::from(reg >> 4 & 3)].read(reg as u8)
    }

    pub fn write(&mut self, reg: u16, v: u8) {
        self.channels[usize::from(reg >> 4 & 3)].write(reg as u8, v);
    }

    pub fn mixer_read(&self, select: u8) -> u8 {
        self.mixer[usize::from(select)]
    }

    pub fn mixer_write(&mut self, select: u8, v: u8) {
        self.mixer[usize::from(select)] = v;
    }

    /// A reset of the CPU turns the channels off.
    pub fn reset(&mut self) {
        for c in &mut self.channels {
            c.control &= !ON;
        }
    }

    /// Something may move: a channel is on or waits for its sample.
    pub fn active(&self) -> bool {
        self.channels
            .iter()
            .any(|c| c.control & ON != 0 || c.pending)
    }

    /// A sample waits for the CPU to run at 40 MHz (`$D711` bit 6).
    pub fn blocked(&self) -> bool {
        self.channels.iter().any(|c| c.pending)
    }

    /// One 1 MHz cycle, of which `slow` make a line of `line_clocks`.
    pub fn clock(&mut self, line_clocks: u32, slow: u32, fetches: bool, chip: &[u8]) {
        self.rest += line_clocks;
        let clocks = self.rest / slow;
        self.rest %= slow;
        for c in &mut self.channels {
            c.run(clocks, fetches, chip);
        }
    }

    /// Left and right with their overflow flags; `other` are the volumes on
    /// the other side (`$D71C`–`$D71F`), `mode` is `$D712`.
    pub fn output(&self, other: [u8; 4], mode: u8) -> [(i16, bool); 2] {
        let c = &self.channels;
        let own = |i: usize| {
            if c[i].control & ON != 0 {
                c[i].at(c[i].volume)
            } else {
                0
            }
        };
        let side = |a: usize, b: usize| {
            let (x, y) = (own(a), own(b));
            let across = [a ^ 2, b ^ 2].map(|i| c[i].at(other[i]));
            let sum = x
                .wrapping_add(y)
                .wrapping_add(across[0])
                .wrapping_add(across[1]);
            let over = (x < 0) == (y < 0) && (sum < 0) != (x < 0);
            match over && mode & 1 != 0 {
                true => (if x < 0 { -1 } else { 0 }, over),
                false => (sum, over),
            }
        };
        [side(0, 1), side(2, 3)]
    }

    /// The mixer's outputs 0 and 1 from the left and right SIDs and the
    /// digital audio.
    pub fn mix(&self, sid: [i32; 2], pcm: [i16; 2]) -> [i32; 2] {
        [0, 0x20].map(|out| {
            let scale = |v: i32, source: usize| {
                let at = out + 2 * source;
                let k = u16::from_le_bytes([self.mixer[at], self.mixer[at + 1]]);
                ((i64::from(v) * i64::from(k)) >> 16) as i32
            };
            let sum = scale(sid[0], 0)
                + scale(sid[1], 1)
                + scale(pcm[0].into(), 8)
                + scale(pcm[1].into(), 9);
            scale(sum, 15)
        })
    }

    pub fn save(&self, w: &mut StateWriter) {
        for c in &self.channels {
            w.u8(c.control);
            w.u32(c.base);
            w.u32(c.freq);
            w.u16(c.top);
            w.u8(c.volume);
            w.u32(c.addr);
            w.u32(c.addr_set);
            w.u32(c.count);
            w.u32(c.count_set);
            w.bool(c.pending);
            w.bool(c.valid);
            w.u16(c.value as u16);
        }
        w.raw(&self.mixer);
        w.u32(self.rest);
    }

    pub fn load(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let long = |r: &mut StateReader<'_>| r.u32().map(|v| v & 0xff_ffff);
        for c in &mut self.channels {
            *c = Channel {
                control: r.u8()? & !4,
                base: long(r)?,
                freq: long(r)?,
                top: r.u16()?,
                volume: r.u8()?,
                addr: long(r)?,
                addr_set: long(r)?,
                count: long(r)?,
                count_set: long(r)?,
                pending: r.bool()?,
                valid: r.bool()?,
                value: r.u16()? as i16,
            };
        }
        r.raw_into(&mut self.mixer)?;
        // Below the 1 MHz cycles of a line.
        self.rest = r.u32()?.min(0xff);
        Ok(())
    }
}
