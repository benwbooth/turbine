//! VS Code's editor tabs: a right-click menu on a tab (Close, Close
//! Others, Close to the Right, Close Saved, Close All, Pin, Copy Path,
//! Reveal in Explorer, Split Right), a middle-click closes, pinned tabs
//! lead their group and aren't closed in bulk, Reopen Closed Editor
//! (Ctrl+Shift+T), and switching editors (Ctrl+Tab the one used before,
//! Ctrl+PageDown and PageUp the next and previous tab).

use super::*;
use crate::dock::Tab;

impl Workbench {
    /// The tab under a right-click: its menu.
    pub(super) fn tab_context_open(&mut self, id: u32, p: Point) {
        self.tab_target = Some(id);
        let pinned = self.pinned.contains(&id);
        let has_path = self.windows.iter().find(|w| w.win.id == id).is_some_and(|w| w.ed.doc.path.is_some());
        let mut items: Vec<(&str, &str, &'static str)> = vec![
            ("Close", "Ctrl+Shift+W", "tab.close"),
            ("Close Others", "", "tab.close_others"),
            ("Close to the Right", "", "tab.close_right"),
            ("Close Saved", "", "tab.close_saved"),
            ("Close All", "Ctrl+K Ctrl+W", "tab.close_all"),
            ("Save All", "Ctrl+Alt+S", "file.save_all"),
        ];
        items.push(if pinned { ("Unpin", "", "tab.pin") } else { ("Pin", "", "tab.pin") });
        if has_path {
            items.push(("Open", "", "tab.open_external"));
            items.push(("Open With...", "", "tab.open_with"));
            items.push(("Copy Path", "", "tab.copy_path"));
            items.push(("Copy Relative Path", "", "tab.copy_relative"));
            items.push(("Reveal in Explorer View", "", "tab.reveal"));
        }
        items.push(("Split Right", "", "tab.split_right"));
        items.push(("Reopen Closed Editor", "Ctrl+Shift+T", "editor.reopen"));
        let mut popup = ListPopup::new(items.iter().map(|(l, k, _)| (l.to_string(), k.to_string())).collect());
        popup.max_rows = 16;
        popup.place(p, self.screen());
        self.ed_menu = Some((popup, p, items.iter().map(|i| i.2).collect()));
    }

    /// The group a window's tab is in.
    fn group_of_window(&self, id: u32) -> u32 {
        self.groups.of.get(&id).copied().unwrap_or(self.groups.active)
    }

    /// Close these windows; clean ones close at once, unsaved ones prompt
    /// Save All / Don't Save / Cancel (as VS Code does).
    pub(super) fn close_windows(&mut self, ids: &[u32]) {
        let dirty_ids: Vec<u32> = ids
            .iter()
            .copied()
            .filter(|id| self.windows.iter().any(|w| w.win.id == *id && w.ed.doc.dirty))
            .collect();
        let gone: HashSet<u32> = ids
            .iter()
            .copied()
            .filter(|id| !dirty_ids.contains(id))
            .collect();
        self.windows.retain(|w| !gone.contains(&w.win.id));
        for id in &gone {
            self.pinned.remove(id);
        }
        self.renumber();
        if !dirty_ids.is_empty() {
            self.unsaved_many_dialog(&dirty_ids);
        }
    }

    /// Commands about tabs and switching editors (true: it was one).
    pub(super) fn tab_command(&mut self, cmd: &str) -> bool {
        let target = self.tab_target.take().or_else(|| self.editor_index().map(|i| self.windows[i].win.id));
        match cmd {
            "tab.close" => {
                if let Some(id) = target {
                    self.activate_pane(id);
                    self.run_command("window.close");
                }
            }
            "tab.close_others" | "tab.close_right" | "tab.close_saved" | "tab.close_all" => {
                let Some(id) = target else { return true };
                let ids = self.group_windows(self.group_of_window(id));
                let at = ids.iter().position(|x| *x == id).unwrap_or(0);
                let pick: Vec<u32> = ids
                    .iter()
                    .enumerate()
                    .filter(|(k, x)| match cmd {
                        "tab.close_others" => **x != id,
                        "tab.close_right" => *k > at,
                        "tab.close_saved" => self.windows.iter().any(|w| w.win.id == **x && !w.ed.doc.dirty),
                        _ => true,
                    })
                    // (Pinned tabs stay, as VS Code's do, unless closing all.)
                    .filter(|(_, x)| cmd == "tab.close_all" || !self.pinned.contains(x))
                    .map(|(_, x)| *x)
                    .collect();
                self.close_windows(&pick);
            }
            "tab.pin" => {
                if let Some(id) = target {
                    if !self.pinned.remove(&id) {
                        self.pinned.insert(id);
                        // (A preview tab is kept once pinned.)
                        if self.shell.preview_tab == Some(id) {
                            self.shell.preview_tab = None;
                        }
                    }
                    self.layout_dock();
                }
            }
            "tab.copy_path" | "tab.copy_relative" => {
                let path = target.and_then(|id| self.windows.iter().find(|w| w.win.id == id)).and_then(|w| w.ed.doc.path.clone());
                if let Some(p) = path {
                    let root = &self.shell.explorer.root;
                    let text = if cmd == "tab.copy_relative" { p.strip_prefix(root).unwrap_or(&p).display().to_string() } else { p.display().to_string() };
                    self.clipboard = text.clone();
                    self.say(format!("Copied {text}"));
                }
            }
            "tab.open_external" => {
                let path = target.and_then(|id| self.windows.iter().find(|w| w.win.id == id)).and_then(|w| w.ed.doc.path.clone());
                if let Some(p) = path {
                    self.open_external(&p);
                }
            }
            "tab.open_with" => {
                let path = target.and_then(|id| self.windows.iter().find(|w| w.win.id == id)).and_then(|w| w.ed.doc.path.clone());
                if let Some(p) = path {
                    self.open_with_dialog(&p);
                }
            }
            "tab.reveal" => {
                let path = target.and_then(|id| self.windows.iter().find(|w| w.win.id == id)).and_then(|w| w.ed.doc.path.clone());
                if let Some(p) = path {
                    if let Some(d) = p.parent() {
                        self.shell.explorer.expand_path(d);
                    }
                    self.show_tab(Tab::Explorer);
                }
            }
            "tab.split_right" => {
                if let Some(id) = target {
                    self.activate_pane(id);
                }
                self.run_command("view.split_right");
            }
            "editor.reopen" => {
                // (The last one closed that isn't open again.)
                while let Some((p, line)) = self.closed_files.pop() {
                    let open = self.windows.iter().any(|w| w.ed.doc.path.as_ref() == Some(&p));
                    if !open && (!turbine_host::fs::local() || p.exists()) {
                        self.goto_file(&p, Some(line), 0);
                        return true;
                    }
                }
                self.say("No closed editor to reopen");
            }
            "editor.next" | "editor.prev" => {
                // (In tab order, around the group.)
                let g = self.groups.active;
                let ids = self.group_windows(g);
                let front = self.group_front(g);
                if let Some(at) = front.and_then(|f| ids.iter().position(|x| *x == f)) {
                    let n = ids.len();
                    let to = if cmd == "editor.next" { (at + 1) % n } else { (at + n - 1) % n };
                    self.activate_pane(ids[to]);
                }
            }
            "editor.recent" => {
                // Ctrl+Tab: the editor used before this one (the windows are
                // in the order they were used).
                let g = self.groups.active;
                let mine: HashSet<u32> = self.group_windows(g).into_iter().collect();
                let used: Vec<u32> = self.windows.iter().rev().filter(|w| mine.contains(&w.win.id)).map(|w| w.win.id).collect();
                if let Some(&id) = used.get(1) {
                    self.activate_pane(id);
                }
            }
            _ => {
                if target.is_some() && cmd.starts_with("tab.") {
                    // (Not one of ours: put the target back.)
                }
                return false;
            }
        }
        true
    }

    /// After windows come and go: files no longer open are remembered,
    /// for Reopen Closed Editor.
    pub(super) fn note_closed(&mut self) {
        let now: Vec<(u32, PathBuf, usize)> = self
            .windows
            .iter()
            .filter(|w| w.special.is_none() && w.term.is_none() && w.dock.is_none())
            .filter_map(|w| w.ed.doc.path.clone().map(|p| (w.win.id, p, w.ed.cursor_line_col().0)))
            .collect();
        for (id, p, line) in std::mem::take(&mut self.open_files) {
            if !now.iter().any(|(i, q, _)| *i == id || *q == p) {
                self.closed_files.retain(|(q, _)| *q != p);
                self.closed_files.push((p, line));
                if self.closed_files.len() > 50 {
                    self.closed_files.remove(0);
                }
            }
        }
        self.pinned.retain(|id| now.iter().any(|(i, ..)| i == id) || self.windows.iter().any(|w| w.win.id == *id));
        self.open_files = now;
    }
}
