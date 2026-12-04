//! The AI box's workings (chat_box.rs is the field itself): its place under
//! the chat log (it grows with its text), keys (Enter sends, Shift+Enter
//! or a tap of Right Shift a new line), `@` suggestions, the attachments'
//! chips and 📎, and sending: what's attached read off the UI thread and
//! put with the question (or the agent's task).
//!
//! Also the taps of a modifier alone (Key::Tap): Right Shift a new line in
//! the AI box, Left Shift takes the editor's grey AI suggestion.

use super::*;
use crate::chat_box::{self, Attach};
use turbine_ui::ModKey;

#[derive(Default)]
pub(super) struct ChatAttach {
    /// The project's files and folders for `@` (listed when first needed).
    files: Option<Vec<(PathBuf, bool)>>,
    files_rx: Option<Receiver<Vec<(PathBuf, bool)>>>,
    /// The `@` list shown, and what each item attaches.
    pub popup: Option<(ListPopup, Vec<Attach>)>,
    /// Going back through the messages sent (Up / Down): how far back, and
    /// the text the box had before.
    recall: Option<(usize, String)>,
    /// The mouse selecting in the box (a drag from a press there).
    pub dragging: bool,
    /// The last press in the box: when and where (double-click: the word).
    pub(super) last_press: Option<(Instant, usize)>,
    /// Presses in a row there: 1 characters, 2 words, 3 lines, 4
    /// paragraphs - what a drag then selects by, from the first one's.
    clicks: u8,
    sel_origin: (usize, usize),
    /// A question whose attachments are being read: (question, shown
    /// question, agent), its context when ready.
    pub sending: Option<(String, bool, Receiver<String>)>,
}

/// Where the box's parts are, in the chat's dock part `r`.
pub(super) struct ChatLayout {
    /// The line with the model and thinking pickers.
    pub divider: i32,
    pub chips: Option<Rect>,
    pub field: Rect,
}

impl Workbench {
    pub(super) fn chat_layout(&self, r: Rect) -> ChatLayout {
        // (No mode any more: the AI answers and works the IDE alike.)
        let pill_w = 0;
        let fx = r.x + 2 + pill_w;
        let fw = (r.right() - 1 - fx).max(8);
        let rows = self.shell.chat_box.height((fw - 4).max(4) as usize) as i32;
        // (Never more than half the part.)
        let rows = rows.min(((r.h - 4) / 2).max(1));
        let chips = self.shell.chat_box.chip_rows();
        let bottom = r.bottom() - 2;
        let top = bottom - rows + 1;
        ChatLayout {
            divider: top - 1 - chips,
            chips: (chips > 0).then(|| Rect::new(r.x + 1, top - 1, r.w - 2, 1)),
            field: Rect::new(fx, top, fw, rows),
        }
    }

    /// The rows the box takes beyond the one a single-line field had.
    pub(super) fn chat_extra_rows(&self, r: Rect) -> i32 {
        let l = self.chat_layout(r);
        (r.bottom() - 3) - l.divider
    }

    pub(super) fn draw_chat_box(&self, c: &mut Canvas, r: Rect, theme: &Theme, focused: bool) {
        let s = &theme.scheme;
        let l = self.chat_layout(r);
        c.fill(Rect::new(r.x + 1, l.divider + 1, r.w - 2, r.bottom() - 2 - l.divider), " ", s.panel);
        let hint = if self.shell.chat_box.attached.is_empty() { "Ask, or tell it what to do… (Enter)".to_string() } else { "Ask about what's attached… (Enter)".into() };
        let hint = format!("{hint}  @ adds context");
        self.shell.chat_box.draw(c, l.chips, l.field, theme, focused, &hint, &self.shell.explorer.root);
    }

    /// The `@` list, over everything (drawn last).
    pub(super) fn draw_chat_popup(&mut self, c: &mut Canvas, theme: &Theme) {
        let Some(r) = self.chat_part_rect() else { return };
        let l = self.chat_layout(r);
        let screen = self.desktop();
        if let Some((p, _)) = &mut self.chat.popup {
            p.draw(c, Point::new(l.field.x + 1, l.field.y), screen, theme);
        }
    }

    /// The chat's dock part, when it's showing.
    pub(super) fn chat_part_rect(&self) -> Option<Rect> {
        let id = self.windows.iter().find(|w| w.special == Some("chat"))?.win.id;
        let l = self.layout();
        for side in [Side::Right, Side::Left, Side::Bottom] {
            let part = self.shell.dock.part(side);
            if part.visible && part.current() == Some(crate::dock::Tab::Pane(id)) {
                return l.part(side);
            }
        }
        None
    }

    /// A key for the box. (Enter: send; Shift+Enter: a new line.)
    pub(super) fn chat_box_key(&mut self, k: &KeyEvent) {
        // The @ list has the keys that move in it and pick.
        if let Some((p, items)) = &mut self.chat.popup {
            match k.key {
                Key::Up | Key::Down | Key::PageUp | Key::PageDown => {
                    p.handle_key(k);
                    return;
                }
                Key::Enter | Key::Tab if k.mods == Mods::NONE => {
                    let a = items.get(p.sel).cloned();
                    self.chat.popup = None;
                    if let Some(a) = a {
                        self.chat_attach_pick(a);
                    }
                    return;
                }
                Key::Esc => {
                    self.chat.popup = None;
                    return;
                }
                _ => {}
            }
        }

        match k.key {
            Key::Esc => self.focus_editor(),
            Key::Enter if k.mods.shift && !k.mods.ctrl && !k.mods.alt => self.shell.chat_box.insert("\n"),
            Key::Enter => self.chat_send(),
            // The conversation: PgUp / PgDn a page, Ctrl+Home / Ctrl+End its
            // start and end.
            Key::PageUp | Key::PageDown => {
                if let Some(w) = self.windows.iter_mut().find(|w| w.special == Some("chat")) {
                    w.ed.scroll_page(k.key == Key::PageDown);
                }
            }
            Key::Home | Key::End if k.mods.ctrl => {
                if let Some(w) = self.windows.iter_mut().find(|w| w.special == Some("chat")) {
                    w.ed.scroll_to(k.key == Key::End);
                }
            }
            // The messages sent: Up on the box's first row goes back,
            // Down on its last comes forward (to what was being written).
            Key::Up if k.mods == Mods::NONE && self.shell.chat_box.on_first_row(self.chat_box_width()) && self.chat_recall(1) => {}
            Key::Down if k.mods == Mods::NONE && self.chat.recall.is_some() && self.shell.chat_box.on_last_row(self.chat_box_width()) && self.chat_recall(-1) => {}
            _ => {
                let w = self.chat_part_rect().map(|r| (self.chat_layout(r).field.w - 4).max(4)).unwrap_or(40);
                // (Editing a recalled message: it's the new draft.)
                if matches!(k.key, Key::Char(_) | Key::Backspace | Key::Delete) {
                    self.chat.recall = None;
                }
                self.shell.chat_box.key(k, w as usize);
            }
        }
        self.chat_mention_update();
    }

    /// The box's text changed (a paste, a cut): its @ list follows.
    pub(super) fn chat_after_edit(&mut self) {
        self.chat_mention_update();
    }

    /// The box's text width.
    fn chat_box_width(&self) -> usize {
        self.chat_part_rect().map_or(40, |r| (self.chat_layout(r).field.w - 4).max(4) as usize)
    }

    /// The messages sent in this chat, newest first.
    fn chat_sent(&self) -> Vec<String> {
        let mut out: Vec<String> = self.chat_history.iter().filter(|m| m.role == "user").map(|m| m.content.clone()).collect();
        out.reverse();
        out.dedup();
        out
    }

    /// Back (1) or forward (-1) through the messages sent. True when it moved.
    fn chat_recall(&mut self, by: isize) -> bool {
        let sent = self.chat_sent();
        let (at, draft) = match self.chat.recall.take() {
            Some(r) => r,
            None if by > 0 => (0, self.shell.chat_box.text.clone()),
            None => return false,
        };
        let to = at as isize + by;
        let b = &mut self.shell.chat_box;
        if to <= 0 {
            // (Forward past the newest: what was being written.)
            b.text = draft;
            b.cursor = b.text.len();
            b.anchor = None;
            return true;
        }
        let Some(msg) = sent.get(to as usize - 1) else {
            self.chat.recall = Some((at, draft));
            return false;
        };
        b.text = msg.clone();
        b.cursor = if by > 0 { 0 } else { b.text.len() };
        b.anchor = None;
        self.chat.recall = Some((to as usize, draft));
        true
    }

    /// Text pasted into the box.
    pub(super) fn chat_box_paste(&mut self, s: &str) {
        self.shell.chat_box.insert(s);
        self.chat_mention_update();
    }

    /// A pick from the @ list (or 📎): its chip; its @word in the text.
    fn chat_attach_pick(&mut self, a: Attach) {
        let label = a.label(&self.shell.explorer.root);
        let word = label.trim_start_matches('@').to_string();
        if self.shell.chat_box.mention().is_some() {
            self.shell.chat_box.finish_mention(&word);
        }
        self.shell.chat_box.attach(a);
    }

    /// The @ list for the word being typed (or none).
    fn chat_mention_update(&mut self) {
        let Some((_, q)) = self.shell.chat_box.mention() else {
            self.chat.popup = None;
            return;
        };
        self.chat_files_wanted();
        let files = self.chat.files.as_deref().unwrap_or(&[]);
        let s = chat_box::suggestions(&q, files, &self.shell.explorer.root);
        if s.is_empty() {
            self.chat.popup = None;
            return;
        }
        let items: Vec<(String, String)> = s.iter().map(|(l, d, _)| (l.clone(), d.clone())).collect();
        let what: Vec<Attach> = s.into_iter().map(|(_, _, a)| a).collect();
        let sel = self.chat.popup.as_ref().map_or(0, |(p, _)| p.sel).min(items.len() - 1);
        let mut p = ListPopup::new(items);
        p.sel = sel;
        self.chat.popup = Some((p, what));
    }

    /// List the project's files for @, once, in the background.
    fn chat_files_wanted(&mut self) {
        if self.chat.files.is_some() || self.chat.files_rx.is_some() {
            return;
        }
        let mut roots = vec![self.shell.explorer.root.clone()];
        roots.extend(self.shell.explorer.extra.iter().cloned());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(chat_box::list_project(&roots));
        });
        self.chat.files_rx = Some(rx);
    }

    /// Each tick: the file list for @ arrived; a question's attachments read.
    pub(super) fn chat_box_tick(&mut self) {
        if let Some(rx) = &self.chat.files_rx {
            if let Ok(f) = rx.try_recv() {
                self.chat.files = Some(f);
                self.chat.files_rx = None;
                // (An @word typed while they were listed: its list now.)
                if self.shell.focus == Focus::Chat {
                    self.chat_mention_update();
                }
            }
        }
        if let Some((_, _, rx)) = &self.chat.sending {
            if let Ok(ctx) = rx.try_recv() {
                let (q, _, _) = self.chat.sending.take().unwrap();
                let ctx = if ctx.trim().is_empty() { ctx } else { format!("Context the person attached:\n\n{ctx}") };
                self.ask_with(&q, &ctx);
            }
        }
    }

    /// Enter: the question (or task) with what's attached.
    fn chat_send(&mut self) {
        self.chat.recall = None;
        let b = &mut self.shell.chat_box;
        let q = b.text.trim().to_string();
        if q.is_empty() && b.attached.is_empty() {
            return;
        }
        let attached = std::mem::take(&mut b.attached);
        b.clear();
        self.chat.popup = None;
        // (What's in memory now; files, folders and git's changes read off
        // the UI thread.)
        let mut ctx = String::new();
        let mut disk = Vec::new();
        let mut changes = false;
        for a in &attached {
            match a {
                Attach::Special(s) => match *s {
                    "changes" => changes = true,
                    s => ctx.push_str(&self.chat_special(s)),
                },
                a => disk.push(a.clone()),
            }
        }
        let shown: Vec<String> = attached.iter().map(|a| a.label(&self.shell.explorer.root)).collect();
        let q = if shown.is_empty() { q } else { format!("{q}\n\n*Attached: {}*", shown.join(", ")) };
        let root = self.shell.explorer.root.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut out = ctx;
            out.push_str(&chat_box::read_attached(&disk, &root));
            if changes {
                let diff = turbine_host::command("git").arg("-C").arg(root.display().to_string()).args(["diff", "HEAD", "--stat", "-p"]).output();
                if let Ok(o) = diff {
                    let d = String::from_utf8_lossy(&o.stdout);
                    let d = if d.len() > 128 * 1024 { &d[..d.floor_char_boundary(128 * 1024)] } else { &d[..] };
                    out.push_str(&format!("Uncommitted changes (git diff HEAD):\n```diff\n{d}\n```\n\n"));
                }
            }
            let _ = tx.send(out);
        });
        self.chat.sending = Some((q, true, rx));
    }

    /// An @special's text, from what's open.
    fn chat_special(&self, s: &str) -> String {
        let front = self.windows.iter().rev().find(|w| w.special.is_none() && w.term.is_none());
        let name = |w: &EdWin| w.ed.doc.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| w.ed.doc.title());
        match s {
            "file" => front.map_or(String::new(), |w| {
                let t = w.ed.doc.rope.to_string();
                let t = if t.len() > 64 * 1024 { t[..t.floor_char_boundary(64 * 1024)].to_string() } else { t };
                format!("File: {}\n```{}\n{t}\n```\n\n", name(w), w.lang.clone().unwrap_or_default())
            }),
            "selection" => front.and_then(|w| w.ed.selected_text().map(|t| format!("Selected in {}:\n```{}\n{t}\n```\n\n", name(w), w.lang.clone().unwrap_or_default()))).unwrap_or_default(),
            "problems" => {
                let mut out = String::from("Problems:\n");
                for w in self.windows.iter().filter(|w| w.term.is_none()) {
                    for d in &w.ed.diagnostics {
                        let sev = match d.severity {
                            1 => "error",
                            2 => "warning",
                            _ => "info",
                        };
                        out.push_str(&format!("  {}:{}:{}: {sev}: {}\n", name(w), d.line + 1, d.start + 1, d.message.lines().next().unwrap_or("")));
                    }
                }
                for (p, probs) in self.closed_file_problems() {
                    for d in probs {
                        out.push_str(&format!("  {}:{}:{}: {}\n", p.display(), d.line + 1, d.col + 1, d.message.lines().next().unwrap_or("")));
                    }
                }
                out + "\n"
            }
            "terminal" => self
                .windows
                .iter()
                .rev()
                .find(|w| w.term.is_some())
                .map(|w| {
                    let lines: Vec<&str> = w.term_text.lines().collect();
                    let tail = lines[lines.len().saturating_sub(200)..].join("\n");
                    format!("The terminal's last output:\n```\n{}\n```\n\n", tail.trim_end())
                })
                .unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// A click in the box's rows (below the pickers' line). True when used.
    pub(super) fn chat_box_click(&mut self, _r: Rect, at: Point) -> bool {
        // (The @ list first.)
        if let Some((p, items)) = &mut self.chat.popup {
            if p.rect().contains(at) {
                if let PopupResult::Accept(i) = p.handle_mouse(&MouseEvent { kind: MouseKind::Down(turbine_ui::event::Button::Left), pos: at, mods: Mods::NONE }) {
                    let a = items.get(i).cloned();
                    self.chat.popup = None;
                    if let Some(a) = a {
                        self.chat_attach_pick(a);
                    }
                }
                return true;
            }
        }
        self.shell.focus = Focus::Chat;
        // A chip's ×: it goes.
        let hit = self.shell.chat_box.chip_rects.borrow().iter().position(|(_, x)| x.contains(at));
        if let Some(i) = hit {
            if i < self.shell.chat_box.attached.len() {
                self.shell.chat_box.attached.remove(i);
            }
            return true;
        }
        // 📎: the @ list (files, folders and the rest) to pick from.
        if self.shell.chat_box.clip_rect.get().contains(at) {
            let b = &mut self.shell.chat_box;
            if b.mention().is_none() {
                if b.cursor > 0 && !b.text[..b.cursor].ends_with(char::is_whitespace) {
                    b.insert(" ");
                }
                b.insert("@");
            }
            self.chat_mention_update();
            return true;
        }
        true
    }

    /// The mouse on the box's text: a press puts the cursor there (with
    /// Shift: the selection goes there), a double press takes the word, a
    /// drag selects; the right button opens Cut / Copy / Paste / Select All.
    /// True when it was the box's.
    pub(super) fn chat_box_mouse(&mut self, m: &MouseEvent) -> bool {
        let r = self.shell.chat_box.text_rect.get();
        // (The whole box, its edges and its unused rows too.)
        let r = Rect::new(r.x - 1, r.y, r.w + 2, r.h);
        let inside = r.w > 2 && r.contains(m.pos);
        match m.kind {
            MouseKind::Down(turbine_ui::event::Button::Left) if inside => {
                self.shell.focus = Focus::Chat;
                self.chat.popup = None;
                let at = self.shell.chat_box.offset_at(m.pos);
                let b = &mut self.shell.chat_box;
                // (Presses in quick succession on about the same place: a
                // word, its line, its paragraph.)
                let again = self.chat.last_press.is_some_and(|(t, o)| t.elapsed() < Duration::from_millis(450) && o.abs_diff(at) <= 1);
                self.chat.clicks = if again { (self.chat.clicks % 4) + 1 } else { 1 };
                if self.chat.clicks == 1 {
                    if m.mods.shift {
                        b.anchor.get_or_insert(b.cursor);
                    } else {
                        b.anchor = Some(at);
                    }
                    b.cursor = at;
                } else {
                    let (s, e) = b.unit_at(at, self.chat.clicks);
                    b.anchor = Some(s);
                    b.cursor = e;
                    self.chat.sel_origin = (s, e);
                }
                self.chat.dragging = true;
                self.chat.last_press = Some((Instant::now(), at));
                true
            }
            MouseKind::Drag(turbine_ui::event::Button::Left) if self.chat.dragging => {
                let at = self.shell.chat_box.offset_at(m.pos);
                let b = &mut self.shell.chat_box;
                if self.chat.clicks <= 1 {
                    b.cursor = at;
                } else {
                    // (By whole words, lines or paragraphs, from the first.)
                    let (s, e) = b.unit_at(at, self.chat.clicks);
                    let (os, oe) = self.chat.sel_origin;
                    if s < os {
                        b.anchor = Some(oe);
                        b.cursor = s;
                    } else {
                        b.anchor = Some(os);
                        b.cursor = e.max(oe);
                    }
                }
                true
            }
            MouseKind::Up(_) if self.chat.dragging => {
                self.chat.dragging = false;
                // (A press without a drag: no selection.)
                let b = &mut self.shell.chat_box;
                if b.anchor == Some(b.cursor) {
                    b.anchor = None;
                }
                true
            }
            MouseKind::Down(turbine_ui::event::Button::Right) if inside => {
                self.shell.focus = Focus::Chat;
                self.text_field_menu(m.pos);
                true
            }
            _ => false,
        }
    }

    /// Cut / Copy / Paste / Select All for the text field with the keys, at `at`.
    pub(super) fn text_field_menu(&mut self, at: Point) {
        let items = vec![("Cut".to_string(), "Ctrl+X".to_string()), ("Copy".into(), "Ctrl+C".into()), ("Paste".into(), "Ctrl+V".into()), ("Select All".into(), "Ctrl+A".into())];
        let acts = vec!["field:cut".to_string(), "field:copy".into(), "field:paste".into(), "field:all".into()];
        let mut popup = ListPopup::new(items);
        popup.place(at, self.screen());
        self.status_menu = Some((popup, at, acts));
    }

    /// A choice from that menu. True when it was one.
    pub(super) fn text_field_choice(&mut self, a: &str) -> bool {
        let c = match a {
            "field:cut" => 'x',
            "field:copy" => 'c',
            "field:paste" => 'v',
            "field:all" => 'a',
            _ => return false,
        };
        self.run_field_key(c);
        true
    }

    /// The mouse on the @ list: a click picks, the wheel moves, the
    /// highlight follows; a click elsewhere closes it. True when it was its.
    pub(super) fn chat_popup_mouse(&mut self, m: &MouseEvent) -> bool {
        let Some((p, items)) = &mut self.chat.popup else { return false };
        match p.handle_mouse(m) {
            PopupResult::Accept(i) => {
                let a = items.get(i).cloned();
                self.chat.popup = None;
                self.shell.focus = Focus::Chat;
                if let Some(a) = a {
                    self.chat_attach_pick(a);
                }
                true
            }
            PopupResult::Close => {
                self.chat.popup = None;
                false
            }
            PopupResult::Ignored => false,
            PopupResult::Consumed => true,
        }
    }

    /// The popup's place, for tests and agents.
    #[allow(dead_code)]
    pub(super) fn chat_popup_rect(&self) -> Option<Rect> {
        self.chat.popup.as_ref().map(|(p, _)| p.rect())
    }

    /// A modifier tapped alone. True when it did something.
    pub(super) fn tap_key(&mut self, m: ModKey) -> bool {
        match m {
            // A new line in the AI box, as Shift+Enter.
            ModKey::RightShift if self.dialog.is_none() && self.shell.focus == Focus::Chat => {
                self.chat_box_key(&KeyEvent::new(Key::Enter, Mods::SHIFT));
                true
            }
            // The editor's grey AI suggestion taken.
            ModKey::LeftShift if self.dialog.is_none() && self.shell.focus == Focus::Editors => {
                let Some(w) = self.windows.last_mut().filter(|w| w.term.is_none()) else { return false };
                let Some(g) = w.ed.ghost.take() else { return false };
                w.ed.insert_text(&g);
                true
            }
            _ => false,
        }
    }
}
