//! A built-in stand-in for the QL ROM (`roms=stub`), for tests without
//! the user's ROM: it switches to mode 8, fills the screen with magenta
//! and counts frame interrupts in the word at [`COUNTER`].
//!
//! ```text
//! $000000  dc.l $40000, $100           reset SSP and PC
//! $000068  dc.l $200                   level 2 autovector
//! $000100  move.b #8,$18063            mode 8
//!          lea    $20000,a0
//!          move.w #$3fff,d0
//!          move.w #$00ff,d1            four magenta pixels
//! $000116  move.w d1,(a0)+
//!          dbra   d0,$116
//!          move.b #$1f,$18021          clear pending interrupts
//!          move   #$2000,sr            interrupts on
//!          bra.s  *
//! $000200  move.b #$1f,$18021          clear
//!          addq.w #1,$3fff0
//!          rte
//! ```

/// The word the stub's interrupt handler counts in.
pub const COUNTER: u32 = 0x3fff0;

pub fn rom() -> Vec<u8> {
    let mut rom = vec![0u8; crate::ROM_SIZE];
    let mut put = |at: usize, words: &[u16]| {
        for (i, w) in words.iter().enumerate() {
            rom[at + 2 * i..at + 2 * i + 2].copy_from_slice(&w.to_be_bytes());
        }
    };
    put(0, &[0x0004, 0x0000, 0x0000, 0x0100]);
    put(0x68, &[0x0000, 0x0200]);
    put(
        0x100,
        &[
            0x13fc, 0x0008, 0x0001, 0x8063, // move.b #8,$18063
            0x41f9, 0x0002, 0x0000, // lea $20000,a0
            0x303c, 0x3fff, // move.w #$3fff,d0
            0x323c, 0x00ff, // move.w #$ff,d1
            0x30c1, // move.w d1,(a0)+
            0x51c8, 0xfffc, // dbra d0,*-2
            0x13fc, 0x001f, 0x0001, 0x8021, // move.b #$1f,$18021
            0x46fc, 0x2000, // move #$2000,sr
            0x60fe, // bra.s *
        ],
    );
    put(
        0x200,
        &[
            0x13fc, 0x001f, 0x0001, 0x8021, // move.b #$1f,$18021
            0x5279, 0x0003, 0xfff0, // addq.w #1,$3fff0
            0x4e73, // rte
        ],
    );
    rom
}
