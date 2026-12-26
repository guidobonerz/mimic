//! The 45GS02's hypervisor mode, for the real hypervisor (Hyppo,
//! `HICKUP.M65`, option `boot=hyppo`). In direct start none of this exists
//! and [`crate::hyper`] answers the services.
//!
//! **Memory.** 16 KB at `$FFF8000`–`$FFFBFFF`, readable and writable, there
//! only in hypervisor mode. Power-on loads the user's file into it; a reset
//! leaves it (the hypervisor patches itself).
//!
//! **Entry** ([`Mega65::enter_hypervisor`]). A write to `$D640`–`$D67F` in
//! user mode (trap 0–63), reset (`$40`), RESTORE held (`$42`). The CPU's
//! registers, MAP, port, I/O personality and DMA list address go to
//! `$D640`–`$D658`; then D is cleared, E and I are set, SP = `$BEFF`,
//! B = `$BF`, the upper half of the CPU's space maps the 16 KB to `$8000`–
//! `$BFFF`, the lower half's map stays (a megabyte of `$FF` becomes 0), the
//! port reads `$3F`/`$35`, PC = `$8000` + 4 × trap.
//!
//! **In hypervisor mode** the CPU runs at full speed, takes no interrupts,
//! `$D000` is the MEGA65 personality whatever `$D02F` says, the ROM area
//! can be written, and `$D640`–`$D67F` are registers:
//! `$D640`–`$D658` as above, `$D659` virtual drives, `$D65D`–`$D671` pages
//! and GeoRAM (kept, without effect), `$D672` protected hardware (kept),
//! `$D67C` the serial monitor, `$D67D` features (bit 2 ROM protection, 4
//! 40 MHz, 7 the pending NMI; the others are kept), `$D67E` bit 7 "already
//! upgraded" (set by any write but a DMA's, until power-on), bits 6 and 5
//! the cartridge lines (no cartridge: 1), `$D67F` reads `$48`; writing it
//! **returns**: everything saved comes back, FRAMECOUNT starts at 0.
//!
//! **Sector buffers.** `$FFD6000`–`$FFD6FFF` (and `$DE00` when mapped) is
//! then the whole 4 KB buffer memory: `$C00` the F011's 512 bytes, `$E00`
//! the SD card's, the rest free ([`Hyppo::buffer`]).
//!
//! **RESTORE.** Sampled about every 25 ms: held for fewer than 8 samples it
//! is an NMI on release, up to 128 the freezer's trap, at the start of the
//! next frame; longer does nothing.
//!
//! **Thumbnail.** `$FFD4000`–`$FFD4FFF` (read only) holds the picture as 80
//! columns × 50 rows of one byte, red in bits 7–5, green 4–2, blue 1–0:
//! every tenth pixel of the 720 (so 72 columns; the core counts to 800 for
//! wide panels), a row every 9.6 lines, taken while no hypervisor runs. Here
//! it is taken once at the end of each frame. Hyppo up to 2023 reads it
//! through `$FFD2641`, a byte each time, from the start after a read of
//! `$FFD2640`.
//!
//! **The flash menu.** On its first boot Hyppo copies a menu program from
//! `$50000`, where the FPGA's memory holds it at power-on, and starts it;
//! the menu returns through the vector at `$CF80` when there is no core to
//! flash. There is no FPGA here, so [`FLASH_MENU`] only returns.
//!
//! Not built: virtual pages, secure mode, the drives over the serial
//! monitor (traps `$44`, `$45`), the matrix mode, the 6502 personality with
//! its illegal opcodes (traps `$46`, `$47`), Ethernet's trap. BRK in
//! hypervisor mode uses the vector at `$81FE` (the core's own address for
//! it lies elsewhere, by its look a slip; Hyppo does not use BRK).
//!
//! Sources: the MEGA65 core's `gs4510.vhdl` (entry, return, registers),
//! `keymapper.vhdl` (RESTORE), `sdcardio.vhdl` (the buffer memory),
//! `framepacker.vhdl` and `viciv.vhdl` (the thumbnail), and
//! Hyppo's `main.asm` (what it expects of the machine), read for facts; the
//! MEGA65 user guide. The implementation is this project's own.

use cpu_45gs02::flag;
use mimic_core::frame::Rgb8;
use mimic_core::{StateError, StateReader, StateWriter};

use crate::vic::Personality;
use crate::Mega65;

pub const SIZE: usize = 0x4000;
pub const BASE: u32 = 0x0fff_8000;
pub const THUMB: u32 = 0x0ffd_4000;
/// The trap of power-on and reset, and of RESTORE held.
pub const TRAP_RESET: u8 = 0x40;
pub const TRAP_RESTORE: u8 = 0x42;
/// Where the flash menu's program lies at power-on, and ours: at `$080D`
/// (the copy goes to `$07FF`) `JMP ($CF80)`.
pub const FLASH_MENU: (usize, [u8; 3]) = (0x5_000e, [0x6c, 0x80, 0xcf]);
/// Master clocks between two looks at RESTORE.
const RESTORE_SAMPLE: u32 = 1_000_000;
/// Characters for the serial monitor kept until the machine takes them.
const SERIAL_KEEP: usize = 4096;

// Register numbers ($D640 + n).
const A: usize = 0x00;
const SPL: usize = 0x05;
const P: usize = 0x07;
const PCL: usize = 0x08;
const MAP: usize = 0x0a;
const PORT: usize = 0x10;
const IOMODE: usize = 0x12;
const LIST: usize = 0x15;
const FEATURES: usize = 0x3d;

/// The hypervisor's memory and registers.
#[derive(Clone, Debug)]
pub struct Hyppo {
    pub mem: Vec<u8>,
    /// `$D67E` bit 7.
    pub upgraded: bool,
    /// `$D640`–`$D67F` as saved or written.
    pub regs: [u8; 0x40],
    /// The 4 KB buffer memory's part outside the two sector buffers.
    pub buffer: Vec<u8>,
    /// The picture's thumbnail.
    pub thumb: Vec<u8>,
    /// The byte `$FFD2641` reads next.
    pub thumb_at: usize,
    /// The NMI pending in the CPU, for `$D67D`: looked at once a line.
    pub nmi: bool,
    /// `$D67D` was written: the CPU's pending NMI becomes this.
    pub set_nmi: Option<bool>,
    /// `$D67F` was written.
    pub leave: bool,
    /// A trap waits for an instruction's end in user mode.
    pub request: Option<u8>,
    pub restore_down: bool,
    /// Master clocks RESTORE is down.
    restore_clocks: u32,
    /// The freezer's trap waits for the frame's start.
    freeze: bool,
    pub serial: Vec<u8>,
}

impl Hyppo {
    pub fn new(rom: &[u8]) -> Self {
        let mut mem = rom.to_vec();
        mem.resize(SIZE, 0);
        Self {
            mem,
            upgraded: false,
            regs: [0; 0x40],
            buffer: vec![0; 0xc00],
            thumb: vec![0; 0x1000],
            thumb_at: 0,
            nmi: false,
            set_nmi: None,
            leave: false,
            request: None,
            restore_down: false,
            restore_clocks: 0,
            freeze: false,
            serial: Vec::new(),
        }
    }

    /// `$D640` + `n` read (no side effects). `force_fast` and `protect` are
    /// the board's.
    pub fn read(&self, n: usize, force_fast: bool, protect: bool) -> u8 {
        match n & 0x3f {
            0x18 => self.regs[0x18] & 0x0f,
            0x19 => self.regs[0x19] & 0x03,
            0x1a..=0x1c | 0x33..=0x3b => 0xff,
            // The serial monitor is never busy.
            0x3c => 0,
            FEATURES => {
                self.regs[FEATURES] & 0x2b
                    | u8::from(protect) << 2
                    | u8::from(force_fast) << 4
                    | u8::from(self.nmi) << 7
            }
            0x3e => u8::from(self.upgraded) << 7 | 0x60,
            0x3f => b'H',
            n => self.regs[n],
        }
    }

    /// A register written in hypervisor mode (the board handles the ROM
    /// protection and the speed of `$D67D`).
    pub fn write(&mut self, n: usize, v: u8, by_dma: bool) {
        match n & 0x3f {
            0x3c => {
                if self.serial.len() < SERIAL_KEEP {
                    self.serial.push(v);
                }
            }
            0x3e => self.upgraded |= !by_dma,
            0x3f => self.leave = true,
            n => {
                self.regs[n] = v;
                if n == FEATURES {
                    self.nmi = v & 0x80 != 0;
                    self.set_nmi = Some(self.nmi);
                }
            }
        }
    }

    /// RESTORE at the end of a raster line of `clocks` master clocks;
    /// whether it gives an NMI now.
    pub fn restore_line(&mut self, clocks: u32, frame: bool) -> bool {
        let mut nmi = false;
        if self.restore_down {
            self.restore_clocks = self.restore_clocks.saturating_add(clocks);
        } else if self.restore_clocks > 0 {
            match std::mem::take(&mut self.restore_clocks) / RESTORE_SAMPLE {
                0..=7 => nmi = true,
                8..=127 => self.freeze = true,
                _ => {}
            }
        }
        if frame && std::mem::take(&mut self.freeze) {
            self.request = Some(TRAP_RESTORE);
        }
        nmi
    }

    /// The thumbnail of the frame just drawn (`width` pixels a line).
    pub fn picture(&mut self, fb: &[Rgb8], width: usize, ntsc: bool) {
        let first = if ntsc { 10 } else { 40 };
        for (y, row) in self.thumb.as_chunks_mut::<80>().0[..50]
            .iter_mut()
            .enumerate()
        {
            let line = (first + y * 48 / 5) * width;
            for (x, t) in row.iter_mut().enumerate().take(width.div_ceil(10)) {
                if let Some(c) = fb.get(line + x * 10) {
                    *t = c.r & 0xe0 | c.g >> 3 & 0x1c | c.b >> 6;
                }
            }
        }
    }

    pub fn save(&self, w: &mut StateWriter) {
        w.raw(&self.mem);
        w.raw(&self.regs);
        w.raw(&self.buffer);
        w.raw(&self.thumb);
        w.u16(self.thumb_at as u16);
        for v in [
            self.upgraded,
            self.nmi,
            self.leave,
            self.freeze,
            self.restore_down,
            self.set_nmi.is_some(),
            self.set_nmi == Some(true),
            self.request.is_some(),
        ] {
            w.bool(v);
        }
        w.u8(self.request.unwrap_or(0));
        w.u32(self.restore_clocks);
    }

    pub fn load(r: &mut StateReader<'_>) -> Result<Self, StateError> {
        let mut h = Self::new(&[]);
        r.raw_into(&mut h.mem)?;
        r.raw_into(&mut h.regs)?;
        r.raw_into(&mut h.buffer)?;
        r.raw_into(&mut h.thumb)?;
        h.thumb_at = usize::from(r.u16()? & 0xfff);
        h.upgraded = r.bool()?;
        h.nmi = r.bool()?;
        h.leave = r.bool()?;
        h.freeze = r.bool()?;
        h.restore_down = r.bool()?;
        let (set, to) = (r.bool()?, r.bool()?);
        h.set_nmi = set.then_some(to);
        let asked = r.bool()?;
        let trap = r.u8()? & 0x7f;
        h.request = asked.then_some(trap);
        h.restore_clocks = r.u32()?;
        Ok(h)
    }
}

impl Mega65 {
    /// What the hypervisor's registers and the machine asked for since the
    /// last CPU cycle. `trap`: `$D640` + n was written in user mode.
    #[cold]
    pub(crate) fn hypervisor_mode(&mut self, trap: Option<u8>) {
        let Some(h) = &mut self.board.hyppo else {
            return;
        };
        if let Some(on) = h.set_nmi.take() {
            self.cpu.set_nmi_pending(on);
        }
        if self.serial_out.len() < SERIAL_KEEP {
            self.serial_out.append(&mut h.serial);
        }
        h.serial.clear();
        if std::mem::take(&mut h.leave) {
            self.leave_hypervisor();
        } else if let Some(t) = trap {
            self.enter_hypervisor(t);
        } else if let Some(t) = h.request {
            if !self.cpu.hyper && self.cpu.at_boundary() {
                h.request = None;
                self.enter_hypervisor(t);
            }
        }
        // A trap still waiting: look again after the next cycle.
        if self
            .board
            .hyppo
            .as_ref()
            .is_some_and(|h| h.request.is_some())
        {
            self.board.pending = true;
        }
    }

    /// Reset with the hypervisor: the CPU as the hardware leaves it, then
    /// trap `$40`.
    pub(crate) fn reset_into_hypervisor(&mut self) {
        let speed = self.board.speed();
        self.cpu = cpu_45gs02::Cpu45gs02::new();
        self.cpu.set_speed(speed);
        self.cpu.map.lo_mask = 0b0100;
        self.cpu.map.lo_mb = 0x80;
        if let Some(h) = &mut self.board.hyppo {
            h.request = None;
            h.leave = false;
        }
        self.enter_hypervisor(TRAP_RESET);
        self.cpu.set_speed(self.board.speed());
    }

    pub(crate) fn enter_hypervisor(&mut self, trap: u8) {
        let (b, c) = (&mut self.board, &mut self.cpu);
        let Some(h) = &mut b.hyppo else { return };
        let r = &mut h.regs;
        r[A..A + 5].copy_from_slice(&[c.a, c.x, c.y, c.z, c.b]);
        r[SPL..SPL + 2].copy_from_slice(&c.sp.to_le_bytes());
        r[P] = c.p;
        r[PCL..PCL + 2].copy_from_slice(&c.pc.to_le_bytes());
        let half = |mask: u8, offset: u32| u16::from(mask) << 12 | (offset >> 8) as u16;
        let m = &mut c.map;
        r[MAP..MAP + 2].copy_from_slice(&half(m.lo_mask, m.lo_offset).to_be_bytes());
        r[MAP + 2..MAP + 4].copy_from_slice(&half(m.hi_mask, m.hi_offset).to_be_bytes());
        r[MAP + 4] = m.lo_mb;
        r[MAP + 5] = m.hi_mb;
        r[PORT] = b.port_ddr;
        r[PORT + 1] = b.port_data;
        r[IOMODE] = r[IOMODE] & !3 | b.vic.personality.index();
        let d = &b.devices[0x100..0x105];
        let list = u32::from(d[4]) << 20
            | u32::from(d[2] & 0x7f) << 16
            | u32::from(d[1]) << 8
            | u32::from(d[0]);
        r[LIST..LIST + 4].copy_from_slice(&list.to_le_bytes());
        b.hyper = true;
        c.hyper = true;
        c.p = (c.p | flag::E | flag::I) & !flag::D;
        c.sp = 0xbeff;
        c.b = 0xbf;
        c.pc = 0x8000 + 4 * u16::from(trap);
        m.hi_mask = 0b0011;
        m.hi_offset = 0xf_0000;
        m.hi_mb = 0xff;
        if m.lo_mb == 0xff {
            m.lo_mb = 0;
        }
        b.port_ddr = 0x3f;
        b.port_data = 0x35;
        b.vic.personality = Personality::Mega65;
        b.traps += 1;
        b.remap();
        self.stall += 1;
    }

    fn leave_hypervisor(&mut self) {
        let (b, c) = (&mut self.board, &mut self.cpu);
        let Some(h) = &mut b.hyppo else { return };
        let r = &h.regs;
        [c.a, c.x, c.y, c.z, c.b] = [r[A], r[1], r[2], r[3], r[4]];
        c.sp = u16::from_le_bytes([r[SPL], r[SPL + 1]]);
        c.p = r[P] & !flag::B;
        c.pc = u16::from_le_bytes([r[PCL], r[PCL + 1]]);
        let half = |hi: u8, lo: u8| (hi >> 4, u32::from(hi & 0x0f) << 16 | u32::from(lo) << 8);
        let m = &mut c.map;
        (m.lo_mask, m.lo_offset) = half(r[MAP], r[MAP + 1]);
        (m.hi_mask, m.hi_offset) = half(r[MAP + 2], r[MAP + 3]);
        m.lo_mb = r[MAP + 4];
        m.hi_mb = r[MAP + 5];
        b.port_ddr = r[PORT];
        b.port_data = r[PORT + 1];
        b.vic.personality = Personality::from_index(r[IOMODE] & 3).unwrap_or(Personality::Mega65);
        let list = u32::from_le_bytes([r[LIST], r[LIST + 1], r[LIST + 2], r[LIST + 3]]);
        b.devices[0x100] = list as u8;
        b.devices[0x101] = (list >> 8) as u8;
        b.devices[0x102] = (list >> 16) as u8 & 0x0f;
        b.devices[0x104] = (list >> 20) as u8;
        b.devices[0x1fa] = 0;
        b.hyper = false;
        c.hyper = false;
        b.remap();
        self.stall += 1;
    }
}
