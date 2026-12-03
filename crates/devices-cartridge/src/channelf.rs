//! Videocarts of the Fairchild Channel F and the Saba Videoplay: ROM from
//! `$0800` and, in a few, hardware of their own.
//!
//! An image carries no header, so nothing in it tells what the cartridge
//! holds besides ROM. A plain image (up to 8 KB, `$0800`–`$27FF`) therefore
//! gets everything the commercial cartridges had; a program that does not
//! know a part never touches it. A longer plain image (homebrew for a flash
//! cartridge, up to `$FFFF`) lies flat from `$0800` with the 2 KB of RAM at
//! `$2800` over it, and has neither the 2102 nor the lamp:
//!
//! - **A 2102 static RAM** (1024 × 1 bit) behind two I/O ports of the
//!   cartridge's 3851: `$24`/`$25` in Videocart 10 (Maze), `$20`/`$21` in
//!   Videocart 18 (Hangman), wired alike. The first port: bit 0 write
//!   (1) or read (0), bit 1 address line A3, bit 2 A2, bit 3 the bit to
//!   write, bit 7 the bit read (only while bit 0 is 0; else the port reads
//!   what was written). The second port carries the other address lines:
//!   bit 0 A0, bit 1 A4, bit 2 A5, bit 3 A6, bit 4 A1, bit 5 A7, bit 6 A8,
//!   bit 7 A9.
//! - **2 KB of RAM at `$2800`–`$2FFF`** (Saba's Videocart 20, Schach, on a
//!   3853 memory interface with four 2114s).
//! - **Schach's lamp**, a flip-flop: a write to `$3800`–`$3FFF` puts it
//!   out, an access to an address with A15 high lights it
//!   ([`ChfCart::led`]).
//!
//! **The multi-cartridge** (Sean Riddle's and e5frog's, an image of 256 KB)
//! has the 2 KB of RAM too and a write-only latch at `$3000`–`$3FFF`: bits
//! 0–4 choose an 8 KB bank for `$0800`–`$27FF`, bit 5 adds `$1000` to the
//! place in it. A reset clears the latch: bank 0 holds the menu.
//!
//! **The 3853 static memory interface's timer and interrupt** (ports
//! `$0C`–`$0F`; a plain image and the multi-cartridge have it here,
//! Schach's board carries the chip; in a longer image `$0C` is the Saba
//! Module's bank latch instead):
//!
//! - `$0C`/`$0D`: the interrupt vector's upper and lower byte (read back
//!   as written).
//! - `$0E`: interrupt control, bits 0–1: `01` external interrupt (no
//!   source here), `11` timer interrupt, else none. Reads 0.
//! - `$0F`: the timer, an 8-bit shift register stepped every 31 periods
//!   of Φ: shifted left, the new bit 0 the inverted XOR of bits 3, 4, 5
//!   and 7. Fairchild's table of timer counts follows from it: a value's
//!   count is its distance from `$7F` (`$FE` 254, `$FD` 253 … `$0E` 10,
//!   `$BF` 1, `$7F` 0). The interrupt comes after that many steps and
//!   then every 255; `$FF` holds the timer. A write loads it and drops a
//!   pending request. A time-out asks for an interrupt only while the
//!   timer interrupt is enabled (it is not remembered otherwise); the
//!   processor taking it gets the vector with bit 7 clear and drops the
//!   request. Reads 0.
//!
//! **The Saba Module's timer** (ports `$08`–`$0B`; BensonRSI's RP2040
//! cartridge, which the demo "TRSI Channel T" is written for). It looks
//! like a 3853 but is not one, and every cartridge has it here too:
//!
//! - `$08`/`$09`: the interrupt vector's upper and lower byte, given as
//!   written.
//! - `$0A`: control; the timer starts while bits 0–1 are `11`, a period's
//!   end asks for an interrupt while they are not `00`.
//! - `$0B`: the timer value. Its count comes from Fairchild's table as
//!   above, but one count lasts 806 µs of real time (the 3853's 15.5 µs
//!   times 52), and the timer repeats with the same period instead of
//!   255 counts. Writing the value it already runs with does not start
//!   it again; `$FF` stops it. The request falls when the processor takes
//!   the interrupt. A reset stops it and clears the four ports.
//!
//! **The Saba Module's bank latch** (port `$0C`, in an image longer than
//! 8 KB; such an image may be up to 126 KB). `$C000`–`$FFFF` are four
//! windows of 4 KB. Behind the flat image's 62 KB (address `$10000`,
//! offset `$F800` in the image) lie up to sixteen extension ROMs of 4 KB.
//! A write of `window << 4 | extension` (bits 4–5 and 0–3) shows that
//! extension in that window; with bit 7 set the window shows the flat
//! image again. Each window keeps what it was last given; a reset gives
//! all four back to the flat image. The port reads back as written.
//! This follows the module's description (`src/RomMapper.md`). Its
//! firmware of 2026-12 differs: it takes the extensions from offset
//! `$10000` of the image, has room for eight of them and gives a window
//! back from `$800` too far up in the image; no program is known to use
//! the latch, so which of the two a program expects is not verified.
//!
//! Not built: the 3851s' timers and interrupts, the 3853's external
//! interrupt input (nothing is wired to it), the Saba Module's clearing
//! of the RAM on a reset (and it reads 0, not `$FF`, behind an image's
//! end).
//!
//! Sources: the VES wiki (<https://channelf.se/veswiki/>: the port list,
//! the disassemblies of Videocart 10, Videocart 18 and Saba Videoplay 20,
//! the multi-cart menu); Sean Riddle's Channel F pages
//! (<https://seanriddle.com/chanf.html>: the 2102's wiring, Schach's
//! board, the multi-cartridge); MAME's `bus/chanf/rom.cpp` and
//! `machine/f3853.cpp` (the timer's taps, period and request rules) read
//! for the facts above, 2026-12-03; Fairchild's *F8 Guide to Programming*
//! (appendix C "Timer Counts", sections 2.5.4 and 8.3); the Saba Module's
//! readme and firmware (<https://github.com/BensonRSI/Saba_Module>,
//! GPL-3.0: `src/core0.c`, `src/modul/romc.S`, read for the ports and the
//! timer's rules) and the demo's `include/irq.inc`
//! (<https://github.com/trsi-group/channel_t>). The implementation is
//! this project's own.

use mimic_core::media::MediaError;
use mimic_core::{StateError, StateReader, StateWriter};

use crate::slot::CartSlot;

/// The cartridge's first address.
pub const BASE: u16 = 0x0800;
/// The largest plain image of a commercial cartridge: `$0800`–`$27FF`.
pub const MAX_PLAIN: usize = 0x2000;
/// The largest flat image: `$0800`–`$FFFF`.
pub const MAX_FLAT: usize = 0xf800;
/// The Saba Module's windows: four of 4 KB from `$C000`.
const WINDOW_AT: u16 = 0xc000;
const WINDOW_SIZE: usize = 0x1000;
/// The largest image with the Saba Module's sixteen extension ROMs.
pub const MAX_MODULE: usize = MAX_FLAT + 16 * WINDOW_SIZE;
/// A window showing the flat image.
const NO_EXTENSION: u8 = 0xff;
/// The multi-cartridge's image.
pub const MULTI_SIZE: usize = 0x4_0000;
const RAM_AT: u16 = 0x2800;
const RAM_SIZE: usize = 0x800;
/// Periods of Φ per step of the 3853's timer.
const TIMER_STEP: u32 = 31;

/// Microseconds per count of the Saba Module's timer.
const MODULE_COUNT_US: u64 = 806;

/// Fairchild's timer count of the value `v`: the steps the shift register
/// takes from it to `$7F`; `None` for `$FF`, which holds it.
fn timer_count(v: u8) -> Option<u32> {
    if v == 0xff {
        return None;
    }
    let (mut reg, mut count) = (v, 0);
    while reg != 0x7f {
        let bit = !(reg >> 3 ^ reg >> 4 ^ reg >> 5 ^ reg >> 7) & 1;
        reg = reg << 1 | bit;
        count += 1;
    }
    Some(count)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChfCart {
    rom: Vec<u8>,
    multi: bool,
    /// The multi-cartridge's latch.
    pub bank: u8,
    /// The RAM at `$2800`.
    ram: Vec<u8>,
    /// The 2102's cells.
    bits: Vec<u8>,
    /// What was written to the 2102's two ports.
    pub port_a: u8,
    pub port_b: u8,
    /// Schach's lamp is lit.
    pub led: bool,
    /// The 3853's interrupt vector (ports `$0C`/`$0D`).
    pub vector: u16,
    /// The 3853's interrupt control (port `$0E`, two bits).
    pub control: u8,
    /// Periods of Φ until the 3853's timer times out; 0: it stands.
    pub timer_left: u32,
    /// The 3853 asks for an interrupt.
    pub request: bool,
    /// The Saba Module's ports `$08`–`$0B` as written.
    pub module: [u8; 4],
    /// The timer value the Saba Module's timer runs with (`$FF`: none).
    module_value: u8,
    /// Periods of Φ until the Saba Module's timer ends its period; 0: it
    /// stands.
    module_left: u32,
    /// The Saba Module asks for an interrupt.
    pub module_request: bool,
    /// The console's clock, for the Saba Module's real-time timer.
    clock_hz: u32,
    /// The Saba Module's port `$0C` as written.
    pub window_port: u8,
    /// The extension ROM each of the Saba Module's four windows shows;
    /// [`NO_EXTENSION`]: the flat image.
    windows: [u8; 4],
}

impl ChfCart {
    /// A cartridge from a raw ROM image.
    pub fn parse(bytes: &[u8]) -> Result<Self, MediaError> {
        let multi = bytes.len() == MULTI_SIZE;
        if bytes.is_empty() || (bytes.len() > MAX_MODULE && !multi) {
            return Err(MediaError::Format(format!(
                "cartridge image of {} bytes (up to 126 KB, or a multi-cartridge of 256 KB)",
                bytes.len()
            )));
        }
        Ok(Self {
            rom: bytes.to_vec(),
            multi,
            bank: 0,
            ram: vec![0; RAM_SIZE],
            bits: vec![0; 1024],
            port_a: 0,
            port_b: 0,
            led: false,
            vector: 0,
            control: 0,
            timer_left: 0,
            request: false,
            module: [0; 4],
            module_value: 0xff,
            module_left: 0,
            module_request: false,
            clock_hz: 2_000_000,
            window_port: 0,
            windows: [NO_EXTENSION; 4],
        })
    }

    pub fn is_multi(&self) -> bool {
        self.multi
    }

    /// A commercial cartridge's image: it gets the 2102 and the lamp.
    fn is_plain(&self) -> bool {
        !self.multi && self.rom.len() <= MAX_PLAIN
    }

    pub fn rom(&self) -> &[u8] {
        &self.rom
    }

    pub fn ram(&self) -> &[u8] {
        &self.ram
    }

    pub fn ram_mut(&mut self) -> &mut [u8] {
        &mut self.ram
    }

    /// The console's clock in Hz (the Saba Module's timer counts real
    /// time).
    pub fn set_clock_hz(&mut self, hz: u32) {
        self.clock_hz = hz;
    }

    /// The Saba Module's period in periods of Φ for a timer value.
    fn module_period(&self, v: u8) -> u32 {
        let count = u64::from(timer_count(v).unwrap_or(0));
        (count * MODULE_COUNT_US * u64::from(self.clock_hz) / 1_000_000) as u32
    }

    /// The Saba Module looks at its ports: a new timer value starts the
    /// timer while it is enabled.
    fn module_control(&mut self) {
        let v = self.module[3];
        if v != self.module_value && self.module[2] & 3 == 3 {
            self.module_value = v;
            self.module_left = self.module_period(v);
        }
    }

    /// Power-on: the RAMs lose their contents.
    pub fn power_on(&mut self) {
        self.ram.fill(0);
        self.bits.fill(0);
        self.port_a = 0;
        self.port_b = 0;
        self.led = false;
        self.bank = 0;
        self.vector = 0;
        self.reset();
    }

    /// The console's reset button: the multi-cartridge's latch and the
    /// 3853's interrupt control hear it.
    pub fn reset(&mut self) {
        self.bank = 0;
        self.control = 0;
        self.request = false;
        self.timer_left = 0;
        self.module = [0; 4];
        self.module_value = 0xff;
        self.module_left = 0;
        self.module_request = false;
        self.window_port = 0;
        self.windows = [NO_EXTENSION; 4];
    }

    /// A longer image: the Saba Module's, with its bank latch.
    fn has_windows(&self) -> bool {
        !self.multi && self.rom.len() > MAX_PLAIN
    }

    /// The extension ROM in each of the Saba Module's windows (`None`:
    /// the flat image).
    pub fn windows(&self) -> [Option<u8>; 4] {
        self.windows.map(|e| (e != NO_EXTENSION).then_some(e))
    }

    /// One period of Φ passes.
    #[inline]
    pub fn clock(&mut self) {
        if self.timer_left != 0 {
            self.timer_left -= 1;
            if self.timer_left == 0 {
                self.request |= self.control & 3 == 3;
                self.timer_left = 255 * TIMER_STEP;
            }
        }
        if self.module_left != 0 {
            self.module_left -= 1;
            if self.module_left == 0 {
                self.module_request |= self.module[2] & 3 != 0;
                self.module_left = self.module_period(self.module_value);
            }
        }
    }

    /// The interrupt request line.
    #[inline]
    pub fn irq(&self) -> bool {
        self.module_request || self.request && self.control & 3 == 3
    }

    /// The processor takes the interrupt: the timer's vector; the request
    /// is dropped.
    pub fn irq_vector(&mut self) -> u16 {
        if self.module_request {
            self.module_request = false;
            return u16::from(self.module[0]) << 8 | u16::from(self.module[1]);
        }
        self.request = false;
        self.vector & !0x80
    }

    /// Side-effect-free read of `$0800`–`$FFFF`; `$FF` where nothing is.
    pub fn peek(&self, addr: u16) -> u8 {
        match addr {
            RAM_AT..=0x2fff => self.ram[usize::from(addr - RAM_AT)],
            BASE..=0x27ff if self.multi => {
                let at = usize::from(addr - BASE)
                    + usize::from(self.bank & 0x1f) * 0x2000
                    + usize::from(self.bank >> 5 & 1) * 0x1000;
                self.rom.get(at).copied().unwrap_or(0xff)
            }
            WINDOW_AT..=0xffff
                if !self.multi && self.windows[usize::from(addr >> 12 & 3)] != NO_EXTENSION =>
            {
                let extension = usize::from(self.windows[usize::from(addr >> 12 & 3)]);
                let at = MAX_FLAT + extension * WINDOW_SIZE + usize::from(addr & 0x0fff);
                self.rom.get(at).copied().unwrap_or(0xff)
            }
            // A flat image goes on behind the RAM.
            BASE..=0xffff if !self.multi => self
                .rom
                .get(usize::from(addr - BASE))
                .copied()
                .unwrap_or(0xff),
            _ => 0xff,
        }
    }

    /// A read by the processor.
    pub fn read(&mut self, addr: u16) -> u8 {
        if self.is_plain() && addr >= 0x8000 {
            self.led = true;
        }
        self.peek(addr)
    }

    /// A write by the processor.
    pub fn write(&mut self, addr: u16, v: u8) {
        match addr {
            RAM_AT..=0x2fff => self.ram[usize::from(addr - RAM_AT)] = v,
            0x3000..=0x3fff if self.multi => self.bank = v & 0x3f,
            0x3800..=0x3fff if self.is_plain() => self.led = false,
            0x8000..=0xffff if self.is_plain() => self.led = true,
            _ => {}
        }
    }

    /// The cartridge answers this I/O port.
    pub fn has_port(&self, port: u8) -> bool {
        match port {
            0x08..=0x0c => true,
            0x0d..=0x0f => !self.has_windows(),
            0x20 | 0x21 | 0x24 | 0x25 => self.is_plain(),
            _ => false,
        }
    }

    /// The 2102's cell the two ports address.
    fn cell(&self) -> usize {
        let (a, b) = (usize::from(self.port_a), usize::from(self.port_b));
        (b & 1)
            | (b >> 4 & 1) << 1
            | (a >> 2 & 1) << 2
            | (a >> 1 & 1) << 3
            | (b >> 1 & 7) << 4
            | (b >> 5 & 7) << 7
    }

    /// What a read of a port gives (no side effects).
    pub fn port_in(&self, port: u8) -> u8 {
        match port {
            0x08..=0x0b => return self.module[usize::from(port - 8)],
            0x0c if self.has_windows() => return self.window_port,
            0x0c => return (self.vector >> 8) as u8,
            0x0d => return self.vector as u8,
            0x0e | 0x0f => return 0,
            _ => {}
        }
        if port & 1 == 1 {
            self.port_b
        } else if self.port_a & 1 == 0 {
            self.port_a & 0x7f | self.bits[self.cell()] << 7
        } else {
            self.port_a
        }
    }

    pub fn port_out(&mut self, port: u8, v: u8) {
        match port {
            0x08..=0x0b => {
                self.module[usize::from(port - 8)] = v;
                if port == 0x0b && v == 0xff {
                    self.module_value = v;
                    self.module_left = 0;
                }
                return self.module_control();
            }
            0x0c if self.has_windows() => {
                self.window_port = v;
                let window = usize::from(v >> 4 & 3);
                self.windows[window] = if v & 0x80 != 0 {
                    NO_EXTENSION
                } else {
                    v & 0x0f
                };
                return;
            }
            0x0c => return self.vector = self.vector & 0x00ff | u16::from(v) << 8,
            0x0d => return self.vector = self.vector & 0xff00 | u16::from(v),
            0x0e => return self.control = v & 3,
            0x0f => {
                self.request = false;
                // A count of 0 is due at once: with the next clock.
                self.timer_left = timer_count(v).map_or(0, |n| (n * TIMER_STEP).max(1));
                return;
            }
            _ => {}
        }
        if port & 1 == 1 {
            self.port_b = v;
        } else {
            self.port_a = v;
            if v & 1 != 0 {
                let cell = self.cell();
                self.bits[cell] = v >> 3 & 1;
            }
        }
    }

    pub fn save(&self, w: &mut StateWriter) {
        w.chunk(*b"CHFC", 1, |w| {
            w.u8(self.bank);
            w.bytes(&self.ram);
            w.bytes(&self.bits);
            w.u8(self.port_a);
            w.u8(self.port_b);
            w.bool(self.led);
            w.u16(self.vector);
            w.u8(self.control);
            w.u32(self.timer_left);
            w.bool(self.request);
            w.bytes(&self.module);
            w.u8(self.module_value);
            w.u32(self.module_left);
            w.bool(self.module_request);
            w.u8(self.window_port);
            w.bytes(&self.windows);
        });
    }

    pub fn load(&mut self, r: &mut StateReader<'_>) -> Result<(), StateError> {
        let (_, mut c) = r.chunk(*b"CHFC", 1)?;
        let bank = c.u8()? & 0x3f;
        let (ram, bits) = (c.bytes()?, c.bytes()?);
        if ram.len() != RAM_SIZE || bits.len() != 1024 {
            return Err(StateError::Invalid("cartridge RAM size"));
        }
        let (port_a, port_b, led) = (c.u8()?, c.u8()?, c.bool()?);
        let (vector, control) = (c.u16()?, c.u8()? & 3);
        let timer_left = c.u32()?.min(255 * TIMER_STEP);
        let request = c.bool()?;
        let module: [u8; 4] = c
            .bytes()?
            .try_into()
            .map_err(|_| StateError::Invalid("cartridge ports"))?;
        let module_value = c.u8()?;
        // The longest period: 254 counts of 806 µs, at any clock below 4 MHz.
        let module_left = c.u32()?.min(254 * 806 * 4);
        self.module_request = c.bool()?;
        self.window_port = c.u8()?;
        let windows: [u8; 4] = c
            .bytes()?
            .try_into()
            .map_err(|_| StateError::Invalid("cartridge windows"))?;
        self.windows = windows.map(|e| if e < 16 { e } else { NO_EXTENSION });
        self.module = module;
        self.module_value = module_value;
        self.module_left = if module_value == 0xff { 0 } else { module_left };
        self.request = request;
        self.vector = vector;
        self.control = control;
        self.timer_left = timer_left;
        self.bank = bank;
        self.ram.copy_from_slice(ram);
        for (cell, bit) in self.bits.iter_mut().zip(bits) {
            *cell = bit & 1;
        }
        self.port_a = port_a;
        self.port_b = port_b;
        self.led = led;
        Ok(())
    }
}

/// The Channel F's cartridge slot.
pub fn slot() -> CartSlot<ChfCart> {
    CartSlot::new(ChfCart::parse, |_| None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_rom_ram_and_the_lamp() {
        let mut rom = vec![0u8; 0x800];
        rom[0] = 0x55;
        rom[0x7ff] = 0x99;
        let mut c = ChfCart::parse(&rom).unwrap();
        assert!(!c.is_multi());
        assert_eq!((c.peek(0x0800), c.peek(0x0fff)), (0x55, 0x99));
        assert_eq!(c.peek(0x1000), 0xff, "nothing behind the ROM");
        c.write(0x2800, 0x12);
        c.write(0x2fff, 0x34);
        assert_eq!((c.peek(0x2800), c.peek(0x2fff)), (0x12, 0x34));
        assert!(!c.led);
        c.write(0x8000, 0);
        assert!(c.led);
        c.write(0x3800, 0);
        assert!(!c.led);
        assert_eq!(c.read(0x8000), 0xff);
        assert!(c.led);
        c.power_on();
        assert_eq!((c.peek(0x2800), c.led), (0, false));
        assert!(ChfCart::parse(&[]).is_err());
        assert!(ChfCart::parse(&vec![0; MAX_MODULE + 1]).is_err());
    }

    #[test]
    fn a_flat_image_goes_on_behind_the_ram() {
        let mut rom = vec![0u8; 0xb000];
        rom[0] = 0x55;
        rom[0x2000] = 0x11; // $2800: under the RAM
        rom[0x2800] = 0x22; // $3000
        rom[0xafff] = 0x33; // $B7FF
        let mut c = ChfCart::parse(&rom).unwrap();
        assert!(!c.is_multi() && !c.has_port(0x24));
        assert_eq!(
            (c.peek(0x0800), c.peek(0x3000), c.peek(0xb7ff)),
            (0x55, 0x22, 0x33)
        );
        assert_eq!(c.peek(0xb800), 0xff);
        assert_eq!(c.peek(0x2800), 0, "the RAM, not the image");
        c.write(0x2800, 0x12);
        c.write(0x3000, 0x1f);
        assert_eq!(
            (c.read(0x2800), c.read(0x3000), c.read(0x9000)),
            (0x12, 0x22, 0)
        );
        assert!(!c.led, "no lamp here");
    }

    #[test]
    fn the_2102_keeps_one_bit_per_address() {
        let mut c = ChfCart::parse(&[0x55; 0x800]).unwrap();
        assert!(c.has_port(0x24) && c.has_port(0x21) && !c.has_port(0x22));
        // Every cell: its address's parity.
        let ports = |cell: usize| {
            let b = (cell & 1) | (cell >> 1 & 1) << 4 | (cell >> 4 & 7) << 1 | (cell >> 7 & 7) << 5;
            let a = (cell >> 2 & 1) << 2 | (cell >> 3 & 1) << 1;
            (a as u8, b as u8)
        };
        for cell in 0..1024usize {
            let (a, b) = ports(cell);
            let bit = (cell.count_ones() & 1) as u8;
            c.port_out(0x25, b);
            c.port_out(0x24, a | bit << 3 | 1);
            assert_eq!(c.port_in(0x24), a | bit << 3 | 1, "writing: the latch");
        }
        for cell in 0..1024usize {
            let (a, b) = ports(cell);
            c.port_out(0x21, b);
            c.port_out(0x20, a);
            assert_eq!(c.port_in(0x20) >> 7, (cell.count_ones() & 1) as u8);
            assert_eq!(c.port_in(0x21), b);
        }
        let mut w = StateWriter::new();
        c.save(&mut w);
        let data = w.into_bytes();
        let mut d = ChfCart::parse(&[0x55; 0x800]).unwrap();
        d.load(&mut StateReader::new(&data)).unwrap();
        assert_eq!(d, c);
    }

    #[test]
    fn the_saba_module_windows_show_extension_roms() {
        // The flat 62 KB and five extension ROMs; every 4 KB marked.
        let mut rom = vec![0u8; MAX_FLAT + 5 * WINDOW_SIZE];
        rom[0] = 0x55;
        for window in 0..4 {
            rom[0xc000 - 0x800 + window * WINDOW_SIZE] = 0xb0 | window as u8;
        }
        for extension in 0..5 {
            rom[MAX_FLAT + extension * WINDOW_SIZE] = 0xe0 | extension as u8;
            rom[MAX_FLAT + extension * WINDOW_SIZE + 0xfff] = 0x70 | extension as u8;
        }
        let mut c = ChfCart::parse(&rom).unwrap();
        assert!(!c.is_multi() && c.has_port(0x0c) && !c.has_port(0x0d));
        assert_eq!(c.windows(), [None; 4]);
        assert_eq!((c.peek(0xc000), c.peek(0xf000)), (0xb0, 0xb3));
        // Extension 1 into window 2, extension 4 into window 0.
        c.port_out(0x0c, 0x21);
        c.port_out(0x0c, 0x04);
        assert_eq!(c.port_in(0x0c), 0x04);
        assert_eq!(c.windows(), [Some(4), None, Some(1), None]);
        assert_eq!((c.peek(0xe000), c.peek(0xefff)), (0xe1, 0x71));
        assert_eq!((c.peek(0xc000), c.peek(0xcfff)), (0xe4, 0x74));
        assert_eq!((c.peek(0xd000), c.peek(0xf000)), (0xb1, 0xb3));
        assert_eq!(c.peek(0xbfff), 0, "the fixed ROM stays");
        // An extension the image does not hold.
        c.port_out(0x0c, 0x3f);
        assert_eq!(c.peek(0xf000), 0xff);
        let mut w = StateWriter::new();
        c.save(&mut w);
        let data = w.into_bytes();
        let mut d = ChfCart::parse(&rom).unwrap();
        d.load(&mut StateReader::new(&data)).unwrap();
        assert_eq!(d, c);
        // Bit 7 gives a window back.
        c.port_out(0x0c, 0xa0);
        assert_eq!(c.peek(0xe000), 0xb2);
        assert_eq!(c.windows(), [Some(4), None, None, Some(15)]);
        c.reset();
        assert_eq!(c.windows(), [None; 4]);
        assert_eq!((c.peek(0xc000), c.port_in(0x0c)), (0xb0, 0));

        // A plain image has the 3853's vector at $0C, no latch.
        let mut plain = ChfCart::parse(&[0x55; 0x800]).unwrap();
        plain.port_out(0x0c, 0x21);
        assert_eq!(plain.windows(), [None; 4]);
        assert_eq!(plain.vector, 0x2100);
    }

    #[test]
    fn the_3853_timer_asks_for_interrupts() {
        // Fairchild's table of timer counts.
        for (v, count) in [
            (0xfeu8, 254),
            (0xfd, 253),
            (0xfb, 252),
            (0x1d, 243),
            (0xa9, 200),
            (0x33, 131),
            (0xc4, 100),
            (0x00, 24),
            (0x01, 23),
            (0x0e, 10),
            (0x2f, 3),
            (0x5f, 2),
            (0xbf, 1),
            (0x7f, 0),
        ] {
            assert_eq!(timer_count(v), Some(count), "${v:02X}");
        }
        assert_eq!(timer_count(0xff), None);
        let mut all: Vec<u32> = (0..0xffu8).filter_map(timer_count).collect();
        all.sort_unstable();
        assert_eq!(all, (0..=254).collect::<Vec<u32>>());

        let mut c = ChfCart::parse(&[0x55; 0x800]).unwrap();
        c.port_out(0x0c, 0x12);
        c.port_out(0x0d, 0xb4);
        assert_eq!((c.port_in(0x0c), c.port_in(0x0d)), (0x12, 0xb4));
        // Not enabled: the time-out is lost.
        c.port_out(0x0f, 0xbf);
        for _ in 0..31 {
            assert!(!c.irq());
            c.clock();
        }
        assert!(!c.irq() && !c.request);
        c.port_out(0x0e, 3);
        assert!(!c.irq());
        // Enabled: the next comes 255 steps later.
        for _ in 0..255 * 31 - 1 {
            c.clock();
        }
        assert!(!c.irq());
        c.clock();
        assert!(c.irq());
        let mut w = StateWriter::new();
        c.save(&mut w);
        let data = w.into_bytes();
        let mut d = ChfCart::parse(&[0x55; 0x800]).unwrap();
        d.load(&mut StateReader::new(&data)).unwrap();
        assert_eq!(d, c);
        assert_eq!(c.irq_vector(), 0x1234, "bit 7 clear for the timer");
        assert!(!c.irq());
        // A load drops the request; $FF holds the timer.
        c.request = true;
        c.port_out(0x0f, 0xff);
        assert!(!c.irq());
        for _ in 0..20000 {
            c.clock();
        }
        assert!(!c.irq());
    }

    #[test]
    fn the_saba_module_timer_repeats_in_real_time() {
        let mut c = ChfCart::parse(&[0x55; 0x800]).unwrap();
        c.set_clock_hz(2_000_000);
        // 10 counts of 806 µs at 2 MHz.
        let period = 10 * 806 * 2;
        c.port_out(0x08, 0x08);
        c.port_out(0x09, 0x8d);
        c.port_out(0x0b, 0x0e);
        for _ in 0..2 * period {
            c.clock();
        }
        assert!(!c.irq(), "not started before the control port says so");
        c.port_out(0x0a, 3);
        assert_eq!(c.port_in(0x0a), 3);
        for _ in 0..period - 1 {
            c.clock();
        }
        assert!(!c.irq());
        c.clock();
        assert!(c.irq());
        assert_eq!(c.irq_vector(), 0x088d, "the vector as written");
        assert!(!c.irq());
        // Writing the same value again does not start it anew.
        for _ in 0..period / 2 {
            c.clock();
        }
        c.port_out(0x0b, 0x0e);
        c.port_out(0x0a, 3);
        for _ in 0..period / 2 - 1 {
            c.clock();
        }
        assert!(!c.irq());
        c.clock();
        assert!(c.irq());
        let mut w = StateWriter::new();
        c.save(&mut w);
        let data = w.into_bytes();
        let mut d = ChfCart::parse(&[0x55; 0x800]).unwrap();
        d.load(&mut StateReader::new(&data)).unwrap();
        assert_eq!(d, c);
        // Disabled: no request; $FF stops it.
        c.irq_vector();
        c.port_out(0x0a, 0);
        for _ in 0..period {
            c.clock();
        }
        assert!(!c.irq());
        c.port_out(0x0a, 3);
        c.port_out(0x0b, 0xff);
        for _ in 0..3 * period {
            c.clock();
        }
        assert!(!c.irq());
        // The NTSC consoles' clock: the same real time.
        c.set_clock_hz(1_789_772);
        c.port_out(0x0b, 0x0e);
        for _ in 0..14_425 {
            assert!(!c.irq());
            c.clock();
        }
        assert!(c.irq());
        c.reset();
        assert!(!c.irq());
        assert_eq!(c.port_in(0x0a), 0);
    }

    #[test]
    fn the_multi_cartridge_switches_banks() {
        let mut rom = vec![0u8; MULTI_SIZE];
        for bank in 0..32 {
            rom[bank * 0x2000] = bank as u8;
            rom[bank * 0x2000 + 0x1000] = 0x80 | bank as u8;
        }
        let mut c = ChfCart::parse(&rom).unwrap();
        assert!(c.is_multi() && !c.has_port(0x24) && c.has_port(0x0f));
        assert_eq!(c.peek(0x0800), 0);
        c.write(0x3000, 5);
        assert_eq!((c.peek(0x0800), c.peek(0x1800)), (5, 0x85));
        c.write(0x3fff, 0x20 | 7);
        assert_eq!(c.peek(0x0800), 0x87);
        assert!(!c.led, "no lamp here");
        c.write(0x2800, 0x77);
        c.reset();
        assert_eq!((c.peek(0x0800), c.peek(0x2800)), (0, 0x77));
    }
}
