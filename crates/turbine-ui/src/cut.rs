//! Text drawn shortened ("Inkling 2 Mi…", "…/src/main.rs"): whatever draws
//! it notes the place and the whole text here, and the tooltip under the
//! mouse shows it whole. Noted afresh each frame (the UI thread draws; the
//! same thread asks).

use crate::geom::{Point, Rect};
use std::cell::RefCell;

thread_local! {
    static CUTS: RefCell<Vec<(Rect, String)>> = const { RefCell::new(Vec::new()) };
}

/// A frame begins: what the last one cut is gone.
pub fn clear() {
    CUTS.with(|c| c.borrow_mut().clear());
}

/// `full` was drawn shortened at `r`.
pub fn note(r: Rect, full: &str) {
    if r.w > 0 && r.h > 0 && !full.trim().is_empty() {
        CUTS.with(|c| c.borrow_mut().push((r, full.to_string())));
    }
}

/// The whole text drawn shortened at `p` (the last drawn there wins).
pub fn at(p: Point) -> Option<(Rect, String)> {
    CUTS.with(|c| c.borrow().iter().rev().find(|(r, _)| r.contains(p)).cloned())
}

/// `text` fitted to `w` columns: cut at its end with "…" (noted at `x, y`
/// as cut), or whole.
pub fn fit_end(text: &str, w: i32, x: i32, y: i32) -> String {
    use turbine_text::unicode::str_width;
    if str_width(text) as i32 <= w {
        return text.to_string();
    }
    let mut t = String::new();
    for ch in text.chars() {
        let mut n = t.clone();
        n.push(ch);
        if str_width(&n) as i32 + 1 > w {
            break;
        }
        t = n;
    }
    t.push('…');
    note(Rect::new(x, y, w.max(1), 1), text);
    t
}
