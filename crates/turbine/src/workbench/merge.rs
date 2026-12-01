//! Merge conflicts, as VS Code shows them.
//!
//! In the editor: a file's `<<<<<<<` … `=======` … `>>>>>>>` blocks
//! coloured (yours green, theirs blue), with "Accept Current | Accept
//! Incoming | Accept Both | Merge Editor" over each (the code lens line).
//!
//! The merge editor: the incoming and current versions side by side on
//! top, each conflict with a check box to take it; the file itself below,
//! as the result (edit it as you like). Next/previous conflict, and
//! Complete Merge saves the file and stages it.
//!
//! The files are scanned for conflicts off the UI thread.

use super::*;
use std::sync::mpsc::channel;
use turbine_syntax::LineSpans;

/// A conflict's lines in a text: its markers (the base's, diff3's, when
/// there) and the sides' labels.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Conflict {
    pub start: usize,
    pub base: Option<usize>,
    pub mid: usize,
    pub end: usize,
    pub current_label: String,
    pub incoming_label: String,
}

impl Conflict {
    fn current<'a>(&self, lines: &'a [String]) -> &'a [String] {
        &lines[self.start + 1..self.base.unwrap_or(self.mid)]
    }
    fn incoming<'a>(&self, lines: &'a [String]) -> &'a [String] {
        &lines[self.mid + 1..self.end]
    }
}

/// Every whole conflict in these lines.
pub(super) fn scan(lines: &[String]) -> Vec<Conflict> {
    let mut out = Vec::new();
    let mut open: Option<(usize, String, Option<usize>, Option<usize>)> = None;
    for (i, l) in lines.iter().enumerate() {
        let l = l.trim_end_matches(['\n', '\r']);
        if let Some(rest) = l.strip_prefix("<<<<<<<").filter(|r| r.is_empty() || r.starts_with(' ')) {
            open = Some((i, rest.trim().to_string(), None, None));
        } else if l.starts_with("|||||||") {
            if let Some(o) = &mut open {
                if o.2.is_none() && o.3.is_none() {
                    o.2 = Some(i);
                }
            }
        } else if l == "=======" {
            if let Some(o) = &mut open {
                if o.3.is_none() {
                    o.3 = Some(i);
                }
            }
        } else if let Some(rest) = l.strip_prefix(">>>>>>>").filter(|r| r.is_empty() || r.starts_with(' ')) {
            if let Some((start, label, base, Some(mid))) = open.take() {
                out.push(Conflict { start, base, mid, end: i, current_label: label, incoming_label: rest.trim().to_string() });
            }
        }
    }
    out
}

fn doc_lines(doc: &Document) -> Vec<String> {
    doc.rope.lines().map(|l| l.to_string()).collect()
}

/// The side of a conflict: its lines, joined (each with its newline).
fn joined(lines: &[String]) -> String {
    lines.iter().map(|l| if l.ends_with('\n') { l.clone() } else { format!("{l}\n") }).collect()
}

/// One piece of the file: the same in both, or a conflict.
#[derive(Clone, Debug)]
enum Seg {
    Same,
    Conflict {
        current: String,
        incoming: String,
        /// Taken: current, incoming.
        take: (bool, bool),
        /// What the result has in its place, once taken (and about where).
        done: Option<(String, usize)>,
        /// Its first line in the incoming and current panes.
        lines: (usize, usize),
    },
}

pub(super) struct MergeView {
    pub win: u32,
    path: PathBuf,
    segs: Vec<Seg>,
    labels: (String, String),
    pub incoming: EditorView,
    pub current: EditorView,
    colours: Option<Receiver<(Vec<LineSpans>, Vec<LineSpans>)>>,
    /// The conflict shown (index into the conflicts).
    pub at: usize,
    /// Places, as last drawn: the toolbar's buttons, the panes, each
    /// conflict's check boxes (pane rect, conflict, which side).
    buttons: Vec<(Rect, &'static str)>,
    panes: (Rect, Rect),
    boxes: Vec<(Rect, usize, bool)>,
    /// Complete Merge pressed with conflicts left: when (again, it's done).
    warned: Option<Instant>,
}

#[derive(Default)]
pub(super) struct Merges {
    /// Each editor's conflicts, for the version they're of.
    scanned: HashMap<u32, (u64, Vec<Conflict>)>,
    scanning: HashMap<u32, (u64, Receiver<Vec<Conflict>>)>,
    /// Editors whose lines were coloured for conflicts.
    painted: HashSet<u32>,
    pub view: Option<MergeView>,
    /// Staging a merged file: its name and git's answer.
    staging: Option<(String, Receiver<Result<(), String>>)>,
}

impl Merges {
    pub fn busy(&self) -> bool {
        !self.scanning.is_empty() || self.staging.is_some() || self.view.as_ref().is_some_and(|v| v.colours.is_some())
    }
}

const TITLES: [&str; 4] = ["Accept Current", "Accept Incoming", "Accept Both", "Merge Editor"];

impl Workbench {
    /// Each tick: editors changed since they were scanned, scanned (in the
    /// background); the answers coloured in.
    pub(super) fn merge_tick(&mut self) {
        let mut done = Vec::new();
        for (id, (v, rx)) in &self.merge.scanning {
            if let Ok(c) = rx.try_recv() {
                done.push((*id, *v, c));
            }
        }
        for (id, v, c) in done {
            self.merge.scanning.remove(&id);
            self.merge.scanned.insert(id, (v, c));
            self.paint_conflicts(id);
        }
        let ids: HashSet<u32> = self.windows.iter().map(|w| w.win.id).collect();
        self.merge.scanned.retain(|id, _| ids.contains(id));
        self.merge.painted.retain(|id| ids.contains(id));
        for w in self.windows.iter().filter(|w| w.term.is_none() && w.special.is_none() && w.dock.is_none()) {
            let (id, v) = (w.win.id, w.ed.doc.version);
            if self.merge.scanned.get(&id).is_some_and(|s| s.0 == v) || self.merge.scanning.contains_key(&id) {
                continue;
            }
            if w.ed.doc.rope.len_bytes() as u64 > BIG_FILE {
                self.merge.scanned.insert(id, (v, Vec::new()));
                continue;
            }
            let rope = w.ed.doc.rope.clone();
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let lines: Vec<String> = rope.lines().map(|l| l.to_string()).collect();
                let _ = tx.send(scan(&lines));
            });
            self.merge.scanning.insert(id, (v, rx));
        }
        if let Some(Ok(r)) = self.merge.staging.as_ref().map(|s| s.1.try_recv()) {
            let (name, _) = self.merge.staging.take().unwrap();
            match r {
                Ok(()) => self.say(format!("Merged {name} and staged it")),
                Err(e) => self.say(format!("Saved {name}; git add failed: {e}")),
            }
        }
        if let Some(Ok((a, b))) = self.merge.view.as_ref().and_then(|m| m.colours.as_ref()).map(|rx| rx.try_recv()) {
            let m = self.merge.view.as_mut().unwrap();
            m.colours = None;
            m.incoming.highlights = a;
            m.current.highlights = b;
        }
    }

    /// An editor's conflicts: their lines coloured, their lenses shown.
    fn paint_conflicts(&mut self, id: u32) {
        let conflicts = self.merge.scanned.get(&id).map(|s| s.1.clone()).unwrap_or_default();
        let Some(w) = self.windows.iter_mut().find(|w| w.win.id == id) else { return };
        if conflicts.is_empty() {
            if self.merge.painted.remove(&id) {
                w.ed.line_bg.clear();
            }
        } else {
            let mut bg = vec![0u8; w.ed.doc.len_lines()];
            for c in &conflicts {
                for (l, b) in bg.iter_mut().enumerate().take(c.end + 1).skip(c.start) {
                    *b = if l < c.base.unwrap_or(c.mid) { 1 } else if l < c.mid { 0 } else { 3 };
                }
            }
            w.ed.line_bg = bg;
            self.merge.painted.insert(id);
        }
        self.show_lenses(id);
    }

    /// The conflicts' lenses on their first lines (before the server's).
    pub(super) fn conflict_titles(&self, win: u32) -> BTreeMap<usize, Vec<String>> {
        let mut m = BTreeMap::new();
        if let Some((_, cs)) = self.merge.scanned.get(&win) {
            for c in cs {
                m.insert(c.start, TITLES.iter().map(|t| t.to_string()).collect());
            }
        }
        m
    }

    /// A lens clicked on a conflict's line: how many of the line's lenses
    /// are the conflict's (the rest are the server's); its action done.
    pub(super) fn conflict_lens(&mut self, i: usize, line: usize, k: usize) -> usize {
        let id = self.windows[i].win.id;
        let Some(c) = self.merge.scanned.get(&id).and_then(|s| s.1.iter().find(|c| c.start == line)).cloned() else { return 0 };
        match k {
            0..=2 => self.resolve_inline(i, &c, k),
            3 => self.open_merge_editor(),
            _ => {}
        }
        TITLES.len()
    }

    /// Take a conflict's current side (0), incoming (1) or both (2), in
    /// one step (one undo).
    fn resolve_inline(&mut self, i: usize, c: &Conflict, k: usize) {
        let w = &mut self.windows[i];
        let lines = doc_lines(&w.ed.doc);
        if c.end >= lines.len() || scan(&lines).iter().all(|x| x != c) {
            return;
        }
        let text = match k {
            0 => joined(c.current(&lines)),
            1 => joined(c.incoming(&lines)),
            _ => joined(c.current(&lines)) + &joined(c.incoming(&lines)),
        };
        let a = w.ed.doc.rope.line_to_char(c.start);
        let b = if c.end + 1 < w.ed.doc.len_lines() { w.ed.doc.rope.line_to_char(c.end + 1) } else { w.ed.doc.rope.len_chars() };
        let cur = w.ed.cursor;
        w.ed.doc.replace(a, b, &text, cur);
        w.ed.cursor = a;
        w.ed.anchor = None;
        // (Scanned again at once: its marks gone now.)
        let id = w.win.id;
        let v = w.ed.doc.version;
        let conflicts = scan(&doc_lines(&w.ed.doc));
        self.merge.scanned.insert(id, (v, conflicts));
        self.paint_conflicts(id);
    }

    // ---- the merge editor -----------------------------------------------------------

    pub(super) fn open_merge_editor(&mut self) {
        let Some(i) = self.editor_index() else { return };
        let w = &self.windows[i];
        let lines = doc_lines(&w.ed.doc);
        let conflicts = scan(&lines);
        if conflicts.is_empty() {
            self.say("No merge conflicts in this file");
            return;
        }
        let Some(path) = w.ed.doc.path.clone() else { return };
        // The pieces, and the two sides' texts.
        let mut segs = Vec::new();
        let (mut inc, mut cur) = (String::new(), String::new());
        let mut next = 0;
        for c in &conflicts {
            if c.start > next {
                let same = joined(&lines[next..c.start]);
                inc.push_str(&same);
                cur.push_str(&same);
                segs.push(Seg::Same);
            }
            let (ct, it) = (joined(c.current(&lines)), joined(c.incoming(&lines)));
            let at = (inc.matches('\n').count(), cur.matches('\n').count());
            inc.push_str(&it);
            cur.push_str(&ct);
            segs.push(Seg::Conflict { current: ct, incoming: it, take: (false, false), done: None, lines: at });
            next = c.end + 1;
        }
        if next < lines.len() {
            let same = joined(&lines[next..]);
            inc.push_str(&same);
            cur.push_str(&same);
            segs.push(Seg::Same);
        }
        let labels = (conflicts[0].incoming_label.clone(), conflicts[0].current_label.clone());
        let pane = |text: &str, bg: u8| {
            let mut ed = EditorView::new(Document::from_str(text));
            ed.line_numbers = true;
            ed.line_bg = vec![0; ed.doc.len_lines()];
            for s in &segs {
                if let Seg::Conflict { current, incoming, lines, .. } = s {
                    let (first, n) = if bg == 3 { (lines.0, incoming.matches('\n').count()) } else { (lines.1, current.matches('\n').count()) };
                    for l in first..first + n.max(1) {
                        if let Some(b) = ed.line_bg.get_mut(l) {
                            *b = bg;
                        }
                    }
                }
            }
            ed
        };
        let incoming = pane(&inc, 3);
        let current = pane(&cur, 1);
        // (Coloured in the background.)
        let lang = w.lang.clone();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let hl = |t: &str| lang.as_deref().and_then(|l| turbine_syntax::highlight(l, t, Duration::from_millis(400))).unwrap_or_default();
            let _ = tx.send((hl(&inc), hl(&cur)));
        });
        let id = w.win.id;
        self.merge.view = Some(MergeView { win: id, path, segs, labels, incoming, current, colours: Some(rx), at: 0, buttons: Vec::new(), panes: (Rect::default(), Rect::default()), boxes: Vec::new(), warned: None });
        self.shell.focus = Focus::Editors;
        self.layout_dock();
        self.merge_goto(0);
    }

    /// The merge editor's commands. True: it was one.
    pub(super) fn merge_command(&mut self, cmd: &str) -> bool {
        match cmd {
            "merge.open" => self.open_merge_editor(),
            "merge.next" | "merge.prev" => {
                let Some(m) = &self.merge.view else { return true };
                let n = m.segs.iter().filter(|s| matches!(s, Seg::Conflict { .. })).count();
                let at = if cmd == "merge.next" { (m.at + 1) % n.max(1) } else { (m.at + n.max(1) - 1) % n.max(1) };
                self.merge_goto(at);
            }
            "merge.accept_all_current" | "merge.accept_all_incoming" => {
                let Some(m) = &self.merge.view else { return true };
                let n = m.segs.iter().filter(|s| matches!(s, Seg::Conflict { .. })).count();
                let current = cmd.ends_with("current");
                for k in 0..n {
                    self.merge_take(k, (current, !current));
                }
            }
            "merge.complete" => self.merge_complete(),
            "merge.close" => {
                self.merge.view = None;
                self.layout_dock();
            }
            _ => return false,
        }
        true
    }

    /// The `k`th conflict: in view in all three, the cursor at it.
    fn merge_goto(&mut self, k: usize) {
        let Some(m) = &mut self.merge.view else { return };
        let Some(Seg::Conflict { lines, .. }) = m.segs.iter().filter(|s| matches!(s, Seg::Conflict { .. })).nth(k).cloned() else { return };
        m.at = k;
        m.incoming.scroll_y = lines.0.saturating_sub(3);
        m.current.scroll_y = lines.1.saturating_sub(3);
        let (win, found) = (m.win, self.merge_place(k));
        if let (Some(w), Some((a, _))) = (self.windows.iter_mut().find(|w| w.win.id == win), found) {
            w.ed.cursor = a;
            w.ed.anchor = None;
            let line = w.ed.doc.rope.char_to_line(a);
            w.ed.scroll_y = line.saturating_sub(3);
        }
    }

    /// Where the `k`th conflict is in the result now: its markers while
    /// it's open, else the text put in its place (nearest where it went).
    fn merge_place(&self, k: usize) -> Option<(usize, usize)> {
        let m = self.merge.view.as_ref()?;
        let w = self.windows.iter().find(|w| w.win.id == m.win)?;
        let Seg::Conflict { current, incoming, done, .. } = m.segs.iter().filter(|s| matches!(s, Seg::Conflict { .. })).nth(k)? else { return None };
        let doc = &w.ed.doc;
        match done {
            None => {
                let lines = doc_lines(doc);
                let c = scan(&lines).into_iter().find(|c| joined(c.current(&lines)) == *current && joined(c.incoming(&lines)) == *incoming)?;
                let a = doc.rope.line_to_char(c.start);
                let b = if c.end + 1 < doc.len_lines() { doc.rope.line_to_char(c.end + 1) } else { doc.rope.len_chars() };
                Some((a, b))
            }
            Some((text, near)) => {
                let all = doc.rope.to_string();
                let n = text.chars().count();
                let mut best: Option<usize> = None;
                for (byte, _) in all.match_indices(text.as_str()) {
                    let ch = all[..byte].chars().count();
                    if best.is_none_or(|b| ch.abs_diff(*near) < b.abs_diff(*near)) {
                        best = Some(ch);
                    }
                }
                // (Nothing put there: the place itself.)
                if text.is_empty() {
                    return Some((*near, *near));
                }
                best.map(|a| (a, a + n))
            }
        }
    }

    /// Take (current, incoming) of the `k`th conflict into the result.
    fn merge_take(&mut self, k: usize, take: (bool, bool)) {
        let Some((a, b)) = self.merge_place(k) else {
            self.say("That conflict was changed by hand in the result");
            return;
        };
        let Some(m) = &mut self.merge.view else { return };
        let Some(Seg::Conflict { current, incoming, take: t, done, .. }) = m.segs.iter_mut().filter(|s| matches!(s, Seg::Conflict { .. })).nth(k) else { return };
        let text = match take {
            (true, true) => format!("{current}{incoming}"),
            (true, false) => current.clone(),
            (false, true) => incoming.clone(),
            // (Neither: the conflict back as it was.)
            (false, false) => format!("<<<<<<< {}\n{current}=======\n{incoming}>>>>>>> {}\n", m.labels.1, m.labels.0),
        };
        *t = take;
        *done = if take == (false, false) { None } else { Some((text.clone(), a)) };
        let win = m.win;
        if let Some(w) = self.windows.iter_mut().find(|w| w.win.id == win) {
            let cur = w.ed.cursor;
            w.ed.doc.replace(a, b, &text, cur);
            w.ed.cursor = a;
        }
    }

    /// How many conflicts the result still has markers for.
    fn merge_left(&self) -> usize {
        let Some(m) = &self.merge.view else { return 0 };
        self.windows.iter().find(|w| w.win.id == m.win).map_or(0, |w| scan(&doc_lines(&w.ed.doc)).len())
    }

    /// Complete Merge: saved and staged (with conflicts left: asked again).
    fn merge_complete(&mut self) {
        let left = self.merge_left();
        let Some(m) = &mut self.merge.view else { return };
        if left > 0 && m.warned.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            m.warned = Some(Instant::now());
            self.say(format!("{left} conflict{} left: Complete Merge again to keep them", if left == 1 { "" } else { "s" }));
            return;
        }
        let (win, path) = (m.win, m.path.clone());
        self.merge.view = None;
        self.save_window(win);
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
            // (After the save's written.)
            std::thread::sleep(Duration::from_millis(150));
            let r = turbine_host::command("git").arg("-C").arg(dir.to_string_lossy()).arg("add").arg("--").arg(path.to_string_lossy()).output();
            let _ = tx.send(match r {
                Ok(o) if o.status.success() => Ok(()),
                Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
                Err(e) => Err(e.to_string()),
            });
        });
        self.merge.staging = Some((name, rx));
        self.layout_dock();
    }

    /// The merge editor's places in the editors' area: the toolbar, the
    /// panes, the result (the file's window) below. None when it's not
    /// showing (its file not in front).
    pub(super) fn merge_rects(&self, editors: Rect) -> Option<(Rect, Rect, Rect, Rect)> {
        let m = self.merge.view.as_ref()?;
        if self.editor_index().map(|i| self.windows[i].win.id) != Some(m.win) || editors.h < 12 {
            return None;
        }
        let top_h = (editors.h * 45 / 100).max(6);
        let bar = Rect::new(editors.x, editors.y, editors.w, 1);
        let half = editors.w / 2;
        let left = Rect::new(editors.x, editors.y + 1, half + 1, top_h - 1);
        let right = Rect::new(editors.x + half, editors.y + 1, editors.w - half, top_h - 1);
        let result = Rect::new(editors.x, editors.y + top_h, editors.w, editors.h - top_h);
        Some((bar, left, right, result))
    }

    /// The result window's place while merging (layout).
    pub(super) fn merge_layout(&mut self, editors: Rect) {
        let Some((_, _, _, result)) = self.merge_rects(editors) else { return };
        let win = self.merge.view.as_ref().unwrap().win;
        if let Some(w) = self.windows.iter_mut().find(|w| w.win.id == win) {
            w.win.zoomed = false;
            w.win.rect = result;
        }
    }

    pub(super) fn draw_merge(&mut self, c: &mut Canvas, theme: &Theme) {
        let editors = self.layout().editors;
        let Some((bar, left, right, _)) = self.merge_rects(editors) else { return };
        let left_n = self.merge_left();
        let m = self.merge.view.as_mut().unwrap();
        let s = &theme.scheme;
        // The toolbar: what's merging, how many left, the buttons.
        c.fill(bar, " ", s.menu);
        let n = m.segs.iter().filter(|s| matches!(s, Seg::Conflict { .. })).count();
        let name = m.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let what = format!(" Merging {name} — conflict {} of {n}, {left_n} left ", m.at + 1);
        c.print(bar.x, bar.y, &what, Style { attrs: turbine_ui::theme::Attrs { bold: true, ..s.menu.attrs }, ..s.menu });
        m.buttons.clear();
        let mut x = bar.right();
        for (label, cmd) in [("[Close]", "merge.close"), ("[Complete Merge]", "merge.complete"), ("[Next ▶]", "merge.next"), ("[◀ Prev]", "merge.prev")] {
            x -= str_width(label) as i32 + 1;
            let st = if cmd == "merge.complete" { s.menu_selected } else { Style { fg: s.menu_hotkey.fg, ..s.menu } };
            c.print(x, bar.y, label, st);
            m.buttons.push((Rect::new(x, bar.y, str_width(label) as i32, 1), cmd));
        }
        // The panes: incoming at the left, current at the right, as VS Code.
        m.panes = (left, right);
        m.boxes.clear();
        let labels = m.labels.clone();
        for (k, (pane, r)) in [(&mut m.incoming, left), (&mut m.current, right)].into_iter().enumerate() {
            let fs = s.frame;
            c.fill(r, " ", s.editor);
            turbine_ui::frame::draw_frame(c, r, theme.style.inactive_frame, fs);
            let title = if k == 0 { format!(" Incoming: {} ", if labels.0.is_empty() { "theirs" } else { &labels.0 }) } else { format!(" Current: {} ", if labels.1.is_empty() { "yours" } else { &labels.1 }) };
            c.print(r.x + 2, r.y, &title, Style { fg: if k == 0 { vga::LIGHT_CYAN } else { vga::LIGHT_GREEN }, ..s.editor });
            pane.draw(c, r.inset(1), theme, false, false);
        }
        // Each conflict's check box, on its first line at the pane's right.
        let mut ci = 0;
        for seg in &m.segs {
            let Seg::Conflict { lines, take, .. } = seg else { continue };
            for (side, (pane, r, line, on)) in [(&m.incoming, left, lines.0, take.1), (&m.current, right, lines.1, take.0)].into_iter().enumerate() {
                // (On the line above it, so it hides none of its own.)
                let line = line.saturating_sub(1);
                if line < pane.scroll_y {
                    continue;
                }
                let row = pane.screen_place(line, 0).0;
                let inner = r.inset(1);
                if row < 0 || row >= inner.h {
                    continue;
                }
                let label = format!(" [{}] Accept {} ", if on { "X" } else { " " }, if side == 0 { "Incoming" } else { "Current" });
                let w = str_width(&label) as i32;
                let x = inner.right() - w - 1;
                let st = if ci == m.at { s.menu_selected } else { s.menu };
                c.print(x, inner.y + row, &label, st);
                m.boxes.push((Rect::new(x, inner.y + row, w, 1), ci, side == 1));
            }
            ci += 1;
        }
    }

    /// Clicks on the merge editor's top: buttons, check boxes, the panes
    /// (the wheel scrolls them). True: it was there.
    pub(super) fn merge_mouse(&mut self, m: &MouseEvent) -> bool {
        let editors = self.layout().editors;
        let Some((bar, left, right, _)) = self.merge_rects(editors) else { return false };
        if !bar.contains(m.pos) && !left.contains(m.pos) && !right.contains(m.pos) {
            return false;
        }
        let Some(view) = &mut self.merge.view else { return false };
        match m.kind {
            MouseKind::Down(Button::Left) => {
                if let Some((_, cmd)) = view.buttons.iter().find(|b| b.0.contains(m.pos)).copied() {
                    self.merge_command(cmd);
                } else if let Some(&(_, k, current)) = view.boxes.iter().find(|b| b.0.contains(m.pos)) {
                    let Some(Seg::Conflict { take, .. }) = view.segs.iter().filter(|s| matches!(s, Seg::Conflict { .. })).nth(k) else { return true };
                    let t = if current { (!take.0, take.1) } else { (take.0, !take.1) };
                    view.at = k;
                    self.merge_take(k, t);
                }
            }
            MouseKind::ScrollUp | MouseKind::ScrollDown => {
                let by = if m.kind == MouseKind::ScrollUp { -3 } else { 3 };
                let pane = if left.contains(m.pos) { &mut view.incoming } else { &mut view.current };
                let max = pane.doc.len_lines().saturating_sub(1);
                pane.scroll_y = (pane.scroll_y as isize + by).clamp(0, max as isize) as usize;
            }
            _ => {}
        }
        true
    }

    /// For tests and agents: take sides of the `k`th conflict.
    #[cfg(test)]
    pub(super) fn merge_take_pub(&mut self, k: usize, take: (bool, bool)) {
        self.merge_take(k, take);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflicts_are_found_with_or_without_a_base() {
        let t = "a\n<<<<<<< HEAD\nmine\n=======\ntheirs\n>>>>>>> feature\nb\n<<<<<<< ours\nx\n||||||| base\no\n=======\ny\n>>>>>>> theirs\n";
        let lines: Vec<String> = t.lines().map(|l| format!("{l}\n")).collect();
        let cs = scan(&lines);
        assert_eq!(cs.len(), 2);
        assert_eq!((cs[0].start, cs[0].mid, cs[0].end, cs[0].current_label.as_str(), cs[0].incoming_label.as_str()), (1, 3, 5, "HEAD", "feature"));
        assert_eq!(joined(cs[0].current(&lines)), "mine\n");
        assert_eq!(joined(cs[1].current(&lines)), "x\n");
        assert_eq!(joined(cs[1].incoming(&lines)), "y\n");
        assert_eq!(cs[1].base, Some(9));
        // (Half a conflict isn't one.)
        let half: Vec<String> = ["<<<<<<< a\n", "x\n", "=======\n"].iter().map(|s| s.to_string()).collect();
        assert!(scan(&half).is_empty());
    }
}
