//! A host folder as the MEGA65's SD card: the folder's FAT32 volume
//! ([`crate::fat_dir`]) with what the MEGA65's own tools add to a card, so
//! that the hypervisor (Hyppo) finds everything it asks for:
//!
//! - **the configuration sector**, sector 1: version 1.1, PAL or NTSC,
//!   F018B DMA, stereo, disk images rather than the internal drive, the
//!   first-start setup done;
//! - **a system partition** (type `$41`) behind the FAT32 partition, where
//!   the freezer keeps its slots: 16 of 640 KB, no services.
//!
//! The FAT32 partition is written back into the folder as `fat_dir` does.
//! The configuration sector and the system partition go to the file
//! [`FILE`] in the folder (not shown on the card): the configuration
//! sector, then the partition up to its last sector used. Without the file
//! both are made new; the start's video standard always goes into the
//! sector, as on `--videoformat`.
//!
//! **System partition**, sector 0: `MEGA65SYS00`, then from `$10` (little
//! endian) the freeze area's start and size in sectors, a slot's size (4
//! bytes each), the number of slots, the sectors of their directory (2
//! each); from `$20` the same for services (all 0). A slot's first sector:
//! partition + area start + directory + number × size.
//!
//! Source: Hyppo's `syspart.asm` and `freeze.asm` (MEGA65 core), read for
//! facts: the layout and the configuration sector's bytes. The
//! implementation is this project's own.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use mimic_core::media::{MediaBackend, MediaError};

use crate::fat_dir::FatDirBackend;

/// The configuration sector and system partition's file in the folder.
pub const FILE: &str = ".mimic-mega65-system";

const SECTOR: usize = 512;
/// The freeze area's first sector in the partition.
const AREA: u32 = 8;
const SLOTS: u16 = 16;
/// Sectors of a slot: the frozen state takes a little over 900.
const SLOT: u32 = 1280;
/// Directory: 128 bytes a slot.
const DIRECTORY: u16 = SLOTS / 4;
/// The partition's sectors.
const PARTITION: u32 = AREA + DIRECTORY as u32 + SLOTS as u32 * SLOT;

type Sector = [u8; SECTOR];

pub struct Mega65Card {
    fat: FatDirBackend,
    file: PathBuf,
    /// The FAT volume's sectors: where the system partition starts.
    start: u64,
    config: Sector,
    /// The system partition's sectors that are not empty.
    system: BTreeMap<u32, Box<Sector>>,
    dirty: bool,
}

fn config_sector(ntsc: bool) -> Sector {
    let mut s = [0; SECTOR];
    s[0] = 1;
    s[1] = 1;
    s[0x02] = if ntsc { 0x80 } else { 0 };
    // The amplifier on, stereo.
    s[0x03] = 0x41;
    // The first-start setup is done.
    s[0x0e] = 0x80;
    // F018B DMA lists.
    s[0x20] = 1;
    s
}

fn header() -> Sector {
    let mut s = [0; SECTOR];
    s[..11].copy_from_slice(b"MEGA65SYS00");
    s[0x10..0x14].copy_from_slice(&AREA.to_le_bytes());
    s[0x14..0x18].copy_from_slice(&(PARTITION - AREA).to_le_bytes());
    s[0x18..0x1c].copy_from_slice(&SLOT.to_le_bytes());
    s[0x1c..0x1e].copy_from_slice(&SLOTS.to_le_bytes());
    s[0x1e..0x20].copy_from_slice(&DIRECTORY.to_le_bytes());
    s
}

impl Mega65Card {
    pub fn open(dir: &Path, ntsc: bool) -> Result<Self, MediaError> {
        let fat = FatDirBackend::open(dir, None)?;
        let start = fat.len() / SECTOR as u64;
        let mut card = Self {
            fat,
            file: dir.join(FILE),
            start,
            config: config_sector(ntsc),
            system: BTreeMap::from([(0, Box::new(header()))]),
            dirty: false,
        };
        match fs::read(&card.file) {
            Ok(bytes) => card.restore(&bytes, ntsc),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(MediaError::Backend(format!("{}: {e}", card.file.display())));
            }
        }
        Ok(card)
    }

    /// The file's sectors; one that is no system partition is ignored.
    fn restore(&mut self, bytes: &[u8], ntsc: bool) {
        let mut sectors = bytes.as_chunks::<SECTOR>().0.iter().copied();
        let (Some(config), Some(head)) = (sectors.next(), sectors.next()) else {
            return;
        };
        if config[..2] != [1, 1] || head != header() {
            return;
        }
        self.config = config;
        self.config[0x02] = self.config[0x02] & 0x7f | if ntsc { 0x80 } else { 0 };
        for (i, s) in (1..PARTITION).zip(sectors) {
            if s.iter().any(|&b| b != 0) {
                self.system.insert(i, Box::new(s));
            }
        }
    }

    fn sector(&mut self, n: u64) -> Result<Sector, MediaError> {
        if n == 1 {
            return Ok(self.config);
        }
        if let Some(i) = n.checked_sub(self.start) {
            let found = u32::try_from(i).ok().and_then(|i| self.system.get(&i));
            return Ok(found.map_or([0; SECTOR], |s| **s));
        }
        let mut s = [0; SECTOR];
        self.fat.read(n * SECTOR as u64, &mut s)?;
        if n == 0 {
            s[0x1ce..0x1de].copy_from_slice(&self.partition_entry());
        }
        Ok(s)
    }

    /// The MBR's second entry (CHS unused).
    fn partition_entry(&self) -> [u8; 16] {
        let mut e = [
            0, 0xfe, 0xff, 0xff, 0x41, 0xfe, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        e[8..12].copy_from_slice(&(self.start as u32).to_le_bytes());
        e[12..16].copy_from_slice(&PARTITION.to_le_bytes());
        e
    }

    fn put(&mut self, n: u64, s: Sector) -> Result<(), MediaError> {
        if n == 1 {
            self.dirty |= self.config != s;
            self.config = s;
        } else if let Some(i) = n.checked_sub(self.start) {
            self.system.insert(i as u32, Box::new(s));
            self.dirty = true;
        } else {
            let mut s = s;
            if n == 0 {
                s[0x1ce..0x1de].fill(0);
            }
            self.fat.write(n * SECTOR as u64, &s)?;
        }
        Ok(())
    }

    fn check(&self, offset: u64, len: usize) -> Result<(), MediaError> {
        match offset.checked_add(len as u64) {
            Some(end) if end <= self.len() => Ok(()),
            _ => Err(MediaError::Backend("access beyond the SD card".into())),
        }
    }
}

impl MediaBackend for Mega65Card {
    fn len(&self) -> u64 {
        (self.start + u64::from(PARTITION)) * SECTOR as u64
    }

    fn read(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), MediaError> {
        self.check(offset, buf.len())?;
        let mut done = 0;
        while done < buf.len() {
            let pos = offset + done as u64;
            let at = (pos % SECTOR as u64) as usize;
            let n = (SECTOR - at).min(buf.len() - done);
            let s = self.sector(pos / SECTOR as u64)?;
            buf[done..done + n].copy_from_slice(&s[at..at + n]);
            done += n;
        }
        Ok(())
    }

    fn write(&mut self, offset: u64, data: &[u8]) -> Result<(), MediaError> {
        self.check(offset, data.len())?;
        let mut done = 0;
        while done < data.len() {
            let pos = offset + done as u64;
            let at = (pos % SECTOR as u64) as usize;
            let n = (SECTOR - at).min(data.len() - done);
            let mut s = self.sector(pos / SECTOR as u64)?;
            s[at..at + n].copy_from_slice(&data[done..done + n]);
            self.put(pos / SECTOR as u64, s)?;
            done += n;
        }
        Ok(())
    }

    fn commit(&mut self) -> Result<(), MediaError> {
        if self.dirty {
            let last = self.system.keys().next_back().copied().unwrap_or(0);
            let mut bytes = self.config.to_vec();
            for i in 0..=last {
                match self.system.get(&i) {
                    Some(s) => bytes.extend_from_slice(&s[..]),
                    None => bytes.resize(bytes.len() + SECTOR, 0),
                }
            }
            fs::write(&self.file, bytes)
                .map_err(|e| MediaError::Backend(format!("{}: {e}", self.file.display())))?;
            self.dirty = false;
        }
        self.fat.commit()
    }

    fn dirty(&self) -> bool {
        self.dirty || self.fat.dirty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let p =
                std::env::temp_dir().join(format!("mimic-m65card-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            fs::write(p.join("MEGA65.ROM"), [1, 2, 3]).unwrap();
            Self(p)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sector(c: &mut Mega65Card, n: u64) -> Sector {
        let mut s = [0; SECTOR];
        c.read(n * 512, &mut s).unwrap();
        s
    }

    #[test]
    fn the_card_has_both_partitions_and_the_configuration() {
        let f = Folder::new("layout");
        let mut c = Mega65Card::open(&f.0, true).unwrap();
        let mbr = sector(&mut c, 0);
        assert_eq!(
            (mbr[0x1c2], mbr[0x1d2], &mbr[510..]),
            (0x0c, 0x41, &[0x55, 0xaa][..])
        );
        let start = u32::from_le_bytes(mbr[0x1d6..0x1da].try_into().unwrap());
        assert_eq!(sector(&mut c, start.into())[..11], *b"MEGA65SYS00");
        let cfg = sector(&mut c, 1);
        assert_eq!((cfg[0], cfg[1], cfg[2]), (1, 1, 0x80));
        assert_eq!(Mega65Card::open(&f.0, false).unwrap().config[2], 0);
        let end = c.len();
        assert!(c.read(end - 1, &mut [0; 2]).is_err());
    }

    #[test]
    fn freeze_slots_and_settings_come_back_and_stay_off_the_card() {
        let f = Folder::new("back");
        let mut c = Mega65Card::open(&f.0, false).unwrap();
        let slot = c.start + 12;
        c.write(slot * 512, &[0x5a; 512]).unwrap();
        let mut cfg = sector(&mut c, 1);
        cfg[0x22] = 1;
        c.write(512, &cfg).unwrap();
        assert!(c.dirty());
        c.commit().unwrap();
        assert!(!c.dirty());
        let mut c = Mega65Card::open(&f.0, true).unwrap();
        assert_eq!(sector(&mut c, slot), [0x5a; 512]);
        assert_eq!((c.config[0x22], c.config[2]), (1, 0x80));
        // The file is not in the root directory, and a FAT commit keeps it.
        c.write(100 * 512, &[0; 512]).unwrap();
        c.commit().unwrap();
        assert!(f.0.join(FILE).exists());
        assert!(c.fat.skipped().is_empty());
        let mut all = vec![0; 1 << 21];
        c.read(2048 * 512, &mut all).unwrap();
        let name: Vec<u8> = "mimic-mega"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(!all.windows(name.len()).any(|w| w == &name[..]));
    }
}
