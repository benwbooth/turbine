//! Two of VS Code's: the notifications centre (every message said, kept
//! with how long ago; a bell in the status bar with the unread count; Do
//! Not Disturb keeps them out of the status line), and the Keyboard
//! Shortcuts editor (every command and its key, searchable; Enter records
//! a new key, Delete takes one away, R puts the default back), its
//! changes kept in keybindings.json as VS Code keeps them.

use super::*;
use crate::palette::Pick;
use turbine_ui::list::Row;

// ---- chords -------------------------------------------------------------------------

/// VS Code's two-step keys, for the commands Turbine has. (Only those
/// whose second key has Ctrl: Ctrl+K and then typing is Inline AI's.)
pub(super) const DEFAULT_CHORDS: &[(&str, &str)] = &[
    ("Ctrl+K Ctrl+S", "options.keyboard_shortcuts"),
    ("Ctrl+K Ctrl+R", "help.keys"),
    ("Ctrl+K Ctrl+O", "file.open_folder"),
    ("Ctrl+K Ctrl+T", "options.theme"),
    ("Ctrl+K Ctrl+X", "edit.trim"),
    ("Ctrl+K Ctrl+F", "edit.reindent"),
    ("Ctrl+K Ctrl+I", "lsp.hover"),
    ("Ctrl+K Ctrl+W", "window.close_all"),
    ("Ctrl+Alt+S", "file.save_all"),
    ("Ctrl+K Ctrl+0", "view.fold_all"),
    ("Ctrl+K Ctrl+J", "view.unfold_all"),
    ("Ctrl+K Ctrl+[", "view.fold"),
    ("Ctrl+K Ctrl+]", "view.unfold"),
    ("Ctrl+K Ctrl+Q", "go.last_edit"),
    ("Ctrl+; A", "testing.run_all"),
    ("Ctrl+; C", "testing.run_at_cursor"),
    ("Ctrl+; Ctrl+C", "testing.debug_at_cursor"),
    ("Ctrl+; Ctrl+F", "testing.run_file"),
    ("Ctrl+; F", "testing.run_failed"),
    ("Ctrl+; L", "testing.run_last"),
    ("Ctrl+; Ctrl+O", "testing.show_output"),
];

/// "Ctrl+K Ctrl+S" as its keys, each step a chord.
pub(super) fn parse_seq(s: &str) -> Option<Vec<KeyEvent>> {
    let v: Option<Vec<KeyEvent>> = s.split_whitespace().map(KeyEvent::parse).collect();
    v.filter(|v| !v.is_empty())
}

pub(super) fn seq_name(v: &[KeyEvent]) -> String {
    v.iter().map(|k| k.name()).collect::<Vec<_>>().join(" ")
}

/// `seq` starts `of` (the same chords, step by step).
fn starts(of: &[KeyEvent], seq: &[KeyEvent]) -> bool {
    of.len() >= seq.len() && of.iter().zip(seq).all(|(a, b)| a.same_chord(b))
}

/// How long a first key with a command of its own (Ctrl+K: Inline AI)
/// waits for a second before it's that command.
const CHORD_PAUSE: Duration = Duration::from_millis(800);

// ---- notifications ------------------------------------------------------------------

pub(super) struct Note {
    pub text: String,
    pub at: Instant,
    /// Said again (within a few seconds): counted, not repeated.
    pub count: u32,
}

#[derive(Default)]
pub(super) struct Notes {
    /// Oldest first.
    pub list: Vec<Note>,
    pub unread: usize,
    pub open: bool,
    pub dnd: bool,
    /// The chosen row (0: the newest).
    pub sel: usize,
    top: usize,
    pub rect: Rect,
    buttons: Vec<(Rect, &'static str)>,
    rows: Vec<(Rect, Rect, usize)>,
}

const KEEP: usize = 200;

impl Notes {
    pub fn add(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        if let Some(last) = self.list.last_mut().filter(|n| n.text == text && n.at.elapsed() < Duration::from_secs(10)) {
            last.count += 1;
            last.at = Instant::now();
            return;
        }
        self.list.push(Note { text: text.to_string(), at: Instant::now(), count: 1 });
        if self.list.len() > KEEP {
            self.list.remove(0);
        }
        if !self.open {
            self.unread += 1;
        }
    }

    /// The `k`th newest.
    fn newest(&self, k: usize) -> Option<&Note> {
        self.list.len().checked_sub(k + 1).and_then(|i| self.list.get(i))
    }

    fn remove_newest(&mut self, k: usize) {
        if let Some(i) = self.list.len().checked_sub(k + 1) {
            self.list.remove(i);
        }
        self.sel = self.sel.min(self.list.len().saturating_sub(1));
    }
}

/// "now", "12s", "5m", "3h", "2d".
fn ago(t: Instant) -> String {
    let s = t.elapsed().as_secs();
    match s {
        0..5 => "now".into(),
        5..60 => format!("{s}s"),
        60..3600 => format!("{}m", s / 60),
        3600..86400 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86400),
    }
}

impl Workbench {
    /// The status bar's bell: the unread count; Do Not Disturb's mark.
    pub(super) fn bell_item(&self) -> (String, String, String) {
        let bell = if self.theme.style.icons { "\u{eaa2}" } else { "✉" };
        let label = if self.notes.dnd {
            format!("{bell} DND")
        } else if self.notes.unread > 0 {
            format!("{bell} {}", self.notes.unread)
        } else {
            bell.to_string()
        };
        let tip = if self.notes.dnd { "Notifications (Do Not Disturb)".to_string() } else { format!("Notifications: {} unread", self.notes.unread) };
        (label, "notifications.toggle".into(), tip)
    }

    pub(super) fn notes_command(&mut self, cmd: &str) -> bool {
        match cmd {
            "notifications.toggle" => {
                self.notes.open = !self.notes.open;
                self.notes.unread = 0;
                self.notes.sel = 0;
                self.notes.top = 0;
            }
            "notifications.show" => {
                self.notes.open = true;
                self.notes.unread = 0;
            }
            "notifications.clear" => {
                self.notes.list.clear();
                self.notes.unread = 0;
                self.notes.sel = 0;
            }
            "notifications.dnd" => {
                self.notes.dnd = !self.notes.dnd;
                if self.notes.dnd {
                    self.message = None;
                }
            }
            _ => return false,
        }
        true
    }

    /// The centre's keys while it's open: Up/Down choose, Delete clears
    /// one, Enter copies one, Esc closes. False: not its key.
    pub(super) fn notes_key(&mut self, k: &KeyEvent) -> bool {
        if !self.notes.open {
            return false;
        }
        let n = self.notes.list.len();
        if k.is(Key::Esc, Mods::NONE) {
            self.notes.open = false;
        } else if k.is(Key::Down, Mods::NONE) {
            self.notes.sel = (self.notes.sel + 1).min(n.saturating_sub(1));
        } else if k.is(Key::Up, Mods::NONE) {
            self.notes.sel = self.notes.sel.saturating_sub(1);
        } else if k.is(Key::Delete, Mods::NONE) {
            let s = self.notes.sel;
            self.notes.remove_newest(s);
        } else if k.is(Key::Enter, Mods::NONE) || k.is_ctrl('c') {
            if let Some(t) = self.notes.newest(self.notes.sel).map(|n| n.text.clone()) {
                self.copy(t);
                self.message = Some(("Copied".into(), Instant::now()));
            }
        } else {
            return false;
        }
        true
    }

    /// A click while it's open: its buttons and rows; outside closes it
    /// (and goes on to whatever's there: false).
    pub(super) fn notes_mouse(&mut self, m: &MouseEvent) -> bool {
        if !self.notes.open {
            return false;
        }
        if !self.notes.rect.contains(m.pos) {
            if matches!(m.kind, MouseKind::Down(_)) && m.pos.y < self.size.1 - 1 {
                self.notes.open = false;
            }
            return false;
        }
        match m.kind {
            MouseKind::Down(Button::Left) => {
                if let Some((_, cmd)) = self.notes.buttons.iter().find(|b| b.0.contains(m.pos)).copied() {
                    match cmd {
                        "close" => self.notes.open = false,
                        c => {
                            self.notes_command(c);
                        }
                    }
                } else if let Some(&(_, x, k)) = self.notes.rows.iter().find(|r| r.0.contains(m.pos)) {
                    if x.contains(m.pos) {
                        self.notes.remove_newest(k);
                    } else {
                        self.notes.sel = k;
                    }
                }
            }
            MouseKind::ScrollUp => self.notes.top = self.notes.top.saturating_sub(3),
            MouseKind::ScrollDown => self.notes.top = (self.notes.top + 3).min(self.notes.list.len().saturating_sub(1)),
            _ => {}
        }
        true
    }

    /// The centre: a box over the bottom right, the newest at the top.
    pub(super) fn draw_notes(&mut self, c: &mut Canvas, theme: &Theme) {
        if !self.notes.open {
            return;
        }
        let s = &theme.scheme;
        let (sw, sh) = self.size;
        let w = (sw - 4).min(72).max(20);
        let h = (sh / 2).clamp(6.min(sh - 2), 18);
        let r = Rect::new(sw - w - 1, sh - 1 - h, w, h);
        let notes = &mut self.notes;
        notes.rect = r;
        c.fill(r, " ", s.menu);
        turbine_ui::frame::draw_frame(c, r, theme.style.menu_frame, s.menu);
        c.print(r.x + 2, r.y, " NOTIFICATIONS ", Style { attrs: turbine_ui::theme::Attrs { bold: true, ..s.menu.attrs }, ..s.menu });
        // (The buttons in the top edge, at the right.)
        notes.buttons.clear();
        let mut x = r.right() - 2;
        for (label, cmd, on) in [("×", "close", false), ("Clear All", "notifications.clear", false), ("Do Not Disturb", "notifications.dnd", notes.dnd)] {
            let t = format!("[{label}]");
            x -= str_width(&t) as i32;
            let st = if on { s.menu_selected } else { Style { fg: s.menu_hotkey.fg, ..s.menu } };
            c.print(x, r.y, &t, st);
            notes.buttons.push((Rect::new(x, r.y, str_width(&t) as i32, 1), cmd));
            x -= 1;
        }
        let body = r.inset(1);
        notes.rows.clear();
        if notes.list.is_empty() {
            c.print(body.x + 1, body.y, "No new notifications", s.menu_disabled);
            return;
        }
        let n = notes.list.len();
        if notes.sel < notes.top {
            notes.top = notes.sel;
        } else if notes.sel >= notes.top + body.h as usize {
            notes.top = notes.sel + 1 - body.h as usize;
        }
        let mut lc = c.sub(body);
        for k in notes.top..n.min(notes.top + body.h as usize) {
            let Some(note) = notes.newest(k) else { break };
            let y = body.y + (k - notes.top) as i32;
            let st = if k == notes.sel { s.menu_selected } else { s.menu };
            let row = Rect::new(body.x, y, body.w, 1);
            lc.fill(row, " ", st);
            let when = ago(note.at);
            let mut text = note.text.lines().next().unwrap_or("").to_string();
            if note.count > 1 {
                text = format!("{text} (×{})", note.count);
            }
            let room = (body.w - 9).max(4) as usize;
            if str_width(&text) > room {
                turbine_ui::cut::note(Rect::new(body.x + 1, y, room as i32, 1), &note.text);
                text = text.chars().take(room.saturating_sub(1)).collect::<String>() + "…";
            }
            lc.print(body.x + 1, y, &text, st);
            let dim = if k == notes.sel { st } else { s.menu_disabled };
            lc.print(body.right() - 7, y, &format!("{when:>4}", when = when), dim);
            let xr = Rect::new(body.right() - 2, y, 1, 1);
            lc.print(xr.x, y, "×", dim);
            notes.rows.push((row, xr, k));
        }
    }

    // ---- keyboard shortcuts ---------------------------------------------------------

    /// keybindings.json beside look.json (VS Code's list of {key, command};
    /// "-command" takes a default key away).
    pub(super) fn load_user_keys(&mut self) {
        // (The menus show the default chords even with no file of yours.)
        self.apply_user_keys();
        let Some(p) = self.look_path.as_ref().and_then(|p| p.parent()).map(|d| d.join("keybindings.json")) else { return };
        self.disk.keys_seen = std::fs::metadata(&p).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        let Ok(text) = std::fs::read_to_string(&p) else { return };
        self.disk.keys_text = Some(text.clone());
        self.apply_user_keys_text(&text);
    }

    pub(super) fn apply_user_keys_text(&mut self, text: &str) -> bool {
        // (Comments allowed, as VS Code's file has them.)
        let stripped: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        let Ok(Value::Array(a)) = serde_json::from_str::<Value>(&stripped) else { return false };
        self.user_keys = a.iter().filter_map(|v| Some((v["key"].as_str()?.to_string(), v["command"].as_str()?.to_string()))).collect();
        self.apply_user_keys();
        true
    }

    fn save_user_keys(&mut self) {
        let Some(p) = self.look_path.as_ref().and_then(|p| p.parent()).map(|d| d.join("keybindings.json")) else { return };
        let v: Vec<Value> = self.user_keys.iter().map(|(k, c)| json!({"key": k, "command": c})).collect();
        let text = format!("// Turbine's keys you've changed (Options > Preferences > Keyboard Shortcuts)\n{}\n", serde_json::to_string_pretty(&v).unwrap_or_default());
        self.disk.keys_text = Some(text.clone());
        std::thread::spawn(move || super::write_whole(&p, &text));
    }

    /// Each command's default key (the menus' and the palette's), noted
    /// the first time.
    fn default_keys(&mut self) -> &HashMap<String, String> {
        if self.key_defaults.is_empty() {
            fn walk(items: &[turbine_ui::menu::MenuItem], out: &mut HashMap<String, String>) {
                for it in items {
                    if !it.command.is_empty() && !it.shortcut.is_empty() {
                        out.entry(it.command.clone()).or_insert_with(|| it.shortcut.clone());
                    }
                    walk(&it.submenu, out);
                }
            }
            let mut m = HashMap::new();
            for menu in &self.menubar.menus {
                walk(&menu.items, &mut m);
            }
            for (_, keys, cmd) in shell::PALETTE_ONLY {
                if !keys.is_empty() {
                    m.entry(cmd.to_string()).or_insert_with(|| keys.to_string());
                }
            }
            for (keys, cmd) in DEFAULT_CHORDS {
                m.entry(cmd.to_string()).or_insert_with(|| keys.to_string());
            }
            m.insert(String::new(), String::new());
            self.key_defaults = m;
        }
        &self.key_defaults
    }

    /// A command's key now: yours, else its default unless you took it away.
    pub(super) fn key_for(&mut self, cmd: &str) -> (String, &'static str) {
        if let Some((k, _)) = self.user_keys.iter().rev().find(|(_, c)| c == cmd) {
            return (k.clone(), "User");
        }
        let d = self.default_keys().get(cmd).cloned().unwrap_or_default();
        if !d.is_empty() && self.user_keys.iter().any(|(k, c)| c.strip_prefix('-') == Some(cmd) && k == &d) {
            return (String::new(), "Removed");
        }
        (d.clone(), if d.is_empty() { "" } else { "Default" })
    }

    /// The menus show the keys as they are now.
    pub(super) fn apply_user_keys(&mut self) {
        self.default_keys();
        let keys: HashMap<String, String> = self.key_defaults.keys().cloned().collect::<Vec<_>>().into_iter().map(|c| {
            let k = self.key_for(&c).0;
            (c, k)
        }).collect();
        let users: HashMap<String, String> = self.user_keys.iter().filter(|(_, c)| !c.starts_with('-')).map(|(k, c)| (c.clone(), k.clone())).collect();
        fn walk(items: &mut [turbine_ui::menu::MenuItem], keys: &HashMap<String, String>, users: &HashMap<String, String>) {
            for it in items {
                if let Some(k) = users.get(&it.command).or_else(|| keys.get(&it.command)) {
                    it.shortcut = k.clone();
                }
                walk(&mut it.submenu, keys, users);
            }
        }
        for m in &mut self.menubar.menus {
            walk(&mut m.items, &keys, &users);
        }
    }

    /// The keys that run commands through the chord matcher: yours (any
    /// length), and the default chords (not for a terminal's or vim's
    /// keys) unless you took them away.
    fn chord_table(&mut self, defaults: bool) -> Vec<(Vec<KeyEvent>, String)> {
        let mut t = Vec::new();
        if defaults {
            for (keys, cmd) in DEFAULT_CHORDS {
                let removed = self.user_keys.iter().any(|(k, c)| c.strip_prefix('-') == Some(cmd) && k == keys);
                if !removed {
                    if let Some(s) = parse_seq(keys) {
                        t.push((s, cmd.to_string()));
                    }
                }
            }
        }
        for (k, c) in &self.user_keys {
            if !c.starts_with('-') {
                if let Some(s) = parse_seq(k) {
                    t.push((s, c.clone()));
                }
            }
        }
        t
    }

    /// Whether the default chords apply: not while a terminal or a vim
    /// editor has the keys (Ctrl+K is theirs there).
    fn default_chords_apply(&self) -> bool {
        let w = self.windows.last();
        let term = self.shell.focus == shell::Focus::Editors && w.is_some_and(|w| w.is_terminal());
        let vim = self.shell.focus == shell::Focus::Editors && w.is_some_and(|w| w.vim.is_some() && w.dock.is_none());
        // (Emacs's keymap has its own C-x and C-k.)
        let emacs = self.keymap == Keymap::Emacs;
        !(term || vim || emacs)
    }

    /// A key through the chords: a step of one (waiting for the next), the
    /// last step of one (its command), or one you bound or took away.
    /// True: it was taken.
    pub(super) fn chord_key(&mut self, k: &KeyEvent) -> bool {
        if self.chord_off {
            return false;
        }
        let defaults = self.default_chords_apply();
        if self.user_keys.is_empty() && !defaults && self.chord_wait.is_none() {
            return false;
        }
        let table = self.chord_table(defaults);
        let mut seq = self.chord_wait.take().map(|w| w.0).unwrap_or_default();
        let waiting = !seq.is_empty();
        seq.push(*k);
        let longer = table.iter().any(|(s, _)| s.len() > seq.len() && starts(s, &seq));
        let exact = table.iter().rev().find(|(s, _)| s.len() == seq.len() && starts(s, &seq)).map(|(_, c)| c.clone());
        if longer {
            self.chord_wait = Some((seq.clone(), Instant::now()));
            self.message = Some((format!("({}) was pressed. Waiting for the next key of the chord…", seq_name(&seq)), Instant::now()));
            return true;
        }
        if let Some(cmd) = exact {
            if waiting {
                self.message = None;
            }
            self.run_command(&cmd);
            return true;
        }
        if waiting {
            // (Esc: never mind.)
            if k.is(Key::Esc, Mods::NONE) {
                self.message = None;
                return true;
            }
            self.chord_fallback(seq);
            return true;
        }
        // (A default key you took away: nothing.)
        self.user_keys.iter().any(|(key, c)| c.starts_with('-') && parse_seq(key).is_some_and(|s| s.len() == 1 && s[0].same_chord(k)))
    }

    /// The command a first key has of its own (Ctrl+K: Inline AI) — only
    /// for a key that starts a default chord: a chord of yours that turns
    /// out a typo is just said, never its first key's command (Ctrl+Q's).
    fn own_command(&mut self, k: &KeyEvent) -> Option<String> {
        if !DEFAULT_CHORDS.iter().any(|(keys, _)| parse_seq(keys).is_some_and(|s| s[0].same_chord(k))) {
            return None;
        }
        self.default_keys();
        self.key_defaults.iter().find(|(_, keys)| parse_seq(keys).is_some_and(|s| s.len() == 1 && s[0].same_chord(k))).map(|(c, _)| c.clone())
    }

    /// Keys that turned out no chord: the first's own command and the rest
    /// typed on (Ctrl+K then typing: Inline AI with the text); else said.
    fn chord_fallback(&mut self, seq: Vec<KeyEvent>) {
        self.message = None;
        let Some(cmd) = self.own_command(&seq[0]) else {
            self.say(format!("The key combination ({}) is not a command.", seq_name(&seq)));
            return;
        };
        self.run_command(&cmd);
        self.chord_off = true;
        for k in &seq[1..] {
            <Self as turbine_ui::App>::event(self, Event::Key(*k));
        }
        self.chord_off = false;
    }

    /// Each tick: a first key with a command of its own, left waiting a
    /// moment, is that command.
    pub(super) fn chord_tick(&mut self) {
        let Some((seq, at)) = &self.chord_wait else { return };
        if seq.len() != 1 || at.elapsed() < CHORD_PAUSE {
            return;
        }
        let first = seq[0];
        if self.own_command(&first).is_some() {
            self.chord_wait = None;
            self.chord_fallback(vec![first]);
        }
    }

    /// Bind `cmd` to `key` ("" takes its key away; None: back to the default).
    pub(super) fn set_user_key(&mut self, cmd: &str, key: Option<&str>) {
        let d = self.default_keys().get(cmd).cloned().unwrap_or_default();
        self.user_keys.retain(|(_, c)| c != cmd && c.strip_prefix('-') != Some(cmd));
        if let Some(key) = key {
            if key != d {
                if !d.is_empty() {
                    self.user_keys.push((d, format!("-{cmd}")));
                }
                if !key.is_empty() {
                    self.user_keys.push((key.to_string(), cmd.to_string()));
                }
            }
        }
        self.apply_user_keys();
        self.save_user_keys();
        self.refresh_keys_editor();
    }

    pub(super) fn open_keys_editor(&mut self) {
        let mut ed = KeysEditor { input: LineInput::default(), list: ListView::new(), rows: Vec::new(), shown: Vec::new(), capture: None, rect: Rect::default() };
        let mut seen = HashSet::new();
        for it in self.palette_commands() {
            let Pick::Command(cmd) = it.pick else { continue };
            if cmd.is_empty() || !seen.insert(cmd.clone()) {
                continue;
            }
            ed.rows.push(KRow { label: it.label, cmd, key: String::new(), source: "" });
        }
        ed.rows.sort_by(|a, b| a.label.cmp(&b.label));
        self.keys_ed = Some(ed);
        self.refresh_keys_editor();
    }

    /// The rows' keys as they are, filtered by the search.
    fn refresh_keys_editor(&mut self) {
        let Some(mut ed) = self.keys_ed.take() else { return };
        for r in &mut ed.rows {
            let (k, src) = self.key_for(&r.cmd);
            r.key = k;
            r.source = src;
        }
        let q = ed.input.text.to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        ed.shown = (0..ed.rows.len())
            .filter(|&i| {
                let r = &ed.rows[i];
                let hay = format!("{} {} {}", r.label.to_lowercase(), r.cmd.to_lowercase(), r.key.to_lowercase());
                words.iter().all(|w| hay.contains(w))
            })
            .collect();
        let lw = ed.shown.iter().map(|&i| str_width(&ed.rows[i].label)).max().unwrap_or(10).min(56);
        let rows: Vec<Row> = ed
            .shown
            .iter()
            .map(|&i| {
                let r = &ed.rows[i];
                let pad = lw.saturating_sub(str_width(&r.label));
                Row::new(format!("{}{}  {}", r.label, " ".repeat(pad), if r.key.is_empty() { "—".to_string() } else { r.key.clone() })).detail(r.source.to_string())
            })
            .collect();
        let sel = ed.list.selected;
        ed.list.set_rows(rows);
        ed.list.select(sel.min(ed.shown.len().saturating_sub(1)));
        self.keys_ed = Some(ed);
    }

    /// The editor's keys (all of them while it's open).
    pub(super) fn keys_editor_key(&mut self, k: &KeyEvent) -> bool {
        let Some(ed) = &mut self.keys_ed else { return false };
        // Recording: any chord; Enter keeps it, Esc gives up.
        // (As many steps as you like: each key pressed one more.)
        if let Some((row, got)) = &mut ed.capture {
            if k.is(Key::Esc, Mods::NONE) {
                ed.capture = None;
            } else if k.is(Key::Enter, Mods::NONE) {
                let (row, got) = (*row, std::mem::take(got));
                ed.capture = None;
                if let (false, Some(r)) = (got.is_empty(), ed.rows.get(row)) {
                    let cmd = r.cmd.clone();
                    self.set_user_key(&cmd, Some(&seq_name(&got)));
                }
            } else {
                got.push(*k);
            }
            return true;
        }
        let chosen = ed.shown.get(ed.list.selected).copied();
        if k.is(Key::Esc, Mods::NONE) {
            if ed.input.text.is_empty() {
                self.keys_ed = None;
            } else {
                ed.input.set("");
                self.refresh_keys_editor();
            }
        } else if k.is(Key::Enter, Mods::NONE) {
            if let Some(i) = chosen {
                ed.capture = Some((i, Vec::new()));
            }
        } else if k.is(Key::Delete, Mods::NONE) {
            if let Some(cmd) = chosen.map(|i| ed.rows[i].cmd.clone()) {
                self.set_user_key(&cmd, Some(""));
            }
        } else if k.is_ctrl('r') {
            if let Some(cmd) = chosen.map(|i| ed.rows[i].cmd.clone()) {
                self.set_user_key(&cmd, None);
            }
        } else if matches!(k.key, Key::Up | Key::Down | Key::PageUp | Key::PageDown) || (k.mods == Mods::CTRL && matches!(k.key, Key::Home | Key::End)) {
            ed.list.key(k);
        } else if ed.input.key(k) {
            ed.list.select(0);
            self.refresh_keys_editor();
        }
        true
    }

    pub(super) fn keys_editor_mouse(&mut self, m: &MouseEvent) -> bool {
        let Some(ed) = &mut self.keys_ed else { return false };
        if ed.capture.is_some() {
            return true;
        }
        if !ed.rect.contains(m.pos) {
            if matches!(m.kind, MouseKind::Down(_)) {
                self.keys_ed = None;
            }
            return true;
        }
        if let turbine_ui::list::ListOut::Activated(i) = ed.list.mouse(m) {
            if let Some(&row) = ed.shown.get(i) {
                ed.capture = Some((row, Vec::new()));
            }
        }
        true
    }

    /// The editor: a big box over the middle; the recording box over it.
    pub(super) fn draw_keys_editor(&mut self, c: &mut Canvas, theme: &Theme) {
        let (sw, sh) = self.size;
        let Some(ed) = &mut self.keys_ed else { return };
        let s = &theme.scheme;
        let w = (sw - 6).clamp(20.min(sw), 110);
        let h = (sh - 4).clamp(8.min(sh), 40);
        let r = Rect::new((sw - w) / 2, (sh - h) / 2, w, h);
        ed.rect = r;
        if theme.style.shadows {
            c.shadow(r, s.shadow);
        }
        c.fill(r, " ", s.dialog);
        turbine_ui::frame::draw_frame(c, r, theme.style.dialog_frame, s.dialog_frame);
        turbine_ui::frame::draw_title(c, r, "Keyboard Shortcuts", s.dialog_title);
        let inner = r.inset(1);
        ed.input.draw(c, Rect::new(inner.x + 1, inner.y, inner.w - 2, 1), theme, ed.capture.is_none(), "Search keybindings (command, name or key)");
        let help = "Enter: change   Del: remove   Ctrl+R: reset   Esc: close";
        c.print(inner.x + 1, inner.bottom() - 1, help, Style { fg: s.menu_disabled.fg, ..s.dialog });
        let lr = Rect::new(inner.x, inner.y + 2, inner.w, (inner.h - 3).max(1));
        ed.list.draw(c, lr, theme, ed.capture.is_none());
        if let Some((row, got)) = &ed.capture {
            let label = ed.rows.get(*row).map(|r| r.label.clone()).unwrap_or_default();
            let chord = seq_name(got);
            // (What else the keys are bound to, or start.)
            let also = (!got.is_empty())
                .then(|| {
                    ed.rows.iter().find(|x| !x.key.is_empty() && x.label != label && parse_seq(&x.key).is_some_and(|s| starts(&s, got) || starts(got, &s))).map(|x| format!("{} ({})", x.label, x.key))
                })
                .flatten();
            let bw = (w - 10).clamp(20.min(w), 70);
            let br = Rect::new((sw - bw) / 2, sh / 2 - 3, bw, 7);
            c.fill(br, " ", s.menu);
            turbine_ui::frame::draw_frame(c, br, theme.style.menu_frame, s.menu);
            c.print(br.x + 2, br.y + 1, &label, Style { attrs: turbine_ui::theme::Attrs { bold: true, ..s.menu.attrs }, ..s.menu });
            c.print(br.x + 2, br.y + 2, "Press the keys you want, one step or several, then Enter (Esc: cancel)", s.menu_disabled);
            let shown = if chord.is_empty() { "…".to_string() } else { chord };
            c.print(br.x + 2, br.y + 4, &shown, s.input);
            if let Some(a) = also {
                c.print(br.x + 2, br.y + 5, &format!("Also: {a}"), Style { fg: vga::YELLOW, ..s.menu });
            }
        }
    }
}

pub(super) struct KRow {
    pub label: String,
    pub cmd: String,
    pub key: String,
    pub source: &'static str,
}

pub(super) struct KeysEditor {
    pub input: LineInput,
    pub list: ListView,
    pub rows: Vec<KRow>,
    /// The rows the search keeps (indices into `rows`).
    pub shown: Vec<usize>,
    /// Recording a key for a row: what's been pressed.
    pub capture: Option<(usize, Vec<KeyEvent>)>,
    rect: Rect,
}
