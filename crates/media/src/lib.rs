//! Image formats: PRG, D64/D71/D81, G64, T64/TAP, CRT, ADF(→MFM; extended ADF, DMS), ATR, XEX, CAS, DSK, CDT, DMK/JV1/JV3,
//! Apple II DSK/DO/PO (→GCR 6-and-2) and WOZ, WAV recordings, ZX Microdrive MDR, Amiga HDF (RDB), punched-card decks.
//!
//! Pure parsing and encoding: no files, no host access (golden rule 10).
//! Bytes come from a `MediaBackend`.

#![forbid(unsafe_code)]

pub mod a2disk;
pub mod adf;
pub mod adfx;
pub mod atr;
pub mod car;
pub mod cards;
pub mod cas;
pub mod cdt;
pub mod crt;
pub mod d64;
pub mod dmk;
pub mod dms;
pub mod dsk;
pub mod g64;
pub mod gcr;
pub mod hdf;
pub mod macdisk;
pub mod mdr;
pub mod mfm;
pub mod msx_cas;
pub mod prg;
pub mod qlmdv;
pub mod t64;
pub mod tap;
pub mod ticart;
pub mod uef;
pub mod wav;
pub mod xex;

pub use d64::{Format, D64};
pub use prg::Prg;
