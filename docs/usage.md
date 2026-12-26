# mimic – Bauen, Benutzen, Debuggen

mimic ist ein zyklengenauer Emulator für mehrere Heimcomputer auf einem
gemeinsamen Kern. Jede Maschine bekommt automatisch denselben Remote-Debugger
und einen Live-Bildstream.

Inhalt:

1. [Voraussetzungen](#1-voraussetzungen)
2. [Bauen](#2-bauen)
3. [ROMs](#3-roms)
4. [Maschinen, Modelle und Optionen](#4-maschinen-modelle-und-optionen)
5. [Desktop-Frontend `mimic-desktop`](#5-desktop-frontend-mimic-desktop)
6. [Kommandozeilen-Frontend `mimic-headless`](#6-kommandozeilen-frontend-mimic-headless)
7. [Medien: Disketten, Bänder, Module, Programme](#7-medien-disketten-bänder-module-programme)
   - [7a. Echte Hardware: Greaseweazle und ZoomFloppy](#7a-echte-hardware-greaseweazle-und-zoomfloppy)
8. [Monitorprofile (CRT)](#8-monitorprofile-crt)
9. [Live-Preview im Browser](#9-live-preview-im-browser)
10. [Debug-Schnittstelle](#10-debug-schnittstelle)
11. [Python-Client `polydbg`](#11-python-client-polydbg)
12. [VICE-Binary-Monitor (VS64 & Co.)](#12-vice-binary-monitor-vs64--co)
13. [Tests und Testdaten](#13-tests-und-testdaten)

---

## 1. Voraussetzungen

- **Rust** (stable, Edition 2021) mit `cargo`.
- **Linux:** für das Desktop-Frontend die Pakete `libasound2-dev` und
  `libudev-dev`.
- **Optional:** Python 3 für den Debug-Client `tools/polydbg.py` (nur
  Standardbibliothek), `bash` und `curl` für das Testdaten-Skript, 7z/bsdtar
  für Acid800, ein C++-Compiler für die CPC-Testsuite (baut den Assembler
  pasmo).
- **WASM-Build:** das Target `wasm32-unknown-unknown`
  (`rustup target add wasm32-unknown-unknown`).

## 2. Bauen

```bash
cargo build --workspace                 # alles (Debug)
cargo build --release -p mimic-desktop    # Desktop-Emulator, optimiert
cargo build --release -p mimic-headless   # Kommandozeilen-Frontend
cargo build -p mimic-web --target wasm32-unknown-unknown
```

Für flüssiges Arbeiten immer `--release` verwenden; der Debug-Build ist
deutlich langsamer als Echtzeit.

Die fertigen Programme liegen danach in `target/release/` (unter Windows mit
`.exe`):

| Programm | Crate | Zweck |
| --- | --- | --- |
| `mimic-desktop` | `mimic-desktop` | Emulator mit Fenster, Ton, Tastatur und Gamepad; optional Debug-Server |
| `mimic-headless` | `mimic-headless` | ohne Fenster: Snapshots, Skripte, CI, Debug-Server |

Sie lassen sich direkt starten oder an einen beliebigen Ort kopieren (keine
weiteren Dateien nötig, ROMs aus `.mimic\roms` im Benutzerordner, über
`--rom-dir` oder `EMU_ROM_DIR`):

```powershell
.\target\release\mimic-desktop.exe --machine c64 --disk spiel.d64 --autostart
.\target\release\mimic-headless.exe --machine c64 --debug
```

`cargo run --release -p mimic-desktop -- …` bzw. `-p mimic-headless` startet
dieselben Programme; die Beispiele unten nutzen diese Form.

Prüfungen vor einem Commit:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python tools/check-deps.py              # Abhängigkeitsrichtung der Crates
```

## 3. ROMs

ROMs sind **nicht** im Repository und werden auch nie eingecheckt. Der
Standardordner ist `.mimic\roms` im Benutzerordner
(`%USERPROFILE%\.mimic\roms`, unter macOS/Linux `~/.mimic/roms`); einen
anderen Ordner gibst du mit `--rom-dir DIR` an oder setzt `EMU_ROM_DIR`
(Vorrang: `--rom-dir`, Profil, `EMU_ROM_DIR`, Standardordner). Gesucht wird zuerst im Unterordner der Maschine, dann in
`drives/`, dann im Ordner selbst. Dateien werden über den **Namensanfang**
(ohne Groß-/Kleinschreibung, `.` und `_` zählen als `-`) und die **exakte
Größe** erkannt.

| Unterordner | Maschine | Rollen (Beispielnamen) |
| --- | --- | --- |
| `c64/` | C64 | `kernal` (8 KB), `basic` (8 KB), `chargen`/`characters` (4 KB) |
| `vic20/` | VIC-20 | KERNAL, BASIC, Zeichensatz |
| `pet/` | PET | BASIC, Editor, KERNAL, Zeichensatz je Modell |
| `plus4/` (auch für `c16`) | C16/Plus/4 | KERNAL, BASIC, optional 3-plus-1 |
| `c128/` | C128 | KERNAL, BASIC, Zeichensatz, optional Funktions-ROM |
| `atari/` (`atari8/`, `atari800xl/`) | Atari 400/800/XL/XE | XL-OS (`atarixl.rom`, 16 KB), BASIC (`ataribas.rom`, 8 KB), für 400/800 das OS-A/OS-B (`atariosb.rom`, 10 KB) |
| `cpc/` (`amstrad/`) | Amstrad CPC | `os464`/`basic1-0`, `os664`/`basic664`, `os6128`/`basic1-1` (je 16 KB) oder 32-KB-Kombidateien `cpc464`/`cpc664`/`cpc6128`; `amsdos`, optional `parados` |
| `amiga/` | Amiga 500/1000/2000/500+/1200 | Kickstart als 256 KB oder 512 KB, Name z. B. `Kickstart 1.3.rom`, `kick13.rom`, `kick34005.rom`; je Version eine Datei (1.2, 1.3, 2.0, 3.0, 3.1), Auswahl mit `--option kickstart=`; für den A1200 passt das 3.1-Image 40.063 (A500/600/2000) oder ein A1200-Image (3.0 39.106, 3.1 40.068), nicht das 3.0 des A4000 (39.106 mit CRC 9E6AC152: sucht 32-Bit-RAM bei $08000000); optional das A1000-Bootstrap-ROM (8 KB, `a1000boot.rom`) für `--option wcs=disk` |
| `zx81/` (`sinclair/`) | Sinclair ZX81 | `zx81.rom` (8 KB; `zx81.edition3.rom` wird bevorzugt) |
| `spectrum/` (`zxspectrum/`, `sinclair/`) | ZX Spectrum | `Spec48.rom` (48K, 16 KB), `spec128.rom` (128K, 32 KB: Editor-ROM, dann 48 BASIC), `specp2.rom` (+2, 32 KB); optional `mf128.rom` (Multiface 128, 8 KB) und `specif1.edition2.rom` bzw. `specif1.rom` (Interface 1, 8 KB) |
| `snes/` (`sfc/`) | SNES | optional die 64 Byte IPL-ROM des Sound-Prozessors, `spc700.rom`; ohne sie lädt ein eigener Bootlader mit demselben Protokoll |
| `coleco/` (`colecovision/`) | ColecoVision | das BIOS, `coleco.rom` (8 KB); ohne BIOS läuft mit `--option roms=stub` ein eigenes Mini-BIOS, das Module mit dem Header $55AA/$AA55 direkt startet (Spiele, die BIOS-Routinen aufrufen, brauchen das echte BIOS) |
| `msx/` (`msx1/`) | MSX | ein MSX1-BIOS mit BASIC (32 KB; Name beginnt mit `msx-bios`, `msxbios`, `msx.rom`, `msx1` oder `bios`) oder das freie C-BIOS: `python tools/fetch_cbios.py` lädt es in diesen Ordner (`cbios_main_msx1_eu.rom` und das Logo-ROM; startet Module, hat kein BASIC). Ein echtes BIOS hat Vorrang; jede 32-KB-Datei, deren Name mit `msx` beginnt, gilt als solches. Optional `svi-738_disk.rom` (16 KB) für die Diskettenlaufwerke. Ohne ROM läuft mit `--option roms=stub` ein eigenes Mini-BIOS, das Module mit „AB“-Kopf direkt startet. Für das MSX2 (`--model msx2`): Haupt-ROM (32 KB, Name beginnt mit `msx2-bios`, `msx2-main` oder `msx2 `) und Sub-ROM (16 KB, `msx2-sub`, `msx2-ext` oder `msx2 `, etwa `MSX2 Extension … .rom`), oder die MSX2-ROMs von C-BIOS (holt dasselbe Skript). Abbilder mit einem 7 Byte langen BSAVE-Kopf davor (16391 statt 16384 Bytes, bei MSX-Dumps verbreitet) werden ohne ihn geladen. Das Sub-ROM von C-BIOS passt nur zu dessen Haupt-ROM |
| `kc85/` (`kc/`) | Robotron KC85 | CAOS je Modell und BASIC, unter den Namen des ROM-Satzes von KCemu: KC85/2 `hc900.852` (8 KB); KC85/3 `caos__e0.853` und `basic_c0.853` (je 8 KB); KC85/4 `caos__e0.854` (8 KB), `caos__c0.854` (4 KB) und `basic_c0.854` (8 KB); KC85/5 `caos__e0.855`, `caos__c0.855` (je 8 KB) und `basic_c0.855` (32 KB: BASIC und die USER-ROM-Segmente). Optional die ROM-Module `m006.rom` (16 KB), `m012.rom`, `m026.rom`, `m027.rom` (je 8 KB), `m033.rom` (16 KB) und für die Floppy D004 deren ROM 2.0 `floppy20.rom` (8 KB). Ohne ROM läuft mit `--option roms=stub` ein eigenes Testprogramm |
| `gameboy/` (`gb/`, `dmg/`) | Nintendo Game Boy | optional das Boot-ROM `dmg_boot.bin` (256 Byte; auch `gb_bios`, `dmg_rom`, `boot`); ohne es startet die Maschine in dem Zustand, den das Boot-ROM hinterlässt |
| `channelf/` (`videoplay/`, `saba/`, `fairchild/`) | Saba Videoplay / Fairchild Channel F | die zwei BIOS-ROMs zu je 1 KB: `sl90025` (oder `sl31253`, das ROM des ersten Channel F) und `sl31254`; ohne BIOS läuft mit `--option roms=stub` ein eigenes Mini-BIOS, das Module mit `$55` am Anfang direkt startet (Spiele, die BIOS-Routinen aufrufen, brauchen das echte BIOS) |
| `max80/` (`max-80/`, `lobo/`) | Lobo MAX-80 | das Boot-ROM `max80.e12` (512 Byte; auch `maxrom13`, `boot`) |
| `ql/` (`sinclair/`, `zx81/`) | Sinclair QL | QDOS `ql_js.rom` oder `ql_jm.rom`, oder Minerva (`minerva*.bin`/`.rom`, z. B. `Minerva_1.98a1.bin`; je 48 KB; eines genügt, Auswahl mit `--option rom=js\|jm\|minerva`) |
| `ti99/` | TI-99/4A | Konsolen-ROM `994AROM.BIN` (8 KB) und GROM 0–2 `994AGROM.BIN` (24 KB), optional das DSR-ROM des Diskettencontrollers `DISK.BIN` (8 KB) und das Sprach-ROM `SPCHROM.BIN` (32 KB); ohne sie läuft mit `--option roms=stub` ein eigenes Mini-ROM (nur ein Testbild, kein BASIC) |
| `bbc/` | BBC Micro | Model B: MOS 1.20 `os12.rom` und BASIC II `basic2.rom` (je 16 KB), optional Acorn DFS 1.20 `dfs-1.20.rom` (mit ihm der Diskettencontroller 8271); B+: `bplus-mos.rom` (MOS 2.00) und `dfs-2.26.rom` (1770-DFS); Master 128: die MOS 3.20 in 16-KB-Stücken im Unterordner `bbc/master320` (`mos.rom`, `dfs.rom`, `viewsht.rom`, `edit.rom`, `basic4.rom`, `adfs.rom`, `view.rom`, `terminal.rom`); ohne ROMs läuft mit `--option roms=stub` ein eigenes Test-ROM (nur ein Bild) |
| `mega65/` (`m65/`) | MEGA65 | `mega65.rom` (128 KB: die Open ROMs oder das offizielle ROM 920xxx); ohne es läuft mit `--option roms=stub` ein eigenes Test-ROM; für `--option boot=hyppo` der Hypervisor `HICKUP.M65` (16 KB) |
| `trs80/` | Tandy TRS-80 | Model I: `m1l2_1.3.bin` (Level II, 12 KB), `m1l1.bin` (Level I, 4 KB); Model III: `model3.rom` (14 KB) |
| `archimedes/` | Archimedes | `rom311`, `rom310`, `rom300` (je 2 MB), `rom200`, `rom120` (je 512 KB); eines genügt |
| `mac/` | Macintosh | `mac128k.rom`, `mac512k.rom` (je 64 KB), `macplus.rom` (128 KB), `macse.rom` (256 KB), oder die zwei Chips jedes ROMs |
| `vectrex/` | Vectrex | das 8-KB-System-ROM (Executive und Mine Storm), Name beginnt mit `vectrex`, `system`, `bios`, `exec`, `minestorm` oder `mine storm` (z. B. `Mine Storm (1982).vec`); es hat Vorrang vor einem 4-KB-Abbild nur des Executive; mit diesem zeigt der Vectrex ohne Cartridge nach dem Titel „NO GAME / INSERT CARTRIDGE“ |
| `drives/` | Laufwerke | `dos1541`, `dos1571`, `dos1581` |

Der Atari 2600 hat kein System-ROM: das Programm kommt vom Modul (`--cart`).

Fehlt ein ROM, nennt die Fehlermeldung Rolle, erwartete Größe und Namen.
Einzelne ROMs lassen sich im Headless-Frontend auch direkt angeben:
`--rom kernal=pfad/kernal.bin`.

Viele Maschinen haben die Option `roms=stub`: ein winziges eingebautes
Programm statt der echten ROMs, nur für Tests.

## 4. Maschinen, Modelle und Optionen

`cargo run --release -p mimic-headless -- --list` zeigt alle Maschinen:

| ID | Maschine | Modelle (`--model`) |
| --- | --- | --- |
| `c64` | Commodore 64 | – (`--videoformat`: `pal` Standard, `ntsc`) |
| `ultimate64` | Ultimate 64 Elite II, Commodore 64 Ultimate (mit der echten Firmware, Abschnitt 7c) | `elite2` (Standard), `c64u`; `--videoformat`: `pal` Standard, `ntsc` |
| `vic20` | VIC-20 | – (`--videoformat`: `pal` Standard, `ntsc`) |
| `pet` | PET | `4032` (Standard), `2001`, `3032`, `8032` |
| `c16`, `plus4` | C16, Plus/4 | – (`--videoformat`: `pal` Standard, `ntsc`) |
| `c128` | C128 | – (`--videoformat`: `pal` Standard, `ntsc`) |
| `atari8` | Atari 400/800/800XL/65XE/130XE | `800xl` (Standard), `65xe`, `130xe`, `800`, `400`; `--videoformat`: `pal` Standard, `ntsc`; RAM der XL/XE: `--option ram=64k\|128k\|320k\|320k-compy` (`128k` wie ein 130XE, `320k` RAMBO, `320k-compy` Compy Shop) |
| `atari2600` | Atari 2600 (VCS) | – (`--videoformat`: `auto` Standard, NTSC oder PAL nach der Bildlänge des Programms, nach etwa 20 Bildern entschieden; `ntsc`, `pal` erzwungen) |
| `cpc` | Amstrad CPC | `6128` (Standard), `664`, `464` |
| `amiga` | Commodore Amiga 500/1000/2000 (OCS), 500+ (ECS), 1200 (AGA) | `500` (Standard), `1000`, `2000`, `500plus` (ECS-Chipsatz, 1 MB Chip-RAM, Kickstart 2.0), `1200` (68EC020 mit 14 MHz, AGA, 2 MB Chip-RAM, Gayle mit IDE-Anschluss für zwei Festplatten, Kickstart 3.1); `--videoformat`: `pal` Standard, `ntsc` |
| `zx81` | Sinclair ZX81 / Timex Sinclair 1000 | `zx81` (Standard, PAL), `ts1000` (NTSC, 60 Hz) |
| `spectrum` | Sinclair ZX Spectrum | `48k` (Standard), `128k`, `plus2` (der Amstrad-+2: 128K-Hardware mit eigenen ROMs) |
| `coleco` | ColecoVision | – (`--videoformat`: `ntsc` Standard, TMS9918A; `pal` TMS9929A) |
| `megadrive` | Sega Mega Drive / Genesis | `megadrive` (`--videoformat ntsc\|pal`; Standard nach `--option region`) |
| `gameboy` | Nintendo Game Boy | `dmg` (Standard), `pocket` (Game Boy Pocket: graue Anzeige) |
| `channelf` | Saba Videoplay / Fairchild Channel F | `videoplay` (Standard, PAL), `videoplay2` (PAL), `channelf`, `channelf2` (NTSC) |
| `max80` | Lobo MAX-80 | `max80` (einziges Modell) |
| `ql` | Sinclair QL | `ql` (einziges Modell) |
| `sega8` | Sega SG-1000 / SC-3000 / Master System / Game Gear | `sg1000` (Standard), `sg1000ii`, `sc3000`, `sc3000h` (`--videoformat`: `ntsc` Standard, TMS9918A; `pal` TMS9929A); `mark3`, `sms`, `sms2` (`--videoformat ntsc\|pal`), `gg` (Game Gear) |
| `msx` | MSX | `msx1` (Standard), `msx2` (V9938 mit 128 KB VRAM, Memory Mapper, Sub-ROM, Uhr) (`--videoformat`: ohne Angabe nach dem BIOS, Byte $002B: 50 oder 60 Hz; MSX1 `ntsc` TMS9918A, `pal` TMS9929A) |
| `kc85` | Robotron KC85 | `4` (Standard: KC85/4, CAOS 4.2), `2` (KC85/2, HC900-CAOS, ohne BASIC-ROM), `3` (KC85/3, CAOS 3.1), `5` (KC85/5, CAOS 4.4, 256 KB RAM) |
| `ti99` | TI-99/4A | – (`--videoformat`: `ntsc` Standard, TMS9918A; `pal` TMS9929A) |
| `mega65` | MEGA65 | – (Direktstart des ROMs, 40,5 MHz; `--videoformat pal` oder `ntsc`, im Betrieb umschaltbar über `$D06F` Bit 7) |
| `bbc` | Acorn BBC Micro | `b` (Standard: Model B, 32 KB, 8271), `bplus` (B+: 64 KB mit Shadow- und Private-RAM, 1770), `bplus128` (B+ 128: dazu Sideways-RAM in den Bänken 0, 1, 12, 13), `master` (Master 128: 65SC12, MOS 3.20, ADFS, CMOS-RAM und Uhr) |
| `nes` | Nintendo Entertainment System / Famicom | – (`--videoformat`: `ntsc` Standard, 2C02; `pal` 2C07) |
| `snes` | Super Nintendo / Super Famicom | – (`--videoformat`: `ntsc` Standard, `pal`) |
| `trs80` | Tandy TRS-80 Model I, Model III | `1` (Standard), `3` |
| `apple2` | Apple II, II+, IIe | `iie` (enhanced IIe, Standard), `iie-unenhanced`, `iiplus`, `ii` |
| `mac` | Apple Macintosh 128K, 512K, Plus, SE | `plus` (Standard), `128k`, `512k`, `se` |
| `archimedes` | Acorn Archimedes | `a310` (Standard), `a305`, `a440`, `a3000` |
| `imsai` | IMSAI 8080 (Frontplatte; Terminal auf F12) | `8080` |
| `keypunch` | Kartenlocher IBM 029 | `029` |
| `logophor16` | Logophor 16, mimics eigener Steampunk-Rechner (ROM eingebaut) | `16` |
| `sim6502` | 6502-Referenzmaschine (Tests) | `default` |

Optionen werden mit `--option KEY=WERT` gesetzt (mehrfach möglich):

| Maschine | Optionen |
| --- | --- |
| C64 | `sid=6581\|8580`, `cia=6526\|6526a`, `vicii=6569\|8565\|6567\|8562` (VIC-II-Typ; 8565/8562 des C64C mit „Grey Dot“, ohne `--model` wählt der Typ PAL/NTSC), `drive8=1541\|1571\|1581\|virtual\|none`, `drive8_ppm=N`, `port1`/`port2=joystick\|paddles\|mouse1351\|amigamouse\|stmouse\|cx22\|rushware\|coplin\|cx85\|cardkey\|cx21\|none` (Port 1 auch `lightpen`; `amigamouse`/`stmouse`/`cx22` = Amiga-Maus, Atari-ST-Maus, Atari-Trackball CX22 als Quadratursignale auf den Joystick-Leitungen, von der eingefangenen Maus getrieben; `rushware`/`coplin`/`cx85`/`cardkey` = Zifferntastenfelder mit Tastencode auf den fünf Leitungen, `cx21` = Atari-Tastenfeld über die POT-Leitungen, alle vom Ziffernblock bedient — Esc, N, Y, Entf, P, R für die Sondertasten; solange ein Tastenfeld steckt, liegt der Tastatur-Joystick auf den Cursortasten; Software braucht einen eigenen Treiber, die VICE-Testprogramme `propmouse/` und `keypad/` zeigen die Geräte), `autostart=on`, `fastload=on` (virtuelles Laufwerk ohne Buszeit), `uci=on` (Ultimate Command Interface, Abschnitt 7b), `userport=wic64\|cga\|hit\|kingsoft\|starbyte\|none` (WiC64, Abschnitt 7b; `cga` = Vierspieler-Adapter von Classical Games/Protovision, auch `4player`; `hit` = Digital Excess/Hitmen; `kingsoft`; `starbyte` – die Joysticks 3 und 4 erscheinen als Ports „joystick 3“ und „joystick 4“), `net=on\|off` |
| Ultimate 64 (`ultimate64`) | alle C64-Optionen außer `uci`, `reu`, `drive8` (das ist dort Sache des Boards), dazu `update=DATEI` (Update-Datei einmal starten), `c64roms=own\|firmware`, `netfwd=PC:BOARD,…`, `ledstrip=N` (nur `elite2`); siehe Abschnitt 7c |
| VIC-20 | `ram=none\|3k\|8k\|16k\|24k\|all`, `port1=joystick\|none`, `drive8=…`, `autostart=on` |
| PET | `ram=8k\|16k\|32k`, `keyboard=graphics\|business`, `hz=50\|60`, `drive8=virtual\|none` |
| C16/Plus/4 | `ram=16k\|64k`, `drive8=…`, `port1=joystick\|none`, `autostart=on` |
| C128 | `display=40\|80`, `vdc_ram=16k\|64k`, `sid=…`, `drive8=1571\|1541\|1581\|virtual\|none`, `port2=…`, `autostart=on` |
| C128, VIC-20, Amiga: Vierspieler-Adapter | C128: `userport=cga\|hit\|kingsoft\|starbyte` wie beim C64; VIC-20: `userport=cga` (nur der Classical-Games/Protovision-Adapter passt an seinen User-Port); Amiga: `parallel=4player` (Adapter am Parallelport, nicht zusammen mit `printer`). Die zusätzlichen Joysticks erscheinen als eigene Ports und lassen sich wie die anderen auf Tasten oder Gamepads legen |
| Atari 8-Bit | `port1`/`port2=joystick\|paddles\|none` (400/800 auch `port3`/`port4`), `basic=on\|off` (XL/XE: OPTION beim Start; 400/800: BASIC-Modul im linken Schacht), `ram=8k\|16k\|32k\|48k` (nur 400/800; Standard 16k bzw. 48k), `drives=0..4`, `drive=1050\|810\|xf551` |
| SNES | `port1`/`port2=pad\|mouse\|superscope\|none` (Super Scope nur in Port 2; zielt mit der Maus, linke Taste = Abzug, rechte = Cursor), `multitap=on` (Multiplayer 5 in Port 2: Ports 2–5 mit Pads), `roms=stub` (eigener Sound-Bootlader statt der IPL-ROM) |
| NES | `port1`/`port2=controller\|zapper\|arkanoid\|none` (Standard `controller`; `zapper` = Lichtpistole, zielt mit der Maus, linke Taste = Abzug; `arkanoid` = Arkanoid-Controller, die Maus dreht den Knopf), `fourscore=on` (Four Score: Ports 3 und 4 mit Controllern, Ports 1 und 2 müssen Controller sein) |
| ColecoVision | `port1`/`port2=controller\|superaction\|driving\|roller\|none` (Standard `controller`: Joystick, zwei Feuerknöpfe, Keypad; `superaction` = Super Action Controller mit vier Knöpfen und Speed Roller; `driving` = Expansion Module #2 mit Lenkrad und Gaspedal; `roller` = Roller Controller (Trackball, belegt mit seinem zweiten Kabel auch Port 2)), `roms=stub` |
| SG-1000 / SC-3000 | `port1`/`port2=joystick\|none` (Sega-Pad: Richtungen, TL und TR), `cartram=auto\|none\|2k\|8k\|16k\|32k` (Modul-RAM ab $8000; `auto`: beim SC-3000 16 KB für Module bis 32 KB wie BASIC Level III A, sonst keins; `32k` wie Level III B, schaltet das Arbeits-RAM ab), `cart=demo` (eingebautes Testmodul) |
| Mega Drive / Genesis | `port1`/`port2=pad3\|pad6\|none` (Standard `pad3`; 6-Tasten-Pad mit X, Y, Z, MODE), `region=japan\|usa\|europe` (Standard `usa`, bei `--videoformat pal` `europe`), `tmss=on\|off` (Standard aus: Modell 1 ohne TMSS; an: die Version meldet 1, der VDP wartet auf "SEGA"; ein TMSS-ROM `md-tmss*` 2 KB in `~/.mimic/roms/megadrive/` startet dann zuerst), `save=auto\|sram\|eeprom\|none` (Standard `auto`: Backup-RAM nach dem Modulkopf; `eeprom` für die X24C01-Spiele wie Wonder Boy in Monster World), `cart=demo` (eingebautes 68000-Testmodul) |
| Game Boy | keine Optionen. Module `.gb` (ohne Controller, MBC1, MBC2, MBC3 mit Uhr, MBC5); Tasten: Steuerkreuz = Pfeiltasten oder Gamepad, A = X, B = Z, Select = rechte Umschalttaste, Start = Enter. Ton in Stereo. Noch nicht: Game Boy Color, Link-Kabel |
| Lobo MAX-80 | `ram=128k\|64k` (Standard `128k`), `boot=auto\|5\|8\|none` (Boot-Gerät der DIP-Schalter; `auto` richtet sich nach der Diskette in Laufwerk 0: 5,25 oder 8 Zoll), `roms=stub`. Disketten `.imd` (ImageDisk), `.dmk`, `.jv1`, `.jv3` mit `--disk` für die Laufwerke 0 bis 3; ein Abbild mit 8-Zoll-Spuren ist ein 8-Zoll-Laufwerk. Ohne Diskette wartet das Boot-ROM; lesbar wird das Bild erst, wenn das System seinen Zeichensatz geladen hat. Tasten: Rücktaste/Entf/Pos1 = Taste an der Stelle von CLEAR (Rückschritt unter LDOS und CP/M), Ende/Pause = BREAK, F1 bis F4, Esc, Strg, `` ` `` = `@`, Einfg = `^`, Bild↓ = `_`. Noch nicht: serielle Ports, Drucker, SASI-Festplatte |
| Sinclair QL | `rom=js\|jm\|minerva` (Standard: das erste vorhandene), `ram=128k\|640k` (Standard `128k`; `640k` mit der 512-KB-Erweiterung), `roms=stub`. Nach dem Start F1 (Monitor) oder F2 (Fernseher). Tasten wie auf einem britischen QL, `` ` `` = £-Taste, F1 bis F5, Strg = CTRL, Alt = ALT; Kombinationen wie CTRL + ← drückt man wie auf dem QL nacheinander (der IPC übergeht eine Taste, die zugleich mit SHIFT, CTRL oder ALT kommt). Microdrive-Kassetten `.mdv` (255 Sektoren zu 686 Byte) mit `--disk` in MDV1 und MDV2; eine Datei aus Nullbytes ist eine leere Kassette, die `FORMAT mdv1_name` formatiert. Ton über BEEP. Joystick-Anschlüsse `ctl1` (wirkt wie die Cursortasten und die Leertaste) und `ctl2` (wie F1 bis F5). Drucker an SER1 mit `printer=on` (`OPEN #3,ser1`). Noch nicht: SER2 und Empfang über die seriellen Schnittstellen, Netzwerk |
| Drucker (alle unten genannten Maschinen) | `printer=on` hängt einen Drucker an (`printermodel=fx80\|p6\|imagewriter`); die Aufträge landen als `print-NNN.prn` und Seitenbilder `print-NNN-S.png` in `--printer-dir` (Standard `./printer`), mit `--host-printer NAME\|default` zusätzlich auf einem Drucker des Rechners. C64, C128, VIC-20, C16/Plus/4, MEGA65 (serieller Bus, auch `printer=4\|5`), PET (IEEE-488), CPC, Amiga, Archimedes, MSX, BBC Micro (`*FX5,1`, `VDU 2`), TRS-80 (`LPRINT`), Lobo MAX-80, Atari 8-Bit (`P:`), Mac (ImageWriter), Apple II (Karte in Slot 1: `PR#1`), ZX Spectrum (RS-232 des 128/+2: `LPRINT`; beim 48K über das Interface 1 mit `if1=on`: `OPEN #3;"t"`; `printerbaud=N`, Standard 9600), Sinclair QL (SER1: `OPEN #3,ser1`) |
| Master System / Game Gear | `port1`/`port2=joystick\|none`, `mapper=sega\|codemasters` (Standard `sega`), `region=export\|japan` (Standard: Mark III Japan, sonst Export), `fm=on\|off` (YM2413; Standard an beim japanischen SMS, also `sms` mit `region=japan`; beim Mark III die FM Sound Unit), `cart=demo` (Mode-4-Testmodul); BIOS optional: `~/.mimic/roms/sega8/` (`bios13*` 8 KB fürs SMS, `gg-bios*` 1 KB für den Game Gear) |
| MSX | `port1`/`port2=joystick\|none` (Standard `joystick`), `ram=8\|16\|32\|64` (KB, Standard 64; MSX2 `64` bis `4096`, Standard 256), `vdp=tms9918\|v9938` (MSX1 auch mit dem V9938), `mapper1`/`mapper2=auto\|plain\|konami\|konamiscc\|ascii8\|ascii16` (Bankumschaltung des Moduls in Schacht 1 bzw. 2; `auto` rät sie aus dem Abbild; mit Batterie-RAM nur ausdrücklich: `ascii8sram`, `ascii16sram`, `gamemaster2` – der Spielstand liegt dann als `spiel.srm` neben dem Abbild), `roms=stub`. `--cart spiel.rom` steckt ein Modul in Schacht 1. Tasten: linke Alt = GRAPH, rechte Alt = CODE, Ende = STOP, Bild↑ = SELECT, Bild↓ = Akzenttaste, Pos1 = HOME, Einfg/Entf = INS/DEL, F1–F5. Konami-SCC-Module klingen mit ihrem Soundchip. Kassette: `--tape spiel.cas` (CAS-Abbild; `CLOAD` bzw. `BLOAD"CAS:",R` lädt, der Motor wird vom Rechner geschaltet; für `CSAVE` vorher RECORD am Laufwerk drücken, das Abbild wird beim Loslassen von RECORD geschrieben) – braucht ein echtes BIOS mit BASIC. Diskette: liegt das Disk-ROM des Spectravideo SVI-738 (`svi-738_disk.rom`, 16 KB) im ROM-Ordner, hat die Maschine zwei Laufwerke A und B (`--disk spiel.dsk`, Sektorabbilder 160–720 KB) und startet Disk BASIC bzw. bootet die Diskette; beim Start fragt sie nach dem Datum (Enter genügt). `disk=off` schaltet das Interface ab. Andere Disk-ROMs werden nicht erkannt. MSX2-Programme brauchen `--model msx2` (C-BIOS startet nur Module; Disketten und BASIC brauchen ein echtes MSX2-BIOS). Beim MSX2 bestimmt das BIOS die Bildfrequenz über das NT-Bit des V9938 (aus der Registertabelle des Sub-ROMs), nicht `--videoformat`; mit einer Diskette startet MSX BASIC 2.0 ohne Datumsfrage (die Uhr liefert es) |
| KC85 | `slot8`/`slotc=none\|m022\|m011\|m006\|m012\|m026\|m027\|m033` (ein Modul in Schacht 08 bzw. 0C des Grundgeräts: M022 16 KB RAM, M011 64 KB RAM, M006 BASIC, M012 Texor, M026 Forth, M027 Development, M033 TypeStar; die ROM-Module brauchen ihr Abbild im ROM-Ordner), `roms=stub`. Module schaltet CAOS ein: `SWITCH 8 C1` (Schacht 8, ROM ab $C000), danach `MENU`; das M006 auf dem KC85/2 startet mit `JUMP C` sein eigenes CAOS mit BASIC. Kassette: `--tape programm.kcc` oder ein KC-TAP-Abbild (`.tap`); `LOAD` im CAOS-Menü lädt ein Maschinenprogramm und startet es, den Motor schaltet der Rechner. BASIC-Programme lädt `CLOAD"NAME"` in BASIC (der Name steht im ersten Block; BASIC meldet `FILE FOUND` und `OK`); fehlt einem Abbild hinter dem Programm die Endmarke, die `CSAVE` schreibt, ergänzt sie das Bandlaufwerk beim Einlegen, sonst bliebe die Tastatur nach dem Laden tot. Während des Ladens keine Taste drücken: CAOS führt die Prüfsumme des Blocks in derselben Speicherzelle wie den Tastencode, ein Tastendruck verdirbt den Block (auf dem echten Gerät ebenso). Speichern auf Band gibt es noch nicht. Floppy: `--option d004=on` setzt die Floppy-Disk-Basis D004 auf (eigener Z80 mit 4 MHz, zwei 5,25-Zoll-Laufwerke `drive 0` und `drive 1`); `--disk system.img` legt eine Diskette ein (rohe MicroDOS-Abbilder `.img` mit 80 Spuren und 2 Seiten, 5 × 1024, 9 × 512 oder 16 × 256 Byte je Spur, oder DSK/EDSK), `JUMP FC` startet den Urlader des D004, der das System von Laufwerk 0 lädt. Mit echten Systemdisketten (MicroDOS, CAOS-Diskette) ist das noch nicht erprobt. Im Debugger ist die CPU des D004 das Gerät `d004`. Bis zum Menü braucht das KC85/3 etwa 6 Sekunden (CAOS 3.1 löscht den Speicher langsam), die anderen etwa 2. Tasten: Esc = BRK, Tab oder Pause = STOP, Pos1 = HOME (mit Umschalt CLS), Ende = CLR, Einfg = INS, Rücktaste/Entf = DEL, Feststelltaste = SHIFT LOCK, F1–F6. Konsolenpanel: RESET (CAOS-Warmstart, der Speicher bleibt) und POWER |
| TI-99/4A | `ram=32k\|none` (Standard `32k`: die 32-KB-Speichererweiterung der Peripherie-Box), `port1`/`port2=joystick\|none` (die zwei Joysticks am Joystick-Anschluss), `roms=stub`. Module: `--cart SPIELC.BIN` – liegen `SPIELG.BIN` (GROM) und `SPIELD.BIN` (zweite Bank) daneben, werden sie zusammen geladen. Tasten: Alt = FCTN, Feststelltaste = ALPHA LOCK (beim Start an), Pfeiltasten = FCTN+E/S/D/X, Rücktaste = FCTN+S, Entf = FCTN+1, Esc = FCTN+9 (BACK), F4 = FCTN+4 (CLEAR). Kassette CS1: `--tape band.wav` (WAV; das ROM schaltet den Motor, `SAVE CS1`/`OLD CS1` fragen nach den Rekordertasten PLAY/RECORD/STOP/REWIND). Disketten: `--disk spiel.dsk` legt eine TI-Diskette (Sektorabbild, 90 oder 180 KB) in DSK1; der Diskettencontroller ist dabei, sobald sein DSR-ROM `DISK.BIN` im ROM-Ordner liegt (`--option disk=on\|off`), Laufwerke DSK1–DSK3. Sprachausgabe: der Speech Synthesizer (TMS5220) ist dabei, sobald das Sprach-ROM `SPCHROM.BIN` (32 KB) im ROM-Ordner liegt (`--option speech=on\|off`); Spiele wie Parsec sprechen damit |
| MEGA65 | `boot=direct\|hyppo` (Standard `direct`; `hyppo` startet über den echten Hypervisor von der SD-Karte: `--sd ORDNER` mit `MEGA65.ROM`, `MEGA65.D81`, `FREEZER.M65`, oder ein Kartenabbild; RESTORE eine halbe Sekunde halten öffnet den Freezer), `printer=on\|4\|5`, `board=r1`…`r15` (Modellnummer an `$D629`, Standard `r3`), `port1`/`port2` wie beim C64 (Standard Joystick in Port 2), `drive8=1541\|1571\|1581\|virtual\|none`, `rtc=JJJJ-MM-TT[THH:MM[:SS]]\|host` (Uhr; Standard 2000-01-01, `host` = Zeit des Rechners, braucht das Netz), `roms=stub`. Offizielles ROM unter anderem Namen: `--rom mega65-rom=DATEI`; darin gehört Laufwerk 8 dem internen Laufwerk, `SET DISK 8 TO 10` gibt es für die 1541 frei. `--disk`: D64 für Laufwerk 8 (echte 1541 mit dem DOS-ROM in `drives`), D81 für das interne Laufwerk, rohes Abbild für die SD-Karte. Tasten: Pfeile = die vier Cursortasten, Esc = ESC, Tab = TAB, linke Strg = CTRL, linke Windows-Taste = MEGA, linke Alt = ALT, Ende = RUN/STOP, Bild↑ = RESTORE, Bild↓ = HELP, Rollen = NO SCROLL, F1–F11 (Umschalt für die geraden), Druck = F13 |
| BBC Micro | `roms=stub`; Master: `rtc=JJJJ-MM-TT[THH:MM[:SS]]` (Startzeit der Uhr, Standard 2000-01-01; die MOS 3.20 zeigt das Jahr ohne Jahrhundert), `cmos=configured\|blank` (Standard `configured`: BASIC, DFS, MODE 7 wie ein neuer Master; `blank` leeres CMOS-RAM). Disketten: `--disk` nimmt SSD/DSD (DFS), beim Master auch ADFS-Abbilder `.adf`/`.adl`; Shift+BREAK bootet. Bänder: `--tape` UEF (auch gzip) oder WAV; mit einem Disketten-Dateisystem zuerst `*TAPE`. Tasten: F1–F9 = f1–f9, F10 = f0, Pause = BREAK, Ende = COPY, Rücktaste = DELETE, linke Alt = SHIFT LOCK; der Ziffernblock ist der des Master (beim B/B+ tippen Ziffern, `-`, `/`, `.` und Enter die Haupttasten). Das CMOS-RAM bleibt nur im Savestate erhalten |
| Atari 2600 | `port1`/`port2=joystick\|paddles\|keypad\|driving\|none`, `tv=color\|bw`, `left`/`right=b\|a` (Difficulty), `bank=…` (Bankswitching erzwingen: `2k`, `4k`, `f8`, `f6`, `f4`, `f8sc`, `f6sc`, `f4sc`, `fa`, `fe`, `e0`, `e7`, `3f`, `dpc`) |
| ZX81 | `ram=16k\|1k\|2k` (Standard 16k), `traps=on\|off` (LOAD/SAVE der .P-Datei im Bandschacht über ROM-Traps) |
| ZX Spectrum | `traps=on\|off` (Standard on: `LOAD ""` kopiert Standardblöcke direkt aus TAP/TZX; off spielt das Band in Echtzeit), `autostart=on` (mit Band: tippt `LOAD ""` bzw. wählt im 128K-Menü den Tape Loader), `joystick=kempston\|sinclair1\|sinclair2\|cursor\|none` (Standard kempston), `mouse=kempston\|none`, `issue=3\|2` (Platinen-Ausgabe: EAR-Rückkopplung in Port $FE Bit 6), `multiface=on` (Multiface 128; roter Knopf = Bedienfeld-Taste MULTIFACE), `if1=on` (Interface 1 mit `microdrives=1..8`, Standard 2; Cartridges als MDR), `roms=stub` |
| CPC | `crtc=0\|1\|2` (Standard 464: 0, sonst 1), `dos=amsdos\|parados\|none`, `joy1=joystick\|amx\|none`, `joy2=joystick\|none` |
| Amiga | `kickstart=1.3\|1.2\|2.0\|3.0\|3.1` (Standard 1.3, A500+ 2.0, A1200 3.1), `chip=256k\|512k\|1m\|2m` (Chip-RAM; Standard A500 512k, A1000 256k, A2000 und A500+ 1m; 2m braucht den ECS-Agnus), `chipset=ocs\|ecs\|aga` (Standard je Modell; `agnus=ocs\|ecs` und `denise=ocs\|ecs` wählen die Chips einzeln, z. B. A500 Rev 6A mit ECS-Agnus und OCS-Denise: `agnus=ecs`), `slow=512k\|0` (Trapdoor-Erweiterung, Standard A500 512 KB, sonst 0), `fast=0\|512k\|1m\|2m\|4m\|8m` (Zorro-II-Fast-RAM per Autoconfig, Standard 0), `drives=1..4` (DF0:–DF3:, Standard 1), `drivetype=dd\|hd` (HD-Laufwerke für 1,76-MB-ADFs), `port0=mouse\|joystick\|none` (Standard Maus), `port1=joystick\|mouse\|none` (Standard Joystick), `serial=none\|loopback` (TXD mit RXD verbunden), `wcs=rom\|disk` (A1000: Kickstart vorgeladen oder per Bootstrap-ROM von der Kickstart-Diskette laden) |

`drive8=virtual` bedient Laufwerk 8 auf Protokollebene (schnell, nur
KERNAL-LOAD/SAVE), die anderen Werte emulieren das echte Laufwerk mit eigener
CPU (nötig für Schnelllader und Kopierschutz). Ein Ordner kann als virtuelle
Diskette dienen (`--disk ./ordner`).

Auch das virtuelle Laufwerk überträgt jedes Byte im Takt der seriellen
Routinen des KERNALs (wie eine echte 1541, gut 400 Byte/s). Mit
`--option fastload=on` (C64, zusammen mit `drive8=virtual`) fängt die
Maschine diese Routinen ab (TALK, LISTEN, SECOND, TKSA, CIOUT, ACPTR,
UNTLK, UNLSN) und reicht die Bytes direkt an das virtuelle Laufwerk:
LOAD, SAVE, OPEN/GET#/PRINT# und der Befehlskanal brauchen keine Buszeit
mehr, Meldungen und der Status ST bleiben wie gewohnt. 100 Blöcke laden
in gut 2 statt 43 Sekunden (den Rest braucht die LOAD-Schleife des KERNALs
selbst). Das gilt nur mit dem Original-KERNAL (nicht mit JiffyDOS o. ä.)
und nicht für Schnelllader, die den Bus selbst bedienen.

## 5. Desktop-Frontend `mimic-desktop`

```bash
cargo run --release -p mimic-desktop -- --machine c64
cargo run --release -p mimic-desktop -- --machine c64 --disk spiel.d64 --autostart
cargo run --release -p mimic-desktop -- --machine vic20 --tape spiel.tap
cargo run --release -p mimic-desktop -- --machine atari8 --disk spiel.atr
cargo run --release -p mimic-desktop -- --machine atari8 --model 130xe --disk spiel.atr
cargo run --release -p mimic-desktop -- --machine atari8 --model 800 --option port3=joystick --cart spiel.car
cargo run --release -p mimic-desktop -- --machine snes --cart spiel.sfc
cargo run --release -p mimic-desktop -- --machine nes --cart spiel.nes
cargo run --release -p mimic-desktop -- --machine nes --videoformat pal --cart spiel.nes --option port2=zapper
cargo run --release -p mimic-desktop -- --machine coleco --cart spiel.col
cargo run --release -p mimic-desktop -- --machine coleco --videoformat pal --cart spiel.rom --option port1=roller
cargo run --release -p mimic-desktop -- --machine sega8 --cart spiel.sg
cargo run --release -p mimic-desktop -- --machine megadrive --cart spiel.md   # Spielstände in spiel.srm daneben
cargo run --release -p mimic-desktop -- --machine gameboy --cart spiel.gb   # Game Boy; Batterie-RAM in spiel.srm daneben
cargo run --release -p mimic-desktop -- --machine channelf --cart spiel.bin   # Saba Videoplay; Cursortasten = Steuerknüppel, Leertaste/S drücken, W ziehen, Q/E drehen, 1–4 die Konsolentasten; Module als rohes ROM-Image (`.bin`/`.chf`): bis 8 KB (Originalmodule, auch Maze, Hangman, Schach), 256 KB (Multimodul) oder Homebrew für das „Saba Module" bis 126 KB (flaches ROM ab `$0800`, Timer auf den Ports `$08`–`$0B`, Bankumschaltung auf Port `$0C`), z. B. die Demo „TRSI Channel T"
cargo run --release -p mimic-desktop -- --machine max80 --disk ldos.dsk   # Lobo MAX-80; weitere --disk füllen die Laufwerke 1 bis 3
cargo run --release -p mimic-desktop -- --machine ql   # Sinclair QL; F1 drücken, dann SuperBASIC
cargo run --release -p mimic-desktop -- --machine sega8 --model sc3000 --cart basic.sc --tape programm.wav
cargo run --release -p mimic-desktop -- --machine msx --cart spiel.rom
cargo run --release -p mimic-desktop -- --machine msx --videoformat ntsc --cart spiel.rom --option mapper1=konami
cargo run --release -p mimic-desktop -- --machine kc85
cargo run --release -p mimic-desktop -- --machine kc85 --model 3 --tape spiel.kcc
cargo run --release -p mimic-desktop -- --machine kc85 --option slot8=m026
cargo run --release -p mimic-desktop -- --machine kc85 --option d004=on --disk microdos.img
cargo run --release -p mimic-desktop -- --machine atari2600 --cart spiel.a26
cargo run --release -p mimic-desktop -- --machine atari2600 --videoformat pal --cart spiel.bin --option port1=paddles
cargo run --release -p mimic-desktop -- --machine cpc --disk spiel.dsk
cargo run --release -p mimic-desktop -- --machine cpc --model 464 --tape spiel.cdt
cargo run --release -p mimic-desktop -- --machine zx81 --tape programm.p
cargo run --release -p mimic-desktop -- --machine spectrum --tape spiel.tzx --autostart
cargo run --release -p mimic-desktop -- --machine spectrum --model 128k --prg spiel.z80
cargo run --release -p mimic-desktop -- --machine spectrum --option if1=on --option multiface=on --disk cartridge.mdr
cargo run --release -p mimic-desktop -- --machine amiga --disk workbench13.adf
cargo run --release -p mimic-desktop -- --machine amiga --disk demo-a.adf --disk demo-b.adf
cargo run --release -p mimic-desktop -- --machine amiga --option drives=2 --disk demo-a.adf --disk demo-b.adf
cargo run --release -p mimic-desktop -- --machine amiga --model 2000 --option fast=8m --disk spiel.dms
cargo run --release -p mimic-desktop -- --machine amiga --option kickstart=3.1 --option drivetype=hd --disk gross.adf
cargo run --release -p mimic-desktop -- --machine amiga --model 1200 --disk festplatte.hdf
```

Amiga 1200: Festplattenabbilder (`.hdf`) kommen an den IDE-Anschluss
(Laufwerk 0, ein zweites `.hdf` an Laufwerk 1). Erkannt werden ganze
Festplatten mit Rigid Disk Block (von HDToolBox oder WinUAE) und einzelne
Partitionen ohne RDB (WinUAEs „Hardfile“); eine Partition bekommt einen
virtuellen RDB davor und heißt DH0:. Kickstart bootet davon, wenn das
Dateisystem im ROM steckt (OFS/FFS, `DOS\0` bis `DOS\7`); PFS oder SFS brauchen
einen RDB mit dem Dateisystem darin. Auch ein ADF lässt sich als `.hdf`
umbenannt von der Festplatte booten. Schreibzugriffe gehen wie bei Disketten in
die Overlay-Datei, bis sie übernommen werden.

Amiga 1200, PCMCIA: `--cart karte.img` steckt eine SRAM-Speicherkarte (bis
4 MB, das Abbild ist ihr Speicher) in den PCMCIA-Schacht. Eine leere Karte
nimmt Kickstart beim Start als Fast RAM; ein Abbild mit AmigaDOS-Dateisystem
(etwa ein ADF) wird zur Karten-Diskette CC0: und bootet ohne Diskette. Bringt
das Abbild eine eigene Karteninformation mit (von PrepCard, an seinem Anfang),
gilt diese. Was auf die Karte geschrieben wird, geht beim Übernehmen bzw.
Auswerfen ins Abbild zurück.

EasyFlash (C64, C128): Was ein Programm ins Flash des Moduls schreibt (seine
Einstellungen, Spielstände), bleibt zunächst im Speicher und ist beim nächsten
Start weg. Mit `--cart-write` (Profil: `media: { cart_write: true }`) kommt es
von selbst in die CRT-Datei, eine knappe halbe Sekunde nach dem Schreiben und
beim Beenden; die Statuszeile meldet es. Ohne die Option sichert der
Speichern-Knopf des Modul-Schachts in der Seitenleiste. Gesichert werden die
Bänke, die die CRT-Datei enthält.

Wichtige Optionen: `--machine`, `--model`, `--prg`, `--disk`, `--tape`,
`--cart`, `--cart-write`, `--autostart`, `--rom-dir`, `--option KEY=WERT`,
`--crt PROFIL` (Monitor, Standard: der der Maschine), `--glass STÄRKE` und
`--glass-camera N` (spiegelndes Röhrenglas, siehe Monitorprofile), `--scale N`,
`--debug [ADR]`, `--preview [ADR]`, `--vice [ADR]` (siehe unten).
`--help` zeigt alles.

**Tastatur.** Die Tasten liegen nach **Position** auf einer PC-Tastatur
(US-Belegung), nicht nach Aufdruck:

- C64: Esc = RUN/STOP, Tab = CTRL, linke Strg = C=, Einfg = £, Entf = ↑,
  Bild↑ = RESTORE, Pos1 = CLR/HOME, F2/F4/F6/F8 = Shift+F1/F3/F5/F7.
- Atari: `< >` auf `- =`, `- =` auf `[ ]`, `+ *` auf `' \`, rechte Alt =
  Atari-Taste, Pfeile = CONTROL + `- = + *`; F2 START, F3 SELECT, F4 OPTION,
  F5 RESET, F6 HELP, F7/Pause BREAK.
- Atari 2600: F1 SELECT, F2 RESET (beide solange gedrückt), F3 Farbe/Schwarzweiß,
  F4/F5 Difficulty links/rechts A/B (jeweils umschalten). Keypads
  (`port1=keypad`, `port2`): links `1 2 3 / Q W E / A S D / Z X C`, rechts
  `8 9 0 / I O P / K L ; / , . /` (US-Positionen).
- SNES: Steuerkreuz auf den Cursortasten, `Z` = B (auch Leertaste), `X` = A,
  `A` = Y, `S` = X, `Q` = L, `W` = R, rechte Umschalttaste = Select, Enter =
  Start; am Gamepad Süd = B, Ost = A, West = Y, Nord = X, Schultertasten = L/R.
- NES: Steuerkreuz von Controller 1 auf den Cursortasten, Leertaste und `X` =
  A, `Z` = B, rechte Umschalttaste = Select, Enter = Start; am Gamepad
  Süd = A, Ost = B, Select und Start.
- ColecoVision: Keypad von Controller 1 auf der Ziffernreihe (`1`–`9`, `0`,
  `-` = `*`, `=` = `#`, `[` `]` = lila und blauer Knopf des Super Action
  Controllers, `X` = rechter Feuerknopf), Keypad von Controller 2 auf dem
  Ziffernblock (`*` und `/` = `*` und `#`, `+` = rechter Feuerknopf);
  Joystick 1 auf den Cursortasten, Leertaste = linker Feuerknopf.
- SG-1000: Pad 1 auf den Cursortasten, Leertaste = TL; PAUSE im Konsolen-Panel.
  Master System: dazu Enter = PAUSE (Game Gear: START), F6 = RESET-Knopf (nur `sms`).
  SC-3000 (nach Position, Satzzeichen wie auf der japanischen Tastatur: `@` und
  `[` rechts neben P, `:` und `]` rechts neben L): Pos1 = HOME CLR, Rücktaste,
  Entf und Einfg = INS DEL, Esc = BREAK, Alt = GRAPH, Strg = CTRL, Tab = FUNC,
  Feststelltaste = ENG DIER'S, Ende = π, F5 = RESET-Taste (NMI). Die Cursortasten
  sind zunächst Pad 1 (JOY KEYS im Panel auf NUMPAD oder OFF stellt sie auf die
  Tastatur).
- MSX (internationale Tastatur, nach Position): linke Alt = GRAPH, rechte Alt
  = CODE, Feststelltaste = CAPS, Ende = STOP (Strg+Ende = CTRL+STOP, bricht
  BASIC-Programme ab), Bild↑ = SELECT, Bild↓ = Akzenttaste, Pos1 = HOME,
  Einfg/Entf = INS/DEL, F1–F5 (mit Umschalt F6–F10); der Ziffernblock
  bleibt der Joystick, die Cursortasten sind die des MSX.
- KC85 (nach Position): `^` auf `=`, `:` auf `;`, `+` auf `'`, `_` auf `\`;
  Esc = BRK, Tab oder Pause = STOP, Pos1 = HOME (mit Umschalt CLS), Ende =
  CLR, Einfg = INS, Rücktaste und Entf = DEL, Feststelltaste = SHIFT LOCK,
  F1–F6 (mit Umschalt F7–FC), Enter = ENTER, die Cursortasten sind die des KC.
- CPC: `- ^` auf `- =`, `@ [` auf `[ ]`, `: ;` auf `; '`, `]` auf `\`,
  Rücktaste = DEL, Entf = CLR, linke Alt = COPY, Ziffernblock und F1–F10 =
  Funktionstasten f0–f9 und f., Ziffernblock-Enter = ENTER.
- Amiga: linke/rechte Windows-Taste = linke/rechte Amiga-Taste, Alt = Alt,
  beide Strg = CTRL, Einfg = HELP, Entf = DEL, Num-Taste und Rollen = `(`
  und `)` des Ziffernblocks, F1–F10 = F1–F10. **Strg + Win + Win** (beide
  Amiga-Tasten) ist der Reset der echten Tastatur.

**Konsolen-Panel:** Links neben dem Bild zeigt ein Panel die Tasten und
Schalter des Gehäuses untereinander (POWER, RESET, beim Atari 2600 die Konsolenschalter, beim 800XL
START/SELECT/OPTION, beim C64/VIC-20 RESTORE, beim C128 auch 40/80 und CAPS
LOCK). Eine Taste ist gedrückt, solange die Maustaste gehalten wird; ein Klick
auf eine Schalterstellung stellt den Schalter um. Ganz oben steht
**PAUSE**: ein Klick hält die ganze Maschine an, der nächste lässt sie
weiterlaufen; der Knopf leuchtet, solange die Maschine steht (auch wenn ein
Debugger sie hält), die Titelleiste zeigt die Stelle. Für einen
angeschlossenen Debugger ist das dasselbe wie `pause`/`resume`. Shift+Alt+←
oder ein Klick auf den schmalen Griff am Rand klappt das Panel auf und zu
(das Medien-Panel rechts mit Shift+Alt+→; dort steht hinter Mount/Eject bei
Laufwerken, deren Diskette die Maschine starten kann – Laufwerk 8 von C64,
C128, VIC-20 und C16/Plus/4, Beta-Disk-Laufwerk A am Spectrum, Laufwerk A des
IMSAI –, die Checkbox **Autostart**: gesetzt, wird eine eingelegte Diskette ohne
Reset aus dem laufenden System geladen und gestartet wie mit `--autostart`;
die Befehle werden getippt, die Maschine sollte am BASIC-Prompt stehen),
`--no-panel` startet es
zugeklappt. Unter den Eingabeschaltern stehen die **Overlays** zum Debuggen
als OFF/ON-Schalter: BEAM (Strahlposition), RASTER LINES (jede 8. Rasterzeile
gestrichelt, jede 32. mit Nummer) und die der Maschine, etwa VIC-II SPRITES
(Rahmen mit Nummer um jedes Sprite), VIC-II SPRITE BOUNDS (eng um die
wirklich gesetzten Pixel) und VIC-II BAD LINES; enge SPRITE BOUNDS auch bei
NES, SNES und TMS9918/V9938 (ColecoVision, TI-99/4A, MSX), TIA OBJECTS beim
2600 (Player, Missiles, Ball); die Sprite-Rahmen des Amiga liegen schon eng um
die gezeigten Pixel. Dieselben, die der
Debugger mit `overlay_set` und die Vorschau zeigen. Sie liegen über dem Bild,
nicht in Bildschirmfotos. Dieselben Tasten und Schalter
hat der Browser-Viewer (ohne PAUSE); der Debugger bedient sie mit
`controls`/`set_control` (`polydbg panel`).

**Disketten wechseln:** `--disk` lässt sich mehrfach angeben. Die
Disketten kommen der Reihe nach in die Laufwerke (Amiga: DF0:, DF1: … mit
`--option drives=N`); die übrigen bilden eine Wechselliste für das erste
Laufwerk. **Strg+D** legt die nächste Diskette dieser Liste ein, und eine
Image-Datei, die man auf das Fenster zieht, landet ebenfalls im ersten
Laufwerk. Wie von Hand bleibt das Laufwerk dabei etwa zwei Sekunden leer,
bevor die neue Diskette hineinkommt: Programme, die das Laufwerk nur ab und
zu abfragen (Desert Dream etwa einmal pro Sekunde), bemerken den Wechsel
nur, wenn sie es einmal leer vorfinden. Die Titelleiste zeigt, welche
Diskette gerade drin ist; gibt es keine weitere Diskette in der Liste, sagt
sie das. Beispiel
für eine Demo mit zwei Disketten und einem Laufwerk:
`--disk demo-a.adf --disk demo-b.adf`, dann Strg+D, wenn die Demo nach
Disk B fragt. Im Debugger geht dasselbe mit `insert_media`.

**Statuszeile:** Strg+Leertaste blendet unter dem Bild eine Statuszeile
ein (`--footer` startet mit ihr). Links sitzt ein **Geschwindigkeitsregler**:
ein Klick auf eine Stufe oder Ziehen des Knopfs stellt -4x bis 10x ein: 1x
ist Echtzeit, 2x bis 10x das Vielfache davon, -2x, -3x und -4x die halbe,
drittel und viertel Geschwindigkeit (ist der Rechner zu langsam für eine
Stufe, läuft die Emulation so schnell sie kann). Die letzte Stufe ist
**warp**: so schnell, wie der Rechner kann; die Maschine rechnet dabei
unverändert genau, lässt aber die Bilder weg, die niemand sieht
(`--speed warp` startet so; C64, C128, Amiga und Atari 8-Bit sparen
dabei auch das Zeichnen selbst). Abseits von 1x
ist der Ton stumm. Bei 1x läuft die Emulation, solange ein
Diskettenlaufwerk arbeitet (LED oder Motor, z. B. beim LOAD) und die Maschine
seit einer Sekunde keinen Ton ausgibt, so schnell sie kann und stumm, wie VICE
beim Autostart (Musik, die während des Ladens einer Demo spielt, läuft also
normal weiter); die Statuszeile zeigt dann
„warp: loading“. `--warp-load off` schaltet das ab. Dahinter folgen die emulierte Zeit seit dem Einschalten
(`m:ss.t`) mit der Bildnummer (dieselbe, die der Debugger in `beam` meldet),
die Mausposition, die Joystick-Richtungen und der Zustand der Laufwerke.

**Weitere Tasten:** F12 wechselt zwischen den Bildschirmen einer Maschine
(C128: VIC und VDC). Datasette/Kassette: die Knöpfe ▶ (Play), ● (Rec),
■ (Stop) und ◀◀ (Rew) in der Zeile des Bandschachts im Medien-Panel
(Shift+Alt+→); F9–F11 sind keine Hotkeys, sie gehen an die Maschine.
**Ctrl+R** (gedrückt halten) spult zurück: die Maschine läuft
mit doppelter Geschwindigkeit rückwärts durch die letzten Bilder im
Speicher (`--rewind-mb N`, Standard 128 MB, 0 = aus) und läuft beim
Loslassen von dort weiter.

**Cheats:** `--cheat DATEI` lädt eine Cheat-Datei (`.toml`, POKE-Liste
`.pokes`/`.bas`, VICE-Monitorbefehle `.mon`, Adresse/Wert-Codes `.txt`),
`--cheats ORDNER` die Cheat-Datenbank (`ORDNER/<maschine>/<crc32>.toml`
gilt automatisch für eingelegte Images, auch beim Disk-Wechsel; Standard
`EMU_CHEATS_DIR` oder `./cheats`). Das Konsolen-Panel zeigt jeden Cheat
als Schalter OFF/ON.

**Joystick:** Erster Gamepad und eine Tastatur-Belegung (beim C64/C128
Port 2, bei VIC-20, C16/Plus/4, Atari und CPC Port 1). Welche Tasten den
Joystick spielen, stellt der Schalter **JOY KEYS** im Konsolen-Panel um
(oder `--joykeys`): **CURSOR** = Cursortasten, Leertaste = Feuer (Standard
beim Atari 2600, bei der ColecoVision, beim NES und beim SNES, die keine Tastatur haben), **NUMPAD** = Ziffernblock 8/2/4/6,
Feuer 0 oder rechte Strg (Standard bei den Computern), **OFF** = nur Gamepad
(Standard beim CPC, dessen Ziffernblock die Funktionstasten sind). Bei CURSOR
spielen die Cursortasten und die Leertaste den Joystick statt zu tippen.
**PAD FIRE** wählt die Gamepad-Taste für Feuer (SOUTH = A beim Xbox-Pad,
EAST, WEST, NORTH), **SAVE MAPPING** speichert JOY KEYS, JOY PORT und PAD
FIRE für die Maschine (`%APPDATA%\mimic\input\<maschine>.toml`); beim
nächsten Start gilt die gespeicherte Belegung. `--input DATEI.toml` lädt
eine andere Belegung (`[[joystick]]`-Tabellen wie gespeichert).

**Lightpen:** `--option port1=lightpen` (C64/C128, Atari 8-bit: `portN`),
`port0=lightpen` (Amiga), `expansion=lightpen` (CPC): Der Mauszeiger über
dem Bild zielt, die linke Maustaste ist der Knopf (kein Einfangen); ebenso
Zapper (NES) und Super Scope (SNES).

**Maus/Paddles:** Mit `--option port1=mouse1351` (oder `paddles`, beim
Atari 2600 auch `driving`, jeweils auch `port2`) bzw. beim CPC
`--option joy1=amx` fängt ein Klick ins Fenster die Maus ein; die mittlere
Maustaste gibt sie frei. Beim 2600 dreht die Maus Paddle 0 bzw. das Lenkrad.
Bei der ColecoVision (`port1=superaction`, `driving`, `roller`) dreht die
Maus den Speed Roller (senkrecht), das Lenkrad (waagrecht, linke Taste =
Gas) bzw. den Trackball (beide Achsen, Tasten = Feuerknöpfe); beim
Driving Module lenken auch die Joystick-Richtungen, oben ist Gas.
Beim Amiga steckt die Maus von Haus aus in Port 0 (Klick ins Fenster fängt
sie ein, mittlere Taste gibt sie frei), der Joystick in Port 1.

**Amiga.** Ohne Diskette zeigt die Kickstart den „Insert disk“-Bildschirm;
eine ADF in DF0: (`--disk`) bootet. Workbench 1.3 braucht von Diskette
etwa drei Minuten emulierte Zeit bis zum Workbench-Bildschirm. Der Ton ist Stereo (Paula, Kanäle 0/3 links,
1/2 rechts) mit dem festen Tiefpass des A500 und dem LED-Filter (Butterworth
zweiter Ordnung, etwa 3,3 kHz), solange die Power-LED-Leitung ihn einschaltet.
Interlace-Bilder (Workbench mit LACE) werden aus beiden Halbbildern
zusammengesetzt („weave“); `--deinterlace bob` verdoppelt stattdessen die
Zeilen des aktuellen Halbbilds (kein Kammeffekt bei Bewegung, flimmert),
**Strg+I** schaltet zur Laufzeit um. Der Preview-Stream liefert ebenfalls
zusammengesetzte Vollbilder.

Modelle (`--model`): `500` (Standard), `1000` (256 KB Chip-RAM, Kickstart im
„Writable Control Store“; mit `--option wcs=disk` und dem Bootstrap-ROM
lädt sie das ROM wie das Original von der Kickstart-Diskette in DF0:) und
`2000` (1 MB Chip-RAM); jeweils auch mit `--videoformat ntsc`. Speicher über
`--option chip=`, `slow=`, `fast=` (Fast-RAM meldet sich wie eine
Zorro-II-Karte per Autoconfig, Kickstart 1.2 und neuer finden es).

`EMU_DESKTOP_DEBUG=1` gibt alle 5 Sekunden Bild- und Audio-Statistik aus.

### Text einfügen (BASIC-Listings)

**Strg+V** gibt den Text aus der Zwischenablage in die Maschine ein. Das
geht in jedem Programm, das Tasten liest, also im BASIC-Editor genauso wie
unter Simons' BASIC oder TSB. Zeilenenden werden zu RETURN, Zeichen ohne
Taste werden ausgelassen. Währenddessen läuft die Maschine im Warp
(ohne Ton), die Fußzeile zeigt, wie viele Zeichen noch warten.

Wo das Betriebssystem einen Tastaturpuffer hat, landet der Text direkt
darin und kommt so schnell an, wie das System ihn liest – nicht in
Tippgeschwindigkeit: C64, VIC-20, PET, C16/Plus/4, C128, MSX, BBC Micro,
Atari 8-Bit, Apple II und KC85. Am schnellsten sind BBC und MSX (über hundert-
bzw. rund sechzigmal schneller als getippt), C64 und VIC-20 etwa
fünfundzwanzigmal; Atari und Apple II nehmen nur ein Zeichen pro Bild an
(drei- bis viermal schneller), und die PET-Modelle mit BASIC 1.0 und 2.0
zeigen von sich aus nur etwa 40 Zeichen pro Sekunde an; das KC85 hat
keinen Puffer, sondern einen Platz für eine Taste (ein Zeichen pro Bild,
sechs- bis siebenmal schneller). Auf den übrigen
Maschinen (CPC, TRS-80, Spectrum, TI-99/4A, MEGA65) und während
einer Eingabeaufzeichnung wird der Text weiterhin Zeile für Zeile über
die Tastatur getippt.
**Strg+Umschalt+V** bricht ab; im Konsolen-Panel gibt es dafür den Knopf
PASTE.

Möglich bei C64, VIC-20, PET, C16/Plus/4, C128, MEGA65, Atari 8-Bit, CPC,
TRS-80, Spectrum 128K/+2, Apple II, BBC Micro, MSX, TI-99/4A und KC85. Nicht beim
ZX81 und Spectrum 48K: dort gibt eine Taste ein ganzes Schlüsselwort ein.

Die Maschine muss am Prompt stehen und Zeit für jede Zeile haben; das
Tippen sieht nicht nach, ob sie bereit ist. Ist sie länger beschäftigt
(etwa der TRS-80 bei `MEMORY SIZE?`), gehen Zeichen verloren.

## 6. Kommandozeilen-Frontend `mimic-headless`

Ohne Fenster und Ton – für Skripte, CI und als Debug-Server.

```bash
# 300 Bilder laufen lassen und das letzte als PNG speichern
cargo run --release -p mimic-headless -- --machine c64 \
    --prg demo.prg --frames 300 --snapshot out.png

# C128 im 80-Zeichen-Modus, Bild des VDC
cargo run --release -p mimic-headless -- --machine c128 --option display=80 \
    --frames 600 --screen vdc --snapshot c128.png

# Amiga 500: Kickstart 1.3 bis zum Insert-Disk-Bildschirm
cargo run --release -p mimic-headless -- --machine amiga \
    --frames 400 --snapshot amiga.png

# Bild durch ein Monitorprofil, Ton als WAV, Savestate schreiben
cargo run --release -p mimic-headless -- --machine cpc \
    --frames 150 --crt ctm644 --snapshot cpc.png --wav cpc.wav --save-state cpc.state
```

| Option | Bedeutung |
| --- | --- |
| `--frames N` | Bilder (Felder) emulieren, Standard 1 |
| `--snapshot F.png`, `--snapshot-every N` | letztes Bild bzw. jedes N-te speichern |
| `--screen vic\|vdc` | welcher Bildschirm (C128) |
| `--crt PROFIL[:N]` | Snapshot durch ein Monitorprofil, N Pixelzeilen pro Rasterzeile |
| `--wav F.wav` | Ton des Laufs als 16-Bit-PCM |
| `--load-state F`, `--save-state F` | Savestate laden/schreiben |
| `--debug [ADR]` | Debug-Server statt Bilder laufen lassen (Standard `127.0.0.1:6510`) |
| `--preview [ADR]` | Live-Preview (Standard `127.0.0.1:6580`), schließt `--debug` ein |
| `--vice [ADR]` | VICE-Binary-Monitor (Standard `127.0.0.1:6502`), schließt `--debug` ein |
| `--run` | mit `--debug`: gleich laufen statt angehalten starten |
| `--no-realtime` | mit `--debug`: so schnell wie möglich |

Text tippen lassen (ein Listing aus einer Datei, danach `run`):

```bash
cargo run --release -p mimic-headless -- --machine c64 \
    --type-file listing.bas --type 'run\n' --type-at 150 \
    --frames 1500 --snapshot out.png
```

`--type TEXT` (`\n` = RETURN) und `--type-file DATEI` lassen sich mischen
und wiederholen; `--type-at N` wartet N Bilder, bis die Maschine gebootet
hat. Mit `--debug` wird der Text getippt, sobald die Maschine läuft.

## 7. Medien: Disketten, Bänder, Module, Programme

| Art | Formate | Frontend-Option |
| --- | --- | --- |
| Diskette (mehrfach: weitere Laufwerke, Rest per Strg+D) | D64, D71, D81, G64, D80/D82 (PET), ATR (Atari), DSK/EDSK (CPC), ADF (Amiga: DD 880 KB, HD 1,76 MB mit `--option drivetype=hd`; wird beim Einlegen in MFM-Spuren gewandelt und beim Zurückschreiben wieder zur ADF), extended ADF (`UAE-1ADF`/`UAE--ADF` mit Rohspuren, die bitgenau erhalten und zurückgeschrieben werden), DMS (DISK-Masher-Archiv, wird beim Einlegen entpackt, nur lesen), SSD/DSD (BBC-DFS), ADF/ADL (BBC-Master-ADFS); ein **Ordner** als virtuelle Diskette | `--disk` |
| Band | TAP (Commodore), CAS (Atari), CDT/TZX (CPC), KC-TAP `.tap` und KCC (KC85: `LOAD` startet den Motor; nur Wiedergabe), P/81 (ZX81: der Programmspeicher ab $4009, geladen und gesichert über ROM-Traps mit `LOAD ""`/`SAVE "NAME"`), TAP/TZX (ZX Spectrum: `LOAD ""` drückt PLAY; mit `traps=on` werden Standardblöcke direkt kopiert, Turbo- und Sonderblöcke laufen in Echtzeit; TZX-Stoppblöcke halten das Band an), UEF/WAV (BBC Micro: der Motor schaltet über die MOS, Einlegen drückt PLAY); eine PRG wird beim Einlegen in das Bandformat der Maschine aufgenommen | `--tape` |
| Snapshot | ZX Spectrum: SNA (48K, 128K) und Z80 (Version 1–3; 48K/128K/+2) — wird beim nächsten Befehl geladen | `--prg` |
| Microdrive | ZX Spectrum mit Interface 1: MDR-Cartridges (254 Sektoren, Schreibschutzbyte), Schacht „microdrive 1“ … | `--disk` |
| Modul | CRT (C64/C128), Roh-Dumps VIC-20 und C16/Plus/4, CAR bzw. 8/16-KB-ROM (Atari), Roh-Dumps `.a26`/`.bin` 2 KB–512 KB (Atari 2600; Bankswitching wird erkannt, auch DPC von Pitfall II mit 10 240 oder 10 495 Bytes), `.col`/`.rom`/`.bin` bis 32 KB oder MegaCart 64 KB–1 MB (ColecoVision), `.rom` bis 64 KB oder MegaROM bis 2 MB mit Konami-, Konami-SCC- (mit SCC-Ton), ASCII-8- oder ASCII-16-Umschaltung, auch mit Batterie-RAM (MSX), iNES/NES 2.0 `.nes` mit Mapper 0–4 (NROM, MMC1, UxROM, CNROM, MMC3), SNES `.sfc`/`.smc` (LoROM, HiROM, ExHiROM, mit oder ohne Kopierer-Header; noch ohne Koprozessoren) | `--cart` |
| Programm | PRG, T64, XEX | `--prg` |
| Blockmedium (Ultimate 64: SD-Karte, USB-Sticks; MEGA65: SD-Karte) | ein Image (FAT, wie es die Firmware liest) oder ein Ordner, der als FAT32-Laufwerk erscheint und zurückgeschrieben wird (Abschnitt 7c) | `--sd`, `--usb` (bis zu 3) |

Images werden standardmäßig über einen **Copy-on-Write-Overlay** geöffnet: das
Original bleibt unverändert, bis Änderungen ausdrücklich zurückgeschrieben
werden (`flush_media` im Debugger). Beim CPC 664/6128 werden Disketten an
Laufwerk A und B angeboten; auf dem 464 gibt es nur Kassette. Auf dem
664/6128 schaltet `|TAPE` (in BASIC) auf Kassette um.

## 7a. Echte Hardware: Greaseweazle und ZoomFloppy

Optional, nur in `mimic-headless` und nur mit Cargo-Features gebaut (ohne
sie ändert sich am normalen Build nichts):

```bash
cargo build --release -p mimic-headless --features greaseweazle   # Flux-Leser
cargo build --release -p mimic-headless --features opencbm        # echte 1541/1571/1581
cargo build --release -p mimic-headless --features real-hardware  # beides
```

**Greaseweazle** (USB, erscheint als serielle Schnittstelle: unter Windows
ein COM-Port, im Geräte-Manager unter „Anschlüsse“; Linux `/dev/ttyACM0`,
Benutzer in der Gruppe `dialout`). Kein Treiber nötig (USB-CDC); die
Firmware muss Version 1.x sein (sonst mit den Greaseweazle-Tools `gw update`).
Eine Diskette wird ganz gelesen und als Image geschrieben, das Format kommt
aus der Dateiendung:

```powershell
mimic-headless --import-flux spiel.d64 --gw-port COM5           # 1541, 5,25"-Laufwerk
mimic-headless --import-flux spiel.g64 --gw-port COM5           # 1541 mit Rohspuren (Kopierschutz, defekte Sektoren)
mimic-headless --import-flux disk.d71 --gw-port COM5            # 1571, beide Seiten
mimic-headless --import-flux disk.d81 --gw-port COM5            # 1581, 3,5"-DD-Laufwerk
mimic-headless --import-flux workbench.adf --gw-port COM5       # Amiga DD (--gw-format amiga-hd für HD)
mimic-headless --import-flux dos.img --gw-port COM5             # PC/Atari ST (IBM-MFM, DD oder HD erkannt)
```

| Option | Bedeutung |
| --- | --- |
| `--gw-port PORT` | COM-Port bzw. Gerätedatei; `auto` (Standard) nimmt den einzigen gefundenen Greaseweazle (USB 1209:4d69) |
| `--gw-drive D` | `a` oder `b` am PC-Kabel mit Dreher (Standard `a`), `0`–`2` am Shugart-Bus |
| `--gw-format F` | `1541`, `1571`, `1581`, `amiga`, `amiga-hd`, `ibm`, `ibm-dd`, `ibm-hd`, `ibm360` |
| `--gw-tracks N` | Spuren (1541: 35/40/42) bzw. Zylinder (IBM) |
| `--gw-step S` | `auto` (Standard), `1` oder `2`: eine 40-Spur-Diskette (1541/1571/360K) im 80-Spur-Laufwerk (1,2 MB) braucht Doppelschritte; `auto` liest Zylinder 1 und sieht nach, welche Spur dort liegt |
| `--gw-revs N` | Umdrehungen pro Lesevorgang (Standard 2) |
| `--gw-retries N` | weitere Versuche für Spuren mit fehlenden Sektoren (Standard 3) |

Die Drehzahl wird aus den Indeximpulsen gemessen, also funktionieren 300-
und 360-U/min-Laufwerke. Fehlende Sektoren werden gemeldet; ein D64 bekommt
dann eine Fehlerbyte-Tabelle (20 = Header fehlt, 23 = Prüfsumme), ein G64
behält die rohen Spuren. Die 1541-Seite ist Kopf 0 (Unterseite) des
PC-Laufwerks.

**ZoomFloppy / XUM1541 über OpenCBM**: OpenCBM (0.4.99.104 oder neuer, unter
Windows die 64-Bit-Ausgabe passend zu mimic) muss installiert sein, der
ZoomFloppy-Treiber eingerichtet und `cbmctrl detect` muss das Laufwerk
finden. mimic lädt die Bibliothek erst zur Laufzeit: `opencbm.dll`
(Windows; im `PATH` oder neben `mimic-headless.exe`), `libopencbm.so.0`
(Linux), `libopencbm.dylib` (macOS) — oder den Pfad in `MIMIC_OPENCBM`.
Die Sektoren laufen über die DOS-Befehle des Laufwerks (`U1`/`U2`, `B-P`),
also ohne Schnelllader: eine 1541-Diskette braucht einige Minuten.

```powershell
mimic-headless --import-drive kopie.d64                 # Diskette in Laufwerk 8 als D64 (.d71/.d81 für 1571/1581)
mimic-headless --import-drive kopie.d64 --cbm-tracks 40 # 40-Spur-Diskette
mimic-headless --export-drive spiel.d64 --cbm-device 9  # Image auf die (formatierte) Diskette in Laufwerk 9 schreiben
mimic-headless --machine c64 --real-drive 8 --frames 600 --snapshot c64.png   # echte Diskette im emulierten Laufwerk 8
```

| Option | Bedeutung |
| --- | --- |
| `--real-drive N` | das echte Laufwerk N als Diskette im ersten emulierten Laufwerk; gelesen wird spurweise beim ersten Zugriff, Schreibzugriffe bleiben im Speicher |
| `--real-drive-write` | geänderte Sektoren werden auf die echte Diskette geschrieben |
| `--cbm-device N` | Laufwerksnummer für `--import-drive`/`--export-drive` (Standard 8) |
| `--cbm-adapter NAME` | OpenCBM-Adapter, z. B. `xum1541` (Standard: aus der OpenCBM-Konfiguration) |
| `--cbm-type T` | `1541`, `1570`, `1571`, `1581`, falls die Erkennung (`cbm_identify`) versagt |
| `--cbm-tracks N` | 35 oder 40 (D64) |

## 7b. Netzwerk und Ordner: Ultimate Command Interface und WiC64 (C64)

Zwei Erweiterungen bringen den C64 ins Netz. Sie greifen nie selbst auf den
Rechner zu: Netzwerk und Ordner stellt das Frontend bereit (Goldene Regel 10).

**Ultimate Command Interface (UCI)** – `--option uci=on`: die Register
`$DF1C–$DF1F` des Ultimate 64 / 1541 Ultimate II+ (Steuerung/Status,
Kommandodaten/Kennung `$C9`, Antwortdaten, Statustext wie `00,OK`).
Unterstützt werden die DOS-Targets 1 und 2 (Datei öffnen/lesen/schreiben/
suchen, FILE_INFO/FILE_STAT, löschen, umbenennen, kopieren, Verzeichnis
wechseln/anlegen/lesen, GET_PATH, GET_TIME), das Network-Target 3
(TCP/UDP-Sockets öffnen, lesen, schreiben, schließen, MAC/IP abfragen,
TCP-Listener) und vom Control-Target 4 nur IDENTIFY und GET_HWINFO. Die
Ultimate-Steuerbefehle (Mount, Reset, REU, Palette …) fehlen bewusst. Ein
Steckmodul bleibt nutzbar; nur die vier UCI-Register gehören dann dem UCI.

Die DOS-Targets arbeiten in einem Ordner des Rechners: `--uci-dir ORDNER`
(Standard `.mimic\ultimate` im Benutzerordner, also `%USERPROFILE%\.mimic\ultimate` bzw. `~/.mimic/ultimate`) ist die Wurzel `/`. Pfade können den Ordner nicht
verlassen (`..`, absolute Pfade, Laufwerksbuchstaben und symbolische Links
werden abgewiesen).

Das echte Ultimate zeigt SD-Karte und USB-Sticks als Verzeichnisse der
Wurzel (`/SD`, `/Usb0`, `/Usb1`, `/Flash`, `/Temp`). `--uci-mount NAME=ORDNER`
(mehrfach möglich) hängt einen Ordner des Rechners als `/NAME` ein, z. B.
`--uci-mount SD=D:\c64\sd --uci-mount Usb0=E:\`. Groß-/Kleinschreibung
spielt beim Namen keine Rolle; ein Mount verdeckt einen gleichnamigen
Unterordner von `--uci-dir`. Mountpunkte lassen sich nicht löschen oder
umbenennen, und Umbenennen zwischen zwei Mounts geht nicht (Kopieren schon).
Mit `--option uci=on` legt das Frontend alle diese Ordner gleich beim Start
an, sonst erst beim ersten Schreiben.

**SD2IEC** – `--option sd2iec=on` (Gerät 9, `--option sd2iec_device=4…30`)
oder `--option drive8=sd2iec` (statt Laufwerk 8): ein Massenspeicher am
seriellen Bus, dessen „SD-Karte“ ein Ordner des Rechners ist
(`--sd2iec-dir ORDNER`, Standard `.mimic\sd2iec` im Benutzerordner; wird
beim Start angelegt). Geladen wird im KERNAL-Tempo (keine Schnelllader).

- Verzeichnisse wie bei CMD-Laufwerken: `CD:NAME`, `CD//` (Wurzel),
  `CD:←` (zurück), `MD:NAME`, `RD:NAME`; Pfade im Dateinamen, z. B.
  `LOAD"//SPIELE/:ELITE",9`. Groß- und Kleinbuchstaben im Dateinamen
  erscheinen beide als normale C64-Buchstaben; Namen über 16 Zeichen als
  Kurzname (`PICQUI~1.D64`).
- Disk-Images (D64, D71, D81) hängt `CD:SPIEL.D64` ein, `CD:←` verlässt
  sie; `N:NEU.D64,ID` legt ein neues an. Ein Image im Medienschacht
  „sd2iec“ bleibt eingehängt, bis es ausgeworfen wird.
- Direktzugriff im eingehängten Image: `OPEN2,9,2,"#"`, `U1`/`U2`,
  `B-R`/`B-W`, `B-P`, `B-A`/`B-F`.
- REL-Dateien (Datensätze) im Ordner: `OPEN2,9,2,"DATEN,L,"+CHR$(länge)`,
  Positionieren mit `PRINT#15,"P"CHR$(96+2)CHR$(nr)CHR$(0)CHR$(1)`.
- Diskwechsel per Swap-Liste: eine Textdatei mit einem Image pro Zeile,
  aktiviert mit `PRINT#15,"XS:LISTE.LST"`. Die Tasten „SD2IEC NEXT“ und
  „SD2IEC PREV“ im Bedienfeld blättern (beide zusammen: zurück zum
  ersten). Ohne Liste nehmen die Tasten `AUTOSWAP.LST` aus dem aktuellen
  Verzeichnis; gibt es keine, legt „beide zusammen“ `AUTOSWAP.GEN` mit
  allen Images des Verzeichnisses an.
- Weitere Befehle: `S`, `R`, `C`, `I`, `UI`, `UJ`, `U0>`, `X`, `XE`, `XI`,
  `XD`, `XR` (Laufwerks-ROM-Datei für `M-R`), `X*`, `X?`. Ohne `XR`
  beantwortet `M-R` die üblichen Laufwerkserkennungen (1541, bei einem
  D71 1571, bei einem D81 1581).

**WiC64** – `--option userport=wic64`: der WLAN-Adapter am Userport
(PB0–PB7, PA2 als Richtung, PC2/FLAG2 als Handshake; eine Antwort beginnt
wie beim echten Gerät mit einem Bestätigungs-Handshake ohne Daten, auf den
das Programm mit einem Dummy-Zugriff auf `$DD01` antwortet), Firmware 2.x mit dem
Legacy-Protokoll (`W`) und Protokoll 2 (`R`, `E`). Befehle: HTTP-GET (auch
URL-kodiert), HTTP-POST, TCP öffnen/lesen/schreiben/schließen, IP, MAC,
SSID, RSSI, Uhrzeit und Zeitzone, Server, Firmware-Version, Statusmeldung,
Timeouts, Echo. `https:` meldet „nicht unterstützt“ (kein TLS im Build).
Über den Debugger lässt sich der WiC64 auch nachträglich stecken
(`connect_device` mit `wic64` am Port „user port“).

**Netzwerk:** Standard ist das echte Netz des Rechners; `--net off` (oder
`--option net=off`) schaltet es ab, dann melden beide Geräte „kein
Netzwerk“. TCP-Listener des UCI lauschen nur auf `127.0.0.1`. Die Uhrzeit
kommt vom Rechner (UTC; den Abstand zur Ortszeit setzt die
Umgebungsvariable `EMU_UTC_OFFSET`, z. B. `+01:00`). Das Web-Frontend hat
kein Netz (Browser erlauben keine Sockets); das UCI sieht dort die
hochgeladenen Dateien als Ordner (Änderungen bleiben im Speicher).

```powershell
cargo run --release -p mimic-desktop -- --machine c64 --option userport=wic64
cargo run --release -p mimic-headless -- --machine c64 --option uci=on --uci-dir C:\c64\ultimate --uci-mount Usb0=E:\c64 --debug
```

**Aufnahme und Wiedergabe:** Läufe mit echtem Netz sind nicht
deterministisch. Deshalb nimmt `record_start`/`record_stop` neben den
Eingaben jede Antwort von Netz und Ordner auf (Feld `host` der Aufnahme);
`replay_input` beantwortet sie daraus, ohne Netz – die Wiedergabe ist
exakt. Offene Verbindungen und Dateien sind nicht Teil eines Savestates:
nach dem Laden sieht das Programm Fehler (in einer Wiedergabe antwortet
die Aufnahme).

## 7c. Ultimate 64 Elite II und Commodore 64 Ultimate (`ultimate64`)

Die Maschine `ultimate64` ist der C64 aus Abschnitt 4 auf dem FPGA-Board von Gideon's Logic: `--model elite2` (Standard, Ultimate 64 Elite II) oder `--model c64u` (Commodore 64 Ultimate). Anders als beim Command Interface aus 7b läuft hier **die echte, unveränderte Firmware des Boards**: mimic bildet den RISC-V-Prozessor des Boards und die Bausteine seines FPGA nach, den C64 darin stellt mimic selbst. Die Firmware ist Ihre eigene Update-Datei; im Repo liegt keine.

**Firmware installieren (einmal):** Update-Datei (`.ue2`) in den Dateibereich legen (`--uci-dir`, Standard `~/.mimic/ultimate`, oberste Ebene) und einmal mit `--option update=DATEI.ue2` starten. Der Updater der Firmware erscheint auf dem C64-Bildschirm und wird mit der C64-Tastatur bedient (`Y`/`N`, RETURN); er schreibt FPGA-Image, Anwendung und Dateien in den nachgebildeten Flash, aktualisiert das WLAN-Modul und schaltet die Maschine aus. Danach genügt `--machine ultimate64`: die Firmware startet aus dem Flash.

```
mimic-desktop --machine ultimate64 --option update=update_v3.15a.ue2                       # Elite II, einmalig
mimic-desktop --machine ultimate64                                                          # danach
mimic-desktop --machine ultimate64 --model c64u --option update=update_1.2.1.ue2            # Commodore 64 Ultimate, einmalig
mimic-desktop --machine ultimate64 --model c64u --option c64roms=firmware --usb D:\c64stick
```

Ohne Firmware im Flash läuft der C64 allein und zeigt einen Hinweis.

| Option | Bedeutung |
| --- | --- |
| `--option update=DATEI` | Update-Datei aus dem Dateibereich einmal starten (wie „Run Update“) |
| `--option c64roms=own\|firmware` | C64-ROMs: mimics eigene (Standard) oder die, die die Firmware lädt (die Firmware des Commodore 64 Ultimate bringt welche mit, die des Elite II nicht) |
| `--usb PFAD` (bis zu 3), `--sd PFAD` | USB-Stick bzw. SD-Karte: ein Image oder ein Ordner. Ein Ordner erscheint als FAT32-Laufwerk; Änderungen der Firmware werden rund 2 s nach dem letzten Schreibzugriff zurückgeschrieben, Gelöschtes landet in `.mimic-trash`, auf dem PC geänderte Dateien werden nie überschrieben (`name (mimic).ext`) |
| `--option netfwd=PC:BOARD,…` | Portweiterleitungen (Standard `6480:80,6421:21,6423:23,6464:64`) |
| `--net off` | kein Netzwerkkabel |
| `--option ledstrip=N` | Elite II: Länge der LED-Leiste (0–84, Standard 24, 0 = keine) |

Bedienung und Verhalten:

- **Menü:** der Knopf MENU im Konsolenpanel ist der Menüknopf des Boards. Das Menü der Firmware erscheint auf dem C64-Bildschirm und wird mit der C64-Tastatur bedient; solange es offen ist, schweigt der Ton.
- **Dateien:** USB-Sticks und die SD-Karte erscheinen im Dateibrowser der Firmware (`USB0`, `SD`). „Mount Disk“ legt ein D64 in das Laufwerk A des Boards, das Laufwerk 8 des C64 ist; „Run Disk“ und „Run“ starten über das Boot-Modul der Firmware; SID-Dateien spielt der SID-Player der Firmware.
- **Updates testen:** eine Update-Datei (`.cfw`, `.ue2`) auf Stick oder Karte, im Dateibrowser RETURN und „Run Update“ – derselbe Weg wie auf dem echten Gerät.
- **Netzwerk:** die Firmware bekommt per DHCP die Adresse 10.0.2.15 hinter einem virtuellen Router (NAT über den PC, kein eigener Eintrag im LAN). Vom PC aus: Weboberfläche und REST-API auf `http://127.0.0.1:6480/`, FTP auf Port 6421 (nur die Steuerverbindung; Datenverbindungen im Passivmodus werden nicht weitergeleitet), Telnet auf 6423. Verbindungen der Firmware nach außen (Assembly64 usw.) laufen über den PC.
- **LEDs:** die LED-Leiste des Boards (beim Commodore 64 Ultimate Gehäuse- und Tastaturlichter) zeigt das Konsolenpanel links unter den Bedienelementen.
- **Dateien des Boards:** `Board/elite2-flash.bin` bzw. `Board/c64u-flash.bin` im Dateibereich ist der Flash (löschen = Auslieferungszustand ohne Firmware), daneben `…-flash.reg` und `…-esp32.ver`.

Was nicht geht: Das FPGA selbst wird nicht ausgeführt – ein fehlerhaftes FPGA-Image in einem Update fällt nicht auf. Nicht gebaut sind weitere Modultypen (CRT-Dateien, Freezer, REU), 1571/1581, Turbo, das Command Interface der Firmware, das Menü als HDMI-Overlay, WLAN. Die Optionen `uci`, `reu` und `drive8` des C64 gibt es hier nicht (das ist Sache des Boards).

## 8. Monitorprofile (CRT)

Maschinen liefern immer das rohe Bild; Monitor- und Signaleffekte (Composite,
S-Video, PAL-Laufzeitleitung, NTSC-Artefaktfarben, Scanlines) entstehen
nachgelagert.

| Profil | Verwendung |
| --- | --- |
| `raw` | scharfe Pixel, keine Effekte (Regressionstests) |
| `1702`, `1084s` | Commodore-Monitore (S-Video) |
| `1084s-rgb` | RGB-Eingang des 1084S (C128-VDC) |
| `tv`, `pal-tv`, `ntsc-tv` | Fernseher über Composite (Standard bei Atari, ZX81, Spectrum, Apple II und MSX) |
| `pet-white`, `pet-green` | PET-Monitore |
| `ctm644` | Amstrad-Farbmonitor (CPC-Standard) |
| `gt65` | Amstrad-Grünmonitor |
| `logophor`, `logophor-scope` | Logophor 16: RGB-Röhre mit Rasterlinien, grüne Leuchtröhre mit Glühen (das Programm schaltet um) |
| `vectrex` | die Röhre des Vectrex: leuchtende Linien, jede klingt ab dem Moment nach, in dem der Strahl sie zeichnet (`phosphor_ms`, Standard 6 ms) |
| `lite` | nur Seitenverhältnis und leichte Rasterlinien (Standard beim MEGA65) |

Eigene Profile sind TOML-Dateien mit `base = "<preset>"` und überschriebenen
Werten (`--crt meinprofil.toml`).

**Linien des Vectrex:** Das Desktop-Programm zeichnet sie auf der Grafikkarte
in der Größe des Fensters. `--vector-color
phosphor|white|yellow|amber|turquoise|light-blue|light-green` wählt ihre Farbe
(`phosphor` = die eigene der Maschine), `--afterglow off|short|medium|long|MS`
das Nachleuchten (0, 6, 25, 60 ms oder eine Zeit in ms). Im Konsolenpanel sind
es die Schalter LINE COLOR und AFTERGLOW, in einem TOML-Profil `vector_color`
und `phosphor_ms`. Headless gelten beide Optionen zusammen mit `--crt`.

**Spiegelndes Röhrenglas:** `--glass 0.3` (Desktop, 0 bis 1) oder `glass = 0.3`
in einem TOML-Profil legt eine Glasschicht über das Bild, in der sich das
Zimmer vor dem Monitor spiegelt: ein eingebautes Zimmer mit Fenster und Lampe,
am deutlichsten in dunklen Bildteilen und zum Rand hin. Mit
`--glass-camera 0` spiegelt sich stattdessen, was die Kamera Nr. 0 sieht, also
du selbst vor dem Bildschirm (ohne `--glass` mit Stärke 0.3). Die Kamerabilder
gehen nur in die Anzeige, werden nicht gespeichert und nicht gesendet; die
Maschine sieht sie nicht. Kameras, die nur MJPEG liefern, werden nicht
unterstützt. Die Web-Seite hat dafür den Regler „Glass“ und das Häkchen
„Camera“ (der Browser fragt nach der Erlaubnis). Schnappschüsse (`--crt` im
Headless-Programm) und die Vorschau zeigen immer das eingebaute Zimmer.

**Overlays** (die farbigen Folien des Vectrex) sind eigene Bilder des Nutzers,
nie Teil von mimic: ein PNG je Spiel in `~/.mimic/overlays/<maschine>/`
(`EMU_OVERLAY_DIR` statt `~/.mimic/overlays`), benannt wie die Cartridge-Datei
(`Scramble (1982).vec` → `scramble.png`; Groß-/Kleinschreibung, Satzzeichen und
Zusätze in Klammern sind egal); das eingebaute Mine Storm heißt
`minestorm.png`. `python tools/fetch_vectrex_overlays.py` lädt 85 Overlays aus
Raph Kosters Sammlung in den Ordner. Transparente Stellen lassen das Bild durch,
farbige färben es, deckende sind die bedruckte Folie (im Raumlicht schwach
sichtbar). Das Desktop-Programm nimmt das Overlay der eingelegten Cartridge und
wechselt mit ihr; `--overlay DATEI` wählt eins fest, `--overlay none` keins.
Headless-Schnappschüsse nur mit `--overlay DATEI|auto`. In der Web-Fassung
gilt ein hinzugefügtes PNG mit dem Namen der Cartridge, oder die Auswahl
„Overlay“. Debugger und Rohbild zeigen nie ein Overlay.

## 9. Live-Preview im Browser

```bash
cargo run --release -p mimic-headless -- --machine c64 --preview
# Browser: http://127.0.0.1:6580/
```

| Anfrage | Antwort |
| --- | --- |
| `GET /` | Viewer-Seite mit Live-Bild |
| `GET /snapshot.png` | aktuelles Bild als PNG (Header `X-Beam-Frame/Line/Cycle`, `X-Paused`) |
| `GET /preview` (WebSocket) | Bildstrom als PNG/QOI (auch mit CRT-Filter) |
| `GET /stream` (WebSocket) | Rohstrom: Farbindizes, nur geänderte Zeilen, optional Ton |
| `GET /overlays` | Debug-Overlays: `beam`, `grid` und die der Maschine (JSON) |
| `GET /gfx` | Grafikdaten-Ansichten der Maschine (JSON) |
| `GET /gfx/<view>.png` | eine Ansicht als Bild (`scale=1..8`, weitere Zahlen sind Optionen der Ansicht, z. B. `index=2&addr=$2000`) |

Parameter (Query-String): `filter=raw|crt`, `profile=<name>`,
`scale=1..4`, für den Strom `fps=1..50` (Standard 25), `format=png|qoi`,
`delta=0|1`; der Snapshot zusätzlich `machine=<id>` und `screen=vic|vdc`.
Snapshot und `/preview` nehmen `overlay=beam,grid,…`: Die Overlays werden
auf das Rohbild des Hauptschirms gezeichnet (nie auf das CRT-Bild):
`beam` markiert die Strahlposition (Zeile rot, Punkt gelb; bei angehaltener
Maschine das Teilbild), `grid` zieht alle 8 Rasterzeilen eine Linie mit
Zeilennummern. Maschinen-Overlays:

| Maschine | Overlays |
| --- | --- |
| C64, C128 | `badlines` (Bad Lines), `sprites` (wo jedes Sprite tatsächlich erschien, auch gemultiplext) |
| C16/Plus/4 | `badlines` (DMA-Zeilen des TED) |
| Atari 8-bit | `dlist` (Modus je Display-List-Zeile, LMS/DLI/HS/VS), `players` (Player/Missiles), `dli` |
| Atari 2600 | `objects` (RESPx/RESMx/RESBL/HMOVE-Strobes) |
| Amiga | `dma` (DMA-Slot-Karte je Farbtakt und Zeile mit Legende), `sprites`, `copper` (jeder Copper-MOVE) |
| CPC | `crtc` (CRTC- und Gate-Array-Schreibzugriffe im Bild), `vsync` |
| ColecoVision, MSX, SG-1000/SC-3000 | `sprites`, `sprite_bounds`, `limit` (Zeilen mit 5. Sprite, beim MSX2 im Sprite-Modus 2 mit 9.) |
| NES | `sprites`, `sprite0` (Sprite-0-Treffer), `irq` (NMI, Mapper-/APU-IRQ) |
| SNES | `sprites`, `hdma` (HDMA-Schreibzugriffe je Zeile), `irq` |
| Master System / Game Gear, Mega Drive | `sprites`, `sprite_bounds` |
| Apple II | `modes` (Videomodus je Zeile) |

Maschinen-Overlays zeichnen das letzte vollständige Bild auf, bei
angehaltener Maschine das Bild bis zum Strahl; sie kosten nur Zeit,
solange ein Viewer sie eingeschaltet hat. Der Viewer zeigt sie als
Schalter in der Kopfzeile, die Grafikansichten unter „Graphics data“.

Der **Rohstrom** `/stream` (nach dem Vorbild des Video-Streams des
Ultimate 64) kodiert keine Bilder: Er schickt die Farbindizes der Maschine
(4 Bit pro Pixel bis 16 Farben, sonst 8 Bit, beim RGB-Bild 24 Bit) und nach
dem ersten Bild nur die Zeilen, die sich geändert haben, dazu das
Seitenverhältnis eines Pixels (VIC-20 ≈ 1,66, C64 ≈ 0,94), mit dem der Viewer
das Bild so breit zeigt wie ein Fernseher. Der Server braucht
dafür etwa ein Achtel der Zeit des PNG-Stroms; 50 fps sind lokal und im LAN
kein Problem. Parameter: `screen=`, `fps=1..50` (Standard 50), `audio=0|1`
(Ton als 16-Bit-PCM, 48 kHz). Das Nachrichtenformat steht in
`crates/mimic-preview/src/raw.rs`. Der Viewer nutzt den Rohstrom beim Filter
„raw“ und spielt den Ton ab, wenn „Sound“ angehakt ist. Für gleichmäßigen
Ton muss die Maschine in Echtzeit laufen; das ist der Standard, nur
`mimic-headless --no-realtime` läuft schneller und der Ton stottert dann.

Der Viewer schickt Tastatur-, Gamepad- und Mauseingaben als JSON zurück
(`{"type": "key", "code": "KeyA", "down": true}` usw.), dadurch ist das
Vorschaubild bedienbar. Der Server läuft nur auf `127.0.0.1`.

## 9a. Web-Frontend (alle Maschinen im Browser)

Das Web-Frontend (`crates/mimic-web`) ist derselbe Emulator als
WebAssembly. Gebündelt wird nichts: ROMs, Disketten, Bänder und Module
lädt man im Browser hoch (auf Wunsch bleiben sie in diesem Browser
gespeichert, IndexedDB).

```bash
bash tools/build-web.sh                       # -> target/web (mimic.wasm, index.html, mimic.js)
python -m http.server -b 127.0.0.1 -d target/web 8080
# Browser: http://127.0.0.1:8080/
node tools/web-smoke.mjs                      # alle Maschinen im WASM-Modul (Test-ROMs, ohne Browser)
```

- **Maschine** wählen, Modell und Optionen (`ram=8k drives=2`) eintragen,
  **Start**. „built-in test ROMs“ startet mit den eingebauten Stub-ROMs.
- **Files**: einzelne Dateien oder einen ROM-Ordner hochladen (wie
  `--rom-dir`: Unterordner je Maschine, Dateinamen und Größen wie bei der
  ROM-Suche). Auf das Bild gezogene Dateien kommen in das passende
  Laufwerk.
- **Drives and slots**: Medien einlegen/auswerfen.
- **Cheats**: Liste der Freezes zum An- und Ausschalten, Import (POKE-Liste,
  Adresse/Wert, VICE-Monitor, TOML), Export, Speichersuche mit
  „Freeze“-Knopf. Cheat-Dateien `cheats/<maschine>/<crc32>.toml` im
  hochgeladenen Ordner gelten automatisch für das passende Image.
- **State**: Savestate herunterladen/laden; **Profiles…** startet ein
  Profil aus einer `profiles.yaml`.
- Eingabe: ins Bild klicken, dann gehen Tasten an die Maschine
  (positionsgleich wie im Desktop); Gamepads (Standard-Mapping) spielen den
  Joystick; Maus/Paddles fangen den Mauszeiger (Esc gibt ihn frei).
- Text einfügen: **Strg+V** im Bild (oder der Knopf **Paste**) tippt den
  Text der Zwischenablage in die Maschine, Strg+Umschalt+V bricht ab;
  Maschinen und Grenzen wie im Desktop.
- Direktstart per URL: `?machine=c64&options=roms=stub&start=1`
  (Optionen mit Komma getrennt), `&model=`, `&crt=raw|default|lite`.
- Monitor: `raw` (scharfe Pixel), das Profil der Maschine oder `lite`;
  das CRT-Bild rechnet die CPU, `lite` ist für schwache Rechner.

## 10. Debug-Schnittstelle

### 10.1 Aufbau

```
 Werkzeug (polydbg, eigenes Skript, VS64 …)
        │  TCP: JSON-Zeilen (nativ) / VICE-Binary-Monitor
        ▼
 Debug-Server (mimic-debug)  ──Befehlswarteschlange──►  Emulations-Thread
        ▲                   ◄──Ereigniskanal───────   (Machine + DebugHooks)
```

- Die Emulation läuft in einem eigenen Thread. Netzwerk-Tasks sperren ihn nie;
  Befehle gehen über eine Warteschlange, Ergebnisse und Ereignisse über einen
  Kanal zurück.
- Der Debugger kennt **keine konkrete Maschine**. Er spricht nur die
  Kern-Traits an (Register, Speicherräume, Chips, Geräte). Darum funktioniert
  er für jede Maschine gleich, auch für Zweit-CPUs (1541-Laufwerk, Z80 im
  C128) als eigene „Devices“.
- Speicherzugriffe des Debuggers sind immer **seiteneffektfrei** (`peek`): ein
  Blick auf ein Interruptregister löscht nichts.
- Ohne gesetzte Haltepunkte kostet der Debugger praktisch keine Zeit
  (Haltepunkte über Bitmaps je Speicherraum).
- Der Server lauscht nur auf `127.0.0.1`.

Starten:

```bash
# angehalten starten, Debug-Server auf 127.0.0.1:6510
cargo run --release -p mimic-headless -- --machine c64 --debug
# mit Fenster und Ton, Debug-Server zusätzlich
cargo run --release -p mimic-desktop -- --machine c64 --debug
# alles: nativ + VICE-Monitor + Live-Bild, sofort laufen lassen
cargo run --release -p mimic-headless -- --machine c64 --vice --preview --run
```

### 10.2 Protokoll (nativ, JSON-Zeilen)

Ein JSON-Objekt pro Zeile in beide Richtungen, Protokollname
`mimic-debug`, aktuelle Version **9**. Anfragen haben eine `id` und einen
`cmd`; jede bekommt genau eine Antwort, in Reihenfolge:

```json
→ {"id": 1, "cmd": "regs", "device": "cpu"}
← {"id": 1, "ok": true, "result": {"PC": 2048, "A": 0, "X": 0, "Y": 0, "S": 255, "P": 36}}
→ {"id": 2, "cmd": "regs", "device": "z80"}
← {"id": 2, "ok": false, "error": "unknown device 'z80'"}
```

Ohne `device` gilt der Haupt-Prozessor, ohne `space` der erste
Speicherraum (die Sicht der Haupt-CPU). Mit `info` erfährt man Geräte und
Speicherräume der Maschine; `capabilities` listet alle unterstützten
Befehle, Haltepunktarten und Ereignisse.

Beispiel mit Python (ohne Client):

```python
import json, socket
s = socket.create_connection(("127.0.0.1", 6510))
f = s.makefile("rw")
print(f.readline())                      # hello-Ereignis
f.write(json.dumps({"id": 1, "cmd": "peek", "addr": 0xD020, "len": 1}) + "\n"); f.flush()
print(f.readline())
```

**Ereignisse** tragen `event` statt `id`:

| Ereignis | Wann |
| --- | --- |
| `hello` | beim Verbinden: Protokoll, Version, Maschine |
| `resumed` | Emulation läuft los |
| `stopped` | Lauf endet (Haltepunkt, Watchpoint, Schritt fertig, Absturz, `pause`) |
| `frame_ready` | nach jedem Bild, nur nach `subscribe` |
| `media_changed`, `device_connected` | Medium/Gerät über das Protokoll gewechselt |
| `freeze_blocked_write` | Schreibzugriff auf eine eingefrorene Adresse unterdrückt (nach `subscribe`) |
| `stopped_frame` | nach `stopped`, nur nach `subscribe`: das (Teil-)Bild als PNG mit markiertem Strahl und den Overlays des Debuggers |
| `cheats_loaded` | die Cheat-Datenbank hatte Cheats für ein eingelegtes Medium (`game`) |

### 10.3 Befehle

**Ausführung.** `step_instr` (`count`), `step_cycle`, `step_line`,
`step_frame`, `pause`, `reset` (`kind: soft|hard`) antworten synchron mit dem
Haltezustand (`reason`, `pc`, `beam`). `resume`, `step_over`, `step_out`,
`run_to` (`addr` oder `symbol`) antworten mit `{"running": true}`; das Ende
meldet ein `stopped`-Ereignis.

**Ansehen und Ändern.** `info`, `regs`, `set_reg`, `peek` (`addr`, `len`,
max. 64 KB), `poke` (`bytes`), `disasm` (`addr`, `count`), `beam`
(Bild/Zeile/Zyklus), `chips` (Registerdumps aller Chips, z. B. VIC-II, SID,
CIA, ANTIC, CRTC, Gate Array, FDC).

**Rückwärts.** `rewind_config` (`frames`: alle N Bilder einen Zustand
merken, 0 = aus; `budget_mb`: Speicher, Standard 128), `rewind_info`,
`rewind` (`count` Zustände zurück, die Maschine bleibt angehalten; neuere
Zustände entfallen), `step_back` (`count` Befehle der Haupt-CPU zurück:
mimic stellt den letzten früheren Zustand her und rechnet deterministisch
bis zum gewünschten Befehl vor). Änderungen von außen (`poke`, `set_reg`,
Eingaben, Medien, Freezes, `load_state`) stecken in keinem älteren
Zustand; über sie springt `step_back` nicht zurück.

**Bilder, Overlays, Grafikdaten.** `frame` liefert das aktuelle Bild (beim
Anhalten das Teilbild) als PNG/QOI (`scale`, `screen`, `overlays`).
`overlay_list`, `overlay_set` (`overlays`: die Overlays dieses Debuggers;
Maschinen-Overlays werden ab dann aufgezeichnet), `overlay_get` (`overlay`:
die Formen in Bildkoordinaten: Rechtecke, Bänder, Marken, Zellkarten mit
Legende). `gfx_list` nennt die Grafikdaten-Ansichten der Maschine (Sprites,
Zeichensätze, Bitmaps, Bildschirmspeicher, Kacheln, Paletten mit ihren
Optionen), `gfx_get` (`view`, `format`: `png` | `qoi` | `indexed`, `scale`,
`options`) dekodiert eine: Bild, Parameter (Basisadressen, Modus, Farben …)
und die Rohbytes.

**Haltepunkte.** `break_add` mit `kind`:

| `kind` | Felder |
| --- | --- |
| `exec` (Standard) | `addr` oder `symbol` |
| `read`, `write` | Watchpoint: `addr`/`symbol`, `len` |
| `raster` | `line`, `cycle` |
| `irq`, `nmi` | – |

Zusätzlich bei allen: `condition` (Ausdruck), `ignore` (Treffer überspringen),
`enabled`. Weitere Befehle: `break_list`, `break_remove`, `break_enable`,
`break_condition`.

Bedingungen sind kleine Ausdrücke:

```text
A == $FF && [$D012] > 100
(P & %00000010) != 0 || line == 51
```

Zahlen dezimal, `$hex`, `0xhex`, `%binär`; Bezeichner sind Registernamen des
Geräts sowie `line`, `cycle`, `frame`; `[expr]` liest ein Byte (seiteneffektfrei).
Operatoren: `|| && == != < <= > >= | ^ & + - * / %` und unär `! - ~`.
Ein Auswertungsfehler zählt als „wahr“, damit ein kaputter Haltepunkt anhält.

**Symbole.** `symbols_load` (`path` oder `text`, Format `vice` oder
`kickass`, sonst automatisch erkannt), `symbols_list`, `symbols_clear`.
Symbole erscheinen in `disasm` und sind in `break_add`/`run_to` nutzbar.

**Zustände und Trace.** `save_state`/`load_state` (Base64), `trace_start`
(`instructions`, `reads`/`writes` als Bereiche, `capacity`), `trace_read`,
`trace_stop`. Trace-Einträge tragen Bild, Zeile und Zyklus.

**Freezer und Cheats.** `freeze_add` (`addr`/`symbol`, `size`, `value`,
`mode`: `block_writes` – Standard, `reapply_per_frame`, `reapply_on_read`;
`label`), `freeze_list`, `freeze_toggle`, `freeze_remove`. Cheat-Suche:
`search_start` (`size`, Bereich), `search_next` (`op`: `eq ne lt gt` gegen
`value`, `increased decreased unchanged changed`, `increased_by
decreased_by`), `search_results`. Cheat-Dateien: `cheats_load` (`path`
oder `text`, `format`: `toml` – Standard, `pokes` – BASIC-POKE-Listen auch
mit `$`/`&`-Hex, `vice` – VICE-Monitorbefehle `>`/`f` als Code-Patches,
`codes` – Adresse/Wert-Listen), `cheats_save` (TOML). Cheat-Dateien können
neben Freezes auch Code-Patches (`[[patch]]`, Bytefolgen) enthalten.

**Cheat-Datenbank.** Liegt unter `cheats/<maschine>/<crc32>.toml` (CRC-32
des Images, acht Hex-Ziffern klein; Ordner: `--cheats DIR`,
`EMU_CHEATS_DIR` oder `./cheats`), werden die Cheats beim Einlegen des
Images automatisch geladen (`insert_media`, Kommandozeile, Web).

**Geräte, Medien, Eingaben.** `list_ports`, `connect_device`,
`disconnect_device`; `list_media_slots`, `insert_media` (Datei auf dem Host,
Copy-on-Write), `eject_media`, `flush_media`, `set_drive_mode`
(`true`/`virtual`), `media_control` (z. B. Datasette `play`, `record`,
`stop`, `rewind`, `forward`); `input` (zeitgestempelte Eingaben an Tastatur
oder Port), `record_start`/`record_stop`/`replay_input` (Eingaben
aufzeichnen und reproduzierbar abspielen; die Aufnahme enthält auch die
Antworten von Netz und Ordner, Abschnitt 7b).

## 11. Python-Client `polydbg`

`tools/polydbg.py` braucht nur die Python-Standardbibliothek:

```bash
python tools/polydbg.py info
python tools/polydbg.py regs
python tools/polydbg.py disasm
python tools/polydbg.py break '$0810'          # Haltepunkt
python tools/polydbg.py resume --wait          # bis zum Halt laufen
python tools/polydbg.py peek '$d000' 64
python tools/polydbg.py chips vic2             # Chipregister
python tools/polydbg.py dlist                  # Atari: Display-List dekodieren
python tools/polydbg.py symbols game.sym
python tools/polydbg.py freeze '$0400' 9       # Adresse einfrieren
python tools/polydbg.py search start           # Cheat-Suche
python tools/polydbg.py gfx                    # Grafikansichten auflisten
python tools/polydbg.py gfx sprites index=2 --scale 4 -o s.png
python tools/polydbg.py overlay beam,grid,badlines
python tools/polydbg.py picture --overlays beam -o now.png   # Teilbild
python tools/polydbg.py rewind --on 1          # Rückspulpuffer an
python tools/polydbg.py rewind 50              # 50 Bilder zurück
python tools/polydbg.py back 3                 # 3 Befehle zurück
python tools/polydbg.py save state.bin
python tools/polydbg.py basic                  # BASIC-Programm listen (> = aktuelle Zeile)
python tools/polydbg.py basic break 100        # Haltepunkt auf Zeile 100 (100:2 = 3. Anweisung)
python tools/polydbg.py basic break 100 "I=5 AND A$<>\"\""  # nur wenn die Bedingung gilt
python tools/polydbg.py basic cond 1 "SC%>=1000"   # Bedingung von Haltepunkt 1 ersetzen (ohne Text: entfernen)
python tools/polydbg.py basic step             # eine Zeile weiter; step statement|over|out
python tools/polydbg.py basic vars             # BASIC-Variablen mit Werten
python tools/polydbg.py basic set A 42         # Variable setzen (auch 'N%' 7, 'F(3)' 1.5)
python tools/polydbg.py basic stack            # offene GOSUBs und Schleifen (FOR, DO, REPEAT, LOOP)
python tools/polydbg.py type 10 PRINT 6*7      # Text tippen (RETURN am Ende; \n = RETURN mittendrin)
python tools/polydbg.py type --file prog.bas --wait   # Listing tippen und warten, bis es drin ist
python tools/polydbg.py type --cancel          # noch nicht getippten Text verwerfen
python tools/polydbg.py shell                  # interaktive Eingabe
```

`type` (Protokoll 13: `type {text}`, `type_cancel`) tippt nur, während die
Maschine läuft; `capabilities` meldet mit `"type"`, ob sie es kann.

Der BASIC-Debugger (`basic …`) arbeitet auf C64, VIC-20, PET, C16, Plus/4,
C128 und MEGA65 (auf beiden auch im C64-Modus; auf dem MEGA65 mit dem
offiziellen ROM, das BASIC der Open ROMs kennt er nicht; die Variablen A
bis Z erscheinen dort erst, wenn sie nicht null sind), auf dem Apple II+
und IIe mit Applesoft
(das Listing zeigt wie `LIST` ein Leerzeichen vor und hinter jedem
Schlüsselwort; Integer BASIC des ersten Apple II noch nicht), auf dem
TRS-80 Model I und III (Level II und Level I), auf MSX1/MSX2 mit einem
echten BIOS (C-BIOS hat kein BASIC; `ELSE` und `'` zählen dort wie beim
TRS-80 als eigene Anweisungen) und auf dem ZX81 und dem ZX Spectrum 48K,
128K und +2 (auf dem Spectrum beginnt auch hinter `THEN` eine eigene
Anweisung; Schleifen stehen dort nicht auf einem Stack, als offen gilt
eine `FOR`-Variable, deren Wert die Grenze noch nicht überschritten hat;
Variablennamen erscheinen in Großbuchstaben), auf dem Atari 400/800/XL/XE
mit Atari BASIC (auch dort beginnt hinter `THEN` eine eigene Anweisung;
eine Zeichenkette nimmt jede Länge bis zu ihrer `DIM`-Länge an) und auf dem
CPC 464, 664 und 6128 mit Locomotive BASIC (offene `WHILE`-Schleifen stehen
im Stack; `ELSE` und `'` zählen als eigene Anweisungen; eine Zeichenkette,
die noch die Konstante im Programmtext ist, lässt sich nicht
überschreiben): Er hält
an BASIC-Zeilen und -Anweisungen, steppt zeilen- oder anweisungsweise, über
ein GOSUB hinweg (`over`) oder aus ihm heraus (`out`) und zeigt und ändert
Variablen. Zeichenketten lassen sich sonst nur mit gleicher Länge
überschreiben.
Auf dem C64 erkennt er die BASIC-Erweiterungen Simons' BASIC und TSB, wenn
sie als Modul (CRT) eingesteckt sind: Ihre Befehle stehen im Listing, offene
`REPEAT`- und `LOOP`-Schleifen im Stack, und ein `EXEC` zählt wie ein GOSUB.
`basic info` nennt den Dialekt und wo das Programm steht, `basic until 200`
läuft bis Zeile 200, `basic array F` zeigt ein Feld.

`--host`/`--port` wählen den Server, `--json` gibt die rohen Antworten aus,
`raw CMD '{...}'` schickt beliebige Befehle. `python tools/polydbg.py --help`
listet alle Unterbefehle.

## 12. VICE-Binary-Monitor (VS64 & Co.)

Mit `--vice` spricht mimic zusätzlich das Binärprotokoll des VICE-Monitors
(API-Version 2). Werkzeuge wie **VS64** (VS Code), C64 Studio oder IceBro
Lite debuggen damit jede Maschine – nicht nur den C64.

```bash
cargo run --release -p mimic-headless -- --machine c64 --vice --preview --run
```

VS64 `launch.json`:

```json
{ "type": "vice", "request": "attach", "name": "mimic",
  "hostname": "127.0.0.1", "port": 6502 }
```

Wichtig: `127.0.0.1`, nicht `localhost` – der Server lauscht nur auf IPv4.
Speicherraum 0 ist die Haupt-CPU, 1–4 sind die Laufwerke 8–11; Speicherlesen
ist immer seiteneffektfrei; `LIN`/`CYC` liefern die Strahlposition.

## 13. Tests und Testdaten

```bash
cargo test --workspace                                   # ohne ROMs/Testdaten
cargo test --workspace -- --include-ignored   # mit ROMs
bash tools/fetch-testdata.sh                             # Testsuites nach testdata/
export EMU_TESTDATA_DIR=$PWD/testdata
```

`fetch-testdata.sh` lädt gepinnte, prüfsummengesicherte Testsuites (Tom Harte
6502/Z80, Klaus Dormann, ZEXDOC/ZEXALL, Lorenz, Acid800, Arnold-Acid-Tests für
den CPC). Sie werden nur ausgeführt, nie eingecheckt.

| Suite | Befehl |
| --- | --- |
| 6502 Harte (jeder 10. Test) | `cargo test -p cpu-6502 --release -- --ignored` |
| Z80 Harte | `cargo test -p cpu-z80 --release --test harte -- --ignored` |
| ZEXDOC/ZEXALL | `cargo test -p cpu-z80 --release --test zex -- --ignored --nocapture` |
| Lorenz (C64, mit ROMs) | `cargo test -p mimic-tests --release --test lorenz lorenz_suite -- --ignored --exact` |
| Acid800 (Atari) | `cargo test -p mimic-tests --release --test acid800 -- --ignored --nocapture` |
| Arnold-Acid-Tests (CPC; Fetch braucht einen C++-Compiler für pasmo) | `cargo test -p mimic-tests --release --test cpc_acid -- --ignored --nocapture` (ca. 10 min; `EMU_CPC_FILTER=ppi`, `EMU_CPC_CRTC=0`, `EMU_CPC_FRAMES=<Felder>`, `EMU_CPC_TAIL=<Zeichen>`; Bericht in `target/tmp/cpc-acid.txt`) |

Referenzbilder liegen in `tests/reference/`; `EMU_UPDATE_REFERENCE=1`
erzeugt sie neu (nur mit Begründung im Commit).
