//! Fairchild Channel F (1976) and its family: the Channel F System II and
//! the German licence builds Saba Videoplay and Saba Videoplay 2.
//!
//! A Fairchild F8 (`cpu-f8`: the 3850 with its 64 bytes of scratchpad, the
//! machine's only RAM), two 3851 program storage units with 1 KB of BIOS
//! each, a video RAM of 128 × 64 cells of two bits that the processor
//! reaches only through I/O ports, three fixed tones, two hand controllers
//! with eight switches each, four console buttons and the cartridge
//! (`devices-cartridge::channelf`).
//!
//! **Models.** `videoplay` (default) and `videoplay2`: PAL, the processor
//! at 2.000 MHz (a 4 MHz crystal of its own). `channelf` and `channelf2`:
//! NTSC, 1.7897725 MHz (the colour carrier halved). The machine's time is
//! counted in periods of this clock.
//!
//! **Memory map.** `$0000`–`$03FF` the first BIOS ROM (SL31253, or the
//! later SL90025), `$0400`–`$07FF` the second (SL31254), `$0800`–`$FFFF`
//! the cartridge; where nothing answers a read gives `$FF`. The BIOS
//! starts a cartridge whose first byte is `$55` at `$0802`.
//!
//! **I/O ports.** A port's pin is the wired AND of the latch and whatever
//! pulls it from outside, and the processor sees it inverted: a read gives
//! the latch ORed with the complement of the outside lines, so a program
//! writes 0 before it reads and a closed switch reads as 0.
//!
//! | Port | Written | Read |
//! | --- | --- | --- |
//! | 0 | bit 5: the video RAM's write strobe; bit 6: 1 takes the controllers off the ports | bits 0–3: the console buttons 1 (TIME), 2 (MODE), 3 (HOLD), 4 (START) |
//! | 1 | bits 7–6: the colour to write, inverted (`$C0` background, `$80` blue, `$40` red, `$00` green) | the right controller |
//! | 4 | bits 6–0: the column, inverted | the left controller |
//! | 5 | bits 5–0: the row, inverted; bits 7–6: the tone (`01` 1 kHz, `10` 500 Hz, `11` 120 Hz) | – |
//!
//! A controller's bits: 0 right, 1 left, 2 back, 3 forward, 4 twist
//! counter-clockwise, 5 twist clockwise, 6 pull up, 7 push down. With bit
//! 6 of port 0 set the left controller is gone from port 4 and the right
//! one from bits 7 and 6 of port 1.
//!
//! **Video.** A write to port 0 with bit 5 set stores the colour at the
//! column and row the latches hold (the real machine wants the strobe held
//! for a while; not modelled). The picture is the video RAM read out
//! again and again: 128 cells a line, of which a television shows columns
//! 4–105, and every row of cells on four (NTSC) or five (PAL) scan lines,
//! rows 4–61 visible. NTSC: 112 clock periods a line (15 980 Hz), 264
//! lines; PAL: 128 periods a line (15 625 Hz), 312 lines. Bit 1 of the
//! cells in columns 125 and 126 chooses the row's palette: neither black
//! background with every other cell white, 125 light blue, 126 light grey,
//! both light green background with blue, red and green cells. A scan line
//! is drawn from the video RAM as it is when the line begins.
//!
//! **Sound** ([`sound`]). The tones are taps of the picture's line
//! counters: the line rate divided by 16 (1 kHz), by 32 (500 Hz), and for
//! the third the rate divided by 64 while its division by 256 is high
//! (bursts of pulses, 120 Hz by name). A tone starts at full volume when
//! the two bits change to it and dies away with a half-life of about 9 ms.
//!
//! **Input.** The hand controllers are part of the machine: digital
//! controller events on port 0 (the right controller, the one most games
//! for one player use) and port 1 (the left); buttons bit 0 push down, 1
//! pull up, 2 twist counter-clockwise, 3 twist clockwise. The console's
//! buttons are the keyboard's machine keys 0–3 ([`keys`]) and panel
//! controls 1–4; control 0 is RESET. Machine keys 4–7 work the right
//! controller's twist counter-clockwise, twist clockwise, pull and push,
//! which a joystick on the keyboard has no keys for.
//!
//! Interrupts come only from the cartridge (the 3853's timer and the
//! Saba Module's, see `devices-cartridge::channelf`), which is clocked
//! with the machine.
//!
//! Not built: the interrupt and timer circuits of the 3851s (the BIOS and
//! the known cartridges do not use them); the System II's changed sound
//! circuit; the palette's fetch at the end of a scan line.
//!
//! Sources: the VES wiki (<https://channelf.se/veswiki/>: ports, video
//! RAM, palettes, reading the controllers, sound, the BIOS disassembly);
//! Fairchild's F3850 data sheet (the ports' inversion and wired AND);
//! lidnariq's notes on the video circuit
//! (<https://forums.nesdev.org/viewtopic.php?t=20475>); Sean Riddle's
//! Channel F pages (<https://seanriddle.com/chanf.html>); MAME's
//! `fairchild/channelf.cpp`, `channelf_v.cpp` and `channelf_a.cpp` read
//! for facts (clocks, line and frame lengths, the visible window, colour
//! values, the tones' taps and decay), 2026-12-03. The implementation is
//! this project's own.

#![forbid(unsafe_code)]

pub mod sound;
pub mod stub;

use cpu_f8::{F8Bus, F8};
use devices_cartridge::channelf::ChfCart;
use devices_cartridge::CartSlot;
use mimic_core::frame::{
    FieldParity, FrameRef, OutputType, PixelData, Rgb8, SignalInfo, VideoStandard,
};
use mimic_core::input::{Dirs, InputEvent, InputQueue, InputTarget, TimedInput};
use mimic_core::machine::ChipReg;
use mimic_core::media::{MediaKind, MediaSlot, MediaSlotInfo, SlotId};
use mimic_core::port::{PortDevice, PortError, PortId, PortInfo};
use mimic_core::registry::{ConfigError, MachineConfig, MachineEntry};
use mimic_core::{
    BeamPos, Bus, ChipInfo, Cpu, Cycle, DebugHooks, DebugTarget, DeviceId, Instr, LightGroup,
    Machine, MemSpace, MemSpaceId, RegisterSet, ResetKind, Savestate, Scheduler, Size, StateError,
    StateReader, StateWriter, StopReason,
};

use sound::Sound;

pub const CPU: DeviceId = DeviceId("cpu");
/// The processor's view, `$0000`–`$FFFF`.
pub const CPU_SPACE: MemSpaceId = MemSpaceId(0);
/// The 3850's scratchpad, 64 bytes.
pub const SCRATCH_SPACE: MemSpaceId = MemSpaceId(1);
/// The video RAM: 8192 cells (row × 128 + column), two bits each.
pub const VRAM_SPACE: MemSpaceId = MemSpaceId(2);
/// The cartridge's whole ROM.
pub const ROM_SPACE: MemSpaceId = MemSpaceId(3);
/// The cartridge's RAM at `$2800`, 2 KB.
pub const CART_RAM_SPACE: MemSpaceId = MemSpaceId(4);
pub const SLOT_CARTRIDGE: SlotId = SlotId(0);
/// The right hand controller, as a controller port for the input mapper.
pub const PORT_RIGHT: PortId = PortId(0);
/// The left hand controller.
pub const PORT_LEFT: PortId = PortId(1);

pub const CLOCK_HZ_NTSC: u32 = 1_789_772;
pub const CLOCK_HZ_PAL: u32 = 2_000_000;

/// The video RAM's size in cells.
pub const COLUMNS: usize = 128;
pub const ROWS: usize = 64;
/// The window a television shows.
pub const FIRST_COLUMN: usize = 4;
pub const FIRST_ROW: usize = 4;
pub const WIDTH: usize = 102;
pub const VISIBLE_ROWS: usize = 58;

/// Machine keys: the console's four buttons.
pub mod keys {
    pub const BUTTON1: u16 = 0;
    pub const BUTTON2: u16 = 1;
    pub const BUTTON3: u16 = 2;
    pub const BUTTON4: u16 = 3;
    /// The right controller: twist counter-clockwise, twist clockwise,
    /// pull up, push down.
    pub const TWIST_CCW: u16 = 4;
    pub const TWIST_CW: u16 = 5;
    pub const PULL: u16 = 6;
    pub const PUSH: u16 = 7;
}

/// A controller's switches as the ports carry them.
pub mod stick {
    pub const RIGHT: u8 = 0x01;
    pub const LEFT: u8 = 0x02;
    pub const BACK: u8 = 0x04;
    pub const FORWARD: u8 = 0x08;
    pub const TWIST_CCW: u8 = 0x10;
    pub const TWIST_CW: u8 = 0x20;
    pub const PULL: u8 = 0x40;
    pub const PUSH: u8 = 0x80;
}

const fn rgb(r: u8, g: u8, b: u8) -> Rgb8 {
    Rgb8 { r, g, b }
}

/// The eight colours: black, white, red, green, blue, light grey, light
/// green, light blue (the values the Channel F's emulators agree on).
pub static PALETTE: [Rgb8; 8] = [
    rgb(0x10, 0x10, 0x10),
    rgb(0xfd, 0xfd, 0xfd),
    rgb(0xff, 0x31, 0x53),
    rgb(0x02, 0xcc, 0x5d),
    rgb(0x4b, 0x3f, 0xf3),
    rgb(0xe0, 0xe0, 0xe0),
    rgb(0x91, 0xff, 0xa6),
    rgb(0xce, 0xd0, 0xff),
];

/// A row's four colours (cell values 0–3: background, blue, red, green) by
/// its palette (bit 1 of column 125, and of column 126 as the upper bit).
const ROW_COLOURS: [[u8; 4]; 4] = [[0, 1, 1, 1], [7, 4, 2, 3], [5, 4, 2, 3], [6, 4, 2, 3]];

pub fn entry() -> MachineEntry {
    MachineEntry {
        id: "channelf",
        name: "Fairchild Channel F / Saba Videoplay",
        models: &["videoplay", "videoplay2", "channelf", "channelf2"],
        video_formats: &[],
        create: |config| Ok(Box::new(ChannelF::new(config)?)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Videoplay,
    Videoplay2,
    ChannelF,
    ChannelF2,
}

impl Model {
    pub fn pal(self) -> bool {
        matches!(self, Model::Videoplay | Model::Videoplay2)
    }

    pub fn clock_hz(self) -> u32 {
        if self.pal() {
            CLOCK_HZ_PAL
        } else {
            CLOCK_HZ_NTSC
        }
    }

    /// Clock periods a scan line.
    pub fn line_clocks(self) -> u16 {
        if self.pal() {
            128
        } else {
            112
        }
    }

    /// Scan lines a field.
    pub fn lines(self) -> u16 {
        if self.pal() {
            312
        } else {
            264
        }
    }

    /// Scan lines a row of cells is shown on.
    pub fn row_lines(self) -> u16 {
        if self.pal() {
            5
        } else {
            4
        }
    }

    /// The picture's height in scan lines.
    pub fn height(self) -> usize {
        VISIBLE_ROWS * usize::from(self.row_lines())
    }
}

/// Everything on the bus except the processor.
#[derive(Clone, Debug)]
struct Board {
    model: Model,
    bios: Vec<u8>,
    /// The working copy of the inserted cartridge.
    cart: Option<ChfCart>,
    /// The video RAM's cells, row × 128 + column.
    vram: Vec<u8>,
    /// What was written to ports 0, 1, 4 and 5.
    latch: [u8; 4],
    /// The console buttons held (bits 0–3).
    buttons: u8,
    /// The controllers' switches closed ([`stick`]): right, left.
    sticks: [u8; 2],
    /// The buttons held through the keyboard and through the panel.
    key_buttons: u8,
    panel_buttons: u8,
    /// The right controller's switches held through the keyboard.
    key_stick: u8,
    sound: Sound,
    samples: Vec<i16>,
    /// The beam: the scan line and the clock period in it.
    line: u16,
    x: u16,
    fields: u64,
    /// The picture: [`WIDTH`] × the model's height, colours of [`PALETTE`].
    frame: Vec<u8>,
    frame_done: bool,
}

impl Board {
    /// The latch of a port, if it is one of the console's.
    fn latch_of(port: u8) -> Option<usize> {
        match port {
            0 => Some(0),
            1 => Some(1),
            4 => Some(2),
            5 => Some(3),
            _ => None,
        }
    }

    /// What a read of a port gives (no side effects).
    fn port_peek(&self, port: u8) -> u8 {
        let controllers = self.latch[0] & 0x40 == 0;
        match port {
            0 => self.latch[0] | !(self.buttons & 0x0f),
            1 => {
                let seen = if controllers { 0xff } else { 0x3f };
                self.latch[1] | !((self.sticks[0] | self.key_stick) & seen)
            }
            4 if controllers => self.latch[2] | !self.sticks[1],
            4 => self.latch[2],
            5 => self.latch[3],
            _ => match &self.cart {
                Some(c) if c.has_port(port) => c.port_in(port),
                _ => 0xff,
            },
        }
    }

    fn port_out(&mut self, port: u8, v: u8) {
        match Self::latch_of(port) {
            Some(i) => self.latch[i] = v,
            None => {
                if let Some(c) = &mut self.cart {
                    if c.has_port(port) {
                        c.port_out(port, v);
                    }
                }
                return;
            }
        }
        match port {
            0 if v & 0x20 != 0 => {
                let column = usize::from(!self.latch[2] & 0x7f);
                let row = usize::from(!self.latch[3] & 0x3f);
                self.vram[row * COLUMNS + column] = !self.latch[1] >> 6;
            }
            5 => self.sound.set_mode(v >> 6),
            _ => {}
        }
    }

    fn read(&mut self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x07ff => self.bios[usize::from(addr)],
            _ => self.cart.as_mut().map_or(0xff, |c| c.read(addr)),
        }
    }

    fn peek(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x07ff => self.bios[usize::from(addr)],
            _ => self.cart.as_ref().map_or(0xff, |c| c.peek(addr)),
        }
    }

    fn write(&mut self, addr: u16, v: u8) {
        if addr >= 0x0800 {
            if let Some(c) = &mut self.cart {
                c.write(addr, v);
            }
        }
    }

    /// The frame's row that shows scan line `line`.
    fn frame_row(&self, line: u16) -> Option<usize> {
        let first = FIRST_ROW as u16 * self.model.row_lines();
        let row = usize::from(line.checked_sub(first)?);
        (row < self.model.height()).then_some(row)
    }

    /// Draw the scan line that begins, from the video RAM as it is.
    fn draw_line(&mut self) {
        let Some(y) = self.frame_row(self.line) else {
            return;
        };
        let row = usize::from(self.line / self.model.row_lines());
        let cells = &self.vram[row * COLUMNS..(row + 1) * COLUMNS];
        let palette = usize::from(cells[125] >> 1 & 1 | cells[126] & 2);
        let colours = &ROW_COLOURS[palette];
        let out = &mut self.frame[y * WIDTH..(y + 1) * WIDTH];
        for (pixel, cell) in out.iter_mut().zip(&cells[FIRST_COLUMN..]) {
            *pixel = colours[usize::from(*cell & 3)];
        }
    }

    /// One period of the clock.
    fn clock(&mut self) {
        if let Some(c) = &mut self.cart {
            c.clock();
        }
        self.x += 1;
        if self.x & 15 == 0 {
            if let Some(s) = self.sound.sample() {
                self.samples.push(s);
            }
        }
        if self.x == self.model.line_clocks() {
            self.x = 0;
            self.line += 1;
            self.sound.line();
            if self.line == self.model.lines() {
                self.line = 0;
                self.fields += 1;
                self.frame_done = true;
            }
            self.draw_line();
        }
    }
}

/// The processor's bus: every cycle first runs the machine.
struct ChfBus<'a> {
    b: &'a mut Board,
    dbg: Option<&'a mut DebugHooks>,
    beam: BeamPos,
}

impl F8Bus for ChfBus<'_> {
    fn cycle(&mut self, clocks: u32) {
        for _ in 0..clocks {
            self.b.clock();
        }
    }

    fn read(&mut self, addr: u16) -> u8 {
        let v = self.b.read(addr);
        match self.dbg.as_deref_mut() {
            Some(dbg) if dbg.read_armed(CPU_SPACE) => {
                let a = u32::from(addr);
                let seen = dbg.on_read(CPU_SPACE, a, Size::Byte, u32::from(v));
                dbg.trace_read(CPU_SPACE, a, Size::Byte, seen, self.beam);
                seen as u8
            }
            _ => v,
        }
    }

    fn write(&mut self, addr: u16, v: u8) {
        if let Some(dbg) = self.dbg.as_deref_mut() {
            if dbg.write_armed(CPU_SPACE) {
                let a = u32::from(addr);
                dbg.trace_write(CPU_SPACE, a, Size::Byte, u32::from(v), self.beam);
                if !dbg.on_write(CPU_SPACE, a, Size::Byte, u32::from(v)) {
                    return;
                }
            }
        }
        self.b.write(addr, v);
    }

    fn port_in(&mut self, port: u8) -> u8 {
        self.b.port_peek(port)
    }

    fn port_out(&mut self, port: u8, v: u8) {
        self.b.port_out(port, v);
    }

    fn irq(&self) -> bool {
        self.b.cart.as_ref().is_some_and(ChfCart::irq)
    }

    fn irq_vector(&mut self) -> u16 {
        self.b.cart.as_mut().map_or(0, ChfCart::irq_vector)
    }
}

/// The debugger's view of memory: no side effects.
struct PeekBus<'a>(&'a Board);

impl Bus for PeekBus<'_> {
    fn read(&mut self, addr: u32, size: Size) -> u32 {
        self.peek(addr, size)
    }

    fn peek(&self, addr: u32, _size: Size) -> u32 {
        u32::from(self.0.peek(addr as u16))
    }

    fn write(&mut self, _addr: u32, _size: Size, _v: u32) {}

    fn addr_bits(&self) -> u8 {
        16
    }
}

pub struct ChannelF {
    cpu: F8,
    board: Board,
    slot: CartSlot<ChfCart>,
    /// Clock periods since power-on.
    sched: Scheduler,
    input: InputQueue,
    frame_done_pending: bool,
}

/// The two BIOS ROMs of a configuration as one image of 2 KB.
fn bios(config: &MachineConfig, model: Model) -> Result<Vec<u8>, ConfigError> {
    // The first Channel F had SL31253, the later machines SL90025; either
    // runs every model.
    let order = match model {
        Model::ChannelF => ["sl31253", "sl90025"],
        _ => ["sl90025", "sl31253"],
    };
    let first = order
        .iter()
        .find_map(|role| config.roms.get(*role))
        .ok_or_else(|| ConfigError::MissingRom(order[0].into()))?;
    let second = config
        .roms
        .get("sl31254")
        .ok_or_else(|| ConfigError::MissingRom("sl31254".into()))?;
    if first.len() != 0x400 || second.len() != 0x400 {
        return Err(ConfigError::Invalid(format!(
            "the BIOS ROMs must be 1024 bytes each, got {} and {}",
            first.len(),
            second.len()
        )));
    }
    Ok([first.as_slice(), second.as_slice()].concat())
}

impl ChannelF {
    pub fn new(config: &MachineConfig) -> Result<Self, ConfigError> {
        let model = match config.model.as_deref() {
            None | Some("videoplay") => Model::Videoplay,
            Some("videoplay2") => Model::Videoplay2,
            Some("channelf") => Model::ChannelF,
            Some("channelf2") => Model::ChannelF2,
            Some(other) => return Err(ConfigError::UnknownModel(other.into())),
        };
        if let Some((key, _)) = config.options.iter().find(|(k, _)| *k != "roms") {
            return Err(ConfigError::Invalid(format!(
                "the Channel F has no option '{key}'"
            )));
        }
        let bios = match config.options.get("roms").map(String::as_str) {
            Some("stub") => stub::rom(),
            Some(other) => return Err(ConfigError::Invalid(format!("roms option '{other}'"))),
            None => bios(config, model)?,
        };
        let mut m = Self {
            cpu: F8::new(),
            board: Board {
                model,
                bios,
                cart: None,
                vram: vec![0; COLUMNS * ROWS],
                latch: [0; 4],
                buttons: 0,
                sticks: [0; 2],
                key_buttons: 0,
                panel_buttons: 0,
                key_stick: 0,
                sound: Sound::new(model.pal())
                    .ok_or_else(|| ConfigError::Invalid("audio rate".into()))?,
                samples: Vec::new(),
                line: 0,
                x: 0,
                fields: 0,
                frame: vec![0; WIDTH * model.height()],
                frame_done: false,
            },
            slot: devices_cartridge::channelf::slot(),
            sched: Scheduler::new(),
            input: InputQueue::new(),
            frame_done_pending: false,
        };
        m.power_on();
        Ok(m)
    }

    pub fn model(&self) -> Model {
        self.board.model
    }

    /// Power-on. What the real machine's RAMs and latches hold then is
    /// not defined; here it is 0.
    fn power_on(&mut self) {
        let b = &mut self.board;
        b.cart = self.slot.cart().cloned();
        if let Some(c) = &mut b.cart {
            c.set_clock_hz(b.model.clock_hz());
            c.power_on();
        }
        b.vram.fill(0);
        b.latch = [0; 4];
        b.sound.power_on();
        b.samples.clear();
        b.frame_done = false;
        self.cpu = F8::new();
        self.input.clear();
        self.frame_done_pending = false;
    }

    fn beam_pos(&self) -> BeamPos {
        let b = &self.board;
        // 128 cells pass in a line, whatever its length in clocks.
        let cell = usize::from(b.x) * COLUMNS / usize::from(b.model.line_clocks());
        BeamPos {
            frame: b.fields,
            line: b.line,
            cycle: b.x,
            hpos: cell.saturating_sub(FIRST_COLUMN).min(WIDTH - 1) as u16,
        }
    }

    /// One instruction. Returns `Some` if emulation must stop.
    fn instruction(&mut self, mut dbg: Option<&mut DebugHooks>) -> Option<StopReason> {
        if self.slot.take_changed() {
            self.power_on();
        }
        while let Some(ev) = self.input.pop_due(self.sched.now()) {
            self.apply_input(ev);
        }
        let beam = self.beam_pos();
        let clocks = {
            let mut bus = ChfBus {
                b: &mut self.board,
                dbg: dbg.as_deref_mut(),
                beam,
            };
            self.cpu.step(&mut bus)
        };
        self.sched.advance(u64::from(clocks));
        let frame = std::mem::take(&mut self.board.frame_done);
        if let Some(dbg) = dbg {
            let next_pc = u32::from(self.cpu.pc0);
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
                self.frame_done_pending |= frame;
                return Some(stop);
            }
        }
        frame.then_some(StopReason::FrameDone)
    }

    fn apply_input(&mut self, ev: TimedInput) {
        let b = &mut self.board;
        match (ev.target, ev.event) {
            (InputTarget::Port(port), InputEvent::Digital { dirs, buttons })
                if port == PORT_RIGHT || port == PORT_LEFT =>
            {
                let mut held = 0;
                for (dir, bit) in [
                    (Dirs::RIGHT, stick::RIGHT),
                    (Dirs::LEFT, stick::LEFT),
                    (Dirs::DOWN, stick::BACK),
                    (Dirs::UP, stick::FORWARD),
                ] {
                    if dirs.contains(dir) {
                        held |= bit;
                    }
                }
                for (button, bit) in [
                    (0x01, stick::PUSH),
                    (0x02, stick::PULL),
                    (0x04, stick::TWIST_CCW),
                    (0x08, stick::TWIST_CW),
                ] {
                    if buttons & button != 0 {
                        held |= bit;
                    }
                }
                b.sticks[port.0 as usize] = held;
            }
            (InputTarget::Keyboard, InputEvent::Key { machine_key, down })
                if machine_key.0 <= keys::BUTTON4 =>
            {
                let bit = 1 << machine_key.0;
                if down {
                    b.key_buttons |= bit;
                } else {
                    b.key_buttons &= !bit;
                }
                b.buttons = b.key_buttons | b.panel_buttons;
            }
            (InputTarget::Keyboard, InputEvent::Key { machine_key, down })
                if machine_key.0 <= keys::PUSH =>
            {
                let bit = 1 << machine_key.0;
                if down {
                    b.key_stick |= bit;
                } else {
                    b.key_stick &= !bit;
                }
            }
            (InputTarget::Panel, InputEvent::Control { id, value }) => match id.0 {
                0 if value == 1 => self.reset(ResetKind::Soft),
                n @ 1..=4 => {
                    let bit = 1 << (n - 1);
                    if value != 0 {
                        b.panel_buttons |= bit;
                    } else {
                        b.panel_buttons &= !bit;
                    }
                    b.buttons = b.key_buttons | b.panel_buttons;
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn signal(&self) -> SignalInfo {
        let m = self.board.model;
        SignalInfo {
            // 128 cells a line.
            pixel_clock_hz: (u64::from(m.clock_hz()) * COLUMNS as u64 / u64::from(m.line_clocks()))
                as u32,
            active_pixels: WIDTH as u32,
            total_pixels: COLUMNS as u32,
            lines_per_field: u32::from(m.lines()),
            standard: if m.pal() {
                VideoStandard::Pal
            } else {
                VideoStandard::Ntsc
            },
            output: OutputType::Composite,
            field: FieldParity::Progressive,
        }
    }
}

/// A scratchpad register (tests and tools).
pub fn scratch(m: &ChannelF, n: usize) -> u8 {
    m.cpu.r[n & 0x3f]
}

/// A cell of the video RAM (tests and tools).
pub fn cell(m: &ChannelF, column: usize, row: usize) -> u8 {
    m.board.vram[(row % ROWS) * COLUMNS + column % COLUMNS]
}

impl Machine for ChannelF {
    fn run_frame(&mut self, dbg: &mut DebugHooks) -> StopReason {
        if std::mem::take(&mut self.frame_done_pending) {
            return StopReason::FrameDone;
        }
        if self.board.line == 0 && self.board.x < 16 {
            for f in dbg.per_frame_freezes() {
                for i in 0..f.size.bytes() {
                    self.poke(f.space, f.addr + i, Size::Byte, f.value >> (8 * i));
                }
            }
        }
        loop {
            if let Some(stop) = self.instruction(Some(dbg)) {
                return stop;
            }
        }
    }

    fn step_cycle(&mut self) -> StopReason {
        self.instruction(None);
        StopReason::StepDone
    }

    /// Soft: the console's RESET button (the processor starts again, the
    /// memories keep their contents). Hard: a power cycle.
    fn reset(&mut self, kind: ResetKind) {
        match kind {
            ResetKind::Soft => {
                self.cpu.reset();
                if let Some(c) = &mut self.board.cart {
                    c.reset();
                }
            }
            _ => self.power_on(),
        }
    }

    fn framebuffer(&self) -> FrameRef<'_> {
        FrameRef {
            width: WIDTH as u32,
            height: self.board.model.height() as u32,
            pixels: PixelData::Indexed {
                pixels: &self.board.frame,
                palette: &PALETTE,
            },
            luma_chroma: None,
            signal: self.signal(),
        }
    }

    fn frame_row(&self, line: u16) -> Option<u32> {
        self.board.frame_row(line).map(|r| r as u32)
    }

    fn audio(&mut self, out: &mut Vec<i16>) -> mimic_core::AudioFormat {
        out.append(&mut self.board.samples);
        mimic_core::AudioFormat {
            sample_rate: mimic_core::SAMPLE_RATE,
            channels: 1,
        }
    }

    fn beam(&self) -> Option<BeamPos> {
        Some(self.beam_pos())
    }

    fn memory_spaces(&self) -> Vec<MemSpace> {
        let space = |id, name, addr_bits| MemSpace {
            id,
            name,
            device: CPU,
            addr_bits,
            big_endian: true,
        };
        vec![
            space(CPU_SPACE, "cpu", 16),
            space(SCRATCH_SPACE, "scratchpad", 6),
            space(VRAM_SPACE, "vram", 13),
            space(ROM_SPACE, "rom", 18),
            space(CART_RAM_SPACE, "cartram", 11),
        ]
    }

    fn chips(&self) -> Vec<ChipInfo> {
        let b = &self.board;
        let reg = |name, port: Option<u8>, value: u8| ChipReg {
            name,
            addr: port.map(u32::from),
            value: u32::from(value),
            bits: 8,
        };
        vec![
            ChipInfo {
                name: "ports",
                regs: vec![
                    reg("PORT0", Some(0), b.latch[0]),
                    reg("PORT1", Some(1), b.latch[1]),
                    reg("PORT4", Some(4), b.latch[2]),
                    reg("PORT5", Some(5), b.latch[3]),
                    reg("IN0", Some(0), b.port_peek(0)),
                    reg("IN1", Some(1), b.port_peek(1)),
                    reg("IN4", Some(4), b.port_peek(4)),
                ],
            },
            ChipInfo {
                name: "video",
                regs: vec![
                    reg("COLUMN", None, !b.latch[2] & 0x7f),
                    reg("ROW", None, !b.latch[3] & 0x3f),
                    reg("COLOUR", None, !b.latch[1] >> 6),
                    reg("TONE", None, b.latch[3] >> 6),
                ],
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
        self.sched.now()
    }

    fn controls(&self) -> Vec<mimic_core::ControlInfo> {
        let held = |bit: u8| self.board.buttons & bit != 0;
        vec![
            mimic_core::ControlInfo::button(0, "RESET", false),
            mimic_core::ControlInfo::button(1, "1 TIME", held(1)),
            mimic_core::ControlInfo::button(2, "2 MODE", held(2)),
            mimic_core::ControlInfo::button(3, "3 HOLD", held(4)),
            mimic_core::ControlInfo::button(4, "4 START", held(8)),
        ]
    }

    /// The lamp of Saba's chess cartridge, while a cartridge with it is in.
    fn lights(&self) -> Vec<LightGroup> {
        match &self.board.cart {
            Some(c) if !c.is_multi() => {
                let red = if c.led { 255 } else { 0 };
                vec![LightGroup::from_light("CARTRIDGE", &[[red, 0, 0]])]
            }
            _ => Vec::new(),
        }
    }

    /// The hand controllers are wired in: nothing to plug.
    fn ports(&self) -> Vec<PortInfo> {
        Vec::new()
    }

    fn connect(&mut self, port: PortId, _dev: Box<dyn PortDevice>) -> Result<(), PortError> {
        Err(PortError::NoSuchPort(port))
    }

    fn disconnect(&mut self, _port: PortId) -> Option<Box<dyn PortDevice>> {
        None
    }

    fn media_slots(&self) -> Vec<MediaSlotInfo> {
        vec![MediaSlotInfo {
            id: SLOT_CARTRIDGE,
            name: "cartridge",
            kind: MediaKind::Cartridge,
            inserted: self.slot.is_inserted(),
        }]
    }

    fn media_slot(&mut self, slot: SlotId) -> Option<&mut dyn MediaSlot> {
        (slot == SLOT_CARTRIDGE).then_some(&mut self.slot as &mut dyn MediaSlot)
    }

    fn save_state(&self) -> Vec<u8> {
        let mut w = StateWriter::new();
        let b = &self.board;
        w.chunk(*b"CHNF", 1, |w| {
            w.u8(b.model as u8);
            w.bool(self.frame_done_pending);
            w.bytes(&b.vram);
            w.bytes(&b.latch);
            for v in [b.buttons, b.key_buttons, b.panel_buttons, b.key_stick] {
                w.u8(v);
            }
            w.bytes(&b.sticks);
            w.u16(b.line);
            w.u16(b.x);
            w.u64(b.fields);
            w.bytes(&b.frame);
            w.bool(b.frame_done);
            w.bool(b.cart.is_some());
        });
        self.cpu.save(&mut w);
        b.sound.save(&mut w);
        if let Some(c) = &b.cart {
            c.save(&mut w);
        }
        self.sched.save(&mut w);
        self.input.save(&mut w);
        w.into_bytes()
    }

    /// Atomic: everything loads into copies first.
    fn load_state(&mut self, s: &[u8]) -> Result<(), StateError> {
        // A cartridge that went in since the last instruction counts.
        if self.slot.take_changed() {
            self.power_on();
        }
        let mut r = StateReader::new(s);
        let (_, mut c) = r.chunk(*b"CHNF", 1)?;
        let mut board = self.board.clone();
        if c.u8()? != board.model as u8 {
            return Err(StateError::Invalid("model differs"));
        }
        let frame_done_pending = c.bool()?;
        let (vram, latch) = (c.bytes()?, c.bytes()?);
        if vram.len() != board.vram.len() || latch.len() != 4 {
            return Err(StateError::Invalid("video RAM size"));
        }
        for (cell, v) in board.vram.iter_mut().zip(vram) {
            *cell = v & 3;
        }
        board.latch.copy_from_slice(latch);
        board.buttons = c.u8()? & 0x0f;
        board.key_buttons = c.u8()? & 0x0f;
        board.panel_buttons = c.u8()? & 0x0f;
        board.key_stick = c.u8()? & 0xf0;
        let sticks = c.bytes()?;
        if sticks.len() != 2 {
            return Err(StateError::Invalid("controllers"));
        }
        board.sticks.copy_from_slice(sticks);
        board.line = c.u16()?;
        board.x = c.u16()?;
        if board.line >= board.model.lines() || board.x >= board.model.line_clocks() {
            return Err(StateError::Invalid("beam position"));
        }
        board.fields = c.u64()?;
        let frame = c.bytes()?;
        if frame.len() != board.frame.len() {
            return Err(StateError::Invalid("frame size"));
        }
        for (pixel, v) in board.frame.iter_mut().zip(frame) {
            *pixel = v & 7;
        }
        board.frame_done = c.bool()?;
        if c.bool()? != board.cart.is_some() {
            return Err(StateError::Invalid("cartridge differs"));
        }
        board.samples.clear();
        let mut cpu = self.cpu.clone();
        let mut sched = self.sched.clone();
        let mut input = self.input.clone();
        cpu.load(&mut r)?;
        board.sound.load(&mut r)?;
        if let Some(cart) = &mut board.cart {
            cart.load(&mut r)?;
        }
        sched.load(&mut r)?;
        input.load(&mut r)?;
        self.cpu = cpu;
        self.board = board;
        self.sched = sched;
        self.input = input;
        self.frame_done_pending = frame_done_pending;
        Ok(())
    }
}

impl DebugTarget for ChannelF {
    fn regs(&self) -> RegisterSet {
        self.cpu.regs()
    }

    fn set_reg(&mut self, name: &str, v: u32) {
        self.cpu.set_reg(name, v);
    }

    fn peek(&self, space: MemSpaceId, addr: u32, size: Size) -> Option<u32> {
        let b = &self.board;
        let byte = |a: u32| -> Option<u32> {
            let v = match space {
                CPU_SPACE => b.peek(a as u16),
                SCRATCH_SPACE => *self.cpu.r.get(a as usize)?,
                VRAM_SPACE => *b.vram.get(a as usize)?,
                ROM_SPACE => *b.cart.as_ref()?.rom().get(a as usize)?,
                CART_RAM_SPACE => *b.cart.as_ref()?.ram().get(a as usize)?,
                _ => return None,
            };
            Some(u32::from(v))
        };
        // The F8's words have their upper byte first.
        (0..size.bytes()).try_fold(0, |v, i| Some(v << 8 | byte(addr.wrapping_add(i))?))
    }

    fn poke(&mut self, space: MemSpaceId, addr: u32, size: Size, v: u32) -> bool {
        let n = size.bytes();
        for i in 0..n {
            let a = addr.wrapping_add(i) as usize;
            let byte = (v >> (8 * (n - 1 - i))) as u8;
            let b = &mut self.board;
            let place = match space {
                // The cartridge's RAM; the ROMs stay as they are.
                CPU_SPACE if (0x2800..=0x2fff).contains(&a) => b
                    .cart
                    .as_mut()
                    .and_then(|c| c.ram_mut().get_mut(a - 0x2800)),
                SCRATCH_SPACE => self.cpu.r.get_mut(a),
                VRAM_SPACE => {
                    if let Some(cell) = b.vram.get_mut(a) {
                        *cell = byte & 3;
                        continue;
                    }
                    None
                }
                CART_RAM_SPACE => b.cart.as_mut().and_then(|c| c.ram_mut().get_mut(a)),
                _ => None,
            };
            match place {
                Some(p) => *p = byte,
                None => return false,
            }
        }
        true
    }

    fn disassemble(&self, addr: u32) -> Instr {
        self.cpu.disassemble(&PeekBus(&self.board), addr)
    }
}

#[cfg(test)]
mod tests;
