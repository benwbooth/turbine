//! Frames, title bars and scroll bars.

use crate::geom::Rect;
use crate::surface::Canvas;
use crate::theme::{FrameChars, Style};
use turbine_text::unicode::str_width;

pub fn draw_frame(c: &mut Canvas, r: Rect, fc: FrameChars, style: Style) {
    if r.w < 2 || r.h < 2 {
        return;
    }
    c.print(r.x, r.y, fc.tl, style);
    c.print(r.right() - 1, r.y, fc.tr, style);
    c.print(r.x, r.bottom() - 1, fc.bl, style);
    c.print(r.right() - 1, r.bottom() - 1, fc.br, style);
    c.hline(r.x + 1, r.y, r.w - 2, fc.h, style);
    c.hline(r.x + 1, r.bottom() - 1, r.w - 2, fc.h, style);
    c.vline(r.x, r.y + 1, r.h - 2, fc.v, style);
    c.vline(r.right() - 1, r.y + 1, r.h - 2, fc.v, style);
}

/// Title centred in the top edge: "═ title ═", kept clear of the close
/// icon on the left and the window number and zoom icon on the right; a
/// long one loses its start ("…ocument.rs").
pub fn draw_title(c: &mut Canvas, r: Rect, title: &str, style: Style) {
    draw_title_in(c, r, title, style, 10);
}

/// The same, leaving `right_room` cells free at the right (zoom box, number).
pub fn draw_title_in(c: &mut Canvas, r: Rect, title: &str, style: Style, right_room: i32) {
    let (left, right) = (r.x + 6, r.right() - right_room);
    let room = right - left;
    if room <= 3 {
        return;
    }
    let mut t: String = title.to_string();
    if str_width(&t) as i32 + 2 > room {
        while str_width(&t) as i32 + 3 > room {
            t.remove(0);
        }
        t.insert(0, '…');
    }
    let text = format!(" {t} ");
    let w = str_width(&text) as i32;
    let x = (r.x + (r.w - w) / 2).clamp(left, (right - w).max(left));
    c.print(x, r.y, &text, style);
    if t != title {
        crate::cut::note(Rect::new(x, r.y, w, 1), title);
    }
}

/// The default scroll bar characters: up, down, left, right, track, thumb.
pub const SCROLL: [&str; 6] = ["▲", "▼", "◄", "►", "▒", "■"];

// ---- overlay scroll bars (VS Code's, macOS's) -----------------------------------------
//
// A control style with no scroll bar characters draws only a slider: thin,
// rounded at its ends, over what's under it, while its view has focus or
// for a moment after it scrolled. The slider's pieces are Turbine's own
// characters (the desktop app draws them as a pill; a terminal shows
// quadrant blocks): top, middle, bottom, a single one; then the same
// sideways.

/// The slider's characters: vertical top, middle, bottom, alone; then
/// horizontal left, middle, right, alone.
pub const SLIDER: [&str; 8] = ["\u{10FF00}", "\u{10FF01}", "\u{10FF02}", "\u{10FF03}", "\u{10FF04}", "\u{10FF05}", "\u{10FF06}", "\u{10FF07}"];

/// A slider character as a terminal shows it (quadrant and half blocks).
pub fn slider_fallback(ch: char) -> Option<&'static str> {
    Some(match ch {
        '\u{10FF00}' => "▗",
        '\u{10FF01}' | '\u{10FF03}' => "▐",
        '\u{10FF02}' => "▝",
        '\u{10FF04}' => "▗",
        '\u{10FF05}' | '\u{10FF07}' => "▄",
        '\u{10FF06}' => "▖",
        _ => return None,
    })
}

/// How long a slider stays after its view scrolls.
const SLIDER_STAYS: std::time::Duration = std::time::Duration::from_millis(1200);

thread_local! {
    static BAR_VIEW: std::cell::Cell<Option<Rect>> = const { std::cell::Cell::new(None) };
    static POINTER: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
    static SCROLLED: std::cell::RefCell<std::collections::HashMap<(i32, i32, bool), (usize, std::time::Instant)>> = Default::default();
    static WAKE: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

/// Draw a view's scroll bars: its slider shows while the mouse is over
/// `view` (as VS Code's), or just after it scrolled.
pub fn with_bar_view<T>(view: Rect, f: impl FnOnce() -> T) -> T {
    let before = BAR_VIEW.with(|b| b.replace(Some(view)));
    let out = f();
    BAR_VIEW.with(|b| b.set(before));
    out
}

/// Where the mouse is (None: gone from the window).
pub fn set_pointer(p: Option<(i32, i32)>) {
    POINTER.with(|c| c.set(p));
}

/// When a slider shown for a scroll should go: draw again then.
pub fn take_slider_wake() -> Option<std::time::Instant> {
    WAKE.with(|w| w.take())
}

/// Whether the slider at this place shows: focus, or a scroll just now.
fn slider_shows(x: i32, y: i32, across: bool, first: usize) -> bool {
    let now = std::time::Instant::now();
    let recent = SCROLLED.with(|m| {
        let mut m = m.borrow_mut();
        let e = m.entry((x, y, across)).or_insert((first, now - SLIDER_STAYS));
        if e.0 != first {
            *e = (first, now);
        }
        let until = e.1 + SLIDER_STAYS;
        if until > now {
            WAKE.with(|w| w.set(Some(w.get().map_or(until, |t| t.min(until)))));
            true
        } else {
            false
        }
    });
    let hover = match (BAR_VIEW.with(|b| b.get()), POINTER.with(|p| p.get())) {
        (Some(v), Some((px, py))) => v.contains(crate::geom::Point::new(px, py)),
        // (No view given: as the bar's own column or row.)
        (None, Some((px, py))) => if across { py == y } else { px == x },
        _ => false,
    };
    recent || hover
}

/// A slider's place and length: as a thumb's, but never shorter than two
/// cells (as VS Code's has a least size), so its round ends show.
fn slider_thumb(track: usize, first: usize, shown: usize, total: usize) -> (usize, usize) {
    let (at, len) = thumb(track, first, shown, total);
    if len == 0 || len >= 2 || track < 2 {
        return (at, len);
    }
    let span = total.saturating_sub(shown).max(1);
    ((first.min(span) * (track - 2) + span / 2) / span, 2)
}

/// The slider over what's under it (its colour the bar's).
fn draw_slider(c: &mut Canvas, x: i32, y: i32, len: i32, across: bool, style: Style) {
    for i in 0..len {
        let (cx, cy) = if across { (x + i, y) } else { (x, y + i) };
        let piece = match (len, i) {
            (1, _) => 3,
            (_, 0) => 0,
            (n, i) if i == n - 1 => 2,
            _ => 1,
        };
        let g = SLIDER[piece + if across { 4 } else { 0 }];
        let bg = c.style_at(cx, cy).map_or(style.bg, |s| s.bg);
        c.print(cx, cy, g, Style { bg, ..style });
    }
}

/// Vertical scroll bar: ↑ track ■ ↓ (characters from the control style).
pub fn draw_vscroll(c: &mut Canvas, x: i32, y: i32, h: i32, first: usize, shown: usize, total: usize, style: Style, ch: [&str; 6]) {
    if ch[0].is_empty() {
        let (at, len) = slider_thumb(h.max(0) as usize, first, shown, total);
        if len > 0 && slider_shows(x, y, false, first) {
            draw_slider(c, x, y + at as i32, len as i32, false, style);
        }
        return;
    }
    if h < 3 {
        return;
    }
    c.print(x, y, ch[0], style);
    c.print(x, y + h - 1, ch[1], style);
    c.vline(x, y + 1, h - 2, ch[4], style);
    let (at, len) = thumb((h - 2).max(0) as usize, first, shown, total);
    // (A solid bar, as long as the share in view: light grey, or white
    // where the bar's own ground is light grey, as on a dialog.)
    let ts = thumb_style(style);
    for i in 0..len {
        c.print(x, y + 1 + (at + i) as i32, "█", ts);
    }
}

/// A thumb's colours: it must stand out from the track and the ground
/// (light grey on a light grey dialog would read as a gap).
pub fn thumb_style(track: Style) -> Style {
    use crate::theme::vga;
    let fg = if track.bg == vga::LIGHT_GRAY || track.bg == vga::WHITE { vga::WHITE } else { vga::LIGHT_GRAY };
    let fg = if fg == track.bg { vga::BLACK } else { fg };
    Style { fg, ..track }
}

/// The thumb's place and length on a track: as long as the share of the
/// contents in view, where the view is.
pub fn thumb(track: usize, first: usize, shown: usize, total: usize) -> (usize, usize) {
    // (Everything in view: no thumb, the bare track.)
    if track == 0 || shown >= total {
        return (0, 0);
    }
    let total = total.max(1);
    let len = (track * shown).div_ceil(total).clamp(1, track);
    let room = track - len;
    let span = total.saturating_sub(shown);
    let at = if span == 0 { 0 } else { (first.min(span) * room + span / 2) / span };
    (at, len)
}

/// Horizontal scroll bar: ← track ■ →.
pub fn draw_hscroll(c: &mut Canvas, x: i32, y: i32, w: i32, first: usize, shown: usize, total: usize, style: Style, ch: [&str; 6]) {
    if ch[0].is_empty() {
        let (at, len) = slider_thumb(w.max(0) as usize, first, shown, total);
        if len > 0 && slider_shows(x, y, true, first) {
            draw_slider(c, x + at as i32, y, len as i32, true, style);
        }
        return;
    }
    if w < 3 {
        return;
    }
    c.print(x, y, ch[2], style);
    c.print(x + w - 1, y, ch[3], style);
    c.hline(x + 1, y, w - 2, ch[4], style);
    let (at, len) = thumb((w - 2).max(0) as usize, first, shown, total);
    let ts = thumb_style(style);
    for i in 0..len {
        c.print(x + 1 + (at + i) as i32, y, "█", ts);
    }
}

#[cfg(test)]
mod slider_tests {
    use super::*;
    use crate::surface::Surface;
    use crate::theme::{Color, Style};

    #[test]
    fn overlay_sliders_hide_until_hovered_or_scrolled() {
        let none = ["", "", "", "", "", ""];
        let st = Style::new(Color(0x42, 0x42, 0x42), Color(0x1F, 0x1F, 0x1F));
        let view = Rect::new(0, 0, 10, 10);
        let draw = |first: usize| {
            let mut s = Surface::new(10, 10);
            s.canvas().fill(view, " ", Style::new(Color(0xCC, 0xCC, 0xCC), Color(1, 2, 3)));
            with_bar_view(view, || draw_vscroll(&mut s.canvas(), 9, 0, 10, first, 5, 20, st, none));
            (0..10).map(|y| s.get(9, y).unwrap().text.to_string()).collect::<Vec<_>>()
        };
        set_pointer(None);
        let first = draw(0);
        assert!(first.iter().all(|t| t == " "), "hidden at first: {first:?}");
        // A scroll shows it: rounded ends, as long as the share in view.
        let shown = draw(4);
        assert_eq!(shown.iter().filter(|t| *t != " ").count(), 3, "{shown:?}");
        assert!(shown.contains(&SLIDER[0].to_string()) && shown.contains(&SLIDER[2].to_string()));
        assert!(take_slider_wake().is_some(), "a redraw when it goes");
        // The mouse over the view shows it too; elsewhere, not (once it's gone).
        set_pointer(Some((3, 3)));
        assert!(draw(4).iter().any(|t| t != " "));
        set_pointer(Some((30, 3)));
        SCROLLED.with(|m| m.borrow_mut().clear());
        assert!(draw(4).iter().all(|t| t == " "));
        // (Over what's under it: the view's own ground.)
        set_pointer(Some((3, 3)));
        let mut s = Surface::new(10, 10);
        s.canvas().fill(view, " ", Style::new(Color(0xCC, 0xCC, 0xCC), Color(1, 2, 3)));
        with_bar_view(view, || draw_vscroll(&mut s.canvas(), 9, 0, 10, 4, 5, 20, st, none));
        let c = (0..10).filter_map(|y| s.get(9, y)).find(|c| c.text != " ").unwrap();
        assert_eq!(c.style.bg, Color(1, 2, 3));
        assert_eq!(slider_fallback('\u{10FF01}'), Some("▐"));
        set_pointer(None);
    }
}

#[cfg(test)]
mod thumb_tests {
    #[test]
    fn thumbs_are_the_share_in_view() {
        use super::thumb;
        assert_eq!(thumb(10, 0, 50, 100), (0, 5));
        assert_eq!(thumb(10, 50, 50, 100), (5, 5));
        assert_eq!(thumb(10, 0, 10, 10), (0, 0));
        assert_eq!(thumb(10, 990, 10, 1000), (9, 1));
    }
}
