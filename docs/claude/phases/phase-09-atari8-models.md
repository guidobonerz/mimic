# Phase 9: Atari 8-bit models

Part of the project's instructions for Claude Code; the core is `CLAUDE.md` at the repository root, the index of these files is its section "Further documentation".

| # | Phase | Est. | Gate |
| --- | --- | --- | --- |
| 9 | Atari 8-bit models as configuration of `machine-atari8`: 400/800 (OS-A/B, four joystick ports, no PORTB banking, RESET as NMI), 65XE, 130XE (128 KB, PORTB banking with separate CPU/ANTIC access) | 2 wk | all boot their OS; Acid800 on the 130XE as on the 800XL; a 130XE bank-switching test program |

## Result

Phase 9 done 2026-10-22 on the user's request before Phase 8's blocks: 400/800 with OS-B boot to BASIC (cartridge) or the memo pad, 65XE and 130XE boot to BASIC, Acid800 on the 130XE 52/57 like the 800XL (57/57 on both since 2026-11-02, see `phase-05-atari-800xl.md`), the 130XE's CPU/ANTIC bank switching covered by machine tests)..

## Backlog detail

- **Atari 8-bit models** (Phase 9; configuration of `machine-atari8`, Phase 5 ships the 800XL only): **400** (and 800: OS-A/B, four joystick ports, no PORTB banking, RESET as NMI), **65XE** (800XL hardware in XE case), **130XE** (128 KB, PORTB banking with separate CPU/ANTIC access).
