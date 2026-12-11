//! Sinclair QL (Sinclair Research, 1984).
//!
//! A 68008 at 7.5 MHz (the 48-pin part: 20 address lines, interrupt
//! levels 2, 5 and 7), 128 KB RAM, 48 KB ROM with QDOS and SuperBASIC, the
//! ZX8301 ([`zx8301`]: display, RAM timing), the ZX8302 ([`zx8302`]:
//! clock, serial, microdrives, network, interrupts) and the 8049 IPC
//! ([`ipc`]: keyboard, sound, serial input).
//!
//! **Memory map** (QL Technical Guide 10.1):
//!
//! | Address | Contents |
//! | --- | --- |
//! | `$00000`–`$0BFFF` | ROM |
//! | `$0C000`–`$0FFFF` | ROM cartridge port (empty: reads 0) |
//! | `$18000`–`$1BFFF` | I/O: ZX8302, ZX8301 control at `$18063` |
//! | `$20000`–`$3FFFF` | RAM, the screen at `$20000` (or `$28000`) |
//! | `$40000`–`$BFFFF` | expansion RAM (`ram=640k`) |
//! | `$C0000`–`$FFFFF` | expansion ROMs (none: reads 0) |
//!
//! Addresses wrap at 1 MB. Anything nothing answers reads 0.
//!
//! **The 68008's bus** is eight bits wide: the core's word cycles become
//! two byte cycles of 4 clocks each ([`TimedBus68::bus_cycle`] adds 4
//! clocks and each byte waits for its own RAM slot). CPU accesses to the
//! 128 KB RAM wait for the ZX8301 ([`zx8301::ram_waits`]); ROM and I/O do
//! not. The interrupt acknowledge is autovectored (VPA) and waits for the
//! E clock (CPU ÷ 10).
//!
//! **Media slots**: "mdv1" and "mdv2" (kind Disk), Microdrive cartridges
//! as MDV images ([`drives_other::qlmdv`]).
//!
//! **Ports**: "ctl1" and "ctl2" ([`PortKind::QlJoy`]): joysticks the IPC
//! reads as keys, CTL1 as the cursor keys and SPACE, CTL2 as F1–F5.
//! **Sound**: the IPC's loudspeaker ([`sound`]), mono at 48 kHz.
//!
//! **Options**: `ram` = 128k (default) or 640k; `rom` = js, jm or minerva
//! (default the first of those supplied); `roms` = stub ([`stub`]).
//!
//! ROMs (user-supplied, 48 KB, never in the repository): `ql-js`, `ql-jm`,
//! `minerva`.
//!
//! Panel controls: RESET, POWER.
//!
//! Sources: Sinclair Research, *QL Technical Guide* (1984) and *QL
//! Service Manual*; MAME's QL driver (`src/mame/sinclair/ql.cpp`,
//! `zx8301.*`, `zx8302.*`, BSD-3-Clause); jonsole/ql-emulator `docs/`;
//! the user's ROMs, read for the link and clock routines and the key
//! table. The implementation is this project's own.

#![forbid(unsafe_code)]

pub mod ipc;
pub mod keyboard;
pub mod sound;
pub mod stub;
pub mod zx8301;
pub mod zx8302;

#[cfg(test)]
mod tests;

use cpu_m68k::{Access, Step, TimedBus68, M68000};
use devices_printer::Printer;
use drives_other::qlmdv::QlMicrodrive;
use mimic_core::frame::{FieldParity, FrameRef, OutputType, PixelData, SignalInfo, VideoStandard};
use mimic_core::input::{InputEvent, InputQueue, InputTarget, TimedInput};
use mimic_core::machine::ChipReg;
use mimic_core::media::{MediaKind, MediaSlot, MediaSlotInfo, SlotId};
use mimic_core::port::{PortDevice, PortError, PortId, PortInfo, PortKind};
use mimic_core::registry::{ConfigError, MachineConfig, MachineEntry};
use mimic_core::{
    BeamPos, Bus, ChipInfo, Cpu, Cycle, DebugHooks, DebugTarget, DeviceId, Instr, Machine,
    MemSpace, MemSpaceId, RegisterSet, ResetKind, Savestate, Size, StateError, StateReader,
    StateWriter, StopReason,
};
use zx8301::{FETCH_END, LINE_CLOCKS, VSYNC_LINE};
use zx8302::Zx8302;

pub const CPU: DeviceId = DeviceId("cpu");
/// The 68008's view: 20 address bits.
pub const CPU_SPACE: MemSpaceId = MemSpaceId(0);
/// RAM as fitted, from `$20000`.
pub const RAM_SPACE: MemSpaceId = MemSpaceId(1);
pub const ROM_SPACE: MemSpaceId = MemSpaceId(2);
pub const PORT_CTL1: PortId = PortId(0);
pub const PORT_CTL2: PortId = PortId(1);
pub const SLOT_MDV1: SlotId = SlotId(0);
pub const SLOT_MDV2: SlotId = SlotId(1);
/// CPU clocks a microdrive byte takes (40 µs: 200 kbit/s, the two tracks'
/// bits interleaved).
pub const MDV_BYTE_CLOCKS: u64 = 300;

pub const CPU_HZ: u32 = 7_500_000;
pub const ROM_SIZE: usize = 0xc000;
pub const RAM_BASE: u32 = 0x2_0000;
/// The RAM the ZX8301 times (the 128 KB on the board).
const BOARD_RAM: u32 = 0x2_0000;
/// CPU clocks per E clock.
const E_CLOCKS: u64 = 10;
const ADDR_MASK: u32 = 0xf_ffff;

pub const CONTROL_RESET: u16 = 0;
pub const CONTROL_POWER: u16 = 1;

pub fn entry() -> MachineEntry {
    MachineEntry {
        id: "ql",
        name: "Sinclair QL",
        models: &["ql"],
        video_formats: &[],
        create: |config| Ok(Box::new(Ql::new(config)?)),
    }
}

fn invalid(key: &str, value: &str, choices: &str) -> ConfigError {
    ConfigError::Invalid(format!("{key} option '{value}' ({choices})"))
}

/// The ROM roles, by the `rom` option's names.
const ROMS: [(&str, &str); 3] = [("js", "ql-js"), ("jm", "ql-jm"), ("minerva", "minerva")];

fn load_rom(config: &MachineConfig) -> Result<(String, Vec<u8>), ConfigError> {
    let pick = config.options.get("rom").map(String::as_str);
    let roles: Vec<_> = match pick {
        None => ROMS.to_vec(),
        Some(name) => vec![*ROMS
            .iter()
            .find(|(n, _)| *n == name)
            .ok_or_else(|| invalid("rom", name, "js, jm or minerva"))?],
    };
    for (name, role) in &roles {
        if let Some(r) = config.roms.get(*role) {
            if r.len() > ROM_SIZE || r.len() < 0x8000 {
                return Err(ConfigError::Invalid(format!(
                    "ROM {role} must be 48 KB, got {} bytes",
                    r.len()
                )));
            }
            let mut rom = r.clone();
            rom.resize(ROM_SIZE, 0);
            return Ok(((*name).into(), rom));
        }
    }
    Err(ConfigError::MissingRom(roles[0].1.into()))
}

/// Everything on the bus but the CPU.
struct Board {
    rom: Vec<u8>,
    ram: Vec<u8>,
    /// The ZX8301's control register.
    control: u8,
    zx: Zx8302,
    /// MDV1 and MDV2.
    mdv: [QlMicrodrive; 2],
    /// The loudspeaker the IPC drives.
    speaker: sound::Speaker,
    /// CTL1 and CTL2.
    ports: [Option<Box<dyn PortDevice>>; 2],
    /// CPU clocks since power-on.
    clock: u64,
    frame: u64,
    frame_done: bool,
    pixels: Vec<u8>,
}

impl Board {
    fn line_pos(&self) -> (u64, u64) {
        let f = self.clock % zx8301::FRAME_CLOCKS;
        (f / LINE_CLOCKS, f % LINE_CLOCKS)
    }

    fn ram_index(&self, a: u32) -> Option<usize> {
        let i = a.wrapping_sub(RAM_BASE) as usize;
        (a >= RAM_BASE && i < self.ram.len()).then_some(i)
    }

    /// RAM the ZX8301 times.
    fn contended(a: u32) -> bool {
        (RAM_BASE..RAM_BASE + BOARD_RAM).contains(&(a & ADDR_MASK))
    }

    fn access(&mut self, addr: u32, write: Option<u8>) -> u8 {
        let a = addr & ADDR_MASK;
        if let Some(i) = self.ram_index(a) {
            return match write {
                Some(v) => {
                    self.ram[i] = v;
                    v
                }
                None => self.ram[i],
            };
        }
        match a {
            0..=0xbfff => self.rom[a as usize],
            0x1_8000..=0x1_bfff => {
                let now = self.clock;
                if a & 0x40 != 0 {
                    self.control = write.unwrap_or(self.control);
                    0
                } else {
                    let reg = Zx8302::reg(a);
                    match write {
                        Some(v) => {
                            self.zx.write(reg, v, now);
                            if reg == 4 {
                                self.update_motors();
                            }
                            v
                        }
                        None => self.zx.read(reg, now),
                    }
                }
            }
            _ => 0,
        }
    }

    fn peek_byte(&self, addr: u32) -> u8 {
        let a = addr & ADDR_MASK;
        if let Some(i) = self.ram_index(a) {
            return self.ram[i];
        }
        match a {
            0..=0xbfff => self.rom[a as usize],
            0x1_8000..=0x1_bfff if a & 0x40 == 0 => self.zx.peek(Zx8302::reg(a), self.clock),
            _ => 0,
        }
    }

    fn read(&mut self, addr: u32, size: Size) -> u32 {
        bytes(addr, size).fold(0, |v, a| v << 8 | u32::from(self.access(a, None)))
    }

    fn peek(&self, addr: u32, size: Size) -> u32 {
        bytes(addr, size).fold(0, |v, a| v << 8 | u32::from(self.peek_byte(a)))
    }

    fn write(&mut self, addr: u32, size: Size, v: u32) {
        let n = size.bytes();
        for (i, a) in bytes(addr, size).enumerate() {
            self.access(a, Some((v >> (8 * (n - 1 - i as u32))) as u8));
        }
    }

    /// The 68008's RESET instruction and the reset button: the ZX8302 and
    /// the IPC start again, the display goes back to mode 4.
    fn reset_devices(&mut self) {
        self.zx.reset();
        self.control = 0;
        self.update_motors();
    }

    /// The selected drive's motor runs, the others stop; with none of the
    /// two selected the gap stands.
    fn update_motors(&mut self) {
        let sel = self.zx.selected();
        for (i, d) in self.mdv.iter_mut().enumerate() {
            d.set_motor(sel == Some(i));
        }
        if !matches!(sel, Some(0 | 1)) {
            self.zx.mdv_byte(None);
        }
    }

    /// The drive whose motor runs.
    fn running_drive(&self) -> Option<usize> {
        self.zx.selected().filter(|&i| i < self.mdv.len())
    }

    fn ipl(&self) -> u8 {
        if self.zx.irq() {
            2
        } else {
            0
        }
    }

    /// The next clock something happens.
    fn next_event(&self) -> u64 {
        let c = self.clock;
        let (line, h) = self.line_pos();
        let line_event = if line < u64::from(zx8301::HEIGHT) && h < FETCH_END {
            c - h + FETCH_END
        } else {
            c - h + LINE_CLOCKS
        };
        let second = (c / u64::from(CPU_HZ) + 1) * u64::from(CPU_HZ);
        let mut t = line_event.min(second).min(self.zx.ipc.next_scan.max(c + 1));
        if self.zx.tx_end != 0 {
            t = t.min(self.zx.tx_end.max(c + 1));
        }
        if self.running_drive().is_some() {
            t = t.min((c / MDV_BYTE_CLOCKS + 1) * MDV_BYTE_CLOCKS);
        }
        t.min(self.zx.ipc.sound.next_event().max(c + 1))
    }

    fn run_to(&mut self, target: u64) {
        while self.clock < target {
            let next = self.next_event().min(target);
            self.clock = next;
            let c = next;
            let (line, h) = self.line_pos();
            if h == FETCH_END && line < u64::from(zx8301::HEIGHT) {
                self.draw_line(line as usize);
            } else if h == 0 && line == VSYNC_LINE {
                self.zx.raise(zx8302::int::FRAME);
                self.frame += 1;
                self.frame_done = true;
            }
            if c.is_multiple_of(u64::from(CPU_HZ)) {
                self.zx.clock = self.zx.clock.wrapping_add(1);
            }
            if c >= self.zx.ipc.next_scan {
                self.read_joysticks(c);
                self.zx.ipc.scan();
                self.zx.ipc.next_scan = c + ipc::SCAN_CLOCKS;
            }
            if self.zx.tx_end != 0 && c >= self.zx.tx_end {
                self.zx.tx_done();
            }
            if c >= self.zx.ipc.sound.next_event() {
                self.zx.ipc.sound.expire();
                self.speaker.set(c, self.zx.ipc.sound.line);
            }
            if c.is_multiple_of(MDV_BYTE_CLOCKS) {
                if let Some(i) = self.running_drive() {
                    self.zx.mdv_byte(Some(&mut self.mdv[i]));
                }
            }
        }
    }

    /// The joysticks' lines into the IPC's rows: CTL1 as ← ↑ → ↓ and
    /// SPACE (row 1), CTL2 as F1 F4 F3 F2 and F5 (row 0).
    fn read_joysticks(&mut self, now: u64) {
        use devices_input::joystick::pin;
        // (pin, row, bit) for each port.
        const MAP: [[(u32, usize, u8); 5]; 2] = [
            [
                (pin::LEFT, 1, 1),
                (pin::UP, 1, 2),
                (pin::RIGHT, 1, 4),
                (pin::DOWN, 1, 7),
                (pin::FIRE, 1, 6),
            ],
            [
                (pin::LEFT, 0, 1),
                (pin::UP, 0, 0),
                (pin::RIGHT, 0, 4),
                (pin::DOWN, 0, 3),
                (pin::FIRE, 0, 5),
            ],
        ];
        let mut joy = [0u8; 8];
        for (dev, map) in self.ports.iter().zip(&MAP) {
            let Some(dev) = dev else { continue };
            let low = dev.read_lines(Cycle(now)).pulled_low;
            for &(p, row, bit) in map {
                if low & p != 0 {
                    joy[row] |= 1 << bit;
                }
            }
        }
        self.zx.ipc.joy = joy;
    }

    fn draw_line(&mut self, line: usize) {
        let start = zx8301::base(self.control) + line * 128;
        let flash_on = (self.frame / zx8301::FLASH_FRAMES) % 2 == 1;
        let w = zx8301::WIDTH as usize;
        let row = &mut self.pixels[line * w..(line + 1) * w];
        zx8301::draw_line(self.control, &self.ram[start..start + 128], flash_on, row);
    }
}

/// The byte addresses of an access, most significant first.
fn bytes(addr: u32, size: Size) -> impl Iterator<Item = u32> {
    (0..size.bytes()).map(move |i| addr.wrapping_add(i) & ADDR_MASK)
}

/// Clocks a VPA (E-clock) cycle starting at `at` waits.
fn e_clock_waits(at: u64) -> u32 {
    let end = (at + E_CLOCKS).div_ceil(E_CLOCKS) * E_CLOCKS;
    (end - at - 4) as u32
}

/// The 68008's bus for one instruction.
struct QlBus<'a> {
    b: &'a mut Board,
    start: u64,
    dbg: Option<&'a mut DebugHooks>,
    beam: BeamPos,
}

impl Bus for QlBus<'_> {
    fn read(&mut self, addr: u32, size: Size) -> u32 {
        let mut v = self.b.read(addr, size);
        if let Some(dbg) = self.dbg.as_deref_mut() {
            let addr = addr & ADDR_MASK;
            if dbg.read_armed(CPU_SPACE) {
                v = dbg.on_read(CPU_SPACE, addr, size, v);
                dbg.trace_read(CPU_SPACE, addr, size, v, self.beam);
            }
        }
        v
    }

    fn peek(&self, addr: u32, size: Size) -> u32 {
        self.b.peek(addr, size)
    }

    fn write(&mut self, addr: u32, size: Size, v: u32) {
        if let Some(dbg) = self.dbg.as_deref_mut() {
            let addr = addr & ADDR_MASK;
            if dbg.write_armed(CPU_SPACE) {
                dbg.trace_write(CPU_SPACE, addr, size, v, self.beam);
                if !dbg.on_write(CPU_SPACE, addr, size, v) {
                    return;
                }
            }
        }
        self.b.write(addr, size, v);
    }

    fn addr_bits(&self) -> u8 {
        20
    }
}

impl TimedBus68 for QlBus<'_> {
    fn bus_cycle(&mut self, access: Access, _fc: u8, addr: u32, size: Size, t: u32) -> u32 {
        let at = self.start + u64::from(t);
        self.b.run_to(at);
        if access == Access::IntAck {
            return e_clock_waits(at);
        }
        let n = if size == Size::Byte { 1 } else { 2 };
        let mut cur = at;
        let mut waits = 0u32;
        for i in 0..n {
            let a = addr.wrapping_add(i);
            let w = if Board::contended(a) {
                let f = cur % zx8301::FRAME_CLOCKS;
                zx8301::ram_waits(f / LINE_CLOCKS, f % LINE_CLOCKS)
            } else {
                0
            };
            waits += w;
            cur += u64::from(w) + 4;
        }
        // The second byte cycle of a word.
        waits += 4 * (n - 1);
        self.b.run_to(at + u64::from(waits));
        waits
    }

    fn reset_devices(&mut self) {
        self.b.reset_devices();
    }
}

/// Reads through the board without timing (reset vectors).
struct PlainBus<'a>(&'a mut Board);

impl Bus for PlainBus<'_> {
    fn read(&mut self, addr: u32, size: Size) -> u32 {
        self.0.read(addr, size)
    }

    fn peek(&self, addr: u32, size: Size) -> u32 {
        self.0.peek(addr, size)
    }

    fn write(&mut self, addr: u32, size: Size, v: u32) {
        self.0.write(addr, size, v);
    }

    fn addr_bits(&self) -> u8 {
        20
    }
}

impl TimedBus68 for PlainBus<'_> {
    fn bus_cycle(&mut self, _: Access, _: u8, _: u32, _: Size, _: u32) -> u32 {
        0
    }

    fn reset_devices(&mut self) {
        self.0.reset_devices();
    }
}

/// Peeks for the disassembler.
struct PeekBus<'a>(&'a Board);

impl Bus for PeekBus<'_> {
    fn read(&mut self, addr: u32, size: Size) -> u32 {
        self.0.peek(addr, size)
    }

    fn peek(&self, addr: u32, size: Size) -> u32 {
        self.0.peek(addr, size)
    }

    fn write(&mut self, _: u32, _: Size, _: u32) {}

    fn addr_bits(&self) -> u8 {
        20
    }
}

pub struct Ql {
    /// The `rom` that was loaded ("js", "jm", "minerva", "stub").
    rom_name: String,
    cpu: M68000,
    board: Board,
    input: InputQueue,
    jam_reported: bool,
    /// `printer` option: a printer on SER1.
    printer: Option<Printer>,
}

impl Ql {
    pub fn new(config: &MachineConfig) -> Result<Self, ConfigError> {
        match config.model.as_deref() {
            None | Some("ql") => {}
            Some(other) => return Err(ConfigError::UnknownModel(other.into())),
        }
        let opt = |k: &str| config.options.get(k).map(String::as_str);
        let ram_size = match opt("ram").unwrap_or("128k") {
            "128k" => 0x2_0000,
            "640k" => 0xa_0000,
            other => return Err(invalid("ram", other, "128k or 640k")),
        };
        let (rom_name, rom) = match opt("roms") {
            None => load_rom(config)?,
            Some("stub") => ("stub".into(), stub::rom()),
            Some(other) => return Err(invalid("roms", other, "stub")),
        };
        let mut m = Self {
            printer: Printer::from_config(config, devices_printer::Model::Fx80)
                .map(Printer::lf_returns),
            rom_name,
            cpu: M68000::new(),
            board: Board {
                rom,
                ram: vec![0; ram_size],
                control: 0,
                zx: Zx8302::new(),
                mdv: [QlMicrodrive::new(), QlMicrodrive::new()],
                speaker: sound::Speaker::new(0),
                ports: [None, None],
                clock: 0,
                frame: 0,
                frame_done: false,
                pixels: vec![0; (zx8301::WIDTH * zx8301::HEIGHT) as usize],
            },
            input: InputQueue::new(),
            jam_reported: false,
        };
        m.power_on();
        Ok(m)
    }

    pub fn rom_name(&self) -> &str {
        &self.rom_name
    }

    fn power_on(&mut self) {
        let b = &mut self.board;
        b.ram.fill(0);
        b.zx = Zx8302::new();
        b.zx.ipc.next_scan = b.clock + ipc::SCAN_CLOCKS;
        b.zx.ipc.sound = sound::Sound::new(b.clock);
        b.speaker = sound::Speaker::new(b.clock);
        self.reset_cpu();
    }

    fn reset_cpu(&mut self) {
        self.board.reset_devices();
        self.cpu.reset_timed(&mut PlainBus(&mut self.board));
    }

    fn beam_pos(&self) -> BeamPos {
        let (line, h) = self.board.line_pos();
        BeamPos {
            frame: self.board.frame,
            line: line as u16,
            cycle: h as u16,
            hpos: (2 * h) as u16,
        }
    }

    /// One instruction. Returns `Some` if emulation must stop.
    fn instruction(&mut self, mut dbg: Option<&mut DebugHooks>) -> Option<StopReason> {
        while let Some(ev) = self.input.pop_due(Cycle(self.board.clock)) {
            self.apply_input(ev);
        }
        let start = self.board.clock;
        let beam = self.beam_pos();
        let step = {
            let mut bus = QlBus {
                b: &mut self.board,
                start,
                dbg: dbg.as_deref_mut(),
                beam,
            };
            self.cpu.step_timed(&mut bus)
        };
        let clocks = match step {
            Step::Done { clocks } | Step::Stopped { clocks } => clocks,
            Step::Halted => 4,
        };
        self.board.run_to(start + u64::from(clocks));
        self.cpu.set_ipl(self.board.ipl());
        if step == Step::Halted {
            if !self.jam_reported {
                self.jam_reported = true;
                return Some(StopReason::CpuJam {
                    device: CPU,
                    pc: self.cpu.pc(),
                });
            }
        } else {
            self.jam_reported = false;
        }
        let entered = self.cpu.take_interrupt();
        let frame = std::mem::take(&mut self.board.frame_done);
        if frame {
            // What SER1 sent goes to the paper.
            if let Some(p) = &mut self.printer {
                self.board.zx.sent[0].drain(..).for_each(|b| p.feed(b));
                p.frame();
            }
        }
        if let Some(dbg) = dbg {
            if let Some(kind) = entered {
                if dbg.interrupt_armed(kind) {
                    dbg.check_interrupt(kind);
                }
            }
            let next_pc = self.cpu.pc();
            if dbg.trace_instr_armed() {
                dbg.trace_instr(CPU, next_pc, self.beam_pos());
            }
            if dbg.instr_step_armed() {
                dbg.check_instr_step();
            }
            if dbg.exec_armed(CPU_SPACE) {
                dbg.check_exec(CPU_SPACE, next_pc);
            }
            if dbg.raster_armed() {
                let b = self.beam_pos();
                dbg.check_raster(b.line, b.cycle);
            }
            if let Some(stop) = dbg.take_stop() {
                self.board.frame_done |= frame;
                return Some(stop);
            }
        }
        frame.then_some(StopReason::FrameDone)
    }

    fn apply_input(&mut self, ev: TimedInput) {
        match (ev.target, ev.event) {
            (InputTarget::Keyboard, InputEvent::Key { machine_key, down }) => {
                let k = usize::from(machine_key.0);
                if k < 64 {
                    let m = &mut self.board.zx.ipc.matrix[k / 8];
                    if down {
                        *m |= 1 << (k % 8);
                    } else {
                        *m &= !(1 << (k % 8));
                    }
                }
            }
            (InputTarget::Port(p), event) => {
                if let Some(Some(dev)) = self.board.ports.get_mut(usize::from(p.0)) {
                    dev.input(&event);
                }
            }
            (InputTarget::Panel, InputEvent::Control { id, value: 1 }) => match id.0 {
                CONTROL_RESET => Machine::reset(self, ResetKind::Soft),
                CONTROL_POWER => Machine::reset(self, ResetKind::Hard),
                _ => {}
            },
            _ => {}
        }
    }

    fn apply_frame_freezes(&mut self, dbg: &DebugHooks) {
        for f in dbg.per_frame_freezes() {
            match f.space {
                CPU_SPACE => self.board.write(f.addr, f.size, f.value),
                RAM_SPACE => {
                    let n = f.size.bytes();
                    for i in 0..n {
                        if let Some(r) = self.board.ram.get_mut(f.addr.wrapping_add(i) as usize) {
                            *r = (f.value >> (8 * (n - 1 - i))) as u8;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// How long a typed key is held.
    pub fn key_clocks() -> u64 {
        2 * zx8301::FRAME_CLOCKS
    }

    /// Queue key presses that type `text` (tests and tools).
    pub fn type_text(&mut self, text: &str) {
        let hold = Self::key_clocks();
        let (events, _) =
            keyboard::typed_events(text, self.board.clock, 8 * ipc::SCAN_CLOCKS, hold, hold);
        for e in events {
            self.input.push(e);
        }
    }

    /// Press and later release one key (tests and tools).
    pub fn press(&mut self, key: mimic_core::input::MachineKey) {
        let at = self.board.clock;
        for (dt, down) in [(0, true), (Self::key_clocks(), false)] {
            self.input.push(TimedInput {
                at: Cycle(at + dt),
                target: InputTarget::Keyboard,
                event: InputEvent::Key {
                    machine_key: key,
                    down,
                },
            });
        }
    }

    /// The ROM's character font: its first code, the count and 9 rows a
    /// character (the font header `$1F $60` with a blank space glyph and
    /// an `A` that has ink), if the ROM has one.
    fn rom_font(&self) -> Option<&[u8]> {
        let rom = &self.board.rom;
        (0..rom.len().saturating_sub(2 + 97 * 9)).find_map(|o| {
            let f = &rom[o..o + 2 + 97 * 9];
            let glyph = |c: u8| &f[2 + 9 * usize::from(c - 0x1f)..][..9];
            (f[0] == 0x1f
                && f[1] == 0x60
                && glyph(b' ').iter().all(|&b| b == 0)
                && glyph(b'A')[0] != 0
                && glyph(b'A')[8] == 0)
                .then_some(f)
        })
    }

    /// Whether `text` is on the screen in the ROM's font at its normal
    /// size (6 dots a character in mode 4, 12 in mode 8), in any ink on any
    /// paper (tests and tools).
    pub fn screen_has(&self, text: &str) -> bool {
        let Some(font) = self.rom_font() else {
            return false;
        };
        let glyphs: Vec<&[u8]> = text
            .bytes()
            .filter_map(|c| {
                (0x1f..=0x7f)
                    .contains(&c)
                    .then_some(&font[2 + 9 * usize::from(c.max(0x1f) - 0x1f)..][..9])
            })
            .collect();
        let scale = if self.board.control & zx8301::ctrl::MODE8 != 0 {
            2
        } else {
            1
        };
        let w = zx8301::WIDTH as usize;
        let h = zx8301::HEIGHT as usize;
        let width = glyphs.len() * 6 * scale;
        let px = &self.board.pixels;
        (0..h.saturating_sub(9)).any(|y| {
            (0..w.saturating_sub(width)).any(|x| {
                let ink = glyphs.iter().enumerate().find_map(|(i, g)| {
                    g.iter().enumerate().find_map(|(r, &row)| {
                        (0..6)
                            .find(|b| row & 0x80 >> b != 0)
                            .map(|b| px[(y + r) * w + x + (6 * i + b) * scale])
                    })
                });
                let Some(ink) = ink else {
                    return false;
                };
                glyphs.iter().enumerate().all(|(i, g)| {
                    g.iter().enumerate().all(|(r, &row)| {
                        (0..6).all(|b| {
                            let p = px[(y + r) * w + x + (6 * i + b) * scale];
                            (row & 0x80 >> b != 0) == (p == ink)
                        })
                    })
                })
            })
        })
    }

    /// The picture as palette indices, 512 × 256.
    pub fn pixels(&self) -> &[u8] {
        &self.board.pixels
    }

    pub fn ram(&self) -> &[u8] {
        &self.board.ram
    }

    pub fn rom(&self) -> &[u8] {
        &self.board.rom
    }

    pub fn cpu(&self) -> &M68000 {
        &self.cpu
    }

    /// The ZX8301's control register.
    pub fn display_control(&self) -> u8 {
        self.board.control
    }

    pub fn zx8302(&self) -> &Zx8302 {
        &self.board.zx
    }

    /// MDV1 (0) or MDV2 (1).
    pub fn microdrive(&self, i: usize) -> Option<&QlMicrodrive> {
        self.board.mdv.get(i)
    }

    fn signal(&self) -> SignalInfo {
        SignalInfo {
            pixel_clock_hz: 15_000_000,
            active_pixels: zx8301::WIDTH,
            total_pixels: 2 * LINE_CLOCKS as u32,
            lines_per_field: zx8301::LINES as u32,
            standard: VideoStandard::Pal,
            output: OutputType::Rgb,
            field: FieldParity::Progressive,
        }
    }
}

impl Machine for Ql {
    fn run_frame(&mut self, dbg: &mut DebugHooks) -> StopReason {
        if std::mem::take(&mut self.board.frame_done) {
            return StopReason::FrameDone;
        }
        let b = self.beam_pos();
        if u64::from(b.line) == VSYNC_LINE && b.cycle < 64 {
            self.apply_frame_freezes(dbg);
        }
        loop {
            if let Some(stop) = self.instruction(Some(dbg)) {
                return stop;
            }
        }
    }

    fn step_cycle(&mut self) -> StopReason {
        match self.instruction(None) {
            Some(stop @ StopReason::CpuJam { .. }) => stop,
            _ => StopReason::StepDone,
        }
    }

    /// Hard: power cycle. Soft: the reset button.
    fn reset(&mut self, kind: ResetKind) {
        if kind == ResetKind::Hard {
            self.power_on();
        } else {
            self.reset_cpu();
        }
        self.input.clear();
        self.board.frame_done = false;
    }

    fn framebuffer(&self) -> FrameRef<'_> {
        FrameRef {
            width: zx8301::WIDTH,
            height: zx8301::HEIGHT,
            pixels: PixelData::Indexed {
                pixels: &self.board.pixels,
                palette: &zx8301::PALETTE,
            },
            luma_chroma: None,
            signal: self.signal(),
        }
    }

    /// Lines 0–255 are the picture's rows; [`BeamPos::hpos`] is two dots
    /// a clock.
    fn frame_row(&self, line: u16) -> Option<u32> {
        (u32::from(line) < zx8301::HEIGHT).then_some(u32::from(line))
    }

    fn audio(&mut self, out: &mut Vec<i16>) -> mimic_core::AudioFormat {
        let now = self.board.clock;
        self.board.speaker.run_to(now);
        out.append(&mut self.board.speaker.samples);
        mimic_core::AudioFormat {
            sample_rate: mimic_core::SAMPLE_RATE,
            channels: 1,
        }
    }

    fn beam(&self) -> Option<BeamPos> {
        Some(self.beam_pos())
    }

    fn memory_spaces(&self) -> Vec<MemSpace> {
        let bits = |n: usize| (usize::BITS - (n - 1).leading_zeros()) as u8;
        vec![
            MemSpace {
                id: CPU_SPACE,
                name: "cpu",
                device: CPU,
                addr_bits: 20,
                big_endian: true,
            },
            MemSpace {
                id: RAM_SPACE,
                name: "ram",
                device: CPU,
                addr_bits: bits(self.board.ram.len()),
                big_endian: true,
            },
            MemSpace {
                id: ROM_SPACE,
                name: "rom",
                device: CPU,
                addr_bits: 16,
                big_endian: true,
            },
        ]
    }

    fn chips(&self) -> Vec<ChipInfo> {
        let reg = |name, addr, value: u32, bits| ChipReg {
            name,
            addr,
            value,
            bits,
        };
        let b = &self.board;
        let z = &b.zx;
        let (line, h) = b.line_pos();
        vec![
            ChipInfo {
                name: "zx8301",
                regs: vec![
                    reg("MC_STAT", Some(0x18063), u32::from(b.control), 8),
                    reg("LINE", None, line as u32, 9),
                    reg("CLOCK", None, h as u32, 9),
                ],
            },
            ChipInfo {
                name: "zx8302",
                regs: vec![
                    reg("PC_CLOCK", Some(0x18000), z.clock, 32),
                    reg("PC_TCTRL", Some(0x18002), u32::from(z.tctrl), 8),
                    reg("PC_MCTRL", Some(0x18020), u32::from(z.mdctrl), 8),
                    reg("STATUS", Some(0x18020), u32::from(z.status(b.clock)), 8),
                    reg("PC_INTR", Some(0x18021), u32::from(z.pending), 8),
                    reg("MASK", Some(0x18021), u32::from(z.mask), 8),
                    reg("MDSEL", None, u32::from(z.select), 8),
                ],
            },
            ChipInfo {
                name: "ipc",
                regs: (0..8)
                    .map(|r| {
                        reg(
                            [
                                "ROW0", "ROW1", "ROW2", "ROW3", "ROW4", "ROW5", "ROW6", "ROW7",
                            ][r],
                            None,
                            u32::from(z.ipc.matrix[r]),
                            8,
                        )
                    })
                    .collect(),
            },
        ]
    }

    fn devices(&self) -> Vec<DeviceId> {
        vec![CPU]
    }

    fn debug_target(&mut self, dev: DeviceId) -> Option<&mut dyn DebugTarget> {
        (dev == CPU).then_some(self as &mut dyn DebugTarget)
    }

    fn input(&mut self, ev: TimedInput) {
        self.input.push(ev);
    }

    fn now(&self) -> Cycle {
        Cycle(self.board.clock)
    }

    fn typed_keys(&self, text: &str, start: Cycle) -> Option<(Vec<TimedInput>, Cycle)> {
        let hold = Self::key_clocks();
        Some(mimic_core::input::typed_lines(
            text,
            start,
            hold * 4,
            |line, from| keyboard::typed_events(line, from, 8 * ipc::SCAN_CLOCKS, hold, hold),
        ))
    }

    fn controls(&self) -> Vec<mimic_core::ControlInfo> {
        vec![
            mimic_core::ControlInfo::button(CONTROL_RESET, "RESET", false),
            mimic_core::ControlInfo::button(CONTROL_POWER, "POWER", false),
        ]
    }

    fn ports(&self) -> Vec<PortInfo> {
        ["ctl1", "ctl2"]
            .iter()
            .zip(&self.board.ports)
            .enumerate()
            .map(|(i, (name, dev))| PortInfo {
                id: PortId(i as u8),
                kind: PortKind::QlJoy,
                name,
                connected: dev.is_some(),
            })
            .collect()
    }

    fn connect(&mut self, port: PortId, dev: Box<dyn PortDevice>) -> Result<(), PortError> {
        let Some(slot) = self.board.ports.get_mut(usize::from(port.0)) else {
            return Err(PortError::NoSuchPort(port));
        };
        if dev.kind() != PortKind::QlJoy {
            return Err(PortError::Incompatible {
                port: PortKind::QlJoy,
                device: dev.kind(),
            });
        }
        if slot.is_some() {
            return Err(PortError::Occupied(port));
        }
        *slot = Some(dev);
        Ok(())
    }

    fn disconnect(&mut self, port: PortId) -> Option<Box<dyn PortDevice>> {
        self.board.ports.get_mut(usize::from(port.0))?.take()
    }

    fn media_slots(&self) -> Vec<MediaSlotInfo> {
        [(SLOT_MDV1, "mdv1"), (SLOT_MDV2, "mdv2")]
            .iter()
            .zip(&self.board.mdv)
            .map(|(&(id, name), d)| MediaSlotInfo {
                id,
                name,
                kind: MediaKind::Disk,
                inserted: d.has_cartridge(),
            })
            .collect()
    }

    fn media_slot(&mut self, slot: SlotId) -> Option<&mut dyn MediaSlot> {
        self.board
            .mdv
            .get_mut(usize::from(slot.0))
            .map(|d| d as &mut dyn MediaSlot)
    }

    fn attach_host(&mut self, host: mimic_core::host::HostServices) {
        if let Some(p) = &mut self.printer {
            p.attach(&host);
        }
    }

    fn save_state(&self) -> Vec<u8> {
        let mut w = StateWriter::new();
        if let Some(p) = &self.printer {
            p.save_chunk(&mut w);
        }
        let b = &self.board;
        w.chunk(*b"QL  ", 1, |w| {
            w.u32(b.ram.len() as u32);
            w.raw(&b.ram);
            w.u8(b.control);
            w.u64(b.clock);
            w.u64(b.frame);
            w.bool(b.frame_done);
            w.raw(&b.pixels);
        });
        self.cpu.save(&mut w);
        b.zx.save(&mut w);
        for d in &b.mdv {
            d.save(&mut w);
        }
        b.speaker.save(&mut w);
        w.chunk(*b"QLPT", 1, |w| {
            for d in &b.ports {
                w.bytes(&d.as_ref().map(|d| d.save_state()).unwrap_or_default());
            }
        });
        self.input.save(&mut w);
        w.into_bytes()
    }

    /// Atomic: everything loads into copies first.
    fn load_state(&mut self, s: &[u8]) -> Result<(), StateError> {
        let mut r = StateReader::new(s);
        let (_, mut c) = r.chunk(*b"QL  ", 1)?;
        if c.u32()? as usize != self.board.ram.len() {
            return Err(StateError::Invalid("ql RAM size differs"));
        }
        let ram = c.raw(self.board.ram.len())?.to_vec();
        let control = c.u8()?;
        let clock = c.u64()?;
        let frame = c.u64()?;
        let frame_done = c.bool()?;
        let pixels = c.raw(self.board.pixels.len())?.to_vec();
        let mut cpu = self.cpu.clone();
        cpu.load(&mut r)?;
        let mut zx = self.board.zx.clone();
        zx.load(&mut r)?;
        // The drives load in place (their cartridges stay): read each
        // chunk once to check it, then for real.
        let drives_at = r.clone();
        for _ in 0..self.board.mdv.len() {
            r.chunk(*b"QMDV", 1)?;
        }
        let mut speaker = sound::Speaker::default();
        speaker.load(&mut r)?;
        let (_, mut pc) = r.chunk(*b"QLPT", 1)?;
        let port_states = [pc.bytes()?.to_vec(), pc.bytes()?.to_vec()];
        for (d, s) in self.board.ports.iter().zip(&port_states) {
            if d.is_none() != s.is_empty() {
                return Err(StateError::Invalid("ql port device differs"));
            }
        }
        let mut input = self.input.clone();
        input.load(&mut r)?;
        let mut d = drives_at;
        for drive in &mut self.board.mdv {
            drive.load(&mut d)?;
        }
        let b = &mut self.board;
        b.ram = ram;
        b.control = control;
        b.clock = clock;
        b.frame = frame;
        b.frame_done = frame_done;
        b.pixels = pixels;
        b.zx = zx;
        b.speaker = speaker;
        for (d, s) in b.ports.iter_mut().zip(&port_states) {
            if let Some(d) = d {
                d.load_state(s)?;
            }
        }
        self.cpu = cpu;
        self.input = input;
        if let Some(p) = &mut self.printer {
            p.load_chunk(s);
        }
        Ok(())
    }
}

impl DebugTarget for Ql {
    fn regs(&self) -> RegisterSet {
        self.cpu.regs()
    }

    fn set_reg(&mut self, name: &str, v: u32) {
        self.cpu.set_reg(name, v);
    }

    /// Big-endian like the 68008.
    fn peek(&self, space: MemSpaceId, addr: u32, size: Size) -> Option<u32> {
        let b = &self.board;
        let byte = |a: u32| -> Option<u8> {
            match space {
                CPU_SPACE => Some(b.peek_byte(a)),
                RAM_SPACE => b.ram.get(a as usize).copied(),
                ROM_SPACE => b.rom.get(a as usize).copied(),
                _ => None,
            }
        };
        (0..size.bytes()).try_fold(0u32, |v, i| {
            Some(v << 8 | u32::from(byte(addr.wrapping_add(i))?))
        })
    }

    fn poke(&mut self, space: MemSpaceId, addr: u32, size: Size, v: u32) -> bool {
        let n = size.bytes();
        for i in 0..n {
            let a = addr.wrapping_add(i);
            let byte = (v >> (8 * (n - 1 - i))) as u8;
            let slot = match space {
                CPU_SPACE => self
                    .board
                    .ram_index(a & ADDR_MASK)
                    .and_then(|i| self.board.ram.get_mut(i)),
                RAM_SPACE => self.board.ram.get_mut(a as usize),
                _ => None,
            };
            match slot {
                Some(r) => *r = byte,
                None => return false,
            }
        }
        true
    }

    fn disassemble(&self, addr: u32) -> Instr {
        self.cpu.disassemble(&PeekBus(&self.board), addr)
    }
}
