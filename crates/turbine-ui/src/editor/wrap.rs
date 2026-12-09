//! Word wrap (View > Word Wrap): a long line takes as many rows as it
//! needs at the window's width, broken between words (a word wider than a
//! row is cut), its later rows indented as the line is (and past a list's
//! marker: "- ", "* ", "1. ", "> "). Rows, the cursor's place on screen,
//! Up and Down (a row at a time) and clicks follow the wrapped rows.

use super::*;

impl EditorView {
    /// The columns a wrapped row holds (0: not wrapping).
    pub(super) fn wrap_width(&self) -> usize {
        if !self.wrap {
            return 0;
        }
        let avail = (self.area.w - self.gutter_width() - 1).max(10) as usize;
        if self.wrap_column > 0 { avail.min(self.wrap_column.max(10)) } else { avail }
    }

    /// A line's wrapped rows at `w` columns: each's first column and its
    /// indent (columns before its text). Never empty.
    pub(super) fn wrap_rows(&self, line: usize, w: usize) -> Vec<(usize, usize)> {
        let text = self.doc.line(line);
        let (placed, total) = self.layout_line(line, &text);
        wrap_rows_of(&text, &placed, total, w)
    }

    /// Rows a line takes when wrapped at `w`.
    pub(super) fn line_rows(&self, line: usize, w: usize) -> usize {
        self.wrap_rows(line, w).len()
    }

    /// Where (line, column) is on screen: (row from the top line, column).
    pub fn screen_place(&self, line: usize, col: usize) -> (i32, usize) {
        let w = self.wrap_width();
        if w == 0 {
            return (self.rows_between(self.scroll_y, line), col.saturating_sub(self.scroll_x));
        }
        let rows = self.wrap_rows(line, w);
        let r = row_of(&rows, col);
        let (start, ind) = rows[r];
        (self.rows_between(self.scroll_y, line) + r as i32, ind + col - start)
    }

    /// Up or Down by a row when wrapping: Some(target char), or None to
    /// move by lines.
    pub(super) fn wrapped_vertical(&self, delta: isize, col: usize) -> Option<usize> {
        let w = self.wrap_width();
        if w == 0 || delta.unsigned_abs() != 1 {
            return None;
        }
        let (line, cur) = self.cursor_line_col();
        let rows = self.wrap_rows(line, w);
        let sub = row_of(&rows, cur);
        // (The column on screen wanted, `col` being the line's column.)
        let pref = {
            let r = row_of(&rows, col);
            rows[r].1 + col - rows[r].0
        };
        // (Column `x` on screen in row `r` of a line's rows: its column.)
        let at = |rows: &[(usize, usize)], r: usize, x: usize| {
            let (start, ind) = rows[r];
            let end = rows.get(r + 1).map_or(usize::MAX, |n| n.0.saturating_sub(1));
            (start + x.saturating_sub(ind)).min(end)
        };
        let (to_line, to_col) = if delta > 0 {
            if sub + 1 < rows.len() {
                (line, at(&rows, sub + 1, pref))
            } else {
                let next = self.step_visible(line, 1);
                if next == line {
                    return None;
                }
                (next, at(&self.wrap_rows(next, w), 0, pref))
            }
        } else if sub > 0 {
            (line, at(&rows, sub - 1, pref))
        } else {
            let prev = self.step_visible(line, -1);
            if prev == line {
                return None;
            }
            let pr = self.wrap_rows(prev, w);
            (prev, at(&pr, pr.len() - 1, pref))
        };
        let byte = self.byte_at_col(to_line, to_col);
        Some(self.doc.line_byte_to_char(to_line, byte))
    }

    /// The char at a screen row and column when wrapping.
    pub(super) fn wrapped_pos(&self, row: i32, x: i32) -> Option<usize> {
        let w = self.wrap_width();
        if w == 0 {
            return None;
        }
        let mut left = row.max(0) as usize;
        let mut line = self.scroll_y;
        let last = self.doc.len_lines().saturating_sub(1);
        loop {
            let wr = self.wrap_rows(line, w);
            let rows = wr.len();
            if left < rows || line >= last {
                let r = left.min(rows - 1);
                let (start, ind) = wr[r];
                let end = wr.get(r + 1).map_or(usize::MAX, |n| n.0.saturating_sub(1));
                let col = (start + (x.max(0) as usize).saturating_sub(ind)).min(end);
                let byte = self.byte_at_col(line, col);
                return Some(self.doc.line_byte_to_char(line, byte));
            }
            left -= rows;
            let next = self.step_visible(line, 1);
            if next == line {
                return Some(self.doc.rope.len_chars());
            }
            line = next;
        }
    }
}

/// The row a column is in.
pub(super) fn row_of(rows: &[(usize, usize)], col: usize) -> usize {
    rows.iter().rposition(|(s, _)| *s <= col).unwrap_or(0)
}

/// Wrap a laid-out line at `w` columns: rows' (first column, indent).
fn wrap_rows_of(text: &str, placed: &[Placed], total: usize, w: usize) -> Vec<(usize, usize)> {
    let w = w.max(4);
    let mut rows = vec![(0usize, 0usize)];
    if total <= w {
        return rows;
    }
    // (Later rows' indent: the line's leading blanks, and a list marker's.)
    let lead = text.chars().take_while(|c| *c == ' ' || *c == '\t').count();
    let rest = &text[text.char_indices().nth(lead).map_or(text.len(), |(i, _)| i)..];
    let marker = ["- ", "* ", "+ ", "> "].iter().find(|m| rest.starts_with(**m)).map(|m| m.len()).or_else(|| {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        (digits > 0 && rest[digits..].starts_with(". ")).then_some(digits + 2)
    });
    let lead_cols = placed.iter().find(|p| p.offset >= text.char_indices().nth(lead).map_or(text.len(), |(i, _)| i)).map_or(0, |p| p.col);
    let indent = (lead_cols + marker.unwrap_or(0)).min(w / 2);
    // (Glyphs left to right; where a row may break: after blanks, after a dash.)
    let mut gs: Vec<&Placed> = placed.iter().collect();
    gs.sort_by_key(|p| p.col);
    let mut start = 0usize;
    let mut room = w;
    let mut brk: Option<usize> = None;
    for p in &gs {
        let ch = text[p.offset..].chars().next().unwrap_or(' ');
        if p.col + p.width > start + room && p.col > start {
            // (Not a blank at a row's end: blanks hang off it.)
            if ch != ' ' && ch != '\t' {
                let at = brk.filter(|b| *b > start).unwrap_or(p.col);
                rows.push((at, indent));
                start = at;
                room = w - indent;
                brk = None;
            }
        }
        if ch == ' ' || ch == '\t' || ch == '-' || ch == '/' {
            brk = Some(p.col + p.width);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Key, KeyEvent, Mods};

    #[test]
    fn wraps_between_words_and_indents_later_rows() {
        let mut ed = EditorView::new(Document::from_str("hello there wonderful world\n  - a list item that wraps along\n"));
        ed.wrap = true;
        ed.line_numbers = false;
        let mut surf = crate::Surface::new(17, 8);
        let theme = Theme::default();
        ed.draw(&mut surf.canvas(), Rect::new(0, 0, 17, 8), &theme, true, true);
        let t = surf.to_text();
        let t = t.replace('│', " ");
        let rows: Vec<&str> = t.lines().map(|l| l.trim_end().trim_end_matches('↩').trim_end()).collect();
        // (16 columns a row: words whole.)
        assert_eq!(&rows[..2], ["hello there", "wonderful world"], "{t}");
        // (A list item's later rows under its text.)
        assert_eq!(rows[2], "  - a list item");
        assert!(rows[3].starts_with("    that"), "{t}");
        // Down from "hello" goes to the row under it; a click finds its char.
        let mut clip = String::new();
        ed.handle_key(&KeyEvent::new(Key::Down, Mods::NONE), &mut clip);
        assert_eq!(ed.cursor_line_col(), (0, 12), "the second row's start");
    }

    #[test]
    fn long_lines_wrap() {
        let mut ed = EditorView::new(Document::from_str(&format!("{}\nshort\n", "abcdefghij".repeat(3))));
        ed.wrap = true;
        ed.line_numbers = false;
        let mut surf = crate::Surface::new(16, 6);
        let theme = Theme::default();
        ed.draw(&mut surf.canvas(), Rect::new(0, 0, 16, 6), &theme, true, true);
        let t = surf.to_text();
        let rows: Vec<&str> = t.lines().collect();
        // 15 columns a row (one kept at the end: ↩ where a line goes on).
        assert_eq!(rows[0].trim_end(), "abcdefghijabcde↩");
        assert_eq!(rows[1].trim_end().trim_end_matches('↩'), "fghijabcdefghij");
        // (Exactly two rows' worth: no empty third.)
        assert_eq!(rows[2].trim_end(), "short");
        // Down goes a row at a time; a click finds its char.
        let mut clip = String::new();
        ed.handle_key(&KeyEvent::new(Key::Down, Mods::NONE), &mut clip);
        assert_eq!(ed.cursor_line_col(), (0, 15));
        assert_eq!(ed.cursor_screen_pos(), Some(crate::geom::Point::new(0, 1)));
        assert_eq!(ed.wrapped_pos(2, 2), Some(31 + 2));
    }

    #[test]
    fn wrap_column_bounds_wrapping_and_draws_guide() {
        let mut ed = EditorView::new(Document::from_str(&format!("{}\nshort\n", "abcdefghij".repeat(3))));
        ed.wrap = true;
        ed.wrap_column = 15;
        ed.line_numbers = false;
        let mut surf = crate::Surface::new(30, 5);
        let theme = Theme::default();
        ed.draw(&mut surf.canvas(), Rect::new(0, 0, 30, 5), &theme, true, true);
        let t = surf.to_text();
        let rows: Vec<&str> = t.lines().collect();
        // Wraps at 15 even though viewport is 30 wide; ↩ sits on the guide column.
        assert_eq!(rows[0].trim_end(), "abcdefghijabcde↩");
        assert_eq!(rows[1].chars().nth(15), Some('│'));
        assert_eq!(rows[2].chars().nth(15), Some('│'));
        // Narrower viewport than wrap_column still wraps at viewport edge.
        let mut narrow = crate::Surface::new(12, 5);
        ed.draw(&mut narrow.canvas(), Rect::new(0, 0, 12, 5), &theme, true, true);
        assert_eq!(ed.wrap_width(), 11);
    }
}
