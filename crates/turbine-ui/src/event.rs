//! Input events, shared by every front end and by the automation driver.

use crate::geom::Point;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Key {
    Char(char),
    Enter,
    Esc,
    Backspace,
    Tab,
    BackTab,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    F(u8),
    /// A modifier key pressed and let go alone ("RightShift" as a chord).
    Tap(ModKey),
}

/// A modifier key itself (for taps of one alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum ModKey {
    LeftShift,
    RightShift,
    LeftCtrl,
    RightCtrl,
    LeftAlt,
    RightAlt,
    LeftMeta,
    RightMeta,
}

impl ModKey {
    pub const ALL: [ModKey; 8] = [ModKey::LeftShift, ModKey::RightShift, ModKey::LeftCtrl, ModKey::RightCtrl, ModKey::LeftAlt, ModKey::RightAlt, ModKey::LeftMeta, ModKey::RightMeta];

    /// Its name as a chord ("RightShift").
    pub fn name(self) -> String {
        format!("{self:?}")
    }

    /// The browser's KeyboardEvent.code for it ("ShiftRight").
    pub fn from_dom_code(code: &str) -> Option<ModKey> {
        Some(match code {
            "ShiftLeft" => ModKey::LeftShift,
            "ShiftRight" => ModKey::RightShift,
            "ControlLeft" => ModKey::LeftCtrl,
            "ControlRight" => ModKey::RightCtrl,
            "AltLeft" => ModKey::LeftAlt,
            "AltRight" => ModKey::RightAlt,
            "MetaLeft" | "OSLeft" => ModKey::LeftMeta,
            "MetaRight" | "OSRight" => ModKey::RightMeta,
            _ => return None,
        })
    }

    /// An X/xkb keycode (what Qt's nativeScanCode is on Linux).
    pub fn from_xkb(code: u32) -> Option<ModKey> {
        Some(match code {
            50 => ModKey::LeftShift,
            62 => ModKey::RightShift,
            37 => ModKey::LeftCtrl,
            105 => ModKey::RightCtrl,
            64 => ModKey::LeftAlt,
            108 => ModKey::RightAlt,
            133 => ModKey::LeftMeta,
            134 => ModKey::RightMeta,
            _ => return None,
        })
    }
}

/// Notices a modifier key tapped alone: pressed, nothing else (a key, a
/// click) before it's let go, and let go soon. Each front end feeds it
/// the keys as they go down and up.
#[derive(Default, Debug)]
pub struct TapWatch {
    down: Option<(ModKey, std::time::Instant)>,
}

impl TapWatch {
    /// How long a tap may be held.
    pub const MAX: std::time::Duration = std::time::Duration::from_millis(400);

    pub fn press(&mut self, k: ModKey) {
        // (Two modifiers at once is a chord being started: no tap.)
        self.down = match self.down {
            None => Some((k, std::time::Instant::now())),
            Some((d, t)) if d == k => Some((d, t)),
            Some(_) => None,
        };
    }

    /// Any other key or button: whatever modifier is down isn't a tap.
    pub fn other(&mut self) {
        self.down = None;
    }

    /// Let go: the tap's event, if it was one.
    pub fn release(&mut self, k: ModKey) -> Option<KeyEvent> {
        match self.down.take() {
            Some((d, t)) if d == k && t.elapsed() <= Self::MAX => Some(KeyEvent::plain(Key::Tap(k))),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

impl Mods {
    pub const NONE: Mods = Mods { shift: false, ctrl: false, alt: false, meta: false };
    pub const CTRL: Mods = Mods { shift: false, ctrl: true, alt: false, meta: false };
    pub const ALT: Mods = Mods { shift: false, ctrl: false, alt: true, meta: false };
    pub const SHIFT: Mods = Mods { shift: true, ctrl: false, alt: false, meta: false };
    pub const fn with_shift(mut self) -> Mods {
        self.shift = true;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum KeyKind {
    Press,
    Repeat,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct KeyEvent {
    pub key: Key,
    pub mods: Mods,
    pub kind: KeyKind,
}

impl KeyEvent {
    pub fn new(key: Key, mods: Mods) -> Self {
        KeyEvent { key, mods, kind: KeyKind::Press }
    }
    pub fn plain(key: Key) -> Self {
        Self::new(key, Mods::NONE)
    }
    /// True for a press of `key` with exactly `mods`.
    pub fn is(&self, key: Key, mods: Mods) -> bool {
        self.kind != KeyKind::Release && self.key == key && self.mods == mods
    }
    /// Ctrl+letter, case-insensitive.
    pub fn is_ctrl(&self, c: char) -> bool {
        self.kind != KeyKind::Release
            && self.mods.ctrl
            && !self.mods.alt
            && matches!(self.key, Key::Char(k) if k.eq_ignore_ascii_case(&c))
    }
    /// Alt+letter, case-insensitive.
    pub fn is_alt(&self, c: char) -> bool {
        self.kind != KeyKind::Release
            && self.mods.alt
            && !self.mods.ctrl
            && matches!(self.key, Key::Char(k) if k.eq_ignore_ascii_case(&c))
    }

    /// The chord as written ("Ctrl+Shift+P", "F12", "Alt+Left"): what
    /// `parse` reads back.
    pub fn name(&self) -> String {
        let mut out = String::new();
        let shift = self.mods.shift || self.key == Key::BackTab;
        for (on, m) in [(self.mods.ctrl, "Ctrl+"), (shift, "Shift+"), (self.mods.alt, "Alt+"), (self.mods.meta, "Meta+")] {
            if on {
                out.push_str(m);
            }
        }
        let key = match self.key {
            Key::Char(' ') => "Space".to_string(),
            Key::Char(c) => c.to_uppercase().to_string(),
            Key::F(n) => format!("F{n}"),
            Key::BackTab | Key::Tab => "Tab".into(),
            Key::Tap(m) => m.name(),
            k => format!("{k:?}"),
        };
        out + &key
    }

    /// The same chord (letters either case; Shift+Tab either way).
    pub fn same_chord(&self, o: &KeyEvent) -> bool {
        let norm = |k: &KeyEvent| {
            let mut m = k.mods;
            let key = match k.key {
                Key::BackTab => {
                    m.shift = true;
                    Key::Tab
                }
                Key::Char(c) => Key::Char(c.to_ascii_lowercase()),
                k => k,
            };
            (key, m)
        };
        norm(self) == norm(o)
    }

    /// Parse a chord such as "Ctrl+S", "Alt+F", "F10", "Shift+Tab", "a".
    pub fn parse(chord: &str) -> Option<KeyEvent> {
        let mut mods = Mods::NONE;
        let parts: Vec<&str> = chord.split('+').collect();
        let (last, rest) = parts.split_last()?;
        for m in rest {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "c" => mods.ctrl = true,
                "alt" | "a" | "option" => mods.alt = true,
                "shift" | "s" => mods.shift = true,
                "meta" | "super" | "cmd" | "win" => mods.meta = true,
                _ => return None,
            }
        }
        let l = last.to_ascii_lowercase();
        let key = match l.as_str() {
            "enter" | "return" => Key::Enter,
            t if rest.is_empty() && ModKey::ALL.iter().any(|m| m.name().eq_ignore_ascii_case(t)) => Key::Tap(*ModKey::ALL.iter().find(|m| m.name().eq_ignore_ascii_case(t)).unwrap()),
            "esc" | "escape" => Key::Esc,
            "backspace" | "bs" => Key::Backspace,
            "tab" if mods.shift => {
                mods.shift = false;
                Key::BackTab
            }
            "tab" => Key::Tab,
            "up" => Key::Up,
            "down" => Key::Down,
            "left" => Key::Left,
            "right" => Key::Right,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" | "pgup" => Key::PageUp,
            "pagedown" | "pgdn" => Key::PageDown,
            "insert" | "ins" => Key::Insert,
            "delete" | "del" => Key::Delete,
            "space" => Key::Char(' '),
            f if f.starts_with('f') && f.len() > 1 && f[1..].parse::<u8>().is_ok() => Key::F(f[1..].parse().ok()?),
            _ => {
                let mut cs = last.chars();
                let c = cs.next()?;
                if cs.next().is_some() {
                    return None;
                }
                Key::Char(c)
            }
        };
        Some(KeyEvent::new(key, mods))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum MouseKind {
    Down(Button),
    Up(Button),
    Drag(Button),
    Moved,
    ScrollUp,
    ScrollDown,
    /// A trackpad's (or tilting wheel's) sideways scroll.
    ScrollLeft,
    ScrollRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct MouseEvent {
    pub kind: MouseKind,
    pub pos: Point,
    pub mods: Mods,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Paste(String),
    Resize(i32, i32),
    Focus(bool),
    /// A modifier key itself went down (true) or up: for taps of one alone.
    ModKey(ModKey, bool),
    /// Fingers on a trackpad scrolling (true) or lifted: the scroll follows
    /// them line by line while they're down, and glides on once they lift.
    ScrollTouch(bool),
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chord_names_read_back() {
        for c in ["Ctrl+Shift+P", "F12", "Alt+Left", "Shift+Tab", "Ctrl+Space", "Shift+Alt+F12", "Ctrl+`"] {
            let k = KeyEvent::parse(c).unwrap();
            assert_eq!(k.name(), c);
            assert!(KeyEvent::parse(&k.name()).unwrap().same_chord(&k));
        }
        assert!(KeyEvent::parse("Ctrl+Shift+P").unwrap().same_chord(&KeyEvent::new(Key::Char('p'), Mods { ctrl: true, shift: true, ..Mods::NONE })));
    }

    #[test]
    fn parse_chords() {
        assert_eq!(KeyEvent::parse("Ctrl+S"), Some(KeyEvent::new(Key::Char('S'), Mods::CTRL)));
        assert_eq!(KeyEvent::parse("F10"), Some(KeyEvent::plain(Key::F(10))));
        assert_eq!(KeyEvent::parse("Shift+Tab"), Some(KeyEvent::plain(Key::BackTab)));
        assert_eq!(KeyEvent::parse("+"), None);
    }
}
