//! The VIC-IV's picture, one physical line (720 visible pixels) at a time from the registers of [`crate::vic`] and the memory as it is when
//! the line is drawn (raster splits work at line precision).
//!
//! **A line.** Outside the top/bottom border positions (`$D048`, `$D04A`)
//! or with the display blanked (`$D011` bit 4) all border colour
//! (`$D020`); inside, the side borders (the internal edges the hot
//! registers set) and between them the background (`$D021`) with the text
//! or bitmap drawn from TEXTXPOS/TEXTYPOS (`$D04C`, `$D04E`): `$D05E`
//! characters of 8 pixels (2 physical pixels each without H640), rows of 8
//! pixel rows (2 lines each without V400), `$D07B` + 1 rows; each row
//! `$D058` bytes on in screen and colour RAM; the screen at `$D060`, colour
//! RAM at `$D064`, character data at `$D068` (a pointer into `$1000`–
//! `$1FFF` or `$9000`–`$9FFF` of the first 64 KB reads the character ROM, as
//! on the C64).
//!
//! **Modes.** VIC-II text (16 colours), multicolour text (`$D016` bit 4,
//! colour bit 3), extended background (`$D011` bit 6), bitmaps hires and
//! multicolour (`$D011` bit 5; the bitmap at the character pointer's 8 KB);
//! the VIC-III attributes (`$D031` bit 5: colour RAM bits 4 blink, 5
//! reverse, 6 bold (+16), 7 underline; bold and reverse together select the
//! alternate palette); the VIC-IV's 16-bit characters (`$D054` bit 0: two
//! bytes of screen and colour RAM each; 13-bit character numbers,
//! horizontal and vertical flip, GOTOX, NCM) with full-colour characters
//! (`$D054` bits 1/2: 64 bytes a character at number × 64, a byte a pixel,
//! 0 transparent, `$FF` the colour RAM colour; NCM 16 pixels of 4 bits).
//! Colours use the text/bitmap palette bank (`$D070` bits 5–4).
//!
//! **Sprites** as on the VIC-II: eight of 24 × 21 (`$D015` enable, `$D000`–
//! `$D010` positions, `$D017`/`$D01D` expansion, `$D01C` multicolour with
//! `$D025`/`$D026`, colours `$D027`–`$D02E`, `$D01B` behind the foreground),
//! sprite 0 in front; a sprite pixel is 2 × 2 physical pixels, X 24 and
//! Y 50 the display area's top left corner as on the C64 (a sprite starts
//! the line after its Y). Pointers: a byte each at `$D06C`–`$D06E`, the
//! image at the VIC bank + 64 × pointer. Collisions set `$D01E`/`$D01F`
//! and the interrupt flags 2 and 1. The border hides them. Their colours
//! come from the sprite palette bank (`$D070` bits 3–2).
//!
//! **The VIC-IV's sprites**, each by a bit per sprite: 16 colours
//! (SPR16EN `$D06B`: 16 pixels of 4 bits, palette entry 16 × sprite +
//! nybble, 128 more with its SPRBPMEN bit; the nybble equal to the
//! sprite's colour register is transparent), 64 pixels wide (SPRX64EN
//! `$D057`; both take 8 bytes a row), SPRHGHT rows (`$D056`, SPRHGTEN
//! `$D055`), tiled to the right edge (SPRTILEN `$D04D`/`$D04F` bits 7–4),
//! physical lines (SPRENV400 `$D076`, Y bits 8 and 9 in `$D077`/`$D078`);
//! for all of them physical pixels (SPRH640 `$D054` bit 4, X bit 9 in
//! `$D05F`) and 16-bit pointers to any 64 bytes (SPRPTR16 `$D06E` bit 7).
//! SPRYADJ (`$D072`) and RASLINE0 are added to the raster the sprites
//! compare. SPRENV400 compares the row of the frame (the display area's
//! first is 104 in PAL, 42 in NTSC), SPRH640 the pixel of the line less one
//! (its left edge is 79): from the counters of the core's `viciv.vhdl`, the
//! H640 one to a pixel (the pipeline's delay was not followed).
//!
//! **Sprites that modify** (SPRBPMEN `$D049`/`$D04B` bits 7–4, without 16
//! colours) draw nothing but invert bits of the colour number below them:
//! sprite n bit n, in multicolour the bits 2 × (n mod 4) and the one above by
//! the pixel's two bits. They change the text, the bitmap, the border and the
//! sprites with higher numbers, not the bitplanes, and know no priority.
//!
//! **Bitplanes** (VIC-III, `$D031` bit 4): see [`bitplanes`]. They come after
//! the sprites in the core's pipeline: a sprite is always in front of them
//! and does not collide with them, and the border does not cover them. What
//! they leave free has the border's colour.
//!
//! The MEGA65 has no 16-colour bitplanes (`$D071` makes the core fetch more
//! bytes, but nothing shows them) and no attributes for bitplanes.
//!
//! Not yet: H1280, the raster rewrite buffer beyond GOTOX, alpha blending,
//! CHRXSCL/CHRYSCL other than the hot registers' values. Bitplanes switched
//! on below their first line show at once (in the core with the next frame);
//! SPRH640 does not move them (in the core 25 pixels to the left).
//!
//! Sources: the MEGA65 user guide, `appendix-viciv-registers.tex` (the
//! super-extended attribute mode's bit fields, full-colour and nibble
//! characters, hot registers, sprite pointers); the C65 system
//! specification (VIC-III attributes); Christian Bauer, "The MOS
//! 6567/6569 video controller (VIC-II) and its application in the
//! Commodore 64" (the VIC-II modes, sprites, priorities, collisions); read
//! for facts: the MEGA65 core's `sprite.vhdl`, `bitplanes.vhdl`,
//! `bitplane.vhdl`, `vicii_sprites.vhdl`, `viciv.vhdl` (the order of the
//! layers, the modifying sprites, the bitplanes' position).

use mimic_core::frame::Rgb8;

use crate::board::{Board, CHIP_RAM};
use crate::vic::{Personality, FULL_WIDTH, LEFT, VISIBLE_X, WIDTH};

/// The first visible pixel as the position registers count.
const X0: usize = VISIBLE_X as usize;

/// A byte of chip RAM by its 28-bit address (wrapping in chip RAM).
pub(crate) fn ram(b: &Board, a: u32) -> u8 {
    b.chip[a as usize % CHIP_RAM]
}

/// A byte of character data: the character ROM for the VIC-II's ROM
/// windows of the first 64 KB.
pub(crate) fn chardata(b: &Board, a: u32) -> u8 {
    if a < 0x1_0000 && matches!(a & 0xf000, 0x1000 | 0x9000) {
        b.charrom[(a & 0x0fff) as usize]
    } else {
        ram(b, a)
    }
}

/// The colour registers' bits: 4 in the C64 personality.
pub(crate) fn col8(b: &Board, c: u8) -> u8 {
    if b.vic.personality == Personality::C64 {
        c & 0x0f
    } else {
        c
    }
}

/// The side borders' inner edges, within the visible pixels.
pub(crate) fn sides(b: &Board) -> (usize, usize) {
    let end = X0 + WIDTH;
    let left = usize::from(b.vic.border_left).clamp(X0, end);
    let right = usize::from(FULL_WIDTH).saturating_sub(usize::from(b.vic.border_right));
    (left, right.clamp(left, end))
}

/// A line as colour numbers, before the palette.
struct Line {
    colour: [u8; WIDTH],
    /// From the alternate palette.
    alt: [bool; WIDTH],
    /// The foreground for the sprites.
    fg: [bool; WIDTH],
    sprite: [Option<u8>; WIDTH],
}

/// Draw row `y` (as the position registers count) into `out` (720 pixels). `blink`: blinking
/// characters are shown now. Returns the sprite–sprite and sprite–data
/// collision bits of the line.
pub fn line(b: &Board, y: u16, blink: bool, out: &mut [Rgb8]) -> (u8, u8) {
    let v = &b.vic;
    let r = &v.regs;
    let mut l = Line {
        colour: [col8(b, r[0x20]); WIDTH],
        alt: [false; WIDTH],
        fg: [false; WIDTH],
        sprite: [None; WIDTH],
    };
    // Between the borders.
    let (top, bottom) = (v.reg16(0x48), v.reg16(0x4a));
    let open = match r[0x11] & 0x10 != 0 && (top..bottom).contains(&y) {
        true => sides(b),
        false => (0, 0),
    };
    let bpm = r[0x31] & 0x10 != 0;
    if open.0 < open.1 && !bpm {
        l.colour[open.0 - X0..open.1 - X0].fill(col8(b, r[0x21]));
        text(b, y, blink, &mut l, open);
    }
    let hits = sprites(b, y, &mut l, open);
    if bpm {
        bitplanes(b, y, &mut l);
    }
    let colours = v.colours(usize::from(r[0x70] >> 4 & 3));
    for (o, &c) in out.iter_mut().zip(&l.colour) {
        *o = colours[usize::from(c)];
    }
    if l.alt.contains(&true) {
        let alt = v.colours(usize::from(r[0x70] & 3));
        for (x, _) in l.alt.iter().enumerate().filter(|&(_, &a)| a) {
            out[x] = alt[usize::from(l.colour[x])];
        }
    }
    if r[0x15] != 0 {
        let sprite_colours = v.colours(usize::from(r[0x70] >> 2 & 3));
        for (o, s) in out.iter_mut().zip(&l.sprite) {
            if let Some(c) = s {
                *o = sprite_colours[usize::from(*c)];
            }
        }
    }
    hits
}

/// The text or bitmap of the line.
fn text(b: &Board, y: u16, blink: bool, l: &mut Line, (left, right): (usize, usize)) {
    let v = &b.vic;
    let r = &v.regs;
    let h640 = r[0x31] & 0x80 != 0;
    let v400 = r[0x31] & 0x08 != 0;
    let line_h: u16 = if v400 { 1 } else { 2 };
    let texty = v.reg16(0x4e);
    if y < texty {
        return;
    }
    let ty = (y - texty) / line_h;
    let (row, prow) = (u32::from(ty / 8), ty % 8);
    if row > u32::from(r[0x7b]) {
        return;
    }
    let px_w: usize = if h640 { 1 } else { 2 };
    let textx = usize::from(v.reg16(0x4c));
    let chars = usize::from(r[0x5e]) | usize::from(r[0x63] >> 4 & 3) << 8;
    let step = u32::from(r[0x58]) | u32::from(r[0x59]) << 8;
    let screen = v.addr24(0x60) | u32::from(r[0x63] & 0x0f) << 24;
    let colptr = u32::from(r[0x64]) | u32::from(r[0x65]) << 8;
    let charptr = v.addr24(0x68);
    let chr16 = r[0x54] & 0x01 != 0;
    let bytes: u32 = if chr16 { 2 } else { 1 };
    let ecm = r[0x11] & 0x40 != 0;
    let bmm = r[0x11] & 0x20 != 0;
    let mcm = r[0x16] & 0x10 != 0;
    let attr = r[0x31] & 0x20 != 0;
    let (fcm_lo, fcm_hi) = (r[0x54] & 0x02 != 0, r[0x54] & 0x04 != 0);
    let bg = col8(b, r[0x21]);
    let mc = [bg, col8(b, r[0x22]), col8(b, r[0x23]), col8(b, r[0x24])];

    let mut x = textx;
    for col in 0..chars as u32 {
        let at = row * step + col * bytes;
        let s0 = ram(b, screen + at);
        let c0 = b.colour[((colptr + at) & 0x7fff) as usize];
        let (s1, c1) = if chr16 {
            (
                ram(b, screen + at + 1),
                b.colour[((colptr + at + 1) & 0x7fff) as usize],
            )
        } else {
            (0, 0)
        };
        let mut width = 8;
        let mut alt = false;
        // The cell: palette indices (None: the background shows) and
        // whether each pixel counts as foreground for sprites.
        let mut pix: [Option<u8>; 16] = [None; 16];
        let mut front = [false; 16];
        if chr16 {
            if c0 & 0x10 != 0 {
                // GOTOX: the following characters start at this position.
                let pos = usize::from(s0) | usize::from(s1 & 3) << 8;
                x = textx + pos * px_w;
                continue;
            }
            let code = u32::from(s0) | u32::from(s1 & 0x1f) << 8;
            let (vflip, hflip, ncm) = (c0 & 0x80 != 0, c0 & 0x40 != 0, c0 & 0x08 != 0);
            let pr = u32::from(if vflip { 7 - prow } else { prow });
            let full = if code <= 0xff { fcm_lo } else { fcm_hi };
            let colour = c1;
            if full {
                let base = code * 64 + pr * 8;
                if ncm {
                    width = 16;
                    for i in 0..16u32 {
                        let byte = ram(b, base + i / 2);
                        let n = if i % 2 == 0 { byte & 0x0f } else { byte >> 4 };
                        pix[i as usize] =
                            (n != 0).then_some(if n == 15 { colour } else { n | (colour & 0xf0) });
                    }
                } else {
                    for i in 0..8u32 {
                        let p = ram(b, base + i);
                        pix[i as usize] = (p != 0).then_some(if p == 0xff { colour } else { p });
                    }
                }
            } else {
                let glyph = chardata(b, charptr + code * 8 + pr);
                for (i, p) in pix.iter_mut().take(8).enumerate() {
                    *p = (glyph & (0x80 >> i) != 0).then_some(colour);
                }
            }
            if hflip {
                pix[..width].reverse();
            }
            for i in 0..width {
                front[i] = pix[i].is_some();
            }
        } else if bmm {
            let base = charptr & !0x1fff;
            let byte = ram(b, base + (row * step + col) * 8 + u32::from(prow));
            if mcm {
                let cs = [bg, s0 >> 4, s0 & 0x0f, c0 & 0x0f];
                for i in 0..4 {
                    let pair = usize::from(byte >> (6 - 2 * i) & 3);
                    for k in [2 * i, 2 * i + 1] {
                        pix[k] = Some(cs[pair]);
                        front[k] = pair >= 2;
                    }
                }
            } else {
                for i in 0..8 {
                    let on = byte & (0x80 >> i) != 0;
                    pix[i] = Some(if on { s0 >> 4 } else { s0 & 0x0f });
                    front[i] = on;
                }
            }
        } else {
            let code = if ecm { s0 & 0x3f } else { s0 };
            let glyph = chardata(b, charptr + u32::from(code) * 8 + u32::from(prow));
            let fgc = c0 & 0x0f;
            if ecm {
                let back = mc[usize::from(s0 >> 6)];
                for i in 0..8 {
                    let on = glyph & (0x80 >> i) != 0;
                    pix[i] = Some(if on { fgc } else { back });
                    front[i] = on;
                }
            } else if mcm && c0 & 0x08 != 0 {
                let cs = [mc[0], mc[1], mc[2], c0 & 0x07];
                for i in 0..4 {
                    let pair = usize::from(glyph >> (6 - 2 * i) & 3);
                    for k in [2 * i, 2 * i + 1] {
                        pix[k] = (pair != 0).then_some(cs[pair]);
                        front[k] = pair >= 2;
                    }
                }
            } else {
                let mut bits = glyph;
                let mut fgc = fgc;
                if attr {
                    let (blinks, reverse, bold, underline) = (
                        c0 & 0x10 != 0,
                        c0 & 0x20 != 0,
                        c0 & 0x40 != 0,
                        c0 & 0x80 != 0,
                    );
                    if underline && prow == 7 {
                        bits = 0xff;
                    }
                    if blinks && !blink {
                        bits = 0;
                    }
                    if reverse {
                        bits = !bits;
                    }
                    if bold && reverse {
                        // Both select the alternate palette.
                        alt = true;
                    } else if bold {
                        fgc += 16;
                    }
                }
                for i in 0..8 {
                    let on = bits & (0x80 >> i) != 0;
                    pix[i] = on.then_some(fgc);
                    front[i] = on;
                }
            }
        }
        for i in 0..width {
            if let Some(c) = pix[i] {
                for k in 0..px_w {
                    let xx = x + i * px_w + k;
                    if (left..right).contains(&xx) {
                        l.colour[xx - X0] = c;
                        l.alt[xx - X0] = alt;
                        l.fg[xx - X0] = front[i];
                    }
                }
            }
        }
        x += width * px_w;
        if x >= right {
            break;
        }
    }
}

/// The VIC-III bitplanes (`$D031` bit 4 overrides the other modes): up to
/// eight planes (`$D032` enables), 320 or 640 pixels (H640), 200 lines or
/// with V400 400; each plane laid out in 8 × 8 cells like a VIC-II bitmap;
/// even planes in the first, odd in the second 64 KB of the 128 KB bank
/// BITPBANK (`$D07C` bits 2–0) selects; the address registers
/// (`$D033`–`$D03A`) select an 8 KB block (bits 1–3, or a 16 KB block with
/// H640) for the even scan lines and with V400 (bits 5–7) for the odd
/// ones. The colour is the planes' bits (plane 0 the lowest), each XORed
/// with `$D03B`. The picture starts at the display area's standard corner,
/// moved by HPOS (`$D03E`) pixels and VPOS (`$D03F`) rasters, both signed;
/// the text position does not matter.
fn bitplanes(b: &Board, y: u16, l: &mut Line) {
    let r = &b.vic.regs;
    let h640 = r[0x31] & 0x80 != 0;
    let v400 = r[0x31] & 0x08 != 0;
    // The display area's first raster is 52 of these.
    let raster = i32::from(y / 2) + i32::from(r[0x6f] & 0x3f);
    let py = raster - 52 - i32::from(r[0x3f] as i8);
    if !(0..200).contains(&py) {
        return;
    }
    let py = py as u32;
    let odd = v400 && y % 2 == 1;
    let (cells, px_w): (u32, i32) = if h640 { (80, 1) } else { (40, 2) };
    let row_off = py / 8 * cells * 8 + py % 8;
    let base: [u32; 8] = std::array::from_fn(|p| {
        let reg = r[0x33 + p];
        let field = if odd { reg >> 5 } else { reg >> 1 } & if h640 { 6 } else { 7 };
        bitplane_bank(r[0x7c], p as u32) + u32::from(field) * 0x2000
    });
    let (enable, complement) = (r[0x32], r[0x3b]);
    let x0 = i32::from(LEFT) + px_w * i32::from(r[0x3e] as i8) - X0 as i32;
    for cx in 0..cells {
        let mut bytes = [0u8; 8];
        for (p, byte) in bytes.iter_mut().enumerate() {
            if enable & (1 << p) != 0 {
                *byte = ram(b, base[p] + row_off + cx * 8);
            }
        }
        for i in 0..8 {
            let bits = (0..8).fold(0u8, |acc, p| acc | (bytes[p] >> (7 - i) & 1) << p);
            let from = x0 + (cx as i32 * 8 + i) * px_w;
            for x in from.max(0)..(from + px_w).min(WIDTH as i32) {
                l.colour[x as usize] = bits ^ complement;
                l.alt[x as usize] = false;
            }
        }
    }
}

/// The 64 KB of plane `p`; `bank` is BITPBANK.
fn bitplane_bank(bank: u8, p: u32) -> u32 {
    u32::from(bank & 7) << 17 | (p & 1) << 16
}

/// The chip RAM address behind the Display Address Translator's port `p`
/// (`$D040`–`$D047`): the byte of plane `p` with the pixel column
/// BPX (`$D03C` bits 0–6, in bytes) and line BPY (`$D03D`, bit 8 in
/// `$D03C` bit 7).
///
/// As in the core, and unlike the picture: the block is the one for odd
/// lines (bits 5–7) except for odd lines of an interlaced 400-line screen
/// (V400 and INT); the offset has 13 bits, so with H640 lines from 102 on
/// wrap; and the interlaced offset takes the cell row's part × 64 (× 128)
/// from line / 8 instead of line / 16.
pub(crate) fn dat_address(b: &Board, p: u16) -> u32 {
    let r = &b.vic.regs;
    let x = u32::from(r[0x3c] & 0x7f) * 8;
    let y = u32::from(r[0x3d]) | u32::from(r[0x3c] >> 7) << 8;
    let wide = u32::from(r[0x31] >> 7);
    let interlaced = r[0x31] & 0x09 == 0x09;
    let offset = if interlaced {
        ((y / 16 * 256 + y / 8 * 64) << wide) + ((y / 2) & 7)
    } else {
        ((y / 8 * 320) << wide) + (y & 7)
    } + x;
    let reg = r[0x33 + usize::from(p & 7)];
    let block = if interlaced && y & 1 != 0 {
        reg >> 1
    } else {
        reg >> 5
    } & 7;
    bitplane_bank(r[0x7c], u32::from(p)) + u32::from(block) * 0x2000 + (offset & 0x1fff)
}

/// The sprites of the line over the text; the collision bits.
fn sprites(b: &Board, y: u16, l: &mut Line, (left, right): (usize, usize)) -> (u8, u8) {
    let r = &b.vic.regs;
    let enabled = r[0x15];
    if enabled == 0 {
        return (0, 0);
    }
    let raster = y / 2 + u16::from(r[0x6f] & 0x3f) + u16::from(r[0x72]);
    let bank = u32::from(3 - (b.vic.cia2_pa & 3)) * 0x4000;
    let pointers = u32::from(r[0x6c]) | u32::from(r[0x6d]) << 8 | u32::from(r[0x6e] & 0x7f) << 16;
    let ptr16 = r[0x6e] & 0x80 != 0;
    let h640 = r[0x54] & 0x10 != 0;
    let tiled = r[0x4d] >> 4 | r[0x4f] & 0xf0;
    let modify = r[0x49] >> 4 | r[0x4b] & 0xf0;
    // Which sprite owns each pixel (bit per sprite), for collisions.
    let mut owner = [0u8; WIDTH];
    let (mut ss, mut sd) = (0u8, 0u8);
    // From 7 to 0: a lower number lies on top, except where it is behind
    // the foreground.
    for s in (0..8usize).rev() {
        let bit = 1u8 << s;
        if enabled & bit == 0 {
            continue;
        }
        let on = |reg: usize| r[reg] & bit != 0;
        let sy = u16::from(r[1 + 2 * s]);
        let d = if on(0x76) {
            // SPRENV400: positions and rows count physical lines.
            let sy = sy | u16::from(on(0x77)) << 8 | u16::from(on(0x78)) << 9;
            y.wrapping_sub(sy) & 0x3ff
        } else {
            raster.wrapping_sub(sy + 2) & 0xff
        };
        let srow = if on(0x17) { d / 2 } else { d };
        let height = if on(0x55) { u16::from(r[0x56]) } else { 21 };
        if srow >= height {
            continue;
        }
        let full = on(0x6b);
        let wide = full || on(0x57);
        let tile = tiled & bit != 0;
        let base = if ptr16 {
            let at = pointers + 2 * s as u32;
            (u32::from(ram(b, at)) | u32::from(ram(b, at + 1)) << 8) * 64
        } else {
            bank + u32::from(ram(b, pointers + s as u32)) * 64
        };
        let data = base + u32::from(srow) * if wide { 8 } else { 3 };
        let bits = (0..8).fold(0u64, |acc, i| acc << 8 | u64::from(ram(b, data + i)));
        let width = match (full, wide) {
            (true, _) => 16,
            (_, true) => 64,
            _ => 24,
        };
        let sx = i32::from(r[2 * s]) | i32::from(on(0x10)) << 8;
        let (x0, unit) = if h640 {
            let sx = sx | i32::from(on(0x5f)) << 9;
            (sx + 1, 1)
        } else {
            (i32::from(LEFT) + 2 * (sx - 24), 2)
        };
        let scale = if on(0x1d) { 2 * unit } else { unit };
        let mcm = on(0x1c);
        let behind = on(0x1b);
        let colour = col8(b, r[0x27 + s]);
        let (mc0, mc1) = (col8(b, r[0x25]), col8(b, r[0x26]));
        // Sprite pixel `px`: None is transparent.
        let pixel = |px: u32| -> Option<u8> {
            if full {
                let n = (bits >> (60 - 4 * (px & 15))) as u8 & 0x0f;
                let high = if modify & bit != 0 { 0x80 } else { 0 };
                (n != colour & 0x0f).then_some(high | (s as u8) << 4 | n)
            } else if mcm {
                match bits >> (62 - (px & 0x3e)) & 3 {
                    0 => None,
                    1 => Some(mc0),
                    2 => Some(colour),
                    _ => Some(mc1),
                }
            } else {
                (bits >> (63 - (px & 63)) & 1 != 0).then_some(colour)
            }
        };
        let (from, to) = if modify & bit != 0 && !full {
            (X0, X0 + WIDTH)
        } else {
            (left, right)
        };
        let end = if tile {
            to as i32
        } else {
            (x0 + width * scale).min(to as i32)
        };
        if modify & bit != 0 && !full {
            for xx in x0.max(from as i32)..end {
                let px = ((xx - x0) / scale) as u32 & 63;
                let flip = if mcm {
                    ((bits >> (62 - (px & 0x3e)) & 3) as u8) << (2 * (s & 3))
                } else {
                    ((bits >> (63 - px) & 1) as u8) << s
                };
                if flip == 0 {
                    continue;
                }
                let x = xx as usize - X0;
                l.colour[x] ^= flip;
                if let Some(c) = &mut l.sprite[x] {
                    *c ^= flip;
                }
                if (left..right).contains(&(xx as usize)) {
                    if owner[x] != 0 {
                        ss |= owner[x] | bit;
                    }
                    owner[x] |= bit;
                    if l.fg[x] {
                        sd |= bit;
                    }
                }
            }
            continue;
        }
        for xx in x0.max(from as i32)..end {
            let Some(c) = pixel(((xx - x0) / scale) as u32) else {
                continue;
            };
            let xx = xx as usize - X0;
            if owner[xx] != 0 {
                ss |= owner[xx] | bit;
            }
            owner[xx] |= bit;
            if l.fg[xx] {
                sd |= bit;
                if behind {
                    continue;
                }
            }
            l.sprite[xx] = Some(c);
        }
    }
    (ss, sd)
}
