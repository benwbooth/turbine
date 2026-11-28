//! VS Code's typing help: brackets and quotes close themselves (when the
//! next character is a space, a line's end or a closer), a closer typed
//! before its twin steps over it, Backspace between an empty pair takes
//! both, and an opener typed over a selection surrounds it. Block comments
//! toggle (Shift+Alt+A); every match of the selection or word gets a
//! cursor (Ctrl+Shift+L); each selected line gets one at its end
//! (Shift+Alt+I); a selection is duplicated; trailing spaces trimmed.

use super::*;

/// The pairs most languages share (the workbench narrows them per
/// language: no ' in Rust, where it starts lifetimes).
pub const DEFAULT_PAIRS: &[(char, char)] = &[('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\''), ('`', '`')];

impl EditorView {
    fn text_char(&self, ch: usize) -> Option<char> {
        (ch < self.doc.rope.len_chars()).then(|| self.doc.rope.char(ch))
    }

    /// A typed character's help, if it gets any (true: handled).
    pub(super) fn typed_pair(&mut self, c: char) -> bool {
        if !self.auto_close || self.overwrite {
            return false;
        }
        let pairs = self.pairs.clone();
        let next = self.text_char(self.cursor);
        let prev = self.cursor.checked_sub(1).and_then(|p| self.text_char(p));
        // An opener over a selection surrounds it.
        if let Some((a, b)) = self.selection() {
            let Some(&(open, close)) = pairs.iter().find(|p| p.0 == c) else { return false };
            self.doc.break_undo_group();
            self.doc.insert(b, &close.to_string(), self.cursor);
            self.doc.insert(a, &open.to_string(), self.cursor);
            self.doc.break_undo_group();
            let forward = self.cursor >= self.anchor.unwrap_or(0);
            let (s, e) = (a + 1, b + 1);
            if forward {
                self.anchor = Some(s);
                self.cursor = e;
            } else {
                self.anchor = Some(e);
                self.cursor = s;
            }
            return true;
        }
        // A closer before its twin: step over.
        if next == Some(c) && pairs.iter().any(|p| p.1 == c) {
            self.cursor += 1;
            self.pref_col = None;
            self.ghost = None;
            return true;
        }
        let Some(&(open, close)) = pairs.iter().find(|p| p.0 == c) else { return false };
        // Only before a space, a line's end or a closer.
        let room = next.is_none_or(|n| n.is_whitespace() || pairs.iter().any(|p| p.1 == n && p.0 != p.1) || matches!(n, ';' | ',' | '.' | ':'));
        if !room {
            return false;
        }
        // A quote not after a word (don't, x'), nor an escape.
        if open == close && prev.is_some_and(|p| p.is_alphanumeric() || p == '_' || p == '\\' || p == open) {
            return false;
        }
        self.insert_text(&format!("{open}{close}"));
        self.cursor -= 1;
        true
    }

    /// Backspace between an empty pair: both go (true: handled).
    pub(super) fn delete_pair(&mut self) -> bool {
        if !self.auto_close || self.selection().is_some() || self.cursor == 0 {
            return false;
        }
        let (Some(p), Some(n)) = (self.text_char(self.cursor - 1), self.text_char(self.cursor)) else { return false };
        if self.pairs.iter().any(|&(o, c)| o == p && c == n) {
            self.doc.remove(self.cursor - 1, self.cursor + 1, self.cursor);
            self.cursor -= 1;
            self.ghost = None;
            return true;
        }
        false
    }

    /// Shift+Alt+A: the selection (else the line's text) in the language's
    /// block comment, or out of one.
    pub fn toggle_block_comment(&mut self) -> bool {
        let Some((open, close)) = self.block_comment.clone() else {
            return self.toggle_comment();
        };
        let (a, b) = self.selection().unwrap_or_else(|| {
            let line = self.doc.rope.char_to_line(self.cursor);
            let text = self.doc.line(line);
            let start = self.doc.rope.line_to_char(line);
            let lead = text.chars().take_while(|c| c.is_whitespace()).count();
            (start + lead, start + text.trim_end().chars().count())
        });
        let text: String = self.doc.rope.slice(a..b).to_string();
        let t = text.trim();
        self.doc.break_undo_group();
        if t.starts_with(&open) && t.ends_with(&close) && t.len() >= open.len() + close.len() {
            // Out: the marks (and a space inside each) taken.
            let lead = text.len() - text.trim_start().len();
            let inner = &t[open.len()..t.len() - close.len()];
            let inner = inner.strip_prefix(' ').unwrap_or(inner);
            let inner = inner.strip_suffix(' ').unwrap_or(inner);
            let new = format!("{}{inner}{}", &text[..lead], &text[lead + t.len()..]);
            self.doc.replace(a, b, &new, self.cursor);
            let n = new.chars().count();
            if self.anchor.is_some() {
                self.anchor = Some(a);
            }
            self.cursor = a + n;
        } else {
            let new = format!("{open} {text} {close}");
            self.doc.replace(a, b, &new, self.cursor);
            if self.anchor.is_some() {
                self.anchor = Some(a);
            }
            self.cursor = a + new.chars().count();
        }
        self.doc.break_undo_group();
        true
    }

    /// The word at the cursor (else the selection) as a char range.
    fn word_or_selection(&self) -> Option<(usize, usize)> {
        if let Some(s) = self.selection() {
            return Some(s);
        }
        let r = &self.doc.rope;
        let is_w = |c: char| c.is_alphanumeric() || c == '_';
        let (mut s, mut e) = (self.cursor, self.cursor);
        while s > 0 && is_w(r.char(s - 1)) {
            s -= 1;
        }
        while e < r.len_chars() && is_w(r.char(e)) {
            e += 1;
        }
        (e > s).then_some((s, e))
    }

    /// Ctrl+Shift+L: a cursor (and selection) at every match of the
    /// selection or the word at the cursor.
    pub fn select_all_occurrences(&mut self) -> bool {
        let Some((a, b)) = self.word_or_selection() else { return false };
        let needle: String = self.doc.rope.slice(a..b).to_string();
        let text = self.doc.rope.to_string();
        let n = needle.chars().count();
        let mut hits: Vec<usize> = text.match_indices(&needle).map(|(i, _)| self.doc.rope.byte_to_char(i)).collect();
        hits.dedup();
        if hits.len() > 10_000 {
            hits.truncate(10_000);
        }
        self.anchor = Some(a);
        self.cursor = b;
        self.cursors = hits.into_iter().filter(|&s| s != a).map(|s| (s + n, Some(s))).collect();
        true
    }

    /// Shift+Alt+I: a cursor at the end of every line the selection
    /// touches.
    pub fn cursors_at_line_ends(&mut self) -> bool {
        let Some((a, b)) = self.selection() else { return false };
        let r = &self.doc.rope;
        let (la, mut lb) = (r.char_to_line(a), r.char_to_line(b));
        // (A selection ending at a line's start leaves that line out.)
        if lb > la && b == r.line_to_char(lb) {
            lb -= 1;
        }
        let end = |l: usize| self.doc.line_byte_to_char(l, usize::MAX);
        self.anchor = None;
        self.cursor = end(la);
        self.cursors = (la + 1..=lb).map(|l| (end(l), None)).collect();
        true
    }

    /// Duplicate Selection: the selection again after itself (no
    /// selection: the line, as Copy Line Down).
    pub fn duplicate_selection(&mut self) -> bool {
        let Some((a, b)) = self.selection() else {
            self.move_lines(true, true);
            return true;
        };
        let text: String = self.doc.rope.slice(a..b).to_string();
        self.doc.break_undo_group();
        self.doc.insert(b, &text, self.cursor);
        self.doc.break_undo_group();
        self.anchor = Some(b);
        self.cursor = b + text.chars().count();
        true
    }

    /// Trim Trailing Whitespace: every line's (the cursor kept on its line).
    pub fn trim_trailing_whitespace(&mut self) -> bool {
        let text = self.doc.rope.to_string();
        let trimmed: String = text.split('\n').map(|l| l.trim_end_matches([' ', '\t'])).collect::<Vec<_>>().join("\n");
        if trimmed == text {
            return false;
        }
        let (line, col) = self.cursor_line_col();
        self.doc.replace_all_minimal(&trimmed, self.cursor);
        let line = line.min(self.doc.len_lines().saturating_sub(1));
        let len = self.doc.line(line).chars().count();
        self.cursor = self.doc.rope.line_to_char(line) + col.min(len);
        self.anchor = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Key, KeyEvent, Mods};

    fn key(ed: &mut EditorView, k: Key, m: Mods) {
        let mut clip = String::new();
        ed.handle_key(&KeyEvent::new(k, m), &mut clip);
    }

    fn typed(ed: &mut EditorView, s: &str) {
        for c in s.chars() {
            key(ed, Key::Char(c), Mods::NONE);
        }
    }

    #[test]
    fn pairs_close_step_over_and_go_together() {
        let mut ed = EditorView::new(Document::new());
        typed(&mut ed, "f(");
        assert_eq!(ed.doc.rope.to_string(), "f()");
        typed(&mut ed, "x)");
        assert_eq!((ed.doc.rope.to_string().as_str(), ed.cursor), ("f(x)", 4));
        typed(&mut ed, " [");
        key(&mut ed, Key::Backspace, Mods::NONE);
        assert_eq!(ed.doc.rope.to_string(), "f(x) ");
        // (Not before a word; a quote not after one.)
        let mut ed = EditorView::new(Document::from_str("word"));
        typed(&mut ed, "(");
        assert_eq!(ed.doc.rope.to_string(), "(word");
        let mut ed = EditorView::new(Document::new());
        typed(&mut ed, "don't");
        assert_eq!(ed.doc.rope.to_string(), "don't");
        typed(&mut ed, " \"hi\"");
        assert_eq!(ed.doc.rope.to_string(), "don't \"hi\"");
        // An opener around a selection.
        let mut ed = EditorView::new(Document::from_str("a + b"));
        ed.anchor = Some(0);
        ed.cursor = 5;
        typed(&mut ed, "(");
        assert_eq!((ed.doc.rope.to_string().as_str(), ed.selection()), ("(a + b)", Some((1, 6))));
    }

    #[test]
    fn block_comments_occurrences_and_line_ends() {
        let mut ed = EditorView::new(Document::from_str("  int x = 1;\nint y;"));
        ed.block_comment = Some(("/*".into(), "*/".into()));
        ed.toggle_block_comment();
        assert_eq!(ed.doc.rope.to_string(), "  /* int x = 1; */\nint y;");
        ed.toggle_block_comment();
        assert_eq!(ed.doc.rope.to_string(), "  int x = 1;\nint y;");
        let mut ed = EditorView::new(Document::from_str("ab x ab y ab"));
        ed.select_all_occurrences();
        assert_eq!(ed.all_cursors().len(), 3);
        typed(&mut ed, "z");
        assert_eq!(ed.doc.rope.to_string(), "z x z y z");
        let mut ed = EditorView::new(Document::from_str("one\ntwo\nthree"));
        ed.anchor = Some(0);
        ed.cursor = 9;
        ed.cursors_at_line_ends();
        typed(&mut ed, ";");
        assert_eq!(ed.doc.rope.to_string(), "one;\ntwo;\nthree;");
        let mut ed = EditorView::new(Document::from_str("a  \nb\t\n"));
        ed.trim_trailing_whitespace();
        assert_eq!(ed.doc.rope.to_string(), "a\nb\n");
    }
}
