//! Block media for a machine's storage slots (the Ultimate 64 Elite II's
//! SD card and USB sticks, the MEGA65's SD card): an image file, or a host folder shown as a
//! FAT32 volume ([`crate::fat_dir`]; for the MEGA65 with its system
//! partition, [`crate::mega65_card`]). The frontends' `--sd` and `--usb`.

use std::path::Path;

use mimic_core::frame::VideoStandard;
use mimic_core::media::{Media, MediaError, MediaKind, SlotId};
use mimic_core::Machine;

use crate::image::{CowOverlay, FileBackend};
use crate::mega65_card::Mega65Card;

/// Open `path` as a block medium: a folder becomes a FAT32 volume of its
/// files (written back into the folder), a file an image behind a
/// copy-on-write overlay (written into the file when the slot flushes).
pub fn open(path: &Path) -> Result<Media, MediaError> {
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    if path.is_dir() {
        let backend = crate::fat_dir::FatDirBackend::open(path, None)?;
        return Ok(Media {
            name: format!("{name}/"),
            kind: MediaKind::Disk,
            backend: Box::new(backend),
        });
    }
    let file = FileBackend::open(path)?;
    Ok(Media {
        name,
        kind: MediaKind::Disk,
        backend: Box::new(CowOverlay::new(Box::new(file))),
    })
}

/// The machine's slot named `name` ("sd card", "usb 1" …).
pub fn slot_named(m: &dyn Machine, name: &str) -> Option<SlotId> {
    m.media_slots()
        .into_iter()
        .find(|s| s.name.eq_ignore_ascii_case(name))
        .map(|s| s.id)
}

/// Put `path` into the slot `name`; an error names what went wrong.
pub fn insert(m: &mut dyn Machine, name: &str, path: &str) -> Result<(), String> {
    let slot = slot_named(m, name).ok_or_else(|| format!("this machine has no slot '{name}'"))?;
    let media = open(Path::new(path)).map_err(|e| format!("{path}: {e}"))?;
    m.media_slot(slot)
        .ok_or_else(|| format!("no slot '{name}'"))?
        .insert(media)
        .map_err(|e| format!("{path}: {e}"))
}

/// A folder as the MEGA65's card.
fn insert_mega65(m: &mut dyn Machine, dir: &str) -> Result<(), String> {
    let ntsc = m.framebuffer().signal.standard == VideoStandard::Ntsc;
    let card = Mega65Card::open(Path::new(dir), ntsc).map_err(|e| format!("{dir}: {e}"))?;
    let media = Media {
        name: format!("{}/", dir.trim_end_matches(['/', '\\'])),
        kind: MediaKind::Disk,
        backend: Box::new(card),
    };
    let slot = slot_named(m, "sd card").ok_or("this machine has no slot 'sd card'")?;
    m.media_slot(slot)
        .ok_or("no slot 'sd card'")?
        .insert(media)
        .map_err(|e| format!("{dir}: {e}"))
}

/// The frontends' `--sd PATH` and `--usb PATH` (up to three, on the
/// ports in order) for the machine `id`.
pub fn insert_all(
    m: &mut dyn Machine,
    id: &str,
    sd: Option<&str>,
    usb: &[String],
) -> Result<(), String> {
    match sd {
        Some(p) if id == "mega65" && Path::new(p).is_dir() => insert_mega65(m, p)?,
        Some(p) => insert(m, "sd card", p)?,
        None => {}
    }
    if usb.len() > 3 {
        return Err(format!("{} USB media for 3 ports", usb.len()));
    }
    for (i, p) in usb.iter().enumerate() {
        insert(m, &format!("usb {}", i + 1), p)?;
    }
    Ok(())
}
