//! ZX8302, the QL's "peripheral chip": the real-time clock, the serial
//! transmitter, the microdrive and network interface, the interrupt
//! register and the link to the IPC.
//!
//! | Address | Read | Write |
//! | --- | --- | --- |
//! | `$18000`–`$18003` | the clock, most significant byte first | `$18000` clears it, `$18001` steps it, `$18002` transmit control, `$18003` the IPC link |
//! | `$18020` | status | microdrive control |
//! | `$18021` | interrupts pending | interrupt clear and mask |
//! | `$18022`/`$18023` | microdrive data, track 1/2 | `$18022` transmit data |
//!
//! (QL Technical Guide 10.1 and 18.13.) The chip sees A0, A1 and A5 (QL
//! Service Manual 6.1.7): the area `$18000`–`$1BFFF` mirrors these eight
//! registers wherever A6 is clear (A6 set is the ZX8301).
//!
//! **Status** `$18020`: bit 1 transmit buffer full, 2 microdrive byte
//! ready, 3 gap, 4 DTR of SER1, 5 CTS of SER2, 6 IPC busy, 7 the IPC's
//! bit. **Microdrive control**: bit 0 select data, 1 select clock, 2
//! write, 3 erase. **Interrupts** `$18021`: bit 0 gap, 1 interface, 2
//! transmit, 3 frame, 4 external; writing a 1 to bits 0–4 clears them,
//! bits 5–7 are the masks of gap, interface and transmit. While anything
//! is pending the chip holds IPL1L: interrupt level 2. **Transmit
//! control** `$18002`: bits 0–2 the rate (19200 >> n baud), bits 3–4 the
//! mode (SER1, SER2, microdrive, network), bit 7 direct network output.
//!
//! **The clock**: a 32-bit count of seconds since 1961-01-01. Setting it
//! (read from the JS ROM's MT.SCLCK at `$195A`): a write to `$18000`
//! clears it, then each write to `$18001` adds one to the byte selected by
//! the one bit clear in bits 4–1 (`$EF` the most significant … `$FD` the
//! least). It starts at [`CLOCK_START`] at power-on and counts emulated
//! time (no host clock: determinism).
//!
//! **Microdrives** ([`Zx8302::mdv_byte`], once a byte time while MDV1 or
//! MDV2 is selected): the select clock bit arms the reader, which waits
//! for the preamble's two `$FF` and then delivers each byte with "byte
//! ready"; reading `$18022` or `$18023` takes it (the JS ROM reads them in
//! turn and waits for every byte). In microdrive mode a write to `$18022`
//! fills the transmit buffer and the write line records it; the erase
//! line alone erases. The gap interrupt comes on the gap's rising edge and
//! again on each clear while the gap stands and its mask is set ("Minerva
//! relies on this", MAME's ZX8302). With no drive selected the gap stands:
//! the ROM's microdrive driver then gives up after its count of tries.
//!
//! Sources: QL Technical Guide (Sinclair, 1984) sections 10 and 18; MAME
//! `src/mame/sinclair/zx8302.cpp`/`.h` (BSD-3-Clause) for the bits' names
//! and behaviour; the JS ROM for the clock and link routines. The
//! implementation is this project's own.

use mimic_core::{StateError, StateReader, StateWriter};
use std::collections::VecDeque;

use crate::ipc::Ipc;

/// 1984-01-12 00:00 (the QL's launch), in seconds since 1961-01-01.
pub const CLOCK_START: u32 = 725_846_400;

pub mod int {
    pub const GAP: u8 = 0x01;
    pub const INTERFACE: u8 = 0x02;
    pub const TRANSMIT: u8 = 0x04;
    pub const FRAME: u8 = 0x08;
    pub const EXTERNAL: u8 = 0x10;
    pub const MASK_GAP: u8 = 0x20;
}

pub mod status {
    pub const TX_FULL: u8 = 0x02;
    pub const RX_READY: u8 = 0x04;
    pub const GAP: u8 = 0x08;
    pub const BUSY: u8 = 0x40;
    pub const COMDATA: u8 = 0x80;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zx8302 {
    pub clock: u32,
    pub tctrl: u8,
    pub pending: u8,
    pub mask: u8,
    /// The last microdrive control write.
    pub mdctrl: u8,
    /// The select shift register: bit n set = drive n+1 selected.
    pub select: u8,
    /// The gap line of the selected drive (set with none).
    pub gap: bool,
    /// The byte being sent ends at this clock (0: none).
    pub tx_end: u64,
    pub tx_data: u8,
    /// Bytes the serial ports sent (SER1, SER2), for tools.
    pub sent: [Vec<u8>; 2],
    pub ipc: Ipc,
    /// The microdrive reader: looking for a preamble, delivering bytes.
    pub sync: Sync,
    prev_ff: bool,
    pub rx: u8,
    pub rx_ready: bool,
    /// The bytes waiting to be written to the microdrive: the chip takes
    /// two (a word for the two tracks) and reports full only then.
    pub mdv_tx: VecDeque<u8>,
    /// The write head has recorded since the write line went on.
    recording: bool,
}

/// The microdrive reader's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sync {
    #[default]
    Idle,
    /// Armed by the select clock bit: waiting for `$FF $FF` on a word.
    Search,
    Deliver,
}

/// Transmit control's mode bits: microdrive.
const MODE_MASK: u8 = 0x18;
const MODE_MDV: u8 = 0x10;
/// The microdrive transmit buffer's size.
const MDV_TX_LEN: usize = 2;

impl Default for Zx8302 {
    fn default() -> Self {
        Self::new()
    }
}

impl Zx8302 {
    pub fn new() -> Self {
        Self {
            clock: CLOCK_START,
            tctrl: 0,
            pending: 0,
            mask: 0,
            mdctrl: 0,
            select: 0,
            gap: true,
            tx_end: 0,
            tx_data: 0,
            sent: [Vec::new(), Vec::new()],
            ipc: Ipc::new(),
            sync: Sync::Idle,
            prev_ff: false,
            rx: 0,
            rx_ready: false,
            mdv_tx: VecDeque::new(),
            recording: false,
        }
    }

    /// One byte time of the selected microdrive (`None`: no drive
    /// selected, the gap stands): write, erase or read the byte under the
    /// head, raise the gap interrupt on the gap's rising edge, move the
    /// tape on.
    pub fn mdv_byte(&mut self, drive: Option<&mut drives_other::qlmdv::QlMicrodrive>) {
        let Some(d) = drive else {
            self.set_gap(true);
            return;
        };
        if self.mdctrl & 4 != 0 {
            // Recording starts with the first byte (till then the erase
            // head runs alone); later a late byte leaves a 0.
            match self.mdv_tx.pop_front() {
                Some(v) => {
                    d.write(v);
                    self.recording = true;
                }
                None if self.recording => d.write(0),
                None => d.erase(),
            }
            self.sync = Sync::Idle;
        } else {
            self.recording = false;
            if self.mdctrl & 8 != 0 {
                d.erase();
            }
            match d.under_head() {
                None => {
                    if self.sync == Sync::Deliver {
                        self.sync = Sync::Idle;
                    }
                    self.prev_ff = false;
                }
                Some((b, _)) => match self.sync {
                    Sync::Search => {
                        // The preamble's two $FF (one word of the two
                        // tracks); QDOS arms the search in its zeros.
                        if b == 0xff && self.prev_ff {
                            self.sync = Sync::Deliver;
                        }
                        self.prev_ff = b == 0xff;
                    }
                    Sync::Deliver => {
                        self.rx = b;
                        self.rx_ready = true;
                    }
                    Sync::Idle => {}
                },
            }
        }
        self.set_gap(d.gap());
        d.advance();
    }

    fn set_gap(&mut self, gap: bool) {
        if gap && !self.gap && self.mask & int::MASK_GAP != 0 {
            self.pending |= int::GAP;
        }
        self.gap = gap;
    }

    /// The QL's reset line: everything but the clock.
    pub fn reset(&mut self) {
        let clock = self.clock;
        let next_scan = self.ipc.next_scan;
        let matrix = self.ipc.matrix;
        *self = Self::new();
        self.clock = clock;
        self.ipc.next_scan = next_scan;
        self.ipc.matrix = matrix;
    }

    pub fn irq(&self) -> bool {
        self.pending != 0
    }

    pub fn raise(&mut self, bits: u8) {
        self.pending |= bits;
    }

    /// The register an address selects: A5, A1, A0.
    pub fn reg(addr: u32) -> u8 {
        (addr & 3) as u8 | ((addr >> 5 & 1) as u8) << 2
    }

    pub fn status(&self, now: u64) -> u8 {
        let mut v = 0;
        if self.tx_end != 0 || self.mdv_tx.len() >= MDV_TX_LEN {
            v |= status::TX_FULL;
        }
        if self.rx_ready {
            v |= status::RX_READY;
        }
        if self.gap {
            v |= status::GAP;
        }
        if self.ipc.busy(now) {
            v |= status::BUSY;
        }
        if self.ipc.comdata {
            v |= status::COMDATA;
        }
        v
    }

    /// Side-effect-free read (golden rule 2).
    pub fn peek(&self, reg: u8, now: u64) -> u8 {
        match reg {
            0..=3 => (self.clock >> (8 * (3 - reg))) as u8,
            4 => self.status(now),
            5 => self.pending,
            _ => self.rx,
        }
    }

    /// Reading a microdrive data register takes the byte.
    pub fn read(&mut self, reg: u8, now: u64) -> u8 {
        if reg >= 6 {
            self.rx_ready = false;
        }
        self.peek(reg, now)
    }

    pub fn write(&mut self, reg: u8, v: u8, now: u64) {
        match reg {
            0 => self.clock = 0,
            1 => {
                for byte in 0..4 {
                    if v & (2 << byte) == 0 {
                        let shift = 8 * byte;
                        let b = (self.clock >> shift) as u8;
                        self.clock =
                            self.clock & !(0xff << shift) | u32::from(b.wrapping_add(1)) << shift;
                    }
                }
            }
            2 => self.tctrl = v,
            3 => self.ipc.link_write(v, now),
            4 => self.mdv_control(v),
            5 => {
                self.mask = v & 0xe0;
                self.pending &= !(v & 0x1f);
                if self.mask & int::MASK_GAP != 0 && self.gap {
                    self.pending |= int::GAP;
                }
            }
            6 if self.tctrl & MODE_MASK == MODE_MDV => {
                if self.mdv_tx.len() < MDV_TX_LEN {
                    self.mdv_tx.push_back(v);
                }
            }
            // A byte out of a serial port: 11 bits (start, eight, two stop)
            // at the rate.
            6 if self.tctrl & 0x10 == 0 => {
                let baud = 19_200u64 >> (self.tctrl & 7);
                self.tx_end = now + 11 * u64::from(crate::CPU_HZ) / baud;
                self.tx_data = v;
            }
            _ => {}
        }
    }

    fn mdv_control(&mut self, v: u8) {
        // The select chain shifts on the clock's falling edge.
        if self.mdctrl & 2 != 0 && v & 2 == 0 {
            self.select = self.select << 1 | (self.mdctrl & 1);
        }
        // The select clock also clears the reader and arms its preamble
        // search; dropping the write line drops the byte waiting (MAME).
        if v & 2 != 0 {
            self.rx_ready = false;
            self.sync = Sync::Search;
            self.prev_ff = false;
        }
        if v & 4 == 0 {
            self.mdv_tx.clear();
        }
        self.mdctrl = v;
    }

    /// The drive selected (0 = MDV1), if any: the first set bit of the
    /// chain.
    pub fn selected(&self) -> Option<usize> {
        (self.select != 0).then(|| self.select.trailing_zeros() as usize)
    }

    /// The byte being sent has gone.
    pub fn tx_done(&mut self) {
        self.tx_end = 0;
        let port = usize::from(self.tctrl >> 3 & 1);
        if self.tctrl & 0x10 == 0 {
            self.sent[port].push(self.tx_data);
        }
        self.pending |= int::TRANSMIT;
    }

    pub fn save(&self, w: &mut StateWriter) {
        w.chunk(*b"Z832", 1, |w| {
            w.u32(self.clock);
            w.u8(self.tctrl);
            w.u8(self.pending);
            w.u8(self.mask);
            w.u8(self.mdctrl);
            w.u8(self.select);
            w.bool(self.gap);
            w.u64(self.tx_end);
            w.u8(self.tx_data);
            w.u8(self.sync as u8);
            w.bool(self.prev_ff);
            w.u8(self.rx);
            w.bool(self.rx_ready);
            w.bytes(&self.mdv_tx.iter().copied().collect::<Vec<_>>());
            w.bool(self.recording);
        });
        self.ipc.save(w);
    }

    pub fn load(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let (_, mut c) = r.chunk(*b"Z832", 1)?;
        let mut s = Self::new();
        s.clock = c.u32()?;
        s.tctrl = c.u8()?;
        s.pending = c.u8()? & 0x1f;
        s.mask = c.u8()? & 0xe0;
        s.mdctrl = c.u8()?;
        s.select = c.u8()?;
        s.gap = c.bool()?;
        s.tx_end = c.u64()?;
        s.tx_data = c.u8()?;
        s.sync = match c.u8()? {
            0 => Sync::Idle,
            1 => Sync::Search,
            2 => Sync::Deliver,
            _ => return Err(StateError::Invalid("zx8302 microdrive reader")),
        };
        s.prev_ff = c.bool()?;
        s.rx = c.u8()?;
        s.rx_ready = c.bool()?;
        let waiting = c.bytes()?;
        if waiting.len() > MDV_TX_LEN {
            return Err(StateError::Invalid("zx8302 microdrive buffer"));
        }
        s.mdv_tx = waiting.iter().copied().collect();
        s.recording = c.bool()?;
        s.ipc.load(r)?;
        s.sent = std::mem::take(&mut self.sent);
        *self = s;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_is_set_as_the_rom_does() {
        let mut z = Zx8302::new();
        z.write(0, 0, 0);
        assert_eq!(z.clock, 0);
        // $12345678: $12 steps of $EF, $34 of $F7, $56 of $FB, $78 of $FD.
        for (v, n) in [(0xef, 0x12), (0xf7, 0x34), (0xfb, 0x56), (0xfd, 0x78)] {
            for _ in 0..n {
                z.write(1, v, 0);
            }
        }
        assert_eq!(z.clock, 0x1234_5678);
        assert_eq!(z.peek(0, 0), 0x12);
        assert_eq!(z.peek(3, 0), 0x78);
    }

    #[test]
    fn interrupts_clear_and_the_gap_comes_back() {
        let mut z = Zx8302::new();
        z.raise(int::FRAME);
        assert!(z.irq());
        z.write(5, 0x08, 0);
        assert!(!z.irq());
        z.write(5, int::MASK_GAP, 0);
        assert_eq!(z.pending, int::GAP, "the gap stands");
        z.write(5, int::MASK_GAP | int::GAP, 0);
        assert_eq!(z.pending, int::GAP, "raised again");
    }

    #[test]
    fn registers_by_a5_a1_a0() {
        assert_eq!(Zx8302::reg(0x18000), 0);
        assert_eq!(Zx8302::reg(0x18003), 3);
        assert_eq!(Zx8302::reg(0x18020), 4);
        assert_eq!(Zx8302::reg(0x18023), 7);
        assert_eq!(Zx8302::reg(0x19021), 5, "mirrored");
    }

    #[test]
    fn the_reader_finds_the_preamble_and_the_writer_records() {
        use drives_other::qlmdv::{QlMicrodrive, GAP_LEN};
        use media::qlmdv::{Cartridge, SECTOR_LEN};
        use mimic_core::media::{Media, MediaKind, MediaSlot};
        let mut s = [0u8; SECTOR_LEN];
        s[10..14].copy_from_slice(&[0xff, 0xff, 0xff, 0x2a]);
        let image = Cartridge { sectors: vec![s] }.to_bytes();
        let mut d = QlMicrodrive::new();
        let backend = media_backends_free::Mem(image);
        d.insert(Media {
            name: "t.mdv".into(),
            kind: MediaKind::Disk,
            backend: Box::new(backend),
        })
        .unwrap();
        let mut z = Zx8302::new();
        z.write(5, int::MASK_GAP, 0);
        z.pending = 0;
        // Into the gap, then 5 bytes into the preamble; arm the reader.
        for _ in 0..GAP_LEN + 5 {
            z.mdv_byte(Some(&mut d));
        }
        assert!(!z.gap);
        z.write(4, 0x02, 0);
        for _ in 5..12 {
            z.mdv_byte(Some(&mut d));
            assert!(!z.rx_ready, "the preamble is not delivered");
        }
        z.mdv_byte(Some(&mut d));
        assert_eq!(z.status(0) & status::RX_READY, status::RX_READY);
        assert_eq!(z.read(6, 0), 0xff, "the flag");
        assert!(!z.rx_ready);
        z.mdv_byte(Some(&mut d));
        assert_eq!(z.read(7, 0), 0x2a, "the sector number");
        // To the header's end: the gap rises and interrupts.
        for _ in 14..=28 {
            z.mdv_byte(Some(&mut d));
        }
        assert!(z.gap);
        assert_eq!(z.pending & int::GAP, int::GAP);
        // Write in the gap: recording starts with the first byte.
        z.write(2, 0x10, 0);
        z.write(4, 0x0e, 0);
        z.mdv_byte(Some(&mut d));
        // Two bytes fill the buffer (a third is lost), each byte time
        // takes one.
        z.write(6, 0x5a, 0);
        assert_eq!(z.status(0) & status::TX_FULL, 0, "one byte: not full");
        z.write(6, 0x5b, 0);
        assert_eq!(z.status(0) & status::TX_FULL, status::TX_FULL);
        z.write(6, 0x99, 0);
        z.mdv_byte(Some(&mut d));
        assert_eq!(z.status(0) & status::TX_FULL, 0);
        z.mdv_byte(Some(&mut d));
        let blocks = d.blocks();
        assert!(blocks.iter().any(|(_, b)| b == &[0x5a, 0x5b]), "{blocks:?}");
    }

    /// A media backend in memory.
    mod media_backends_free {
        use mimic_core::media::{MediaBackend, MediaError};

        pub struct Mem(pub Vec<u8>);

        impl MediaBackend for Mem {
            fn len(&self) -> u64 {
                self.0.len() as u64
            }
            fn read(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), MediaError> {
                buf.copy_from_slice(&self.0[offset as usize..offset as usize + buf.len()]);
                Ok(())
            }
            fn write(&mut self, offset: u64, data: &[u8]) -> Result<(), MediaError> {
                self.0[offset as usize..offset as usize + data.len()].copy_from_slice(data);
                Ok(())
            }
            fn commit(&mut self) -> Result<(), MediaError> {
                Ok(())
            }
        }
    }

    #[test]
    fn the_select_chain_shifts() {
        let mut z = Zx8302::new();
        // The ROM's md_selec for drive 1: select bit clocked once.
        z.write(4, 0x03, 0);
        z.write(4, 0x01, 0);
        assert_eq!(z.select, 0x01);
        z.write(4, 0x02, 0);
        z.write(4, 0x00, 0);
        assert_eq!(z.select, 0x02, "moved on to drive 2");
    }
}
