//! MDV: Sinclair QL Microdrive cartridge images (the QLay format, which
//! sQLux and the MiST and MiSTer QL cores read as well).
//!
//! Up to 255 sectors of 686 bytes in the order they pass the head. A
//! sector is the bytes on the tape without the gaps:
//!
//! | Bytes | Block | Contents |
//! | --- | --- | --- |
//! | 0–27 | header | preamble (10 × `$00`, 2 × `$FF`), flag `$FF`, sector number, medium name (10), random number (2), checksum (2) |
//! | 28–685 | data | preamble (10 × `$00`, 2 × `$FF`), file number, block number, checksum (2), preamble (6 × `$00`, 2 × `$FF`), 512 data bytes, checksum (2), and the rest of the block FORMAT writes (120) |
//!
//! Checksums are `$0F0F` plus the sum of the bytes, low byte first (the
//! QDOS microdrive routines compute and check them; the image keeps the
//! blocks as they are). A sector of zeros is unformatted tape.
//!
//! Sources: the MiST QL core's `mdv.v` (GPL; read for the layout and the
//! gap and preamble placement only, <https://github.com/mist-devel/ql>);
//! sQLux `docs/sqlux.md` (the image size); the JS ROM's microdrive
//! routines (preambles, block lengths, checksums). The implementation is
//! this project's own.

use mimic_core::media::MediaError;

pub const MAX_SECTORS: usize = 255;
pub const HEADER_LEN: usize = 28;
pub const DATA_LEN: usize = 658;
pub const SECTOR_LEN: usize = HEADER_LEN + DATA_LEN;
/// The usual image: 255 sectors.
pub const IMAGE_LEN: usize = MAX_SECTORS * SECTOR_LEN;

/// A cartridge: its sectors in tape order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cartridge {
    pub sectors: Vec<[u8; SECTOR_LEN]>,
}

impl Cartridge {
    /// An unformatted cartridge of 255 sectors.
    pub fn blank() -> Self {
        Self {
            sectors: vec![[0; SECTOR_LEN]; MAX_SECTORS],
        }
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, MediaError> {
        if bytes.is_empty() || !bytes.len().is_multiple_of(SECTOR_LEN) || bytes.len() > IMAGE_LEN {
            return Err(MediaError::Format(format!(
                "MDV: {} bytes (sectors of {SECTOR_LEN}, at most {IMAGE_LEN})",
                bytes.len()
            )));
        }
        let sectors = bytes.as_chunks::<SECTOR_LEN>().0.to_vec();
        Ok(Self { sectors })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.sectors.iter().flatten().copied().collect()
    }

    /// Correct data blocks whose block header (file and block number) does
    /// not match its checksum; returns how many. Some image tools change
    /// the file and block number of a sector without its checksum (the
    /// "Freeware vDrive Images" collection: sectors given to a file keep
    /// the checksum of a free one, `$100C`), and QDOS refuses such a block
    /// (MD.READ checks it), where QDOS itself always writes it right. A
    /// sector whose header or data checksum is wrong is left as it is.
    pub fn repair_block_headers(&mut self) -> usize {
        let mut n = 0;
        for s in &mut self.sectors {
            let h = &s[12..28];
            let d = &s[HEADER_LEN..];
            let header_ok =
                h[0] == 0xff && Self::checksum(&h[..14]) == u16::from_le_bytes([h[14], h[15]]);
            let data_ok = d[22..24] == [0xff, 0xff]
                && Self::checksum(&d[24..536]) == u16::from_le_bytes([d[536], d[537]]);
            let want = Self::checksum(&d[12..14]).to_le_bytes();
            if header_ok && data_ok && d[10..12] == [0xff, 0xff] && d[14..16] != want {
                s[HEADER_LEN + 14..HEADER_LEN + 16].copy_from_slice(&want);
                n += 1;
            }
        }
        n
    }

    /// The checksum QDOS keeps after a run of bytes.
    pub fn checksum(bytes: &[u8]) -> u16 {
        bytes
            .iter()
            .fold(0x0f0f_u16, |s, &b| s.wrapping_add(u16::from(b)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_sizes() {
        let mut c = Cartridge::blank();
        c.sectors[3][12] = 0xff;
        let bytes = c.to_bytes();
        assert_eq!(bytes.len(), IMAGE_LEN);
        assert_eq!(Cartridge::parse(&bytes).unwrap(), c);
        assert!(Cartridge::parse(&bytes[..SECTOR_LEN * 10]).is_ok());
        assert!(Cartridge::parse(&bytes[..100]).is_err());
        assert!(Cartridge::parse(&[]).is_err());
        assert_eq!(Cartridge::checksum(&[1, 2]), 0x0f12);
    }

    #[test]
    fn stale_block_header_checksums_are_repaired() {
        let mut s = [0u8; SECTOR_LEN];
        s[10..13].copy_from_slice(&[0xff, 0xff, 0xff]);
        s[13] = 7;
        let c = Cartridge::checksum(&s[12..26]).to_le_bytes();
        s[26..28].copy_from_slice(&c);
        let d = HEADER_LEN;
        s[d + 10..d + 16].copy_from_slice(&[0xff, 0xff, 0x02, 0x03, 0x0c, 0x10]);
        s[d + 22..d + 24].copy_from_slice(&[0xff, 0xff]);
        let c = Cartridge::checksum(&s[d + 24..d + 536]).to_le_bytes();
        s[d + 536..d + 538].copy_from_slice(&c);
        let mut cart = Cartridge {
            sectors: vec![s, [0; SECTOR_LEN]],
        };
        assert_eq!(cart.repair_block_headers(), 1);
        assert_eq!(cart.sectors[0][d + 14..d + 16], [0x14, 0x0f]);
        assert_eq!(cart.sectors[1], [0; SECTOR_LEN], "unformatted stays");
        assert_eq!(cart.repair_block_headers(), 0);
    }
}
