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
//! **The raster rewrite buffer.** The characters of a line are painted into
//! a buffer of 1024 pixels, which the display then reads; with 16-bit
//! characters a cell with the GOTOX attribute moves the position instead
//! (10 bits, wrapping unless NORRBWRAP `$D07C` bit 3) and sets for the cells
//! after it: transparent background, background or foreground for sprites,
//! a row offset for full-colour data (−7 to 7), a mask of the pixel rows,
//! the other palette. The display stops at the pixel painted last, so a
//! line of layers has to end with a cell at the right edge. `$FFFF` ends a
//! row early; the next one follows right behind it. CHRXSCL (`$D05A`, 120ths)
//! and CHRYSCL (`$D05B`) scale the text, DBLRR (`$D051` bit 6) renews the
//! buffer every second line. BOLDISALT, FCOLMCM and CHARY16 are there as
//! well. [`blend`] is the alpha compositor.
//!
//! These follow the core's development branch: in its main branch the row
//! mask and the negative row offset, which the guide describes, do nothing.
//! Kept as the core does it: transparent pixels of full-colour characters
//! count as foreground until a GOTOX without the foreground flag.
//!
//! **Output filters** ([`filter`]): SMTH and PALEMU (`$D054` bits 3 and 5).
//!
//! Not yet: H1280, bitmaps with FCLRLO or FCLRHI set (the core draws them as
//! full-colour characters from the bitmap's addresses). The buffer has no limit by raster time, what a line leaves unpainted shows the
//! background (in the core an earlier line's pixels), NORRDEL and
//! ALPHADELAY do nothing. Bitplanes switched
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

/// A pixel before the palette, in the line and in the raster rewrite
/// buffer, in one word (lines are filled and copied quickly): bits 0–7 the
/// colour, 8 from the alternate palette, 9 the foreground for the sprites,
/// 16–23 how opaque it is over the background (with ALPHEN).
#[derive(Clone, Copy)]
struct Cell(u32);

const CELL_ALT: u32 = 1 << 8;

impl Cell {
    fn new(colour: u8, alt: bool, fg: bool, alpha: u8) -> Self {
        Self(u32::from(colour) | u32::from(alt) << 8 | u32::from(fg) << 9 | u32::from(alpha) << 16)
    }

    /// The background, or what counts as such, in one colour.
    fn plain(colour: u8) -> Self {
        Self::new(colour, false, false, 0xff)
    }

    fn colour(self) -> u8 {
        self.0 as u8
    }

    fn alt(self) -> bool {
        self.0 & CELL_ALT != 0
    }

    fn fg(self) -> bool {
        self.0 & 1 << 9 != 0
    }

    fn alpha(self) -> u8 {
        (self.0 >> 16) as u8
    }
}

/// No sprite at a pixel ([`Line::sprite`]).
const NO_SPRITE: u8 = 0xff;

/// A line of pixels, before the palette.
struct Line {
    px: [Cell; WIDTH],
    /// The number of the sprite on top, and its colour there.
    sprite: [u8; WIDTH],
    sprite_colour: [u8; WIDTH],
}

/// Draw row `y` (as the position registers count) into `out` (720 pixels). `blink`: blinking
/// characters are shown now. Returns the sprite–sprite and sprite–data
/// collision bits of the line.
pub fn line(b: &Board, y: u16, blink: bool, out: &mut [Rgb8]) -> (u8, u8) {
    let v = &b.vic;
    let r = &v.regs;
    let mut l = Line {
        px: [Cell::plain(col8(b, r[0x20])); WIDTH],
        sprite: [NO_SPRITE; WIDTH],
        sprite_colour: [0; WIDTH],
    };
    // Between the borders.
    let (top, bottom) = (v.reg16(0x48), v.reg16(0x4a));
    let open = match r[0x11] & 0x10 != 0 && (top..bottom).contains(&y) {
        true => sides(b),
        false => (0, 0),
    };
    let bpm = r[0x31] & 0x10 != 0;
    if open.0 < open.1 && !bpm {
        l.px[open.0 - X0..open.1 - X0].fill(Cell::plain(col8(b, r[0x21])));
        text(b, y, blink, &mut l, open);
    }
    let hits = sprites(b, y, &mut l, open);
    if bpm {
        bitplanes(b, y, &mut l);
    }
    let colours = v.colours(usize::from(r[0x70] >> 4 & 3));
    for (o, c) in out.iter_mut().zip(&l.px) {
        *o = colours[usize::from(c.colour())];
    }
    if l.px.iter().fold(0, |any, c| any | c.0) & CELL_ALT != 0 {
        let alt = v.colours(usize::from(r[0x70] & 3));
        for (o, c) in out.iter_mut().zip(&l.px).filter(|(_, c)| c.alt()) {
            *o = alt[usize::from(c.colour())];
        }
    }
    if r[0x15] != 0 {
        let sprite_colours = v.colours(usize::from(r[0x70] >> 2 & 3));
        for (x, o) in out.iter_mut().enumerate().take(WIDTH) {
            if l.sprite[x] != NO_SPRITE {
                *o = sprite_colours[usize::from(l.sprite_colour[x])];
            }
        }
    }
    if r[0x54] & 0x80 != 0 {
        blend(b, &l, out);
    }
    hits
}

/// Whether [`filter`] changes anything.
#[inline]
pub fn filtered(b: &Board) -> bool {
    b.vic.regs[0x54] & 0x28 != 0
}

/// The VIC-IV's output filters, which a program switches on, over the
/// finished row `y`; the debugger's views show the picture without them.
///
/// SMTH (`$D054` bit 3): each pixel is the mean of itself, the one to its
/// right and the two to its left. PALEMU (bit 5; not with V400 unless DBLRR
/// is set): every second row at half brightness, every second column a
/// little darker, more with SHDEMU (`$D053` bit 6). Which columns are the
/// darker ones was not followed through the core's pipeline.
#[cold]
#[inline(never)]
pub fn filter(b: &Board, y: u16, row: &mut [Rgb8]) {
    let r = &b.vic.regs;
    if r[0x54] & 0x08 != 0 {
        // Beyond the edges the border goes on.
        let (Some(&first), Some(&end)) = (row.first(), row.last()) else {
            return;
        };
        let (mut before, mut last) = (first, first);
        for x in 0..row.len() {
            let here = row[x];
            let next = row.get(x + 1).copied().unwrap_or(end);
            let mean = |f: fn(Rgb8) -> u8| {
                let sum: u16 = [before, last, here, next]
                    .map(|p| u16::from(f(p)))
                    .iter()
                    .sum();
                (sum / 4) as u8
            };
            row[x] = Rgb8 {
                r: mean(|p| p.r),
                g: mean(|p| p.g),
                b: mean(|p| p.b),
            };
            (before, last) = (last, here);
        }
    }
    let v400 = r[0x31] & 0x08 != 0 && r[0x51] & 0x40 == 0;
    if r[0x54] & 0x20 != 0 && !v400 {
        let column = if r[0x53] & 0x40 != 0 { 32 } else { 16 };
        let light = if y.is_multiple_of(2) { 256 } else { 128 };
        for (x, p) in row.iter_mut().enumerate() {
            let light = if x % 2 != 0 {
                light - column
            } else {
                light.min(255)
            };
            let dim = |v: u8| ((u32::from(v) * light) >> 8) as u8;
            *p = Rgb8 {
                r: dim(p.r),
                g: dim(p.g),
                b: dim(p.b),
            };
        }
    }
}

/// The alpha compositor (ALPHEN, `$D054` bit 7): every pixel is mixed with
/// the background colour (`$D021`), text by its alpha value (characters with
/// the alpha attribute; `$FF` for all others), sprites with their bit in
/// SPRENALPHA (`$D074`) by SPRALPHAVAL (`$D075`), other sprites by the
/// value of the text below them. As in the core `$FF` is 255/256, the
/// background comes from the alternate text palette (for sprites from
/// theirs), and what lies between the pixel and the background is not seen.
fn blend(b: &Board, l: &Line, out: &mut [Rgb8]) {
    let v = &b.vic;
    let r = &v.regs;
    let back = col8(b, r[0x21]);
    let rom = r[0x30] & 0x04 == 0;
    let behind = [
        v.palette_ram(usize::from(r[0x70] & 3), back),
        v.palette_ram(usize::from(r[0x70] >> 2 & 3), back),
        v.colours(3)[usize::from(back)],
    ];
    for (x, o) in out.iter_mut().enumerate().take(WIDTH) {
        let px = l.px[x];
        let (colour, alpha, bank) = match l.sprite[x] {
            NO_SPRITE => (px.colour(), px.alpha(), 0),
            s if r[0x74] & 1 << s != 0 => (l.sprite_colour[x], r[0x75], 1),
            _ => (l.sprite_colour[x], px.alpha(), 1),
        };
        let under = behind[if rom && colour < 16 { 2 } else { bank }];
        let a = u32::from(alpha);
        let mix = |c: u8, u: u8| ((u32::from(c) * a + u32::from(u) * (256 - a)) >> 8) as u8;
        *o = Rgb8 {
            r: mix(o.r, under.r),
            g: mix(o.g, under.g),
            b: mix(o.b, under.b),
        };
    }
}

/// The raster rewrite buffer: the characters of a line are painted into
/// it from left to right, GOTOX moves the position, later ones cover
/// earlier ones.
struct Rrb {
    cells: [Cell; 1024],
    pos: usize,
    /// The pixel painted last: the display reads no further.
    last: Option<usize>,
    /// NORRBWRAP (`$D07C` bit 3) clear: position 1023 is followed by 0.
    wrap: bool,
}

impl Rrb {
    /// The next pixel; `None` leaves what is there.
    fn put(&mut self, cell: Option<Cell>) {
        if let Some(c) = cell {
            self.cells[self.pos] = c;
        }
        self.last = Some(self.pos);
        if self.wrap || self.pos != 1022 {
            self.pos = (self.pos + 1) & 1023;
        }
    }
}

/// Which character row and pixel row the line `n` lines below the text's
/// start `start` shows, and whether it repeats the line before. CHRYSCL
/// (`$D05B`) + 1 lines show a pixel row; DBLRR (`dbl`) counts only every
/// second line (from the text's start; the core's parity may be a line off).
///
/// The usual values take the short way. For the others this follows the
/// core's counters, which work out only for some: with CHRYSCL 2 the rows
/// have 3 and 2 lines in turn, values over 31 never reach the next
/// row, and a second counter made for the usual values restarts the
/// character early in some combinations (200 lines with CHRYSCL 3 in the
/// lower half of the screen).
fn char_row(n: u16, start: u16, v400: bool, scale: u8, dbl: bool) -> (u32, u16, bool) {
    let n = if dbl { n / 2 } else { n };
    if !dbl && scale == u8::from(!v400) {
        let h = if v400 { 1 } else { 2 };
        return (u32::from(n / h / 8), n / h % 8, n % h != 0);
    }
    scaled_row(n, start, v400, scale, dbl)
}

/// [`char_row`] by the core's counters, stepped once for each line.
fn scaled_row(n: u16, start: u16, v400: bool, scale: u8, dbl: bool) -> (u32, u16, bool) {
    let (mut row, mut current, mut next) = (0u32, 0u16, u16::from(scale == 0));
    let mut sub = u8::from(scale != 0);
    let mut bump = false;
    let mut shown = (0, 0, false);
    for k in 0..=n {
        shown = (row, current, k != 0 && current == shown.1);
        if bump {
            row += 1;
        }
        bump = false;
        current = next;
        if sub == scale {
            // The line before this one, and the counter from the start.
            let y = (start + if dbl { 2 * k } else { k }).wrapping_sub(1);
            let since = match v400 {
                true if start > y => 0,
                true => y - start + 1,
                false if start > y / 2 => 0,
                false => y / 2 - start + (start / 2 % 8) + 1,
            } % 8;
            bump = next == 7;
            next = (next + 1) % 8;
            if since == if scale == 0 { 6 } else { 7 } {
                next = 0;
            }
            sub = u8::from(scale == 2 && shown.1 % 2 == 1);
        } else {
            sub = (sub + 1) & 31;
        }
    }
    shown
}

/// The VIC-III's attributes of a character: what its colour byte's high
/// nybble does now.
#[derive(Clone, Copy, Default)]
struct Look {
    /// Reversed (bold and reverse together only select the palette).
    reverse: bool,
    /// This row is the underline.
    underline: bool,
    /// Blinked away.
    hidden: bool,
    /// The alternate palette.
    alt: bool,
    /// Bold: bit 4 of the colour.
    bold_colour: u8,
}

impl Look {
    /// The attributes of colour byte `c` in pixel row `prow`; with blink the
    /// others blink, alone the character.
    fn of(c: u8, prow: u16, blink: bool, bold_is_alt: bool) -> Self {
        if c & 0x10 != 0 && !blink {
            return Self {
                hidden: c & 0xe0 == 0,
                ..Self::default()
            };
        }
        let (reverse, bold) = (c & 0x20 != 0, c & 0x40 != 0);
        Self {
            reverse: reverse && (!bold || bold_is_alt),
            underline: c & 0x80 != 0 && prow == 7,
            hidden: false,
            alt: bold && (reverse || bold_is_alt),
            bold_colour: if bold && !bold_is_alt { 0x10 } else { 0 },
        }
    }

    /// On a row of a one-bit character.
    fn apply(self, bits: u8) -> u8 {
        if self.underline {
            0xff
        } else if self.hidden {
            0
        } else if self.reverse {
            !bits
        } else {
            bits
        }
    }
}

/// The text or bitmap of the line.
fn text(b: &Board, y: u16, blink: bool, l: &mut Line, (left, right): (usize, usize)) {
    let v = &b.vic;
    let r = &v.regs;
    let h640 = r[0x31] & 0x80 != 0;
    let v400 = r[0x31] & 0x08 != 0;
    let texty = v.reg16(0x4e);
    if y < texty {
        return;
    }
    let (row, prow, repeated) = char_row(y - texty, texty, v400, r[0x5b], r[0x51] & 0x40 != 0);
    if row > u32::from(r[0x7b]) {
        return;
    }
    let chars = u32::from(r[0x5e]) | u32::from(r[0x63] >> 4 & 3) << 8;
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
    let bold_is_alt = r[0x53] & 0x10 != 0;
    let fcolmcm = r[0x63] & 0x40 != 0;
    let chary16 = r[0x7a] & 0x10 != 0;
    let (fcm_lo, fcm_hi) = (r[0x54] & 0x02 != 0, r[0x54] & 0x04 != 0);
    let bg = col8(b, r[0x21]);
    let mc = [bg, col8(b, r[0x22]), col8(b, r[0x23]), col8(b, r[0x24])];

    // The row's first byte: after a row that $FFFF ended, right behind it.
    let end_mark = |at: u32| {
        let at = (screen + at) as usize % CHIP_RAM;
        match b.chip.get(at..at + 2 * chars as usize) {
            Some(row) => row.as_chunks().0.iter().position(|c| *c == [0xffu8; 2]),
            None => (0..chars as usize)
                .find(|i| [0, 1].map(|n| b.chip[(at + 2 * i + n) % CHIP_RAM]) == [0xff; 2]),
        }
    };
    let first = if chr16 && !bmm {
        (0..row).fold(0, |at, _| {
            (at + end_mark(at).map_or(step, |i| 2 * i as u32 + 2)) & 0xffff
        })
    } else {
        row * step
    };

    // Full-colour data from the first 512 KB of the attic RAM.
    let attic = r[0x63] & 0x80 != 0;
    let glyph = |a: u32| if attic { b.attic.peek(a) } else { ram(b, a) };

    let mut rrb = Rrb {
        cells: [Cell::plain(bg); 1024],
        pos: 0,
        last: None,
        wrap: r[0x7c] & 0x08 == 0,
    };
    // What GOTOX sets for the characters after it.
    let mut opaque = true;
    let (mut force_fg, mut force_bg) = (true, false);
    let mut alt_invert = false;
    let mut row_mask = 0xffu8;
    let mut y_offset = 0i32;

    // Plain text, the usual case, without the detours.
    let plain = !(chr16 || bmm || fcm_lo || mcm || ecm || chary16);
    if plain {
        for (i, to) in rrb
            .cells
            .as_chunks_mut::<8>()
            .0
            .iter_mut()
            .enumerate()
            .take(chars as usize)
        {
            let at = first + i as u32;
            let c = b.colour[((colptr + at) & 0x7fff) as usize];
            let code = u32::from(ram(b, screen + at));
            let mut bits = chardata(b, charptr + code * 8 + u32::from(prow));
            let mut look = Look::default();
            if attr {
                look = Look::of(c, prow, blink, bold_is_alt);
                bits = look.apply(bits);
            }
            rrb.last = Some(i * 8 + 7);
            if bits == 0 && !look.alt {
                // The buffer shows the background already.
                continue;
            }
            let off = Cell::new(bg, look.alt, false, 0xff).0;
            let on = Cell::new(c & 0x0f | look.bold_colour, look.alt, true, 0xff).0;
            for (c, mask) in to.iter_mut().zip(&BIT_MASKS[usize::from(bits)]) {
                *c = Cell(off ^ (off ^ on) & mask);
            }
        }
    }
    for col in if plain { 0..0 } else { 0..chars } {
        let at = first + col * bytes;
        let s0 = ram(b, screen + at);
        let c0 = b.colour[((colptr + at) & 0x7fff) as usize];
        if bmm {
            let align = if h640 { 0x3fff } else { 0x1fff };
            // With 16-bit cells the bytes of the screen are the two colours;
            // the core then skips every second cell of the bitmap, too, and
            // doubles the row's offset in the screen only.
            let byte = ram(b, (charptr & !align) + at * 8 + u32::from(prow));
            let (c, high, low) = if chr16 {
                let at16 = screen + first + at;
                (
                    b.colour[((colptr + at + 1) & 0x7fff) as usize],
                    ram(b, at16),
                    ram(b, at16 + 1),
                )
            } else {
                (c0, s0 >> 4, s0 & 0x0f)
            };
            let colour = if attr { c } else { c & 0x0f };
            let cs = match (mcm, ecm) {
                // ECM with a bitmap is black.
                (_, true) => [0; 4],
                (true, _) => [bg, high, low, colour],
                (false, _) => [low, high, 0, 0],
            };
            paint(&mut rrb, byte, mcm, cs, 8, false, (true, true, false));
            if rrb.pos >= 720 {
                break;
            }
            continue;
        }
        let mut code = u32::from(if ecm { s0 & 0x3f } else { s0 });
        let back = if ecm { mc[usize::from(s0 >> 6)] } else { bg };
        // The colour byte, flips, alpha, nibbles, trimmed pixels.
        let (mut c, mut flags, mut trim) = (c0, 0, 0);
        let mut full = fcm_lo;
        if chr16 {
            let s1 = ram(b, screen + at + 1);
            c = b.colour[((colptr + at + 1) & 0x7fff) as usize];
            if s0 == 0xff && s1 == 0xff {
                break;
            }
            if c0 & 0x10 != 0 {
                // GOTOX.
                rrb.pos = usize::from(s0) | usize::from(s1 & 3) << 8;
                opaque = c0 & 0x80 == 0;
                force_bg = c0 & 0x40 != 0;
                force_fg = c0 & 0x04 != 0;
                y_offset = i32::from(s1 >> 5);
                if s1 & 0x10 != 0 {
                    y_offset = -y_offset;
                }
                if c0 & 0x08 != 0 {
                    row_mask = c;
                } else {
                    row_mask = 0xff;
                    alt_invert = c & 0x60 == 0x60;
                }
                continue;
            }
            full = c0 & 0x08 != 0 || if s1 & 0x1f == 0 { fcm_lo } else { fcm_hi };
            code |= u32::from(s1 & 0x1f) << 8;
            if chary16 && repeated && (fcm_lo || fcm_hi && s1 & 0x1f != 0) {
                code = (code + 1) & 0x1fff;
            }
            flags = c0;
            trim = usize::from(s1 >> 5);
        }
        let (vflip, hflip) = (flags & 0x80 != 0, flags & 0x40 != 0);
        let (alpha, ncm) = (flags & 0x20 != 0, flags & 0x08 != 0);
        let width = if ncm {
            16 - trim - if flags & 0x04 != 0 { 8 } else { 0 }
        } else {
            8 - trim
        };
        // Colour and the VIC-III's attributes (none in multicolour mode).
        let mut colour = if mcm || full && !attr { c } else { c & 0x0f };
        let mut look = Look::default();
        if attr && !mcm {
            look = Look::of(c, prow, blink, bold_is_alt);
            colour |= look.bold_colour;
        }
        let alt = look.alt != alt_invert;
        let Look {
            reverse, underline, ..
        } = look;
        let mut visible = !look.hidden;
        visible &= row_mask & 1 << prow != 0;
        let pr = u32::from(if vflip { 7 - prow } else { prow });

        if !full {
            let mut a = charptr + code * 8 + pr;
            if chary16 && matches!(a >> 12, 1 | 9) {
                a = a & !0x800 | u32::from(repeated) << 11;
            }
            let mut bits = chardata(b, a);
            look.hidden = !visible;
            bits = look.apply(bits);
            if hflip {
                bits = bits.reverse_bits();
            }
            let multi = mcm && colour & 0x08 != 0;
            let cs = if mcm {
                let fg = if fcolmcm { colour } else { colour & 0x07 };
                match (ecm, multi) {
                    // ECM with multicolour is black.
                    (true, _) => [0; 4],
                    (_, true) => [bg, mc[1], mc[2], fg],
                    _ => [bg, fg, 0, 0],
                }
            } else {
                [back, colour, 0, 0]
            };
            paint(
                &mut rrb,
                bits,
                multi,
                cs,
                width,
                alt,
                (opaque, force_fg, force_bg),
            );
            if !chr16 && rrb.pos >= 720 {
                break;
            }
            continue;
        }

        // Full-colour characters: 8 bytes a row, a byte or a nybble a pixel.
        let line = ((code << 3 | pr) as i32 + y_offset) as u32 & 0xffff;
        for i in 0..width as u32 {
            let i = if !hflip {
                i
            } else if ncm {
                15 - i
            } else {
                7 - i
            };
            let mut p = if ncm {
                // From the attic RAM a flip turns the bytes, not the nybbles.
                let i = if attic && hflip { i ^ 1 } else { i };
                let byte = glyph(line * 8 + i / 2);
                if i % 2 == 0 {
                    byte & 0x0f
                } else {
                    byte >> 4
                }
            } else {
                glyph(line * 8 + i)
            };
            let most = if ncm { 0x0f } else { 0xff };
            if alpha && reverse {
                p ^= most;
            } else if !visible {
                p = 0;
            }
            if underline {
                p = most;
            }
            let cell = if p == 0 {
                // Transparent: the background, reversed the colour.
                let swap = reverse && !alpha;
                opaque.then_some(Cell::new(
                    if swap { colour } else { back },
                    alt && (ncm || !swap),
                    force_fg,
                    0xff,
                ))
            } else if alpha {
                let a = if ncm { (p << 4) | ((p & 1) * 0x0f) } else { p };
                let fg = (a & 0x80 != 0 || force_fg) && !force_bg;
                Some(Cell::new(colour, alt, fg, a))
            } else {
                let p = match p {
                    _ if p == most => colour,
                    _ if ncm => p | colour & 0xf0,
                    _ => p,
                };
                Some(Cell::new(p, alt, !force_bg, 0xff))
            };
            rrb.put(cell);
        }
    }

    // The display reads the buffer in steps of CHRXSCL / 120 pixels (half
    // of it without H640) up to the pixel painted last.
    let Some(last) = rrb.last else {
        return;
    };
    let scale = u32::from(if h640 { r[0x5a] } else { r[0x5a] / 2 });
    let x0 = usize::from(v.reg16(0x4c));
    if x0 >= right {
        return;
    }
    if scale == 120 && x0 >= left {
        // A pixel a pixel.
        let n = (right - x0).min(last + 1);
        l.px[x0 - X0..x0 - X0 + n].copy_from_slice(&rrb.cells[..n]);
        return;
    }
    if scale == 60 && x0 >= left {
        let pairs = l.px[x0 - X0..right - X0].chunks_mut(2);
        for (pair, &c) in pairs.zip(&rrb.cells[..=last]) {
            pair.fill(c);
        }
        return;
    }
    let (mut from, mut sub) = (0usize, 0u32);
    for x in x0..right {
        let n = (sub / 120).min(2);
        from += n as usize;
        sub = sub - 120 * n + scale;
        if from > last {
            break;
        }
        if x >= left {
            l.px[x - X0] = rrb.cells[from];
        }
    }
}

/// For each byte its eight bits from the left, as masks of a whole word.
static BIT_MASKS: [[u32; 8]; 256] = {
    let mut t = [[0; 8]; 256];
    let mut i = 0;
    while i < 256 * 8 {
        if (i / 8) & (0x80 >> (i % 8)) != 0 {
            t[i / 8][i % 8] = u32::MAX;
        }
        i += 1;
    }
    t
};

/// Paint `width` pixels of a one-bit or (`multi`) two-bit character with the
/// colours `cs` (0: the background). The last argument is what GOTOX set:
/// paint the background too; characters forced to the foreground (which as
/// in the core decides over the background's pixels); to the background.
fn paint(
    rrb: &mut Rrb,
    bits: u8,
    multi: bool,
    cs: [u8; 4],
    width: usize,
    alt: bool,
    (opaque, force_fg, force_bg): (bool, bool, bool),
) {
    let width = if multi { width & !1 } else { width };
    let cells: [Cell; 4] = std::array::from_fn(|n| {
        let fg = if n != 0 { !force_bg } else { !force_fg };
        Cell::new(cs[n], alt, fg, 0xff)
    });
    let value = |i: usize| {
        usize::from(if multi {
            bits >> (6 - (i & 6)) & 3
        } else {
            bits >> (7 - i) & 1
        })
    };
    if opaque && width == 8 && rrb.pos < 1000 {
        let to = &mut rrb.cells[rrb.pos..rrb.pos + 8];
        if multi {
            for (i, c) in to.iter_mut().enumerate() {
                *c = cells[value(i)];
            }
        } else {
            let (off, change) = (cells[0].0, cells[0].0 ^ cells[1].0);
            for (c, mask) in to.iter_mut().zip(&BIT_MASKS[usize::from(bits)]) {
                *c = Cell(off ^ change & mask);
            }
        }
        rrb.last = Some(rrb.pos + 7);
        rrb.pos += 8;
        return;
    }
    for i in 0..width {
        let n = value(i);
        rrb.put((n != 0 || opaque).then_some(cells[n]));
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
                l.px[x as usize] = Cell::plain(bits ^ complement);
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
                l.px[x].0 ^= u32::from(flip);
                l.sprite_colour[x] ^= flip;
                if (left..right).contains(&(xx as usize)) {
                    if owner[x] != 0 {
                        ss |= owner[x] | bit;
                    }
                    owner[x] |= bit;
                    if l.px[x].fg() {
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
            if l.px[xx].fg() {
                sd |= bit;
                if behind {
                    continue;
                }
            }
            l.sprite[xx] = s as u8;
            l.sprite_colour[xx] = c;
        }
    }
    (ss, sd)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The core's counters give the short way's rows for the usual values,
    /// at every even start (the smooth scroll moves by 2).
    #[test]
    fn row_counters_agree_with_the_short_way() {
        for v400 in [false, true] {
            for start in (40..130).step_by(2) {
                for n in 0..500 {
                    let scale = u8::from(!v400);
                    assert_eq!(
                        scaled_row(n, start, v400, scale, false),
                        char_row(n, start, v400, scale, false),
                        "line {n}, start {start}, V400 {v400}"
                    );
                }
            }
        }
    }
}
