//! Media side panel (Shift+Alt+→ or a click on its handle): the machine's disk
//! drives, datasette and cartridge slot at the window's right edge, each
//! with its state, its image, one button that mounts an empty slot (green)
//! or ejects a full one (red), and one to save; a tape slot has a second
//! line with its keys (Play, Rec, Stop, Rew). A thin rule on a line of its
//! own separates one slot from the next.
//!
//! The list comes from the core traits only (`media_slots`, through
//! [`crate::footer::Slot`]), so every machine gets the panel without a line
//! of its own; a machine without such a slot gets neither panel nor handle.
//! The panel is a picture at window resolution, drawn like the footer and
//! the console panel; closed, only a thin handle remains.

use mimic_core::media::MediaKind;
use noto_sans_mono_bitmap::{get_raster_width, FontWeight, RasterHeight};

use crate::emu::TapeKey;
use crate::footer::{self, Rgb, Slot, Strip, BACKGROUND, BUSY, BUTTON, DIM, ERROR, TEXT};

/// Characters a line of the open panel holds.
const COLUMNS: usize = 34;
const HANDLE: Rgb = [0x30, 0x30, 0x30];
/// The toggle button: green mounts, red ejects.
const MOUNT: Rgb = [0x1e, 0x7a, 0x3c];
const EJECT: Rgb = [0xa8, 0x2c, 0x2c];
/// The pill on Save: unsaved changes.
const DIRTY: Rgb = [0xff, 0x30, 0x30];
const PILL_WIDTH: usize = 8;
const PILL_HEIGHT: usize = 5;
/// The rule between two slots.
const SEPARATOR: Rgb = [0x50, 0x50, 0x50];
const TITLE: &str = "MEDIA";

/// What a click on the panel does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Toggle,
    Mount(u8, MediaKind),
    Eject(u8),
    Save(u8),
    Tape(u8, TapeKey),
    /// The slot's Autostart checkbox: the next image mounted there is
    /// loaded and run from the running system (no reset).
    Autostart(u8),
}

/// A clickable area in panel pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub x0: usize,
    pub x1: usize,
    pub y0: usize,
    pub y1: usize,
    pub action: Action,
}

/// The panel as a picture.
pub struct Picture {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub hits: Vec<Hit>,
    /// The largest useful scroll offset, in lines.
    pub max_scroll: usize,
}

/// The action at panel pixel (`x`, `y`).
pub fn hit(hits: &[Hit], x: usize, y: usize) -> Option<Action> {
    hits.iter()
        .find(|h| (h.x0..h.x1).contains(&x) && (h.y0..h.y1).contains(&y))
        .map(|h| h.action)
}

fn char_width(size: RasterHeight) -> usize {
    get_raster_width(FontWeight::Regular, size)
}

/// Width of the closed panel: the handle, in window pixels.
pub fn handle_width(size: RasterHeight) -> u32 {
    (char_width(size) + 6) as u32
}

/// Width of the open panel, handle included.
pub fn open_width(size: RasterHeight) -> u32 {
    handle_width(size) + (char_width(size) * (COLUMNS + 2)) as u32
}

/// `text` in at most `max` characters, keeping both ends: the numbers of a
/// disk set are at the end of its file names.
fn fit(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_string();
    }
    let keep = max.saturating_sub(3);
    let tail = keep / 2;
    let head = keep - tail;
    let start: String = chars[..head].iter().collect();
    let end: String = chars[chars.len() - tail..].iter().collect();
    format!("{start}...{end}")
}

fn state(s: &Slot) -> (String, Rgb) {
    let track = s.status.track.map(|t| format!(" T{t}")).unwrap_or_default();
    if s.status.error {
        (format!("ERROR{track}"), ERROR)
    } else if s.status.active {
        (format!("busy{track}"), BUSY)
    } else if s.inserted {
        (format!("idle{track}"), TEXT)
    } else {
        ("empty".into(), DIM)
    }
}

/// A small red pill from `x` on at the top of the line, its corners cut.
fn pill(strip: &mut Strip, x: usize) {
    for y in 1..1 + PILL_HEIGHT {
        let corner = y == 1 || y == PILL_HEIGHT;
        for px in x..x + PILL_WIDTH {
            if corner && (px == x || px == x + PILL_WIDTH - 1) {
                continue;
            }
            let i = (y * strip.width + px) * 4;
            strip.px[i..i + 3].copy_from_slice(&DIRTY);
        }
    }
}

/// One line of buttons: Mount or Eject by the slot's state, the Autostart
/// checkbox where the machine can start the slot's medium, then Save, grey
/// and without a hit area on an empty slot.
fn buttons(strip: &mut Strip, x: usize, line: usize, s: &Slot, hits: &mut Vec<(usize, Hit)>) {
    let mut x = x;
    let toggle = if s.inserted {
        ("Eject", Action::Eject(s.id), true, EJECT)
    } else {
        ("Mount", Action::Mount(s.id, s.kind), true, MOUNT)
    };
    let mut row = vec![toggle];
    if let Some(on) = s.autostart {
        let label = if on { "[x] Autostart" } else { "[ ] Autostart" };
        row.push((label, Action::Autostart(s.id), true, BUTTON));
    }
    row.push(("Save", Action::Save(s.id), s.inserted, BUTTON));
    for (label, action, live, colour) in row {
        let text = format!(" {label} ");
        let w = strip.text_width(&text);
        strip.fill(x, x + w, 2, colour);
        strip.text(x, &text, if live { TEXT } else { DIM });
        if s.dirty && matches!(action, Action::Save(_)) {
            pill(strip, x + w - PILL_WIDTH);
        }
        if live {
            let hit = Hit {
                x0: x,
                x1: x + w,
                y0: 0,
                y1: 0,
                action,
            };
            hits.push((line, hit));
        }
        x += w + char_width(strip.size);
    }
}

/// Rows above and below a button's face.
const BUTTON_INSET: usize = 2;

/// Draw a tape key's symbol centred in the button at `x0..x0 + w`: ▶ play,
/// ● record, ■ stop, ◀◀ rewind (the panel's font has no such glyphs).
fn tape_symbol(strip: &mut Strip, x0: usize, w: usize, key: TapeKey, colour: Rgb) {
    let rows = strip.px.len() / 4 / strip.width;
    let face = rows.saturating_sub(2 * BUTTON_INSET);
    // The symbol's height: about half the face, odd for a sharp point.
    let s = (face / 2).max(5) | 1;
    let top = BUTTON_INSET + (face - s.min(face)) / 2;
    let mut put = |x: usize, y: usize| {
        if x < strip.width && y < rows {
            let i = (y * strip.width + x) * 4;
            strip.px[i..i + 3].copy_from_slice(&colour);
        }
    };
    // A triangle `len` wide, pointing right or left, its back at `bx`.
    let mut triangle = |bx: usize, len: usize, right: bool| {
        for r in 0..s {
            let dist = (2 * r + 1).abs_diff(s);
            let n = (len * (s - dist)).div_ceil(s);
            for c in 0..n {
                put(if right { bx + c } else { bx + len - 1 - c }, top + r);
            }
        }
    };
    let cx = x0 + w / 2;
    match key {
        TapeKey::Play => {
            let len = s * 7 / 8;
            triangle(cx - len / 2, len, true);
        }
        TapeKey::Rewind => {
            let len = s * 5 / 8;
            triangle(cx - len, len, false);
            triangle(cx, len, false);
        }
        TapeKey::Stop => {
            let side = s * 7 / 8;
            for r in 0..side {
                for c in 0..side {
                    put(cx - side / 2 + c, top + (s - side) / 2 + r);
                }
            }
        }
        TapeKey::Record => {
            let rad = s as f64 / 2.0;
            for r in 0..s {
                for c in 0..s {
                    let (dx, dy) = (c as f64 + 0.5 - rad, r as f64 + 0.5 - rad);
                    if dx * dx + dy * dy <= rad * rad {
                        put(cx - s / 2 + c, top + r);
                    }
                }
            }
        }
    }
}

/// A tape slot's keys, grey and without hit areas while it is empty.
fn tape_buttons(strip: &mut Strip, x: usize, line: usize, s: &Slot, hits: &mut Vec<(usize, Hit)>) {
    let mut x = x;
    let w = 3 * char_width(strip.size);
    for key in TapeKey::ALL {
        strip.fill(x, x + w, BUTTON_INSET, BUTTON);
        let colour = match (s.inserted, key) {
            (false, _) => DIM,
            (true, TapeKey::Record) => ERROR,
            (true, _) => TEXT,
        };
        tape_symbol(strip, x, w, key, colour);
        if s.inserted {
            let action = Action::Tape(s.id, key);
            hits.push((
                line,
                Hit {
                    x0: x,
                    x1: x + w,
                    y0: 0,
                    y1: 0,
                    action,
                },
            ));
        }
        x += w + char_width(strip.size);
    }
}

/// A line with a thin rule across the panel's text columns, between two
/// slots.
fn separator(width: u32, x: usize, size: RasterHeight) -> Strip {
    let mut strip = Strip::new(width, size);
    let y = footer::height(size) as usize / 2;
    let end = strip.width.saturating_sub(char_width(size));
    for px in x..end {
        let i = (y * strip.width + px) * 4;
        strip.px[i..i + 3].copy_from_slice(&SEPARATOR);
    }
    strip
}

/// Draw the panel, `height` window pixels high, from line `scroll` on.
pub fn render(
    slots: &[Slot],
    open: bool,
    scroll: usize,
    height: u32,
    size: RasterHeight,
) -> Picture {
    let handle = handle_width(size) as usize;
    let width = if open {
        open_width(size)
    } else {
        handle_width(size)
    };
    let line_height = footer::height(size) as usize;
    let visible = (height as usize / line_height.max(1)).max(1);
    let mut lines: Vec<Strip> = Vec::new();
    // Clickable areas by content line, before scrolling.
    let mut areas: Vec<(usize, Hit)> = Vec::new();
    if open {
        let x = handle + char_width(size);
        let mut title = Strip::new(width, size);
        title.text(x, TITLE, DIM);
        lines.push(title);
        for (n, s) in slots.iter().enumerate() {
            if n > 0 {
                lines.push(separator(width, x, size));
            }
            let mut head = Strip::new(width, size);
            let after = head.text(x, s.name, TEXT);
            let (text, colour) = state(s);
            head.text(after + char_width(size), &text, colour);
            lines.push(head);
            let mut image = Strip::new(width, size);
            match (&s.file, s.inserted) {
                (Some(file), true) => image.text(x, &fit(file, COLUMNS), BUSY),
                (None, true) => image.text(x, "(inserted)", TEXT),
                _ => image.text(x, "-", DIM),
            };
            lines.push(image);
            let mut row = Strip::new(width, size);
            buttons(&mut row, x, lines.len(), s, &mut areas);
            lines.push(row);
            if s.kind == MediaKind::Tape {
                let mut keys = Strip::new(width, size);
                tape_buttons(&mut keys, x, lines.len(), s, &mut areas);
                lines.push(keys);
            }
        }
    }
    let max_scroll = lines.len().saturating_sub(visible);
    let scroll = scroll.min(max_scroll);
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for strip in lines.iter().skip(scroll).take(visible) {
        rgba.extend_from_slice(&strip.px);
    }
    rgba.truncate(width as usize * height as usize * 4);
    while rgba.len() < width as usize * height as usize * 4 {
        rgba.extend_from_slice(&[BACKGROUND[0], BACKGROUND[1], BACKGROUND[2], 255]);
    }
    // The handle over all of it, with an arrow where it opens or closes.
    let row_bytes = width as usize * 4;
    for line in rgba.chunks_exact_mut(row_bytes) {
        for x in 0..handle {
            line[x * 4..x * 4 + 3].copy_from_slice(&HANDLE);
        }
    }
    let mut arrow = Strip::new(handle as u32, size);
    arrow.fill(0, handle, 0, HANDLE);
    arrow.text(3, if open { ">" } else { "<" }, TEXT);
    for (y, line) in arrow.px.chunks_exact(handle * 4).enumerate() {
        if y < height as usize {
            rgba[y * row_bytes..y * row_bytes + handle * 4].copy_from_slice(line);
        }
    }
    let mut hits = vec![Hit {
        x0: 0,
        x1: handle,
        y0: 0,
        y1: height as usize,
        action: Action::Toggle,
    }];
    hits.extend(areas.into_iter().filter_map(|(line, h)| {
        let shown = line.checked_sub(scroll).filter(|&l| l < visible)?;
        Some(Hit {
            y0: shown * line_height,
            y1: (shown + 1) * line_height,
            ..h
        })
    }));
    Picture {
        rgba,
        width,
        height,
        hits,
        max_scroll,
    }
}

/// File name extensions the open dialog offers for a slot.
pub fn extensions(kind: MediaKind) -> &'static [&'static str] {
    match kind {
        MediaKind::Disk => &[
            "d64",
            "ssd",
            "dsd",
            "adl",
            "d71",
            "d81",
            "d80",
            "d82",
            "g64",
            "atr",
            "dsk",
            "imd",
            "dmk",
            "jv1",
            "jv3",
            "adf",
            "dms",
            "do",
            "po",
            "nib",
            "woz",
            "img",
            "image",
            "dc42",
            "diskcopy42",
            "hda",
            "hdv",
            "hfv",
            "mdr",
            "mdv",
        ],
        MediaKind::Tape => &[
            "tap", "cas", "cdt", "tzx", "p", "81", "prg", "wav", "ptp", "uef", "kcc",
        ],
        MediaKind::Cards => &["deck", "crd", "chx"],
        MediaKind::BatteryRam => &["srm", "sav"],
        MediaKind::Program => &[
            "prg", "p00", "t64", "xex", "com", "exe", "sna", "z80", "bin", "hex",
        ],
        MediaKind::Cartridge => &[
            "crt", "car", "a26", "vec", "bin", "rom", "col", "nes", "sfc", "smc", "sg", "sc",
            "sms", "gg", "md", "gen", "smd", "gb", "chf",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mimic_core::media::DriveStatus;

    #[test]
    fn program_slots_offer_their_files() {
        assert!(extensions(MediaKind::Program).contains(&"hex"));
        assert!(extensions(MediaKind::Tape).contains(&"ptp"));
    }

    const SIZE: RasterHeight = RasterHeight::Size16;
    /// Lines of a slot: state, image, buttons.
    const SLOT_LINES: usize = 3;

    fn slot(id: u8, name: &'static str, file: Option<&str>) -> Slot {
        Slot {
            id,
            name,
            kind: MediaKind::Disk,
            inserted: file.is_some(),
            status: DriveStatus::default(),
            dirty: false,
            file: file.map(String::from),
            autostart: None,
        }
    }

    #[test]
    fn an_autostart_checkbox_sits_behind_mount_and_eject() {
        let with = Slot {
            autostart: Some(true),
            ..slot(0, "drive 8", Some("game.d64"))
        };
        let p = render(std::slice::from_ref(&with), true, 0, 400, SIZE);
        let row: Vec<Action> = p
            .hits
            .iter()
            .filter(|h| h.action != Action::Toggle)
            .map(|h| h.action)
            .collect();
        assert_eq!(
            row,
            [Action::Eject(0), Action::Autostart(0), Action::Save(0)]
        );
        // Also on an empty drive: set before the disk goes in.
        let empty = Slot {
            autostart: Some(false),
            ..slot(0, "drive 8", None)
        };
        let p = render(&[empty], true, 0, 400, SIZE);
        assert!(p.hits.iter().any(|h| h.action == Action::Autostart(0)));
        // A slot the machine cannot autostart has none.
        let p = render(&[slot(0, "DF0:", None)], true, 0, 400, SIZE);
        assert!(!p
            .hits
            .iter()
            .any(|h| matches!(h.action, Action::Autostart(_))));
    }

    fn pixel(p: &Picture, x: usize, y: usize) -> Rgb {
        let i = (y * p.width as usize + x) * 4;
        [p.rgba[i], p.rgba[i + 1], p.rgba[i + 2]]
    }

    fn line_y(line: usize) -> usize {
        line * footer::height(SIZE) as usize + 2
    }

    #[test]
    fn a_closed_panel_is_only_its_handle() {
        let p = render(&[slot(0, "drive 8", None)], false, 0, 300, SIZE);
        assert_eq!(p.width, handle_width(SIZE));
        assert_eq!(p.rgba.len(), (p.width * 300 * 4) as usize);
        assert_eq!(p.hits.len(), 1);
        assert_eq!(hit(&p.hits, 1, 299), Some(Action::Toggle));
    }

    #[test]
    fn buttons_act_on_their_own_slot() {
        let slots = [slot(3, "DF0:", Some("a.adf")), slot(10, "SCSI 0", None)];
        let p = render(&slots, true, 0, 400, SIZE);
        assert_eq!(p.rgba.len(), (p.width * 400 * 4) as usize);
        let x = handle_width(SIZE) as usize + char_width(SIZE) + 2;
        // Title, then three lines a slot and a rule between two slots.
        // A full slot's one button ejects, in red.
        assert_eq!(hit(&p.hits, x, line_y(3)), Some(Action::Eject(3)));
        assert_eq!(pixel(&p, x, line_y(3) + 3), EJECT);
        assert!(!p
            .hits
            .iter()
            .any(|h| h.action == Action::Mount(3, MediaKind::Disk)));
        assert!(
            p.hits.iter().any(|h| h.action == Action::Save(3)),
            "a mounted disk can be saved"
        );
        // An empty slot's mounts, in green; there is nothing to save.
        assert_eq!(
            hit(&p.hits, x, line_y(7)),
            Some(Action::Mount(10, MediaKind::Disk))
        );
        assert_eq!(pixel(&p, x, line_y(7) + 3), MOUNT);
        // The rule between the two: one pixel row in the middle of line 4,
        // nothing to click.
        let rule = 4 * footer::height(SIZE) as usize + footer::height(SIZE) as usize / 2;
        assert_eq!(pixel(&p, x, rule), SEPARATOR);
        assert_eq!(pixel(&p, x, rule - 1), BACKGROUND);
        assert_eq!(pixel(&p, x, rule + 1), BACKGROUND);
        assert_eq!(hit(&p.hits, x, rule), None);
        // A single slot has none.
        let one = render(&slots[..1], true, 0, 400, SIZE);
        assert_eq!(pixel(&one, x, rule), BACKGROUND);
        assert!(!p
            .hits
            .iter()
            .any(|h| matches!(h.action, Action::Eject(10) | Action::Save(10))));
    }

    #[test]
    fn a_tape_slot_has_its_keys_on_a_line_of_their_own() {
        let tape = Slot {
            kind: MediaKind::Tape,
            ..slot(0, "cassette", Some("game.uef"))
        };
        let p = render(std::slice::from_ref(&tape), true, 0, 400, SIZE);
        let x = handle_width(SIZE) as usize + char_width(SIZE) + 2;
        // Title, state, image, Eject/Save, then the keys.
        assert_eq!(
            hit(&p.hits, x, line_y(4)),
            Some(Action::Tape(0, TapeKey::Play))
        );
        assert!(p
            .hits
            .iter()
            .any(|h| h.action == Action::Tape(0, TapeKey::Rewind)));
        let empty = Slot {
            inserted: false,
            file: None,
            ..tape
        };
        let p = render(&[empty], true, 0, 400, SIZE);
        assert!(!p.hits.iter().any(|h| matches!(h.action, Action::Tape(..))));
    }

    #[test]
    fn a_dirty_disk_shows_a_pill_on_save() {
        let mut slots = [slot(3, "DF0:", Some("a.adf"))];
        let save = |slots: &[Slot]| {
            let p = render(slots, true, 0, 400, SIZE);
            let s = *p.hits.iter().find(|h| h.action == Action::Save(3)).unwrap();
            pixel(&p, s.x1 - PILL_WIDTH / 2, s.y0 + 2)
        };
        assert_ne!(save(&slots), DIRTY);
        slots[0].dirty = true;
        assert_eq!(save(&slots), DIRTY);
    }

    #[test]
    fn a_short_window_scrolls_and_clicks_follow() {
        let slots: Vec<Slot> = (0..9).map(|i| slot(i, "SCSI", None)).collect();
        let height = 10 * footer::height(SIZE);
        let p = render(&slots, true, 0, height, SIZE);
        // The title, nine slots and the eight rules between them.
        assert_eq!(p.max_scroll, 1 + 9 * SLOT_LINES + 8 - 10);
        let x = handle_width(SIZE) as usize + char_width(SIZE) + 2;
        assert_eq!(
            hit(&render(&slots, true, 0, height, SIZE).hits, x, line_y(3)),
            Some(Action::Mount(0, MediaKind::Disk))
        );
        let down = render(&slots, true, 4, height, SIZE);
        assert_eq!(
            hit(&down.hits, x, line_y(3)),
            Some(Action::Mount(1, MediaKind::Disk))
        );
        // Past the end it stops at the last line.
        let far = render(&slots, true, 999, height, SIZE);
        assert_eq!(far.rgba.len(), (far.width * height * 4) as usize);
        assert!(far
            .hits
            .iter()
            .any(|h| h.action == Action::Mount(8, MediaKind::Disk)));
    }

    /// The panel as a PNG in `target/` (to look at the symbols).
    #[test]
    #[ignore]
    fn panel_picture() {
        let slots = [
            slot(0, "mdv1", Some("pacman.mdv")),
            slot(1, "mdv2", None),
            Slot {
                kind: MediaKind::Tape,
                ..slot(2, "cassette", Some("game.tap"))
            },
            Slot {
                kind: MediaKind::Tape,
                ..slot(3, "cassette 2", None)
            },
        ];
        for (size, name) in [(SIZE, "panel"), (RasterHeight::Size24, "panel-24")] {
            let p = render(&slots, true, 0, 16 * footer::height(size), size);
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../target/{name}.png"));
            let f = std::fs::File::create(path).unwrap();
            let h = p.rgba.len() as u32 / 4 / p.width;
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), p.width, h);
            e.set_color(png::ColorType::Rgba);
            e.write_header().unwrap().write_image_data(&p.rgba).unwrap();
        }
    }

    #[test]
    fn long_names_keep_both_ends() {
        assert_eq!(fit("short.adf", 34), "short.adf");
        let f = fit("SSW_6.0.8-800k_Disk1of4_with_a_long_name_too.dsk", 20);
        assert_eq!(f.chars().count(), 20);
        assert!(f.starts_with("SSW_6.0.") && f.ends_with("oo.dsk"), "{f}");
    }

    #[test]
    fn a_window_smaller_than_a_line_still_gives_a_whole_picture() {
        let p = render(&[slot(0, "drive 8", Some("a.d64"))], true, 0, 5, SIZE);
        assert_eq!(p.rgba.len(), (p.width * 5 * 4) as usize);
    }
}
