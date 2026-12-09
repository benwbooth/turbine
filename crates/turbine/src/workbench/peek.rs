//! Peek (VS Code's): a box under the cursor's line with what was found —
//! definitions, references, implementations — listed at its right and the
//! chosen one's file shown at its left, without leaving the file. Enter
//! (or a double click) goes there; Esc closes it.
//!
//! The call hierarchy uses the same box: the function's callers (or the
//! calls it makes) as a tree, each opened (▸) for its own callers, asked
//! of the language server as they're opened.
//!
//! Files are read and coloured off the UI thread.

use super::*;
use turbine_services::lsp::{CallItem, Location};
use turbine_syntax::LineSpans;

pub(super) enum PeekKind {
    Places,
    /// The call hierarchy: its server, which way, and the item it's of.
    Calls { key: LspKey, incoming: bool, root: CallItem },
}

pub(super) struct PeekItem {
    pub label: String,
    /// The file and line, dimmed after the label.
    pub detail: String,
    pub path: PathBuf,
    pub line: usize,
    /// UTF-16 column (as the server gave it).
    pub col: u32,
    pub depth: usize,
    /// In the call hierarchy: the item (to ask for its calls), whether its
    /// calls show and whether they've been asked for.
    pub call: Option<CallItem>,
    pub open: bool,
    pub loaded: bool,
}

/// A file read for the preview: its text as a document, its colours.
type Read = (PathBuf, Document, Vec<LineSpans>);

pub(super) struct Peek {
    pub win: u32,
    pub line: usize,
    pub title: String,
    pub kind: PeekKind,
    pub items: Vec<PeekItem>,
    pub sel: usize,
    list_top: usize,
    pub preview: EditorView,
    /// The file and line the preview shows (or is being read for).
    shown: Option<(PathBuf, usize)>,
    reading: Option<Receiver<Option<Read>>>,
    pub rect: Rect,
    list_rect: Rect,
    preview_rect: Rect,
    title_rect: Rect,
    /// Calls asked for: (server, id) -> the item they're of.
    pub asking: HashMap<(LspKey, i64), usize>,
    last_click: Option<(i32, Instant)>,
}

impl Peek {
    fn new(win: u32, line: usize, title: String, kind: PeekKind, items: Vec<PeekItem>) -> Peek {
        let mut preview = EditorView::new(Document::new());
        preview.line_numbers = true;
        Peek {
            win,
            line,
            title,
            kind,
            items,
            sel: 0,
            list_top: 0,
            preview,
            shown: None,
            reading: None,
            rect: Rect::default(),
            list_rect: Rect::default(),
            preview_rect: Rect::default(),
            title_rect: Rect::default(),
            asking: HashMap::new(),
            last_click: None,
        }
    }

    /// The list's rows: the items whose parents are open.
    fn visible(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let mut hide_below: Option<usize> = None;
        for (i, it) in self.items.iter().enumerate() {
            if let Some(d) = hide_below {
                if it.depth > d {
                    continue;
                }
                hide_below = None;
            }
            out.push(i);
            if it.call.is_some() && !it.open {
                hide_below = Some(it.depth);
            }
        }
        out
    }
}

/// "file.rs:12", the folder too when it's not the project's top.
fn place_label(path: &Path, line: usize, root: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    format!("{}:{}", rel.display(), line + 1)
}

impl Workbench {
    /// Open a peek under the cursor's line with these items.
    fn open_peek(&mut self, title: String, kind: PeekKind, items: Vec<PeekItem>) {
        let Some(i) = self.editor_index() else { return };
        let w = &mut self.windows[i];
        let line = w.ed.cursor_line_col().0;
        // (Room under the line for the box: scrolled up if it's low.)
        let area = w.ed.area();
        let h = peek_height(area.h);
        let row = w.ed.screen_place(line, 0).0;
        if row + 1 + h > area.h {
            let up = (row + 1 + h - area.h).max(0) as isize;
            w.ed.scroll_y = w.ed.step_visible(w.ed.scroll_y, up);
        }
        self.peek = Some(Peek::new(w.win.id, line, title, kind, items));
        self.peek_show();
    }

    /// Places found (definitions, references...) in a peek.
    pub(super) fn peek_places(&mut self, title: String, locations: Vec<Location>) {
        if locations.is_empty() {
            self.say("Nothing found");
            return;
        }
        let root = self.shell.explorer.root.clone();
        let mut locations = locations;
        locations.sort_by(|a, b| (&a.path, a.start.line, a.start.character).cmp(&(&b.path, b.start.line, b.start.character)));
        locations.dedup_by(|a, b| a.path == b.path && a.start.line == b.start.line);
        let items = locations
            .into_iter()
            .map(|l| {
                let line = l.start.line as usize;
                // (The line's text as the label, read below once shown;
                // the file's name until then.)
                PeekItem { label: String::new(), detail: place_label(&l.path, line, &root), path: l.path, line, col: l.start.character, depth: 0, call: None, open: false, loaded: true }
            })
            .collect();
        self.open_peek(title, PeekKind::Places, items);
        self.peek_label_places();
    }

    /// The places' labels: each line's text (open files' from their
    /// windows; the rest read off the UI thread).
    fn peek_label_places(&mut self) {
        let Some(p) = &mut self.peek else { return };
        let mut missing: Vec<(usize, PathBuf, usize)> = Vec::new();
        for (k, it) in p.items.iter_mut().enumerate() {
            let open = self.windows.iter().find(|w| w.ed.doc.path.as_ref().is_some_and(|q| Workbench::canon(q) == Workbench::canon(&it.path)));
            match open {
                Some(w) if it.line < w.ed.doc.len_lines() => it.label = w.ed.doc.line(it.line).trim().to_string(),
                _ => missing.push((k, it.path.clone(), it.line)),
            }
        }
        if missing.is_empty() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut cache: HashMap<PathBuf, Vec<String>> = HashMap::new();
            let out: Vec<(usize, String)> = missing
                .into_iter()
                .map(|(k, path, line)| {
                    let lines = cache.entry(path.clone()).or_insert_with(|| turbine_host::fs::read_to_string(&path).map(|t| t.lines().map(str::to_string).collect()).unwrap_or_default());
                    (k, lines.get(line).map(|l| l.trim().chars().take(200).collect()).unwrap_or_default())
                })
                .collect();
            let _ = tx.send(out);
        });
        self.peek_labels = Some(rx);
    }

    /// Show the chosen item's file in the preview (read in the background
    /// unless it's open).
    fn peek_show(&mut self) {
        let Some(p) = &mut self.peek else { return };
        let Some(it) = p.items.get(p.sel) else { return };
        let want = (it.path.clone(), it.line);
        if p.shown.as_ref() == Some(&want) {
            return;
        }
        let col = it.col;
        let same_file = p.shown.as_ref().is_some_and(|(f, _)| *f == want.0) && p.reading.is_none();
        p.shown = Some(want.clone());
        if same_file {
            place_preview(&mut p.preview, want.1, col);
            return;
        }
        let open = self.windows.iter().find(|w| w.term.is_none() && w.ed.doc.path.as_ref().is_some_and(|q| Workbench::canon(q) == Workbench::canon(&want.0)));
        if let Some(w) = open {
            let doc = Document::from_str(&w.ed.doc.rope.to_string());
            let hl = w.ed.highlights.clone();
            let p = self.peek.as_mut().unwrap();
            p.reading = None;
            set_preview(&mut p.preview, doc, hl, want.1, col);
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let path = want.0.clone();
        std::thread::spawn(move || {
            let r = turbine_host::fs::read_to_string(&path).ok().filter(|t| t.len() < 8 << 20).map(|text| {
                let first = text.lines().next().unwrap_or("");
                let lang = turbine_syntax::detect(Some(&path), first).or_else(|| turbine_syntax::detect_content(Some(&path), &text));
                let hl = lang.and_then(|l| turbine_syntax::highlight(&l, &text, Duration::from_millis(400))).unwrap_or_default();
                (path, Document::from_str(&text), hl)
            });
            let _ = tx.send(r);
        });
        let p = self.peek.as_mut().unwrap();
        p.reading = Some(rx);
    }

    /// Each tick: a file read for the preview, labels read, taken.
    pub(super) fn peek_tick(&mut self) {
        if let Some(Ok(labels)) = self.peek_labels.as_ref().map(|rx| rx.try_recv()) {
            self.peek_labels = None;
            if let Some(p) = &mut self.peek {
                for (k, l) in labels {
                    if let Some(it) = p.items.get_mut(k) {
                        it.label = l;
                    }
                }
            }
        }
        let Some(p) = &mut self.peek else { return };
        // (Its editor gone: so is it.)
        if !self.windows.iter().any(|w| w.win.id == p.win) {
            self.peek = None;
            return;
        }
        let Some(Ok(r)) = p.reading.as_ref().map(|rx| rx.try_recv()) else { return };
        p.reading = None;
        let Some((path, doc, hl)) = r else {
            p.preview = EditorView::new(Document::from_str("(couldn't read the file)"));
            return;
        };
        // (Still the one wanted?)
        let Some((want, line)) = p.shown.clone() else { return };
        if want != path {
            return;
        }
        let col = p.items.get(p.sel).map_or(0, |it| it.col);
        set_preview(&mut p.preview, doc, hl, line, col);
    }

    pub(super) fn peek_busy(&self) -> bool {
        self.peek.as_ref().is_some_and(|p| p.reading.is_some() || !p.asking.is_empty()) || self.peek_labels.is_some() || self.calls_req.is_some()
    }

    /// Go to the chosen item, closing the peek.
    fn peek_open_selected(&mut self, line: Option<(usize, u32)>) {
        let Some(p) = self.peek.take() else { return };
        let Some(it) = p.items.get(p.sel) else { return };
        let (l, col) = line.unwrap_or((it.line, it.col));
        let path = it.path.clone();
        self.nav_push();
        self.goto_file(&path, Some(l), col as usize);
    }

    fn peek_select(&mut self, sel: usize) {
        let Some(p) = &mut self.peek else { return };
        if sel < p.items.len() {
            p.sel = sel;
        }
        self.peek_show();
    }

    /// Move the choice by `by` rows of the list.
    fn peek_move(&mut self, by: isize) {
        let Some(p) = &self.peek else { return };
        let vis = p.visible();
        let at = vis.iter().position(|&i| i == p.sel).unwrap_or(0) as isize;
        let to = (at + by).clamp(0, vis.len() as isize - 1).max(0) as usize;
        if let Some(&i) = vis.get(to) {
            self.peek_select(i);
        }
    }

    pub(super) fn peek_key(&mut self, k: &KeyEvent) -> bool {
        if self.peek.is_none() {
            return false;
        }
        let rows = self.peek.as_ref().map_or(10, |p| p.list_rect.h.max(2) as isize - 1);
        if k.is(Key::Esc, Mods::NONE) {
            self.peek = None;
        } else if k.is(Key::Up, Mods::NONE) {
            self.peek_move(-1);
        } else if k.is(Key::Down, Mods::NONE) {
            self.peek_move(1);
        } else if k.is(Key::PageUp, Mods::NONE) {
            self.peek_move(-rows);
        } else if k.is(Key::PageDown, Mods::NONE) {
            self.peek_move(rows);
        } else if k.is(Key::Home, Mods::NONE) {
            self.peek_move(-100_000);
        } else if k.is(Key::End, Mods::NONE) {
            self.peek_move(100_000);
        } else if k.is(Key::Enter, Mods::NONE) {
            self.peek_open_selected(None);
        } else if k.is(Key::Right, Mods::NONE) {
            self.peek_expand(true);
        } else if k.is(Key::Left, Mods::NONE) {
            self.peek_expand(false);
        } else {
            return false;
        }
        true
    }

    pub(super) fn peek_mouse(&mut self, m: &MouseEvent) -> bool {
        let Some(p) = &mut self.peek else { return false };
        if !p.rect.contains(m.pos) {
            return false;
        }
        let double = |p: &mut Peek, y: i32| {
            let d = p.last_click.is_some_and(|(py, t)| py == y && t.elapsed() < Duration::from_millis(400));
            p.last_click = Some((y, Instant::now()));
            d
        };
        match m.kind {
            MouseKind::Down(Button::Left) if p.title_rect.contains(m.pos) => {
                // (The title's ⇄: the calls the other way.)
                self.calls_flip();
            }
            MouseKind::Down(Button::Left) if p.list_rect.contains(m.pos) => {
                let vis = p.visible();
                let row = (m.pos.y - p.list_rect.y) as usize + p.list_top;
                let Some(&i) = vis.get(row) else { return true };
                let dbl = double(p, m.pos.y);
                let arrow = p.items[i].call.is_some() && m.pos.x < p.list_rect.x + 1 + 2 * p.items[i].depth as i32 + 2;
                if arrow {
                    p.sel = i;
                    let open = p.items[i].open;
                    self.peek_expand(!open);
                } else if dbl {
                    p.sel = i;
                    self.peek_open_selected(None);
                } else {
                    self.peek_select(i);
                }
            }
            MouseKind::ScrollUp | MouseKind::ScrollDown if p.list_rect.contains(m.pos) => {
                let by = if m.kind == MouseKind::ScrollUp { -3 } else { 3 };
                let n = p.visible().len();
                p.list_top = (p.list_top as isize + by).clamp(0, n.saturating_sub(p.list_rect.h as usize) as isize) as usize;
            }
            _ if p.preview_rect.contains(m.pos) => {
                let down = matches!(m.kind, MouseKind::Down(Button::Left));
                let dbl = down && double(p, m.pos.y);
                p.preview.handle_mouse(m);
                // (Twice: there, in the file itself.)
                if dbl {
                    let (line, byte) = p.preview.doc.char_to_line_byte(p.preview.cursor);
                    let col = lsp::utf16_col(&p.preview.doc.line(line), byte);
                    self.peek_open_selected(Some((line, col)));
                }
            }
            _ => {}
        }
        true
    }

    /// Draw the peek under its line in its editor.
    pub(super) fn draw_peek(&mut self, c: &mut Canvas, theme: &Theme) {
        let Some(p) = &mut self.peek else { return };
        let Some(w) = self.windows.iter().find(|w| w.win.id == p.win) else { return };
        let area = w.ed.area();
        let inner = w.win.inner();
        let h = peek_height(area.h);
        let row = if w.ed.hidden(p.line) || p.line < w.ed.scroll_y { -1 } else { w.ed.screen_place(p.line, 0).0 };
        let y = (area.y + row + 1).clamp(area.y, (area.bottom() - h).max(area.y));
        let r = Rect::new(inner.x, y, inner.w, h.min(area.h));
        p.rect = r;
        let s = &theme.scheme;
        let frame = Style { fg: s.menu_hotkey.fg, ..s.editor };
        c.fill(r, " ", s.editor);
        turbine_ui::frame::draw_frame(c, r, theme.style.menu_frame, frame);
        // The title: what it is and how many; the calls' ⇄ to turn them.
        let n = p.items.iter().filter(|i| i.depth == 0 || p.call_kind()).count();
        let mut title = match &p.kind {
            PeekKind::Places => format!(" {} — {} ", p.title, if n == 1 { "1 place".to_string() } else { format!("{n} places") }),
            PeekKind::Calls { .. } => format!(" {}  ⇄ ", p.title),
        };
        if str_width(&title) as i32 > r.w - 6 {
            turbine_ui::cut::note(Rect::new(r.x + 2, r.y, (r.w - 6).max(1), 1), title.trim());
            title = title.chars().take((r.w - 7).max(0) as usize).collect::<String>() + "…";
        }
        let tx = r.x + 2;
        c.print(tx, r.y, &title, Style { attrs: turbine_ui::theme::Attrs { bold: true, ..frame.attrs }, ..frame });
        p.title_rect = if matches!(p.kind, PeekKind::Calls { .. }) { Rect::new(tx + str_width(&title) as i32 - 3, r.y, 3, 1) } else { Rect::default() };
        let body = r.inset(1);
        let lw = (body.w / 3).clamp(20.min(body.w), 56);
        let list = Rect::new(body.right() - lw, body.y, lw, body.h);
        let prev = Rect::new(body.x, body.y, (body.w - lw - 1).max(0), body.h);
        c.vline(list.x - 1, body.y, body.h, theme.style.menu_frame.v, frame);
        p.list_rect = list;
        p.preview_rect = prev;
        // The list (a tree for calls).
        let vis = p.visible();
        if let Some(at) = vis.iter().position(|&i| i == p.sel) {
            if at < p.list_top {
                p.list_top = at;
            } else if at >= p.list_top + list.h as usize {
                p.list_top = at + 1 - list.h as usize;
            }
        }
        let mut lc = c.sub(list);
        for (k, &i) in vis.iter().skip(p.list_top).take(list.h as usize).enumerate() {
            let it = &p.items[i];
            let yy = list.y + k as i32;
            let st = if i == p.sel { s.list_selected } else { s.list };
            lc.fill(Rect::new(list.x, yy, list.w, 1), " ", st);
            let mut x = list.x + 1 + 2 * it.depth as i32;
            if it.call.is_some() {
                x = lc.print(x, yy, if it.open { "▾ " } else { "▸ " }, st);
            }
            let label = if it.label.is_empty() { it.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { it.label.clone() };
            // (The place at the right; the label cut to leave it room.)
            let dw = str_width(&it.detail) as i32;
            let room = (list.right() - 1 - dw - 2 - x).max(4);
            let label = turbine_ui::cut::fit_end(&label, room, x, yy);
            lc.print(x, yy, &label, st);
            let dim = if i == p.sel { st } else { Style { fg: s.editor_ghost.fg, ..st } };
            lc.print((list.right() - 1 - dw).max(x + 2), yy, &it.detail, dim);
        }
        // The preview.
        if p.reading.is_some() && p.preview.doc.len_lines() <= 1 {
            c.print(prev.x + 1, prev.y, "Reading…", s.editor_ghost);
        } else {
            p.preview.draw(c, prev, theme, false, false);
        }
    }

    // ---- the call hierarchy -------------------------------------------------------------

    /// Show the calls into (or out of) the function at the cursor.
    pub(super) fn show_calls(&mut self, incoming: bool) {
        let Some((key, path, pos)) = self.lsp_here() else {
            self.no_server();
            return;
        };
        let Some(c) = self.lsp.get_mut(&key) else { return };
        let name = c.name().to_string();
        match c.prepare_call_hierarchy(&path, pos) {
            Some(id) => self.calls_req = Some((key, id, incoming)),
            None => self.say(format!("{name} has no call hierarchy")),
        }
    }

    /// The other way: callers ⇄ callees of the same function.
    fn calls_flip(&mut self) {
        let Some(p) = &mut self.peek else { return };
        let PeekKind::Calls { key, incoming, root } = &mut p.kind else { return };
        *incoming = !*incoming;
        let (key, incoming, root) = (key.clone(), *incoming, root.clone());
        p.title = calls_title(&root.name, incoming);
        p.items = vec![call_entry(&root, None, 0, &self.shell.explorer.root)];
        p.sel = 0;
        p.list_top = 0;
        p.asking.clear();
        p.shown = None;
        let _ = key;
        self.peek_expand(true);
        self.peek_show();
    }

    /// Open (ask for) or close the chosen item's calls.
    fn peek_expand(&mut self, open: bool) {
        let Some(p) = &mut self.peek else { return };
        let PeekKind::Calls { key, incoming, .. } = &p.kind else { return };
        let (key, incoming) = (key.clone(), *incoming);
        let i = p.sel;
        let Some(it) = p.items.get_mut(i) else { return };
        if it.call.is_none() {
            return;
        }
        if !open {
            // (Closed already: up to its parent.)
            if !it.open {
                let d = it.depth;
                if let Some(parent) = (0..i).rev().find(|&j| p.items[j].depth + 1 == d) {
                    self.peek_select(parent);
                }
                return;
            }
            it.open = false;
            return;
        }
        it.open = true;
        if it.loaded {
            return;
        }
        it.loaded = true;
        let raw = it.call.as_ref().unwrap().raw.clone();
        if let Some(c) = self.lsp.get_mut(&key) {
            let id = c.calls(&raw, incoming);
            p.asking.insert((key, id), i);
        }
    }

    /// The call hierarchy's answers. True when it was one.
    pub(super) fn peek_event(&mut self, key: &LspKey, e: &LspEvent) -> bool {
        match e {
            LspEvent::CallItems { id, items } => {
                let Some((k, rid, incoming)) = self.calls_req.clone() else { return true };
                if (&k, rid) != (key, *id) {
                    return true;
                }
                self.calls_req = None;
                let Some(root) = items.first().cloned() else {
                    self.say("No function here to show the calls of");
                    return true;
                };
                let items = vec![call_entry(&root, None, 0, &self.shell.explorer.root)];
                self.open_peek(calls_title(&root.name, incoming), PeekKind::Calls { key: key.clone(), incoming, root }, items);
                self.peek_expand(true);
            }
            LspEvent::Calls { id, calls } => {
                let root = self.shell.explorer.root.clone();
                let Some(p) = &mut self.peek else { return true };
                let Some(i) = p.asking.remove(&(key.clone(), *id)) else { return true };
                let PeekKind::Calls { incoming, .. } = &p.kind else { return true };
                let incoming = *incoming;
                let Some(parent) = p.items.get(i) else { return true };
                let (depth, parent_path) = (parent.depth + 1, parent.path.clone());
                // (Each call where it's made: in the caller, for callers;
                // in this function, for the calls it makes.)
                let kids: Vec<PeekItem> = calls
                    .iter()
                    .map(|(item, at)| {
                        let site = at.first().map(|p| (if incoming { item.path.clone() } else { parent_path.clone() }, p.line as usize, p.character));
                        call_entry(item, site, depth, &root)
                    })
                    .collect();
                if kids.is_empty() {
                    p.items[i].detail = format!("{} · no {}", p.items[i].detail, if incoming { "callers" } else { "calls" });
                }
                // (Asked-for indices below move down.)
                let n = kids.len();
                for v in p.asking.values_mut() {
                    if *v > i {
                        *v += n;
                    }
                }
                if p.sel > i {
                    p.sel += n;
                }
                p.items.splice(i + 1..i + 1, kids);
            }
            _ => return false,
        }
        true
    }
}

impl Peek {
    fn call_kind(&self) -> bool {
        matches!(self.kind, PeekKind::Calls { .. })
    }
}

fn calls_title(name: &str, incoming: bool) -> String {
    if incoming { format!("Callers of {name}") } else { format!("Calls from {name}") }
}

/// A call hierarchy row: the function, shown at `site` (where a call is)
/// or else where it's defined.
fn call_entry(item: &CallItem, site: Option<(PathBuf, usize, u32)>, depth: usize, root: &Path) -> PeekItem {
    let (path, line, col) = site.unwrap_or((item.path.clone(), item.at.line as usize, item.at.character));
    PeekItem { label: item.name.clone(), detail: place_label(&path, line, root), path, line, col, depth, call: Some(item.clone()), open: false, loaded: false }
}

/// The box's height in an editor `h` rows high.
fn peek_height(h: i32) -> i32 {
    (h * 3 / 5).clamp(6.min(h), 20)
}

/// The preview's text: the place selected (the word there) and in view.
fn set_preview(ed: &mut EditorView, doc: Document, hl: Vec<LineSpans>, line: usize, col: u32) {
    let mut v = EditorView::new(doc);
    v.line_numbers = true;
    v.highlights = hl;
    *ed = v;
    place_preview(ed, line, col);
}

fn place_preview(ed: &mut EditorView, line: usize, col: u32) {
    let line = line.min(ed.doc.len_lines().saturating_sub(1));
    let text = ed.doc.line(line);
    let byte = lsp::byte_of_utf16(&text, col);
    let start = ed.doc.line_byte_to_char(line, byte);
    let word = text[byte.min(text.len())..].chars().take_while(|c| c.is_alphanumeric() || *c == '_').count();
    ed.anchor = Some(start + word);
    ed.cursor = start;
    ed.scroll_y = line.saturating_sub(3);
    ed.scroll_x = 0;
}
