//! The attic RAM: 8 MB at `$8000000`–`$87FFFFF`, on the slow bus.
//!
//! The CPU (flat addressing, MAP with a megabyte of `$80`–`$87`) and the
//! DMAgic reach it, the VIC-IV and the other chips do not. Kept in pages
//! allocated when first written, so a savestate holds only what is used.
//!
//! **Time.** The memory delivers 8 bytes at once, which stay for the next
//! reads: a read elsewhere waits [`READ_WAIT`] master clocks, one in the
//! same 8 bytes [`LINE_WAIT`]; a write waits [`WRITE_WAIT`] to be handed
//! over. With PREFETCH (`$D7FE` bit 0) the byte after the last one read
//! waits not at all inside the 8 bytes. The waits are estimates (from the
//! transfer's length at the memory's clock and the handshake), not
//! measured; a write that finds the memory still busy waits no longer here.
//!
//! Not there: the cellar RAM (`$8800000`), a planned module. It reads 0.
//! Power-on contents are 0 (an assumption).
//!
//! Sources: the MEGA65 user guide, `appendix-memorymap.tex` ("Additional
//! RAM"); for facts the MEGA65 core's `gs4510.vhdl`, `slow_devices.vhdl`
//! and `hyperram.vhdl` (the 8-byte line, PREFETCH, posted writes).

use mimic_core::{StateError, StateReader, StateWriter};

pub const BASE: u32 = 0x0800_0000;
pub const SIZE: u32 = 0x80_0000;
const PAGE: usize = 0x1000;
const PAGES: usize = SIZE as usize / PAGE;

pub const READ_WAIT: u32 = 20;
pub const LINE_WAIT: u32 = 4;
pub const WRITE_WAIT: u32 = 4;

#[derive(Clone, Debug)]
pub struct Attic {
    pages: Vec<Option<Box<[u8; PAGE]>>>,
    /// The offset read last: its 8 bytes are at hand.
    last: Option<u32>,
}

impl Default for Attic {
    fn default() -> Self {
        Self {
            pages: vec![None; PAGES],
            last: None,
        }
    }
}

impl Attic {
    /// The byte at offset `a` (below [`SIZE`]).
    pub fn peek(&self, a: u32) -> u8 {
        let a = a as usize;
        self.pages[a / PAGE].as_ref().map_or(0, |p| p[a % PAGE])
    }

    /// Read offset `a`: the byte and the clocks it waits.
    pub fn read(&mut self, a: u32, prefetch: bool) -> (u8, u32) {
        let wait = match self.last {
            Some(l) if l / 8 != a / 8 => READ_WAIT,
            Some(l) if prefetch && a == l + 1 => 0,
            Some(_) => LINE_WAIT,
            None => READ_WAIT,
        };
        self.last = Some(a);
        (self.peek(a), wait)
    }

    pub fn write(&mut self, a: u32, v: u8) {
        let a = a as usize;
        let page = &mut self.pages[a / PAGE];
        if v == 0 && page.is_none() {
            return;
        }
        page.get_or_insert_with(|| Box::new([0; PAGE]))[a % PAGE] = v;
    }

    /// The pages that are not all 0, so equal contents save equally.
    pub fn save(&self, w: &mut StateWriter) {
        let used: Vec<_> = self
            .pages
            .iter()
            .enumerate()
            .filter_map(|(i, p)| Some((i, p.as_ref()?)))
            .filter(|(_, p)| p.iter().any(|&v| v != 0))
            .collect();
        w.bool(self.last.is_some());
        w.u32(self.last.unwrap_or(0));
        w.u16(used.len() as u16);
        for (i, p) in used {
            w.u16(i as u16);
            w.raw(&p[..]);
        }
    }

    pub fn load(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let mut new = Self::default();
        let (some, last) = (r.bool()?, r.u32()? % SIZE);
        new.last = some.then_some(last);
        for _ in 0..r.u16()? {
            let i = usize::from(r.u16()?);
            let page = new
                .pages
                .get_mut(i)
                .ok_or(StateError::Invalid("attic RAM page"))?;
            r.raw_into(&mut page.insert(Box::new([0; PAGE]))[..])?;
        }
        *self = new;
        Ok(())
    }
}
