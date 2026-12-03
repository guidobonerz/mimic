# Phase 43: Saba Videoplay / Fairchild Channel F

Part of the project's instructions for Claude Code; the core is `CLAUDE.md` at the repository root, the index of these files is its section "Further documentation".

| # | Phase | Est. | Gate |
| --- | --- | --- | --- |
| 43 | Saba Videoplay and the Fairchild Channel F family (`machine-channelf`, added and begun 2026-12-03 on the user's request): new `cpu-f8` (Fairchild F8: 3850 with scratchpad and ISAR, the address registers of the memory chips, short and long cycles), the video RAM of 128 × 64 two-bit cells behind I/O ports with a palette per row, three tones with their decay, two hand controllers with eight switches, four console buttons, Videocarts (`devices-cartridge::channelf`: ROM, the 2102 RAM of Maze and Hangman, Schach's RAM and lamp, the multi-cartridge); Saba Videoplay (default), Videoplay 2, Channel F and Channel F System II as models; BIOS user-supplied, an own stub BIOS without it | 3 wk | the real BIOS shows its game prompt on all four models; user-supplied cartridges run and can be played with sound; F8 instruction tests green |

## Status

2026-12-03: added and **begun** on the user's request ("add saba videoplay emulator"). User choices (asked): build with an own stub BIOS first, the real BIOS goes into `~/.mimic/roms/videoplay/` later (no Channel F ROM is in the ROM folder yet); the whole Channel F family as models of one machine; the full cartridge scope (plain ROM, the RAM cartridges, Schach, the multi-cartridge). Own choices, not asked: the machine's id `channelf` with `videoplay` as the default model; the phase number and the gate; no test programs fetched (no F8 test ROM is known; the homebrew found carries no clear licence).

Built the same day:

- **`cpu-f8`** (new crate): the 3850 with A, W, ISAR and the scratchpad, and PC0, PC1, DC0, DC1 (on real hardware kept in the memory chips). [`F8::step`] runs an instruction and reports every cycle, short (4 clocks) or long (6), to the machine's `F8Bus` before its access. Every instruction with its flags and cycles after the data sheet's table, the decimal add, ISAR's counting operands, interrupts (vector from the bus, the privileged instructions, ICB), reset. The opcodes without an instruction do nothing in one short cycle. Disassembler with the Guide's mnemonics. 16 unit tests (every opcode's length, flags, every two-digit decimal sum, branches, ISAR, the address registers, ports, interrupts, savestate, disassembly).
- **`devices-cartridge::channelf`**: ROM from `$0800` (up to 8 KB); every plain image gets the 2102 RAM on ports `$20`/`$21` and `$24`/`$25`, 2 KB of RAM at `$2800` and Schach's lamp (an image has no header that would tell which it needs); an image of 256 KB is the multi-cartridge (latch at `$3000`, 8 KB banks, the half-bank bit). 3 unit tests.
- **`machine-channelf`** (`--machine channelf`, models `videoplay`, `videoplay2`, `channelf`, `channelf2`): memory map, the four ports with the F8's inverted wired-AND reads, the video RAM and its write strobe, the picture (columns 4–105, rows 4–61; a row on 5 scan lines on PAL, 4 on NTSC; palette per row from columns 125/126), sound, the hand controllers as digital controller events on ports 0 (right) and 1 (left), the console buttons as machine keys and panel controls, RESET, the lamp as `lights()`, five memory spaces (`cpu`, `scratchpad`, `vram`, `rom`, `cartram`), savestates. The stub BIOS (`roms=stub`) starts `$55` cartridges and otherwise draws a demo and reads the inputs; a test cartridge built in code. 10 unit tests.
- Frontends: registered in `mimic-machines`; ROM folder `channelf` (`videoplay`, `saba`, `fairchild`) with the roles `sl90025`, `sl31253`, `sl31254`; `.chf` (and `.bin`) is a cartridge for the desktop's file dialog; the input mapper's defaults (cursor keys as the stick, Space pushes, 1–4 the console buttons, Q/E twist, W pulls, S pushes).
- `tests/tests/channelf_boot.rs` (ignored: needs the BIOS): the BIOS's prompt on all four models, and every cartridge of `EMU_CHANNELF_CARTS`.

2026-12-03, later: **the real BIOS** — the user put `sl31253.rom`, `sl31254.rom` and `sl90025.rom` into `applications/mimic/roms/saba`; copied into `~/.mimic/roms/videoplay/`. `channelf_boot` (3 tests): all four models show the prompt "G?" (a blue G, a red question mark on light grey); on the Videoplay button 1 chooses the first built-in game (the playfield with "S?"), button 4 starts it (the hockey field, the players, the ball moving, the score rows in black and white). Nothing had to be changed in the processor or the machine for it.

2026-12-03, later still: **the user's first cartridge image**, the demo `trsi.bin` ("TRSI Channel T", 45,545 bytes; <https://github.com/trsi-group/channel_t>), "does not work". Built for it in `devices-cartridge::channelf`:

- **Flat images** longer than 8 KB (up to `$FFFF`, the 2 KB of RAM at `$2800` over the image, which is `$FF` there; no 2102, no lamp).
- **The Saba Module's timer** (ports `$08`–`$0B`). The demo is written for BensonRSI's Saba Module, an RP2040 cartridge whose timer looks like a 3853's but counts 806 µs of real time per count and repeats with the same period; the demo's value `$0E` (10 counts) gives an interrupt every 8.06 ms, in which its music player counts the notes. A first attempt took the ports for a real 3853 (10 counts of 31 clocks: an interrupt every 155 µs); the user heard the music far too fast and saw the demo too slow.
- **The 3853's timer and interrupt** (ports `$0C`–`$0F`), with the counts of Fairchild's table. No program at hand uses it.

- **The Saba Module's bank latch** (port `$0C`, on the user's request the same day): four windows of 4 KB from `$C000`, up to sixteen extension ROMs behind the flat 62 KB (images up to 126 KB), after the module's `RomMapper.md`. In images longer than 8 KB the port is the latch and the 3853's ports are not there. No program at hand uses it: tested with built images only.

Both are clocked from the machine's `clock`, their request is the F8's `irq`. The demo runs through its parts to the end picture ("SABA VIDEOPLAY 50 YEARS", by frame 9000) with sound, an interrupt every 16,120 clocks; checked by snapshots and the measured interval, not against the demo's video or real hardware. 6 unit tests in `devices-cartridge::channelf`.

Timing facts taken: PAL 2.000 MHz, 128 clocks a line, 312 lines; NTSC 1.7897725 MHz, 112 clocks a line, 264 lines.

## Open

- **The gate:** cartridges of the user (none at hand; `EMU_CHANNELF_CARTS`); the BIOS part is met. The built-in games are not played by hand yet (controllers, sound by ear).
- Which first BIOS ROM each model had is not verified (SL31253 in the first Channel F, SL90025 in the others, by assumption): the machine takes either.
- PAL frame length: 312 lines here (as MAME); another description of the circuit gives 320 (64 rows × 5). To settle with the user's hardware or a schematic.
- The video RAM's write: stored at once when port 0 is written with bit 5 set. The real machine needs the strobe held for a while (programs without their delay loop lose cells on hardware, here they do not).
- The palette is read when a scan line begins; on hardware at the end of the line before (a row's first scan line may show the row above's palette).
- Sound: which counter gives the taps on PAL is not verified (line rate / 16 here: 977 Hz); the System II's and Videoplay 2's changed sound circuit (tones made by toggling the bits fast) is not modelled apart from what the envelope does; no speaker/TV filter.
- The 3851s' timers and interrupts (ports `$06`/`$07`, `$22`/`$23` …) are not built; the 3853's are, but not its external interrupt input, and its phase against the instruction that loads it follows no measurement. Whether Schach's board uses its 3853's timer is not looked at.
- The Saba Module: its clearing of the RAM on a reset is not built; its timer is a model of the firmware's rules (the firmware polls its ports, here a write acts at once). The bank latch follows the module's description; its firmware of 2026-12 takes the extensions from offset `$10000` of the image instead of `$F800`, has room for eight and gives a window back from `$800` too far up: to settle when a program uses the latch. "TRSI Channel T" is not compared with its video (<https://trsi.org/productions/channel-t/>) or real hardware: the user judges speed and music.
- XDC on real hardware does not reach the 3851s (they have no DC1); here there is one DC0 for all.
- The undefined opcodes and unmapped memory (`$FF`) follow no measurement.
- Power-on leaves RAM, scratchpad and latches at 0 (not defined on hardware).
- Debugger: no graphics view of the video RAM (`gfx_views`), no overlays; the ports are not a memory space (no watchpoints on them).
- Not tried by hand: the web frontend (the desktop runs the demo, as the user reported on 2026-12-03). README gallery picture since 2026-12-03 (`docs/screenshots/videoplay.png`: the end picture of "TRSI Channel T", frame 9500 on the Videoplay, the 102 × 290 picture scaled to 648 × 486).
- The user guide's PDFs are not rebuilt.
