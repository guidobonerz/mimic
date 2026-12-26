MIMIC:Imitates Machines, Inspects Code

A cycle-accurate multi-machine emulator in Rust. Every machine gets the same remote debugger and a live preview stream (see `CLAUDE.md` and `docs/claude/` for architecture and commands, `docs/` for usage).

The user guide — how to use the emulator plus the complete reference of every option, the start profiles and the web front end — is `docs/mimic-user-guide-en.pdf` (English) and `docs/mimic-user-guide-de.pdf` (German); both ship with every release package and the web bundle. Regenerate them with `python tools/user_guide.py` (needs `reportlab`; the text is in `tools/guide_en.py` and `tools/guide_de.py`).

## Screenshots

Power-on screens and desktops from the emulator itself (`mimic-headless --snapshot`, the TV machines with their pixel aspect; the Archimedes desktop from the `archimedes` test after `*DESKTOP`, the punched card from the `keypunch` test, the BBC Micro's teletext test page and the Master's `*TIME` from the `bbc_boot` tests, the MEGA65's Open ROMs with `--crt lite`, the Ultimate 64's menu through the debug server from a flash the user's update file wrote); the consoles without a start screen show a game. ROMs and software are not part of this repository.

### Home computers

<table>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/c64-basic.png" alt="Commodore 64: BASIC V2"><br><b>Commodore 64</b><br>BASIC V2</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/c128-vic.png" alt="Commodore 128: BASIC 7.0, 40 columns"><br><b>Commodore 128</b><br>BASIC 7.0, 40 columns</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/vic20.png" alt="VIC-20: BASIC V2"><br><b>VIC-20</b><br>BASIC V2</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/pet-2001.png" alt="PET 2001: BASIC 1.0"><br><b>PET 2001</b><br>BASIC 1.0</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/pet-8032.png" alt="PET 8032: BASIC 4.0, 80 columns"><br><b>PET 8032</b><br>BASIC 4.0, 80 columns</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/c16.png" alt="Commodore 16: BASIC 3.5"><br><b>Commodore 16</b><br>BASIC 3.5</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/plus4.png" alt="Plus/4: BASIC 3.5"><br><b>Plus/4</b><br>BASIC 3.5</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/amiga-workbench.png" alt="Amiga 500: Workbench 1.3"><br><b>Amiga 500</b><br>Workbench 1.3</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/amiga-1200.png" alt="Amiga 1200: Workbench 3.1"><br><b>Amiga 1200</b><br>Workbench 3.1</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/mac-finder.png" alt="Macintosh Plus: System 6.0.8 Finder"><br><b>Macintosh Plus</b><br>System 6.0.8 Finder</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/archimedes-desktop.png" alt="Archimedes A310: RISC OS 3.11 Desktop"><br><b>Archimedes A310</b><br>RISC OS 3.11 Desktop</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/atari-800xl.png" alt="Atari 800XL: Atari BASIC"><br><b>Atari 800XL</b><br>Atari BASIC</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/cpc-6128.png" alt="Amstrad CPC 6128: BASIC 1.1"><br><b>Amstrad CPC 6128</b><br>BASIC 1.1</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/apple2.png" alt="Apple IIe: Power-on"><br><b>Apple IIe</b><br>Power-on</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/spectrum-128.png" alt="ZX Spectrum 128K: Start menu"><br><b>ZX Spectrum 128K</b><br>Start menu</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/spectrum-48.png" alt="ZX Spectrum 48K: Power-on"><br><b>ZX Spectrum 48K</b><br>Power-on</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/zx81.png" alt="ZX81: BASIC prompt"><br><b>ZX81</b><br>BASIC prompt</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/imsai-8080.png" alt="IMSAI 8080: Front panel, clickable"><br><b>IMSAI 8080</b><br>Front panel, clickable</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/keypunch.png" alt="IBM 029 Card Punch: a FORTRAN deck's END card"><br><b>IBM 029 Card Punch</b><br>A FORTRAN deck's END card</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/logophor16.png" alt="Logophor 16: Panorama desktop"><br><b>Logophor 16</b><br>Panorama desktop</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/trs80.png" alt="TRS-80 Model I: Level II BASIC power-on"><br><b>TRS-80 Model I</b><br>Level II BASIC power-on</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/ti99.png" alt="TI-99/4A: Title screen"><br><b>TI-99/4A</b><br>Title screen</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/bbc.png" alt="BBC Micro Model B: Mode 7 teletext test page"><br><b>BBC Micro Model B</b><br>Mode 7 teletext test page</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/bbc-master.png" alt="BBC Master 128: MOS 3.20, *TIME from the clock"><br><b>BBC Master 128</b><br>MOS 3.20, <code>*TIME</code> from the clock</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/mega65.png" alt="MEGA65: Open ROMs start screen"><br><b>MEGA65</b><br>Open ROMs start screen</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/msx.png" alt="MSX: MSX BASIC 1.0"><br><b>MSX</b><br>MSX BASIC 1.0</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/msx2.png" alt="MSX2: SCREEN 8, 256 colours"><br><b>MSX2</b><br>SCREEN 8, 256 colours</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/max80.png" alt="Lobo MAX-80: LDOS 5.1.3"><br><b>Lobo MAX-80</b><br>LDOS 5.1.3</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/kc85-basic.png" alt="Robotron KC85/4: HC-BASIC, the foreground and background colours"><br><b>Robotron KC85/4</b><br>HC-BASIC, the foreground and background colours</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/ql.png" alt="Sinclair QL: a SuperBASIC program"><br><b>Sinclair QL</b><br>SuperBASIC</td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/ultimate64-menu.png" alt="Ultimate 64 Elite II: the menu of the board's own firmware, with SD card and network"><br><b>Ultimate 64 Elite II</b><br>the real firmware's menu (3.15a)</td>
</tr>
</table>

### Game consoles

<table>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/colecovision.png" alt="ColecoVision: BIOS title"><br><b>ColecoVision</b><br>BIOS title</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/nes.png" alt="NES: Track &amp; Field II"><br><b>NES</b><br><i>Track &amp; Field II</i></td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/snes.png" alt="SNES: Sonic the Hedgehog 4"><br><b>SNES</b><br><i>Sonic the Hedgehog 4</i></td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/atari-2600.png" alt="Atari 2600: Pitfall II"><br><b>Atari 2600</b><br><i>Pitfall II</i></td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/vectrex.png" alt="Vectrex: Power-on"><br><b>Vectrex</b><br>Power-on</td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/sms-sonic.png" alt="Sega Master System: Sonic the Hedgehog"><br><b>Sega Master System</b><br><i>Sonic the Hedgehog</i></td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/gg-asterix.png" alt="Sega Game Gear: Asterix and the Great Rescue"><br><b>Sega Game Gear</b><br><i>Asterix and the Great Rescue</i></td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/md-flashback.png" alt="Sega Mega Drive: Flashback"><br><b>Sega Mega Drive</b><br><i>Flashback</i></td>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/gameboy.png" alt="Nintendo Game Boy: dmg-acid2"><br><b>Nintendo Game Boy</b><br>The test picture <i>dmg-acid2</i></td>
</tr>
<tr>
<td align="center" valign="top" width="33%"><img src="docs/screenshots/videoplay.png" alt="Saba Videoplay: the demo TRSI Channel T"><br><b>Saba Videoplay</b><br>The demo <i>TRSI Channel T</i></td>
</tr>
</table>

## Test overview

Where the project stands against test suites and checks, as of 2026-11-13. 🟢 everything passes (or every remaining case is a known reference problem), 🟡 most passes with open cases, 🔴 not verified or largely failing, ⚪ not started. Details and trends: `docs/claude/testing.md`, `docs/test-results-c64.md` and the phase files in `docs/claude/phases/`.

### CPUs

| CPU | Test suite | Result | State | Open |
| --- | --- | --- | --- | --- |
| 6502 / 6510 / 8502 (NMOS) | Tom Harte `6502`, Klaus Dormann, Lorenz 2.15, VICE `CPU/` | 2 560 000/2 560 000, passed, 264/264, 115/115 | 🟢 | – |
| Ricoh 2A03 (NES) | Tom Harte `nes6502`, blargg instr tests | all green | 🟢 | – |
| CMOS 65C02 (Apple IIe enhanced) | Tom Harte `synertek65c02` | 256 000/256 000 | 🟢 | no Rockwell/WDC bit instructions, WAI/STP |
| 7501/8501 (TED) | VICE Plus/4 list, xplus4 traces | 12/12 | 🟢 | – |
| Z80 | Tom Harte, ZEXDOC/ZEXALL, Fuse test (Spectrum), VICE C128 Z80 timing | green; C128 Z80 timing 1865/1871 | 🟡 | ZEXALL of the C128 list never run (hours) |
| Intel 8080A | TST8080, 8080PRE, CPUTEST, 8080EXM | all pass with the published T-state totals | 🟢 | – |
| 68000 | Tom Harte (all but three contradictory cases), WinUAE comparison | green; WinUAE 260/504 | 🟡 | WinUAE comparison rows |
| 68020 / 68EC020 | own random tests | 98.1 % (seed 1) | 🟡 | CMP2/CHK2 N/V, disk seed 2 |
| 65C816 (SNES 5A22) | Tom Harte | 5 080 400/5 080 400 | 🟢 | – |
| SPC700 | Tom Harte | 256 000/256 000 | 🟢 | – |
| 6809 (Vectrex) | own per-instruction tests (no external suite) | green | 🟡 | no external suite |
| TMS9900 (TI-99/4A) | own per-instruction tests (results, status bits, datasheet clock cycles), TI BASIC with the real ROMs | 19/19, TI BASIC runs | 🟡 | no external suite; DIV time fixed at 108 cycles |
| RISC-V RV32IM + Zicsr (Ultimate 64 Elite II board) | own per-instruction tests (every instruction group, CSRs, traps, the interrupt line); the board's real firmware (FreeRTOS) boots and runs | 27/27, firmware 3.15a and 1.2.1 run | 🟡 | no external suite run (riscv-tests need a toolchain) |
| ARM2 (Archimedes) | own tests, RISC OS boot | green | 🟡 | no external suite |
| Ada (Logophor 16) | own tests | green | 🟢 | – |

### Machines

| Machine | Test suite / check | Result | State | Open |
| --- | --- | --- | --- | --- |
| C64 | VICE `c64-testlist.in`, Lorenz | 1174/1240 projected (94.7 %), Lorenz 264/264 | 🟡 | `VICII/` 230/273 (`videomode` 27), `SID/` 155/169, `drive/` 45/51, `C64/` 68/70; REU, GEO-RAM not emulated |
| Ultimate 64 Elite II, Commodore 64 Ultimate | the user's firmware on the emulated board: update file → updater → flash → boot → menu (ignored tests with `MIMIC_U64_UPDATE`/`MIMIC_U64_FLASH`), 91 machine tests | update 3.15a (Elite II) and 1.2.1 (C64U) flash and boot; menu, SD/USB, "Mount Disk", "Run Disk", "Run Update", SID playing (40/40 Assembly 64 tunes ran), network checked on the Elite II | 🟡 | C64U beyond boot/update/menu unchecked; other cartridge types, 1571/1581, turbo, overlay menu not built; the FPGA image of an update is not executed |
| C128 | VICE `c128-testlist.in` (without 135 ZEXALL parts) | 1976/2015 (98.1 %); `mmu/` 30/30, `c64modemmu` 51/51, `z80/` 1871/1871, `2mhzVIC` 4/4, `vic-mmu`, `burstmode` | 🟡 | `d030tester` 0/33 deferred (VICE's PAL hue shift), `drive/scanner` 1571 (3), `vdcdump` (right result, but ~5 % past the cycle limit), `ifnram`, `c128modezp0001` (test bug: `ldx $d7ff`); ZEXALL never run |
| VIC-20 | VICE `vic20-testlist.in` | 72/72 | 🟢 | screenshot entries not compared |
| C16 / Plus/4 | VICE `plus4-testlist.in`, xplus4 traces and pictures | 12/12; FLI, palette, fetch pipeline pixel-equal | 🟡 | TED split (window writes), `flicnt` |
| PET | VICE `pet-testlist.in` | 13/16 | 🟡 | `crtc3`, `crtc13` (references marked FIXME), `crtc10` (8296 behaviour) |
| Atari 400/800/XL/XE | Acid800; BASIC debugger gate (`basic_debug`) | 57/57 (800XL, 130XE), 56/57 (800, correct), 56/56 (400) | 🟢 | – |
| Atari 2600 | own TIA/RIOT tests, 24 games, Pitfall II | green | 🟡 | Supercharger, SECAM |
| Amstrad CPC | Arnold acid tests (CRTC type 1); BASIC debugger gate (`basic_debug`) | 90/98 | 🟡 | PPI mode 1, VSYNC port read, `crtctest` R8 count (several fail on real CPCs too); CRTC 0 18/22, 2 18/23 |
| Amiga 500/1000/2000 (OCS) | WinUAE comparison, bus tests on a real A500 | 260/504; bus timing within 1.8 % | 🟡 | WinUAE rows, bus test 5 latency |
| Amiga 500+ (ECS) | Kickstart 2.0/3.1 boot | insert-disk screen | 🟡 | programmable beam registers |
| Amiga 1200 (AGA) | Kickstart 3.1 (40.068) and Workbench 3.1 boot from floppy, from an IDE hard disk and from a PCMCIA card (`amiga_boot`, 6 tests), bus tests on a real A1200 | Workbench desktop after 2100 frames (floppy), 400 (IDE, partition and RDB images; PCMCIA card CC0:); a blank PCMCIA SRAM card becomes fast RAM; bus timing within 4 %; AGA picture probes (`tools/amiga_agaprobe.py`) match photographs of the real A1200: scroll limit, BSCAN2/SSCAN2, BYPASS, when sprites show with wide fetches | 🟡 | the garbage of DDFSTRT ≡ $C mod 16 with high-resolution FMODE 3 (planes 1 and 3 lose their data on the real A1200) not built; no real HDF or PCMCIA card image tried |
| ZX81 | boot, PRINT, .P files; BASIC debugger gate (`basic_debug`) | works | 🟡 | no test suite |
| ZX Spectrum 48K/128K/+2 | Fuse test; BASIC debugger gate (`basic_debug`) | all pass | 🟢 | border timing beyond the Fuse test, SAVE to tape |
| ColecoVision | cartridge collection | 231/235 show a picture | 🟡 | TMS9918A reference pictures, VRAM timing |
| MSX (MSX1, MSX2) | MSX BASIC 1.0 and 2.0, Disk BASIC and C-BIOS 0.29a (`msx_boot`, 12 tests), own stub BIOS and V9938 tests; BASIC debugger gate (`basic_debug`) | BASIC computes, CSAVE/CLOAD through a CAS image, SAVE/LOAD on a disk, MSX-DOS 1.03 boots, a test cartridge calling the BIOS; one cartridge game (Championship Lode Runner), one cassette game (Afteroids) and one disk game (Colony) start; MSX2: MSX BASIC 2.0 starts, C-BIOS boots, one MSX2 disk game (Dokkin Minako Sensei!) runs, SCREEN 8 draws its 256 colours | 🟡 | more cartridges (Konami, SCC, battery RAM unchecked), more MSX2 software, the V9938 commands' speeds |
| Robotron KC85/2, /3, /4, /5 | CAOS 2.2, 3.1, 4.2, 4.4 and HC-BASIC, D004 ROM 2.0 (`kc85_boot`, 4 tests), own stub ROM and D004 test program; BASIC debugger gate on HC-BASIC (`basic_debug`) | all four boot to the CAOS menu; a typed BASIC program runs; LOAD reads a program from a cassette image and starts it; `JUMP FC` boots the D004 from a disc (KC85/3, /4, /5) | 🟡 | saving to tape, D004 with real system discs, real software, picture against hardware |
| NES | nes-test-roms (blargg, nestest …) | 116/119 | 🟡 | `6-MMC3_alt`, `blargg_apu_2005` 10 and 11 |
| SNES | Harte CPU sets, snes-tests (gilyon), PeterLemon's ROMs | snes-tests 3/3, PeterLemon 67/78, games run with sound, DSP-1 commands correct | 🟡 | mid-line register changes, input-driven PeterLemon pictures, coprocessors beyond the NEC DSPs |
| Vectrex | executive, Mine Storm, Scramble | play | 🟡 | Mine Storm's loop rate not compared with the real game |
| Apple II / II+ / IIe | real ROMs, Zork I, test disks; BASIC debugger gate on Applesoft (`basic_debug`) | all four boot; Applesoft programs are listed, stepped and inspected | 🟡 | DOS 3.3/ProDOS, Mockingboard software, WOZ protections; Integer BASIC (the ROM dump at hand is defective) |
| Macintosh 128K–SE | real ROMs, test disk, System 6/7 | boot | 🟡 | 1.44 MB (SWIM), ADB handshake details |
| Archimedes A310/A440 | RISC OS boot, ADFS; BASIC debugger gate on BBC BASIC V (`basic_debug`) | boots, reads discs | 🟡 | timing simplified, no podules/hard disc |
| IMSAI 8080 | CP/M 2.2 from FIF floppy, card reader | boots | 🟡 | FIF interrupt jumper, 88-SIO status bits |
| IBM 029 keypunch | own tests, IMSAI reads decks | green | 🟢 | – |
| Logophor 16 | own tests, Foundry ROM golden images | steps 1–11 accepted | 🟢 | Steampunk machine |
| TRS-80 Model I / III | Level II and Model III ROMs (`trs80_boot`, 7 tests) | both boot to BASIC and compute; Model I block graphics, CSAVE/CLOAD; both boot and write a test disk (FD1771 SD, FD1793 DD with WAIT/NMI) | 🟡 | a real DOS disk, Model III cassette |
| Lobo MAX-80 | Lobo's boot ROM with the lobo_max80 diagnostic disk, LDOS 5.1.3 and Lobo's CP/M 2.2 (`max80_boot`, 6 tests) | the diagnostic's RAM, banking, video timing, clock and memory timing items pass; LDOS and CP/M boot from 5.25-inch and 8-inch disks, run commands, PIP writes the disk | 🟢 | serial ports, SASI disk not built; the printer checked by a unit test only |
| Sinclair QL | the user's QDOS JS, JM and Minerva 1.98 ROMs (`ql_boot`, 8 tests) | all three boot to SuperBASIC and FORMAT, SAVE, LOAD on a Microdrive; 18 of 19 game cartridges start under JS, 17 under Minerva; BEEP, joysticks | 🟢 | serial ports, network, cartridge port not built |
| TI-99/4A | real ROMs (`ti99_boot`, 5 tests); BASIC debugger gate on TI BASIC (`basic_debug`) | title screen, menu, TI BASIC computes; Parsec from its C/G dumps; SAVE/OLD on cassette (WAV) and on disk (TI disk controller); Parsec talks through the Speech Synthesizer | 🟡 | speech excitation by ear against hardware, GROM/VDP access timing, inverted (379) banking |
| Game Boy (DMG, Pocket) | blargg's `cpu_instrs`, `instr_timing`, `mem_timing`, `halt_bug`, `dmg_sound`, `oam_bug`; dmg-acid2; the mooneye suite (`gameboy_tests`) | 11/11, 8/8, 9/12, 3/8; dmg-acid2 identical to its reference; mooneye 94/94 on both models | 🟡 | the wave RAM while its channel plays; the object table's corruption bug; no Color |
| BBC Micro B / B+ / B+ 128 / Master 128 | real ROMs (`bbc_boot`, 19 tests); BASIC debugger gate (`basic_debug`) | all four boot to BASIC; mode 7 against its reference picture; SAVE/LOAD on tape (UEF), on DFS discs (8271, 1770) and ADFS; SHIFT+BREAK boots a disc; the Master's clock, shadow RAM and keypad | 🟡 | no commercial discs or tapes tried; Tube, Econet, ADC missing |
| MEGA65 | Open ROMs 2021-08-24 and the official ROM 920413 (`mega65_boot`, 17 tests), the hypervisor V00.17; BASIC debugger gate on BASIC 65 (`basic_debug`), own 45GS02 tests, Dormann | start screen against its reference, typing, LIST/RUN, LOAD from a true 1541; BASIC 65 with D81, graphics and printer, GO64, NTSC, attic RAM, line DMA, sample playback, layers and blending; the hypervisor's start from an SD card folder, `MOUNT`, freeze and resume; Dormann passes on the 45GS02 | 🟡 | the freezer's other slots untried; not compared with real hardware; timing approximate |
| Colour Genie, CPC Plus, Atari ST, KIM-1 | – | – | ⚪ | planned phases |

### Drives, devices and frontends

| Component | Check | Result | State | Open |
| --- | --- | --- | --- | --- |
| 1541 (true drive) | VICE `drive/` | 45/51 | 🟡 | `drive-emu-check`, P64 images missing |
| 1571 / 1581 | C128 tests `c128_1571`, `c128_1581` | green | 🟢 | – |
| 1551 (TCBM) | VICE `Plus4/tcbm`, Promised Land | green | 🟢 | – |
| SD2IEC (C64) | `c64_sd2iec` with the real KERNAL, bus-level tests | 4/4, 26 unit tests | 🟡 | fast loaders (JiffyDOS), RTC, REL inside images |
| Ultimate 64 Elite II board blocks (`chips-ultimate`) | own tests per block against the documented register behaviour and the firmware's sequences | 259/259 | 🟡 | no hardware reference; several blocks at boot level only (tape, ACIA, sampler, 1581 controller) |
| Virtual router (`devices-net`), host folder as FAT32 (`media-backends`) | own tests (DHCP, DNS, TCP/UDP relaying, forwards; build, write-back, damaged volumes) | 45/45, 34/34 | 🟡 | FTP passive data ports, UDP broadcast; firmware writes to a folder not yet checked end to end |
| TI disk controller (FD1771), TI cassette | `ti99_boot` | SAVE/OLD round trips | 🟡 | double-sided disks through the DSR untested |
| True 2031 (IEEE-488) | – | – | ⚪ | not built |
| Amiga floppy, Atari SIO, CPC disc, Disk II, Sony 400K/800K | machine boots with images | green | 🟡 | Mac 1.44 MB |
| Greaseweazle / OpenCBM backends | simulated devices; Greaseweazle on the owner's A500/A1200 discs | flux import byte-equal | 🟡 | Phase 8 gate (more measuring discs) |
| SID | VICE `SID/` | 155/169 | 🟡 | 14 open |
| CIA | VICE `CIA/`, `interrupts/` | 188/188, 39/39 | 🟢 | – |
| VIA | VICE `VIC20/via_sr` dumps, `drive/viavarious` | green | 🟢 | – |
| Joysticks, paddles, mice, keypads, light pens | unit tests at pin level | green | 🟡 | interactive VICE tests checked by hand only |
| Cartridges (C64 CRT, freezers, VIC-20, Plus/4, C128 function ROM, Atari, Coleco, NES mappers 0–4, SNES with DSP-1–4) | `cartridges` tests, VICE selftests | green | 🟡 | more NES mappers, SNES coprocessors beyond the DSPs |
| Printers (FX-80, P6+, ImageWriter) | real ROMs on several machines (`printers`, 8 tests, and the Commodore, CPC, Atari, Mac checks) | print | 🟡 | Amiga printer.device, MAX-80/Archimedes through their systems, TI-99/4A, KC85 |
| Debug server, VICE monitor adapter, preview | `mimic-debug`/`mimic-preview` tests | green | 🟢 | – |
| Desktop, headless | smoke tests | green | 🟢 | – |
| Web (WASM) | headless Chrome check | runs | 🟡 | no file host for printers |

## Status

**Completeness** estimates how much of the planned scope of a component works and is covered by tests. 100 % means the full scope is done and checked against hardware test suites. Below that, the notes name what is missing or unverified. The figures are estimates, made from the test results and open items recorded in `CLAUDE.md` and the phase files (last revised 2026-11-13); they are not measurements.

### CPUs

| CPU | Crate | Used in | Verification | Completeness |
| --- | --- | --- | --- | --- |
| MOS 6502 family: 6502, 6510, 8502, 7501/8501, 6502C (SALLY), 6507, Ricoh 2A03/2A07, CMOS 65C02 | `cpu-6502` | PET, VIC-20, C64, C128, C16/Plus/4, 1541/1571/1581, Atari 8-bit, Atari 2600, NES, Apple II, BBC Micro (Master: 65SC12) | Tom Harte (6502, nes6502, synertek65c02), Klaus Dormann, Lorenz 264/264 | 97 % (no Rockwell/WDC bit instructions, WAI/STP) |
| MEGA65 45GS02 (4510/65CE02) | `cpu-45gs02` | MEGA65 | own per-instruction tests after the MEGA65 guide (MAP, flat, Q examples), Klaus Dormann | 75 % (no 6502 personality; decimal flags and long-branch base unmeasured) |
| Zilog Z80 | `cpu-z80` | C128, CPC, ZX81, ColecoVision | Tom Harte, ZEXDOC, ZEXALL | 97 % |
| Motorola 68000 | `cpu-m68k` | Amiga 500/1000/2000/500+, Macintosh | Tom Harte (all but three contradictory cases) | 97 % |
| Motorola 68020 / 68EC020 | `cpu-m68k` | Amiga 1200 | unit tests and own random tests (98.1 %); instruction cache; timing from the User's Manual tables, chip bus timing measured on a real A1200 | 70 % |
| WDC 65C816 (5A22) | `cpu-65816` | SNES | Tom Harte, all 5 080 400 tests | 95 % |
| Sony SPC700 | `cpu-spc700` | SNES sound module | Tom Harte, all 256 000 tests | 98 % |
| NEC µPD77C25 | `cpu-upd7725` | SNES DSP-1 to DSP-4 | own tests; DSP-1B program: multiply, sine/cosine, distance, inverse | 85 % |
| Motorola 6809 (68A09) | `cpu-6809` | Vectrex | own per-instruction tests (cycle counts from the datasheet); the Vectrex executive and Scramble run; no external test suite | 75 % |
| Texas Instruments TMS9900 | `cpu-tms9900` | TI-99/4A | own per-instruction tests (clock cycles and wait states from the datasheet); TI BASIC and Parsec run; no external test suite | 80 % |
| RISC-V RV32IM + Zicsr, machine mode (the "rvlite" soft CPU of the Ultimate 64 Elite II's FPGA) | `cpu-rv32` | Ultimate 64 Elite II / Commodore 64 Ultimate (board processor) | own per-instruction tests; the unmodified firmware (FreeRTOS, lwIP, FatFs) runs | 85 % |

### Machines

| Machine | Crate | Models | Verification / state | Completeness |
| --- | --- | --- | --- | --- |
| Commodore 64 | `machine-c64` | PAL, NTSC | Lorenz 264/264; debugged with VS64 through the VICE monitor | 95 % |
| Ultimate 64 Elite II, Commodore 64 Ultimate | `machine-c64` (`ultimate64`), `chips-ultimate`, `cpu-rv32` | `elite2`, `c64u` | runs the user's unmodified firmware on an emulated board (RISC-V): update files flash it, the firmware boots from the flash, menu, SD/USB (image or PC folder), drive A as drive 8, boot and SID cartridges, network (NAT), LED strip; other cartridge types, 1571/1581, turbo, overlay menu open | 60 % |
| Commodore VIC-20 | `machine-vic20` | PAL, NTSC, RAM expansions | boots BASIC, tape, cartridges | 85 % |
| Commodore PET | `machine-pet` | 2001, 3032, 4032, 8032 | boots BASIC; IEEE drive virtual only (no true 2031) | 85 % |
| Commodore C16 / Plus/4 | `machine-ted` | PAL, NTSC | boots BASIC, tape, cartridges | 85 % |
| Commodore 128 | `machine-c128` | 40/80 columns, Z80 | boots BASIC; VDC; 1571 | 80 % |
| Atari 400/800/800XL/65XE/130XE | `machine-atari8` | PAL, NTSC | Acid800 57/57 (800XL, 130XE), 56/56 (400), 56/57 (800, the remaining result correct) | 95 % |
| Atari 2600 | `machine-atari2600` | NTSC, PAL (auto-detected) | own TIA/RIOT tests, 24 games, Pitfall II (DPC); Supercharger, SECAM missing | 88 % |
| Amstrad CPC | `machine-cpc` | 464, 664, 6128; CRTC 0–2 | Arnold acid tests 90/98 (CRTC type 1; type 0 18/22, type 2 18/23); tape and disc | 90 % |
| Amiga 500/1000/2000 (OCS) | `machine-amiga` | PAL, NTSC | Kickstart 1.2–3.1, Workbench 1.3, demos; bus timing against WinUAE within 0.2–3 % | 85 % |
| Amiga 500+ (ECS) | `machine-amiga` | `500plus` | Kickstart 2.0/3.1 reach insert-disk; programmable beam partly | 75 % |
| Amiga 1200 (AGA) | `machine-amiga` | `1200` | Kickstart 3.1 (40.068) and Workbench 3.1 boot; Alice/Lisa with FMODE fetch, 256 colours, HAM8; Gayle with the IDE port (two hard disks, HDF with or without RDB) and the PCMCIA slot (SRAM cards as fast RAM or CC0:); AGA scroll limit, scan doubling, BYPASS and the sprite rules of wide fetches checked against the real A1200 | 75 % |
| Sinclair ZX81 / TS1000 | `machine-zx81` | 1/2/16 KB | boots, PRINT, .P files through traps | 85 % |
| ColecoVision | `machine-coleco` | NTSC, PAL | 231 of 235 cartridges show a picture; MegaCart; four controller kinds | 90 % |
| Sega SG-1000 / SC-3000 | `machine-sega8` | SG-1000, SG-1000 II, SC-3000, SC-3000H; NTSC, PAL | own test cartridge: picture, pads, PAUSE, keyboard, typing, cassette record/play; no real game or BASIC tried yet | 50 % |
| Sega Mega Drive / Genesis | `machine-megadrive` | Mega Drive / Genesis; NTSC, PAL; Japan, USA, Europe; TMSS optional | own 68000 test cartridge: picture, sprites, Z80 + YM2612 note, PSG, 3/6-button pads, SRAM, EEPROM, SSF2 mapper, TMSS; one game (Flashback) runs its intro to the title menu | 35 % |
| Nintendo Game Boy | `machine-gameboy` | Game Boy (DMG), Game Boy Pocket; boot ROM optional | blargg's CPU and timing tests, dmg-acid2 and the mooneye suite pass; MBC1/2/3/5 with battery RAM; stereo sound; no real game tried yet, no Game Boy Color | 50 % |
| Saba Videoplay / Fairchild Channel F | `machine-channelf` | Saba Videoplay, Videoplay 2 (PAL); Channel F, Channel F System II (NTSC) | F8 CPU with own tests; own stub BIOS and test cartridge: picture, tones, hand controllers, console buttons, the RAM cartridges, Schach's RAM and lamp, the multi-cartridge, flat homebrew images, the 3853's timer, the Saba Module's timer and bank latch; the real BIOS shows its prompt on all four models and starts its built-in game; the demo "TRSI Channel T" runs; no cartridge of a commercial game tried yet | 45 % |
| Sega Master System / Game Gear | `machine-sega8` | Mark III, Master System, Master System 2, Game Gear; NTSC, PAL; YM2413 FM | own mode-4 test cartridge: picture, sprites, pads, PAUSE/RESET, mappers, BIOS hand-over, FM detection; three Master System games (Sonic the Hedgehog, Shinobi, Phantasy Star) run their demos, one Game Gear game (Asterix and the Great Rescue) plays into its first level | 40 % |
| MSX (MSX1, MSX2) | `machine-msx` | NTSC, PAL | C-BIOS boots (MSX1 and MSX2) and starts cartridges; MSX BASIC 1.0 and 2.0 start; MSX2 with the V9938 (all modes, sprite mode 2, commands), memory mapper, sub ROM and clock; Konami, Konami SCC (with its sound chip), ASCII 8/16 MegaROM schemes, battery RAM; cassette (CAS, play and record), disks with the SVI-738 interface; one cartridge, one cassette and two disk games (one of them MSX2) run | 70 % |
| Robotron KC85 | `machine-kc85` | KC85/2, /3, /4, /5 | all boot to CAOS with real ROMs; picture, keyboard, sound, cassette loading (KC-TAP, KCC), ROM and RAM modules, the D004 floppy unit (own Z80, U8272, two drives, boots its loader from disc); no saving to tape, no real software or system discs tried | 60 % |
| NES / Famicom | `machine-nes` | NTSC, PAL, Four Score | 116 of 119 test ROMs; mappers 0–4 | 90 % |
| SNES | `machine-snes` | NTSC, PAL | games run with sound; DSP-1 to DSP-4, battery SRAM file; mid-line register changes open | 75 % |
| Vectrex | `machine-vectrex` | – | executive and Scramble run; light pen and 3D Imager modelled; lines drawn on the GPU at window size, with selectable colour and afterglow; overlays (the user's own PNGs, or fetched by a script); Mine Storm plays with the 8 KB system ROM | 55 % |
| Test machine (6502 + RAM + raster chip) | `machine-sim6502` | – | reference for debugger tests | 100 % |
| Tandy TRS-80 Model I/III | `machine-trs80` | Model I, Model III | both boot to BASIC with real ROMs; Model I cassette (CSAVE/CLOAD) and Expansion Interface with FD1771, Model III FD1793 with WAIT and NMI (DMK/JV1/JV3; test disks boot and are written); no real DOS tried, no Model III cassette | 65 % |
| Lobo MAX-80 | `machine-max80` | one model; 128 KB or 64 KB | Lobo's boot ROM boots LDOS 5.1.3 and CP/M 2.2 from 5.25-inch and 8-inch disks (IMD, DMK, JV3), programs run and write; 80 × 24 and 64 × 16 text with the font in RAM, clock chip, beeper; printer (`printer=on`); no serial ports or hard disk yet | 70 % |
| Sinclair QL | `machine-ql` | one model; 128 KB or 640 KB | QDOS JS, JM and Minerva boot to SuperBASIC; 68008 byte bus with screen contention, modes 4 and 8 with flash, the IPC's keyboard as a model of its protocol, clock, two Microdrives (MDV images, read and write), the IPC's sound, joysticks CTL1/CTL2; no serial ports or network yet | 55 % |
| Texas Instruments TI-99/4A | `machine-ti99` | NTSC, PAL | TI BASIC, cartridges (ROM + GROM, banking), 32 KB expansion, joysticks, cassette (WAV), TI disk controller with DSK1–DSK3, Speech Synthesizer; access timing simplified (chips catch up after each instruction) | 70 % |
| Acorn BBC Micro | `machine-bbc` | B, B+, B+ 128, Master 128 | MOS 1.20/2.00/3.20 to BASIC; modes 0–7 (SAA5050 teletext), sound, cassette (UEF/WAV), 8271 and 1770 discs (SSD/DSD, ADFS), shadow/private/sideways RAM, the Master's ACCCON paging, CMOS RAM and clock; no Tube, Econet, ADC, speech | 70 % |
| MEGA65 | `machine-mega65` | MEGA65 (R1–R15 model ID) | direct start of the ROM or by the real hypervisor (`boot=hyppo`) with freezer; 45GS02 at 1/2/3.5/40 MHz, MAP, 8 MB attic RAM, DMAgic (with lines and textures), VIC-IV in PAL and NTSC (VIC-II/III/IV text and bitmap modes, 16-bit and full-colour characters, raster rewrite buffer, scaling, alpha blending, bitplanes, sprites with the VIC-IV sizes and 16 colours, palettes, hot registers, output filters), clock, four SIDs in stereo, audio DMA with the mixer, CIAs, keyboard with the typing queue, control ports, math unit, hypervisor services, F011 with D81, SD card, serial bus with a 1541 and printer; the official ROM runs BASIC 65 and `GO64`; no H1280 | 75 % |
| Apple II / II+ / IIe | `machine-apple2` | II, II+, IIe, enhanced IIe | all four boot with real ROMs; Zork I boots from DSK; a disk built by the tests boots through the Disk II PROMs; cassette save/load through the monitor; colours checked through the composite stage; DOS 3.3/ProDOS disks, Mockingboard software and WOZ copy protections not yet tried | 70 % |
| Apple Macintosh 128K–SE | `machine-mac` | 128K, 512K, Plus, SE | all four reach the disk icon with real ROMs (startup sound, RTC, memory test); a disk built by the tests boots through the IWM (400K with the 128K's speed control, 800K); SCSI disks, ADB, SCC and keyboard only unit-tested; System 6 not yet tried | 55 % |

### Chips

| Chip | Crate | Machines | Completeness |
| --- | --- | --- | --- |
| MOS 6560/6561 VIC | `chips-cbm` | VIC-20 | 85 % |
| MOS 6567/6569 VIC-II, 8564/8566 VIC-IIe | `chips-cbm` | C64, C128 | 95 % |
| MOS 7360/8360 TED | `chips-cbm` | C16, Plus/4 | 85 % |
| MOS 8563 VDC | `chips-cbm` | C128 | 80 % |
| MOS 6581/8580 SID | `chips-cbm` | C64, C128 | 85 % |
| MOS 6526 CIA / 8520 | `chips-cbm` | C64, C128, 1571, 1581, Amiga | 95 % |
| MOS 6522 VIA | `chips-cbm` | VIC-20, PET, 1541, Vectrex, Macintosh, BBC Micro | 90 % (shift-in at the φ2 rate, PB6 pulse counting missing) |
| Zilog Z8530 SCC | `machine-mac` | Macintosh | 50 % (DCD interrupts, vector, loopback; no baud rates or sync modes) |
| NCR 5380 SCSI | `machine-mac` | Macintosh Plus, SE | 70 % (no timing, no arbitration with other initiators) |
| Apple IWM | `drives-other` | Macintosh | 80 % |
| MOS 6520/6821 PIA | `chips-cbm` | PET, Atari 8-bit | 85 % |
| MOS 6545 CRTC | `chips-cbm` | PET 4032/8032 | 80 % |
| MOS 8722 MMU, PLA | `chips-cbm` | C128, C64 | 90 % |
| Agnus/Alice: DMA slots, Copper, Blitter | `chips-amiga` | Amiga | 90 % OCS, 75 % ECS, 45 % AGA |
| Denise/Lisa | `chips-amiga` | Amiga | 85 % OCS/ECS, 45 % AGA |
| Paula: audio, disk, UART | `chips-amiga` | Amiga | 85 % |
| ANTIC | `chips-atari` | Atari 8-bit | 85 % |
| GTIA | `chips-atari` | Atari 8-bit | 85 % |
| POKEY | `chips-atari` | Atari 8-bit | 85 % |
| TIA | `chips-atari` | Atari 2600 | 90 % |
| RIOT 6532 | `chips-atari` | Atari 2600 | 95 % |
| CRTC 6845 (types 0–2) | `chips-amstrad` | CPC, BBC Micro | 85 % |
| Gate Array | `chips-amstrad` | CPC | 90 % |
| AY-3-8912 | `chips-amstrad` | CPC, Vectrex, Apple II Mockingboard | 90 % |
| 8255 PPI | `chips-amstrad` | CPC | 85 % |
| µPD765 FDC | `chips-amstrad` | CPC 664/6128 | 80 % |
| TMS9918A/TMS9929A VDP | `chips-ti` | ColecoVision, TI-99/4A | 80 % (VRAM access timing, reference pictures open) |
| SN76489 | `chips-ti` | ColecoVision, TI-99/4A, BBC Micro | 90 % |
| Video ULA, SAA5050 teletext | `chips-acorn` | BBC Micro | 85 % (SAA5050 checked against its data sheet; ULA timing at character level) |
| VIC-IV, DMAgic (MEGA65) | `machine-mega65` | MEGA65 | 80 % (PAL and NTSC; H1280 and VGAHDTV missing; not compared with hardware; line-precise splits) |
| Intel 8271 FDC, MC146818 clock | `chips-acorn` | BBC Micro, Master | 75 % (8271 at sector level, non-DMA; no clock alarm interrupt) |
| TMS9901 systems interface | `chips-ti` | TI-99/4A | 85 % |
| TMC0430 GROM | `chips-ti` | TI-99/4A | 85 % (no access wait states beyond the multiplexer's) |
| TMS5220 speech synthesizer (with TMS6100) | `chips-ti` | TI-99/4A | 65 % (coding table from the data manual; excitation and interpolation modelled) |
| WD FD1771 / FD1793 | `drives-other` | TRS-80, TI-99/4A disk card | 80 % |
| PPU 2C02/2C07 | `chips-nintendo` | NES | 90 % |
| 2A03 APU | `chips-nintendo` | NES | 85 % |
| S-PPU | `chips-nintendo` | SNES | 70 % |
| S-DSP | `chips-nintendo` | SNES | 80 % |
| Ultimate 64 Elite II board: ITU (interrupts, timers, UART), SPI flash (S25FL128L, W25Q128JV), SD card (SDHC over SPI), USB host (hub, mass storage), Ethernet MAC + PHY, I2C devices, RTC, GCR codec, LED strip controllers, WiFi module stand-in with the ESP32 loader | `chips-ultimate` | Ultimate 64 | 75 % (HLE of the USB controller's program; no HID, no WiFi network) |
| Ultimate 64 C64 side: stop/reset/DMA, ROM windows, drive registers (1541), cartridge logic (none/normal: boot and SID cartridge), core configuration | `chips-ultimate` | Ultimate 64 | 50 % (other cartridge types, REU, sampler, command interface, 1571/1581, turbo: registers only) |
| Ultimate 64 overlay (menu over the HDMI picture), keyboard matrix scan | `chips-ultimate` | Ultimate 64 | 70 % (overlay drawn over a stretched C64 picture, not yet seen with the firmware in overlay mode) |
| ZX81 ULA | `chips-sinclair` | ZX81 | 85 % |
| WD177x FDC | `drives-cbm` | 1581 | 80 % |

### Drives and storage

| Device | Crate | Completeness |
| --- | --- | --- |
| 1541 (true drive emulation, GCR) | `drives-cbm` | 90 % |
| 1571, 1581 | `drives-cbm` | 80 % |
| Virtual IEC/IEEE drives (host folders, images) | `drives-cbm` | 85 % |
| SD2IEC (host folder as the card, disk images, direct access, REL files, swap lists) | `drives-cbm` | 75 % (no fast loaders) |
| Ultimate 64 drive A/B: the board's 1541 on GCR tracks in the board's memory, written tracks back to the firmware (image on SD/USB) | `drives-cbm`, `machine-c64` | 75 % (1541 only; drive B unchecked) |
| Block media for the Ultimate 64's SD card and USB sticks: image file, or a host folder as a FAT32 volume with write-back (`--sd`, `--usb`) | `media-backends` | 75 % (firmware writes into a folder unchecked end to end) |
| TI disk controller card (FD1771, DSK1–DSK3, TI sector dumps), TI cassette (WAV) | `machine-ti99`, `drives-other` | 75 % |
| True 2031 (IEEE-488) | – | 0 % |
| Datasette (TAP, PRG recording) | `drives-other` | 85 % |
| Amiga floppy DF0–DF3 (MFM, DD/HD, write-back) | `drives-other` | 90 % |
| Atari SIO drives 810/1050/XF551, cassette | `drives-other` | 85 % |
| CPC disc drives and tape | `drives-other` | 85 % |
| Apple Disk II (P6 sequencer or functional model, quarter tracks, write-back), cassette (WAV) | `drives-other` | 80 % |
| Sony 400K/800K drives (GCR zones, tachometer, PWM speed control, write-back), SCSI hard disks | `drives-other`, `machine-mac` | 75 % |
| Image formats: PRG, D64/D71/D81, T64, TAP, CRT, ADF/extended ADF, DMS, ATR, XEX, CAS, CAR, DSK/EDSK, CDT/TZX, DMK, Apple DSK/DO/PO/NIB, WOZ 1/2, Mac DSK/DiskCopy 4.2, WAV, TI-99/4A DSK and cartridge dumps (C/D/G), BBC SSD/DSD, ADFS ADF/ADL, UEF | `media` | 90 % |
| Backends: image file, copy-on-write overlay, host directory | `media-backends` | 90 % |
| Real-hardware backends (OpenCBM, flux readers) | – | 0 % |

### Input devices

| Device | Ports | Completeness |
| --- | --- | --- |
| Digital joystick | CBM, Atari, CPC, Amiga, Coleco, NES, SNES, Apple II, TI-99/4A | 100 % |
| Paddles | CBM, Atari | 90 % |
| 1351 mouse | CBM | 90 % |
| Amiga mouse (quadrature) | Amiga | 95 % |
| Macintosh mouse (quadrature; ADB on the SE), keyboard M0110/M0110A, ADB keyboard | Macintosh | 50 % (directions and keys not yet checked under a running system) |
| AMX mouse | CPC | 85 % |
| Atari keypad, driving controller | Atari | 85 % |
| ColecoVision controller, Super Action, Driving Module, Roller Controller | Coleco | 75 % (several details unverified) |
| NES controller, Zapper, Arkanoid | NES | 90 % |
| SNES pad, mouse, Super Scope, multitap | SNES | 85 % |
| Vectrex controller (analog stick), light pen | Vectrex | 70 % |
| Vectrex 3D Imager (motor, index pulse, colour wheel) | Vectrex | 40 % (not yet checked with a game) |
| Apple II joystick (analog) and paddles | Apple II | 80 % |
| C64/Atari light pens | – | 0 % |
| Host gamepads (`gilrs`: Xbox 360 and other XInput/HID pads; D-pad, left stick digital or analog, A/B/X/Y, shoulders, Back/Start) | all joystick ports | 85 % (only the first pad mapped by default; no mapping UI) |

### Cartridges

| Cartridge type | Crate | Completeness |
| --- | --- | --- |
| C64/C128 CRT: banking types, EasyFlash | `devices-cartridge` | 85 % |
| Freezer cartridges (Action Replay, Retro Replay, Final Cartridge III) | – | 0 % |
| VIC-20, C16/Plus/4 ROM cartridges | `devices-cartridge` | 90 % |
| Atari 8-bit CAR | `devices-cartridge` | 85 % |
| Atari 2600 bank switching (2K/4K, F8/F6/F4 + Superchip, FE, E0, E7, 3F, FA, DPC) | `devices-cartridge` | 88 % |
| ColecoVision (plain, MegaCart) | `devices-cartridge` | 90 % |
| MSX (plain up to 64 KB; Konami, Konami SCC with the SCC sound chip, ASCII 8, ASCII 16, ASCII 8/16 SRAM, Game Master 2) | `devices-cartridge` | 60 % (after the documentation, not checked against real images) |
| TI-99/4A (ROM at >6000 with 8 KB banks, GROMs 3–7) | `machine-ti99`, `media` | 75 % (no inverted 379 banking, no Mini Memory RAM) |
| NES mappers 0–4 (iNES/NES 2.0) | `devices-cartridge` | 60 % (further mappers missing) |
| SNES LoROM/HiROM/ExHiROM, SRAM, NEC DSP boards | `devices-cartridge` | 70 % (SRAM in a .srm file; Super FX, SA-1 and others missing) |
| Vectrex (32 KB, 64 KB with PB6 banking) | `devices-cartridge` | 90 % |

### Network devices

| Device | Crate | Completeness |
| --- | --- | --- |
| Ultimate 64 command interface (C64 `uci=on`): DOS targets on a host folder, network target (TCP/UDP sockets), control identify | `devices-net` | 70 % (Ultimate control commands not offered; error texts and timing partly unverified) |
| WiC64 on the user port (C64 `userport=wic64`): legacy and protocol 2, HTTP GET/POST, TCP, info, time | `devices-net` | 70 % (no https; handshake timing and some answers unverified) |
| Virtual router for a machine's Ethernet (Ultimate 64): user-mode NAT onto the host's sockets — ARP, DHCP, DNS, TCP and UDP, host ports forwarded to the machine's servers | `devices-net` | 75 % (no FTP data ports, no broadcast, no bridging) |
| Four-player adapters: Classical Games / Protovision, Digital Excess / Hitmen, Kingsoft, Starbyte on the user port (C64, C128; VIC-20: Protovision), the Amiga's on the parallel port | `devices-input`, `machine-amiga` | 75 % (own test programs after the documented wiring; no game tried) |
| Host network and folder (`media-backends`), journalled for exact replays | `mimic-core::host` | 80 % (no TLS; the web frontend has no network) |

### Debugger, preview and frontends

| Component | Crate | Completeness |
| --- | --- | --- |
| Debug server (native JSON protocol, breakpoints, raster trace, savestates, freezer, cheat search) | `mimic-debug` | 85 % |
| VICE binary monitor adapter | `mimic-debug` | 85 % |
| Graphics data views (sprites, charsets, bitmaps) | – | 0 % |
| Live preview (snapshots, WebSocket stream, raw stream) | `mimic-preview` | 85 % |
| CRT emulation (signal stage, scanlines, masks, profiles) | `video-crt` | 75 % (vector displays drawn from their beam segments on the GPU; mirroring front glass with an optional live camera; the desktop's camera format choice open) |
| Desktop frontend (window, sound, gamepads, drag & drop; console panel with the machine's controls and lights, e.g. the Ultimate 64's LED strip) | `mimic-desktop` | 85 % |
| Headless runner | `mimic-headless` | 95 % |
| Web frontend (WASM) | `mimic-web` | 5 % |
