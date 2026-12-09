//! The Explorer's file operations, as in Cursor: New File, New Folder,
//! Rename, Delete (to the desktop's trash, never for good), Copy Path; from
//! a right-click menu, the buttons on the Explorer's top row, and keys (F2
//! renames, Delete deletes, Shift+F10 opens the menu). The
//! disk work runs on a worker thread.

use super::shell::Focus;
use super::*;
use crate::dock::Tab;
use std::sync::mpsc::channel;
use turbine_ui::popup::{ListPopup, PopupResult};

/// What a finished file operation did.
pub(super) enum Done {
    Created(PathBuf, bool),
    Renamed(PathBuf, PathBuf),
    Trashed(PathBuf),
    Failed(String),
}

/// The Explorer's right-click menu: the row it's for, and its items.
pub(super) struct ExMenu {
    pub popup: ListPopup,
    pub at: Point,
    pub row: usize,
    pub actions: Vec<&'static str>,
}

#[derive(Default)]
pub(super) struct ExOps {
    pub menu: Option<ExMenu>,
    pub rx: Option<std::sync::mpsc::Receiver<Done>>,
    pub tx: Option<Sender<Done>>,
    pub open_with_apps: Vec<crate::filekind::DesktopApp>,
}

/// The desktop trash (the freedesktop.org spec): `TURBINE_TRASH` for tests,
/// else $XDG_DATA_HOME/Trash.
fn trash_dir() -> Option<PathBuf> {
    if let Some(t) = std::env::var_os("TURBINE_TRASH") {
        return Some(PathBuf::from(t));
    }
    // (On another host: its own trash.)
    let host = turbine_host::current();
    if !host.files_local() {
        return Some(host.home().join(".local/share/Trash"));
    }
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(data.join("Trash"))
}

/// Move a file or folder into the trash (with its .trashinfo), so it can
/// be restored. Never deletes: a move across drives fails instead.
pub(super) fn trash(p: &Path) -> Result<(), String> {
    // (A Windows host: its Recycle Bin.)
    if turbine_host::current().is_windows() && std::env::var_os("TURBINE_TRASH").is_none() {
        return turbine_host::current().recycle(p).map_err(|e| e.to_string());
    }
    let dir = trash_dir().ok_or("no trash folder")?;
    let (files, info) = (dir.join("files"), dir.join("info"));
    turbine_host::fs::create_dir_all(&files).map_err(|e| e.to_string())?;
    turbine_host::fs::create_dir_all(&info).map_err(|e| e.to_string())?;
    let name = p.file_name().ok_or("no name")?.to_string_lossy().into_owned();
    let mut n = 0;
    let base = loop {
        let candidate = if n == 0 { name.clone() } else { format!("{name}.{n}") };
        if !turbine_host::fs::exists(files.join(&candidate)) && !turbine_host::fs::exists(info.join(format!("{candidate}.trashinfo"))) {
            break candidate;
        }
        n += 1;
    };
    let enc: String = p
        .display()
        .to_string()
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    // Local time as the trash spec wants it (strftime in process, no `date`).
    let now = {
        let t = unsafe { libc::time(std::ptr::null_mut()) };
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        unsafe { libc::localtime_r(&t, &mut tm) };
        let mut buf = [0u8; 32];
        let n = unsafe { libc::strftime(buf.as_mut_ptr().cast(), buf.len(), c"%Y-%m-%dT%H:%M:%S".as_ptr(), &tm) };
        String::from_utf8_lossy(&buf[..n]).into_owned()
    };
    turbine_host::fs::write(info.join(format!("{base}.trashinfo")), format!("[Trash Info]\nPath={enc}\nDeletionDate={now}\n")).map_err(|e| e.to_string())?;
    if let Err(e) = turbine_host::fs::rename(p, files.join(&base)) {
        let _ = turbine_host::fs::remove_file(info.join(format!("{base}.trashinfo")));
        return Err(if e.raw_os_error() == Some(18) { "it's on another drive than the trash".to_string() } else { e.to_string() });
    }
    Ok(())
}

impl Workbench {
    fn ex_send(&mut self, job: impl FnOnce() -> Done + Send + 'static) {
        if self.ex.tx.is_none() {
            let (tx, rx) = channel();
            self.ex.tx = Some(tx);
            self.ex.rx = Some(rx);
        }
        let tx = self.ex.tx.clone().unwrap();
        std::thread::spawn(move || {
            let _ = tx.send(job());
        });
    }

    /// The folder for new things: the selected folder, or the selected
    /// file's folder, or the project.
    fn ex_target_dir(&self, row: usize) -> PathBuf {
        if self.shell.explorer.is_up(row) {
            return self.shell.explorer.root.clone();
        }
        match self.shell.explorer.path_at(row) {
            Some((p, true)) => p.clone(),
            Some((p, false)) => p.parent().map(Path::to_path_buf).unwrap_or_else(|| self.shell.explorer.root.clone()),
            None => self.shell.explorer.root.clone(),
        }
    }

    pub(super) fn ex_command(&mut self, action: &str, row: usize) {
        let root = self.shell.explorer.root.clone();
        // (The ".." row is never renamed, deleted or made the root.)
        let path = self.shell.explorer.path_at(row).filter(|_| !self.shell.explorer.is_up(row)).map(|(p, _)| p.clone());
        // (Whether it's a folder, as listed: not asked of the disk again.)
        let is_dir = self.shell.explorer.path_at(row).is_some_and(|(_, d)| *d);
        let name_dialog = |kind: String, title: &str, label: &str, value: &str| {
            Dialog::new(&kind, title).body(ui::input("name", label, value).chars(40)).buttons(vec![ui::button("ok", "O~K~", true), ui::button("cancel", "Cancel", false)])
        };
        match action {
            "open_external" => {
                if let Some(p) = path {
                    self.open_external(&p);
                }
            }
            "open_with" => {
                if let Some(p) = path {
                    self.open_with_dialog(&p);
                }
            }
            "size" => {
                let dir = if self.shell.explorer.is_up(row) { None } else { path.clone() };
                if let Some(d) = dir.filter(|_| is_dir) {
                    self.shell.explorer.count_size(&d);
                }
            }
            "remove_root" => {
                if let Some(p) = path.clone() {
                    self.shell.explorer.remove_root(&p);
                }
            }
            "add_root" => self.run_command("file.add_folder"),
            "set_root" => {
                if let Some(p) = path.filter(|_| is_dir) {
                    self.open_folder(&p);
                }
            }
            "up" => {
                if let Some(p) = root.parent() {
                    let p = p.to_path_buf();
                    self.open_folder(&p);
                }
            }
            "new_file" => {
                let dir = self.ex_target_dir(row);
                self.dialog = Some(name_dialog(format!("ex_new_file:{}", dir.display()), "New File", "File ~n~ame:", ""));
            }
            "new_folder" => {
                let dir = self.ex_target_dir(row);
                self.dialog = Some(name_dialog(format!("ex_new_folder:{}", dir.display()), "New Folder", "Folder ~n~ame:", ""));
            }
            "rename" => {
                let Some(p) = path.filter(|p| *p != root) else { return };
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.dialog = Some(name_dialog(format!("ex_rename:{}", p.display()), "Rename", "New ~n~ame:", &name));
            }
            "delete" => {
                let Some(p) = path.filter(|p| *p != root) else { return };
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let d = Dialog::new(&format!("ex_delete:{}", p.display()), "Delete")
                    .body(ui::label(&format!("Move \"{name}\" to the trash?\nYou can restore it from there.")))
                    .buttons(vec![ui::button("ok", "Move to ~T~rash", true), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
            }
            "copy_path" => {
                if let Some(p) = path {
                    self.copy(p.display().to_string());
                    self.say("Copied the path");
                }
            }
            "copy_relative" => {
                if let Some(p) = path {
                    self.copy(p.strip_prefix(&root).unwrap_or(&p).display().to_string());
                    self.say("Copied the relative path");
                }
            }
            "refresh" => self.shell.explorer.refresh_all(),
            "collapse" => self.shell.explorer.collapse_all(),
            "terminal" => {
                let dir = self.ex_target_dir(row);
                self.new_terminal(vec![]);
                if let Some(t) = self.windows.last_mut().and_then(|w| w.term.as_mut()) {
                    t.paste(&format!("cd {}\n", shell_quote(&dir.display().to_string())));
                }
                self.layout_dock();
                if let Some(id) = self.windows.last().map(|w| w.win.id) {
                    self.shell.dock.show(Tab::Pane(id));
                }
            }
            _ => {}
        }
    }

    /// OK in one of the Explorer's dialogs. True when it was one.
    pub(super) fn ex_dialog_done(&mut self, kind: &str, d: &Dialog) -> bool {
        let name = d.value("name").unwrap_or_default().trim().to_string();
        let bad = name.is_empty() || name.contains('/') || name == "." || name == "..";
        if let Some(dir) = kind.strip_prefix("ex_new_file:") {
            if bad {
                return true;
            }
            let p = Path::new(dir).join(&name);
            self.ex_send(move || match turbine_host::fs::create_new(&p, b"") {
                Ok(()) => Done::Created(p, false),
                Err(e) => Done::Failed(format!("Can't create {}: {e}", p.display())),
            });
        } else if let Some(dir) = kind.strip_prefix("ex_new_folder:") {
            if bad {
                return true;
            }
            let p = Path::new(dir).join(&name);
            self.ex_send(move || match turbine_host::fs::create_dir(&p) {
                Ok(()) => Done::Created(p, true),
                Err(e) => Done::Failed(format!("Can't create {}: {e}", p.display())),
            });
        } else if let Some(from) = kind.strip_prefix("ex_rename:") {
            let from = PathBuf::from(from);
            if bad || from.file_name().is_some_and(|n| n == name.as_str()) {
                return true;
            }
            let to = from.with_file_name(&name);
            self.ex_send(move || {
                if turbine_host::fs::exists(&to) {
                    return Done::Failed(format!("{} already exists", to.display()));
                }
                match turbine_host::fs::rename(&from, &to) {
                    Ok(()) => Done::Renamed(from, to),
                    Err(e) => Done::Failed(format!("Can't rename: {e}")),
                }
            });
        } else if let Some(p) = kind.strip_prefix("ex_delete:") {
            let p = PathBuf::from(p);
            self.ex_send(move || match trash(&p) {
                Ok(()) => Done::Trashed(p),
                Err(e) => Done::Failed(format!("Can't move {} to the trash: {e}", p.display())),
            });
        } else if let Some(p) = kind.strip_prefix("open_with:") {
            let p = PathBuf::from(p);
            let cmd = d.value("cmd").unwrap_or_default().trim().to_string();
            let apps = std::mem::take(&mut self.ex.open_with_apps);
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
            if !cmd.is_empty() {
                match crate::filekind::open_with_exec(&cmd, &p) {
                    Ok(()) => self.say(format!("Opened {name} with {cmd}")),
                    Err(e) => self.say(format!("Can't open {name} with {cmd}: {e}")),
                }
            } else if let Some(app) = d.selected_index("apps").and_then(|i| apps.get(i)) {
                if app.exec.is_empty() {
                    self.open_external(&p);
                } else {
                    match crate::filekind::open_with_exec(&app.exec, &p) {
                        Ok(()) => self.say(format!("Opened {name} with {}", app.name)),
                        Err(e) => self.say(format!("Can't open {name} with {}: {e}", app.name)),
                    }
                }
            }
        } else {
            return false;
        }
        true
    }

    /// Finished file operations: show them in the tree and the editors.
    pub(super) fn ex_poll(&mut self) {
        let done: Vec<Done> = self.ex.rx.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        for d in done {
            match d {
                Done::Created(p, dir) => {
                    self.shell.explorer.refresh_all();
                    self.shell.explorer.reveal(&p);
                    if !dir {
                        self.goto_file(&p, None, 0);
                    }
                }
                Done::Renamed(from, to) => {
                    // Open editors follow their files.
                    for w in &mut self.windows {
                        if let Some(dp) = &w.ed.doc.path {
                            if let Ok(rest) = dp.strip_prefix(&from) {
                                let np = if rest.as_os_str().is_empty() { to.clone() } else { to.join(rest) };
                                w.win.title = np.display().to_string();
                                w.ed.doc.path = Some(np);
                                w.lang_for = None;
                            }
                        }
                    }
                    self.shell.explorer.refresh_all();
                    self.shell.explorer.reveal(&to);
                    self.say(format!("Renamed to {}", to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                }
                Done::Trashed(p) => {
                    self.shell.explorer.refresh_all();
                    self.say(format!("Moved {} to the trash", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                }
                Done::Failed(e) => self.say(e),
            }
        }
    }

    /// Open a local file or folder in the desktop's default app (xdg-open / open).
    pub(super) fn open_external(&mut self, p: &Path) {
        if !turbine_host::fs::local() {
            self.say("Open externally is only available for local files");
            return;
        }
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
        match crate::filekind::open_outside(p) {
            Ok(()) => self.say(format!("Opened {name}")),
            Err(e) => self.say(format!("Can't open {name}: {e}")),
        }
    }

    /// Show the Open With... dialog for a local file or folder.
    pub(super) fn open_with_dialog(&mut self, p: &Path) {
        if !turbine_host::fs::local() {
            self.say("Open With is only available for local files");
            return;
        }
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
        let mut apps = crate::filekind::apps_for(p);
        apps.insert(
            0,
            crate::filekind::DesktopApp {
                name: "Default application".into(),
                exec: String::new(),
                desktop_id: String::new(),
            },
        );
        let rows: Vec<String> = apps
            .iter()
            .map(|a| {
                let detail = if a.exec.is_empty() {
                    if cfg!(target_os = "macos") { "open" } else { "xdg-open" }
                } else {
                    a.exec.as_str()
                };
                format!("{:<24} {detail}", a.name)
            })
            .collect();
        self.ex.open_with_apps = apps;
        let d = Dialog::new(&format!("open_with:{}", p.display()), &format!("Open \"{name}\" With"))
            .body(ui::col(vec![
                ui::input("cmd", "~C~ommand (or pick an app below):", "").chars(50),
                ui::list("apps", rows, 0).activates().chars(50).lines(10),
            ]))
            .buttons(vec![ui::button("ok", "~O~pen", true), ui::button("cancel", "Cancel", false)]);
        self.dialog = Some(d);
    }

    pub(super) fn open_ex_menu(&mut self, row: usize, at: Point) {
        let is_up = self.shell.explorer.is_up(row);
        let is_root = self.shell.explorer.is_root_row(row) || is_up;
        let is_extra = self.shell.explorer.path_at(row).is_some_and(|(p, _)| self.shell.explorer.extra.contains(p));
        let is_dir = self.shell.explorer.path_at(row).is_some_and(|(_, d)| *d);
        let mut items: Vec<(&'static str, &'static str, &'static str)> = vec![
            ("New File...", "", "new_file"),
            ("New Folder...", "", "new_folder"),
            ("Open in Terminal", "", "terminal"),
        ];
        if !is_up && self.shell.explorer.path_at(row).is_some() {
            items.insert(0, ("Open With...", "", "open_with"));
            items.insert(0, ("Open", "", "open_external"));
        }
        if is_dir && !is_root {
            items.insert(0, ("Set as Root", "", "set_root"));
        }
        if is_dir {
            items.push(("Calculate Size", "", "size"));
        }
        if self.shell.explorer.root.parent().is_some() {
            items.push(("Up a Folder", "Backspace", "up"));
        }
        if !is_root {
            items.push(("Rename...", "F2", "rename"));
            items.push(("Delete", "Del", "delete"));
        }
        if is_extra {
            items.push(("Remove Folder from Workspace", "", "remove_root"));
        }
        items.push(("Add Folder to Workspace...", "", "add_root"));
        items.push(("Copy Path", "", "copy_path"));
        items.push(("Copy Relative Path", "", "copy_relative"));
        items.push(("Refresh", "", "refresh"));
        items.push(("Collapse All", "", "collapse"));
        let mut popup = ListPopup::new(items.iter().map(|(l, k, _)| (l.to_string(), k.to_string())).collect());
        popup.max_rows = 15;
        popup.place(at, self.screen());
        self.ex.menu = Some(ExMenu { popup, at, row, actions: items.iter().map(|(_, _, a)| *a).collect() });
    }

    /// Keys for the Explorer menu, and the Explorer's own keys. True when used.
    pub(super) fn ex_key(&mut self, k: &KeyEvent) -> bool {
        if let Some(m) = &mut self.ex.menu {
            match m.popup.handle_key(k) {
                PopupResult::Accept(i) => {
                    let (a, row) = (m.actions[i], m.row);
                    self.ex.menu = None;
                    self.ex_command(a, row);
                }
                PopupResult::Close => self.ex.menu = None,
                _ => {}
            }
            return true;
        }
        if self.shell.focus != Focus::View(Tab::Explorer) {
            return false;
        }
        let row = self.shell.explorer.list.selected;
        let r = self.shell.explorer.list.area;
        let at = Point::new(r.x + 4, r.y + (row as i32 - self.shell.explorer.list.scroll as i32).max(0));
        match k.key {
            Key::Backspace if k.mods == Mods::NONE => self.ex_command("up", row),
            Key::Enter if k.mods == Mods::NONE && self.shell.explorer.is_up(row) => self.ex_command("up", row),
            Key::F(2) if k.mods == Mods::NONE => self.ex_command("rename", row),
            Key::Delete if k.mods == Mods::NONE => self.ex_command("delete", row),
            Key::F(10) if k.mods.shift => self.open_ex_menu(row, at),
            _ => return false,
        }
        true
    }

    /// Clicks on the Explorer's menu, its header buttons and right-clicks
    /// on its rows. True when used.
    pub(super) fn ex_mouse(&mut self, m: &MouseEvent) -> bool {
        if let Some(menu) = &mut self.ex.menu {
            match menu.popup.handle_mouse(m) {
                PopupResult::Accept(i) => {
                    let (a, row) = (menu.actions[i], menu.row);
                    self.ex.menu = None;
                    self.ex_command(a, row);
                }
                PopupResult::Close => self.ex.menu = None,
                _ => {}
            }
            return true;
        }
        let l = self.layout();
        let Some(side) = self.shell.dock.side_of(Tab::Explorer) else { return false };
        if self.shell.dock.part(side).current() != Some(Tab::Explorer) {
            return false;
        }
        let Some(pr) = l.part(side) else { return false };
        let area = self.shell.explorer.list.area;
        if !area.contains(m.pos) {
            return false;
        }
        // The buttons at the right of the top row (the project's name).
        let root_row = self.shell.explorer.root_row();
        if m.pos.y == area.y + root_row as i32 && self.shell.explorer.list.scroll == 0 {
            if let Some(a) = self.ex_buttons(pr).into_iter().find(|(r, _)| r.contains(m.pos)).map(|(_, a)| a) {
                if matches!(m.kind, MouseKind::Down(Button::Left)) {
                    self.shell.focus = Focus::View(Tab::Explorer);
                    self.ex_command(a, root_row);
                }
                return true;
            }
        }
        if let MouseKind::Down(Button::Right) = m.kind {
            self.shell.focus = Focus::View(Tab::Explorer);
            let row = self.shell.explorer.list.scroll + (m.pos.y - area.y) as usize;
            if row < self.shell.explorer.list.rows.len() {
                self.shell.explorer.list.select(row);
                self.open_ex_menu(row, m.pos);
            }
            return true;
        }
        false
    }

    /// The header buttons' places: New File, New Folder, Refresh, Collapse All.
    pub(super) fn ex_buttons(&self, part: Rect) -> Vec<(Rect, &'static str)> {
        let area = self.shell.explorer.list.area;
        let icons = self.theme.style.icons;
        let labels: [(&str, &str, &'static str); 4] = [("\u{ea7f}", "+F", "new_file"), ("\u{ea80}", "+D", "new_folder"), ("\u{eb37}", "↻", "refresh"), ("\u{eac5}", "-", "collapse")];
        let mut x = area.right() - 1;
        let mut out = Vec::new();
        for (e, t, a) in labels.iter().rev() {
            let w = str_width(if icons { e } else { t }) as i32;
            x -= w + 1;
            if x <= part.x + 8 {
                break;
            }
            out.push((Rect::new(x, area.y + self.shell.explorer.root_row() as i32, w, 1), *a));
        }
        out
    }

    pub(super) fn draw_ex(&mut self, c: &mut Canvas, theme: &Theme) {
        let l = self.layout();
        if let (Some(side), true) = (self.shell.dock.side_of(Tab::Explorer), self.shell.explorer.list.scroll == 0) {
            if self.shell.dock.part(side).current() == Some(Tab::Explorer) {
                if let Some(pr) = l.part(side) {
                    let icons = theme.style.icons;
                    for (r, a) in self.ex_buttons(pr) {
                        let label = match (a, icons) {
                            ("new_file", true) => "\u{ea7f}",
                            ("new_folder", true) => "\u{ea80}",
                            ("refresh", true) => "\u{eb37}",
                            ("collapse", true) => "\u{eac5}",
                            ("new_file", false) => "+F",
                            ("new_folder", false) => "+D",
                            ("refresh", false) => "↻",
                            _ => "-",
                        };
                        // (In the row's own colours: the selection bar's or the
                        // panel's, one background all along.)
                        let row_st = c.style_at(r.x.saturating_sub(1), r.y).unwrap_or(theme.scheme.panel);
                        c.print(r.x, r.y, label, row_st);
                    }
                }
            }
        }
        if let Some(m) = &mut self.ex.menu {
            let screen = Rect::new(0, 0, self.size.0, self.size.1);
            m.popup.draw(c, m.at, screen, theme);
        }
    }

    pub(super) fn ex_nodes(&self, mut root: Node) -> Node {
        let l = self.layout();
        if let Some(side) = self.shell.dock.side_of(Tab::Explorer) {
            if let (Some(pr), true) = (l.part(side), self.shell.dock.part(side).current() == Some(Tab::Explorer) && self.shell.explorer.list.scroll == 0) {
                let names = [("new_file", "New File"), ("new_folder", "New Folder"), ("refresh", "Refresh Explorer"), ("collapse", "Collapse Folders")];
                for (r, a) in self.ex_buttons(pr) {
                    let name = names.iter().find(|(k, _)| *k == a).map(|(_, n)| *n).unwrap_or(a);
                    root = root.child(Node::new(format!("explorer.{a}"), "button", name, r));
                }
            }
        }
        if let Some(m) = &self.ex.menu {
            let mut n = Node::new("explorer.menu", "menu", "Explorer", m.popup.rect()).focused(true);
            for (i, (label, _)) in m.popup.items.iter().enumerate() {
                if let Some(r) = m.popup.item_rect(i) {
                    n = n.child(Node::new(format!("explorer.menu.{i}"), "menuitem", label.clone(), r));
                }
            }
            root = root.child(n);
        }
        root
    }
}

/// Quote a path for a shell's `cd`.
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
