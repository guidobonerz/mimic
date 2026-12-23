//! The DMAgic (F018-compatible DMA controller, part of the 45GS02 on the
//! MEGA65).
//!
//! **Registers** (`$D700`–`$D70F`, C65 and MEGA65 personalities): `$D700`
//! list address LSB and trigger (F018 list), `$D701` MSB, `$D702` bank
//! (bits 16–22; writing it clears `$D704`), `$D703` bit 0 F018B format,
//! bit 1 no wrap at megabyte boundaries, `$D704` megabyte (bits 20–27),
//! `$D705` LSB and trigger of an enhanced job (list at the 28-bit
//! address), `$D706` the same with the list in the CPU's memory map,
//! `$D707` an enhanced job inline after the instruction (PC continues
//! after the list), `$D70E` LSB without trigger.
//!
//! **Lists.** F018: command, count (16 bits, 0 = 65536), source (16 bits,
//! bank and flags), destination (the same), modulo; F018B adds the
//! command's high byte before the modulo. Command bits 0–1 the operation
//! (copy, fill), 2 chain. Bank and flags: bits 0–3 the bank, 7 I/O visible
//! at `$D000`–`$DFFF` (of any bank); in an F018 list bit 4 holds the
//! address and 6 counts down, in an F018B list bits 4–6 add to the
//! megabyte, and the command has the directions (bit 4 the source, 5 the
//! destination) and the holds (bits 9 and 11). Fill takes the source's low
//! byte as the value.
//!
//! **Not in the hardware** either: modulo and XY addressing (the fields are
//! read and ignored), mix and swap (the job does nothing and ends the
//! chain), yielding to interrupts.
//!
//! **Options.** An enhanced job begins with tokens up to `$00`: `$06`/`$07`
//! transparency off/on, `$0A`/`$0B` the F018/F018B format, `$80`/`$81` the
//! source/destination megabyte, `$82`–`$85` the source/destination step
//! (fraction, whole bytes: scaled textures), `$86` the transparent value
//! (copies only), `$87`–`$8F` and `$97`–`$9F` line mode for the destination
//! and the source, `$90` bits 16–23 of the length (for one job); unknown
//! tokens (with an argument when bit 7 is set) are skipped. Options hold
//! through a chain and are reset after its last job.
//!
//! **Line mode** (`Line`) walks over full-colour characters, 8 × 8 pixels
//! of a byte: each step one pixel along the major axis (`$8F` bit 6: Y),
//! and when adding the slope (`$8B`/`$8C`) to the fraction (`$8D`/`$8E`)
//! carries, one along the minor (bit 5: down); leaving a cell adds the
//! offsets `$87`–`$8A`. Three details of the core are kept: the carry is
//! seen a step late; a filled line's (and a copy's source's) major axis
//! waits two steps, so the first pixel is written three times; the Y
//! offset is added only where address bit 6 is 0.
//!
//! **Time.** The CPU waits until the job is done: a master clock a byte to
//! fill, two to copy and two more a copy job; a clock for each byte of the
//! list and the options and two more a job; plus the waits for attic RAM
//! ([`crate::attic`]).
//!
//! Audio DMA is in [`crate::audio`]. Not yet: the options for the floppy's
//! raw flux (`$0D`–`$0F`), the SID (`$10`) and the spiral (`$53`).
//!
//! Sources: the MEGA65 user guide, `appendix-dmagic.tex`; the MEGA65
//! core's `gs4510.vhdl`, read for facts (which list bits count, the line
//! mode's order of steps, the cycles). The implementation is this project's
//! own.

use cpu_45gs02::{Map, ADDR_MASK};

use crate::board::Board;

/// How a job was started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// `$D700`: an F018/F018B list without options.
    F018,
    /// `$D705`: enhanced, the list at its 28-bit address.
    Enhanced,
    /// `$D706`: enhanced, the list in the CPU's map.
    Mapped,
    /// `$D707`: enhanced, the list after the instruction.
    Inline,
}

/// Line mode of one end (the destination's options `$87`–`$8F`, the
/// source's `$97`–`$9F`) with its running state, which goes on through a
/// chain.
#[derive(Clone, Copy, Debug, Default)]
struct Line {
    on: bool,
    /// The major axis is Y.
    y_major: bool,
    /// The minor axis counts down.
    negative: bool,
    /// Added when the X or Y step leaves an 8 × 8 cell.
    x8: u16,
    y8: u16,
    slope: u16,
    /// 16 bits of fraction and a carry bit, compared with `carry`.
    frac: u32,
    carry: bool,
    /// Steps the major axis still waits: a shift register, as `$8F` sets it.
    skip: u8,
}

impl Line {
    /// Option `n` (0 the X offset's LSB … 7 the fraction's MSB, 8 the mode).
    fn option(&mut self, n: u8, v: u8) {
        let set = |r: &mut u16, high: bool| {
            let mut b = r.to_le_bytes();
            b[usize::from(high)] = v;
            *r = u16::from_le_bytes(b);
        };
        let high = n & 1 != 0;
        match n {
            0 | 1 => set(&mut self.x8, high),
            2 | 3 => set(&mut self.y8, high),
            4 | 5 => set(&mut self.slope, high),
            6 | 7 => {
                let mut f = self.frac as u16;
                set(&mut f, high);
                self.frac = self.frac & 0x1_0000 | u32::from(f);
            }
            _ => {
                self.on = v & 0x80 != 0;
                self.y_major = v & 0x40 != 0;
                self.negative = v & 0x20 != 0;
                self.skip = if self.on { 3 } else { 0 };
            }
        }
    }

    /// One pixel on from byte address `a`: how far the address moves.
    fn step(&mut self, a: u64, skip: u8) -> i64 {
        // The carry of the additions before this one.
        let carry = self.frac & 0x1_0000 != 0;
        let minor = carry != self.carry;
        self.carry = carry;
        self.frac = (self.frac + u32::from(self.slope)) & 0x1_ffff;
        let major = skip & 3 == 0;
        let (x, y) = if self.y_major {
            (minor, major)
        } else {
            (major, minor)
        };
        let (x_neg, y_neg) = (
            self.y_major && self.negative,
            !self.y_major && self.negative,
        );
        let mut by = 0;
        if x {
            let edge = a & 7 == if x_neg { 0 } else { 7 };
            let d = 1 + if edge { i64::from(self.x8) } else { 0 };
            by += if x_neg { -d } else { d };
        }
        if y {
            // The core compares one address bit too many (bit 6): only a
            // cell where it is 0 has a bottom or top edge here.
            let edge = a >> 3 & 15 == if y_neg { 0 } else { 7 };
            let d = 8 + if edge { i64::from(self.y8) } else { 0 };
            by += if y_neg { -d } else { d };
        }
        by
    }
}

/// Options of an enhanced job.
#[derive(Clone, Copy, Debug)]
struct Options {
    f018b: bool,
    src_mb: u8,
    dst_mb: u8,
    src_step: u16,
    dst_step: u16,
    use_transparent: bool,
    transparent: u8,
    /// Bits 16–23 of the next job's length.
    count_high: u8,
    src_line: Line,
    dst_line: Line,
}

impl Options {
    fn new(f018b: bool) -> Self {
        Self {
            f018b,
            src_mb: 0,
            dst_mb: 0,
            src_step: 0x100,
            dst_step: 0x100,
            use_transparent: false,
            transparent: 0,
            count_high: 0,
            src_line: Line::default(),
            dst_line: Line::default(),
        }
    }

    fn with_argument(&mut self, token: u8, v: u8) {
        let low = |r: u16| (r & 0xff00) | u16::from(v);
        let high = |r: u16| (r & 0x00ff) | u16::from(v) << 8;
        match token {
            0x80 => self.src_mb = v,
            0x81 => self.dst_mb = v,
            0x82 => self.src_step = low(self.src_step),
            0x83 => self.src_step = high(self.src_step),
            0x84 => self.dst_step = low(self.dst_step),
            0x85 => self.dst_step = high(self.dst_step),
            0x86 => self.transparent = v,
            0x87..=0x8f => self.dst_line.option(token - 0x87, v),
            0x90 => self.count_high = v,
            0x97..=0x9f => self.src_line.option(token - 0x97, v),
            _ => {}
        }
    }
}

/// Where the list bytes come from.
enum ListSource<'a> {
    Flat(u32),
    Cpu(&'a Map, u16),
}

impl ListSource<'_> {
    fn next(&mut self, b: &mut Board) -> u8 {
        match self {
            ListSource::Flat(a) => {
                let v = b.read(*a & ADDR_MASK);
                *a = a.wrapping_add(1);
                v
            }
            ListSource::Cpu(map, pc) => {
                let v = b.read(map.translate(*pc));
                *pc = pc.wrapping_add(1);
                v
            }
        }
    }
}

/// One end of a transfer.
#[derive(Clone, Copy, Debug)]
struct End {
    /// Address in 1/256 bytes: 28 bits and 8 of fraction.
    pos: u64,
    hold: bool,
    down: bool,
    io: bool,
    step: u16,
    /// Steps carry into the megabyte (`$D703` bit 1).
    no_wrap: bool,
}

const POS_MASK: u64 = 0xf_ffff_ffff;
/// Within a megabyte.
const MB_MASK: u64 = 0x0fff_ffff;

impl End {
    /// The bus address now: I/O for `$xDxxx` with the I/O flag.
    fn addr(&self, b: &Board) -> u32 {
        let a = (self.pos >> 8) as u32;
        if self.io && a & 0xf000 == 0xd000 {
            // The I/O area in the personality now.
            0x0ffd_0000 | (u32::from(b.vic.personality.index()) << 12) | (a & 0x0fff)
        } else {
            a & ADDR_MASK
        }
    }

    fn advance(&mut self, line: &mut Line, skip: u8) {
        if line.on {
            let by = line.step(self.pos >> 8, skip) * 256;
            self.pos = self.pos.wrapping_add_signed(by) & POS_MASK;
        } else if !self.hold {
            let s = u64::from(self.step);
            let to = if self.down {
                self.pos.wrapping_sub(s)
            } else {
                self.pos.wrapping_add(s)
            };
            let mask = if self.no_wrap { POS_MASK } else { MB_MASK };
            self.pos = self.pos & !mask & POS_MASK | to & mask;
        }
    }
}

/// Bytes one start may move at most: a runaway chain in guest memory ends
/// there (over a second and a half of the machine's time).
const MAX_BYTES: u32 = 1 << 26;

/// Run a job (and its chain); the master clocks it takes. `pc` is the CPU's
/// PC for inline jobs (moved past the list).
pub fn run(b: &mut Board, trigger: Trigger, map: &Map, pc: &mut u16) -> u32 {
    let regs = &b.devices[0x100..0x110];
    let list_addr = (u32::from(regs[4]) << 20)
        | (u32::from(regs[2] & 0x7f) << 16)
        | (u32::from(regs[1]) << 8)
        | u32::from(regs[0]);
    let f018b = regs[3] & 1 != 0;
    let no_wrap = regs[3] & 2 != 0;
    let mut src = match trigger {
        Trigger::F018 | Trigger::Enhanced => ListSource::Flat(list_addr),
        Trigger::Mapped => ListSource::Cpu(map, list_addr as u16),
        Trigger::Inline => ListSource::Cpu(map, *pc),
    };
    let enhanced = trigger != Trigger::F018;
    let mut opts = Options::new(f018b);
    let mut clocks = 0u32;
    let mut left = MAX_BYTES;
    // A chain of jobs that move little ends here.
    for _ in 0..0x1_0000 {
        // The start and the last look at the list.
        clocks += 2;
        let mut options_end = false;
        while enhanced && !options_end {
            let t = src.next(b);
            clocks += 1;
            match t {
                0x00 => options_end = true,
                0x06 => opts.use_transparent = false,
                0x07 => opts.use_transparent = true,
                0x0a => opts.f018b = false,
                0x0b => opts.f018b = true,
                _ if t & 0x80 != 0 => {
                    let arg = src.next(b);
                    clocks += 1;
                    opts.with_argument(t, arg);
                }
                _ => {}
            }
            // A list address in empty memory reads as tokens without end.
            if clocks > MAX_BYTES {
                return clocks;
            }
        }
        let mut byte = || src.next(b);
        let cmd_lo = byte();
        let count = u16::from_le_bytes([byte(), byte()]);
        let s16 = u16::from_le_bytes([byte(), byte()]);
        let s_bank = byte();
        let d16 = u16::from_le_bytes([byte(), byte()]);
        let d_bank = byte();
        let cmd_hi = if opts.f018b { byte() } else { 0 };
        let _modulo = [byte(), byte()];
        clocks += if opts.f018b { 12 } else { 11 };
        let n = match u32::from(count) | u32::from(std::mem::take(&mut opts.count_high)) << 16 {
            0 => 0x1_0000,
            n => n,
        }
        .min(left);
        left -= n;
        let end = |addr16: u16, bank: u8, mb: u8, step: u16, down: bool, hold: bool| {
            // F018B: bits 4–6 of the bank add to the megabyte.
            let mb = if opts.f018b {
                mb.wrapping_add(bank >> 4 & 7)
            } else {
                mb
            };
            let a = u64::from(mb) << 20 | u64::from(bank & 0x0f) << 16 | u64::from(addr16);
            let (down, hold) = if opts.f018b {
                (down, hold)
            } else {
                (bank & 0x40 != 0, bank & 0x10 != 0)
            };
            End {
                pos: a << 8,
                hold,
                down,
                io: bank & 0x80 != 0,
                step,
                no_wrap,
            }
        };
        let mut s = end(
            s16,
            s_bank,
            opts.src_mb,
            opts.src_step,
            cmd_lo & 0x10 != 0,
            cmd_hi & 2 != 0,
        );
        let mut d = end(
            d16,
            d_bank,
            opts.dst_mb,
            opts.dst_step,
            cmd_lo & 0x20 != 0,
            cmd_hi & 8 != 0,
        );
        let (sl, dl) = (&mut opts.src_line, &mut opts.dst_line);
        match cmd_lo & 3 {
            3 => {
                let fill = s16 as u8;
                for _ in 0..n {
                    let da = d.addr(b);
                    b.write(da, fill);
                    d.advance(dl, dl.skip);
                    dl.skip = dl.skip << 1 & 3;
                    sl.skip = sl.skip << 1 & 3;
                }
                clocks += n;
            }
            0 => {
                // Each read shifts both registers, and the first write comes
                // after two reads: only the source's major axis waits.
                for _ in 0..n {
                    let sa = s.addr(b);
                    let v = b.read(sa);
                    s.advance(sl, sl.skip);
                    sl.skip = sl.skip << 1 & 3;
                    if !opts.use_transparent || v != opts.transparent {
                        let da = d.addr(b);
                        b.write(da, v);
                    }
                    d.advance(dl, 0);
                }
                // The controller reads one byte ahead of its writes.
                s.advance(sl, sl.skip);
                sl.skip = 0;
                dl.skip = 0;
                clocks += 2 * n + 2;
            }
            // Mix and swap do not exist: the job ends, and so does the chain.
            _ => break,
        }
        if cmd_lo & 4 == 0 || left == 0 {
            break;
        }
    }
    if let ListSource::Cpu(_, end) = src {
        if trigger == Trigger::Inline {
            *pc = end;
        }
    }
    clocks
}
