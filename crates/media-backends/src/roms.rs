//! Finding user-supplied ROM images in a host directory.
//!
//! ROMs are never in the repository (golden rule 6). Users point
//! `EMU_ROM_DIR` (or `--rom-dir`) at a folder; without either the folder
//! is `roms` in the user's mimic folder (`~/.mimic/roms`,
//! [`default_dir`]). It is searched in this
//! order: the machine's own subfolders (`c64/`, `vic20/`, …), then
//! `drives/`, then the folder itself, so both a flat folder and one
//! subfolder per machine work.
//!
//! Files are matched by name prefix and exact size, so common naming
//! schemes work (`kernal.bin`, `kernal-901227-03.bin`,
//! `kernal.901486-07.bin`, `characters-901225-01.bin`, …). Names are
//! compared in lower case with `.` and `_` read as `-`. Within a folder
//! the first prefix of a spec that matches any file wins, so a spec
//! lists the preferred part number before the generic name.
//!
//! Amiga Forever's encrypted ROM files (`amiga-os-310-a1200.rom` …: the
//! header `AMIROMTYPE1`, then the image XORed byte by byte with the
//! repeating contents of `rom.key`) are decrypted when a `rom.key` lies in
//! the same folder (Cloanto, Amiga Forever documentation, "ROM files");
//! without the key they are skipped.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// One ROM a machine needs.
#[derive(Clone, Copy, Debug)]
pub struct RomSpec {
    /// Role name passed in `MachineConfig::roms`.
    pub role: &'static str,
    /// Accepted file name prefixes (lower case, `-` for `.` and `_`),
    /// preferred first.
    pub prefixes: &'static [&'static str],
    pub size: usize,
    /// The machine works without it (e.g. no disk drive).
    pub optional: bool,
}

const fn rom(role: &'static str, prefixes: &'static [&'static str], size: usize) -> RomSpec {
    RomSpec {
        role,
        prefixes,
        size,
        optional: false,
    }
}

const fn optional(role: &'static str, prefixes: &'static [&'static str], size: usize) -> RomSpec {
    RomSpec {
        role,
        prefixes,
        size,
        optional: true,
    }
}

/// The 1541 DOS (not the 1541-II, whose name also starts with `dos1541`).
const DOS1541: RomSpec = optional("dos1541", &["dos1541-", "1541-"], 0x4000);
/// The 1571 DOS (the C128D's 1571CR ROM is named `dos1571cr`).
const DOS1571: RomSpec = optional("dos1571", &["dos1571-", "1571-"], 0x8000);
const DOS1581: RomSpec = optional("dos1581", &["dos1581-", "1581-"], 0x8000);
/// The 1551 DOS (318008-01) for the C16/Plus/4's TCBM drive.
const DOS1551: RomSpec = optional("dos1551", &["dos1551-", "1551-"], 0x4000);

/// ROMs needed per machine id.
pub fn specs(machine: &str) -> &'static [RomSpec] {
    const C64: &[RomSpec] = &[
        rom("kernal", &["kernal"], 0x2000),
        rom("basic", &["basic"], 0x2000),
        rom("chargen", &["chargen", "characters", "char"], 0x1000),
        DOS1541,
        DOS1571,
        DOS1581,
    ];
    // Kernal 901486-07 is the PAL one, -06 and -02 are NTSC; character
    // ROM 901460-03 is the standard set (-02 is the Japanese VIC-1001).
    const VIC20: &[RomSpec] = &[
        rom("kernal", &["kernal-901486-07", "kernal"], 0x2000),
        optional(
            "kernal-ntsc",
            &["kernal-901486-06", "kernal-901486-02"],
            0x2000,
        ),
        rom("basic", &["basic"], 0x2000),
        rom(
            "chargen",
            &[
                "chargen-901460-03",
                "characters-901460-03",
                "chargen",
                "characters",
                "char",
            ],
            0x1000,
        ),
        DOS1541,
        DOS1571,
        DOS1581,
    ];
    // Every PET ROM is optional here: the model picks its set and reports
    // what is missing. Names follow the common `basic-4.901465-…` scheme.
    const PET: &[RomSpec] = &[
        optional("basic1", &["basic-1-", "basic1"], 0x2000),
        optional("basic2", &["basic-2-", "basic2"], 0x2000),
        optional("basic4", &["basic-4-", "basic4"], 0x3000),
        optional("kernal1", &["kernal-1-", "kernal1"], 0x1000),
        optional("kernal2", &["kernal-2-", "kernal2"], 0x1000),
        optional("kernal4", &["kernal-4-", "kernal4"], 0x1000),
        optional("edit1n", &["edit-1-n", "edit1n"], 0x800),
        optional("edit2n", &["edit-2-n", "edit2n"], 0x800),
        optional("edit2b", &["edit-2-b", "edit2b"], 0x800),
        optional("edit4-40n-50", &["edit-4-40-n-50hz", "edit4-40n-50"], 0x800),
        optional("edit4-40n-60", &["edit-4-40-n-60hz", "edit4-40n-60"], 0x800),
        optional("edit4-40b-50", &["edit-4-40-b-50hz", "edit4-40b-50"], 0x800),
        optional("edit4-40b-60", &["edit-4-40-b-60hz", "edit4-40b-60"], 0x800),
        // 901474-04 is the original; a patched copy often sits next to it.
        optional(
            "edit4-80b-50",
            &[
                "edit-4-80-b-50hz-901474-04-bin",
                "edit-4-80-b-50hz",
                "edit4-80b-50",
            ],
            0x800,
        ),
        optional("edit4-80b-60", &["edit-4-80-b-60hz", "edit4-80b-60"], 0x800),
        optional("chargen1", &["characters-1-", "chargen1"], 0x800),
        optional("chargen2", &["characters-2-", "chargen2"], 0x800),
    ];
    // C16 and Plus/4: kernal 318004 is PAL, 318005 NTSC; BASIC 3.5 is
    // 318006; the Plus/4's 3-plus-1 ROM is 317053 (low) and 317054 (high).
    const PLUS4: &[RomSpec] = &[
        rom(
            "kernal",
            &["kernal-318004-05", "kernal-318004", "kernal"],
            0x4000,
        ),
        optional(
            "kernal-ntsc",
            &["kernal-318005-05", "kernal-318005"],
            0x4000,
        ),
        rom("basic", &["basic-318006", "basic"], 0x4000),
        rom(
            "function-lo",
            &["3plus1-317053", "3plus1-lo", "function-lo"],
            0x4000,
        ),
        rom(
            "function-hi",
            &["3plus1-317054", "3plus1-hi", "function-hi"],
            0x4000,
        ),
        DOS1541,
        DOS1571,
        DOS1581,
        DOS1551,
    ];
    const C16: &[RomSpec] = &[
        PLUS4[0], PLUS4[1], PLUS4[2], DOS1541, DOS1571, DOS1581, DOS1551,
    ];
    // C128: KERNAL 318020, BASIC 318018 (low) / 318019 (high), character
    // ROM 390059; the C64-mode ROM as one 16 KB 251913 or as the C64's two
    // 8 KB ROMs (VICE names them basic64/kernal64).
    const C128: &[RomSpec] = &[
        rom(
            "kernal",
            &["kernal-318020", "kernal-c128", "kernal"],
            0x4000,
        ),
        rom("basic-lo", &["basiclo", "basic-lo", "basic-318018"], 0x4000),
        rom("basic-hi", &["basichi", "basic-hi", "basic-318019"], 0x4000),
        rom(
            "chargen",
            &["chargen-390059", "chargen", "characters"],
            0x2000,
        ),
        optional("c64", &["251913", "c64"], 0x4000),
        optional("basic64", &["basic64", "basic-901226"], 0x2000),
        // 901227-03 is the standard KERNAL; 325179/325182 are national ones.
        optional(
            "kernal64",
            &[
                "kernal64-901227-03",
                "kernal64-901227",
                "kernal64",
                "kernal-901227",
            ],
            0x2000,
        ),
        optional("function", &["function", "funcrom"], 0x8000),
        DOS1541,
        DOS1571,
        DOS1581,
    ];
    // Atari 800XL: XL/XE OS (Rev. 2 is CO61598B) and BASIC Rev. C
    // (CO24947A). Common names: atarixl.rom, atari-xl-os-rev2.rom,
    // ataribas.rom, basic-revc.rom.
    const ATARI800XL: &[RomSpec] = &[
        rom(
            "os",
            &[
                "co61598", "atarixl", "atari-xl", "xl-os", "xlos", "os-xl", "os",
            ],
            0x4000,
        ),
        optional(
            "basic",
            &["co24947", "ataribas", "atari-basic", "basic-revc", "basic"],
            0x2000,
        ),
        // 400/800 OS-A/OS-B (10 KB): ATARIOSB.ROM, atariosa.rom, co12499 …
        optional(
            "osb",
            &[
                "atariosb", "atariosa", "osb", "osa", "os-b", "os-a", "co12499", "co14599",
                "co12399", "co14699", "os400", "os800",
            ],
            0x2800,
        ),
    ];
    // Amstrad CPC 464/664/6128 (one machine, the model picks the ROMs):
    // 16 KB OS and BASIC per model (BASIC 1.0 on the 464, 1.1 on the
    // 6128), or the common 32 KB files with both (OS first); AMSDOS for
    // the disk models; ParaDOS as an optional AMSDOS replacement.
    const CPC: &[RomSpec] = &[
        optional("os464", &["os464", "os-464", "cpc464-os"], 0x4000),
        optional(
            "basic464",
            &[
                "basic1-0",
                "basic10",
                "basic-1-0",
                "basic464",
                "cpc464-basic",
            ],
            0x4000,
        ),
        optional("os664", &["os664", "os-664", "cpc664-os"], 0x4000),
        optional(
            "basic664",
            &["basic664", "basic-664", "cpc664-basic"],
            0x4000,
        ),
        optional("os6128", &["os6128", "os-6128", "cpc6128-os"], 0x4000),
        optional(
            "basic6128",
            &[
                "basic1-1",
                "basic11",
                "basic-1-1",
                "basic6128",
                "cpc6128-basic",
            ],
            0x4000,
        ),
        optional("rom464", &["cpc464"], 0x8000),
        optional("rom664", &["cpc664"], 0x8000),
        optional("rom6128", &["cpc6128"], 0x8000),
        optional("amsdos", &["amsdos"], 0x4000),
        optional("parados", &["parados"], 0x4000),
    ];
    // Amiga Kickstart: 1.2 (33.180), 1.3 (34.5), 2.04 (37.175), 3.1 (40.63),
    // as 256 KB images or 512 KB files that hold one twice. Common names:
    // kick13.rom, "Kickstart 1.3.rom", kick34005.a500, Amiga Forever's
    // amiga-os-130.rom. The A1200's own 3.0/3.1 (39.106, 40.068) are
    // separate roles the A1200 model prefers.
    const AMIGA: &[RomSpec] = &[
        optional(
            "kick30a1200",
            &["amiga-os-300-a1200", "kick30-a1200", "kick39106-a1200"],
            0x8_0000,
        ),
        optional(
            "kick31a1200",
            &["amiga-os-310-a1200", "kick31-a1200", "kick40068-a1200"],
            0x8_0000,
        ),
        optional(
            "kick12",
            &[
                "kick12",
                "kick-1-2",
                "kickstart 1-2",
                "kickstart-1-2",
                "kick33180",
                "amiga-os-120",
            ],
            0x8_0000,
        ),
        optional(
            "kick12",
            &[
                "kick12",
                "kick-1-2",
                "kickstart 1-2",
                "kickstart-1-2",
                "kick33180",
                "amiga-os-120",
            ],
            0x4_0000,
        ),
        optional(
            "kick13",
            &[
                "kick13",
                "kick-1-3",
                "kickstart 1-3",
                "kickstart-1-3",
                "kick34005",
                "amiga-os-130",
            ],
            0x8_0000,
        ),
        optional(
            "kick13",
            &[
                "kick13",
                "kick-1-3",
                "kickstart 1-3",
                "kickstart-1-3",
                "kick34005",
                "amiga-os-130",
            ],
            0x4_0000,
        ),
        optional(
            "kick20",
            &[
                "kick20",
                "kick-2-0",
                "kickstart 2-0",
                "kickstart-2-0",
                "kick37175",
            ],
            0x8_0000,
        ),
        optional(
            "kick30",
            &[
                "kick30",
                "kick-3-0",
                "kickstart 3-0",
                "kickstart-3-0",
                "kick39106",
            ],
            0x8_0000,
        ),
        optional(
            "kick31",
            &[
                "kick31",
                "kick-3-1",
                "kickstart 3-1",
                "kickstart-3-1",
                "kick40063",
            ],
            0x8_0000,
        ),
        // A1000 bootstrap ROM (8 KB; loads the Kickstart disk into the WCS).
        optional(
            "a1000boot",
            &["a1000boot", "a1000-boot", "a1000 boot", "bootstrap"],
            0x2000,
        ),
    ];
    // Sinclair ZX81: the 8 KB ROM; the "improved" third edition first.
    const ZX81: &[RomSpec] = &[rom(
        "zx81",
        &[
            "zx81-edition3",
            "zx81-edition2",
            "zx81-edition1",
            "zx81",
            "zx-81",
            "sinclair-zx81",
        ],
        0x2000,
    )];
    // TRS-80: Level II BASIC 1.3 before 1.2 (12 KB), Level I (4 KB), Model III.
    const TRS80: &[RomSpec] = &[
        optional(
            "level2",
            &[
                "m1l2_1.3",
                "m1l2",
                "level2",
                "level-2",
                "trs80-level2",
                "trs80m1",
            ],
            0x3000,
        ),
        optional(
            "level1",
            &["m1l1", "level1", "level-1", "trs80-level1"],
            0x1000,
        ),
        // Model III (14 KB); the plain Rev C image before the FreHD one.
        optional(
            "model3",
            &["model3-revc-2ef8", "model3", "model-3", "trs80m3", "m3rom"],
            0x3800,
        ),
    ];
    // Lobo MAX-80: the 512-byte boot ROM.
    const MAX80: &[RomSpec] = &[optional(
        "boot",
        &["max80.e12", "max80", "maxrom13", "maxrom", "boot"],
        0x200,
    )];
    // Sinclair QL: QDOS JS, JM or Minerva (48 KB each; one is enough).
    const QL: &[RomSpec] = &[
        optional("ql-js", &["ql-js", "js", "qljs"], 0xc000),
        optional("ql-jm", &["ql-jm", "jm", "qljm"], 0xc000),
        optional("minerva", &["minerva"], 0xc000),
    ];
    // ZX Spectrum: one ROM per model (the 128K and +2 files hold both
    // 16 KB ROMs, the 128 editor first).
    const SPECTRUM: &[RomSpec] = &[
        optional(
            "spectrum48",
            &["spec48", "spectrum48", "zx48", "48k", "48-rom", "48"],
            0x4000,
        ),
        optional(
            "spectrum128",
            &[
                "spec128-rom",
                "spec128",
                "spectrum128",
                "zx128",
                "128k",
                "128",
            ],
            0x8000,
        ),
        optional(
            "spectrumplus2",
            &["specp2-rom", "specp2", "spectrumplus2", "plus2", "+2"],
            0x8000,
        ),
        // Multiface 128 and Interface 1 (8 KB each).
        optional("mf128", &["mf128", "multiface128", "multiface-128"], 0x2000),
        optional(
            "if1",
            &[
                "specif1-edition2",
                "specif1",
                "if1-",
                "interface1",
                "interface-1",
            ],
            0x2000,
        ),
        // Beta Disk: TR-DOS (16 KB).
        optional("trdos", &["trdos", "tr-dos"], 0x4000),
    ];
    // ColecoVision: the 8 KB BIOS.
    // BBC Micro Model B: MOS 1.20, BASIC II and (optional) DFS 1.20.
    // The 128 KB ROM: the MEGA65 Open ROMs or the official 920xxx ROM
    // (both named MEGA65.ROM on the SD card).
    const MEGA65: &[RomSpec] = &[
        rom(
            "mega65-rom",
            &["mega65", "openroms", "open-roms", "920"],
            0x2_0000,
        ),
        // The hypervisor (option boot=hyppo).
        optional("mega65-hickup", &["hickup", "hyppo"], 0x4000),
        DOS1541,
        DOS1571,
        DOS1581,
    ];
    const BBC: &[RomSpec] = &[
        rom(
            "bbc-mos",
            &["os12", "os-1.2", "os120", "mos12", "bbc-os12"],
            0x4000,
        ),
        rom(
            "bbc-basic",
            &["basic2", "basic-2", "bbcbasic2", "basic-ii"],
            0x4000,
        ),
        // Acorn DFS 1.20 for the 8271 (sideways ROM; without it no discs).
        optional(
            "bbc-dfs",
            &["dfs-1-2", "dfs120", "dfs12", "dfs-120"],
            0x4000,
        ),
        // B+: MOS 2.00 and the 1770 DFS 2.26 (only `--model bplus` needs
        // them).
        optional(
            "bbc-bplus-mos",
            &[
                "bplus-mos",
                "bplusmos",
                "b+mos",
                "os200",
                "mos200",
                "os-2-00",
            ],
            0x4000,
        ),
        optional("bbc-dfs226", &["dfs-2-26", "dfs226", "dfs-226"], 0x4000),
        // Master 128: MOS 3.20 as its 16 KB pieces (the MOS at &C000 and
        // the banks 9–15), usually in the folder bbc/master320.
        optional(
            "master-mos",
            &["mos-rom", "mos320", "mos-3-20", "master-mos"],
            0x4000,
        ),
        optional("master-dfs", &["dfs-rom", "dfs224", "dfs-2-24"], 0x4000),
        optional("master-viewsheet", &["viewsht", "viewsheet"], 0x4000),
        optional("master-edit", &["edit"], 0x4000),
        optional("master-basic", &["basic4", "basic-4", "basiciv"], 0x4000),
        optional("master-adfs", &["adfs"], 0x4000),
        optional("master-view", &["view-rom", "view3", "view-3"], 0x4000),
        optional("master-terminal", &["terminal"], 0x4000),
    ];
    // TI-99/4A: the console ROM and GROM 0–2 (three 8 KB windows).
    const TI99: &[RomSpec] = &[
        rom(
            "ti99rom",
            &["994arom", "ti99rom", "ti-99-rom", "ti994a-rom", "994a-rom"],
            0x2000,
        ),
        rom(
            "ti99grom",
            &[
                "994agrom",
                "ti99grom",
                "ti-99-grom",
                "ti994a-grom",
                "994a-grom",
            ],
            0x6000,
        ),
        // The TI disk controller card's DSR ROM (optional).
        optional("ti99disk", &["ti99disk", "ti-disk", "disk"], 0x2000),
        // The Speech Synthesizer's TMS6100 speech ROM (optional).
        optional("ti99speech", &["spchrom", "ti99speech", "speech"], 0x8000),
    ];
    // Sega: the Master System's 8 KB BIOS 1.3 and the Game Gear's 1 KB
    // BIOS, both optional (the machine starts cartridges without them).
    const SEGA8: &[RomSpec] = &[
        optional(
            "sms-bios",
            &["sms-bios", "bios13", "mpr-12808", "smsbios", "bios"],
            0x2000,
        ),
        optional(
            "gg-bios",
            &["gg-bios", "bios-gg", "majesco", "ggbios"],
            0x400,
        ),
    ];
    // Mega Drive: the TMSS boot ROM of the later models (optional).
    const MEGADRIVE: &[RomSpec] = &[optional(
        "md-tmss",
        &["md-tmss", "tmss", "bios-md", "md-bios"],
        0x800,
    )];
    // Game Boy: the boot ROM of the DMG (optional; without it the
    // machine starts as the boot ROM leaves it).
    const GAMEBOY: &[RomSpec] = &[optional(
        "gameboy-boot",
        &[
            "dmg_boot", "dmg-boot", "gb_bios", "gb-bios", "dmg_rom", "boot",
        ],
        0x100,
    )];
    // Channel F / Saba Videoplay: two PSU ROMs of 1 KB; the first is
    // SL31253 (the first Channel F) or SL90025 (the later machines), the
    // machine takes either. All optional here: the machine reports what
    // is missing, and runs without them on its stub (roms=stub).
    const CHANNELF: &[RomSpec] = &[
        optional("sl90025", &["sl90025"], 0x400),
        optional("sl31253", &["sl31253"], 0x400),
        optional("sl31254", &["sl31254"], 0x400),
    ];
    const COLECO: &[RomSpec] = &[rom(
        "coleco",
        &[
            "coleco",
            "colecovision",
            "colecobios",
            "coleco-bios",
            "bios-coleco",
        ],
        0x2000,
    )];
    // MSX: the 32 KB BIOS and BASIC ROM of an MSX1 machine, or C-BIOS in
    // its place (free; `tools/fetch_cbios.py`), the European 50 Hz build
    // first, with its 16 KB logo ROM.
    const MSX: &[RomSpec] = &[
        rom(
            "msx-bios",
            &[
                "msx-bios",
                "msxbios",
                "msx1-bios",
                "msx-rom",
                "msx1",
                "bios",
                // Any other name starting with "msx" ("MSX System v1.0 + MSX
                // BASIC … [MSX.ROM].rom"): the size picks the 32 KB image.
                // Not "msx2…" nor "MSX System v2…": those are the MSX2's below.
                "msx system v1",
                "msx ",
                "msx-",
                "cbios-main-msx1-eu",
                "cbios-main-msx1-rom",
                "cbios-main-msx1",
            ],
            0x8000,
        ),
        optional("msx-logo", &["cbios-logo-msx1"], 0x4000),
        // The MSX2 (`--model msx2`): its 32 KB main ROM and 16 KB sub ROM
        // (extended BASIC), or C-BIOS's; names starting with "msx2", not
        // "msx2+".
        optional(
            "msx2-bios",
            &[
                "msx2-bios",
                "msx2bios",
                "msx2-main",
                "msx2-rom",
                "msx2 ",
                "msx2-",
                // "MSX System v2.0 + MSX BASIC (1985)(Microsoft)[MSX2.ROM]"
                "msx system v2",
                "cbios-main-msx2-eu",
                "cbios-main-msx2-rom",
            ],
            0x8000,
        ),
        optional(
            "msx2-sub",
            &[
                "msx2-sub",
                "msx2sub",
                "msx2-ext",
                "msx2ext",
                "msx2 subrom",
                "msx2 sub",
                "msx2 ",
                "msx2-",
            ],
            0x4000,
        ),
        // C-BIOS's sub ROM: it follows only C-BIOS's main ROM, not the
        // real sub ROM's entry points, so it never stands in for one.
        optional("msx2-sub-cbios", &["cbios-sub-rom"], 0x4000),
        optional("msx2-logo", &["cbios-logo-msx2-rom"], 0x4000),
        // The disk ROM of the Spectravideo SVI-738 (its controller is
        // reached through $7FB8–$7FBC; other interfaces differ).
        optional(
            "msx-disk-svi738",
            &["svi-738-disk", "svi738-disk", "svi-738"],
            0x4000,
        ),
    ];
    // SNES: the sound CPU's 64-byte boot ROM (optional: an own loader
    // stands in); the programs of the NEC DSP cartridges (program and
    // data ROM in one 8 KB file), needed only by their games.
    const SNES: &[RomSpec] = &[
        optional(
            "spc700",
            &["spc700", "ipl", "snes-ipl", "spc700-ipl", "apu"],
            64,
        ),
        optional("dsp1", &["dsp1-", "dsp1a"], 0x2000),
        optional("dsp1b", &["dsp1b"], 0x2000),
        optional("dsp2", &["dsp2"], 0x2000),
        optional("dsp3", &["dsp3"], 0x2000),
        optional("dsp4", &["dsp4"], 0x2000),
    ];
    // Vectrex: the 8 KB system ROM (executive and Mine Storm); a 4 KB
    // image of the executive alone is accepted too.
    const VECTREX: &[RomSpec] = &[
        optional(
            "vectrex",
            &[
                "vectrex",
                "system",
                "bios",
                "exec",
                "mine-storm",
                "minestorm",
                // "Mine Storm (1982).vec": names keep their spaces.
                "mine storm",
            ],
            0x2000,
        ),
        optional("vectrex", &["vectrex", "system", "bios", "exec"], 0x1000),
    ];
    // Apple II family: every ROM optional, the model picks its set and
    // reports what is missing. Apple part numbers, as dumps are usually
    // named (341-0011 also as "341011d0.bin", 342-0304 as
    // "342_0304_CD.bin").
    const APPLE2: &[RomSpec] = &[
        optional("apple2-e0", &["341-0001", "3410001"], 0x800),
        optional("apple2-e8", &["341-0002", "3410002"], 0x800),
        optional("apple2-f0", &["341-0003", "3410003"], 0x800),
        optional("apple2-f8", &["341-0004", "3410004"], 0x800),
        optional(
            "apple2plus",
            &["apple2plus", "apple2-plus", "apple-ii-plus"],
            0x3000,
        ),
        optional("apple2plus-d0", &["341-0011", "3410011", "341011"], 0x800),
        optional("apple2plus-d8", &["341-0012", "3410012", "341012"], 0x800),
        optional("apple2plus-e0", &["341-0013", "3410013", "341013"], 0x800),
        optional("apple2plus-e8", &["341-0014", "3410014", "341014"], 0x800),
        optional("apple2plus-f0", &["341-0015", "3410015", "341015f0"], 0x800),
        optional("apple2plus-f8", &["341-0020", "3410020", "341020"], 0x800),
        optional("apple2e-cd", &["342-0135", "3420135"], 0x2000),
        optional("apple2e-ef", &["342-0134", "3420134"], 0x2000),
        optional("apple2ee-cd", &["342-0304", "3420304"], 0x2000),
        optional("apple2ee-ef", &["342-0303", "3420303"], 0x2000),
        optional("apple2-video", &["341-0036", "3410036"], 0x800),
        optional(
            "apple2e-video",
            &["342-0133", "3420133", "unenhanced-video-rom"],
            0x1000,
        ),
        optional(
            "apple2ee-video",
            &["342-0265", "3420265", "enhanced-video-rom"],
            0x1000,
        ),
        optional("disk2", &["341-0027", "3410027"], 0x100),
        // The P6 is 341-0028; some dumps are named 342-0028.
        optional("disk2-p6", &["341-0028", "3410028", "3420028"], 0x100),
    ];
    // Macintosh: one image per model (dumps are usually named after the
    // machine) or its two chips, H the even bytes and L the odd (Apple
    // part numbers 342-0220/0221 for the 128K/512K, 342-0341/0342 for the
    // Plus, 342-0701/0702 for the SE). Every ROM is optional: the model
    // picks its own and reports what is missing.
    const MAC: &[RomSpec] = &[
        optional(
            "mac128k",
            &["mac128k", "mac-128k", "macintosh-128", "128k"],
            0x1_0000,
        ),
        // The 512K's ROM is a revision of the 128K's (checksum 28BA4E50).
        optional(
            "mac512k",
            &["mac512k", "mac-512k", "macintosh-512k", "512k"],
            0x1_0000,
        ),
        optional("mac128k-h", &["342-0220"], 0x8000),
        optional("mac128k-l", &["342-0221"], 0x8000),
        optional(
            "macplus",
            &["macplus", "mac-plus", "macintosh-plus", "mac512ke", "plus"],
            0x2_0000,
        ),
        optional("macplus-h", &["342-0341"], 0x1_0000),
        optional("macplus-l", &["342-0342"], 0x1_0000),
        optional(
            "macse",
            &["macse", "mac-se", "macintosh-se", "se-"],
            0x4_0000,
        ),
        optional("macse-h", &["342-0701"], 0x2_0000),
        optional("macse-l", &["342-0702"], 0x2_0000),
    ];
    // The MPU's monitor; the machine runs without it (`--option mpu=a|b`).
    const IMSAI: &[RomSpec] = &[
        optional("mpu-a", &["mpu-a"], 0x800),
        optional("mpu-b", &["mpu-b"], 0x800),
    ];
    // RISC OS and Arthur: the machine takes the newest it finds.
    const ARCHIMEDES: &[RomSpec] = &[
        optional("os311", &["rom311", "riscos311", "riscos-311"], 0x20_0000),
        optional("os310", &["rom310", "riscos310", "riscos-310"], 0x20_0000),
        optional("os300", &["rom300", "riscos300", "riscos-300"], 0x20_0000),
        optional("os200", &["rom200", "riscos200", "riscos-200"], 0x8_0000),
        optional("os120", &["rom120", "arthur120", "arthur-120"], 0x8_0000),
    ];
    // KC85: CAOS per model (file names as KCemu ships them: the address
    // and the model in the name), BASIC, module ROMs.
    const KC85: &[RomSpec] = &[
        optional("caos2", &["hc900-852", "caos--e0-852", "caos22"], 0x2000),
        optional("caos3", &["caos--e0-853", "caos31", "caos-e0-853"], 0x2000),
        optional(
            "caos4e",
            &["caos--e0-854", "caos42e", "caos-e0-854"],
            0x2000,
        ),
        optional(
            "caos4c",
            &["caos--c0-854", "caos42c", "caos-c0-854"],
            0x1000,
        ),
        optional("caos5e", &["caos--e0-855", "caos-e0-855"], 0x2000),
        optional("caos5c", &["caos--c0-855", "caos-c0-855"], 0x2000),
        optional("basic", &["basic-c0-853", "basic-c0-854", "basic"], 0x2000),
        optional("basic5", &["basic-c0-855", "basic5"], 0x8000),
        optional("m006", &["m006"], 0x4000),
        optional("m012", &["m012"], 0x2000),
        optional("m026", &["m026"], 0x2000),
        optional("m027", &["m027"], 0x2000),
        optional("m033", &["m033"], 0x4000),
        // The D004 floppy unit's ROM 2.0 (KC side, slot $FC).
        optional("d004", &["floppy20", "d004v20", "d004"], 0x2000),
    ];
    match machine {
        "kc85" => KC85,
        "imsai" => IMSAI,
        "archimedes" => ARCHIMEDES,
        "mac" => MAC,
        "apple2" => APPLE2,
        "zx81" => ZX81,
        "trs80" => TRS80,
        "max80" => MAX80,
        "ql" => QL,
        "spectrum" => SPECTRUM,
        "vectrex" => VECTREX,
        "coleco" => COLECO,
        "sega8" => SEGA8,
        "megadrive" => MEGADRIVE,
        "gameboy" => GAMEBOY,
        "channelf" => CHANNELF,
        "msx" => MSX,
        "ti99" => TI99,
        "bbc" => BBC,
        "mega65" => MEGA65,
        "snes" => SNES,
        "amiga" => AMIGA,
        "atari8" => ATARI800XL,
        "cpc" => CPC,
        "c64" | "ultimate64" => C64,
        "c128" => C128,
        "vic20" => VIC20,
        "pet" => PET,
        "plus4" => PLUS4,
        "c16" => C16,
        _ => &[],
    }
}

/// The machine's own subfolders of the ROM directory, most specific first.
fn folders(machine: &str) -> &'static [&'static str] {
    match machine {
        "c64" | "ultimate64" => &["c64"],
        "vic20" => &["vic20"],
        "pet" => &["pet"],
        "c128" => &["c128"],
        "plus4" => &["plus4"],
        "c16" => &["c16", "plus4"],
        "atari8" => &["atari8", "atari800xl", "atari"],
        "cpc" => &["cpc", "amstrad"],
        "amiga" => &["amiga"],
        "imsai" => &["imsai"],
        "kc85" => &["kc85", "kc"],
        "archimedes" => &["archimedes", "riscos", "acorn"],
        "zx81" => &["zx81", "sinclair"],
        "trs80" => &["trs80", "trs-80", "tandy"],
        "max80" => &["max80", "max-80", "lobo"],
        // EightyOne's ROM set keeps the QL's next to the ZX81's.
        "ql" => &["ql", "sinclair", "zx81"],
        "spectrum" => &["spectrum", "zxspectrum", "sinclair"],
        "coleco" => &["coleco", "colecovision"],
        "sega8" => &["sega8", "sms", "gg", "sega"],
        "megadrive" => &["megadrive", "genesis", "md"],
        "gameboy" => &["gameboy", "gb", "dmg"],
        "channelf" => &["channelf", "videoplay", "saba", "fairchild"],
        "msx" => &["msx", "msx1", "msx2"],
        "ti99" => &["ti99", "ti-99", "ti994a"],
        "bbc" => &[
            "bbc",
            "bbcmicro",
            "bbc-micro",
            "bbc/master320",
            "bbc/master",
        ],
        "mega65" => &["mega65", "m65"],
        "snes" => &["snes", "sfc", "superfamicom"],
        "vectrex" => &["vectrex"],
        "apple2" => &["apple2", "apple", "appleii"],
        "mac" => &["mac", "macintosh", "apple"],
        _ => &[],
    }
}

/// The ROM directory: `EMU_ROM_DIR` if set, else [`default_dir`] if it
/// exists.
pub fn env_dir() -> Option<PathBuf> {
    std::env::var_os("EMU_ROM_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(default_dir()).filter(|d| d.is_dir()))
}

/// `~/.mimic/roms` (`.mimic` in `USERPROFILE` on Windows, else `HOME`).
pub fn default_dir() -> PathBuf {
    ["USERPROFILE", "HOME"]
        .iter()
        .find_map(|k| std::env::var_os(k).filter(|v| !v.is_empty()))
        .map_or_else(PathBuf::new, PathBuf::from)
        .join(".mimic")
        .join("roms")
}

/// The header of an Amiga Forever encrypted ROM file.
const CLOANTO_HEADER: &[u8] = b"AMIROMTYPE1";

/// The image in an Amiga Forever encrypted ROM file (`AMIROMTYPE1`, then
/// the image XORed with the repeating key); `None` if `data` is not one or
/// the key is empty.
pub fn decrypt_cloanto(data: &[u8], key: &[u8]) -> Option<Vec<u8>> {
    let body = data.strip_prefix(CLOANTO_HEADER)?;
    if key.is_empty() {
        return None;
    }
    Some(
        body.iter()
            .zip(key.iter().cycle())
            .map(|(b, k)| b ^ k)
            .collect(),
    )
}

/// A file name as prefixes are written: lower case, `-` for `.` and `_`.
fn normalize(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| if c == '.' || c == '_' { '-' } else { c })
        .collect()
}

/// (normalized name, path, image size) of the files in `dir`, sorted by
/// name. An Amiga Forever encrypted file counts with its image size when
/// the folder has a `rom.key`, and is left out without one.
fn files(dir: &Path) -> io::Result<Vec<(String, PathBuf, u64)>> {
    let mut entries = Vec::new();
    let has_key = dir.join("rom.key").is_file();
    for e in fs::read_dir(dir)? {
        let e = e?;
        if e.file_type()?.is_file() {
            let name = normalize(&e.file_name().to_string_lossy());
            let mut len = e.metadata()?.len();
            let header = CLOANTO_HEADER.len() as u64;
            if len % 1024 == header && is_cloanto(&e.path()) {
                if !has_key {
                    continue;
                }
                len -= header;
            } else if len % 1024 == BSAVE_HEADER as u64 && bsave_len(&head(&e.path())) == Some(len)
            {
                len -= BSAVE_HEADER as u64;
            }
            entries.push((name, e.path(), len));
        }
    }
    entries.sort();
    Ok(entries)
}

/// An MSX BSAVE header: $FE, then start, end and run address (each low
/// byte first). Some MSX ROM dumps come with one in front.
const BSAVE_HEADER: usize = 7;

/// The file length a BSAVE header announces (header plus end − start + 1),
/// None if `head` is not one.
fn bsave_len(head: &[u8]) -> Option<u64> {
    let [0xfe, s0, s1, e0, e1, ..] = *head else {
        return None;
    };
    let (start, end) = (u16::from_le_bytes([s0, s1]), u16::from_le_bytes([e0, e1]));
    let body = u64::from(end.checked_sub(start)?) + 1;
    Some(body + BSAVE_HEADER as u64)
}

/// The image without a BSAVE header if `data` starts with one that fits its
/// length.
fn strip_bsave(data: Vec<u8>) -> Vec<u8> {
    if data.len() % 1024 == BSAVE_HEADER && bsave_len(&data) == Some(data.len() as u64) {
        data[BSAVE_HEADER..].to_vec()
    } else {
        data
    }
}

/// The first bytes of a file (fewer if it is shorter).
fn head(path: &Path) -> Vec<u8> {
    use std::io::Read;
    let mut head = Vec::with_capacity(BSAVE_HEADER);
    let _ = fs::File::open(path).and_then(|f| f.take(BSAVE_HEADER as u64).read_to_end(&mut head));
    head
}

fn is_cloanto(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0; 11];
    fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok_and(|()| head == CLOANTO_HEADER)
}

/// A ROM file's image: Amiga Forever files decrypted with the folder's key,
/// MSX dumps without their BSAVE header.
fn read_rom(path: &Path) -> io::Result<Vec<u8>> {
    let data = strip_bsave(fs::read(path)?);
    if data.starts_with(CLOANTO_HEADER) {
        let key = fs::read(path.with_file_name("rom.key"))?;
        return decrypt_cloanto(&data, &key)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "empty rom.key"));
    }
    Ok(data)
}

/// Load every ROM `machine` needs from `dir` (see the module docs for the
/// search order). The choice is deterministic when several files match.
pub fn load(dir: &Path, machine: &str) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let mut search = Vec::new();
    for sub in folders(machine).iter().chain(&["drives"]) {
        let path = dir.join(sub);
        if path.is_dir() {
            search.push(files(&path)?);
        }
    }
    search.push(
        files(dir)
            .map_err(|e| io::Error::new(e.kind(), format!("ROM folder {}: {e}", dir.display())))?,
    );

    let mut roms = BTreeMap::new();
    for spec in specs(machine) {
        // A role may be listed once per accepted size; the first found wins.
        if roms.contains_key(spec.role) {
            continue;
        }
        let found = search.iter().find_map(|entries| {
            spec.prefixes.iter().find_map(|p| {
                entries
                    .iter()
                    .find(|(name, _, len)| *len == spec.size as u64 && name.starts_with(p))
            })
        });
        match found {
            Some((_, path, _)) => {
                roms.insert(spec.role.to_string(), read_rom(path)?);
            }
            None if spec.optional => {}
            None => {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!(
                        "no {} ROM ({} bytes, name starting with {}) in {} or its {} folders",
                        spec.role,
                        spec.size,
                        spec.prefixes.join("/"),
                        dir.display(),
                        folders(machine)
                            .iter()
                            .chain(&["drives"])
                            .copied()
                            .collect::<Vec<_>>()
                            .join("/"),
                    ),
                ))
            }
        }
    }
    Ok(roms)
}

/// [`load`] for files that did not come from a folder on this host (the
/// browser): `files` are (path, bytes) with `/` between folders, e.g.
/// `roms/c64/kernal.bin`. Files in a folder named after the machine come
/// first, then `drives/`, then all others; the rest is as in [`load`].
pub fn match_files(
    files: &[(String, Vec<u8>)],
    machine: &str,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let entry = |(path, data): &(String, Vec<u8>)| {
        let mut parts = path.rsplit(['/', '\\']);
        let name = normalize(parts.next().unwrap_or(""));
        let folder = parts.next().map(str::to_lowercase).unwrap_or_default();
        (folder, name, data.clone())
    };
    let mut all: Vec<(String, String, Vec<u8>)> = files.iter().map(entry).collect();
    // Amiga Forever files: decrypted with a rom.key from the same folder.
    let keys: Vec<(String, Vec<u8>)> = all
        .iter()
        .filter(|(_, name, _)| name == "rom-key")
        .map(|(folder, _, data)| (folder.clone(), data.clone()))
        .collect();
    for (_, _, data) in &mut all {
        *data = strip_bsave(std::mem::take(data));
    }
    all.retain_mut(|(folder, _, data)| {
        if !data.starts_with(CLOANTO_HEADER) {
            return true;
        }
        let key = keys.iter().find(|(f, _)| f == folder);
        match key.and_then(|(_, k)| decrypt_cloanto(data, k)) {
            Some(image) => {
                *data = image;
                true
            }
            None => false,
        }
    });
    let mut groups: Vec<Vec<&(String, String, Vec<u8>)>> = Vec::new();
    for sub in folders(machine).iter().chain(&["drives"]) {
        groups.push(all.iter().filter(|(f, _, _)| f == sub).collect());
    }
    let mut rest: Vec<_> = all.iter().collect();
    rest.sort_by(|a, b| a.1.cmp(&b.1));
    groups.push(rest);
    for g in &mut groups {
        g.sort_by(|a, b| a.1.cmp(&b.1));
    }
    let mut roms = BTreeMap::new();
    for spec in specs(machine) {
        if roms.contains_key(spec.role) {
            continue;
        }
        let found = groups.iter().find_map(|g| {
            spec.prefixes.iter().find_map(|p| {
                g.iter()
                    .find(|(_, name, data)| data.len() == spec.size && name.starts_with(p))
            })
        });
        match found {
            Some((_, _, data)) => {
                roms.insert(spec.role.to_string(), data.clone());
            }
            None if spec.optional => {}
            None => {
                return Err(format!(
                    "no {} ROM ({} bytes, name starting with {})",
                    spec.role,
                    spec.size,
                    spec.prefixes.join("/")
                ))
            }
        }
    }
    Ok(roms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mimic-roms-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// An Amiga Forever file of `image` under `key`.
    fn cloanto(image: &[u8], key: &[u8]) -> Vec<u8> {
        let mut f = CLOANTO_HEADER.to_vec();
        f.extend(image.iter().zip(key.iter().cycle()).map(|(b, k)| b ^ k));
        f
    }

    #[test]
    fn amiga_forever_roms_are_decrypted_with_rom_key() {
        let key: Vec<u8> = (0..1544u32).map(|i| (i * 7 + 3) as u8).collect();
        let image: Vec<u8> = (0..0x8_0000u32).map(|i| (i >> 3) as u8).collect();
        let dir = temp_dir("cloanto");
        fs::create_dir_all(dir.join("amiga")).unwrap();
        let file = dir.join("amiga/amiga-os-310-a1200.rom");
        fs::write(&file, cloanto(&image, &key)).unwrap();
        // Without the key the file is not offered.
        assert!(!load(&dir, "amiga").unwrap().contains_key("kick31a1200"));
        fs::write(dir.join("amiga/rom.key"), &key).unwrap();
        let roms = load(&dir, "amiga").unwrap();
        assert_eq!(roms.get("kick31a1200"), Some(&image));
        assert!(
            !roms.contains_key("kick31"),
            "the A1200 image is its own role"
        );
        // Uploaded files (browser) the same way.
        let files = vec![
            (
                "roms/amiga/amiga-os-310-a1200.rom".to_string(),
                cloanto(&image, &key),
            ),
            ("roms/amiga/rom.key".to_string(), key.clone()),
        ];
        let roms = match_files(&files, "amiga").unwrap();
        assert_eq!(roms.get("kick31a1200"), Some(&image));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn uploaded_files_match_like_a_folder() {
        let files = vec![
            ("roms/KERNAL-901227-03.BIN".to_string(), vec![1; 0x2000]),
            ("roms/basic.bin".to_string(), vec![2; 0x2000]),
            ("roms/characters.bin".to_string(), vec![3; 0x1000]),
            ("roms/c64/kernal.bin".to_string(), vec![9; 0x2000]),
            ("roms/char-wrong-size.bin".to_string(), vec![4; 10]),
        ];
        let roms = match_files(&files, "c64").unwrap();
        assert_eq!(roms["kernal"][0], 9, "the machine's folder first");
        assert_eq!(roms["basic"][0], 2);
        assert_eq!(roms["chargen"][0], 3);
        let err = match_files(&files[..1], "c64").unwrap_err();
        assert!(err.contains("basic"), "{err}");
    }

    #[test]
    fn matches_by_prefix_and_size() {
        let dir = temp_dir("flat");
        fs::write(dir.join("KERNAL-901227-03.BIN"), vec![1; 0x2000]).unwrap();
        fs::write(dir.join("basic.bin"), vec![2; 0x2000]).unwrap();
        fs::write(dir.join("characters.bin"), vec![3; 0x1000]).unwrap();
        fs::write(dir.join("char-wrong-size.bin"), vec![4; 10]).unwrap();
        let roms = load(&dir, "c64").unwrap();
        assert_eq!(roms["kernal"][0], 1);
        assert_eq!(roms["basic"][0], 2);
        assert_eq!(roms["chargen"][0], 3);
        assert!(!roms.contains_key("dos1541"));

        fs::remove_file(dir.join("basic.bin")).unwrap();
        let err = load(&dir, "c64").unwrap_err();
        assert!(err.to_string().contains("basic"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cpc_roms_per_model_and_combined() {
        let dir = temp_dir("cpc");
        fs::create_dir_all(dir.join("cpc")).unwrap();
        for (name, v) in [
            ("OS464.ROM", 1),
            ("BASIC1-0.ROM", 2),
            ("OS6128.ROM", 3),
            ("BASIC1-1.ROM", 4),
            ("AMSDOS.ROM", 5),
            ("BASIC664.ROM", 6),
        ] {
            fs::write(dir.join("cpc").join(name), vec![v; 0x4000]).unwrap();
        }
        fs::write(dir.join("cpc/cpc664.rom"), vec![7; 0x8000]).unwrap();
        let roms = load(&dir, "cpc").unwrap();
        assert_eq!(roms["os464"][0], 1);
        assert_eq!(roms["basic464"][0], 2);
        assert_eq!(roms["os6128"][0], 3);
        assert_eq!(roms["basic6128"][0], 4);
        assert_eq!(roms["amsdos"][0], 5);
        assert_eq!(roms["basic664"][0], 6);
        assert_eq!(roms["rom664"][0], 7);
        assert!(!roms.contains_key("os664"));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The 8 KB system ROM under its game's name wins over a 4 KB
    /// executive in the same folder (the 4 KB one has no Mine Storm).
    #[test]
    fn vectrex_takes_the_8k_system_rom_named_mine_storm() {
        let dir = temp_dir("vectrex");
        fs::create_dir_all(dir.join("vectrex")).unwrap();
        fs::write(dir.join("vectrex/Mine Storm (1982).vec"), vec![8; 0x2000]).unwrap();
        fs::write(dir.join("vectrex/Vectrex BIOS (1982).vec"), vec![4; 0x1000]).unwrap();
        let roms = load(&dir, "vectrex").unwrap();
        assert_eq!(roms["vectrex"].len(), 0x2000);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn atari_xl_roms_by_common_names() {
        let dir = temp_dir("atari");
        fs::create_dir_all(dir.join("atari")).unwrap();
        fs::write(dir.join("atari/ATARIXL.ROM"), vec![1; 0x4000]).unwrap();
        // The 400/800 OS-B has another size and must not match.
        fs::write(dir.join("atari/ATARIOSB.ROM"), vec![2; 0x2800]).unwrap();
        fs::write(dir.join("atari/ATARIBAS.ROM"), vec![3; 0x2000]).unwrap();
        let roms = load(&dir, "atari8").unwrap();
        assert_eq!(roms["os"][0], 1);
        assert_eq!(roms["basic"][0], 3);
        fs::remove_file(dir.join("atari/ATARIBAS.ROM")).unwrap();
        let roms = load(&dir, "atari8").unwrap();
        assert!(!roms.contains_key("basic"), "BASIC is optional");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn machine_and_drive_subfolders_come_first() {
        let dir = temp_dir("tree");
        for sub in ["c64", "vic20", "drives"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        // A stray C64 kernal at the top must not shadow the VIC-20 folder.
        fs::write(dir.join("kernal.bin"), vec![9; 0x2000]).unwrap();
        fs::write(dir.join("c64/kernal-901227-03.bin"), vec![1; 0x2000]).unwrap();
        fs::write(dir.join("c64/basic-901226-01.bin"), vec![2; 0x2000]).unwrap();
        fs::write(dir.join("c64/chargen-901225-01.bin"), vec![3; 0x1000]).unwrap();
        fs::write(dir.join("vic20/kernal.901486-02.bin"), vec![0x02; 0x2000]).unwrap();
        fs::write(dir.join("vic20/kernal.901486-06.bin"), vec![0x06; 0x2000]).unwrap();
        fs::write(dir.join("vic20/kernal.901486-07.bin"), vec![0x07; 0x2000]).unwrap();
        fs::write(dir.join("vic20/basic-901486-01.bin"), vec![4; 0x2000]).unwrap();
        fs::write(dir.join("vic20/chargen-901460-02.bin"), vec![0x02; 0x1000]).unwrap();
        fs::write(dir.join("vic20/chargen-901460-03.bin"), vec![0x03; 0x1000]).unwrap();
        fs::write(
            dir.join("drives/dos1541ii-251968-03.bin"),
            vec![0xee; 0x4000],
        )
        .unwrap();
        fs::write(
            dir.join("drives/dos1541-325302-01+901229-05.bin"),
            vec![5; 0x4000],
        )
        .unwrap();

        let c64 = load(&dir, "c64").unwrap();
        assert_eq!(c64["kernal"][0], 1);
        assert_eq!(c64["dos1541"][0], 5, "1541, not the 1541-II");

        let vic = load(&dir, "vic20").unwrap();
        assert_eq!(vic["kernal"][0], 0x07, "PAL kernal preferred");
        assert_eq!(vic["kernal-ntsc"][0], 0x06);
        assert_eq!(vic["chargen"][0], 0x03, "standard character set");
        assert_eq!(vic["basic"][0], 4);
        assert_eq!(vic["dos1541"][0], 5);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn msx_dumps_with_a_bsave_header_count_without_it() {
        let dir = temp_dir("bsave");
        let mut sub = vec![0xfe, 0x00, 0x90, 0xff, 0xcf, 0x00, 0x90];
        sub.extend([0x43, 0x44]);
        sub.resize(7 + 0x4000, 0);
        fs::write(dir.join("MSX2 Extension (19xx)(-)[R87-0000.MS2].rom"), &sub).unwrap();
        // A header that does not fit the length is left alone (not found).
        let mut odd = sub.clone();
        odd[3] = 0xfe;
        fs::write(dir.join("msx2-sub-odd.rom"), &odd).unwrap();
        fs::write(dir.join("msx-bios.rom"), vec![0; 0x8000]).unwrap();
        let roms = load(&dir, "msx").unwrap();
        assert_eq!(roms["msx2-sub"].len(), 0x4000);
        assert_eq!(&roms["msx2-sub"][..2], b"CD");
        let files = [
            ("roms/msx/msx2ext.rom".into(), sub),
            ("roms/msx/msx-bios.rom".into(), vec![0; 0x8000]),
        ];
        let found = match_files(&files, "msx").unwrap();
        assert_eq!(&found["msx2-sub"][..2], b"CD");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn machines_without_roms_need_nothing() {
        assert!(specs("sim6502").is_empty());
    }
}
