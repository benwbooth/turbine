//! Keymaps beyond the DOS one: VS Code's and Emacs's (Options > Keymap,
//! the Settings page, or `--keymap vscode` / `--keymap emacs`).
//!
//! Emacs's works in the editors (a terminal, a side bar or a dialog keeps
//! its own keys): C-f/C-b/C-n/C-p/C-a/C-e and M-f/M-b/C-v/M-v/M-</M->
//! move; C-SPC sets the mark and moving then grows the region; C-w kills
//! it, M-w copies it, C-y yanks; C-k kills to the end of the line (kills in
//! a row gather); C-d, M-d and M-DEL delete; C-/ undoes; C-s and C-r find;
//! M-% replaces; M-x is the command palette; M-g g goes to a line; C-x C-s
//! saves, C-x C-f opens, C-x k closes, C-x 2/3/1/0/o split and move
//! between groups, C-x h selects all, C-x C-c quits; C-g cancels. F10
//! still opens the menus (Alt+letters are Emacs's). It's Cursor's: VS Code's keys with
//! Cursor's AI keys (Ctrl+L chat, Ctrl+K inline edit, Ctrl+I agent).
//!
//! Most keys are the same in both (Ctrl+P, Ctrl+Shift+P, Ctrl+D, Alt+Up,
//! F12...). Where the DOS keymap has Borland's F-keys, VS Code's go first:
//! F2 renames, F3 finds the next, F5 debugs, F9 sets a breakpoint, F10 and
//! F11 step. The menus and the status bar show the keymap's keys; keys of
//! your own (Keyboard Shortcuts) come before either.

use super::*;

/// VS Code's keys where they differ from the DOS keymap's: (key, command).
/// An empty command keeps a DOS-only key from doing its DOS thing.
const VSCODE_KEYS: &[(&str, &str)] = &[
    ("F1", "view.palette"),
    ("F2", "edit.rename"),
    ("F3", "search.again"),
    ("Shift+F3", "search.prev"),
    ("F4", ""),
    ("Shift+F5", "run.reset"),
    ("F7", ""),
    ("F8", "go.next_problem"),
    ("Shift+F8", "go.prev_problem"),
    ("F9", "run.breakpoint"),
    ("Ctrl+F9", ""),
    ("Alt+F9", ""),
    ("F10", "run.step_over"),
    ("Shift+F11", "run.step_out"),
    ("Ctrl+F2", "selection.all_matches"),
    ("Ctrl+F4", "window.close"),
    ("Ctrl+F7", ""),
    ("Ctrl+F3", ""),
    ("Ctrl+Shift+K", "edit.delete_line"),
    ("Ctrl+Enter", "edit.insert_line_below"),
    ("Ctrl+Shift+Enter", "edit.insert_line_above"),
    ("Ctrl+]", "edit.indent"),
    ("Ctrl+[", "edit.outdent"),
    ("Ctrl+Shift+T", "editor.reopen"),
];

/// How the menus label commands in VS Code's keymap (an empty label: no
/// key there).
const VSCODE_LABELS: &[(&str, &str)] = &[
    ("file.save", "Ctrl+S"),
    ("file.open", "Ctrl+O"),
    ("window.close", "Ctrl+W"),
    ("window.zoom", ""),
    ("window.next", ""),
    ("window.prev", ""),
    ("window.list", ""),
    ("app.quit", "Ctrl+Q"),
    ("help.contents", ""),
    ("help.index", ""),
    ("help.topic", ""),
    ("view.palette", "Ctrl+Shift+P"),
    ("edit.rename", "F2"),
    ("search.again", "F3"),
    ("search.prev", "Shift+F3"),
    ("build.make", ""),
    ("build.compile", ""),
    ("run.run", "F5"),
    ("run.debug", "F5"),
    ("run.reset", "Shift+F5"),
    ("run.pause", "F6"),
    ("run.to_cursor", ""),
    ("run.step_into", "F11"),
    ("run.step_over", "F10"),
    ("run.step_out", "Shift+F11"),
    ("run.breakpoint", "F9"),
    ("run.watch", ""),
    ("run.evaluate", ""),
    ("run.stack", ""),
    ("run.bp_condition", ""),
    ("go.next_problem", "F8"),
    ("go.prev_problem", "Shift+F8"),
    ("edit.delete_line", "Ctrl+Shift+K"),
    ("edit.insert_line_below", "Ctrl+Enter"),
    ("edit.insert_line_above", "Ctrl+Shift+Enter"),
    ("edit.indent", "Ctrl+]"),
    ("edit.outdent", "Ctrl+["),
    ("view.full_screen", "F11"),
];

/// How the menus label commands in Emacs's keymap.
const EMACS_LABELS: &[(&str, &str)] = &[
    ("file.save", "Ctrl+X Ctrl+S"),
    ("file.save_as", "Ctrl+X Ctrl+W"),
    ("file.open", "Ctrl+X Ctrl+F"),
    ("file.open_folder", "Ctrl+X D"),
    ("file.new", ""),
    ("window.close", "Ctrl+X K"),
    ("window.list", "Ctrl+X B"),
    ("window.next", "Ctrl+X O"),
    ("window.zoom", ""),
    ("app.quit", "Ctrl+X Ctrl+C"),
    ("edit.undo", "Ctrl+/"),
    ("edit.redo", ""),
    ("edit.cut", "Ctrl+W"),
    ("edit.copy", "Alt+W"),
    ("edit.paste", "Ctrl+Y"),
    ("edit.select_all", "Ctrl+X H"),
    ("edit.comment", "Alt+;"),
    ("search.find", "Ctrl+S"),
    ("search.again", "Ctrl+S"),
    ("search.prev", "Ctrl+R"),
    ("search.replace", "Alt+%"),
    ("search.goto", "Alt+G G"),
    ("view.palette", "Alt+X"),
    ("view.split_down", "Ctrl+X 2"),
    ("view.split_right", "Ctrl+X 3"),
    ("view.single_group", "Ctrl+X 1"),
    ("view.close_group", "Ctrl+X 0"),
    ("view.sidebar", ""),
    ("go.file", ""),
    ("ai.chat", ""),
    ("ai.inline", ""),
];

/// Emacs's keymap's state.
#[derive(Default)]
pub(super) struct Emacs {
    /// A prefix key typed (C-x, M-g), waiting for the next.
    prefix: Option<&'static str>,
    /// The mark set: moving grows the region.
    pub mark: bool,
    /// The last key was a kill (C-k kills in a row gather).
    last_kill: bool,
}

impl Workbench {
    /// Emacs's keys in an editor. True when it was one of them.
    pub(super) fn emacs_key(&mut self, k: &KeyEvent) -> bool {
        if self.keymap != Keymap::Emacs || k.kind != KeyKind::Press {
            return false;
        }
        let is = |s: &str| KeyEvent::parse(s).is_some_and(|e| e.same_chord(k));
        // (Alt with a shifted character: M-< M-> M-%, however it arrives.)
        let alt_char = |c: char| k.mods.alt && !k.mods.ctrl && k.key == Key::Char(c);
        // While finding: C-s and C-r go on, C-g stops.
        if self.shell.focus == Focus::Find {
            if is("Ctrl+S") {
                self.run_command("search.again");
                return true;
            }
            if is("Ctrl+R") {
                self.run_command("search.prev");
                return true;
            }
            if is("Ctrl+G") {
                self.key_inner(KeyEvent::new(Key::Esc, Mods::NONE));
                return true;
            }
            return false;
        }
        let editing = self.shell.focus == Focus::Editors && self.windows.last().is_some_and(|w| w.term.is_none() && (w.special.is_none() || w.special == Some("immediate")) && w.vim.is_none());
        if !editing {
            self.emacs.prefix = None;
            return false;
        }
        let was_kill = std::mem::take(&mut self.emacs.last_kill);
        // A prefix's second key.
        if let Some(p) = self.emacs.prefix.take() {
            self.message = None;
            let cmd = match p {
                "C-x" => [
                    ("Ctrl+S", "file.save"),
                    ("Ctrl+W", "file.save_as"),
                    ("Ctrl+F", "file.open"),
                    ("Ctrl+C", "app.quit"),
                    ("Ctrl+B", "window.list"),
                    ("K", "window.close"),
                    ("B", "window.list"),
                    ("O", "window.next"),
                    ("H", "edit.select_all"),
                    ("U", "edit.undo"),
                    ("D", "file.open_folder"),
                    ("2", "view.split_down"),
                    ("3", "view.split_right"),
                    ("1", "view.single_group"),
                    ("0", "view.close_group"),
                    ("Ctrl+X", "emacs.exchange"),
                ]
                .iter()
                .find(|(key, _)| is(key))
                .map(|(_, c)| *c),
                _ => (is("G") || is("Alt+G")).then_some("search.goto"),
            };
            match cmd {
                Some("emacs.exchange") => {
                    if let Some(w) = self.windows.last_mut() {
                        if let Some(a) = w.ed.anchor {
                            w.ed.anchor = Some(w.ed.cursor);
                            w.ed.cursor = a;
                            self.emacs.mark = true;
                        }
                    }
                }
                Some(c) => self.run_command(c),
                None if is("Ctrl+G") => self.say("Quit"),
                None => self.say(format!("{p} {} is undefined", k.name())),
            }
            return true;
        }
        if is("Ctrl+X") {
            self.emacs.prefix = Some("C-x");
            self.message = Some(("C-x-".into(), Instant::now()));
            return true;
        }
        if is("Alt+G") {
            self.emacs.prefix = Some("M-g");
            self.message = Some(("M-g-".into(), Instant::now()));
            return true;
        }
        let mark = self.emacs.mark && self.windows.last().is_some_and(|w| w.ed.anchor.is_some());
        let shift = |m: Mods| Mods { shift: mark, ..m };
        // Moving (the region grows while the mark is set).
        let moves: [(&str, Key, Mods); 8] = [
            ("Ctrl+F", Key::Right, Mods::NONE),
            ("Ctrl+B", Key::Left, Mods::NONE),
            ("Ctrl+N", Key::Down, Mods::NONE),
            ("Ctrl+P", Key::Up, Mods::NONE),
            ("Alt+F", Key::Right, Mods::CTRL),
            ("Alt+B", Key::Left, Mods::CTRL),
            ("Ctrl+V", Key::PageDown, Mods::NONE),
            ("Alt+V", Key::PageUp, Mods::NONE),
        ];
        if let Some((_, key, m)) = moves.iter().find(|(s, ..)| is(s)) {
            self.emacs_ed(*key, shift(*m));
            return true;
        }
        if is("Ctrl+A") || is("Ctrl+E") {
            // (Line's start and end: Emacs's, not Home's indent first.)
            let end = is("Ctrl+E");
            let w = self.windows.last_mut().unwrap();
            let (line, _) = w.ed.cursor_line_col();
            let start = w.ed.doc.rope.line_to_char(line);
            let to = if end { start + w.ed.doc.line(line).chars().count() } else { start };
            if mark && w.ed.anchor.is_none() {
                w.ed.anchor = Some(w.ed.cursor);
            }
            if !mark {
                w.ed.anchor = None;
            }
            w.ed.cursor = to;
            return true;
        }
        if alt_char('<') || alt_char('>') {
            self.emacs_ed(if alt_char('<') { Key::Home } else { Key::End }, shift(Mods::CTRL));
            return true;
        }
        // The mark, and C-g.
        if is("Ctrl+Space") || is("Ctrl+@") || (k.mods.ctrl && k.key == Key::Char(' ')) {
            let w = self.windows.last_mut().unwrap();
            w.ed.anchor = Some(w.ed.cursor);
            self.emacs.mark = true;
            self.say("Mark set");
            return true;
        }
        if is("Ctrl+G") {
            self.emacs.mark = false;
            if let Some(w) = self.windows.last_mut() {
                w.ed.anchor = None;
            }
            self.say("Quit");
            return true;
        }
        // Killing and yanking (the kill ring is the clipboard).
        if is("Ctrl+K") {
            let w = self.windows.last_mut().unwrap();
            let (line, _) = w.ed.cursor_line_col();
            let end = w.ed.doc.rope.line_to_char(line) + w.ed.doc.line(line).chars().count();
            let to = if w.ed.cursor >= end { (end + 1).min(w.ed.doc.rope.len_chars()) } else { end };
            if to > w.ed.cursor {
                let text = w.ed.doc.rope.slice(w.ed.cursor..to).to_string();
                let at = w.ed.cursor;
                w.ed.doc.remove(at, to, at);
                w.ed.anchor = None;
                let all = if was_kill { format!("{}{text}", self.clipboard) } else { text };
                self.copy(all);
            }
            self.emacs.mark = false;
            self.emacs.last_kill = true;
            return true;
        }
        if is("Alt+D") || is("Alt+Backspace") {
            let fwd = is("Alt+D");
            let w = self.windows.last_mut().unwrap();
            w.ed.anchor = Some(w.ed.cursor);
            self.emacs_ed(if fwd { Key::Right } else { Key::Left }, Mods { ctrl: true, shift: true, ..Mods::NONE });
            let w = self.windows.last_mut().unwrap();
            if let Some(text) = w.ed.selected_text() {
                w.ed.delete_selection();
                let all = if was_kill { if fwd { format!("{}{text}", self.clipboard) } else { format!("{text}{}", self.clipboard) } } else { text };
                self.copy(all);
            }
            self.emacs.mark = false;
            self.emacs.last_kill = true;
            return true;
        }
        let simple: [(&str, Key, Mods); 6] = [
            ("Ctrl+D", Key::Delete, Mods::NONE),
            ("Ctrl+W", Key::Char('x'), Mods::CTRL),
            ("Alt+W", Key::Char('c'), Mods::CTRL),
            ("Ctrl+Y", Key::Char('v'), Mods::CTRL),
            ("Ctrl+/", Key::Char('z'), Mods::CTRL),
            ("Ctrl+_", Key::Char('z'), Mods::CTRL),
        ];
        if let Some((s, key, m)) = simple.iter().find(|(s, ..)| is(s)) {
            self.emacs_ed(*key, *m);
            if *s == "Alt+W" || *s == "Ctrl+W" || *s == "Ctrl+Y" {
                if let Some(w) = self.windows.last_mut() {
                    if *s == "Alt+W" {
                        w.ed.anchor = None;
                    }
                }
                self.emacs.mark = false;
            }
            return true;
        }
        // Commands.
        let cmd = if is("Ctrl+S") {
            Some("search.find")
        } else if is("Ctrl+R") {
            Some("search.find")
        } else if alt_char('%') || is("Alt+%") {
            Some("search.replace")
        } else if is("Alt+X") {
            Some("view.palette")
        } else if is("Alt+;") {
            Some("edit.comment")
        } else {
            None
        };
        if let Some(c) = cmd {
            self.emacs.mark = false;
            self.run_command(c);
            return true;
        }
        let w = self.windows.last_mut().unwrap();
        if is("Ctrl+O") {
            // (A line opened after the cursor, which stays.)
            let at = w.ed.cursor;
            w.ed.doc.insert(at, "\n", at);
            w.ed.cursor = at;
            w.ed.anchor = None;
            return true;
        }
        if is("Ctrl+T") {
            // (The characters either side swapped, the cursor past them.)
            let n = w.ed.doc.rope.len_chars();
            let at = w.ed.cursor;
            if at > 0 && n >= 2 {
                let at = if at >= n || w.ed.doc.rope.char(at) == '\n' { at - 1 } else { at };
                if at > 0 {
                    let (a, b) = (w.ed.doc.rope.char(at - 1), w.ed.doc.rope.char(at));
                    w.ed.doc.replace(at - 1, at + 1, &format!("{b}{a}"), at);
                    w.ed.cursor = at + 1;
                    w.ed.anchor = None;
                }
            }
            return true;
        }
        if is("Ctrl+L") {
            // (The cursor's line to the middle.)
            let h = w.win.inner().h.max(1) as usize;
            let (line, _) = w.ed.cursor_line_col();
            w.ed.scroll_y = line.saturating_sub(h / 2);
            return true;
        }
        // Typing with the mark set: it goes, the text isn't replaced.
        if self.emacs.mark && matches!(k.key, Key::Char(_)) && !k.mods.ctrl && !k.mods.alt {
            w.ed.anchor = None;
            self.emacs.mark = false;
        }
        false
    }

    /// A key to the front editor as its own (Emacs's keys done with the
    /// editor's).
    fn emacs_ed(&mut self, key: Key, mods: Mods) {
        let before = self.clipboard.clone();
        let mut clip = std::mem::take(&mut self.clipboard);
        if let Some(w) = self.windows.last_mut() {
            w.ed.handle_key(&KeyEvent::new(key, mods), &mut clip);
        }
        if clip != before {
            self.copy(clip);
        } else {
            self.clipboard = clip;
        }
    }

    /// VS Code's command for a key (Some(""): swallowed), None for one the
    /// DOS keymap's handling has the same.
    pub(super) fn vscode_key(&self, k: &KeyEvent) -> Option<&'static str> {
        let debugging = self.debug.is_some();
        // (F5 starts or goes on; F6 pauses, F11 steps into while debugging,
        // else F11 is full screen.)
        if k.is(Key::F(5), Mods::NONE) {
            return Some(if debugging { "run.run" } else { "run.debug" });
        }
        if k.is(Key::F(6), Mods::NONE) {
            return Some(if debugging { "run.pause" } else { "" });
        }
        if k.is(Key::F(11), Mods::NONE) {
            return Some(if debugging { "run.step_into" } else { "view.full_screen" });
        }
        VSCODE_KEYS.iter().find(|(keys, _)| KeyEvent::parse(keys).is_some_and(|e| e.same_chord(k))).map(|(_, c)| *c)
    }

    /// The DOS keymap's labels, noted once: the menus' as built, before
    /// any keys of yours are put on them.
    pub(super) fn note_dos_keys(&mut self) {
        if !self.dos_keys.is_empty() {
            return;
        }
        fn note(items: &[turbine_ui::menu::MenuItem], out: &mut HashMap<String, String>) {
            for it in items {
                if !it.command.is_empty() {
                    out.entry(it.command.clone()).or_insert_with(|| it.shortcut.clone());
                }
                note(&it.submenu, out);
            }
        }
        let mut m = HashMap::new();
        for menu in &self.menubar.menus {
            note(&menu.items, &mut m);
        }
        m.insert(String::new(), String::new());
        self.dos_keys = m;
    }

    /// The menus, the keyboard shortcuts' defaults and the status bar as
    /// the keymap has them (yours still over them).
    pub(super) fn relabel_for_keymap(&mut self) {
        self.note_dos_keys();
        let vscode = self.keymap == Keymap::VsCode;
        let labels: HashMap<&str, &str> = match self.keymap {
            Keymap::VsCode => VSCODE_LABELS.iter().copied().collect(),
            Keymap::Emacs => EMACS_LABELS.iter().copied().collect(),
            _ => HashMap::new(),
        };
        fn walk(items: &mut [turbine_ui::menu::MenuItem], dos: &HashMap<String, String>, labels: &HashMap<&str, &str>) {
            for it in items {
                if let Some(l) = labels.get(it.command.as_str()) {
                    it.shortcut = l.to_string();
                } else if let Some(d) = dos.get(&it.command) {
                    it.shortcut = d.clone();
                }
                walk(&mut it.submenu, dos, labels);
            }
        }
        for m in &mut self.menubar.menus {
            walk(&mut m.items, &self.dos_keys, &labels);
        }
        // (The defaults asked for again: these labels; yours over them.)
        self.key_defaults.clear();
        self.apply_user_keys();
        self.status.items = if self.keymap == Keymap::Emacs {
            vec![
                StatusItem::new("Alt+X", "Commands", "view.palette"),
                StatusItem::new("C-x C-s", "Save", "file.save"),
                StatusItem::new("C-x C-f", "Open", "file.open"),
                StatusItem::new("C-x k", "Close", "window.close"),
                StatusItem::new("F10", "Menu", "menu"),
            ]
        } else if vscode {
            vec![
                StatusItem::new("F1", "Commands", "view.palette"),
                StatusItem::new("Ctrl+S", "Save", "file.save"),
                StatusItem::new("Ctrl+P", "Open", "go.file"),
                StatusItem::new("Ctrl+W", "Close", "window.close"),
                StatusItem::new("F5", "Debug", "run.debug"),
                StatusItem::new("Ctrl+`", "Terminal", "view.terminal"),
            ]
        } else {
            vec![
                StatusItem::new("F1", "Help", "help.contents"),
                StatusItem::new("F2", "Save", "file.save"),
                StatusItem::new("F3", "Open", "file.open"),
                StatusItem::new("Alt+F3", "Close", "window.close"),
                StatusItem::new("F5", "Zoom", "window.zoom"),
                StatusItem::new("F6", "Next", "window.next"),
                StatusItem::new("F10", "Menu", "menu"),
            ]
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_vscode_key_parses() {
        for (k, _) in VSCODE_KEYS {
            assert!(KeyEvent::parse(k).is_some(), "{k}");
        }
        for (_, k) in VSCODE_LABELS.iter().chain(EMACS_LABELS).filter(|(_, k)| !k.is_empty()) {
            assert!(k.split(' ').all(|s| KeyEvent::parse(s).is_some()), "{k}");
        }
    }
}
