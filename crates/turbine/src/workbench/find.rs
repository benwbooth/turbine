//! Find and Replace in the editor (Cursor's find widget): a small box at
//! the top right of the editor with the query, toggles for case, whole
//! word and regex, the match count, and a replace row (Ctrl+H).

use super::*;
use super::shell::Focus;

#[derive(Default)]
pub(super) struct FindBar {
    pub open: bool,
    pub query: LineInput,
    pub replace: LineInput,
    /// The replace row is shown; typing goes to it.
    pub replacing: bool,
    pub in_replace: bool,
    pub case: bool,
    pub word: bool,
    pub regex: bool,
    pub error: Option<String>,
    /// What the matches were found for: (window, version, query, flags).
    found_for: Option<(u32, u64, String, (bool, bool, bool))>,
}

/// The pattern for the query and flags (None for an empty query).
fn pattern(q: &str, case: bool, word: bool, regex: bool) -> Option<Result<regex::Regex, String>> {
    if q.is_empty() {
        return None;
    }
    let body = if regex { q.to_string() } else { regex::escape(q) };
    let body = if word { format!(r"\b(?:{body})\b") } else { body };
    let body = if case { body } else { format!("(?i){body}") };
    Some(regex::RegexBuilder::new(&body).multi_line(true).build().map_err(|e| e.to_string().lines().last().unwrap_or("bad pattern").to_string()))
}

const MAX_MATCHES: usize = 20_000;

impl Workbench {
    /// The box's place: the top right of the editor in front.
    pub(super) fn find_rect(&self) -> Option<Rect> {
        let i = self.editor_index()?;
        let inner = self.windows[i].win.inner();
        let w = 56.min(inner.w);
        let h = if self.find.replacing { 4 } else { 3 };
        Some(Rect::new(inner.right() - w, inner.y, w, h))
    }

    pub(super) fn open_find(&mut self, replace: bool) {
        // (The selection, when it's one line, is what to find.)
        if let Some(i) = self.editor_index() {
            if let Some(t) = self.windows[i].ed.selected_text().filter(|t| !t.contains('\n') && !t.is_empty()) {
                self.find.query.set(&t);
            }
        }
        self.find.open = true;
        self.find.replacing = replace;
        self.find.in_replace = replace && !self.find.query.text.is_empty();
        self.shell.focus = Focus::Find;
        self.refind(true);
    }

    pub(super) fn close_find(&mut self) {
        self.find.open = false;
        for w in &mut self.windows {
            w.ed.found.clear();
            w.ed.found_current = None;
        }
        if self.shell.focus == Focus::Find {
            self.shell.focus = Focus::Editors;
        }
    }

    /// Find again when the query, flags or text changed; `jump`: select
    /// the first match from the cursor.
    pub(super) fn refind(&mut self, jump: bool) {
        if !self.find.open {
            return;
        }
        let Some(i) = self.editor_index() else { return };
        let f = &self.find;
        let key = (self.windows[i].win.id, self.windows[i].ed.doc.version, f.query.text.clone(), (f.case, f.word, f.regex));
        if self.find.found_for.as_ref() == Some(&key) && !jump {
            return;
        }
        self.find.found_for = Some(key);
        let ed = &mut self.windows[i].ed;
        ed.found.clear();
        ed.found_current = None;
        self.find.error = None;
        let re = match pattern(&self.find.query.text, self.find.case, self.find.word, self.find.regex) {
            None => return,
            Some(Err(e)) => {
                self.find.error = Some(e);
                return;
            }
            Some(Ok(re)) => re,
        };
        let text = ed.doc.rope.to_string();
        for m in re.find_iter(&text).take(MAX_MATCHES) {
            if m.start() == m.end() {
                continue;
            }
            ed.found.push((ed.doc.rope.byte_to_char(m.start()), ed.doc.rope.byte_to_char(m.end())));
        }
        if jump {
            let from = ed.selection().map_or(ed.cursor, |(a, _)| a);
            let k = ed.found.partition_point(|&(a, _)| a < from);
            self.select_match(if k < self.windows[i].ed.found.len() { k } else { 0 });
        } else if let Some(k) = {
            let c = ed.cursor;
            ed.found.iter().position(|&(_, e)| e == c)
        } {
            ed.found_current = Some(k);
        }
    }

    fn select_match(&mut self, k: usize) {
        let Some(i) = self.editor_index() else { return };
        let ed = &mut self.windows[i].ed;
        let Some(&(a, b)) = ed.found.get(k) else { return };
        ed.found_current = Some(k);
        ed.anchor = Some(a);
        ed.cursor = b;
        ed.ensure_cursor_visible();
    }

    /// Next (or previous) match, wrapping around.
    pub(super) fn find_step(&mut self, forward: bool) {
        self.refind(false);
        let Some(i) = self.editor_index() else { return };
        let ed = &self.windows[i].ed;
        let n = ed.found.len();
        if n == 0 {
            return;
        }
        let k = match ed.found_current {
            Some(k) if forward => (k + 1) % n,
            Some(k) => (k + n - 1) % n,
            None => {
                // (The first one after the cursor, or the last one before it.)
                let c = ed.cursor;
                if forward { ed.found.partition_point(|&(a, _)| a < c) % n } else { (ed.found.partition_point(|&(a, _)| a < c) + n - 1) % n }
            }
        };
        self.select_match(k);
    }

    /// Replace the current match and go to the next.
    pub(super) fn replace_one(&mut self) {
        self.refind(false);
        let Some(i) = self.editor_index() else { return };
        let Some(Ok(re)) = pattern(&self.find.query.text, self.find.case, self.find.word, self.find.regex) else { return };
        let ed = &mut self.windows[i].ed;
        let Some(k) = ed.found_current else {
            self.find_step(true);
            return;
        };
        let (a, b) = ed.found[k];
        let old = ed.doc.rope.slice(a..b).to_string();
        let new = if self.find.regex { re.replace(&old, self.find.replace.text.as_str()).into_owned() } else { self.find.replace.text.clone() };
        ed.doc.break_undo_group();
        ed.doc.replace(a, b, &new, ed.cursor);
        ed.cursor = a + new.chars().count();
        ed.anchor = None;
        ed.doc.break_undo_group();
        self.find.found_for = None;
        self.refind(false);
        // The next one after what was put in.
        let ed = &self.windows[i].ed;
        let c = ed.cursor;
        let n = ed.found.len();
        if n > 0 {
            let k = ed.found.partition_point(|&(s, _)| s < c) % n;
            self.select_match(k);
        }
    }

    /// Replace every match (one undo step). Returns how many.
    pub(super) fn replace_all(&mut self) -> usize {
        self.refind(false);
        let Some(i) = self.editor_index() else { return 0 };
        let Some(Ok(re)) = pattern(&self.find.query.text, self.find.case, self.find.word, self.find.regex) else { return 0 };
        let ed = &mut self.windows[i].ed;
        let text = ed.doc.rope.to_string();
        let rep = self.find.replace.text.as_str();
        let new = if self.find.regex { re.replace_all(&text, rep).into_owned() } else { re.replace_all(&text, regex::NoExpand(rep)).into_owned() };
        let n = ed.found.len();
        if n > 0 {
            ed.doc.break_undo_group();
            ed.doc.replace_all_minimal(&new, ed.cursor);
            ed.doc.break_undo_group();
            ed.cursor = ed.cursor.min(ed.doc.rope.len_chars());
            ed.anchor = None;
        }
        self.find.found_for = None;
        self.refind(false);
        n
    }

    pub(super) fn find_key(&mut self, k: &KeyEvent) {
        let alt = |c: char| k.mods.alt && !k.mods.ctrl && matches!(k.key, Key::Char(x) if x.eq_ignore_ascii_case(&c));
        match k.key {
            Key::Esc => self.close_find(),
            _ if alt('c') => self.find.case = !self.find.case,
            _ if alt('w') => self.find.word = !self.find.word,
            _ if alt('r') => self.find.regex = !self.find.regex,
            Key::Enter if k.mods.ctrl && k.mods.alt => {
                let n = self.replace_all();
                self.say(format!("Replaced {n} occurrence{}", if n == 1 { "" } else { "s" }));
            }
            Key::Enter if self.find.in_replace => self.replace_one(),
            Key::Enter => self.find_step(!k.mods.shift),
            Key::Tab | Key::BackTab if self.find.replacing => self.find.in_replace = !self.find.in_replace,
            Key::Up => self.find_step(false),
            Key::Down => self.find_step(true),
            _ => {
                let field = if self.find.in_replace { &mut self.find.replace } else { &mut self.find.query };
                if field.key(k) && !self.find.in_replace {
                    self.refind(true);
                }
                return;
            }
        }
        self.refind(false);
    }

    /// Clicks on the box: its fields and toggles. True when it was hit.
    pub(super) fn find_mouse(&mut self, m: &MouseEvent) -> bool {
        if !self.find.open {
            return false;
        }
        let Some(r) = self.find_rect() else { return false };
        if !r.contains(m.pos) {
            return false;
        }
        if !matches!(m.kind, MouseKind::Down(Button::Left)) {
            return true;
        }
        self.shell.focus = Focus::Find;
        let (rx, y) = (m.pos.x - r.x, m.pos.y);
        let tx = r.w - 22;
        if y == r.y + 1 {
            match rx - tx {
                0..=1 => self.find.case = !self.find.case,
                3..=4 => self.find.word = !self.find.word,
                6..=7 => self.find.regex = !self.find.regex,
                15 => self.find_step(false),
                17 => self.find_step(true),
                19 => self.close_find(),
                _ => self.find.in_replace = false,
            }
        } else if self.find.replacing && y == r.y + 2 {
            match rx - tx {
                0..=6 => self.replace_one(),
                8..=12 => {
                    self.replace_all();
                }
                _ => self.find.in_replace = true,
            }
        }
        self.refind(false);
        true
    }

    pub(super) fn draw_find(&mut self, c: &mut Canvas, theme: &Theme) {
        if !self.find.open {
            return;
        }
        self.refind(false);
        let Some(r) = self.find_rect() else { return };
        let s = &theme.scheme;
        let focused = self.shell.focus == Focus::Find && self.dialog.is_none() && !self.menubar.is_open();
        c.fill(r, " ", s.dialog);
        turbine_ui::frame::draw_frame(c, r, theme.style.menu_frame, s.dialog_frame);
        turbine_ui::frame::draw_title_in(c, r, if self.find.replacing { "Replace" } else { "Find" }, s.dialog_frame, 2);
        if theme.style.shadows {
            c.shadow(r, s.shadow);
        }
        let tx = r.x + r.w - 22;
        let field_w = tx - r.x - 2;
        let (count, n) = self.editor_index().map_or((None, 0), |i| (self.windows[i].ed.found_current, self.windows[i].ed.found.len()));
        let f = &self.find;
        f.query.draw(c, Rect::new(r.x + 1, r.y + 1, field_w, 1), theme, focused && !f.in_replace, "Find");
        // Toggles lit when on, then the count, ↑ ↓ and ×.
        let tog = |on: bool| if on { s.button_focused } else { s.dialog };
        let mut cc = c.sub(r.inset(1));
        cc.print(tx, r.y + 1, "Aa", tog(f.case));
        cc.print(tx + 3, r.y + 1, "ab", tog(f.word));
        cc.print(tx + 6, r.y + 1, ".*", tog(f.regex));
        let label = match (&f.error, n) {
            (Some(_), _) => "error".to_string(),
            (None, 0) if !f.query.text.is_empty() => "none".to_string(),
            (None, 0) => String::new(),
            (None, n) => format!("{}/{}", count.map_or(0, |k| k + 1), n),
        };
        cc.print(tx + 9, r.y + 1, &format!("{label:>5}"), s.dialog);
        cc.print(tx + 15, r.y + 1, "↑", s.dialog);
        cc.print(tx + 17, r.y + 1, "↓", s.dialog);
        cc.print(tx + 19, r.y + 1, "×", s.dialog);
        if f.replacing {
            f.replace.draw(c, Rect::new(r.x + 1, r.y + 2, field_w, 1), theme, focused && f.in_replace, "Replace");
            let mut cc = c.sub(r.inset(1));
            cc.print(tx, r.y + 2, "Replace", s.dialog);
            cc.print(tx + 8, r.y + 2, "All", s.dialog);
        }
        if let Some(e) = &f.error {
            let mut cc = c.sub(r.inset(1));
            cc.print(r.x + 1, r.bottom() - 1, &format!(" {e} "), s.dialog_frame.fg(vga::LIGHT_RED));
        }
    }

    pub(super) fn find_nodes(&self, root: Node) -> Node {
        let Some(r) = self.find_rect().filter(|_| self.find.open) else { return root };
        let tx = r.x + r.w - 22;
        let field_w = tx - r.x - 2;
        let mut n = Node::new("find", "dialog", if self.find.replacing { "Replace" } else { "Find" }, r).focused(self.shell.focus == Focus::Find);
        n = n.child(Node::new("find.query", "input", "Find", Rect::new(r.x + 1, r.y + 1, field_w, 1)).value(self.find.query.text.clone()).focused(!self.find.in_replace));
        n = n.child(Node::new("find.case", "checkbox", "Match Case", Rect::new(tx, r.y + 1, 2, 1)).value(if self.find.case { "checked" } else { "unchecked" }));
        n = n.child(Node::new("find.word", "checkbox", "Match Whole Word", Rect::new(tx + 3, r.y + 1, 2, 1)).value(if self.find.word { "checked" } else { "unchecked" }));
        n = n.child(Node::new("find.regex", "checkbox", "Use Regular Expression", Rect::new(tx + 6, r.y + 1, 2, 1)).value(if self.find.regex { "checked" } else { "unchecked" }));
        n = n.child(Node::new("find.prev", "button", "Previous Match", Rect::new(tx + 15, r.y + 1, 1, 1)));
        n = n.child(Node::new("find.next", "button", "Next Match", Rect::new(tx + 17, r.y + 1, 1, 1)));
        n = n.child(Node::new("find.close", "button", "Close", Rect::new(tx + 19, r.y + 1, 1, 1)));
        if self.find.replacing {
            n = n.child(Node::new("find.replace", "input", "Replace", Rect::new(r.x + 1, r.y + 2, field_w, 1)).value(self.find.replace.text.clone()).focused(self.find.in_replace));
            n = n.child(Node::new("find.replace_one", "button", "Replace", Rect::new(tx, r.y + 2, 7, 1)));
            n = n.child(Node::new("find.replace_all", "button", "Replace All", Rect::new(tx + 8, r.y + 2, 3, 1)));
        }
        root.child(n)
    }
}

// ---- Find in Files: its toggles and Replace All --------------------------------------

impl Workbench {
    /// A Search view button: a toggle (searching again), or Replace All.
    pub(super) fn search_button(&mut self, id: &str) {
        let root = self.shell.explorer.root.clone();
        let s = &mut self.shell.search;
        match id {
            "search.case" => s.case = !s.case,
            "search.word" => s.word = !s.word,
            "search.regex" => s.regex = !s.regex,
            "search.replace_all" => return self.search_replace_ask(),
            _ => return,
        }
        if !s.query.text.trim().is_empty() {
            s.run(&root);
        }
    }

    /// Replace All, asked first: how many, in how many files.
    pub(super) fn search_replace_ask(&mut self) {
        let s = &self.shell.search;
        let re = match s.pattern() {
            Ok(re) => re,
            Err(e) => return self.say(e),
        };
        let files = s.files();
        if files.is_empty() {
            return self.say("Search first: nothing to replace");
        }
        // (Counted off the UI thread: a file not open is read from disk;
        // an open one's text, unsaved changes and all, goes along.)
        let open: Vec<(PathBuf, String)> = files.iter().filter_map(|p| self.windows.iter().find(|w| w.ed.doc.path.as_deref() == Some(p.as_path())).map(|w| (p.clone(), w.ed.doc.rope.to_string()))).collect();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let count = |t: &str| re.find_iter(t).filter(|m| !m.is_empty()).count();
            let n: usize = files
                .iter()
                .map(|p| match open.iter().find(|(q, _)| q == p) {
                    Some((_, t)) => count(t),
                    None => turbine_host::fs::read_to_string(p).map(|t| count(&t)).unwrap_or(0),
                })
                .sum();
            let _ = tx.send(ReplaceStep::Counted(n, files.len()));
        });
        self.replace_job = Some(rx);
        self.say("Counting the matches…");
    }

    /// Replace every match in the results' files: an open file in its
    /// editor (undoable, to save), the rest on disk off the UI thread; then
    /// search again.
    pub(super) fn search_replace_all(&mut self) {
        let Ok(re) = self.shell.search.pattern() else { return };
        let (mut total, mut changed) = (0, 0);
        let mut closed: Vec<PathBuf> = Vec::new();
        for p in self.shell.search.files() {
            let Some(i) = self.windows.iter().position(|w| w.ed.doc.path.as_deref() == Some(p.as_path())) else {
                closed.push(p);
                continue;
            };
            let text = self.windows[i].ed.doc.rope.to_string();
            let (new, n) = self.shell.search.replaced(&re, &text);
            if n == 0 || new == text {
                continue;
            }
            let ed = &mut self.windows[i].ed;
            let c = ed.cursor;
            ed.doc.replace_all_minimal(&new, c);
            ed.cursor = c.min(ed.doc.rope.len_chars());
            ed.anchor = None;
            total += n;
            changed += 1;
        }
        let (with, regex) = (self.shell.search.replace.text.clone(), self.shell.search.regex);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut t, mut c, mut errors) = (total, changed, Vec::new());
            for p in closed {
                let Ok(text) = turbine_host::fs::read_to_string(&p) else { continue };
                let n = re.find_iter(&text).filter(|m| !m.is_empty()).count();
                if n == 0 {
                    continue;
                }
                let new = if regex { re.replace_all(&text, with.as_str()).into_owned() } else { re.replace_all(&text, regex::NoExpand(with.as_str())).into_owned() };
                match turbine_host::fs::write(&p, new) {
                    Ok(()) => {
                        t += n;
                        c += 1;
                    }
                    Err(e) => errors.push(format!("{}: {e}", p.display())),
                }
            }
            let _ = tx.send(ReplaceStep::Done(t, c, errors));
        });
        self.replace_job = Some(rx);
    }

    /// Each tick: Replace All's count (then the question) or its end.
    pub(super) fn replace_tick(&mut self) {
        let Some(rx) = &self.replace_job else { return };
        let Ok(step) = rx.try_recv() else { return };
        self.replace_job = None;
        match step {
            ReplaceStep::Counted(n, files) => {
                let with = self.shell.search.replace.text.clone();
                let d = Dialog::new("replace_all", "Replace All")
                    .body(ui::label(&format!("Replace {n} occurrence{} across {files} file{} with \"{with}\"?", if n == 1 { "" } else { "s" }, if files == 1 { "" } else { "s" })))
                    .buttons(vec![ui::button("yes", "~R~eplace", true), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
            }
            ReplaceStep::Done(total, changed, errors) => {
                let mut msg = format!("Replaced {total} in {changed} file{}", if changed == 1 { "" } else { "s" });
                if let Some(e) = errors.first() {
                    msg.push_str(&format!(" (couldn't write {e}{})", if errors.len() > 1 { format!(" and {} more", errors.len() - 1) } else { String::new() }));
                }
                self.say(msg);
                let root = self.shell.explorer.root.clone();
                self.shell.search.run(&root);
            }
        }
    }
}

/// Replace All's background work: the matches counted (how many, in how
/// many files), or done (how many, files changed, write errors).
pub(super) enum ReplaceStep {
    Counted(usize, usize),
    Done(usize, usize, Vec<String>),
}
