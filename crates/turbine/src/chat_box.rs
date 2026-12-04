//! The AI box under the chat: a field of several lines (it grows as you
//! write, up to [`MAX_ROWS`]; Shift+Enter or a tap of Right Shift starts a
//! new line, Enter sends), what's attached to the question (files, folders,
//! the selection, Problems... as chips above the text, each with its ×),
//! and `@`: typing it lists what can be attached, as Cursor's and VS Code's
//! chats do.

use std::path::{Path, PathBuf};
use turbine_text::unicode::str_width;
use turbine_ui::event::{Key, KeyEvent};
use turbine_ui::theme::{Style, Theme};
use turbine_ui::{Canvas, CursorShape, Point, Rect};

/// The most rows the text takes before it scrolls.
pub const MAX_ROWS: usize = 8;

/// Something attached to the question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attach {
    File(PathBuf),
    Folder(PathBuf),
    /// The editor's file in front, its selection, Problems, the terminal's
    /// text, git's changes.
    Special(&'static str),
}

/// The special things `@` offers: (name, what it is).
pub const SPECIALS: [(&str, &str); 5] = [
    ("file", "the file in front"),
    ("selection", "the selected text"),
    ("problems", "errors and warnings"),
    ("terminal", "the terminal's last output"),
    ("changes", "git's uncommitted changes"),
];

impl Attach {
    /// Its chip's words ("main.rs", "src/", "@problems").
    pub fn label(&self, root: &Path) -> String {
        let rel = |p: &Path| p.strip_prefix(root).unwrap_or(p).display().to_string();
        match self {
            Attach::File(p) => rel(p),
            Attach::Folder(p) => format!("{}/", rel(p).trim_end_matches('/')),
            Attach::Special(s) => format!("@{s}"),
        }
    }
}

#[derive(Default)]
pub struct ChatBox {
    pub text: String,
    /// Byte offset.
    pub cursor: usize,
    /// The selection's other end (byte offset), while there's one.
    pub anchor: Option<usize>,
    pub attached: Vec<Attach>,
    /// The first row shown (a long question scrolls).
    pub scroll: usize,
    /// Where the chips were drawn, each's × last: (whole chip, its ×).
    pub chip_rects: std::cell::RefCell<Vec<(Rect, Rect)>>,
    /// Where the 📎 button was drawn.
    pub clip_rect: std::cell::Cell<Rect>,
    /// Where the text was drawn, and its first row shown (for the mouse).
    pub text_rect: std::cell::Cell<Rect>,
    pub scroll_drawn: std::cell::Cell<usize>,
    /// Ctrl+Z / Ctrl+Y: the text and cursor before each change (a run of
    /// typing one step), and what was undone.
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
    /// The last change was typing a word (the next letter joins its step).
    typing: bool,
}

impl ChatBox {
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.typing = false;
        self.text.clear();
        self.cursor = 0;
        self.anchor = None;
        self.scroll = 0;
        self.attached.clear();
    }

    pub fn attach(&mut self, a: Attach) {
        if !self.attached.contains(&a) {
            self.attached.push(a);
        }
    }

    /// The selected bytes, when any.
    pub fn selection(&self) -> Option<(usize, usize)> {
        self.anchor.filter(|a| *a != self.cursor && *a <= self.text.len()).map(|a| crate::views::ordered(a, self.cursor))
    }

    /// Before a change: kept for Undo (typing a word: one step).
    fn snapshot(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.undo.push((self.text.clone(), self.cursor));
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.typing = typing;
    }

    /// Ctrl+Z (or, `redo`, Ctrl+Y): the text as it was. True when there was a step.
    pub fn undo(&mut self, redo: bool) -> bool {
        let (from, to) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some((t, c)) = from.pop() else { return false };
        to.push((std::mem::replace(&mut self.text, t), self.cursor));
        self.cursor = c.min(self.text.len());
        self.anchor = None;
        self.typing = false;
        true
    }

    /// Where the word before `i` starts (blanks skipped, then a word or a
    /// run of punctuation), and where the one after `i` ends.
    fn word_left(&self, i: usize) -> usize {
        let t = &self.text[..i];
        let mut it = t.char_indices().rev().peekable();
        while it.peek().is_some_and(|(_, c)| c.is_whitespace()) {
            it.next();
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let Some(&(_, first)) = it.peek() else { return 0 };
        let same = |c: char| if word(first) { word(c) } else { !word(c) && !c.is_whitespace() };
        let mut at = i;
        for (j, c) in it {
            if !same(c) {
                break;
            }
            at = j;
        }
        if at == i { 0 } else { at }
    }

    fn word_right(&self, i: usize) -> usize {
        let t = &self.text[i..];
        let mut it = t.char_indices().peekable();
        while it.peek().is_some_and(|(_, c)| c.is_whitespace()) {
            it.next();
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let Some(&(_, first)) = it.peek() else { return self.text.len() };
        let same = |c: char| if word(first) { word(c) } else { !word(c) && !c.is_whitespace() };
        for (j, c) in it {
            if !same(c) {
                return i + j;
            }
        }
        self.text.len()
    }

    fn delete_selection(&mut self) -> bool {
        let Some((a, b)) = self.selection() else {
            self.anchor = None;
            return false;
        };
        self.text.replace_range(a..b, "");
        self.cursor = a;
        self.anchor = None;
        true
    }

    pub fn insert(&mut self, s: &str) {
        self.snapshot(false);
        self.delete_selection();
        let s = s.replace("\r\n", "\n");
        self.text.insert_str(self.cursor, &s);
        self.cursor += s.len();
    }

    /// The text cut into the rows it shows on, `width` columns each:
    /// byte ranges (a `\n` ends a row; long lines wrap).
    pub fn rows(&self, width: usize) -> Vec<(usize, usize)> {
        let width = width.max(4);
        let mut out = Vec::new();
        let mut start = 0;
        for line in self.text.split('\n') {
            let end_of_line = start + line.len();
            let mut row_start = start;
            let mut w = 0;
            // (Where the row may break: after a blank or a dash; a word wider
            // than a row is cut.)
            let mut brk: Option<(usize, usize)> = None;
            for (i, ch) in line.char_indices() {
                let at = start + i;
                let cw = str_width(ch.encode_utf8(&mut [0; 4])).max(1);
                if w + cw > width && ch != ' ' {
                    match brk.filter(|(b, _)| *b > row_start) {
                        Some((b, bw)) => {
                            out.push((row_start, b));
                            row_start = b;
                            w -= bw;
                        }
                        None => {
                            out.push((row_start, at));
                            row_start = at;
                            w = 0;
                        }
                    }
                    brk = None;
                }
                w += cw;
                if ch == ' ' || ch == '-' || ch == '/' {
                    brk = Some((at + ch.len_utf8(), w));
                }
            }
            out.push((row_start, end_of_line));
            start = end_of_line + 1;
        }
        out
    }

    /// How many rows the text takes (1..=MAX_ROWS).
    pub fn height(&self, width: usize) -> usize {
        self.rows(width).len().clamp(1, MAX_ROWS)
    }

    /// The row the cursor is on, and its column there.
    fn cursor_row_col(&self, rows: &[(usize, usize)]) -> (usize, usize) {
        // (At a wrap the cursor shows at the next row's start.)
        let r = rows.iter().rposition(|(a, _)| *a <= self.cursor).unwrap_or(0);
        let (a, _) = rows[r];
        (r, str_width(&self.text[a..self.cursor]))
    }

    /// The cursor's on the box's first row, or its last (Up / Down go
    /// through the messages sent from there).
    pub fn on_first_row(&self, width: usize) -> bool {
        let rows = self.rows(width);
        self.cursor_row_col(&rows).0 == 0
    }

    pub fn on_last_row(&self, width: usize) -> bool {
        let rows = self.rows(width);
        self.cursor_row_col(&rows).0 + 1 >= rows.len()
    }

    /// The `@word` being typed: where its @ is, and the word.
    pub fn mention(&self) -> Option<(usize, String)> {
        let before = &self.text[..self.cursor];
        let at = before.rfind('@')?;
        let word = &before[at + 1..];
        if word.contains(char::is_whitespace) {
            return None;
        }
        // (An @ starting a word: not one inside an address.)
        if at > 0 && !before[..at].ends_with(char::is_whitespace) {
            return None;
        }
        Some((at, word.to_string()))
    }

    /// The `@word` being typed replaced by `with` (and a space).
    pub fn finish_mention(&mut self, with: &str) {
        if let Some((at, _)) = self.mention() {
            self.text.replace_range(at..self.cursor, &format!("@{with} "));
            self.cursor = at + with.len() + 2;
        }
    }

    /// Edit keys (Enter is the caller's); true when something changed.
    pub fn key(&mut self, k: &KeyEvent, width: usize) -> bool {
        let prev = |s: &str, i: usize| s[..i].char_indices().next_back().map_or(0, |(j, _)| j);
        let next = |s: &str, i: usize| s[i..].chars().next().map_or(i, |c| i + c.len_utf8());
        let rows = self.rows(width);
        // (Shift with a move selects; a move without it ends the selection,
        // Left / Right at its side.)
        if matches!(k.key, Key::Left | Key::Right | Key::Home | Key::End | Key::Up | Key::Down) {
            // (A move ends a run of typing: the next letter starts a step.)
            self.typing = false;
            if k.mods.shift {
                self.anchor.get_or_insert(self.cursor);
            } else if let Some((a, b)) = self.selection().filter(|_| matches!(k.key, Key::Left | Key::Right)) {
                self.anchor = None;
                self.cursor = if k.key == Key::Left { a } else { b };
                return true;
            } else {
                self.anchor = None;
            }
        }
        let word_key = k.mods.ctrl || k.mods.alt;
        match k.key {
            // Undo and redo.
            Key::Char('z' | 'Z') if k.mods.ctrl && !k.mods.alt => return self.undo(k.mods.shift),
            Key::Char('y' | 'Y') if k.mods.ctrl && !k.mods.alt => return self.undo(true),
            Key::Char(c) if !k.mods.ctrl && !k.mods.alt => {
                self.snapshot(!c.is_whitespace());
                self.delete_selection();
                self.text.insert(self.cursor, c);
                self.cursor += c.len_utf8();
            }
            Key::Backspace | Key::Delete if self.selection().is_some() => {
                self.snapshot(false);
                self.delete_selection();
            }
            // Ctrl/Alt+Backspace: the word before; Ctrl/Alt+Delete, Alt+D:
            // the word after; Ctrl+U: back to the line's start.
            Key::Backspace if word_key && self.cursor > 0 => {
                self.snapshot(false);
                let a = self.word_left(self.cursor);
                self.text.replace_range(a..self.cursor, "");
                self.cursor = a;
            }
            Key::Delete if word_key && self.cursor < self.text.len() => {
                self.snapshot(false);
                let b = self.word_right(self.cursor);
                self.text.replace_range(self.cursor..b, "");
            }
            Key::Char('d' | 'D') if k.mods.alt && !k.mods.ctrl && self.cursor < self.text.len() => {
                self.snapshot(false);
                let b = self.word_right(self.cursor);
                self.text.replace_range(self.cursor..b, "");
            }
            Key::Char('u' | 'U') if k.mods.ctrl && !k.mods.alt => {
                let a = self.text[..self.cursor].rfind('\n').map_or(0, |i| i + 1);
                if a == self.cursor {
                    return false;
                }
                self.snapshot(false);
                self.text.replace_range(a..self.cursor, "");
                self.cursor = a;
            }
            // Ctrl/Alt+Left/Right: a word at a time (Shift: selecting).
            Key::Left if word_key => self.cursor = self.word_left(self.cursor),
            Key::Right if word_key => self.cursor = self.word_right(self.cursor),
            Key::Backspace if self.cursor > 0 => {
                self.snapshot(false);
                let p = prev(&self.text, self.cursor);
                self.text.replace_range(p..self.cursor, "");
                self.cursor = p;
            }
            // (Backspace in an empty box takes the last chip.)
            Key::Backspace if self.text.is_empty() && !self.attached.is_empty() => {
                self.attached.pop();
            }
            Key::Delete if self.cursor < self.text.len() => {
                self.snapshot(false);
                let n = next(&self.text, self.cursor);
                self.text.replace_range(self.cursor..n, "");
            }
            Key::Left => self.cursor = prev(&self.text, self.cursor),
            Key::Right => self.cursor = next(&self.text, self.cursor),
            Key::Home => self.cursor = rows[self.cursor_row_col(&rows).0].0,
            Key::End => self.cursor = rows[self.cursor_row_col(&rows).0].1,
            Key::Up | Key::Down => {
                let (r, col) = self.cursor_row_col(&rows);
                let to = if k.key == Key::Up { r.checked_sub(1) } else { Some(r + 1).filter(|t| *t < rows.len()) };
                let Some(to) = to else { return false };
                let (a, b) = rows[to];
                let mut at = a;
                let mut w = 0;
                for (i, ch) in self.text[a..b].char_indices() {
                    let cw = str_width(ch.encode_utf8(&mut [0; 4])).max(1);
                    if w + cw > col {
                        break;
                    }
                    w += cw;
                    at = a + i + ch.len_utf8();
                }
                self.cursor = at;
            }
            _ => return false,
        }
        true
    }

    /// The rows above the field the chips take (0 or 1).
    pub fn chip_rows(&self) -> i32 {
        i32::from(!self.attached.is_empty())
    }

    /// Draw the chips (when any) on `chips`' row, and the text in `field`
    /// (its rows), a hint while empty, the cursor when focused.
    pub fn draw(&self, c: &mut Canvas, chips: Option<Rect>, field: Rect, theme: &Theme, focused: bool, hint: &str, root: &Path) {
        let s = &theme.scheme;
        // The 📎 button at the field's right, then the chips.
        let mut rects = Vec::new();
        if let Some(cr) = chips {
            c.fill(cr, " ", s.panel);
            let mut x = cr.x;
            for a in &self.attached {
                let label = format!(" {} ×", a.label(root));
                let w = str_width(&label) as i32 + 1;
                if x + w > cr.right() {
                    c.print(x, cr.y, "…", s.panel);
                    break;
                }
                let st = Style::new(s.list_selected_unfocused.fg, s.list_selected_unfocused.bg);
                c.print(x, cr.y, &label, st);
                c.print(x + w - 1, cr.y, " ", st);
                rects.push((Rect::new(x, cr.y, w, 1), Rect::new(x + w - 3, cr.y, 2, 1)));
                x += w + 1;
            }
        }
        *self.chip_rects.borrow_mut() = rects;
        c.fill(field, " ", s.input);
        let clip = Rect::new(field.right() - 2, field.y, 2, 1);
        self.clip_rect.set(clip);
        c.print(clip.x, clip.y, if theme.style.icons { "\u{ea7f}" } else { "+" }, Style::new(s.editor_gutter.fg, s.input.bg));
        let text_r = Rect::new(field.x + 1, field.y, (field.w - 4).max(1), field.h);
        self.text_rect.set(text_r);
        let mut fc = c.sub(text_r);
        if self.text.is_empty() && !hint.is_empty() {
            fc.print(text_r.x, text_r.y, hint, Style::new(s.editor_gutter.fg, s.input.bg));
        }
        let rows = self.rows(text_r.w as usize);
        let (cr, ccol) = self.cursor_row_col(&rows);
        let h = field.h.max(1) as usize;
        // (The cursor's row kept in view.)
        let scroll = self.scroll.min(cr).max((cr + 1).saturating_sub(h));
        self.scroll_drawn.set(scroll);
        for (i, (a, b)) in rows.iter().enumerate().skip(scroll).take(h) {
            let line = &self.text[*a..*b];
            let y = text_r.y + (i - scroll) as i32;
            // (An @mention stands out.)
            let mut x = text_r.x;
            let sel = self.selection();
            let mut at = *a;
            for word in split_keep(line) {
                let st = if word.starts_with('@') && word.len() > 1 { Style::new(s.help_link.fg, s.input.bg) } else { s.input };
                // (Selected characters in the selection's colours.)
                match sel {
                    Some((sa, sb)) if at < sb && at + word.len() > sa => {
                        for (i, ch) in word.char_indices() {
                            let b = at + i;
                            // (Selected: the colours reversed, plain to see on any theme.)
                            let cs = if b >= sa && b < sb { Style { fg: st.bg, bg: st.fg, ..st } } else { st };
                            x = fc.print(x, y, ch.encode_utf8(&mut [0; 4]), cs);
                        }
                    }
                    _ => x = fc.print(x, y, word, st),
                }
                at += word.len();
            }
        }
        if focused {
            c.set_cursor(Point::new(text_r.x + ccol as i32, text_r.y + (cr - scroll) as i32), CursorShape::Bar);
        }
    }
}

impl ChatBox {
    /// The byte under a point of the screen (nearest, when off the text).
    pub fn offset_at(&self, p: Point) -> usize {
        let r = self.text_rect.get();
        if r.w <= 0 {
            return self.text.len();
        }
        let rows = self.rows(r.w as usize);
        let row = (self.scroll_drawn.get() as i64 + (p.y - r.y) as i64).clamp(0, rows.len() as i64 - 1) as usize;
        let (a, b) = rows[row];
        let col = (p.x - r.x).max(0) as usize;
        let mut w = 0;
        for (i, ch) in self.text[a..b].char_indices() {
            let cw = str_width(ch.encode_utf8(&mut [0; 4])).max(1);
            // (Past half a character: after it.)
            if w + cw / 2 + cw % 2 > col {
                return a + i;
            }
            w += cw;
        }
        b
    }

    /// The word around byte `at` (letters, digits, _ ; else the one character).
    /// What `clicks` presses select around `at`: 2 its word, 3 its line,
    /// 4 its paragraph (lines up to blank ones).
    pub fn unit_at(&self, at: usize, clicks: u8) -> (usize, usize) {
        let t = &self.text;
        let at = at.min(t.len());
        match clicks {
            0..=2 => self.word_at(at),
            3 => {
                let s = t[..at].rfind('\n').map_or(0, |i| i + 1);
                let e = t[at..].find('\n').map_or(t.len(), |i| at + i);
                (s, e)
            }
            _ => {
                let s = t[..at].rfind("\n\n").map_or(0, |i| i + 2);
                let e = t[at..].find("\n\n").map_or(t.len(), |i| at + i);
                (s, e)
            }
        }
    }

    pub fn word_at(&self, at: usize) -> (usize, usize) {
        let is_w = |c: char| c.is_alphanumeric() || c == '_';
        let t = &self.text;
        let at = at.min(t.len());
        let start = t[..at].char_indices().rev().take_while(|(_, c)| is_w(*c)).last().map_or(at, |(i, _)| i);
        let end = t[at..].char_indices().find(|(_, c)| !is_w(*c)).map_or(t.len(), |(i, _)| at + i);
        if start == end {
            let n = t[at..].chars().next().map_or(0, char::len_utf8);
            return (at, at + n);
        }
        (start, end)
    }
}

impl crate::views::TextEdit for ChatBox {
    fn select_all(&mut self) {
        self.anchor = Some(0);
        self.cursor = self.text.len();
    }
    fn selected_text(&self) -> Option<String> {
        self.selection().map(|(a, b)| self.text[a..b].to_string())
    }
    fn take_selection(&mut self) -> Option<String> {
        let t = self.selected_text()?;
        self.snapshot(false);
        self.delete_selection();
        Some(t)
    }
    fn insert_text(&mut self, s: &str) {
        self.insert(s);
    }
}

/// The line in words and the spaces between them, in order.
fn split_keep(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_space = None;
    for (i, ch) in s.char_indices() {
        let sp = ch.is_whitespace();
        if in_space.is_some_and(|w| w != sp) {
            out.push(&s[start..i]);
            start = i;
        }
        in_space = Some(sp);
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// The project's files and folders, for `@` (folders end with /), off the
/// UI thread.
pub fn list_project(roots: &[PathBuf]) -> Vec<(PathBuf, bool)> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = roots.iter().rev().cloned().collect();
    while let Some(d) = stack.pop() {
        let Ok(rd) = turbine_host::fs::read_dir(&d) else { continue };
        for e in rd {
            if out.len() >= 50_000 {
                return out;
            }
            if e.meta.is_dir {
                if !e.meta.is_symlink && !matches!(e.name.as_str(), ".git" | "target" | "node_modules" | ".direnv" | "result" | "__pycache__" | ".venv") {
                    out.push((e.path.clone(), true));
                    stack.push(e.path);
                }
            } else {
                out.push((e.path, false));
            }
        }
    }
    out
}

/// What `@query` offers: the specials whose names fit, then files and
/// folders best first (`root` shortens their names). (label, detail, what).
pub fn suggestions(query: &str, files: &[(PathBuf, bool)], root: &Path) -> Vec<(String, String, Attach)> {
    let q = query.to_lowercase();
    let mut out: Vec<(String, String, Attach)> = SPECIALS
        .iter()
        .filter(|(n, _)| n.starts_with(&q) || q.is_empty())
        .map(|(n, d)| (format!("@{n}"), d.to_string(), Attach::Special(n)))
        .collect();
    let mut scored: Vec<(i32, &PathBuf, bool)> = files
        .iter()
        .filter_map(|(p, dir)| {
            let rel = p.strip_prefix(root).unwrap_or(p).display().to_string();
            let s = if q.is_empty() { Some(-(rel.len() as i32)) } else { crate::palette::fuzzy(&q, &rel) };
            s.map(|s| (s, p, *dir))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    for (_, p, dir) in scored.into_iter().take(50) {
        let a = if dir { Attach::Folder(p.clone()) } else { Attach::File(p.clone()) };
        out.push((a.label(root), if dir { "folder".into() } else { String::new() }, a));
    }
    out
}

/// The question's context from attached files and folders (read off the UI
/// thread): each file whole up to a limit, a folder's listing and its
/// smaller text files while the budget lasts.
pub fn read_attached(items: &[Attach], root: &Path) -> String {
    const FILE_MAX: usize = 64 * 1024;
    const BUDGET: usize = 256 * 1024;
    let mut out = String::new();
    let lang = |p: &Path| p.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let rel = |p: &Path| p.strip_prefix(root).unwrap_or(p).display().to_string();
    let file = |p: &Path, out: &mut String| {
        let Ok(t) = turbine_host::fs::read_to_string(p) else { return };
        if t.contains('\0') {
            return;
        }
        let cut = if t.len() > FILE_MAX { &t[..t.floor_char_boundary(FILE_MAX)] } else { &t[..] };
        out.push_str(&format!("File: {}\n```{}\n{}{}\n```\n\n", rel(p), lang(p), cut, if cut.len() < t.len() { "\n… (cut)" } else { "" }));
    };
    for a in items {
        if out.len() > BUDGET {
            out.push_str("(More was attached than fits.)\n");
            break;
        }
        match a {
            Attach::File(p) => file(p, &mut out),
            Attach::Folder(p) => {
                let all = list_project(&[p.clone()]);
                out.push_str(&format!("Folder: {}/ ({} entries)\n", rel(p), all.len()));
                for (q, dir) in all.iter().take(400) {
                    out.push_str(&format!("  {}{}\n", rel(q), if *dir { "/" } else { "" }));
                }
                out.push('\n');
                for (q, dir) in &all {
                    if *dir || out.len() > BUDGET {
                        continue;
                    }
                    if turbine_host::fs::metadata(q).is_ok_and(|m| m.len <= 32 * 1024) {
                        file(q, &mut out);
                    }
                }
            }
            Attach::Special(_) => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbine_ui::event::Mods;

    #[test]
    fn rows_wrap_and_break() {
        let mut b = ChatBox::default();
        b.insert("hello world\nsecond");
        // ("hello " | "world" | "second")
        assert_eq!(b.rows(6).len(), 3);
        // (Words kept whole.)
        let mut b2 = ChatBox::default();
        b2.insert("one two three four");
        let r: Vec<&str> = b2.rows(9).iter().map(|(a, z)| &b2.text[*a..*z]).collect();
        assert_eq!(r, ["one two ", "three ", "four"]);
        assert_eq!(b.height(80), 2);
        b.insert(&"\nx".repeat(20));
        assert_eq!(b.height(80), MAX_ROWS);
    }

    #[test]
    fn up_down_and_home_end_by_row() {
        let mut b = ChatBox::default();
        b.insert("abc\ndefgh");
        b.key(&KeyEvent::plain(Key::Up), 40);
        assert_eq!(b.cursor, 3);
        b.key(&KeyEvent::plain(Key::Home), 40);
        assert_eq!(b.cursor, 0);
        b.key(&KeyEvent::plain(Key::Down), 40);
        assert_eq!(b.cursor, 4);
        b.key(&KeyEvent::plain(Key::End), 40);
        assert_eq!(b.cursor, b.text.len());
    }

    #[test]
    fn mentions() {
        let mut b = ChatBox::default();
        b.insert("look at @mai");
        assert_eq!(b.mention(), Some((8, "mai".into())));
        b.finish_mention("src/main.rs");
        assert_eq!(b.text, "look at @src/main.rs ");
        assert!(b.mention().is_none());
        b.insert("me@home");
        assert!(b.mention().is_none(), "an address isn't a mention");
        let files = vec![(PathBuf::from("/p/src/main.rs"), false), (PathBuf::from("/p/src"), true)];
        let s = suggestions("pro", &files, Path::new("/p"));
        assert_eq!(s[0].2, Attach::Special("problems"));
        let s = suggestions("main", &files, Path::new("/p"));
        assert_eq!(s[0].2, Attach::File(PathBuf::from("/p/src/main.rs")));
        assert_eq!(Attach::Folder(PathBuf::from("/p/src")).label(Path::new("/p")), "src/");
        // (Backspace in an empty box takes the last chip.)
        let mut b = ChatBox::default();
        b.attach(Attach::Special("file"));
        b.key(&KeyEvent::new(Key::Backspace, Mods::NONE), 40);
        assert!(b.attached.is_empty());
    }
}
