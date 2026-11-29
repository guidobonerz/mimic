//! ZX8301, the QL's "master chip": the display, the RAM's timing and the
//! CPU clock.
//!
//! **Control register** `$18063` (write-only; QL Technical Guide 10.3):
//! bit 1 blanks the display, bit 3 selects mode 8 (256 × 256, eight
//! colours) instead of mode 4 (512 × 256, four), bit 7 moves the screen
//! from `$20000` to `$28000`. The other bits are reserved.
//!
//! **Screen memory** (Technical Guide 10.2): 128 bytes a line, 256 lines,
//! in raster order. Each word is a high byte (even address) and a low
//! byte, the leftmost pixel in bits 7 (and 6):
//!
//! | Mode | High byte | Low byte |
//! | --- | --- | --- |
//! | 4 | G7 … G0 | R7 … R0 |
//! | 8 | G3 F3 G2 F2 G1 F1 G0 F0 | R3 B3 R2 B2 R1 B1 R0 B0 |
//!
//! In mode 4 green and blue are tied: black, red, green, white. In mode 8
//! each pixel is two dots wide, colour = G·4 + R·2 + B. **Flash** (mode 8):
//! the first pixel with F set freezes the background colour at its own and
//! the pixels after it flash between that colour and their own; the next
//! pixel with F set stops the flashing (itself shown in its own colour).
//! Flashing ends at each line's end. The phase changes every 32 frames
//! (sQLux's and jonsole's frame-count divider; no document gives the
//! rate). Whether the stopping pixel flashes too is not settled by the
//! Technical Guide's wording; here it does not.
//!
//! **Timing** (MAME's QL driver: a 15 MHz dot clock, 960 dots a line, 312
//! lines; sQLux the same): a line is [`LINE_CLOCKS`] CPU clocks (64 µs), a
//! frame [`LINES`] lines (50.08 Hz). Lines 0–255 are the picture; the
//! frame interrupt comes at [`VSYNC_LINE`] (where in the blanking it falls
//! is not documented; this placement is a choice).
//!
//! **Contention** (MAME `zx8301.h`, its "chunk based contention
//! approximation"): a line is 40 chunks of 12 CPU clocks; in the picture's
//! lines the ZX8301 owns the first 32 of them and leaves the CPU 4 clocks
//! of each, so a CPU byte access to RAM there waits for the chunk's free
//! slot (clocks 8–11). Calibrating this against a real QL is open.

use mimic_core::frame::Rgb8;

pub const WIDTH: u32 = 512;
pub const HEIGHT: u32 = 256;
pub const LINE_CLOCKS: u64 = 480;
pub const LINES: u64 = 312;
pub const FRAME_CLOCKS: u64 = LINE_CLOCKS * LINES;
/// Line whose start raises the frame interrupt.
pub const VSYNC_LINE: u64 = 256;
/// Clock in a line after which the line's screen bytes have been fetched
/// (the end of the owned chunks): the line is drawn then.
pub const FETCH_END: u64 = 32 * CHUNK;
const CHUNK: u64 = 12;
/// The CPU's slot in an owned chunk.
const FREE_SLOT: u64 = 8;
/// Frames per flash phase.
pub const FLASH_FRAMES: u64 = 32;

pub mod ctrl {
    pub const BLANK: u8 = 0x02;
    pub const MODE8: u8 = 0x08;
    pub const SCREEN2: u8 = 0x80;
}

/// The eight colours, by G·4 + R·2 + B.
pub const PALETTE: [Rgb8; 8] = {
    const fn c(g: u8, r: u8, b: u8) -> Rgb8 {
        Rgb8 {
            r: r * 255,
            g: g * 255,
            b: b * 255,
        }
    }
    [
        c(0, 0, 0),
        c(0, 0, 1),
        c(0, 1, 0),
        c(0, 1, 1),
        c(1, 0, 0),
        c(1, 0, 1),
        c(1, 1, 0),
        c(1, 1, 1),
    ]
};

/// Wait clocks for a CPU byte access to RAM starting at clock `h` of line
/// `line`.
pub fn ram_waits(line: u64, h: u64) -> u32 {
    if line >= u64::from(HEIGHT) || h >= FETCH_END {
        return 0;
    }
    let pos = h % CHUNK;
    ((FREE_SLOT + CHUNK - pos) % CHUNK) as u32
}

/// Screen RAM offset (from the bottom of RAM, `$20000`) of the screen.
pub fn base(control: u8) -> usize {
    if control & ctrl::SCREEN2 != 0 {
        0x8000
    } else {
        0
    }
}

/// Draw one line of 128 screen bytes into 512 dots (palette indices).
pub fn draw_line(control: u8, bytes: &[u8], flash_on: bool, out: &mut [u8]) {
    if control & ctrl::BLANK != 0 {
        out.fill(0);
        return;
    }
    if control & ctrl::MODE8 == 0 {
        for (w, dots) in bytes
            .as_chunks::<2>()
            .0
            .iter()
            .zip(out.as_chunks_mut::<8>().0)
        {
            let (g, r) = (w[0], w[1]);
            for (i, d) in dots.iter_mut().enumerate() {
                let bit = 7 - i;
                let gi = g >> bit & 1;
                let ri = r >> bit & 1;
                *d = match (gi, ri) {
                    (0, 0) => 0,
                    (0, _) => 2,
                    (_, 0) => 4,
                    _ => 7,
                };
            }
        }
        return;
    }
    let mut flashing = false;
    let mut background = 0u8;
    for (w, dots) in bytes
        .as_chunks::<2>()
        .0
        .iter()
        .zip(out.as_chunks_mut::<8>().0)
    {
        let (hi, lo) = (w[0], w[1]);
        for p in 0..4 {
            let shift = 6 - 2 * p;
            let g = hi >> (shift + 1) & 1;
            let f = hi >> shift & 1 != 0;
            let r = lo >> (shift + 1) & 1;
            let b = lo >> shift & 1;
            let colour = g << 2 | r << 1 | b;
            let shown = if f {
                flashing = !flashing;
                if flashing {
                    background = colour;
                }
                colour
            } else if flashing && flash_on {
                background
            } else {
                colour
            };
            dots[2 * p] = shown;
            dots[2 * p + 1] = shown;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode4_and_mode8_pixels() {
        let mut bytes = [0u8; 128];
        // Mode 4: green, red, white, black in the first four dots.
        bytes[0] = 0b1010_0000;
        bytes[1] = 0b0110_0000;
        let mut out = [9u8; 512];
        draw_line(0, &bytes, false, &mut out);
        assert_eq!(&out[..5], &[4, 2, 7, 0, 0]);
        // Mode 8: pixel 0 green, pixel 1 blue, pixel 2 red+blue.
        bytes[0] = 0b1000_0000;
        bytes[1] = 0b0001_1100;
        draw_line(ctrl::MODE8, &bytes, false, &mut out);
        assert_eq!(&out[..8], &[4, 4, 1, 1, 3, 3, 0, 0]);
        draw_line(ctrl::MODE8 | ctrl::BLANK, &bytes, false, &mut out);
        assert!(out.iter().all(|&d| d == 0));
    }

    #[test]
    fn flash_runs_between_two_flagged_pixels() {
        let mut bytes = [0u8; 128];
        // Pixel 0: red with F; pixels 1, 2: blue; pixel 3: F again, blue.
        bytes[0] = 0b0100_0001;
        bytes[1] = 0b1001_0101;
        bytes[3] = 0b0101_0101; // the next word all blue
        let mut on = [0u8; 512];
        let mut off = [0u8; 512];
        draw_line(ctrl::MODE8, &bytes, true, &mut on);
        draw_line(ctrl::MODE8, &bytes, false, &mut off);
        assert_eq!(&off[..8], &[2, 2, 1, 1, 1, 1, 1, 1]);
        assert_eq!(&on[..8], &[2, 2, 2, 2, 2, 2, 1, 1]);
        assert_eq!(&on[8..10], &[1, 1], "stopped");
    }

    #[test]
    fn contention_slots() {
        assert_eq!(ram_waits(0, 0), 8);
        assert_eq!(ram_waits(0, 8), 0);
        assert_eq!(ram_waits(0, 9), 11);
        assert_eq!(ram_waits(0, FETCH_END), 0);
        assert_eq!(ram_waits(256, 0), 0);
    }
}
