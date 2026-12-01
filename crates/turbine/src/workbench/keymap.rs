//! Keymaps beyond the DOS one: VS Code's (Options > Keymap, the Settings
//! page, or `--keymap vscode`). It's Cursor's: VS Code's keys with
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

impl Workbench {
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
        let labels: HashMap<&str, &str> = if vscode { VSCODE_LABELS.iter().copied().collect() } else { HashMap::new() };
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
        self.status.items = if vscode {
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
        for (_, k) in VSCODE_LABELS.iter().filter(|(_, k)| !k.is_empty()) {
            assert!(KeyEvent::parse(k).is_some(), "{k}");
        }
    }
}
