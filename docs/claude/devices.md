# External devices and ports

Part of the project's instructions for Claude Code; the core is `CLAUDE.md` at the repository root, the index of these files is its section "Further documentation".

Peripherals are modeled the way the hardware is: a machine has **ports** (physical connectors), **devices** plug into ports, and **drives** hold **media** in **slots**. Host hardware is mapped onto these from the outside. Three layers, never mixed:

```
Host layer (mimic-input, media-backends)   gamepad, keyboard, mouse, files, folders, USB floppy adapters
        │  host-neutral InputEvent / MediaBackend
Device layer (devices-input, drives-*)   1351 mouse, Amiga mouse, joystick, paddles, 1541, DF0:, 810 …
        │  PortDevice (electrical lines) / MediaSlot
Machine layer (machine-*)                control port 1/2, gameport 0/1, IEC, SIO, user port, cartridge
```

### Ports

```rust
pub enum PortKind {
    CbmControl,      // C64/C128/VIC-20/Plus4*: 9-pin, digital + POTX/POTY analog (*Plus/4 uses mini-DIN)
    AmigaGameport,   // 9-pin, digital + quadrature mouse + POT lines
    AtariJoy,        // 9-pin, digital + paddles via POKEY POT
    CpcJoy,          // 9-pin, two joysticks via daisy-chain, AMX mouse
    CbmUserPort, Iec, Sio, Cartridge, Datasette, AmigaFloppy, CentronicsPrinter,
}

pub trait PortDevice: Send {
    fn kind(&self) -> PortKind;
    fn read_lines(&self, now: Cycle) -> PortLines;      // what the device drives onto the pins
    fn write_lines(&mut self, lines: PortLines, now: Cycle); // what the machine drives
    fn input(&mut self, ev: &InputEvent);                // host-neutral events from the host layer
    fn inputs(&self) -> u8 { 1 }                         // input sources: a four-player adapter has two joysticks
    fn input_at(&mut self, n: u8, ev: &InputEvent) { … } // input for source n (0 is `input`)
    fn save_state(&self) -> Vec<u8>;
    fn load_state(&mut self, s: &[u8]) -> Result<(), StateError>;
}
```

- Devices work at **pin/line level** with cycle timestamps, so analog/timing devices are accurate: 1351 proportional mouse via SID POT sampling, Amiga quadrature counting into JOYxDAT, paddles via POKEY/SID pot timers, light pens latching VIC/ANTIC registers.
- A port accepts only devices with a matching `PortKind`; `connect` returns `PortError::Incompatible` otherwise.
- **Four-player adapters** (added 2026-11-12): `devices_input::FourPlayer` is a `CbmUserPort` device with two joysticks of its own (`inputs() == 2`); the machine lists them as further ports ("joystick 3", "joystick 4") while the adapter is plugged in and passes their events on with `input_at`. Kinds: `cga` (Classical Games / Protovision, PB7 selects), `hit` (Digital Excess / Hitmen), `kingsoft`, `starbyte` — the last three use PA2 and SP2 and report `user_port::CNT_BRIDGE` (CNT1 wired to CNT2: CIA1's serial clock shifts SP2 into CIA2). Options: C64 `userport=cga|hit|kingsoft|starbyte` (all four), C128 the same (only adapters fit its user port so far), VIC-20 `userport=cga` (VIA1 port B; the others need a CIA). The Amiga's adapter hangs on the parallel port and is part of the machine (`parallel=4player`: joystick 3 on data bits 0–3 and SEL, joystick 4 on bits 4–7 and BUSY). The NES Four Score and the SNES Multiplayer 5 are the machines' `fourscore`/`multitap` options.
- Default devices per machine come from config (e.g. C64: joystick in port 2; Amiga: mouse in port 0, joystick in port 1).

### Input events and host mapping

```rust
pub enum InputEvent {
    Digital { dirs: Dirs, buttons: u8 },     // joystick
    Analog  { axis: u8, value: u16 },        // paddles / pots
    MouseRel { dx: i16, dy: i16, buttons: u8 },
    LightPen { x: u16, y: u16, trigger: bool },
    Key { machine_key: MachineKey, down: bool }, // keyboard matrix position, not host keycode
    Control { id: ControlId, value: u8 },        // console panel (InputTarget::Panel): button 0/1, switch position
}
```

- `mimic-input` translates host input (gamepads via `gilrs`, keyboard-as-joystick, captured mouse) into `InputEvent`s using **mapping profiles** (TOML, per machine + per game override). Host keycodes → `MachineKey` via per-machine keymaps (positional and symbolic modes). **Shortest key times** (2026-11-20, on the user's report that typed characters got lost on the KC85 and the Atari 800, "HALLO" came out as "HALO"): the frontends hand the host's events over once a frame, stamped "now", so a key let go and pressed again within a frame was never seen released, and the machines' own keyboard routines want a key up for a while before they count it again (measured on the Atari 800XL: two to three fields, the OS's KEYDEL; a press shorter than half a field is not seen at all). The frontend tells the mapper the frame's length in cycles after every frame (`Mapper::set_frame`); from then on a keyboard key stays down for at least 1.5 frames and up for at least 4 frames before the same key goes down again. An event that comes sooner gets a later time stamp (`TimedInput::at`), and the keyboard events behind it are not let past it. Times more than 11 frames ahead are not kept to (a loaded state set the clock back; a key hammered faster than eight times a second). Keys of the keyboard joystick and of keypads are not held back. Tests: `mimic-input` `a_key_stays_down_and_up_long_enough_for_the_machine`, `atari_boot` and `kc85_boot` `a_doubled_letter_typed_fast_counts_twice` (real ROMs).
- Events go through a **timestamped input queue** applied at defined cycle positions (start of frame by default). This keeps emulation deterministic and enables input **record/replay** files used for regression tests.
- Hot-plugging a host gamepad never touches machine state; only the mapping changes.

### Drives and media

```rust
pub trait MediaSlot {
    fn insert(&mut self, media: Media) -> Result<(), MediaError>;
    fn eject(&mut self) -> Option<Media>;
    fn write_protect(&mut self, on: bool);
    fn flush(&mut self) -> Result<(), MediaError>;      // write back through the backend
}

pub trait MediaBackend: Send {                       // where bytes live
    fn len(&self) -> u64;
    fn read(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), MediaError>;
    fn write(&mut self, offset: u64, data: &[u8]) -> Result<(), MediaError>;
    fn commit(&mut self) -> Result<(), MediaError>;   // e.g. apply copy-on-write overlay to the original
}
```

- **Backends:** image file; **copy-on-write overlay** (default — original image never modified until the user commits); **host directory** (a folder appears as a drive); **real hardware** behind a cargo feature (OpenCBM/ZoomFloppy for real 1541s, Greaseweazle-style flux readers for importing). Real hardware support is optional and must never be required to build.
- **Two drive modes per Commodore drive slot:** *true drive emulation* (1541 CPU + GCR, cycle-exact, needed for fastloaders/copy protection) and *virtual drive* (IEC protocol-level device serving files from a backend; fast, compatible with KERNAL load/save only). The mode is a slot setting.
- **SD2IEC** (C64, since 2026-11-10; `drives_cbm::sd2iec`): a further IEC device, `--option sd2iec=on` (device `sd2iec_device`, 4–30, default 9) or `drive8=sd2iec` in place of drive 8. Its card is the folder `/SD2IEC` of the machine's `FileHost` (`HostServices`, journaled; seen through `mimic_core::host::SubFileHost`), on the host the folder of `--sd2iec-dir` (default `~/.mimic/sd2iec`, `%USERPROFILE%` on Windows; a mount named `SD2IEC`, so the UCI sees it as `/SD2IEC` too). Same line protocol as the virtual drive (`virtual_drive::IecProtocol` behind the `IecDos` trait), own DOS: CMD-style directories, D64/D71/D81 mounted by `CD`, x00 files, host names of either case shown as plain (unshifted) letters, `XE` storage modes, direct access in a mounted image (`#`/`##n`, `U1`/`U2`, `B-R`/`B-W`/`B-P`/`B-A`/`B-F`), REL files in the folder with `P`, swap lists (`XS`, `AUTOSWAP.LST`, generated `AUTOSWAP.GEN`; buttons = C64 panel controls 3/4 "SD2IEC NEXT"/"SD2IEC PREV", both = HOME, or media slot controls `next`/`prev`/`home`), `XI`, `XD`, `XR` and an `M-R` table with the DOS version strings (1541/1571/1581 by the mounted image); no fast loaders, no `D` commands, no REL inside images. Savestate chunk `SD2I` v2 (v1 loads). Its media slot (`sd2iec`) mounts an inserted disk image. On the bus the SD2IEC gets the other devices' lines without its own (it would otherwise see its stale DATA as the listener's acknowledge).
- Amiga floppies are MFM track-based; ADF is converted on insert, written back on flush. Atari SIO and CPC FDC drives follow the same `MediaSlot` contract.
- Multi-disk sets: a slot can hold a disk list (swap with hotkey / debugger command).
- **Battery RAM** (`MediaKind::BatteryRam`, since 2026-11-09; SNES): a cartridge's battery-backed SRAM is its own slot, filled with a `.srm` file beside the cartridge image by `media_backends::image::attach_battery_ram` (a plain file backend, no overlay, created empty and sized by the machine; nothing happens for a machine without such a slot or a cartridge without a battery). The machine writes the SRAM through it at the end of every frame the game changed it and keeps it through power cycles. Frontends call the helper after every cartridge insertion (desktop: `--cart`, drop, side panel; headless: `--cart`).

- **Cartridge flash** (EasyFlash; `--cart-write` since 2026-12-10, on the user's report that a program's settings saved in the cartridge were gone at the next start): the cartridge image sits behind a `CowOverlay` like every image. `CartSlot::flush` writes the cartridge's `written_image` into the backend and commits it (until 2026-12-10 it only wrote into the overlay, so the desktop's save button reported a save that never reached the file); `MediaSlot::dirty` is true while the flash holds something not flushed, told by `ExpansionCart::written_changes` (a count of the flash chips' program and erase operations, not part of the savestate, as the flash contents are not). The frontends' `--cart-write` (profile: `media.cart_write`) runs `media_backends::image::CartAutosave`: `frame()` after every frame flushes the cartridge slot once it has been dirty for 25 frames, `finish()` at the end of the run or when the window closes. It goes through `dirty`/`flush` only, so it works for any machine's cartridge slot that reports `dirty`. Only the banks the CRT file has as chips are written back (the file keeps its size). Tests: `devices-cartridge` `flash_writes_make_the_slot_dirty_and_flush_puts_them_into_the_file`, `cartridges` `easyflash_autosave_puts_flash_writes_into_the_file` (real ROMs).

## Ultimate 64 Elite II: the board's media, network and lamps

The machine `ultimate64` (`machine-c64::u64board`) adds three things at this level:

- **Block media**: media slots "sd card" and "usb 1" … "usb 3" (`MediaKind::Disk`, any backend whose length is a multiple of 512 bytes). The board's blocks see them as `chips_ultimate::Storage` (sectors, a generation counter for media changes, write protect). The frontends' `--sd`/`--usb` open an image (`CowOverlay` over the file) or a folder as a FAT32 volume (`media_backends::fat_dir::FatDirBackend`: built at open, file data read lazily, the guest's changes written back on `commit`; deletions go to `.mimic-trash`, files changed on the host are never overwritten). The machine flushes a written medium after 100 quiet frames. Contents are not in the savestate.
- **Ethernet**: `chips_ultimate::EtherLink` is the cable (whole frames both ways); the machine's end is `devices_net::vrouter::Router`, user-mode NAT onto `NetBackend` (so it is journalled like every host call). `options["net"] = "off"` leaves the socket empty.
- **Lamps**: `Machine::lights()` returns named groups of colours for panels (the board's LED strip); the desktop's console panel draws them under the controls.

The board's own files (flash image, the flash chip's registers, the WiFi module's version) live in `/Board` of the frontend's file area and are read and written through `FileHost`.
