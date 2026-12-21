//! Where screen overlays come from: the user's pictures in
//! `~/.mimic/overlays/<machine>/` (`EMU_OVERLAY_DIR` instead of
//! `~/.mimic/overlays`), one PNG per game, named like the game's
//! cartridge file. Names are compared by their [`key`]: lowercase, without
//! tags in brackets and without anything but letters and digits, so
//! `Armor Attack (1982) (GCE).vec` finds `armorattack.png`. Without such a
//! match, the longest picture name of at least [`MIN_PREFIX`] characters
//! that the cartridge's name starts with is taken (`Star Trek - The Motion
//! Picture.vec` → `startrek.png`). The game built into the machine has a
//! fixed name (the Vectrex's Mine Storm: `minestorm.png`).
//! `tools/fetch_vectrex_overlays.py` fills the Vectrex's folder. Overlays are artwork of the
//! games' makers: they are never in the repository; [`video_crt::overlay`]
//! lays them over the picture (`video-crt` is a frontend stage: machines
//! never see them, golden rules 9 and 10).
//!
//! [`video_crt::overlay`]: ../../video_crt/overlay/index.html

use std::path::{Path, PathBuf};

/// The overlay folder: `EMU_OVERLAY_DIR`, else `~/.mimic/overlays`.
pub fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("EMU_OVERLAY_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(d);
    }
    ["USERPROFILE", "HOME"]
        .iter()
        .find_map(|k| std::env::var_os(k).filter(|v| !v.is_empty()))
        .map_or_else(PathBuf::new, PathBuf::from)
        .join(".mimic")
        .join("overlays")
}

/// The name of the game built into a machine (shown without a
/// cartridge), if it has one.
pub fn builtin(machine: &str) -> Option<&'static str> {
    match machine {
        "vectrex" => Some("minestorm"),
        _ => None,
    }
}

/// A picture's or cartridge's name as overlay names are compared: the file
/// stem, lowercase, without `(…)` and `[…]` tags, letters and digits only.
pub fn key(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let mut out = String::new();
    let mut depth = 0u32;
    for c in stem.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            c if depth == 0 && c.is_alphanumeric() => out.extend(c.to_lowercase()),
            _ => {}
        }
    }
    out
}

/// The shortest picture name a cartridge's name may merely start with.
pub const MIN_PREFIX: usize = 5;

/// Which of `names` (picture file names) is the overlay for the game
/// whose name is `want` (a cartridge path, or the built-in game's name):
/// the first with the same [`key`], else the longest key of at least
/// [`MIN_PREFIX`] characters that `want`'s key starts with.
pub fn pick<'a>(want: &str, names: impl IntoIterator<Item = &'a str>) -> Option<usize> {
    let want = key(want);
    if want.is_empty() {
        return None;
    }
    let mut prefix: Option<(usize, usize)> = None;
    for (i, n) in names.into_iter().enumerate() {
        let k = key(n);
        if k == want {
            return Some(i);
        }
        if k.len() >= MIN_PREFIX && want.starts_with(&k) && prefix.is_none_or(|(_, l)| k.len() > l)
        {
            prefix = Some((i, k.len()));
        }
    }
    prefix.map(|(i, _)| i)
}

/// The overlay picture for `machine` with the cartridge `cart` (its file
/// path or name; `None`: the built-in game) in `root`, if there is one.
pub fn find_in(root: &Path, machine: &str, cart: Option<&str>) -> Option<PathBuf> {
    let want = match cart {
        Some(c) => c.to_string(),
        None => builtin(machine)?.to_string(),
    };
    let mut pngs: Vec<PathBuf> = std::fs::read_dir(root.join(machine))
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
        .collect();
    pngs.sort();
    let names: Vec<String> = pngs
        .iter()
        .map(|p| {
            p.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        })
        .collect();
    let i = pick(&want, names.iter().map(String::as_str))?;
    Some(pngs.swap_remove(i))
}

/// [`find_in`] the overlay folder ([`dir`]).
pub fn find(machine: &str, cart: Option<&str>) -> Option<PathBuf> {
    find_in(&dir(), machine, cart)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_by_cartridge_name_and_the_built_in_game() {
        let root = std::env::temp_dir().join(format!("mimic-overlays-{}", std::process::id()));
        let d = root.join("vectrex");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("Scramble.PNG"), b"x").unwrap();
        std::fs::write(d.join("minestorm.png"), b"x").unwrap();
        std::fs::write(d.join("berzerk.txt"), b"x").unwrap();
        let f = find_in(&root, "vectrex", Some("C:/games/scramble.vec")).unwrap();
        assert_eq!(f.file_name().unwrap(), "Scramble.PNG");
        assert!(find_in(&root, "vectrex", None).is_some());
        assert!(find_in(&root, "vectrex", Some("berzerk.bin")).is_none());
        assert!(find_in(&root, "c64", None).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn names_match_without_tags_case_and_punctuation() {
        assert_eq!(key("C:/x/Armor Attack (1982) (GCE) [!].vec"), "armorattack");
        assert_eq!(key("Spike Hoppin'.png"), "spikehoppin");
        let names = [
            "armorattack.png",
            "blitz.png",
            "spike.png",
            "Spike Hoppin.png",
            "startrek.png",
            "pong.png",
        ];
        let p = |c: &str| pick(c, names.iter().copied());
        assert_eq!(p("Armor Attack (1982).vec"), Some(0));
        assert_eq!(p("Blitz! - Action Football (1983).bin"), Some(1));
        assert_eq!(p("Spike (1983).vec"), Some(2));
        assert_eq!(
            p("Spike Hoppin' (1997) (PD).vec"),
            Some(3),
            "exact before prefix"
        );
        assert_eq!(p("Star Trek - The Motion Picture.vec"), Some(4));
        assert_eq!(
            p("Pong Deluxe.vec"),
            None,
            "too short to stand for a prefix"
        );
        assert_eq!(p("(1983).vec"), None);
        assert_eq!(p("Berzerk.vec"), None);
    }
}
