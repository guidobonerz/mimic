//! A cartridge port as a media slot: insert a CRT (or raw ROM) image, eject
//! it; a change is a power cycle for the machine ([`CartSlot::take_changed`]).
//! What the machine wrote into flash goes back to the media on flush and
//! eject (same size: the chips of the image keep their layout); flush also
//! commits the backend, so the image file itself has it then. Until then
//! the slot is [`dirty`](MediaSlot::dirty).

use media::crt::Crt;
use mimic_core::media::{Media, MediaError, MediaKind, MediaSlot};

use crate::expansion::{self, ExpansionCart};

pub struct CartSlot<T> {
    cart: Option<T>,
    media: Option<Media>,
    changed: bool,
    parse: fn(&[u8]) -> Result<T, MediaError>,
    image: fn(&T) -> Option<Vec<u8>>,
    /// A number that changes with what `image` returns (see
    /// [`CartSlot::with_changes`]).
    changes: fn(&T) -> u64,
    /// `changes` of the cartridge when its image was last saved.
    saved: u64,
}

impl<T> CartSlot<T> {
    /// A slot that makes cartridges with `parse` and asks them for a
    /// changed image with `image`.
    pub fn new(
        parse: fn(&[u8]) -> Result<T, MediaError>,
        image: fn(&T) -> Option<Vec<u8>>,
    ) -> Self {
        Self {
            cart: None,
            media: None,
            changed: false,
            parse,
            image,
            changes: |_| 0,
            saved: 0,
        }
    }

    /// For cartridges the machine can write to: `changes` returns a number
    /// that is another one after every write (0 for an untouched
    /// cartridge), by which the slot knows that it is dirty.
    pub fn with_changes(mut self, changes: fn(&T) -> u64) -> Self {
        self.changes = changes;
        self
    }

    pub fn cart(&self) -> Option<&T> {
        self.cart.as_ref()
    }

    pub fn cart_mut(&mut self) -> Option<&mut T> {
        self.cart.as_mut()
    }

    pub fn is_inserted(&self) -> bool {
        self.cart.is_some()
    }

    /// A cartridge went in or out since the last call: the machine powers
    /// up again (as one switches it off to change cartridges).
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    fn write_back(&mut self) -> Result<(), MediaError> {
        let (Some(cart), Some(media)) = (&self.cart, &mut self.media) else {
            return Ok(());
        };
        let Some(bytes) = (self.image)(cart) else {
            return Ok(());
        };
        if bytes.len() as u64 != media.backend.len() {
            return Err(MediaError::Format(
                "the cartridge image changed its size".into(),
            ));
        }
        media.backend.write(0, &bytes)
    }
}

impl<T: Send> MediaSlot for CartSlot<T> {
    fn insert(&mut self, mut media: Media) -> Result<(), MediaError> {
        if media.kind != MediaKind::Cartridge {
            return Err(MediaError::Unsupported(media.kind));
        }
        let mut bytes = vec![0; media.backend.len() as usize];
        media.backend.read(0, &mut bytes)?;
        let cart = (self.parse)(&bytes)?;
        let _ = self.write_back();
        self.saved = (self.changes)(&cart);
        self.cart = Some(cart);
        self.media = Some(media);
        self.changed = true;
        Ok(())
    }

    fn eject(&mut self) -> Option<Media> {
        let _ = self.write_back();
        self.cart = None;
        self.changed = true;
        self.media.take()
    }

    fn write_protect(&mut self, _on: bool) {}

    fn flush(&mut self) -> Result<(), MediaError> {
        let now = self.cart.as_ref().map(self.changes);
        self.write_back()?;
        if let Some(media) = &mut self.media {
            media.backend.commit()?;
        }
        if let Some(now) = now {
            self.saved = now;
        }
        Ok(())
    }

    fn dirty(&self) -> bool {
        self.media.is_some()
            && self
                .cart
                .as_ref()
                .is_some_and(|c| (self.changes)(c) != self.saved)
    }
}

#[derive(Default)]
/// The battery RAM of a cartridge as a media slot (kind `BatteryRam`, a
/// `.srm` file of exactly the RAM's size; frontends attach it with
/// `media_backends::image::attach_battery_ram`). The machine tells it the
/// cartridge in the port ([`BatterySlot::cart_changed`]); it keeps the
/// battery's contents ([`BatterySlot::contents`]): they survive a power
/// cycle, are loaded from the file when it goes in, and go back to it when
/// the machine reports a change ([`BatterySlot::update`]), on flush and on
/// eject.
pub struct BatterySlot {
    media: Option<Media>,
    /// The SRAM size of the cartridge in the port, if it has a battery.
    expected: Option<usize>,
    /// What the battery holds; `None` until a file is loaded or the game
    /// has run.
    pub contents: Option<Vec<u8>>,
    /// A file went in: its contents replace the SRAM's.
    pub loaded: bool,
}

impl BatterySlot {
    /// Another cartridge (with `len` bytes of battery RAM, or none): the
    /// old file is written and taken out, the contents forgotten.
    pub fn cart_changed(&mut self, len: Option<usize>) {
        let _ = self.write_back();
        self.media = None;
        self.contents = None;
        self.loaded = false;
        self.expected = len;
    }

    pub fn is_inserted(&self) -> bool {
        self.media.is_some()
    }

    /// The game's SRAM as it is now: kept, and written to the file when it
    /// changed.
    pub fn update(&mut self, sram: &[u8]) {
        if self.contents.as_deref() == Some(sram) {
            return;
        }
        self.contents = Some(sram.to_vec());
        let _ = self.write_back();
    }

    fn write_back(&mut self) -> Result<(), MediaError> {
        let (Some(media), Some(data)) = (&mut self.media, &self.contents) else {
            return Ok(());
        };
        if media.backend.len() != data.len() as u64 {
            media.backend.set_len(data.len() as u64)?;
        }
        media.backend.write(0, data)
    }
}

impl MediaSlot for BatterySlot {
    fn insert(&mut self, mut media: Media) -> Result<(), MediaError> {
        if media.kind != MediaKind::BatteryRam {
            return Err(MediaError::Unsupported(media.kind));
        }
        let Some(len) = self.expected else {
            return Err(MediaError::Unsupported(media.kind));
        };
        let n = media.backend.len() as usize;
        if n != 0 && n != len {
            return Err(MediaError::Format(format!(
                "battery RAM file of {n} bytes; the cartridge has {len}"
            )));
        }
        let _ = self.write_back();
        if n == len {
            let mut data = vec![0; len];
            media.backend.read(0, &mut data)?;
            self.contents = Some(data);
            self.loaded = true;
        }
        self.media = Some(media);
        // A new (empty) file gets what the battery holds now.
        let _ = self.write_back();
        Ok(())
    }

    fn eject(&mut self) -> Option<Media> {
        let _ = self.write_back();
        self.media.take()
    }

    fn write_protect(&mut self, _on: bool) {}

    fn flush(&mut self) -> Result<(), MediaError> {
        self.write_back()
    }
}

/// The expansion port slot of the C64/C128 (C64 CRT images).
pub type ExpansionSlot = CartSlot<Box<dyn ExpansionCart>>;

pub fn expansion_slot() -> ExpansionSlot {
    CartSlot::new(
        |bytes| expansion::from_crt(&Crt::parse(bytes)?),
        |cart| cart.written_image().map(|crt| crt.to_bytes()),
    )
    .with_changes(|cart| cart.written_changes())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use mimic_core::media::MediaBackend;

    use super::*;

    /// What was written (as an overlay holds it) and what was committed.
    #[derive(Default)]
    struct Store {
        written: Vec<u8>,
        file: Vec<u8>,
    }

    struct Overlay(Arc<Mutex<Store>>);

    impl MediaBackend for Overlay {
        fn len(&self) -> u64 {
            self.0.lock().unwrap().written.len() as u64
        }
        fn read(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), MediaError> {
            let s = self.0.lock().unwrap();
            buf.copy_from_slice(&s.written[offset as usize..offset as usize + buf.len()]);
            Ok(())
        }
        fn write(&mut self, offset: u64, data: &[u8]) -> Result<(), MediaError> {
            let mut s = self.0.lock().unwrap();
            s.written[offset as usize..offset as usize + data.len()].copy_from_slice(data);
            Ok(())
        }
        fn commit(&mut self) -> Result<(), MediaError> {
            let mut s = self.0.lock().unwrap();
            s.file = s.written.clone();
            Ok(())
        }
    }

    #[test]
    fn flash_writes_make_the_slot_dirty_and_flush_puts_them_into_the_file() {
        let image = crate::easyflash::blank_image(&[]).to_bytes();
        let store = Arc::new(Mutex::new(Store {
            written: image.clone(),
            file: image,
        }));
        let mut slot = expansion_slot();
        slot.insert(Media {
            name: "test.crt".into(),
            kind: MediaKind::Cartridge,
            backend: Box::new(Overlay(store.clone())),
        })
        .unwrap();
        assert!(!slot.dirty());
        slot.flush().unwrap();

        let cart = slot.cart_mut().unwrap();
        for (v, a) in [(0xaa, 0x8555), (0x55, 0x82aa), (0xa0, 0x8555)] {
            cart.write_roml(a, v);
        }
        cart.write_io(0xde00, 8);
        cart.write_roml(0x8010, 0x5a);
        assert!(slot.dirty());
        let byte = |bytes: &[u8]| Crt::parse(bytes).unwrap().chip(8, 0x8000).unwrap().data[0x10];
        assert_eq!(byte(&store.lock().unwrap().file), 0xff, "not saved yet");

        slot.flush().unwrap();
        assert!(!slot.dirty());
        assert_eq!(byte(&store.lock().unwrap().file), 0x5a, "in the file");

        // The next write makes it dirty again; ejecting writes it back
        // but leaves the file to whoever holds the medium.
        let cart = slot.cart_mut().unwrap();
        for (v, a) in [(0xaa, 0x8555), (0x55, 0x82aa), (0xa0, 0x8555)] {
            cart.write_roml(a, v);
        }
        cart.write_roml(0x8011, 0x33);
        assert!(slot.dirty());
        slot.eject().unwrap();
        assert!(!slot.dirty());
    }
}
