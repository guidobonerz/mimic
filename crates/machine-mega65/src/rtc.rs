//! The real-time clock at `$FFD7110` and its non-volatile RAM.
//!
//! `$FFD7110` seconds, `$FFD7111` minutes, `$FFD7112` hours (bit 7: 24-hour
//! mode, bit 5 PM in the 12-hour one), `$FFD7113` day, `$FFD7114` month,
//! `$FFD7115` year since 2000, all BCD, `$FFD7116` the day of the week
//! (0–6, 0 = Sunday); `$FFD7118` bit 6 allows writing the time (WRTC of the
//! R3 board's ISL12020M); `$FFD7140`–`$FFD717F` 64 bytes of NVRAM.
//!
//! The clock starts at 2000-01-01 (option `rtc`: another time, or "host"
//! for the host's) and runs on emulated time, so runs repeat exactly; it
//! moves in steps of a field. Clock and NVRAM survive a reset and are in
//! the savestate, not in a file.
//!
//! Sources: the `@IO` lines of the MEGA65 core's `mega65r3_i2c.vhdl` (the
//! register addresses); Renesas, *ISL12020M* data sheet (the hours' MIL and
//! PM bits, WRTC, the weekday).

use mimic_core::{StateError, StateReader, StateWriter};

/// `$FFD7100`: the first address of the block.
pub const BASE: u32 = 0x0ffd_7100;
pub const LEN: u32 = 0x80;
const SECONDS_PER_DAY: u64 = 86_400;
/// 2000 to 2099.
const DAYS: u64 = 36_525;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rtc {
    /// Seconds since 2000-01-01 00:00.
    seconds: u64,
    /// Master clocks of the second begun.
    clocks: u32,
    /// The hours' register shows 24-hour time.
    h24: bool,
    /// `$FFD7118`: the control register (WRTC).
    control: u8,
    pub nvram: [u8; 64],
}

impl Default for Rtc {
    fn default() -> Self {
        Self::new(0)
    }
}

fn bcd(v: u64) -> u8 {
    (((v / 10) << 4) | (v % 10)) as u8
}

fn from_bcd(v: u8) -> u64 {
    u64::from(v >> 4) * 10 + u64::from(v & 15)
}

fn month_days(year: u64, month: u64) -> u64 {
    match month {
        2 if year.is_multiple_of(4) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Seconds since 2000-01-01; values out of range are brought into it.
fn seconds(year: u64, month: u64, day: u64, time: u64) -> u64 {
    let (year, month) = (year % 100, month.clamp(1, 12));
    let days = year * 365
        + year.div_ceil(4)
        + (1..month).map(|m| month_days(year, m)).sum::<u64>()
        + day.clamp(1, month_days(year, month))
        - 1;
    days * SECONDS_PER_DAY + time
}

/// `YYYY-MM-DD` with an optional `THH:MM[:SS]`, as seconds since 2000.
pub fn parse(s: &str) -> Option<u64> {
    let (date, time) = s.split_once(['T', ' ']).unwrap_or((s, "00:00"));
    let numbers = |s: &str, sep| -> Option<Vec<u64>> {
        s.split(sep).map(|p| p.parse::<u64>().ok()).collect()
    };
    let (d, t) = (numbers(date, '-')?, numbers(time, ':')?);
    let (&[year, month, day], &[h, m, ..]) = (d.as_slice(), t.as_slice()) else {
        return None;
    };
    let s = t.get(2).copied().unwrap_or(0);
    let ok = (2000..2100).contains(&year)
        && (1..=12).contains(&month)
        && (1..=month_days(year, month)).contains(&day)
        && h < 24
        && m < 60
        && s < 60
        && t.len() <= 3;
    ok.then(|| seconds(year - 2000, month, day, h * 3600 + m * 60 + s))
}

impl Rtc {
    pub fn new(seconds: u64) -> Self {
        Self {
            seconds: seconds % (DAYS * SECONDS_PER_DAY),
            clocks: 0,
            h24: true,
            control: 0,
            nvram: [0; 64],
        }
    }

    /// Set the time (seconds since 2000-01-01).
    pub fn set(&mut self, seconds: u64) {
        self.seconds = seconds % (DAYS * SECONDS_PER_DAY);
        self.clocks = 0;
    }

    /// `clocks` master clocks passed.
    pub fn advance(&mut self, clocks: u32) {
        self.clocks += clocks;
        while self.clocks >= crate::MASTER_HZ {
            self.clocks -= crate::MASTER_HZ;
            self.set_keeping(self.seconds + 1);
        }
    }

    fn set_keeping(&mut self, seconds: u64) {
        self.seconds = seconds % (DAYS * SECONDS_PER_DAY);
    }

    /// Year since 2000, month, day.
    fn date(&self) -> (u64, u64, u64) {
        let mut days = self.seconds / SECONDS_PER_DAY;
        let mut year = 0;
        loop {
            let n = if year % 4 == 0 { 366 } else { 365 };
            if days < n {
                break;
            }
            days -= n;
            year += 1;
        }
        let mut month = 1;
        while days >= month_days(year, month) {
            days -= month_days(year, month);
            month += 1;
        }
        (year, month, days + 1)
    }

    /// The byte at `$FFD7100` + `offset`.
    pub fn peek(&self, offset: u8) -> u8 {
        let time = self.seconds % SECONDS_PER_DAY;
        match offset {
            0x10 => bcd(time % 60),
            0x11 => bcd(time / 60 % 60),
            0x12 => {
                let h = time / 3600;
                if self.h24 {
                    0x80 | bcd(h)
                } else {
                    bcd((h + 11) % 12 + 1) | if h >= 12 { 0x20 } else { 0 }
                }
            }
            0x13 => bcd(self.date().2),
            0x14 => bcd(self.date().1),
            0x15 => bcd(self.date().0),
            // 2000-01-01 was a Saturday.
            0x16 => ((self.seconds / SECONDS_PER_DAY + 6) % 7) as u8,
            0x18 => self.control,
            0x40..=0x7f => self.nvram[usize::from(offset - 0x40)],
            _ => 0,
        }
    }

    pub fn write(&mut self, offset: u8, v: u8) {
        match offset {
            0x10..=0x15 if self.control & 0x40 != 0 => {
                let time = self.seconds % SECONDS_PER_DAY;
                let (mut h, mut m, mut s) = (time / 3600, time / 60 % 60, time % 60);
                let (mut year, mut month, mut day) = self.date();
                match offset {
                    0x10 => {
                        s = from_bcd(v & 0x7f).min(59);
                        self.clocks = 0;
                    }
                    0x11 => m = from_bcd(v & 0x7f).min(59),
                    0x12 => {
                        self.h24 = v & 0x80 != 0;
                        h = if self.h24 {
                            from_bcd(v & 0x3f).min(23)
                        } else {
                            from_bcd(v & 0x1f) % 12 + if v & 0x20 != 0 { 12 } else { 0 }
                        };
                    }
                    0x13 => day = from_bcd(v & 0x3f),
                    0x14 => month = from_bcd(v & 0x1f),
                    _ => year = from_bcd(v),
                }
                self.set_keeping(seconds(year, month, day, h * 3600 + m * 60 + s));
            }
            0x18 => self.control = v,
            0x40..=0x7f => self.nvram[usize::from(offset - 0x40)] = v,
            _ => {}
        }
    }

    pub fn save(&self, w: &mut StateWriter) {
        w.u64(self.seconds);
        w.u32(self.clocks);
        w.bool(self.h24);
        w.u8(self.control);
        w.raw(&self.nvram);
    }

    pub fn load(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let mut t = Self::new(r.u64()?);
        t.clocks = r.u32()? % crate::MASTER_HZ;
        t.h24 = r.bool()?;
        t.control = r.u8()?;
        r.raw_into(&mut t.nvram)?;
        *self = t;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regs(r: &Rtc) -> [u8; 7] {
        std::array::from_fn(|i| r.peek(0x10 + i as u8))
    }

    #[test]
    fn the_clock_carries_into_the_next_year() {
        let mut r = Rtc::new(parse("2026-12-31T23:59:59").unwrap());
        // A Thursday.
        assert_eq!(regs(&r), [0x59, 0x59, 0xa3, 0x31, 0x12, 0x26, 4]);
        r.advance(crate::MASTER_HZ - 1);
        assert_eq!(r.peek(0x10), 0x59);
        r.advance(1);
        assert_eq!(regs(&r), [0, 0, 0x80, 1, 1, 0x27, 5]);
        assert_eq!(parse("2026-02-29"), None);
        assert_eq!(parse("2028-02-29 12:30"), parse("2028-02-29T12:30:00"));
    }

    #[test]
    fn writing_needs_wrtc() {
        let mut r = Rtc::default();
        r.write(0x11, 0x45);
        assert_eq!(r.peek(0x11), 0);
        r.write(0x18, 0x40);
        r.write(0x11, 0x45);
        r.write(0x12, 0x25); // 5 PM
        r.write(0x15, 0x28);
        r.write(0x14, 0x02);
        r.write(0x13, 0x29);
        assert_eq!(regs(&r)[1..6], [0x45, 0x25, 0x29, 0x02, 0x28]);
        r.write(0x7f, 0xab);
        let mut w = StateWriter::new();
        r.save(&mut w);
        let bytes = w.into_bytes();
        let mut back = Rtc::default();
        back.load(&mut StateReader::new(&bytes)).unwrap();
        assert_eq!(back, r);
    }
}
