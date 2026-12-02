//! Terminal front end: runs a Turbine [`App`] in any terminal.
//!
//! Uses the kitty keyboard protocol when the terminal has it, so
//! Ctrl+Shift+letter, Shift+Enter and friends arrive intact; SGR mouse with
//! drag and motion; bracketed paste; truecolor with a 16-colour fallback.

use crossterm::event::{
    self as ct, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
    EnableFocusChange, EnableMouseCapture, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use crossterm::style::{Attribute, Color as CtColor, Print, SetAttribute, SetBackgroundColor, SetForegroundColor};
use crossterm::{cursor, execute, queue, terminal};
use std::io::{self, Write};
use std::time::{Duration, Instant};
use turbine_ui::event::{Button, Event, Key, KeyEvent, KeyKind, ModKey, Mods, MouseEvent, MouseKind};
use turbine_ui::theme::{Color, Style, vga};
use turbine_ui::{App, CursorShape, Point, Surface};

/// How many colours the terminal can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorDepth {
    TrueColor,
    Ansi16,
}

impl ColorDepth {
    pub fn detect() -> Self {
        match std::env::var("COLORTERM").as_deref() {
            Ok("truecolor") | Ok("24bit") => ColorDepth::TrueColor,
            _ if std::env::var("TERM").is_ok_and(|t| t.contains("direct") || t.contains("kitty") || t.contains("ghostty")) => {
                ColorDepth::TrueColor
            }
            _ => ColorDepth::Ansi16,
        }
    }
}

fn to_ct(c: Color, depth: ColorDepth) -> CtColor {
    if depth == ColorDepth::TrueColor {
        return CtColor::Rgb { r: c.0, g: c.1, b: c.2 };
    }
    // Nearest VGA colour.
    let i = vga::ALL
        .iter()
        .enumerate()
        .min_by_key(|(_, v)| {
            let d = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
            d(v.0, c.0) + d(v.1, c.1) + d(v.2, c.2)
        })
        .map(|(i, _)| i)
        .unwrap_or(0);
    [
        CtColor::Black,
        CtColor::DarkBlue,
        CtColor::DarkGreen,
        CtColor::DarkCyan,
        CtColor::DarkRed,
        CtColor::DarkMagenta,
        CtColor::DarkYellow,
        CtColor::Grey,
        CtColor::DarkGrey,
        CtColor::Blue,
        CtColor::Green,
        CtColor::Cyan,
        CtColor::Red,
        CtColor::Magenta,
        CtColor::Yellow,
        CtColor::White,
    ][i]
}

/// Puts the terminal into full-screen raw mode and restores it on drop.
pub struct Terminal {
    out: io::Stdout,
    kitty: bool,
    depth: ColorDepth,
    prev: Option<Surface>,
    /// The terminal draws pictures (kitty's graphics protocol).
    graphics: bool,
    /// Pictures ready to send: (path, cols, rows) → kitty's escape codes.
    sent: std::collections::HashMap<(std::path::PathBuf, i32, i32), String>,
}

/// Whether the terminal speaks kitty's graphics protocol (kitty, Ghostty,
/// WezTerm, Tessera); TURBINE_GRAPHICS=0 or 1 says so instead.
pub fn graphics_supported() -> bool {
    if let Ok(v) = std::env::var("TURBINE_GRAPHICS") {
        return v != "0";
    }
    std::env::var_os("KITTY_WINDOW_ID").is_some()
        || std::env::var("TERM").is_ok_and(|t| t.contains("kitty") || t.contains("ghostty"))
        || std::env::var("TERM_PROGRAM").is_ok_and(|t| matches!(t.as_str(), "Tessera" | "WezTerm" | "ghostty"))
}


/// A picture as kitty's escape codes, scaled for `cols` × `rows` cells of
/// `cell` pixels each (sent as PNG, in 4 KB pieces).
fn kitty_picture(path: &std::path::Path, cols: i32, rows: i32, cell: (u32, u32)) -> Option<String> {
    let img = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let (w, h) = ((cols.max(1) as u32 * cell.0).min(4096), (rows.max(1) as u32 * cell.1).min(4096));
    let img = img.resize(w, h, image::imageops::FilterType::Triangle);
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    let data = base64(&png);
    let mut out = String::new();
    let chunks: Vec<&str> = data.as_bytes().chunks(4096).map(|c| std::str::from_utf8(c).unwrap_or("")).collect();
    for (i, c) in chunks.iter().enumerate() {
        let more = u8::from(i + 1 < chunks.len());
        if i == 0 {
            out.push_str(&format!("\x1b_Ga=T,f=100,q=2,C=1,c={cols},r={rows},m={more};{c}\x1b\\"));
        } else {
            out.push_str(&format!("\x1b_Gm={more};{c}\x1b\\"));
        }
    }
    Some(out)
}

impl Terminal {
    pub fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let mut out = io::stdout();
        execute!(out, terminal::EnterAlternateScreen, EnableMouseCapture, EnableBracketedPaste, EnableFocusChange, cursor::Hide)?;
        let kitty = std::env::var("TURBINE_KITTY_KEYS").map(|v| v != "0").unwrap_or(true)
            && terminal::supports_keyboard_enhancement().unwrap_or(false);
        if kitty {
            execute!(
                out,
                PushKeyboardEnhancementFlags(
                    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                        | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                        | KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS
                        | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
                )
            )?;
        }
        // Restore the terminal even if we panic.
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore(kitty);
            hook(info);
        }));
        Ok(Terminal { out, kitty, depth: ColorDepth::detect(), prev: None, graphics: graphics_supported(), sent: std::collections::HashMap::new() })
    }

    pub fn kitty(&self) -> bool {
        self.kitty
    }

    /// Whether pictures can be drawn here.
    pub fn graphics(&self) -> bool {
        self.graphics
    }

    pub fn size(&self) -> (i32, i32) {
        terminal::size().map(|(w, h)| (w as i32, h as i32)).unwrap_or((80, 25))
    }

    /// Draw the cells that changed since the last frame.
    pub fn draw(&mut self, s: &Surface) -> io::Result<()> {
        let full = self.prev.as_ref().is_none_or(|p| p.w != s.w || p.h != s.h);
        let out = &mut self.out;
        queue!(out, terminal::BeginSynchronizedUpdate, cursor::Hide)?;
        if full {
            queue!(out, terminal::Clear(terminal::ClearType::All))?;
        }
        let mut last: Option<Style> = None;
        let mut at: Option<(i32, i32)> = None;
        for y in 0..s.h {
            for x in 0..s.w {
                let c = s.get(x, y).unwrap();
                if c.is_continuation() {
                    continue;
                }
                if !full && self.prev.as_ref().and_then(|p| p.get(x, y)) == Some(c) {
                    // Also require the right half of a wide char unchanged.
                    let same_next = self.prev.as_ref().and_then(|p| p.get(x + 1, y)) == s.get(x + 1, y);
                    if same_next {
                        continue;
                    }
                }
                if at != Some((x, y)) {
                    queue!(out, cursor::MoveTo(x as u16, y as u16))?;
                }
                if last != Some(c.style) {
                    let st = c.style;
                    let (fg, bg) = if st.attrs.reverse { (st.bg, st.fg) } else { (st.fg, st.bg) };
                    queue!(
                        out,
                        SetAttribute(Attribute::Reset),
                        SetForegroundColor(to_ct(fg, self.depth)),
                        SetBackgroundColor(to_ct(bg, self.depth))
                    )?;
                    if st.attrs.bold {
                        queue!(out, SetAttribute(Attribute::Bold))?;
                    }
                    if st.attrs.underline {
                        queue!(out, SetAttribute(Attribute::Underlined))?;
                    }
                    if st.attrs.italic {
                        queue!(out, SetAttribute(Attribute::Italic))?;
                    }
                    last = Some(st);
                }
                // (An overlay scroll bar's slider: the desktop app draws it
                // as a pill; here, quadrant blocks.)
                let text = c.text.chars().next().and_then(turbine_ui::frame::slider_fallback).unwrap_or(&c.text);
                queue!(out, Print(text))?;
                let w = if s.get(x + 1, y).is_some_and(|n| n.is_continuation()) { 2 } else { 1 };
                at = Some((x + w, y));
            }
        }
        queue!(out, SetAttribute(Attribute::Reset))?;
        if let Some((p, shape)) = s.cursor {
            let style = match (shape, s.cursor_blink) {
                (CursorShape::Underline, true) => cursor::SetCursorStyle::BlinkingUnderScore,
                (CursorShape::Block, true) => cursor::SetCursorStyle::BlinkingBlock,
                (CursorShape::Bar, true) => cursor::SetCursorStyle::BlinkingBar,
                (CursorShape::Underline, false) => cursor::SetCursorStyle::SteadyUnderScore,
                (CursorShape::Block, false) => cursor::SetCursorStyle::SteadyBlock,
                (CursorShape::Bar, false) => cursor::SetCursorStyle::SteadyBar,
            };
            queue!(out, cursor::MoveTo(p.x as u16, p.y as u16), style, cursor::Show)?;
        }
        queue!(out, terminal::EndSynchronizedUpdate)?;
        out.flush()?;
        // Pictures: sent again only when they change (or the screen was
        // cleared); the old ones taken away first.
        if self.graphics {
            let before = self.prev.as_ref().map(|p| p.images.clone()).unwrap_or_default();
            if full || before != s.images {
                queue!(out, Print("\x1b_Ga=d,d=A,q=2\x1b\\"))?;
                let px = terminal::window_size().ok().filter(|w| w.width > 0 && w.columns > 0).map(|w| ((w.width / w.columns) as u32, (w.height / w.rows.max(1)) as u32)).unwrap_or((8, 16));
                // (Kitty's protocol can't cut a picture off: one only partly
                // in view isn't sent.)
                for pic in s.images.iter().filter(|p| p.clip == p.rect) {
                    let (r, path) = (&pic.rect, &pic.path);
                    let key = (path.clone(), r.w, r.h);
                    if !self.sent.contains_key(&key) {
                        let codes = kitty_picture(path, r.w, r.h, px).unwrap_or_default();
                        self.sent.insert(key.clone(), codes);
                    }
                    queue!(out, cursor::MoveTo(r.x as u16, r.y as u16), Print(&self.sent[&key]))?;
                }
            }
        }
        self.prev = Some(s.clone());
        Ok(())
    }

    /// Put text on the system clipboard through the terminal (OSC 52), so a
    /// copy in Turbine reaches the desktop even over SSH.
    pub fn set_clipboard(&mut self, text: &str) -> io::Result<()> {
        write!(self.out, "\x1b]52;c;{}\x07", base64(text.as_bytes()))?;
        self.out.flush()
    }

    /// Wait up to `timeout` for input; returns every event that arrived.
    pub fn poll(&mut self, timeout: Duration) -> io::Result<Vec<Event>> {
        let mut evs = Vec::new();
        if ct::poll(timeout)? {
            loop {
                if let Some(e) = convert(ct::read()?) {
                    evs.push(e);
                }
                if !ct::poll(Duration::ZERO)? {
                    break;
                }
            }
        }
        Ok(evs)
    }
}

fn restore(kitty: bool) {
    let mut out = io::stdout();
    if kitty {
        let _ = execute!(out, PopKeyboardEnhancementFlags);
    }
    let _ = execute!(
        out,
        cursor::SetCursorStyle::DefaultUserShape,
        cursor::Show,
        DisableFocusChange,
        DisableBracketedPaste,
        DisableMouseCapture,
        terminal::LeaveAlternateScreen
    );
    let _ = terminal::disable_raw_mode();
}

impl Drop for Terminal {
    fn drop(&mut self) {
        restore(self.kitty);
    }
}

fn mods(m: ct::KeyModifiers) -> Mods {
    Mods {
        shift: m.contains(ct::KeyModifiers::SHIFT),
        ctrl: m.contains(ct::KeyModifiers::CONTROL),
        alt: m.contains(ct::KeyModifiers::ALT),
        meta: m.contains(ct::KeyModifiers::SUPER) || m.contains(ct::KeyModifiers::META),
    }
}

/// Translate a crossterm event.
pub fn convert(e: ct::Event) -> Option<Event> {
    Some(match e {
        // (A modifier key itself, as kitty's protocol reports it: for taps.)
        ct::Event::Key(ct::KeyEvent { code: ct::KeyCode::Modifier(mk), kind, .. }) => {
            use ct::ModifierKeyCode as M;
            let m = match mk {
                M::LeftShift => ModKey::LeftShift,
                M::RightShift => ModKey::RightShift,
                M::LeftControl => ModKey::LeftCtrl,
                M::RightControl => ModKey::RightCtrl,
                M::LeftAlt => ModKey::LeftAlt,
                M::RightAlt => ModKey::RightAlt,
                M::LeftSuper | M::LeftMeta | M::LeftHyper => ModKey::LeftMeta,
                M::RightSuper | M::RightMeta | M::RightHyper => ModKey::RightMeta,
                _ => return None,
            };
            Event::ModKey(m, kind != ct::KeyEventKind::Release)
        }
        ct::Event::Key(k) => {
            let kind = match k.kind {
                ct::KeyEventKind::Press => KeyKind::Press,
                ct::KeyEventKind::Repeat => KeyKind::Repeat,
                ct::KeyEventKind::Release => return None,
            };
            let mut m = mods(k.modifiers);
            let key = match k.code {
                ct::KeyCode::Char(c) => {
                    // Kitty reports Shift+a as 'a' + SHIFT in some modes.
                    let c = if m.shift && c.is_lowercase() { c.to_uppercase().next().unwrap_or(c) } else { c };
                    if !m.ctrl && !m.alt && !c.is_alphabetic() {
                        m.shift = false;
                    }
                    Key::Char(c)
                }
                ct::KeyCode::Enter => Key::Enter,
                ct::KeyCode::Esc => Key::Esc,
                ct::KeyCode::Backspace => Key::Backspace,
                ct::KeyCode::Tab if m.shift => {
                    m.shift = false;
                    Key::BackTab
                }
                ct::KeyCode::Tab => Key::Tab,
                ct::KeyCode::BackTab => {
                    m.shift = false;
                    Key::BackTab
                }
                ct::KeyCode::Up => Key::Up,
                ct::KeyCode::Down => Key::Down,
                ct::KeyCode::Left => Key::Left,
                ct::KeyCode::Right => Key::Right,
                ct::KeyCode::Home => Key::Home,
                ct::KeyCode::End => Key::End,
                ct::KeyCode::PageUp => Key::PageUp,
                ct::KeyCode::PageDown => Key::PageDown,
                ct::KeyCode::Insert => Key::Insert,
                ct::KeyCode::Delete => Key::Delete,
                ct::KeyCode::F(n) => Key::F(n),
                _ => return None,
            };
            Event::Key(KeyEvent { key, mods: m, kind })
        }
        ct::Event::Mouse(me) => {
            let b = |b: ct::MouseButton| match b {
                ct::MouseButton::Left => Button::Left,
                ct::MouseButton::Right => Button::Right,
                ct::MouseButton::Middle => Button::Middle,
            };
            let kind = match me.kind {
                ct::MouseEventKind::Down(x) => MouseKind::Down(b(x)),
                ct::MouseEventKind::Up(x) => MouseKind::Up(b(x)),
                ct::MouseEventKind::Drag(x) => MouseKind::Drag(b(x)),
                ct::MouseEventKind::Moved => MouseKind::Moved,
                ct::MouseEventKind::ScrollUp => MouseKind::ScrollUp,
                ct::MouseEventKind::ScrollDown => MouseKind::ScrollDown,
                ct::MouseEventKind::ScrollLeft => MouseKind::ScrollLeft,
                ct::MouseEventKind::ScrollRight => MouseKind::ScrollRight,
            };
            Event::Mouse(MouseEvent { kind, pos: Point::new(me.column as i32, me.row as i32), mods: mods(me.modifiers) })
        }
        ct::Event::Paste(s) => Event::Paste(s),
        ct::Event::Resize(w, h) => Event::Resize(w as i32, h as i32),
        ct::Event::FocusGained => Event::Focus(true),
        ct::Event::FocusLost => Event::Focus(false),
    })
}

/// Run an app until it quits.
pub fn run(app: &mut dyn App) -> io::Result<()> {
    let mut term = Terminal::enter()?;
    let (w, h) = term.size();
    app.event(Event::Resize(w, h));
    let mut surface = Surface::new(w, h);
    let mut next_tick: Option<Instant> = None;
    loop {
        let now = Instant::now();
        let wait = next_tick.map(|t| t.saturating_duration_since(now)).unwrap_or(Duration::from_millis(250));
        for ev in term.poll(wait)? {
            if let Event::Resize(w, h) = ev {
                surface = Surface::new(w, h);
            }
            app.event(ev);
        }
        next_tick = app.tick(Instant::now());
        if app.should_quit() {
            return Ok(());
        }
        if let Some(text) = app.take_clipboard() {
            term.set_clipboard(&text)?;
        }
        surface.cursor = None;
        app.render(&mut surface);
        term.draw(&surface)?;
    }
}

/// Base64 for OSC 52 (no dependency for 20 lines).
fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(super::base64(b""), "");
        assert_eq!(super::base64(b"f"), "Zg==");
        assert_eq!(super::base64(b"fo"), "Zm8=");
        assert_eq!(super::base64(b"foobar"), "Zm9vYmFy");
    }
}
