//! Positional keymaps: host key positions (W3C `KeyboardEvent.code` names,
//! as delivered by browsers and mapped from winit) to machine keys.
//!
//! A host key may produce several machine keys (C64 cursor up = SHIFT +
//! CRSR DOWN). Machine key codes follow each machine's documented encoding;
//! for the C64 and VIC-20 that is `column * 8 + row` of the keyboard matrix,
//! RESTORE 64 (see `machine-c64::keyboard`, `machine-vic20::keyboard`).

use mimic_core::input::MachineKey;

pub struct Keymap {
    pub machine: &'static str,
    entries: &'static [(&'static str, &'static [u16])],
}

impl Keymap {
    /// Machine keys for a host key, if mapped.
    pub fn lookup(&self, code: &str) -> Option<impl Iterator<Item = MachineKey>> {
        self.entries
            .iter()
            .find(|(c, _)| *c == code)
            .map(|(_, keys)| keys.iter().map(|&k| MachineKey(k)))
    }
}

const fn k(col: u16, row: u16) -> u16 {
    col * 8 + row
}

const C64_LSHIFT: u16 = k(1, 7);
const C64_RSHIFT: u16 = k(6, 4);

/// C64 keyboard laid onto a PC (US) keyboard by position. Keys the PC lacks
/// in that position: £ on Insert, ↑ on Delete, RESTORE on Page Up, = on the
/// backslash key.
const C64_POSITIONAL: &[(&str, &[u16])] = &[
    ("Backquote", &[k(7, 1)]), // ←
    ("Digit1", &[k(7, 0)]),
    ("Digit2", &[k(7, 3)]),
    ("Digit3", &[k(1, 0)]),
    ("Digit4", &[k(1, 3)]),
    ("Digit5", &[k(2, 0)]),
    ("Digit6", &[k(2, 3)]),
    ("Digit7", &[k(3, 0)]),
    ("Digit8", &[k(3, 3)]),
    ("Digit9", &[k(4, 0)]),
    ("Digit0", &[k(4, 3)]),
    ("Minus", &[k(5, 0)]),  // +
    ("Equal", &[k(5, 3)]),  // -
    ("Insert", &[k(6, 0)]), // £
    ("Home", &[k(6, 3)]),
    ("Backspace", &[k(0, 0)]), // INST/DEL
    ("Tab", &[k(7, 2)]),       // CTRL
    ("KeyQ", &[k(7, 6)]),
    ("KeyW", &[k(1, 1)]),
    ("KeyE", &[k(1, 6)]),
    ("KeyR", &[k(2, 1)]),
    ("KeyT", &[k(2, 6)]),
    ("KeyY", &[k(3, 1)]),
    ("KeyU", &[k(3, 6)]),
    ("KeyI", &[k(4, 1)]),
    ("KeyO", &[k(4, 6)]),
    ("KeyP", &[k(5, 1)]),
    ("BracketLeft", &[k(5, 6)]),  // @
    ("BracketRight", &[k(6, 1)]), // *
    ("Delete", &[k(6, 6)]),       // ↑
    ("PageUp", &[64]),            // RESTORE
    ("Escape", &[k(7, 7)]),       // RUN/STOP
    ("CapsLock", &[C64_LSHIFT]),  // SHIFT LOCK
    ("KeyA", &[k(1, 2)]),
    ("KeyS", &[k(1, 5)]),
    ("KeyD", &[k(2, 2)]),
    ("KeyF", &[k(2, 5)]),
    ("KeyG", &[k(3, 2)]),
    ("KeyH", &[k(3, 5)]),
    ("KeyJ", &[k(4, 2)]),
    ("KeyK", &[k(4, 5)]),
    ("KeyL", &[k(5, 2)]),
    ("Semicolon", &[k(5, 5)]), // :
    ("Quote", &[k(6, 2)]),     // ;
    ("Backslash", &[k(6, 5)]), // =
    ("Enter", &[k(0, 1)]),
    ("ControlLeft", &[k(7, 5)]), // C=
    ("ShiftLeft", &[C64_LSHIFT]),
    ("KeyZ", &[k(1, 4)]),
    ("KeyX", &[k(2, 7)]),
    ("KeyC", &[k(2, 4)]),
    ("KeyV", &[k(3, 7)]),
    ("KeyB", &[k(3, 4)]),
    ("KeyN", &[k(4, 7)]),
    ("KeyM", &[k(4, 4)]),
    ("Comma", &[k(5, 7)]),
    ("Period", &[k(5, 4)]),
    ("Slash", &[k(6, 7)]),
    ("ShiftRight", &[C64_RSHIFT]),
    ("ArrowDown", &[k(0, 7)]),
    ("ArrowRight", &[k(0, 2)]),
    ("ArrowUp", &[C64_RSHIFT, k(0, 7)]),
    ("ArrowLeft", &[C64_RSHIFT, k(0, 2)]),
    ("Space", &[k(7, 4)]),
    ("F1", &[k(0, 4)]),
    ("F2", &[C64_LSHIFT, k(0, 4)]),
    ("F3", &[k(0, 5)]),
    ("F4", &[C64_LSHIFT, k(0, 5)]),
    ("F5", &[k(0, 6)]),
    ("F6", &[C64_LSHIFT, k(0, 6)]),
    ("F7", &[k(0, 3)]),
    ("F8", &[C64_LSHIFT, k(0, 3)]),
];

pub static C64: Keymap = Keymap {
    machine: "c64",
    entries: C64_POSITIONAL,
};

/// C128 keyboard: the C64 layout ([`C64_POSITIONAL`], same matrix codes)
/// with the C128's own cursor keys on the arrows and its extra keys on F9
/// (ESC), F10 (HELP), F11 (TAB), End (LINE FEED), left Alt (ALT), Scroll
/// Lock (NO SCROLL), Num Lock (40/80 DISPLAY) and Caps Lock (CAPS LOCK).
/// The numeric keypad stays the joystick; the C128 keypad is not mapped.
const C128_POSITIONAL: &[(&str, &[u16])] = &[
    ("Backquote", &[k(7, 1)]), // ←
    ("Digit1", &[k(7, 0)]),
    ("Digit2", &[k(7, 3)]),
    ("Digit3", &[k(1, 0)]),
    ("Digit4", &[k(1, 3)]),
    ("Digit5", &[k(2, 0)]),
    ("Digit6", &[k(2, 3)]),
    ("Digit7", &[k(3, 0)]),
    ("Digit8", &[k(3, 3)]),
    ("Digit9", &[k(4, 0)]),
    ("Digit0", &[k(4, 3)]),
    ("Minus", &[k(5, 0)]),  // +
    ("Equal", &[k(5, 3)]),  // -
    ("Insert", &[k(6, 0)]), // £
    ("Home", &[k(6, 3)]),
    ("Backspace", &[k(0, 0)]), // INST/DEL
    ("Tab", &[k(7, 2)]),       // CTRL
    ("KeyQ", &[k(7, 6)]),
    ("KeyW", &[k(1, 1)]),
    ("KeyE", &[k(1, 6)]),
    ("KeyR", &[k(2, 1)]),
    ("KeyT", &[k(2, 6)]),
    ("KeyY", &[k(3, 1)]),
    ("KeyU", &[k(3, 6)]),
    ("KeyI", &[k(4, 1)]),
    ("KeyO", &[k(4, 6)]),
    ("KeyP", &[k(5, 1)]),
    ("BracketLeft", &[k(5, 6)]),  // @
    ("BracketRight", &[k(6, 1)]), // *
    ("Delete", &[k(6, 6)]),       // ↑
    ("PageUp", &[88]),            // RESTORE
    ("Escape", &[k(7, 7)]),       // RUN/STOP
    ("CapsLock", &[90]),          // CAPS LOCK
    ("KeyA", &[k(1, 2)]),
    ("KeyS", &[k(1, 5)]),
    ("KeyD", &[k(2, 2)]),
    ("KeyF", &[k(2, 5)]),
    ("KeyG", &[k(3, 2)]),
    ("KeyH", &[k(3, 5)]),
    ("KeyJ", &[k(4, 2)]),
    ("KeyK", &[k(4, 5)]),
    ("KeyL", &[k(5, 2)]),
    ("Semicolon", &[k(5, 5)]), // :
    ("Quote", &[k(6, 2)]),     // ;
    ("Backslash", &[k(6, 5)]), // =
    ("Enter", &[k(0, 1)]),
    ("ControlLeft", &[k(7, 5)]), // C=
    ("ShiftLeft", &[C64_LSHIFT]),
    ("KeyZ", &[k(1, 4)]),
    ("KeyX", &[k(2, 7)]),
    ("KeyC", &[k(2, 4)]),
    ("KeyV", &[k(3, 7)]),
    ("KeyB", &[k(3, 4)]),
    ("KeyN", &[k(4, 7)]),
    ("KeyM", &[k(4, 4)]),
    ("Comma", &[k(5, 7)]),
    ("Period", &[k(5, 4)]),
    ("Slash", &[k(6, 7)]),
    ("ShiftRight", &[C64_RSHIFT]),
    ("ArrowDown", &[k(10, 4)]),
    ("ArrowRight", &[k(10, 6)]),
    ("ArrowUp", &[k(10, 3)]),
    ("ArrowLeft", &[k(10, 5)]),
    ("Space", &[k(7, 4)]),
    ("F1", &[k(0, 4)]),
    ("F2", &[C64_LSHIFT, k(0, 4)]),
    ("F3", &[k(0, 5)]),
    ("F4", &[C64_LSHIFT, k(0, 5)]),
    ("F5", &[k(0, 6)]),
    ("F6", &[C64_LSHIFT, k(0, 6)]),
    ("F7", &[k(0, 3)]),
    ("F8", &[C64_LSHIFT, k(0, 3)]),
    ("F9", &[k(9, 0)]),          // ESC
    ("F10", &[k(8, 0)]),         // HELP
    ("F11", &[k(8, 3)]),         // TAB
    ("End", &[k(9, 3)]),         // LINE FEED
    ("AltLeft", &[k(10, 0)]),    // ALT
    ("ScrollLock", &[k(10, 7)]), // NO SCROLL
    ("NumLock", &[89]),          // 40/80 DISPLAY
];

pub static C128: Keymap = Keymap {
    machine: "c128",
    entries: C128_POSITIONAL,
};

const VIC20_LSHIFT: u16 = k(3, 1);
const VIC20_RSHIFT: u16 = k(4, 6);

/// VIC-20 keyboard (same layout as the C64, other matrix) on the same PC
/// keys as [`C64_POSITIONAL`].
const VIC20_POSITIONAL: &[(&str, &[u16])] = &[
    ("Backquote", &[k(1, 0)]), // ←
    ("Digit1", &[k(0, 0)]),
    ("Digit2", &[k(7, 0)]),
    ("Digit3", &[k(0, 1)]),
    ("Digit4", &[k(7, 1)]),
    ("Digit5", &[k(0, 2)]),
    ("Digit6", &[k(7, 2)]),
    ("Digit7", &[k(0, 3)]),
    ("Digit8", &[k(7, 3)]),
    ("Digit9", &[k(0, 4)]),
    ("Digit0", &[k(7, 4)]),
    ("Minus", &[k(0, 5)]),  // +
    ("Equal", &[k(7, 5)]),  // -
    ("Insert", &[k(0, 6)]), // £
    ("Home", &[k(7, 6)]),
    ("Backspace", &[k(0, 7)]), // INST/DEL
    ("Tab", &[k(2, 0)]),       // CTRL
    ("KeyQ", &[k(6, 0)]),
    ("KeyW", &[k(1, 1)]),
    ("KeyE", &[k(6, 1)]),
    ("KeyR", &[k(1, 2)]),
    ("KeyT", &[k(6, 2)]),
    ("KeyY", &[k(1, 3)]),
    ("KeyU", &[k(6, 3)]),
    ("KeyI", &[k(1, 4)]),
    ("KeyO", &[k(6, 4)]),
    ("KeyP", &[k(1, 5)]),
    ("BracketLeft", &[k(6, 5)]),   // @
    ("BracketRight", &[k(1, 6)]),  // *
    ("Delete", &[k(6, 6)]),        // ↑
    ("PageUp", &[64]),             // RESTORE
    ("Escape", &[k(3, 0)]),        // RUN/STOP
    ("CapsLock", &[VIC20_LSHIFT]), // SHIFT LOCK
    ("KeyA", &[k(2, 1)]),
    ("KeyS", &[k(5, 1)]),
    ("KeyD", &[k(2, 2)]),
    ("KeyF", &[k(5, 2)]),
    ("KeyG", &[k(2, 3)]),
    ("KeyH", &[k(5, 3)]),
    ("KeyJ", &[k(2, 4)]),
    ("KeyK", &[k(5, 4)]),
    ("KeyL", &[k(2, 5)]),
    ("Semicolon", &[k(5, 5)]), // :
    ("Quote", &[k(2, 6)]),     // ;
    ("Backslash", &[k(5, 6)]), // =
    ("Enter", &[k(1, 7)]),
    ("ControlLeft", &[k(5, 0)]), // C=
    ("ShiftLeft", &[VIC20_LSHIFT]),
    ("KeyZ", &[k(4, 1)]),
    ("KeyX", &[k(3, 2)]),
    ("KeyC", &[k(4, 2)]),
    ("KeyV", &[k(3, 3)]),
    ("KeyB", &[k(4, 3)]),
    ("KeyN", &[k(3, 4)]),
    ("KeyM", &[k(4, 4)]),
    ("Comma", &[k(3, 5)]),
    ("Period", &[k(4, 5)]),
    ("Slash", &[k(3, 6)]),
    ("ShiftRight", &[VIC20_RSHIFT]),
    ("ArrowDown", &[k(3, 7)]),
    ("ArrowRight", &[k(2, 7)]),
    ("ArrowUp", &[VIC20_RSHIFT, k(3, 7)]),
    ("ArrowLeft", &[VIC20_RSHIFT, k(2, 7)]),
    ("Space", &[k(4, 0)]),
    ("F1", &[k(4, 7)]),
    ("F2", &[VIC20_LSHIFT, k(4, 7)]),
    ("F3", &[k(5, 7)]),
    ("F4", &[VIC20_LSHIFT, k(5, 7)]),
    ("F5", &[k(6, 7)]),
    ("F6", &[VIC20_LSHIFT, k(6, 7)]),
    ("F7", &[k(7, 7)]),
    ("F8", &[VIC20_LSHIFT, k(7, 7)]),
];

pub static VIC20: Keymap = Keymap {
    machine: "vic20",
    entries: VIC20_POSITIONAL,
};

const TED_SHIFT: u16 = k(1, 7);

/// C16/Plus/4 keyboard (`column * 8 + row`, see `machine-ted::keyboard`)
/// on the same PC keys as [`C64_POSITIONAL`]: ESC where the C64 has ←,
/// separate cursor keys, F1–F3 with F4–F6 shifted, HELP on F7.
const TED_POSITIONAL: &[(&str, &[u16])] = &[
    ("Backquote", &[k(6, 4)]), // ESC
    ("Digit1", &[k(7, 0)]),
    ("Digit2", &[k(7, 3)]),
    ("Digit3", &[k(1, 0)]),
    ("Digit4", &[k(1, 3)]),
    ("Digit5", &[k(2, 0)]),
    ("Digit6", &[k(2, 3)]),
    ("Digit7", &[k(3, 0)]),
    ("Digit8", &[k(3, 3)]),
    ("Digit9", &[k(4, 0)]),
    ("Digit0", &[k(4, 3)]),
    ("Minus", &[k(6, 6)]),     // +
    ("Equal", &[k(5, 6)]),     // -
    ("Backslash", &[k(6, 5)]), // =
    ("Insert", &[k(0, 2)]),    // £
    ("Home", &[k(7, 1)]),
    ("Backspace", &[k(0, 0)]), // INST/DEL
    ("Tab", &[k(7, 2)]),       // CTRL
    ("KeyQ", &[k(7, 6)]),
    ("KeyW", &[k(1, 1)]),
    ("KeyE", &[k(1, 6)]),
    ("KeyR", &[k(2, 1)]),
    ("KeyT", &[k(2, 6)]),
    ("KeyY", &[k(3, 1)]),
    ("KeyU", &[k(3, 6)]),
    ("KeyI", &[k(4, 1)]),
    ("KeyO", &[k(4, 6)]),
    ("KeyP", &[k(5, 1)]),
    ("BracketLeft", &[k(0, 7)]),  // @
    ("BracketRight", &[k(6, 1)]), // *
    ("Escape", &[k(7, 7)]),       // RUN/STOP
    ("CapsLock", &[TED_SHIFT]),   // SHIFT LOCK
    ("KeyA", &[k(1, 2)]),
    ("KeyS", &[k(1, 5)]),
    ("KeyD", &[k(2, 2)]),
    ("KeyF", &[k(2, 5)]),
    ("KeyG", &[k(3, 2)]),
    ("KeyH", &[k(3, 5)]),
    ("KeyJ", &[k(4, 2)]),
    ("KeyK", &[k(4, 5)]),
    ("KeyL", &[k(5, 2)]),
    ("Semicolon", &[k(5, 5)]), // :
    ("Quote", &[k(6, 2)]),     // ;
    ("Enter", &[k(0, 1)]),
    ("ControlLeft", &[k(7, 5)]), // C=
    ("ShiftLeft", &[TED_SHIFT]),
    ("KeyZ", &[k(1, 4)]),
    ("KeyX", &[k(2, 7)]),
    ("KeyC", &[k(2, 4)]),
    ("KeyV", &[k(3, 7)]),
    ("KeyB", &[k(3, 4)]),
    ("KeyN", &[k(4, 7)]),
    ("KeyM", &[k(4, 4)]),
    ("Comma", &[k(5, 7)]),
    ("Period", &[k(5, 4)]),
    ("Slash", &[k(6, 7)]),
    ("ShiftRight", &[TED_SHIFT]),
    ("ArrowUp", &[k(5, 3)]),
    ("ArrowDown", &[k(5, 0)]),
    ("ArrowLeft", &[k(6, 0)]),
    ("ArrowRight", &[k(6, 3)]),
    ("Space", &[k(7, 4)]),
    ("F1", &[k(0, 4)]),
    ("F2", &[k(0, 5)]),
    ("F3", &[k(0, 6)]),
    ("F4", &[TED_SHIFT, k(0, 4)]),
    ("F5", &[TED_SHIFT, k(0, 5)]),
    ("F6", &[TED_SHIFT, k(0, 6)]),
    ("F7", &[k(0, 3)]), // HELP
    ("F8", &[TED_SHIFT, k(0, 3)]),
];

pub static TED: Keymap = Keymap {
    machine: "plus4",
    entries: TED_POSITIONAL,
};

/// PET graphics keyboard code (`row * 8 + column`).
const fn g(row: u16, col: u16) -> u16 {
    row * 8 + col
}

/// PET business keyboard code (`100 + row * 8 + column`).
const fn b(row: u16, col: u16) -> u16 {
    100 + row * 8 + col
}

/// PET keyboards by key label: each host key names the graphics and the
/// business key with that label (see `machine-pet::keyboard`); the machine
/// ignores the codes of the keyboard it does not have. Keypad keys map to
/// the PC keypad (on the business keyboard the digits of the main row are
/// the ones SHIFT turns into `!"#$%&'()`); graphics-only symbols without
/// a PC key of their own are
/// on Page Up (@) and Page Down (?).
const PET_LABELLED: &[(&str, &[u16])] = &[
    ("Backquote", &[g(0, 5), b(9, 0)]), // ←
    ("Digit0", &[g(8, 6), b(1, 3)]),
    ("Digit1", &[g(6, 6), b(1, 0)]),
    ("Digit2", &[g(7, 6), b(0, 0)]),
    ("Digit3", &[g(6, 7), b(9, 1)]),
    ("Digit4", &[g(4, 6), b(1, 1)]),
    ("Digit5", &[g(5, 6), b(0, 1)]),
    ("Digit6", &[g(4, 7), b(9, 2)]),
    ("Digit7", &[g(2, 6), b(1, 2)]),
    ("Digit8", &[g(3, 6), b(0, 2)]),
    ("Digit9", &[g(2, 7), b(9, 3)]),
    ("Minus", &[g(8, 7), b(0, 3)]),     // -
    ("Equal", &[g(9, 7)]),              // =
    ("Backspace", &[g(1, 7), b(4, 7)]), // DEL
    ("Tab", &[b(4, 0)]),                // TAB
    ("Insert", &[g(9, 0), b(8, 0)]),    // RVS
    ("Home", &[g(0, 6), b(8, 4)]),      // HOME
    ("Delete", &[g(2, 5), b(1, 5)]),    // ↑
    ("Escape", &[g(9, 4), b(9, 4)]),    // STOP
    ("F1", &[b(2, 0)]),                 // ESC
    ("KeyA", &[g(4, 0), b(3, 0)]),
    ("KeyB", &[g(6, 2), b(6, 2)]),
    ("KeyC", &[g(6, 1), b(6, 1)]),
    ("KeyD", &[g(4, 1), b(3, 1)]),
    ("KeyE", &[g(2, 1), b(5, 1)]),
    ("KeyF", &[g(5, 1), b(2, 2)]),
    ("KeyG", &[g(4, 2), b(3, 2)]),
    ("KeyH", &[g(5, 2), b(2, 3)]),
    ("KeyI", &[g(3, 3), b(4, 5)]),
    ("KeyJ", &[g(4, 3), b(3, 3)]),
    ("KeyK", &[g(5, 3), b(2, 5)]),
    ("KeyL", &[g(4, 4), b(3, 5)]),
    ("KeyM", &[g(6, 3), b(8, 3)]),
    ("KeyN", &[g(7, 2), b(7, 2)]),
    ("KeyO", &[g(2, 4), b(5, 5)]),
    ("KeyP", &[g(3, 4), b(4, 6)]),
    ("KeyQ", &[g(2, 0), b(5, 0)]),
    ("KeyR", &[g(3, 1), b(4, 2)]),
    ("KeyS", &[g(5, 0), b(2, 1)]),
    ("KeyT", &[g(2, 2), b(5, 2)]),
    ("KeyU", &[g(2, 3), b(5, 3)]),
    ("KeyV", &[g(7, 1), b(7, 1)]),
    ("KeyW", &[g(3, 0), b(4, 1)]),
    ("KeyX", &[g(7, 0), b(8, 1)]),
    ("KeyY", &[g(3, 2), b(4, 3)]),
    ("KeyZ", &[g(6, 0), b(7, 0)]),
    ("BracketLeft", &[g(9, 1), b(5, 6)]),                 // [
    ("BracketRight", &[g(8, 2), b(2, 4)]),                // ]
    ("Backslash", &[g(1, 3), b(4, 4)]),                   // \
    ("Semicolon", &[g(6, 4), b(2, 6)]),                   // ;
    ("Quote", &[g(5, 4), b(9, 5)]),                       // :
    ("Comma", &[g(7, 3), b(7, 3)]),                       // ,
    ("Period", &[g(9, 6), b(6, 3)]),                      // .
    ("Slash", &[g(3, 7), b(8, 6)]),                       // /
    ("Enter", &[g(6, 5), b(3, 4)]),                       // RETURN
    ("NumpadEnter", &[g(6, 5), b(3, 4)]),                 // RETURN
    ("ShiftLeft", &[g(8, 0), b(6, 0)]),                   // LSHIFT
    ("ShiftRight", &[g(8, 5), b(6, 6)]),                  // RSHIFT
    ("Space", &[g(9, 2), b(8, 2)]),                       // SPACE
    ("ArrowDown", &[g(1, 6), b(5, 4)]),                   // CRSR_DOWN
    ("ArrowRight", &[g(0, 7), b(0, 5)]),                  // CRSR_RIGHT
    ("ArrowUp", &[g(8, 5), b(6, 6), g(1, 6), b(5, 4)]),   // SHIFT + CRSR DOWN
    ("ArrowLeft", &[g(8, 5), b(6, 6), g(0, 7), b(0, 5)]), // SHIFT + CRSR RIGHT
    ("Numpad0", &[g(8, 6), b(7, 4)]),
    ("Numpad1", &[g(6, 6), b(8, 7)]),
    ("Numpad2", &[g(7, 6), b(7, 7)]),
    ("Numpad3", &[g(6, 7), b(6, 7)]),
    ("Numpad4", &[g(4, 6), b(5, 7)]),
    ("Numpad5", &[g(5, 6), b(2, 7)]),
    ("Numpad6", &[g(4, 7), b(3, 7)]),
    ("Numpad7", &[g(2, 6), b(1, 4)]),
    ("Numpad8", &[g(3, 6), b(0, 4)]),
    ("Numpad9", &[g(2, 7), b(1, 7)]),
    ("NumpadDecimal", &[g(9, 6), b(6, 4)]),  // .
    ("NumpadSubtract", &[g(8, 7), b(0, 3)]), // -
    ("NumpadAdd", &[g(7, 7)]),               // +
    ("NumpadMultiply", &[g(5, 7)]),          // *
    ("NumpadDivide", &[g(3, 7), b(8, 6)]),   // /
    ("PageUp", &[g(8, 1), b(3, 6)]),         // @
    ("PageDown", &[g(7, 4)]),                // ?
];

pub static PET: Keymap = Keymap {
    machine: "pet",
    entries: PET_LABELLED,
};

/// Atari 800XL keys (POKEY key codes 0–63; SHIFT 64, CONTROL 65, BREAK
/// 66, START 67, SELECT 68, OPTION 69, RESET 70 — see
/// `machine-atari8::keyboard`).
const A_SHIFT: u16 = 64;
const A_CONTROL: u16 = 65;

/// Atari keyboard laid onto a PC (US) keyboard by position. The Atari's
/// `< >` sit on `- =`, its `- =` on `[ ]`, `+ *` on `' \`; the console
/// keys on F2 START, F3 SELECT, F4 OPTION, F5 RESET, F6 HELP, F7 and Pause
/// BREAK; the Atari (inverse) key on right Alt. The cursor keys are
/// CONTROL with `- = + *`, as on the machine.
const ATARI_POSITIONAL: &[(&str, &[u16])] = &[
    ("Escape", &[0x1c]),
    ("Backquote", &[0x1c]),
    ("Digit1", &[0x1f]),
    ("Digit2", &[0x1e]),
    ("Digit3", &[0x1a]),
    ("Digit4", &[0x18]),
    ("Digit5", &[0x1d]),
    ("Digit6", &[0x1b]),
    ("Digit7", &[0x33]),
    ("Digit8", &[0x35]),
    ("Digit9", &[0x30]),
    ("Digit0", &[0x32]),
    ("Minus", &[0x36]),     // <
    ("Equal", &[0x37]),     // >
    ("Backspace", &[0x34]), // DELETE/BACK S
    ("Tab", &[0x2c]),
    ("KeyQ", &[0x2f]),
    ("KeyW", &[0x2e]),
    ("KeyE", &[0x2a]),
    ("KeyR", &[0x28]),
    ("KeyT", &[0x2d]),
    ("KeyY", &[0x2b]),
    ("KeyU", &[0x0b]),
    ("KeyI", &[0x0d]),
    ("KeyO", &[0x08]),
    ("KeyP", &[0x0a]),
    ("BracketLeft", &[0x0e]),  // -
    ("BracketRight", &[0x0f]), // =
    ("Enter", &[0x0c]),
    ("NumpadEnter", &[0x0c]),
    ("ControlLeft", &[A_CONTROL]),
    ("KeyA", &[0x3f]),
    ("KeyS", &[0x3e]),
    ("KeyD", &[0x3a]),
    ("KeyF", &[0x38]),
    ("KeyG", &[0x3d]),
    ("KeyH", &[0x39]),
    ("KeyJ", &[0x01]),
    ("KeyK", &[0x05]),
    ("KeyL", &[0x00]),
    ("Semicolon", &[0x02]),
    ("Quote", &[0x06]),     // +
    ("Backslash", &[0x07]), // *
    ("CapsLock", &[0x3c]),
    ("ShiftLeft", &[A_SHIFT]),
    ("ShiftRight", &[A_SHIFT]),
    ("KeyZ", &[0x17]),
    ("KeyX", &[0x16]),
    ("KeyC", &[0x12]),
    ("KeyV", &[0x10]),
    ("KeyB", &[0x15]),
    ("KeyN", &[0x23]),
    ("KeyM", &[0x25]),
    ("Comma", &[0x20]),
    ("Period", &[0x22]),
    ("Slash", &[0x26]),
    ("AltRight", &[0x27]), // Atari / inverse
    ("Space", &[0x21]),
    ("ArrowUp", &[A_CONTROL, 0x0e]),
    ("ArrowDown", &[A_CONTROL, 0x0f]),
    ("ArrowLeft", &[A_CONTROL, 0x06]),
    ("ArrowRight", &[A_CONTROL, 0x07]),
    ("Delete", &[A_CONTROL, 0x34]), // delete character
    ("Insert", &[A_CONTROL, 0x37]), // insert character
    ("F2", &[67]),                  // START
    ("F3", &[68]),                  // SELECT
    ("F4", &[69]),                  // OPTION
    ("F5", &[70]),                  // RESET
    ("F6", &[0x11]),                // HELP
    ("F7", &[66]),                  // BREAK
    ("Pause", &[66]),
];

pub static ATARI: Keymap = Keymap {
    machine: "atari8",
    entries: ATARI_POSITIONAL,
};

/// Atari 2600: console switches on F1–F5 (machine keys 0–4, see
/// `machine-atari2600::keys`) and the two keypads as 3 × 4 key blocks in
/// reading order (1 2 3 / 4 5 6 / 7 8 9 / * 0 #): the left one on
/// 1 2 3 / Q W E / A S D / Z X C (codes 16–27), the right one on
/// 8 9 0 / I O P / K L ; / , . / (codes 32–43).
const ATARI2600_POSITIONAL: &[(&str, &[u16])] = &[
    ("F1", &[1]), // SELECT
    ("F2", &[0]), // RESET
    ("F3", &[2]), // colour / black and white
    ("F4", &[3]), // left difficulty A/B
    ("F5", &[4]), // right difficulty A/B
    ("Digit1", &[16]),
    ("Digit2", &[17]),
    ("Digit3", &[18]),
    ("KeyQ", &[19]),
    ("KeyW", &[20]),
    ("KeyE", &[21]),
    ("KeyA", &[22]),
    ("KeyS", &[23]),
    ("KeyD", &[24]),
    ("KeyZ", &[25]),
    ("KeyX", &[26]),
    ("KeyC", &[27]),
    ("Digit8", &[32]),
    ("Digit9", &[33]),
    ("Digit0", &[34]),
    ("KeyI", &[35]),
    ("KeyO", &[36]),
    ("KeyP", &[37]),
    ("KeyK", &[38]),
    ("KeyL", &[39]),
    ("Semicolon", &[40]),
    ("Comma", &[41]),
    ("Period", &[42]),
    ("Slash", &[43]),
];

pub static ATARI2600: Keymap = Keymap {
    machine: "atari2600",
    entries: ATARI2600_POSITIONAL,
};

/// ColecoVision: the two controllers' keypads (machine keys 16–30 and
/// 32–46, see `machine-coleco::keys`): port 1 on the digit row (1–9, 0,
/// the minus key for *, the equals key for #, the brackets for the Super
/// Action purple and blue buttons, X for the right fire button), port 2 on
/// the numeric keypad (its multiply and divide keys for * and #, its plus
/// key for the right fire button).
const COLECO_POSITIONAL: &[(&str, &[u16])] = &[
    ("Digit1", &[16]),
    ("Digit2", &[17]),
    ("Digit3", &[18]),
    ("Digit4", &[19]),
    ("Digit5", &[20]),
    ("Digit6", &[21]),
    ("Digit7", &[22]),
    ("Digit8", &[23]),
    ("Digit9", &[24]),
    ("Minus", &[25]),
    ("Digit0", &[26]),
    ("Equal", &[27]),
    ("BracketLeft", &[28]),
    ("BracketRight", &[29]),
    ("KeyX", &[30]),
    ("Numpad1", &[32]),
    ("Numpad2", &[33]),
    ("Numpad3", &[34]),
    ("Numpad4", &[35]),
    ("Numpad5", &[36]),
    ("Numpad6", &[37]),
    ("Numpad7", &[38]),
    ("Numpad8", &[39]),
    ("Numpad9", &[40]),
    ("NumpadMultiply", &[41]),
    ("Numpad0", &[42]),
    ("NumpadDivide", &[43]),
    ("NumpadAdd", &[46]),
];

pub static COLECO: Keymap = Keymap {
    machine: "coleco",
    entries: COLECO_POSITIONAL,
};

/// TI-99/4A: column × 8 + row of its matrix (see `machine-ti99::keyboard`).
/// Alt is FCTN, Caps Lock the latching ALPHA LOCK (48). For convenience
/// the arrows are FCTN + E/S/D/X, Backspace FCTN + S (left), Delete
/// FCTN + 1 (DEL), Escape FCTN + 9 (BACK), F4 FCTN + 4 (CLEAR), `-`
/// SHIFT + `/`.
const TI99_POSITIONAL: &[(&str, &[u16])] = &[
    ("Equal", &[0]),
    ("Space", &[1]),
    ("Enter", &[2]),
    ("NumpadEnter", &[2]),
    ("AltLeft", &[4]),
    ("AltRight", &[4]),
    ("ShiftLeft", &[5]),
    ("ShiftRight", &[5]),
    ("ControlLeft", &[6]),
    ("ControlRight", &[6]),
    ("Period", &[8]),
    ("KeyL", &[9]),
    ("KeyO", &[10]),
    ("Digit9", &[11]),
    ("Digit2", &[12]),
    ("KeyS", &[13]),
    ("KeyW", &[14]),
    ("KeyX", &[15]),
    ("Comma", &[16]),
    ("KeyK", &[17]),
    ("KeyI", &[18]),
    ("Digit8", &[19]),
    ("Digit3", &[20]),
    ("KeyD", &[21]),
    ("KeyE", &[22]),
    ("KeyC", &[23]),
    ("KeyM", &[24]),
    ("KeyJ", &[25]),
    ("KeyU", &[26]),
    ("Digit7", &[27]),
    ("Digit4", &[28]),
    ("KeyF", &[29]),
    ("KeyR", &[30]),
    ("KeyV", &[31]),
    ("KeyN", &[32]),
    ("KeyH", &[33]),
    ("KeyY", &[34]),
    ("Digit6", &[35]),
    ("Digit5", &[36]),
    ("KeyG", &[37]),
    ("KeyT", &[38]),
    ("KeyB", &[39]),
    ("Slash", &[40]),
    ("Semicolon", &[41]),
    ("KeyP", &[42]),
    ("Digit0", &[43]),
    ("Digit1", &[44]),
    ("KeyA", &[45]),
    ("KeyQ", &[46]),
    ("KeyZ", &[47]),
    ("CapsLock", &[48]),
    ("ArrowUp", &[4, 22]),
    ("ArrowLeft", &[4, 13]),
    ("ArrowRight", &[4, 21]),
    ("ArrowDown", &[4, 15]),
    ("Backspace", &[4, 13]),
    ("Delete", &[4, 44]),
    ("Escape", &[4, 11]),
    ("F4", &[4, 28]),
    ("Minus", &[5, 40]),
];

pub static TI99: Keymap = Keymap {
    machine: "ti99",
    entries: TI99_POSITIONAL,
};

/// BBC Micro: the internal key number, row × 16 + column (see
/// `machine-bbc::keyboard`). F10 is f0, Backspace DELETE, End COPY, the
/// grave accent key `_`/£, `[` `@`, `]` `[`, `'` `:`, `#` `]`, `=` `^`,
/// left Alt SHIFT LOCK, Pause BREAK (machine key 0x100). The numeric keypad is the Master's keypad (on
/// the Model B and B+ its digits, `-`, `/`, `.` and Enter type the main
/// keys).
const BBC_POSITIONAL: &[(&str, &[u16])] = &[
    ("ShiftLeft", &[0x00]),
    ("ShiftRight", &[0x00]),
    ("ControlLeft", &[0x01]),
    ("ControlRight", &[0x01]),
    ("Escape", &[0x70]),
    ("F10", &[0x20]),
    ("F1", &[0x71]),
    ("F2", &[0x72]),
    ("F3", &[0x73]),
    ("F4", &[0x14]),
    ("F5", &[0x74]),
    ("F6", &[0x75]),
    ("F7", &[0x16]),
    ("F8", &[0x76]),
    ("F9", &[0x77]),
    ("Pause", &[0x100]),
    ("Digit1", &[0x30]),
    ("Digit2", &[0x31]),
    ("Digit3", &[0x11]),
    ("Digit4", &[0x12]),
    ("Digit5", &[0x13]),
    ("Digit6", &[0x34]),
    ("Digit7", &[0x24]),
    ("Digit8", &[0x15]),
    ("Digit9", &[0x26]),
    ("Digit0", &[0x27]),
    ("Minus", &[0x17]),
    ("Equal", &[0x18]),
    ("Backquote", &[0x28]),
    ("IntlBackslash", &[0x78]),
    ("Tab", &[0x60]),
    ("KeyQ", &[0x10]),
    ("KeyW", &[0x21]),
    ("KeyE", &[0x22]),
    ("KeyR", &[0x33]),
    ("KeyT", &[0x23]),
    ("KeyY", &[0x44]),
    ("KeyU", &[0x35]),
    ("KeyI", &[0x25]),
    ("KeyO", &[0x36]),
    ("KeyP", &[0x37]),
    ("BracketLeft", &[0x47]),
    ("BracketRight", &[0x38]),
    ("CapsLock", &[0x40]),
    ("AltLeft", &[0x50]),
    ("KeyA", &[0x41]),
    ("KeyS", &[0x51]),
    ("KeyD", &[0x32]),
    ("KeyF", &[0x43]),
    ("KeyG", &[0x53]),
    ("KeyH", &[0x54]),
    ("KeyJ", &[0x45]),
    ("KeyK", &[0x46]),
    ("KeyL", &[0x56]),
    ("Semicolon", &[0x57]),
    ("Quote", &[0x48]),
    ("Backslash", &[0x58]),
    ("Enter", &[0x49]),
    ("KeyZ", &[0x61]),
    ("KeyX", &[0x42]),
    ("KeyC", &[0x52]),
    ("KeyV", &[0x63]),
    ("KeyB", &[0x64]),
    ("KeyN", &[0x55]),
    ("KeyM", &[0x65]),
    ("Comma", &[0x66]),
    ("Period", &[0x67]),
    ("Slash", &[0x68]),
    ("Space", &[0x62]),
    ("Backspace", &[0x59]),
    ("End", &[0x69]),
    ("ArrowLeft", &[0x19]),
    ("ArrowRight", &[0x79]),
    ("ArrowUp", &[0x39]),
    ("ArrowDown", &[0x29]),
    ("Numpad0", &[0x6a]),
    ("Numpad1", &[0x6b]),
    ("Numpad2", &[0x7c]),
    ("Numpad3", &[0x6c]),
    ("Numpad4", &[0x7a]),
    ("Numpad5", &[0x7b]),
    ("Numpad6", &[0x1a]),
    ("Numpad7", &[0x1b]),
    ("Numpad8", &[0x2a]),
    ("Numpad9", &[0x2b]),
    ("NumpadAdd", &[0x3a]),
    ("NumpadSubtract", &[0x3b]),
    ("NumpadDivide", &[0x4a]),
    ("NumpadMultiply", &[0x5b]),
    ("NumpadDecimal", &[0x4c]),
    ("NumpadComma", &[0x5c]),
    ("NumpadEnter", &[0x3c]),
];

/// MEGA65: the C65 matrix (column × 8 + row, see
/// `machine-mega65::keyboard`; columns 0–7 the C64's). Backspace INST/DEL,
/// Home CLR/HOME, Insert £, Delete ↑, Page Up RESTORE, End RUN/STOP,
/// Escape ESC, Tab TAB, left Ctrl CTRL, left Windows key MEGA, left Alt
/// ALT, Caps Lock CAPS LOCK, Page Down HELP, Scroll Lock NO SCROLL; the
/// four arrows are the four cursor keys; F1–F11 the odd function keys
/// with SHIFT for the even ones, Print Screen F13.
const MEGA65_POSITIONAL: &[(&str, &[u16])] = &[
    ("Backquote", &[k(7, 1)]), // ←
    ("Digit1", &[k(7, 0)]),
    ("Digit2", &[k(7, 3)]),
    ("Digit3", &[k(1, 0)]),
    ("Digit4", &[k(1, 3)]),
    ("Digit5", &[k(2, 0)]),
    ("Digit6", &[k(2, 3)]),
    ("Digit7", &[k(3, 0)]),
    ("Digit8", &[k(3, 3)]),
    ("Digit9", &[k(4, 0)]),
    ("Digit0", &[k(4, 3)]),
    ("Minus", &[k(5, 0)]),  // +
    ("Equal", &[k(5, 3)]),  // -
    ("Insert", &[k(6, 0)]), // £
    ("Home", &[k(6, 3)]),
    ("Backspace", &[k(0, 0)]), // INST/DEL
    ("Tab", &[k(8, 1)]),
    ("KeyQ", &[k(7, 6)]),
    ("KeyW", &[k(1, 1)]),
    ("KeyE", &[k(1, 6)]),
    ("KeyR", &[k(2, 1)]),
    ("KeyT", &[k(2, 6)]),
    ("KeyY", &[k(3, 1)]),
    ("KeyU", &[k(3, 6)]),
    ("KeyI", &[k(4, 1)]),
    ("KeyO", &[k(4, 6)]),
    ("KeyP", &[k(5, 1)]),
    ("BracketLeft", &[k(5, 6)]),  // @
    ("BracketRight", &[k(6, 1)]), // *
    ("Delete", &[k(6, 6)]),       // ↑
    ("PageUp", &[72]),            // RESTORE
    ("End", &[k(7, 7)]),          // RUN/STOP
    ("Escape", &[k(8, 7)]),       // ESC
    ("CapsLock", &[73]),          // CAPS LOCK
    ("KeyA", &[k(1, 2)]),
    ("KeyS", &[k(1, 5)]),
    ("KeyD", &[k(2, 2)]),
    ("KeyF", &[k(2, 5)]),
    ("KeyG", &[k(3, 2)]),
    ("KeyH", &[k(3, 5)]),
    ("KeyJ", &[k(4, 2)]),
    ("KeyK", &[k(4, 5)]),
    ("KeyL", &[k(5, 2)]),
    ("Semicolon", &[k(5, 5)]), // :
    ("Quote", &[k(6, 2)]),     // ;
    ("Backslash", &[k(6, 5)]), // =
    ("Enter", &[k(0, 1)]),
    ("NumpadEnter", &[k(0, 1)]),
    ("ControlLeft", &[k(7, 2)]),  // CTRL
    ("ControlRight", &[k(7, 2)]), // CTRL
    ("MetaLeft", &[k(7, 5)]),     // MEGA
    ("AltLeft", &[k(8, 2)]),      // ALT
    ("ShiftLeft", &[C64_LSHIFT]),
    ("KeyZ", &[k(1, 4)]),
    ("KeyX", &[k(2, 7)]),
    ("KeyC", &[k(2, 4)]),
    ("KeyV", &[k(3, 7)]),
    ("KeyB", &[k(3, 4)]),
    ("KeyN", &[k(4, 7)]),
    ("KeyM", &[k(4, 4)]),
    ("Comma", &[k(5, 7)]),
    ("Period", &[k(5, 4)]),
    ("Slash", &[k(6, 7)]),
    ("ShiftRight", &[C64_RSHIFT]),
    ("ArrowDown", &[k(0, 7)]),
    ("ArrowRight", &[k(0, 2)]),
    ("ArrowUp", &[75]),
    ("ArrowLeft", &[74]),
    ("Space", &[k(7, 4)]),
    ("PageDown", &[k(8, 3)]),   // HELP
    ("ScrollLock", &[k(8, 0)]), // NO SCROLL
    ("F1", &[k(0, 4)]),
    ("F2", &[C64_LSHIFT, k(0, 4)]),
    ("F3", &[k(0, 5)]),
    ("F4", &[C64_LSHIFT, k(0, 5)]),
    ("F5", &[k(0, 6)]),
    ("F6", &[C64_LSHIFT, k(0, 6)]),
    ("F7", &[k(0, 3)]),
    ("F8", &[C64_LSHIFT, k(0, 3)]),
    ("F9", &[k(8, 4)]),
    ("F10", &[C64_LSHIFT, k(8, 4)]),
    ("F11", &[k(8, 5)]),
    ("PrintScreen", &[k(8, 6)]), // F13
];

pub static MEGA65: Keymap = Keymap {
    machine: "mega65",
    entries: MEGA65_POSITIONAL,
};

pub static BBC: Keymap = Keymap {
    machine: "bbc",
    entries: BBC_POSITIONAL,
};

/// NES: controller 1's buttons (machine keys 0-3, see `machine-nes::keys`):
/// X = A, Z = B, right Shift = Select, Enter = Start; the cross is the
/// joystick (cursor keys, Space also A).
const NES_POSITIONAL: &[(&str, &[u16])] = &[
    ("KeyX", &[0]),
    ("KeyZ", &[1]),
    ("ShiftRight", &[2]),
    ("Enter", &[3]),
];

pub static NES: Keymap = Keymap {
    machine: "nes",
    entries: NES_POSITIONAL,
};

/// Game Boy: the buttons beside the cross (machine keys 0-3, see
/// `machine-gameboy::keys`), laid out as on the NES: X = A, Z = B, right
/// Shift = Select, Enter = Start; the cross is the joystick (cursor keys,
/// Space also A).
pub static GAMEBOY: Keymap = Keymap {
    machine: "gameboy",
    entries: NES_POSITIONAL,
};

/// Channel F / Saba Videoplay: the console's buttons 1–4 (machine keys
/// 0–3, see `machine-channelf::keys`) on the digits 1–4, and what the hand
/// controller does besides its four directions (machine keys 4–7): Q and
/// E twist it counter-clockwise and clockwise, W pulls it up, S pushes it
/// down; the directions are the joystick (cursor keys, Space also pushes).
const CHANNELF_POSITIONAL: &[(&str, &[u16])] = &[
    ("Digit1", &[0]),
    ("Digit2", &[1]),
    ("Digit3", &[2]),
    ("Digit4", &[3]),
    ("KeyQ", &[4]),
    ("KeyE", &[5]),
    ("KeyW", &[6]),
    ("KeyS", &[7]),
];

pub static CHANNELF: Keymap = Keymap {
    machine: "channelf",
    entries: CHANNELF_POSITIONAL,
};

/// SNES: controller 1's buttons (machine keys 0-7 = B A Select Start Y X
/// L R, see `machine-snes::keys`): Z = B, X = A, A = Y, S = X, Q = L,
/// W = R, right Shift = Select, Enter = Start; the cross is the joystick
/// (cursor keys, Space also B).
const SNES_POSITIONAL: &[(&str, &[u16])] = &[
    ("KeyZ", &[0]),
    ("KeyX", &[1]),
    ("ShiftRight", &[2]),
    ("Enter", &[3]),
    ("KeyA", &[4]),
    ("KeyS", &[5]),
    ("KeyQ", &[6]),
    ("KeyW", &[7]),
];

pub static SNES: Keymap = Keymap {
    machine: "snes",
    entries: SNES_POSITIONAL,
};

/// Vectrex: controller 1's buttons 1–4 (machine keys 16–19, see
/// `machine-vectrex::keys`) on Z X C V, a row like on the controller; the
/// stick is the joystick (cursor keys, Space also button 1).
const VECTREX_POSITIONAL: &[(&str, &[u16])] = &[
    ("KeyZ", &[16]),
    ("KeyX", &[17]),
    ("KeyC", &[18]),
    ("KeyV", &[19]),
];

pub static VECTREX: Keymap = Keymap {
    machine: "vectrex",
    entries: VECTREX_POSITIONAL,
};

/// Amstrad CPC keys: `line * 8 + bit` of the keyboard matrix (see
/// `machine-cpc::keyboard`).
const fn cpc(line: u16, bit: u16) -> u16 {
    line * 8 + bit
}

/// CPC keyboard laid onto a PC (US) keyboard by position: the CPC's
/// `- ^` on `- =`, `@ [` on `[ ]`, `: ;` on `; '`, `]` on the backslash
/// key, `\` on the ISO key; DEL on Backspace, CLR on Delete, COPY on
/// left Alt; the function keys f0–f9 and f. on the numeric keypad (and
/// F1–F10), the small ENTER on the keypad's Enter.
const CPC_POSITIONAL: &[(&str, &[u16])] = &[
    ("Escape", &[cpc(8, 2)]),
    ("Digit1", &[cpc(8, 0)]),
    ("Digit2", &[cpc(8, 1)]),
    ("Digit3", &[cpc(7, 1)]),
    ("Digit4", &[cpc(7, 0)]),
    ("Digit5", &[cpc(6, 1)]),
    ("Digit6", &[cpc(6, 0)]),
    ("Digit7", &[cpc(5, 1)]),
    ("Digit8", &[cpc(5, 0)]),
    ("Digit9", &[cpc(4, 1)]),
    ("Digit0", &[cpc(4, 0)]),
    ("Minus", &[cpc(3, 1)]),
    ("Equal", &[cpc(3, 0)]),     // ^
    ("Backspace", &[cpc(9, 7)]), // DEL
    ("Delete", &[cpc(2, 0)]),    // CLR
    ("Tab", &[cpc(8, 4)]),
    ("KeyQ", &[cpc(8, 3)]),
    ("KeyW", &[cpc(7, 3)]),
    ("KeyE", &[cpc(7, 2)]),
    ("KeyR", &[cpc(6, 2)]),
    ("KeyT", &[cpc(6, 3)]),
    ("KeyY", &[cpc(5, 3)]),
    ("KeyU", &[cpc(5, 2)]),
    ("KeyI", &[cpc(4, 3)]),
    ("KeyO", &[cpc(4, 2)]),
    ("KeyP", &[cpc(3, 3)]),
    ("BracketLeft", &[cpc(3, 2)]),  // @
    ("BracketRight", &[cpc(2, 1)]), // [
    ("Enter", &[cpc(2, 2)]),        // RETURN
    ("CapsLock", &[cpc(8, 6)]),
    ("KeyA", &[cpc(8, 5)]),
    ("KeyS", &[cpc(7, 4)]),
    ("KeyD", &[cpc(7, 5)]),
    ("KeyF", &[cpc(6, 5)]),
    ("KeyG", &[cpc(6, 4)]),
    ("KeyH", &[cpc(5, 4)]),
    ("KeyJ", &[cpc(5, 5)]),
    ("KeyK", &[cpc(4, 5)]),
    ("KeyL", &[cpc(4, 4)]),
    ("Semicolon", &[cpc(3, 5)]), // :
    ("Quote", &[cpc(3, 4)]),     // ;
    ("Backslash", &[cpc(2, 3)]), // ]
    ("ShiftLeft", &[cpc(2, 5)]),
    ("ShiftRight", &[cpc(2, 5)]),
    ("IntlBackslash", &[cpc(2, 6)]), // backslash
    ("KeyZ", &[cpc(8, 7)]),
    ("KeyX", &[cpc(7, 7)]),
    ("KeyC", &[cpc(7, 6)]),
    ("KeyV", &[cpc(6, 7)]),
    ("KeyB", &[cpc(6, 6)]),
    ("KeyN", &[cpc(5, 6)]),
    ("KeyM", &[cpc(4, 6)]),
    ("Comma", &[cpc(4, 7)]),
    ("Period", &[cpc(3, 7)]),
    ("Slash", &[cpc(3, 6)]),
    ("ControlLeft", &[cpc(2, 7)]),
    ("ControlRight", &[cpc(2, 7)]),
    ("AltLeft", &[cpc(1, 1)]), // COPY
    ("Space", &[cpc(5, 7)]),
    ("ArrowUp", &[cpc(0, 0)]),
    ("ArrowRight", &[cpc(0, 1)]),
    ("ArrowDown", &[cpc(0, 2)]),
    ("ArrowLeft", &[cpc(1, 0)]),
    ("Numpad0", &[cpc(1, 7)]),
    ("Numpad1", &[cpc(1, 5)]),
    ("Numpad2", &[cpc(1, 6)]),
    ("Numpad3", &[cpc(0, 5)]),
    ("Numpad4", &[cpc(2, 4)]),
    ("Numpad5", &[cpc(1, 4)]),
    ("Numpad6", &[cpc(0, 4)]),
    ("Numpad7", &[cpc(1, 2)]),
    ("Numpad8", &[cpc(1, 3)]),
    ("Numpad9", &[cpc(0, 3)]),
    ("NumpadDecimal", &[cpc(0, 7)]),
    ("NumpadEnter", &[cpc(0, 6)]), // ENTER
    ("F1", &[cpc(1, 5)]),
    ("F2", &[cpc(1, 6)]),
    ("F3", &[cpc(0, 5)]),
    ("F4", &[cpc(2, 4)]),
    ("F5", &[cpc(1, 4)]),
    ("F6", &[cpc(0, 4)]),
    ("F7", &[cpc(1, 2)]),
    ("F8", &[cpc(1, 3)]),
    ("F9", &[cpc(0, 3)]),
    ("F10", &[cpc(1, 7)]),
];

/// Amiga keyboard laid onto a PC (US) keyboard by position; machine keys
/// are the Amiga's raw key codes (HRM, keyboard appendix; see
/// `machine-amiga::keyboard`). HELP on Insert, the keypad's ( and ) on
/// Num Lock and Scroll Lock, the Amiga keys on the Windows/Command keys,
/// both Ctrl keys on CTRL.
const AMIGA_POSITIONAL: &[(&str, &[u16])] = &[
    ("Backquote", &[0x00]),
    ("Digit1", &[0x01]),
    ("Digit2", &[0x02]),
    ("Digit3", &[0x03]),
    ("Digit4", &[0x04]),
    ("Digit5", &[0x05]),
    ("Digit6", &[0x06]),
    ("Digit7", &[0x07]),
    ("Digit8", &[0x08]),
    ("Digit9", &[0x09]),
    ("Digit0", &[0x0a]),
    ("Minus", &[0x0b]),
    ("Equal", &[0x0c]),
    ("Backslash", &[0x0d]),
    ("Numpad0", &[0x0f]),
    ("KeyQ", &[0x10]),
    ("KeyW", &[0x11]),
    ("KeyE", &[0x12]),
    ("KeyR", &[0x13]),
    ("KeyT", &[0x14]),
    ("KeyY", &[0x15]),
    ("KeyU", &[0x16]),
    ("KeyI", &[0x17]),
    ("KeyO", &[0x18]),
    ("KeyP", &[0x19]),
    ("BracketLeft", &[0x1a]),
    ("BracketRight", &[0x1b]),
    ("Numpad1", &[0x1d]),
    ("Numpad2", &[0x1e]),
    ("Numpad3", &[0x1f]),
    ("KeyA", &[0x20]),
    ("KeyS", &[0x21]),
    ("KeyD", &[0x22]),
    ("KeyF", &[0x23]),
    ("KeyG", &[0x24]),
    ("KeyH", &[0x25]),
    ("KeyJ", &[0x26]),
    ("KeyK", &[0x27]),
    ("KeyL", &[0x28]),
    ("Semicolon", &[0x29]),
    ("Quote", &[0x2a]),
    ("Numpad4", &[0x2d]),
    ("Numpad5", &[0x2e]),
    ("Numpad6", &[0x2f]),
    ("IntlBackslash", &[0x30]),
    ("KeyZ", &[0x31]),
    ("KeyX", &[0x32]),
    ("KeyC", &[0x33]),
    ("KeyV", &[0x34]),
    ("KeyB", &[0x35]),
    ("KeyN", &[0x36]),
    ("KeyM", &[0x37]),
    ("Comma", &[0x38]),
    ("Period", &[0x39]),
    ("Slash", &[0x3a]),
    ("NumpadDecimal", &[0x3c]),
    ("Numpad7", &[0x3d]),
    ("Numpad8", &[0x3e]),
    ("Numpad9", &[0x3f]),
    ("Space", &[0x40]),
    ("Backspace", &[0x41]),
    ("Tab", &[0x42]),
    ("NumpadEnter", &[0x43]),
    ("Enter", &[0x44]),
    ("Escape", &[0x45]),
    ("Delete", &[0x46]),
    ("NumpadSubtract", &[0x4a]),
    ("ArrowUp", &[0x4c]),
    ("ArrowDown", &[0x4d]),
    ("ArrowRight", &[0x4e]),
    ("ArrowLeft", &[0x4f]),
    ("F1", &[0x50]),
    ("F2", &[0x51]),
    ("F3", &[0x52]),
    ("F4", &[0x53]),
    ("F5", &[0x54]),
    ("F6", &[0x55]),
    ("F7", &[0x56]),
    ("F8", &[0x57]),
    ("F9", &[0x58]),
    ("F10", &[0x59]),
    ("NumLock", &[0x5a]),
    ("ScrollLock", &[0x5b]),
    ("NumpadDivide", &[0x5c]),
    ("NumpadMultiply", &[0x5d]),
    ("NumpadAdd", &[0x5e]),
    ("Insert", &[0x5f]),
    ("ShiftLeft", &[0x60]),
    ("ShiftRight", &[0x61]),
    ("CapsLock", &[0x62]),
    ("ControlLeft", &[0x63]),
    ("ControlRight", &[0x63]),
    ("AltLeft", &[0x64]),
    ("AltRight", &[0x65]),
    ("MetaLeft", &[0x66]),
    ("MetaRight", &[0x67]),
];

pub static AMIGA: Keymap = Keymap {
    machine: "amiga",
    entries: AMIGA_POSITIONAL,
};

pub static CPC: Keymap = Keymap {
    machine: "cpc",
    entries: CPC_POSITIONAL,
};

/// ZX81: row · 5 + column of its 8 × 5 matrix (see
/// `machine-zx81::keyboard`). Letters, digits, SHIFT, SPACE, NEW LINE
/// (Enter) and `.`; the keyword symbols come from SHIFT on the machine.
const ZX81_POSITIONAL: &[(&str, &[u16])] = &[
    ("ShiftLeft", &[0]),
    ("ShiftRight", &[0]),
    ("KeyZ", &[1]),
    ("KeyX", &[2]),
    ("KeyC", &[3]),
    ("KeyV", &[4]),
    ("KeyA", &[5]),
    ("KeyS", &[6]),
    ("KeyD", &[7]),
    ("KeyF", &[8]),
    ("KeyG", &[9]),
    ("KeyQ", &[10]),
    ("KeyW", &[11]),
    ("KeyE", &[12]),
    ("KeyR", &[13]),
    ("KeyT", &[14]),
    ("Digit1", &[15]),
    ("Digit2", &[16]),
    ("Digit3", &[17]),
    ("Digit4", &[18]),
    ("Digit5", &[19]),
    ("Digit0", &[20]),
    ("Digit9", &[21]),
    ("Digit8", &[22]),
    ("Digit7", &[23]),
    ("Digit6", &[24]),
    ("KeyP", &[25]),
    ("KeyO", &[26]),
    ("KeyI", &[27]),
    ("KeyU", &[28]),
    ("KeyY", &[29]),
    ("Enter", &[30]),
    ("NumpadEnter", &[30]),
    ("KeyL", &[31]),
    ("KeyK", &[32]),
    ("KeyJ", &[33]),
    ("KeyH", &[34]),
    ("Space", &[35]),
    ("Period", &[36]),
    ("KeyM", &[37]),
    ("KeyN", &[38]),
    ("KeyB", &[39]),
    // Convenience: Backspace = SHIFT+0 (RUBOUT), arrows = SHIFT+5…8.
    ("Backspace", &[0, 20]),
    ("ArrowLeft", &[0, 19]),
    ("ArrowDown", &[0, 24]),
    ("ArrowUp", &[0, 23]),
    ("ArrowRight", &[0, 22]),
];

pub static ZX81: Keymap = Keymap {
    machine: "zx81",
    entries: ZX81_POSITIONAL,
};

/// TRS-80 Model I: row · 8 + bit of its 8 × 8 matrix (see
/// `machine-trs80::keyboard`). `@` on `[`, `:` on `'`; Home/Delete =
/// CLEAR, Escape/End = BREAK, Backspace = ← (the ROM's backspace), `=` =
/// SHIFT + `-`.
const TRS80_POSITIONAL: &[(&str, &[u16])] = &[
    ("KeyA", &[1]),
    ("KeyB", &[2]),
    ("KeyC", &[3]),
    ("KeyD", &[4]),
    ("KeyE", &[5]),
    ("KeyF", &[6]),
    ("KeyG", &[7]),
    ("KeyH", &[8]),
    ("KeyI", &[9]),
    ("KeyJ", &[10]),
    ("KeyK", &[11]),
    ("KeyL", &[12]),
    ("KeyM", &[13]),
    ("KeyN", &[14]),
    ("KeyO", &[15]),
    ("KeyP", &[16]),
    ("KeyQ", &[17]),
    ("KeyR", &[18]),
    ("KeyS", &[19]),
    ("KeyT", &[20]),
    ("KeyU", &[21]),
    ("KeyV", &[22]),
    ("KeyW", &[23]),
    ("KeyX", &[24]),
    ("KeyY", &[25]),
    ("KeyZ", &[26]),
    ("Digit0", &[32]),
    ("Digit1", &[33]),
    ("Digit2", &[34]),
    ("Digit3", &[35]),
    ("Digit4", &[36]),
    ("Digit5", &[37]),
    ("Digit6", &[38]),
    ("Digit7", &[39]),
    ("Digit8", &[40]),
    ("Digit9", &[41]),
    ("BracketLeft", &[0]),
    ("Quote", &[42]),
    ("Semicolon", &[43]),
    ("Comma", &[44]),
    ("Minus", &[45]),
    ("Period", &[46]),
    ("Slash", &[47]),
    ("Enter", &[48]),
    ("NumpadEnter", &[48]),
    ("Home", &[49]),
    ("Delete", &[49]),
    ("Escape", &[50]),
    ("End", &[50]),
    ("ArrowUp", &[51]),
    ("ArrowDown", &[52]),
    ("ArrowLeft", &[53]),
    ("Backspace", &[53]),
    ("ArrowRight", &[54]),
    ("Space", &[55]),
    ("ShiftLeft", &[56]),
    ("ShiftRight", &[56]),
    ("Equal", &[56, 45]),
];

pub static TRS80: Keymap = Keymap {
    machine: "trs80",
    entries: TRS80_POSITIONAL,
};

/// Lobo MAX-80: row · 8 + bit of its 8 × 8 matrix (see
/// `machine-max80::keyboard`), the TRS-80's with more keys. `@` on `` ` ``,
/// `:` on `'`, `=` = SHIFT + `-`; Backspace = the key at CLEAR's place
/// (the systems' backspace), Delete and Home = the same, End and Pause =
/// BREAK, Insert = `^`, PageDown = `_`.
const MAX80_POSITIONAL: &[(&str, &[u16])] = &[
    ("KeyA", &[1]),
    ("KeyB", &[2]),
    ("KeyC", &[3]),
    ("KeyD", &[4]),
    ("KeyE", &[5]),
    ("KeyF", &[6]),
    ("KeyG", &[7]),
    ("KeyH", &[8]),
    ("KeyI", &[9]),
    ("KeyJ", &[10]),
    ("KeyK", &[11]),
    ("KeyL", &[12]),
    ("KeyM", &[13]),
    ("KeyN", &[14]),
    ("KeyO", &[15]),
    ("KeyP", &[16]),
    ("KeyQ", &[17]),
    ("KeyR", &[18]),
    ("KeyS", &[19]),
    ("KeyT", &[20]),
    ("KeyU", &[21]),
    ("KeyV", &[22]),
    ("KeyW", &[23]),
    ("KeyX", &[24]),
    ("KeyY", &[25]),
    ("KeyZ", &[26]),
    ("BracketLeft", &[27]),
    ("Backslash", &[28]),
    ("BracketRight", &[29]),
    ("Insert", &[30]),
    ("PageDown", &[31]),
    ("Digit0", &[32]),
    ("Digit1", &[33]),
    ("Digit2", &[34]),
    ("Digit3", &[35]),
    ("Digit4", &[36]),
    ("Digit5", &[37]),
    ("Digit6", &[38]),
    ("Digit7", &[39]),
    ("Digit8", &[40]),
    ("Digit9", &[41]),
    ("Backquote", &[0]),
    ("Quote", &[42]),
    ("Semicolon", &[43]),
    ("Comma", &[44]),
    ("Minus", &[45]),
    ("Period", &[46]),
    ("Slash", &[47]),
    ("Enter", &[48]),
    ("NumpadEnter", &[48]),
    ("Backspace", &[49]),
    ("Delete", &[49]),
    ("Home", &[49]),
    ("End", &[50]),
    ("Pause", &[50]),
    ("ArrowUp", &[51]),
    ("ArrowDown", &[52]),
    ("ArrowLeft", &[53]),
    ("ArrowRight", &[54]),
    ("Space", &[55]),
    ("ShiftLeft", &[56]),
    ("ShiftRight", &[56]),
    ("F1", &[57]),
    ("F2", &[58]),
    ("F3", &[59]),
    ("F4", &[60]),
    ("Escape", &[61]),
    ("ControlLeft", &[63]),
    ("ControlRight", &[63]),
    ("Equal", &[56, 45]),
];

pub static MAX80: Keymap = Keymap {
    machine: "max80",
    entries: MAX80_POSITIONAL,
};

/// Sinclair QL: row · 8 + bit of the IPC's matrix (see
/// `machine-ql::keyboard`), placed as on a UK QL; `£` on `` ` ``. No host
/// key stands for a combination (Backspace as CTRL + ←): the IPC ignores a
/// key that goes down in the same scan as a modifier, as the real one
/// does, so CTRL + ← has to be pressed as on the QL.
const QL_POSITIONAL: &[(&str, &[u16])] = &[
    ("F4", &[0]),
    ("F1", &[1]),
    ("Digit5", &[2]),
    ("F2", &[3]),
    ("F3", &[4]),
    ("F5", &[5]),
    ("Digit4", &[6]),
    ("Digit7", &[7]),
    ("Enter", &[8]),
    ("NumpadEnter", &[8]),
    ("ArrowLeft", &[9]),
    ("ArrowUp", &[10]),
    ("Escape", &[11]),
    ("ArrowRight", &[12]),
    ("Backslash", &[13]),
    ("Space", &[14]),
    ("ArrowDown", &[15]),
    ("BracketRight", &[16]),
    ("KeyZ", &[17]),
    ("Period", &[18]),
    ("KeyC", &[19]),
    ("KeyB", &[20]),
    ("Backquote", &[21]),
    ("KeyM", &[22]),
    ("Quote", &[23]),
    ("BracketLeft", &[24]),
    ("CapsLock", &[25]),
    ("KeyK", &[26]),
    ("KeyS", &[27]),
    ("KeyF", &[28]),
    ("Equal", &[29]),
    ("KeyG", &[30]),
    ("Semicolon", &[31]),
    ("KeyL", &[32]),
    ("Digit3", &[33]),
    ("KeyH", &[34]),
    ("Digit1", &[35]),
    ("KeyA", &[36]),
    ("KeyP", &[37]),
    ("KeyD", &[38]),
    ("KeyJ", &[39]),
    ("Digit9", &[40]),
    ("KeyW", &[41]),
    ("KeyI", &[42]),
    ("Tab", &[43]),
    ("KeyR", &[44]),
    ("Minus", &[45]),
    ("KeyY", &[46]),
    ("KeyO", &[47]),
    ("Digit8", &[48]),
    ("Digit2", &[49]),
    ("Digit6", &[50]),
    ("KeyQ", &[51]),
    ("KeyE", &[52]),
    ("Digit0", &[53]),
    ("KeyT", &[54]),
    ("KeyU", &[55]),
    ("ShiftLeft", &[56]),
    ("ShiftRight", &[56]),
    ("ControlLeft", &[57]),
    ("ControlRight", &[57]),
    ("AltLeft", &[58]),
    ("AltRight", &[58]),
    ("KeyX", &[59]),
    ("KeyV", &[60]),
    ("Slash", &[61]),
    ("KeyN", &[62]),
    ("Comma", &[63]),
];

pub static QL: Keymap = Keymap {
    machine: "ql",
    entries: QL_POSITIONAL,
};

/// KC85: the key numbers its keyboard sends (see
/// `machine-kc85::keyboard`), 64 = SHIFT. `^` on `=`, `:` on `;`, `+` on
/// `'`, `_` on `\`; Backspace and Delete = DEL, Insert = INS, Home =
/// HOME (shifted CLS), End = CLR, Escape = BRK, Tab and Pause = STOP,
/// CapsLock = SHIFT LOCK, F1 to F6 as labelled.
const KC85_POSITIONAL: &[(&str, &[u16])] = &[
    ("KeyA", &[1]),
    ("KeyB", &[47]),
    ("KeyC", &[55]),
    ("KeyD", &[49]),
    ("KeyE", &[8]),
    ("KeyF", &[17]),
    ("KeyG", &[41]),
    ("KeyH", &[25]),
    ("KeyI", &[32]),
    ("KeyJ", &[33]),
    ("KeyK", &[36]),
    ("KeyL", &[44]),
    ("KeyM", &[39]),
    ("KeyN", &[31]),
    ("KeyO", &[27]),
    ("KeyP", &[19]),
    ("KeyQ", &[56]),
    ("KeyR", &[48]),
    ("KeyS", &[9]),
    ("KeyT", &[16]),
    ("KeyU", &[24]),
    ("KeyV", &[23]),
    ("KeyW", &[0]),
    ("KeyX", &[15]),
    ("KeyY", &[7]),
    ("KeyZ", &[40]),
    ("Digit0", &[21]),
    ("Digit1", &[58]),
    ("Digit2", &[2]),
    ("Digit3", &[10]),
    ("Digit4", &[50]),
    ("Digit5", &[18]),
    ("Digit6", &[42]),
    ("Digit7", &[26]),
    ("Digit8", &[34]),
    ("Digit9", &[29]),
    ("Minus", &[5]),
    ("Equal", &[11]),
    ("Semicolon", &[13]),
    ("Quote", &[52]),
    ("Backslash", &[51]),
    ("Comma", &[37]),
    ("Period", &[45]),
    ("Slash", &[53]),
    ("Space", &[35]),
    ("Enter", &[63]),
    ("NumpadEnter", &[63]),
    ("Backspace", &[20]),
    ("Delete", &[20]),
    ("Insert", &[28]),
    ("Home", &[4]),
    ("End", &[12]),
    ("Escape", &[30]),
    ("Tab", &[38]),
    ("Pause", &[38]),
    ("CapsLock", &[57]),
    ("ArrowLeft", &[3]),
    ("ArrowRight", &[61]),
    ("ArrowUp", &[60]),
    ("ArrowDown", &[59]),
    ("F1", &[62]),
    ("F2", &[6]),
    ("F3", &[14]),
    ("F4", &[54]),
    ("F5", &[22]),
    ("F6", &[46]),
    ("ShiftLeft", &[64]),
    ("ShiftRight", &[64]),
];

pub static KC85: Keymap = Keymap {
    machine: "kc85",
    entries: KC85_POSITIONAL,
};

/// Sega SC-3000: row · 12 + column of its key matrix (see
/// `machine-sega8`; Charles MacDonald, "Sega SC-3000H hardware notes").
/// The punctuation sits where the Japanese layout has it: `@` and `[`
/// right of P, `:` and `]` right of L (the PC's `[`, `]`, `'` and `\`), `^`
/// and the yen key right of `-` (`=` and the PC's Intl keys). Home is HOME
/// CLR, Backspace, Delete and Insert INS DEL, Escape BREAK, Alt GRAPH, Tab
/// FUNC, Caps Lock ENG DIER'S, End the π key, F5 the RESET key.
const SEGA8_POSITIONAL: &[(&str, &[u16])] = &[
    ("Digit1", &[0]),
    ("KeyQ", &[1]),
    ("KeyA", &[2]),
    ("KeyZ", &[3]),
    ("CapsLock", &[4]),
    ("Comma", &[5]),
    ("KeyK", &[6]),
    ("KeyI", &[7]),
    ("Digit8", &[8]),
    ("Digit2", &[12]),
    ("KeyW", &[13]),
    ("KeyS", &[14]),
    ("KeyX", &[15]),
    ("Space", &[16]),
    ("Period", &[17]),
    ("KeyL", &[18]),
    ("KeyO", &[19]),
    ("Digit9", &[20]),
    ("Digit3", &[24]),
    ("KeyE", &[25]),
    ("KeyD", &[26]),
    ("KeyC", &[27]),
    ("Home", &[28]),
    ("Slash", &[29]),
    ("Semicolon", &[30]),
    ("KeyP", &[31]),
    ("Digit0", &[32]),
    ("Digit4", &[36]),
    ("KeyR", &[37]),
    ("KeyF", &[38]),
    ("KeyV", &[39]),
    ("Backspace", &[40]),
    ("Delete", &[40]),
    ("Insert", &[40]),
    ("End", &[41]),
    ("Quote", &[42]),
    ("BracketLeft", &[43]),
    ("Minus", &[44]),
    ("Digit5", &[48]),
    ("KeyT", &[49]),
    ("KeyG", &[50]),
    ("KeyB", &[51]),
    ("ArrowDown", &[53]),
    ("Backslash", &[54]),
    ("BracketRight", &[55]),
    ("Equal", &[56]),
    ("Digit6", &[60]),
    ("KeyY", &[61]),
    ("KeyH", &[62]),
    ("KeyN", &[63]),
    ("ArrowLeft", &[65]),
    ("Enter", &[66, 85]),
    ("NumpadEnter", &[66]),
    ("IntlYen", &[68]),
    ("IntlBackslash", &[68]),
    ("Tab", &[71]),
    ("Digit7", &[72]),
    ("KeyU", &[73]),
    ("KeyJ", &[74]),
    ("KeyM", &[75]),
    ("ArrowRight", &[77]),
    ("ArrowUp", &[78]),
    ("Escape", &[80]),
    ("AltLeft", &[81]),
    ("AltRight", &[81]),
    ("ControlLeft", &[82]),
    ("ControlRight", &[82]),
    ("ShiftLeft", &[83]),
    ("ShiftRight", &[83]),
    ("F5", &[84]),
    // F6: the Master System's RESET button; Enter is also PAUSE (Game
    // Gear: START).
    ("F6", &[86]),
];

pub static SEGA8: Keymap = Keymap {
    machine: "sega8",
    entries: SEGA8_POSITIONAL,
};

/// ZX Spectrum: row · 5 + column of its 8 × 5 matrix (see
/// `machine-spectrum::keyboard`). Shift is CAPS SHIFT, Ctrl and AltGr are
/// SYMBOL SHIFT (the desktop keeps the left Ctrl's P, M, D, I, R and Space
/// for its hotkeys); for convenience `.` and `,` are SYMBOL SHIFT + M / N,
/// Backspace is DELETE (CAPS SHIFT + 0), the arrows CAPS SHIFT + 5–8 and
/// Escape BREAK (CAPS SHIFT + SPACE).
const SPECTRUM_POSITIONAL: &[(&str, &[u16])] = &[
    ("ShiftLeft", &[0]),
    ("ShiftRight", &[0]),
    ("ControlLeft", &[36]),
    ("ControlRight", &[36]),
    ("AltRight", &[36]),
    ("KeyZ", &[1]),
    ("KeyX", &[2]),
    ("KeyC", &[3]),
    ("KeyV", &[4]),
    ("KeyA", &[5]),
    ("KeyS", &[6]),
    ("KeyD", &[7]),
    ("KeyF", &[8]),
    ("KeyG", &[9]),
    ("KeyQ", &[10]),
    ("KeyW", &[11]),
    ("KeyE", &[12]),
    ("KeyR", &[13]),
    ("KeyT", &[14]),
    ("Digit1", &[15]),
    ("Digit2", &[16]),
    ("Digit3", &[17]),
    ("Digit4", &[18]),
    ("Digit5", &[19]),
    ("Digit0", &[20]),
    ("Digit9", &[21]),
    ("Digit8", &[22]),
    ("Digit7", &[23]),
    ("Digit6", &[24]),
    ("KeyP", &[25]),
    ("KeyO", &[26]),
    ("KeyI", &[27]),
    ("KeyU", &[28]),
    ("KeyY", &[29]),
    ("Enter", &[30]),
    ("NumpadEnter", &[30]),
    ("KeyL", &[31]),
    ("KeyK", &[32]),
    ("KeyJ", &[33]),
    ("KeyH", &[34]),
    ("Space", &[35]),
    ("KeyM", &[37]),
    ("KeyN", &[38]),
    ("KeyB", &[39]),
    ("Period", &[36, 37]),
    ("Comma", &[36, 38]),
    ("Backspace", &[0, 20]),
    ("ArrowLeft", &[0, 19]),
    ("ArrowDown", &[0, 24]),
    ("ArrowUp", &[0, 23]),
    ("ArrowRight", &[0, 22]),
    ("Escape", &[0, 35]),
];

pub static SPECTRUM: Keymap = Keymap {
    machine: "spectrum",
    entries: SPECTRUM_POSITIONAL,
};

/// Apple II: machine keys are what a key sends unshifted on the IIe's US
/// keyboard (see `machine-apple2::keyboard`), so the PC's keys map by
/// their legends. Backspace is ← (the Apple's backspace), Delete is
/// DELETE, the Alt keys are Open Apple and Solid Apple, F5 is RESET
/// (with Ctrl on the IIe).
const APPLE2_POSITIONAL: &[(&str, &[u16])] = &[
    ("Backquote", &[0x60]),
    ("Digit1", &[0x31]),
    ("Digit2", &[0x32]),
    ("Digit3", &[0x33]),
    ("Digit4", &[0x34]),
    ("Digit5", &[0x35]),
    ("Digit6", &[0x36]),
    ("Digit7", &[0x37]),
    ("Digit8", &[0x38]),
    ("Digit9", &[0x39]),
    ("Digit0", &[0x30]),
    ("Minus", &[0x2d]),
    ("Equal", &[0x3d]),
    ("Backspace", &[0x08]),
    ("Tab", &[0x09]),
    ("KeyQ", &[0x71]),
    ("KeyW", &[0x77]),
    ("KeyE", &[0x65]),
    ("KeyR", &[0x72]),
    ("KeyT", &[0x74]),
    ("KeyY", &[0x79]),
    ("KeyU", &[0x75]),
    ("KeyI", &[0x69]),
    ("KeyO", &[0x6f]),
    ("KeyP", &[0x70]),
    ("BracketLeft", &[0x5b]),
    ("BracketRight", &[0x5d]),
    ("Backslash", &[0x5c]),
    ("CapsLock", &[0x102]),
    ("KeyA", &[0x61]),
    ("KeyS", &[0x73]),
    ("KeyD", &[0x64]),
    ("KeyF", &[0x66]),
    ("KeyG", &[0x67]),
    ("KeyH", &[0x68]),
    ("KeyJ", &[0x6a]),
    ("KeyK", &[0x6b]),
    ("KeyL", &[0x6c]),
    ("Semicolon", &[0x3b]),
    ("Quote", &[0x27]),
    ("Enter", &[0x0d]),
    ("NumpadEnter", &[0x0d]),
    ("ShiftLeft", &[0x100]),
    ("ShiftRight", &[0x100]),
    ("KeyZ", &[0x7a]),
    ("KeyX", &[0x78]),
    ("KeyC", &[0x63]),
    ("KeyV", &[0x76]),
    ("KeyB", &[0x62]),
    ("KeyN", &[0x6e]),
    ("KeyM", &[0x6d]),
    ("Comma", &[0x2c]),
    ("Period", &[0x2e]),
    ("Slash", &[0x2f]),
    ("ControlLeft", &[0x101]),
    ("ControlRight", &[0x101]),
    ("AltLeft", &[0x104]),
    ("AltRight", &[0x105]),
    ("Space", &[0x20]),
    ("Escape", &[0x1b]),
    ("Delete", &[0x7f]),
    ("ArrowLeft", &[0x08]),
    ("ArrowRight", &[0x15]),
    ("ArrowUp", &[0x0b]),
    ("ArrowDown", &[0x0a]),
    ("F5", &[0x103]),
];

pub static APPLE2: Keymap = Keymap {
    machine: "apple2",
    entries: APPLE2_POSITIONAL,
};

/// Acorn Archimedes: machine keys are the keyboard's matrix codes, row
/// times 16 plus column (`machine-archimedes::keyboard`; key numbers from
/// the RISC OS Programmer's Reference Manual). The PC's keys map by
/// position; Print Scrn is Print, Pause is Break, End is Copy.
const ARCHIMEDES_POSITIONAL: &[(&str, &[u16])] = &[
    ("Escape", &[0x00]),
    ("F1", &[0x01]),
    ("F2", &[0x02]),
    ("F3", &[0x03]),
    ("F4", &[0x04]),
    ("F5", &[0x05]),
    ("F6", &[0x06]),
    ("F7", &[0x07]),
    ("F8", &[0x08]),
    ("F9", &[0x09]),
    ("F10", &[0x0a]),
    ("F11", &[0x0b]),
    ("F12", &[0x0c]),
    ("PrintScreen", &[0x0d]),
    ("ScrollLock", &[0x0e]),
    ("Pause", &[0x0f]),
    ("Backquote", &[0x10]),
    ("Digit1", &[0x11]),
    ("Digit2", &[0x12]),
    ("Digit3", &[0x13]),
    ("Digit4", &[0x14]),
    ("Digit5", &[0x15]),
    ("Digit6", &[0x16]),
    ("Digit7", &[0x17]),
    ("Digit8", &[0x18]),
    ("Digit9", &[0x19]),
    ("Digit0", &[0x1a]),
    ("Minus", &[0x1b]),
    ("Equal", &[0x1c]),
    ("IntlBackslash", &[0x1d]),
    ("Backspace", &[0x1e]),
    ("Insert", &[0x1f]),
    ("Home", &[0x20]),
    ("PageUp", &[0x21]),
    ("NumLock", &[0x22]),
    ("NumpadDivide", &[0x23]),
    ("NumpadMultiply", &[0x24]),
    ("Tab", &[0x26]),
    ("KeyQ", &[0x27]),
    ("KeyW", &[0x28]),
    ("KeyE", &[0x29]),
    ("KeyR", &[0x2a]),
    ("KeyT", &[0x2b]),
    ("KeyY", &[0x2c]),
    ("KeyU", &[0x2d]),
    ("KeyI", &[0x2e]),
    ("KeyO", &[0x2f]),
    ("KeyP", &[0x30]),
    ("BracketLeft", &[0x31]),
    ("BracketRight", &[0x32]),
    ("Backslash", &[0x33]),
    ("Delete", &[0x34]),
    ("End", &[0x35]),
    ("PageDown", &[0x36]),
    ("Numpad7", &[0x37]),
    ("Numpad8", &[0x38]),
    ("Numpad9", &[0x39]),
    ("NumpadSubtract", &[0x3a]),
    ("ControlLeft", &[0x3b]),
    ("KeyA", &[0x3c]),
    ("KeyS", &[0x3d]),
    ("KeyD", &[0x3e]),
    ("KeyF", &[0x3f]),
    ("KeyG", &[0x40]),
    ("KeyH", &[0x41]),
    ("KeyJ", &[0x42]),
    ("KeyK", &[0x43]),
    ("KeyL", &[0x44]),
    ("Semicolon", &[0x45]),
    ("Quote", &[0x46]),
    ("Enter", &[0x47]),
    ("Numpad4", &[0x48]),
    ("Numpad5", &[0x49]),
    ("Numpad6", &[0x4a]),
    ("NumpadAdd", &[0x4b]),
    ("ShiftLeft", &[0x4c]),
    ("KeyZ", &[0x4e]),
    ("KeyX", &[0x4f]),
    ("KeyC", &[0x50]),
    ("KeyV", &[0x51]),
    ("KeyB", &[0x52]),
    ("KeyN", &[0x53]),
    ("KeyM", &[0x54]),
    ("Comma", &[0x55]),
    ("Period", &[0x56]),
    ("Slash", &[0x57]),
    ("ShiftRight", &[0x58]),
    ("ArrowUp", &[0x59]),
    ("Numpad1", &[0x5a]),
    ("Numpad2", &[0x5b]),
    ("Numpad3", &[0x5c]),
    ("CapsLock", &[0x5d]),
    ("AltLeft", &[0x5e]),
    ("Space", &[0x5f]),
    ("AltRight", &[0x60]),
    ("ControlRight", &[0x61]),
    ("ArrowLeft", &[0x62]),
    ("ArrowDown", &[0x63]),
    ("ArrowRight", &[0x64]),
    ("Numpad0", &[0x65]),
    ("NumpadDecimal", &[0x66]),
    ("NumpadEnter", &[0x67]),
];

pub static ARCHIMEDES: Keymap = Keymap {
    machine: "archimedes",
    entries: ARCHIMEDES_POSITIONAL,
};

/// Logophor 16: machine keys are USB HID usages (Keyboard/Keypad page
/// $07, "HID Usage Tables" 1.12, section 10), as Telegraph's KBDDATA
/// reports them; every PC key maps by position.
const LOGOPHOR_POSITIONAL: &[(&str, &[u16])] = &[
    ("KeyA", &[0x04]),
    ("KeyB", &[0x05]),
    ("KeyC", &[0x06]),
    ("KeyD", &[0x07]),
    ("KeyE", &[0x08]),
    ("KeyF", &[0x09]),
    ("KeyG", &[0x0a]),
    ("KeyH", &[0x0b]),
    ("KeyI", &[0x0c]),
    ("KeyJ", &[0x0d]),
    ("KeyK", &[0x0e]),
    ("KeyL", &[0x0f]),
    ("KeyM", &[0x10]),
    ("KeyN", &[0x11]),
    ("KeyO", &[0x12]),
    ("KeyP", &[0x13]),
    ("KeyQ", &[0x14]),
    ("KeyR", &[0x15]),
    ("KeyS", &[0x16]),
    ("KeyT", &[0x17]),
    ("KeyU", &[0x18]),
    ("KeyV", &[0x19]),
    ("KeyW", &[0x1a]),
    ("KeyX", &[0x1b]),
    ("KeyY", &[0x1c]),
    ("KeyZ", &[0x1d]),
    ("Digit1", &[0x1e]),
    ("Digit2", &[0x1f]),
    ("Digit3", &[0x20]),
    ("Digit4", &[0x21]),
    ("Digit5", &[0x22]),
    ("Digit6", &[0x23]),
    ("Digit7", &[0x24]),
    ("Digit8", &[0x25]),
    ("Digit9", &[0x26]),
    ("Digit0", &[0x27]),
    ("Enter", &[0x28]),
    ("Escape", &[0x29]),
    ("Backspace", &[0x2a]),
    ("Tab", &[0x2b]),
    ("Space", &[0x2c]),
    ("Minus", &[0x2d]),
    ("Equal", &[0x2e]),
    ("BracketLeft", &[0x2f]),
    ("BracketRight", &[0x30]),
    ("Backslash", &[0x31]),
    ("Semicolon", &[0x33]),
    ("Quote", &[0x34]),
    ("Backquote", &[0x35]),
    ("Comma", &[0x36]),
    ("Period", &[0x37]),
    ("Slash", &[0x38]),
    ("CapsLock", &[0x39]),
    ("F1", &[0x3a]),
    ("F2", &[0x3b]),
    ("F3", &[0x3c]),
    ("F4", &[0x3d]),
    ("F5", &[0x3e]),
    ("F6", &[0x3f]),
    ("F7", &[0x40]),
    ("F8", &[0x41]),
    ("F9", &[0x42]),
    ("F10", &[0x43]),
    ("F11", &[0x44]),
    ("F12", &[0x45]),
    ("PrintScreen", &[0x46]),
    ("ScrollLock", &[0x47]),
    ("Pause", &[0x48]),
    ("Insert", &[0x49]),
    ("Home", &[0x4a]),
    ("PageUp", &[0x4b]),
    ("Delete", &[0x4c]),
    ("End", &[0x4d]),
    ("PageDown", &[0x4e]),
    ("ArrowRight", &[0x4f]),
    ("ArrowLeft", &[0x50]),
    ("ArrowDown", &[0x51]),
    ("ArrowUp", &[0x52]),
    ("NumLock", &[0x53]),
    ("NumpadDivide", &[0x54]),
    ("NumpadMultiply", &[0x55]),
    ("NumpadSubtract", &[0x56]),
    ("NumpadAdd", &[0x57]),
    ("NumpadEnter", &[0x58]),
    ("Numpad1", &[0x59]),
    ("Numpad2", &[0x5a]),
    ("Numpad3", &[0x5b]),
    ("Numpad4", &[0x5c]),
    ("Numpad5", &[0x5d]),
    ("Numpad6", &[0x5e]),
    ("Numpad7", &[0x5f]),
    ("Numpad8", &[0x60]),
    ("Numpad9", &[0x61]),
    ("Numpad0", &[0x62]),
    ("NumpadDecimal", &[0x63]),
    ("IntlBackslash", &[0x64]),
    ("ContextMenu", &[0x65]),
    ("ControlLeft", &[0xe0]),
    ("ShiftLeft", &[0xe1]),
    ("AltLeft", &[0xe2]),
    ("MetaLeft", &[0xe3]),
    ("ControlRight", &[0xe4]),
    ("ShiftRight", &[0xe5]),
    ("AltRight", &[0xe6]),
    ("MetaRight", &[0xe7]),
];

pub static LOGOPHOR: Keymap = Keymap {
    machine: "logophor16",
    entries: LOGOPHOR_POSITIONAL,
};

/// IMSAI 8080: the keys of its serial terminal, with the Apple II's codes
/// (what a key sends unshifted, see `machine-imsai::keys`).
pub static IMSAI: Keymap = Keymap {
    machine: "imsai",
    entries: APPLE2_POSITIONAL,
};

/// IBM 029 card punch: the same codes as the IMSAI's terminal (see
/// `machine-keypunch::keys`).
pub static KEYPUNCH: Keymap = Keymap {
    machine: "keypunch",
    entries: APPLE2_POSITIONAL,
};

/// Macintosh: machine keys are the Mac key codes (Inside Macintosh; the
/// ADB keyboard's codes, see `machine-mac::keyboard`). The PC's keys map
/// by position on a US layout; Alt is Command (next to the space bar, as
/// on the Mac), the Windows keys are Option, NumLock is the keypad's
/// Clear. The M0110 (128K/512K) has no keypad, arrows or Escape.
const MAC_POSITIONAL: &[(&str, &[u16])] = &[
    ("Backquote", &[0x32]),
    ("Digit1", &[0x12]),
    ("Digit2", &[0x13]),
    ("Digit3", &[0x14]),
    ("Digit4", &[0x15]),
    ("Digit5", &[0x17]),
    ("Digit6", &[0x16]),
    ("Digit7", &[0x1a]),
    ("Digit8", &[0x1c]),
    ("Digit9", &[0x19]),
    ("Digit0", &[0x1d]),
    ("Minus", &[0x1b]),
    ("Equal", &[0x18]),
    ("Backspace", &[0x33]),
    ("Tab", &[0x30]),
    ("KeyQ", &[0x0c]),
    ("KeyW", &[0x0d]),
    ("KeyE", &[0x0e]),
    ("KeyR", &[0x0f]),
    ("KeyT", &[0x11]),
    ("KeyY", &[0x10]),
    ("KeyU", &[0x20]),
    ("KeyI", &[0x22]),
    ("KeyO", &[0x1f]),
    ("KeyP", &[0x23]),
    ("BracketLeft", &[0x21]),
    ("BracketRight", &[0x1e]),
    ("Backslash", &[0x2a]),
    ("CapsLock", &[0x39]),
    ("KeyA", &[0x00]),
    ("KeyS", &[0x01]),
    ("KeyD", &[0x02]),
    ("KeyF", &[0x03]),
    ("KeyG", &[0x05]),
    ("KeyH", &[0x04]),
    ("KeyJ", &[0x26]),
    ("KeyK", &[0x28]),
    ("KeyL", &[0x25]),
    ("Semicolon", &[0x29]),
    ("Quote", &[0x27]),
    ("Enter", &[0x24]),
    ("ShiftLeft", &[0x38]),
    ("ShiftRight", &[0x38]),
    ("KeyZ", &[0x06]),
    ("KeyX", &[0x07]),
    ("KeyC", &[0x08]),
    ("KeyV", &[0x09]),
    ("KeyB", &[0x0b]),
    ("KeyN", &[0x2d]),
    ("KeyM", &[0x2e]),
    ("Comma", &[0x2b]),
    ("Period", &[0x2f]),
    ("Slash", &[0x2c]),
    ("ControlLeft", &[0x36]),
    ("ControlRight", &[0x36]),
    ("MetaLeft", &[0x3a]),
    ("MetaRight", &[0x3a]),
    ("AltLeft", &[0x37]),
    ("AltRight", &[0x37]),
    ("Space", &[0x31]),
    ("Escape", &[0x35]),
    ("ArrowLeft", &[0x7b]),
    ("ArrowRight", &[0x7c]),
    ("ArrowDown", &[0x7d]),
    ("ArrowUp", &[0x7e]),
    ("NumLock", &[0x47]),
    ("NumpadEqual", &[0x51]),
    ("NumpadDivide", &[0x4b]),
    ("NumpadMultiply", &[0x43]),
    ("Numpad7", &[0x59]),
    ("Numpad8", &[0x5b]),
    ("Numpad9", &[0x5c]),
    ("NumpadSubtract", &[0x4e]),
    ("Numpad4", &[0x56]),
    ("Numpad5", &[0x57]),
    ("Numpad6", &[0x58]),
    ("NumpadAdd", &[0x45]),
    ("Numpad1", &[0x53]),
    ("Numpad2", &[0x54]),
    ("Numpad3", &[0x55]),
    ("NumpadEnter", &[0x4c]),
    ("Numpad0", &[0x52]),
    ("NumpadDecimal", &[0x41]),
];

pub static MAC: Keymap = Keymap {
    machine: "mac",
    entries: MAC_POSITIONAL,
};

/// MSX (international layout): `row * 8 + bit` of the 11 × 8 matrix (see
/// `machine-msx`). GRAPH is the left Alt key, CODE the right one, STOP is
/// End, SELECT Page Up and the dead key Page Down. The numeric keypad stays
/// the joystick; the MSX's keypad (rows 9 and 10) is not mapped.
const MSX_POSITIONAL: &[(&str, &[u16])] = &[
    ("Digit0", &[k(0, 0)]),
    ("Digit1", &[k(0, 1)]),
    ("Digit2", &[k(0, 2)]),
    ("Digit3", &[k(0, 3)]),
    ("Digit4", &[k(0, 4)]),
    ("Digit5", &[k(0, 5)]),
    ("Digit6", &[k(0, 6)]),
    ("Digit7", &[k(0, 7)]),
    ("Digit8", &[k(1, 0)]),
    ("Digit9", &[k(1, 1)]),
    ("Minus", &[k(1, 2)]),
    ("Equal", &[k(1, 3)]),
    ("Backslash", &[k(1, 4)]),
    ("BracketLeft", &[k(1, 5)]),
    ("BracketRight", &[k(1, 6)]),
    ("Semicolon", &[k(1, 7)]),
    ("Quote", &[k(2, 0)]),
    ("Backquote", &[k(2, 1)]),
    ("Comma", &[k(2, 2)]),
    ("Period", &[k(2, 3)]),
    ("Slash", &[k(2, 4)]),
    ("PageDown", &[k(2, 5)]), // dead key
    ("KeyA", &[k(2, 6)]),
    ("KeyB", &[k(2, 7)]),
    ("KeyC", &[k(3, 0)]),
    ("KeyD", &[k(3, 1)]),
    ("KeyE", &[k(3, 2)]),
    ("KeyF", &[k(3, 3)]),
    ("KeyG", &[k(3, 4)]),
    ("KeyH", &[k(3, 5)]),
    ("KeyI", &[k(3, 6)]),
    ("KeyJ", &[k(3, 7)]),
    ("KeyK", &[k(4, 0)]),
    ("KeyL", &[k(4, 1)]),
    ("KeyM", &[k(4, 2)]),
    ("KeyN", &[k(4, 3)]),
    ("KeyO", &[k(4, 4)]),
    ("KeyP", &[k(4, 5)]),
    ("KeyQ", &[k(4, 6)]),
    ("KeyR", &[k(4, 7)]),
    ("KeyS", &[k(5, 0)]),
    ("KeyT", &[k(5, 1)]),
    ("KeyU", &[k(5, 2)]),
    ("KeyV", &[k(5, 3)]),
    ("KeyW", &[k(5, 4)]),
    ("KeyX", &[k(5, 5)]),
    ("KeyY", &[k(5, 6)]),
    ("KeyZ", &[k(5, 7)]),
    ("ShiftLeft", &[k(6, 0)]),
    ("ShiftRight", &[k(6, 0)]),
    ("ControlLeft", &[k(6, 1)]),
    ("ControlRight", &[k(6, 1)]),
    ("AltLeft", &[k(6, 2)]),  // GRAPH
    ("CapsLock", &[k(6, 3)]), // CAPS
    ("AltRight", &[k(6, 4)]), // CODE
    ("F1", &[k(6, 5)]),
    ("F2", &[k(6, 6)]),
    ("F3", &[k(6, 7)]),
    ("F4", &[k(7, 0)]),
    ("F5", &[k(7, 1)]),
    ("Escape", &[k(7, 2)]),
    ("Tab", &[k(7, 3)]),
    ("End", &[k(7, 4)]), // STOP
    ("Backspace", &[k(7, 5)]),
    ("PageUp", &[k(7, 6)]), // SELECT
    ("Enter", &[k(7, 7)]),
    ("NumpadEnter", &[k(7, 7)]),
    ("Space", &[k(8, 0)]),
    ("Home", &[k(8, 1)]),
    ("Insert", &[k(8, 2)]),
    ("Delete", &[k(8, 3)]),
    ("ArrowLeft", &[k(8, 4)]),
    ("ArrowUp", &[k(8, 5)]),
    ("ArrowDown", &[k(8, 6)]),
    ("ArrowRight", &[k(8, 7)]),
];

pub static MSX: Keymap = Keymap {
    machine: "msx",
    entries: MSX_POSITIONAL,
};

/// The positional keymap for a machine id.
pub fn positional(machine: &str) -> Option<&'static Keymap> {
    match machine {
        "c64" | "ultimate64" => Some(&C64),
        "c128" => Some(&C128),
        "vic20" => Some(&VIC20),
        "pet" => Some(&PET),
        "plus4" | "c16" => Some(&TED),
        "atari8" => Some(&ATARI),
        "atari2600" => Some(&ATARI2600),
        "coleco" => Some(&COLECO),
        "msx" => Some(&MSX),
        "ti99" => Some(&TI99),
        "bbc" => Some(&BBC),
        "mega65" => Some(&MEGA65),
        "nes" => Some(&NES),
        "gameboy" => Some(&GAMEBOY),
        "channelf" => Some(&CHANNELF),
        "snes" => Some(&SNES),
        "vectrex" => Some(&VECTREX),
        "cpc" => Some(&CPC),
        "amiga" => Some(&AMIGA),
        "zx81" => Some(&ZX81),
        "trs80" => Some(&TRS80),
        "max80" => Some(&MAX80),
        "ql" => Some(&QL),
        "kc85" => Some(&KC85),
        "sega8" => Some(&SEGA8),
        "spectrum" => Some(&SPECTRUM),
        "apple2" => Some(&APPLE2),
        "imsai" => Some(&IMSAI),
        "keypunch" => Some(&KEYPUNCH),
        "archimedes" => Some(&ARCHIMEDES),
        "mac" => Some(&MAC),
        "logophor16" => Some(&LOGOPHOR),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atari_keys_are_reachable_once() {
        let mut seen = std::collections::BTreeMap::new();
        for (code, keys) in ATARI_POSITIONAL {
            if let [single] = keys {
                *seen.entry(*single).or_insert(0) += 1;
            }
            assert!(keys.iter().all(|&k| k <= 70), "{code}");
        }
        // Every key code of the 800XL keyboard (the 1200XL's F1–F4 and the
        // unused codes have no key).
        let unused = [0x03, 0x04, 0x09, 0x13, 0x14, 0x19, 0x24, 0x29, 0x31, 0x3b];
        for k in (0..64).filter(|k| !unused.contains(k)) {
            assert!(seen.contains_key(&k), "key code {k:#04x} unreachable");
        }
        assert_eq!(positional("atari8").unwrap().machine, "atari8");
        let vcs = positional("atari2600").unwrap();
        let codes: Vec<u16> = ATARI2600_POSITIONAL.iter().map(|(_, k)| k[0]).collect();
        assert_eq!(codes.len(), 5 + 24);
        assert!(vcs.lookup("KeyC").unwrap().eq([MachineKey(27)]));
    }

    #[test]
    fn cpc_keys_are_reachable() {
        let mut seen = std::collections::BTreeSet::new();
        for (_, keys) in CPC_POSITIONAL {
            seen.extend(keys.iter().copied());
        }
        for code in 0..80u16 {
            // Line 9 bits 0-6 are joystick 0 (fire 3 included).
            let joystick = code / 8 == 9 && code % 8 < 7;
            assert_eq!(seen.contains(&code), !joystick, "key {code}");
        }
        assert_eq!(positional("cpc").unwrap().machine, "cpc");
    }

    type Entries = &'static [(&'static str, &'static [u16])];

    /// Each layout with its SHIFT key, which several host keys may name.
    const MAPS: [(Entries, u16); 3] = [
        (C64_POSITIONAL, C64_LSHIFT),
        (VIC20_POSITIONAL, VIC20_LSHIFT),
        (TED_POSITIONAL, TED_SHIFT),
    ];

    #[test]
    fn every_matrix_key_is_reachable_once_as_a_single_key() {
        for (map, lshift) in MAPS {
            let mut seen = [0u8; 65];
            for (_, keys) in map {
                if let [single] = keys {
                    seen[usize::from(*single)] += 1;
                }
            }
            // SHIFT is also on CapsLock (SHIFT LOCK), and on the Plus/4 on
            // both shift keys.
            seen[usize::from(lshift)] = seen[usize::from(lshift)].min(1);
            // The C16/Plus/4 has no RESTORE.
            if map == TED_POSITIONAL {
                seen[64] = 1;
            }
            assert!(seen.iter().all(|&n| n == 1), "{seen:?}");
        }
    }

    #[test]
    fn host_names_are_unique() {
        for (map, _) in MAPS {
            let mut names: Vec<_> = map.iter().map(|(n, _)| *n).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), map.len());
        }
    }

    #[test]
    fn c128_adds_its_own_keys() {
        let mut names: Vec<_> = C128_POSITIONAL.iter().map(|(n, _)| *n).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), C128_POSITIONAL.len());
        let up: Vec<_> = C128.lookup("ArrowUp").unwrap().collect();
        assert_eq!(up, [MachineKey(k(10, 3))], "no SHIFT needed");
        assert_eq!(C128.lookup("NumLock").unwrap().next(), Some(MachineKey(89)));
        // Every C64 matrix key is still reachable on its own, except the
        // matrix cursor keys (CRSR → and ↓): the arrows use the dedicated ones.
        for code in (0..64u16).filter(|&c| c != k(0, 2) && c != k(0, 7)) {
            assert!(
                C128_POSITIONAL.iter().any(|(_, keys)| keys == &[code]),
                "matrix key {code}"
            );
        }
    }

    #[test]
    fn pet_codes_are_in_range_and_host_names_unique() {
        let mut names: Vec<_> = PET_LABELLED.iter().map(|(n, _)| *n).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), PET_LABELLED.len());
        for (_, keys) in PET_LABELLED {
            assert!(keys.iter().all(|&k| k < 80 || (100..180).contains(&k)));
        }
        let a: Vec<_> = PET.lookup("KeyA").unwrap().collect();
        assert_eq!(a, [MachineKey(g(4, 0)), MachineKey(b(3, 0))]);
    }

    #[test]
    fn both_layouts_use_the_same_host_keys() {
        let names = |map: Entries| {
            let mut n: Vec<_> = map.iter().map(|(n, _)| *n).collect();
            n.sort_unstable();
            n
        };
        assert_eq!(names(C64_POSITIONAL), names(VIC20_POSITIONAL));
        let ted = names(TED_POSITIONAL);
        assert!(ted.iter().all(|n| names(C64_POSITIONAL).contains(n)));
    }

    #[test]
    fn cursor_up_is_shift_plus_down() {
        let keys: Vec<_> = C64.lookup("ArrowUp").unwrap().collect();
        assert_eq!(keys, [MachineKey(C64_RSHIFT), MachineKey(k(0, 7))]);
        assert!(C64.lookup("NumLock").is_none());
    }
}
