#!/usr/bin/env python3
"""Fetch Vectrex screen overlays into the overlay folder.

    python tools/fetch_vectrex_overlays.py [target-dir] [--force]

Default target: the `vectrex` folder of the overlay directory
(`EMU_OVERLAY_DIR`, else `~/.mimic/overlays`). Downloads the PNGs of Raph
Koster's collection "vectrex-overlays" (pictures gathered from around the
net and cleaned up, 2019), pinned to one commit, and saves each under the
name of its game, so `media_backends::overlays` finds it by the cartridge's
name (`Armor Attack (1982).vec` → `armorattack.png`; tags in brackets, case
and punctuation do not matter, a short name may stand for a longer title:
`startrek.png` for "Star Trek - The Motion Picture"). Mine Storm, the game
built into the Vectrex, is `minestorm.png`.

The overlays are artwork of the games' makers and the collection names no
licence: they are an optional download into the user's folder, never
committed (as ROMs, golden rule 6). Stdlib only; files already there are
kept unless --force is given.

Source: https://github.com/raphkoster/vectrex-overlays
"""

import os
import pathlib
import sys
import urllib.parse
import urllib.request

REPO = "raphkoster/vectrex-overlays"
COMMIT = "1be7dfc0eef8c96cb7d60fb4c66b8a2b287f1ca2"
RAW = f"https://raw.githubusercontent.com/{REPO}/{COMMIT}/"

# The collection's file -> the name it is saved under (the game's title as
# cartridge files usually carry it). Files not listed keep their name.
RENAME = {
    "Dark_Tower_Proto.png": "Dark Tower.png",
    "Tour_De_France_Proto.png": "Tour de France.png",
    "Moon Lander Demo by Clay Cowgill (1997) (PD).png": "Moon Lander.png",
    "Spike Hoppin' by John Dondzila (1997) (PD).png": "Spike Hoppin.png",
    "Omega Chase (Final Version) (1998) (PD).png": "Omega Chase.png",
    "VEC-VectorPatrol-overlay-vgo.png": "Vector Patrol.png",
    "VEC-VectorPilot-overlay2-vgo.png": "Vector Pilot.png",
    "VEC-Vectrexians-overlay-vgo.png": "Vectrexians.png",
    "minestorm2.png": "Mine Storm II.png",
    "narzod.png": "Fortress of Narzod.png",
    "headsup.png": "Heads Up.png",
    "thrustoverlay_200dpi.png": "Thrust.png",
    "stunt-cycle-overlay-ver1-01-fw.png": "Stunt Cycle.png",
    "spacewar.png": None,  # the same picture as spacewars.png
    "Vectrex Pong (1999) (PD).png": None,  # (1998) is taken; same game
}


def overlay_dir():
    env = os.environ.get("EMU_OVERLAY_DIR")
    base = pathlib.Path(env) if env else pathlib.Path.home() / ".mimic" / "overlays"
    return base / "vectrex"


def get(url):
    req = urllib.request.Request(url, headers={"User-Agent": "mimic-fetch"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return r.read()


def file_list():
    import json

    tree = json.loads(get(f"https://api.github.com/repos/{REPO}/git/trees/{COMMIT}"))
    return sorted(e["path"] for e in tree["tree"] if e["type"] == "blob" and e["path"].lower().endswith(".png"))


def main(argv):
    force = "--force" in argv
    args = [a for a in argv if a != "--force"]
    target = pathlib.Path(args[0]) if args else overlay_dir()
    target.mkdir(parents=True, exist_ok=True)
    saved = kept = failed = 0
    for name in file_list():
        out = RENAME.get(name, name)
        if out is None:
            continue
        dest = target / out
        if dest.exists() and not force:
            kept += 1
            continue
        try:
            data = get(RAW + urllib.parse.quote(name))
        except OSError as e:
            print(f"  {name}: {e}", file=sys.stderr)
            failed += 1
            continue
        if not data.startswith(b"\x89PNG\r\n\x1a\n"):
            print(f"  {name}: not a PNG", file=sys.stderr)
            failed += 1
            continue
        dest.write_bytes(data)
        saved += 1
        print(f"  {out}")
    print(f"{target}: {saved} saved, {kept} already there, {failed} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
