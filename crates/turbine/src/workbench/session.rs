//! The session, kept between runs per project as VS Code keeps it: the
//! files open (in their order, the front one last) with their cursors and
//! scroll, text not yet saved (hot exit: Exit doesn't ask, the text comes
//! back next time), folders open in the Explorer, breakpoints and whether
//! the panel had a terminal, and the AI chat: its log (chat.md), the
//! conversation the model was given, and the AI box's unsent text and
//! attachments. Written next to look.json, off the UI thread,
//! a moment after anything changes; read when the front end sets the look.

use super::*;
use std::hash::{Hash, Hasher};

#[derive(Default)]
pub(super) struct SessionState {
    /// The last JSON written (only changes are written).
    last: String,
    /// When it was last looked at.
    checked: Option<Instant>,
    /// Unsaved text written: window id → the document version.
    backed_up: HashMap<u32, u64>,
    /// Restored already (the look can be set again in tests).
    pub restored: bool,
    /// The session being read in the background (nothing is written
    /// meanwhile: an empty session would go over it).
    pub restoring: Option<std::sync::mpsc::Receiver<Option<Restored>>>,
    /// Each write's number, and the newest written: a slow write of older
    /// state never lands after a newer one (the last save at exit).
    generation: u64,
    written: std::sync::Arc<std::sync::Mutex<u64>>,
    /// The chat log's version written to chat.md.
    chat_written: Option<(usize, u64)>,
}

impl Workbench {
    /// Where this project's session goes (None without a look path: tests
    /// and runs that keep nothing).
    fn session_dir(&self) -> Option<PathBuf> {
        let base = self.look_path.as_ref()?.parent()?.join("sessions");
        let mut h = std::collections::hash_map::DefaultHasher::new();
        // (A workspace's session is its file's; else the folder's.)
        match &self.workspace.file {
            Some(f) => f.hash(&mut h),
            None => self.shell.explorer.root.hash(&mut h),
        }
        // (A host's project: its own, apart from a folder of that name here.)
        if let Some(host) = turbine_host::current().name() {
            host.hash(&mut h);
        }
        let name = self.workspace.name().or_else(|| self.shell.explorer.root.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "root".into());
        Some(base.join(format!("{}-{:016x}", crate::markdown::slug(&name), h.finish())))
    }

    /// Whether Exit can keep unsaved text instead of asking.
    pub(super) fn hot_exit(&self) -> bool {
        self.look_path.is_some()
    }

    fn session_windows(&self) -> impl Iterator<Item = &EdWin> {
        // (A split file's first window, not its mirrors: session_more.rs
        // keeps those.)
        self.windows.iter().filter(|w| w.term.is_none() && w.special.is_none() && w.dock.is_none() && w.mirror.is_none_or(|m| m == w.win.id))
    }

    fn session_json(&self) -> Value {
        let files: Vec<Value> = self
            .session_windows()
            .map(|w| {
                let e = &w.ed;
                json!({
                    "id": w.win.id,
                    "path": e.doc.path.as_ref().map(|p| p.display().to_string()),
                    "cursor": e.cursor,
                    "anchor": e.anchor,
                    "scroll_y": e.scroll_y,
                    "scroll_x": e.scroll_x,
                    "dirty": e.doc.dirty,
                    "lang": w.lang_fixed,
                    "zoomed": w.win.zoomed,
                })
            })
            .collect();
        let mut expanded: Vec<String> = self.shell.explorer.expanded.iter().map(|p| p.display().to_string()).collect();
        expanded.sort();
        let bps: serde_json::Map<String, Value> = self.breakpoints.iter().filter(|(_, l)| !l.is_empty()).map(|(p, l)| (p.display().to_string(), json!(l))).collect();
        json!({
            "project": self.shell.explorer.root.display().to_string(),
            "files": files,
            "expanded": expanded,
            "folders": self.shell.explorer.extra.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "breakpoints": bps,
            "terminal": self.windows.iter().any(|w| w.term.is_some() && w.dock.is_some()),
            // Every window, the groups, terminals, views (session_more.rs).
            "more": self.windows_json(),
            // The AI chat: the conversation (its log is chat.md) and the
            // box's unsent text and attachments.
            "chat": {
                // (A temporary chat isn't kept.)
                "history": if self.chat_meta.temporary { Vec::new() } else { self.chat_history.iter().map(|m| json!({"role": m.role, "content": m.content})).collect::<Vec<_>>() },
                "threads": self.chats_json(),
                "draft": self.shell.chat_box.text,
                "cli_session": self.chat_cli_session.as_ref().map(|(k, id)| json!([k, id])),
                "cursor": self.shell.chat_box.cursor,
                "attached": self.shell.chat_box.attached.iter().map(attach_json).collect::<Vec<_>>(),
            },
            // The side bars' widths, the panel's height, which are shown and
            // on which tab, and the Explorer's sections (open, rows).
            "dock": {
                "left": part_json(&self.shell.dock.left),
                "bottom": part_json(&self.shell.dock.bottom),
                "right": part_json(&self.shell.dock.right),
                "maximized": self.shell.dock.maximized,
                "sections": self.shell.dock.sections.iter().map(|(_, open, rows)| json!([open, rows])).collect::<Vec<_>>(),
            },
        })
    }

    /// Each tick: a second after the last look, write what changed.
    pub(super) fn session_tick(&mut self, now: Instant) {
        if !self.session.restored || self.session.checked.is_some_and(|t| now.duration_since(t) < Duration::from_secs(1)) {
            return;
        }
        self.session.checked = Some(now);
        self.save_session(false);
    }

    /// Write the session (and unsaved text) if it changed; `wait` writes
    /// it before returning (the app's last moment).
    pub fn save_session(&mut self, wait: bool) {
        // (The undo histories too, at the app's last moment.)
        if wait {
            self.undo_store_final();
        }
        let Some(dir) = self.session_dir() else { return };
        if !self.session.restored || self.session.restoring.is_some() {
            return;
        }
        let v = self.session_json();
        // Unsaved text: each document whose version moved on.
        let mut writes: Vec<(PathBuf, String)> = Vec::new();
        let mut keep: HashSet<u32> = HashSet::new();
        for w in self.session_windows() {
            if !w.ed.doc.dirty {
                continue;
            }
            keep.insert(w.win.id);
            if self.session.backed_up.get(&w.win.id) != Some(&w.ed.doc.version) {
                writes.push((dir.join(format!("unsaved-{}.txt", w.win.id)), w.ed.doc.rope.to_string()));
            }
        }
        // Terminals' output, where it changed (all of it at the end).
        writes.extend(self.terminal_writes(&dir, wait));
        let terms: HashSet<u32> = self.windows.iter().filter(|w| w.term.is_some()).map(|w| w.win.id).collect();
        // The chat's log, when it changed.
        if let Some(w) = self.windows.iter().find(|w| w.special == Some("chat")) {
            let ver = (w.ed.doc.rope.len_chars(), w.ed.doc.version);
            if self.session.chat_written != Some(ver) {
                self.session.chat_written = Some(ver);
                let log = if self.chat_meta.temporary { String::new() } else { w.ed.doc.rope.to_string() };
                writes.push((dir.join("chat.md"), log));
            }
        }
        // The other chats' logs; deleted chats' go.
        let (chat_logs, chat_ids) = self.chat_writes(&dir);
        writes.extend(chat_logs);
        let versions: Vec<(u32, u64)> = self.session_windows().filter(|w| keep.contains(&w.win.id)).map(|w| (w.win.id, w.ed.doc.version)).collect();
        self.session.backed_up.extend(versions);
        self.session.backed_up.retain(|id, _| keep.contains(id));
        let text = serde_json::to_string_pretty(&v).unwrap_or_default();
        if text == self.session.last && writes.is_empty() {
            return;
        }
        self.session.last = text.clone();
        self.session.generation += 1;
        let generation = self.session.generation;
        let written = self.session.written.clone();
        let job = move || {
            let mut newest = written.lock().unwrap_or_else(|e| e.into_inner());
            if *newest > generation {
                return;
            }
            *newest = generation;
            let _ = std::fs::create_dir_all(dir.join("chats"));
            if let Ok(rd) = std::fs::read_dir(dir.join("chats")) {
                for e in rd.flatten() {
                    let id = e.file_name().to_string_lossy().strip_suffix(".md").and_then(|n| n.parse::<u64>().ok());
                    if id.is_some_and(|id| !chat_ids.contains(&id)) {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
            for (p, t) in writes {
                let _ = std::fs::write(&p, t);
            }
            // (Unsaved copies no window holds any more go.)
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let id = name.strip_prefix("unsaved-").and_then(|n| n.strip_suffix(".txt")).and_then(|n| n.parse::<u32>().ok());
                    if id.is_some_and(|id| !keep.contains(&id)) {
                        let _ = std::fs::remove_file(e.path());
                    }
                    // (And output of terminals since closed.)
                    let tid = name.strip_prefix("term-").and_then(|n| n.strip_suffix(".vt")).and_then(|n| n.parse::<u32>().ok());
                    if tid.is_some_and(|id| !terms.contains(&id)) {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
            let tmp = dir.join("session.json.tmp");
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, dir.join("session.json"));
            }
        };
        if wait {
            job();
        } else {
            std::thread::spawn(job);
        }
    }

    /// Open last time's files again (once, when the look is set).
    pub(super) fn restore_session(&mut self) {
        // (A window on a host: once it's connected.)
        if self.session.restored || self.remote.connecting() {
            return;
        }
        self.session.restored = true;
        let Some(dir) = self.session_dir() else { return };
        // (Read off the UI thread: the session's files can be many and big;
        // they come in on a tick.)
        let open_before: HashSet<PathBuf> = self.windows.iter().filter_map(|w| w.ed.doc.path.clone()).collect();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_session(&dir, &open_before));
        });
        self.session.restoring = Some(rx);
    }

    /// Each tick: the session, once read, back in its windows.
    pub(super) fn restore_tick(&mut self) {
        let Some(rx) = &self.session.restoring else { return };
        let Ok(r) = rx.try_recv() else { return };
        self.session.restoring = None;
        let Some(r) = r else { return };
        let v = r.v;
        // The workspace's other folders.
        for f in r.folders {
            self.shell.explorer.add_root(f);
        }
        if let Some(a) = v["expanded"].as_array() {
            self.shell.explorer.restore_expanded(a.iter().filter_map(|x| x.as_str().map(PathBuf::from)));
        }
        for (p, set) in r.breakpoints {
            self.breakpoints.entry(p).or_default().extend(set);
        }
        // (An empty Untitled the start made gives way to the session's files.)
        let blank = self.windows.len() == 1 && self.windows[0].term.is_none() && self.windows[0].ed.doc.path.is_none() && !self.windows[0].ed.doc.dirty && self.windows[0].ed.doc.rope.len_chars() == 0;
        let mut opened = 0;
        // (Each file's window id last time → now.)
        let mut ids: HashMap<u32, u32> = HashMap::new();
        for (doc, f) in r.docs {
            // (Opened meanwhile: not twice.)
            if doc.path.as_ref().is_some_and(|p| self.windows.iter().any(|w| w.ed.doc.path.as_ref() == Some(p))) {
                continue;
            }
            self.new_window(doc);
            let w = self.windows.last_mut().unwrap();
            if let Some(old) = f["id"].as_u64() {
                ids.insert(old as u32, w.win.id);
            }
            let len = w.ed.doc.rope.len_chars();
            w.ed.cursor = f["cursor"].as_u64().map_or(0, |n| (n as usize).min(len));
            w.ed.anchor = f["anchor"].as_u64().map(|n| (n as usize).min(len));
            w.ed.scroll_y = f["scroll_y"].as_u64().map_or(0, |n| (n as usize).min(w.ed.doc.len_lines().saturating_sub(1)));
            w.ed.scroll_x = f["scroll_x"].as_u64().unwrap_or(0) as usize;
            w.lang_fixed = f["lang"].as_str().map(str::to_string);
            if f["zoomed"].as_bool() == Some(false) {
                let d = self.desktop();
                let w = self.windows.last_mut().unwrap();
                if w.win.zoomed {
                    w.win.toggle_zoom(d);
                }
            }
            opened += 1;
        }
        if blank && opened > 0 {
            self.windows.remove(0);
            self.renumber();
        }
        // The AI chat as it was, and every window's place, the groups,
        // terminals, pages and views (session_more.rs); before the dock, so
        // its parts' tabs are there.
        self.restore_chat(&v["chat"], r.chat_log);
        self.restore_chats(&v["chat"]["threads"], &r.chat_logs);
        let more = v["more"].is_object();
        if more {
            if let Some(dir) = self.session_dir() {
                self.restore_more(&v["more"], &ids, &dir);
            }
        }
        let d = &v["dock"];
        if d.is_object() {
            let dock = &mut self.shell.dock;
            restore_part(&mut dock.left, &d["left"]);
            restore_part(&mut dock.bottom, &d["bottom"]);
            restore_part(&mut dock.right, &d["right"]);
            dock.maximized = d["maximized"].as_bool().unwrap_or(false);
            if let Some(secs) = d["sections"].as_array().filter(|a| a.len() == dock.sections.len()) {
                for ((_, open, rows), saved) in dock.sections.iter_mut().zip(secs) {
                    *open = saved[0].as_bool().unwrap_or(*open);
                    *rows = saved[1].as_i64().map_or(*rows, |r| r as i32);
                }
            }
            self.layout_dock();
        }
        if !more && v["terminal"].as_bool() == Some(true) && !self.windows.iter().any(|w| w.term.is_some()) {
            self.new_terminal(Vec::new());
            self.layout_dock();
            if let Some(id) = self.windows.last().map(|w| w.win.id) {
                self.shell.dock.show(crate::dock::Tab::Pane(id));
            }
            // (The editor in front, as before.)
            if let Some(i) = self.windows.iter().rposition(|w| w.term.is_none() && w.dock.is_none()) {
                let w = self.windows.remove(i);
                self.windows.push(w);
                self.renumber();
            }
        }
    }
}

/// A session read from disk (off the UI thread): its JSON, the folders
/// still there, breakpoints in files still there, and each file's document
/// (with its unsaved changes) and saved state.
pub(super) struct Restored {
    v: Value,
    folders: Vec<PathBuf>,
    breakpoints: Vec<(PathBuf, BTreeSet<u32>)>,
    docs: Vec<(Document, Value)>,
    chat_log: Option<String>,
    /// The other chats' logs (chats/<id>.md).
    chat_logs: HashMap<u64, String>,
}

fn read_session(dir: &Path, open_before: &HashSet<PathBuf>) -> Option<Restored> {
    let text = std::fs::read_to_string(dir.join("session.json")).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let folders = v["folders"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(PathBuf::from).filter(|f| turbine_host::fs::is_dir(f)).collect();
    let mut breakpoints = Vec::new();
    if let Some(m) = v["breakpoints"].as_object() {
        for (p, lines) in m {
            let set: BTreeSet<u32> = lines.as_array().into_iter().flatten().filter_map(|x| x.as_u64().map(|n| n as u32)).collect();
            if !set.is_empty() && turbine_host::fs::exists(p) {
                breakpoints.push((PathBuf::from(p), set));
            }
        }
    }
    let mut docs = Vec::new();
    for f in v["files"].as_array().into_iter().flatten() {
        let path = f["path"].as_str().map(PathBuf::from);
        // (A relative path, saved by an older build: which folder it meant
        // isn't known; the file opens by its whole path instead.)
        if path.as_ref().is_some_and(|p| p.is_relative()) {
            continue;
        }
        let unsaved = f["dirty"].as_bool() == Some(true);
        let backup = f["id"].as_u64().map(|id| dir.join(format!("unsaved-{id}.txt"))).filter(|_| unsaved).and_then(|p| std::fs::read_to_string(p).ok());
        let doc = match (&path, backup) {
            (Some(p), _) if open_before.contains(p) => continue,
            // Unsaved changes to a file: the file, then the changes as
            // one edit (Undo goes back to what's on disk).
            (Some(p), Some(text)) => {
                let mut d = Document::open(p).unwrap_or_else(|_| {
                    let mut d = Document::new();
                    d.path = Some(p.clone());
                    d
                });
                // (Modified only if it differs from the file.)
                d.replace_all_minimal(&text, 0);
                d
            }
            (Some(p), None) if turbine_host::fs::is_file(p) => match Document::open(p) {
                Ok(d) => d,
                Err(_) => continue,
            },
            (Some(_), None) => continue,
            (None, Some(text)) => {
                let mut d = Document::new();
                d.replace_all_minimal(&text, 0);
                d
            }
            (None, None) => continue,
        };
        docs.push((doc, f.clone()));
    }
    let chat_log = std::fs::read_to_string(dir.join("chat.md")).ok().filter(|t| !t.trim().is_empty());
    let chat_logs = std::fs::read_dir(dir.join("chats"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.file_name().to_string_lossy().strip_suffix(".md")?.parse::<u64>().ok()?, std::fs::read_to_string(e.path()).ok()?)))
        .collect();
    Some(Restored { v, folders, breakpoints, docs, chat_log, chat_logs })
}

fn attach_json(a: &crate::chat_box::Attach) -> Value {
    use crate::chat_box::Attach;
    match a {
        Attach::File(p) => json!({"file": p.display().to_string()}),
        Attach::Folder(p) => json!({"folder": p.display().to_string()}),
        Attach::Special(s) => json!({"special": s}),
    }
}

fn attach_from(v: &Value) -> Option<crate::chat_box::Attach> {
    use crate::chat_box::{Attach, SPECIALS};
    if let Some(p) = v["file"].as_str() {
        return Some(Attach::File(PathBuf::from(p)));
    }
    if let Some(p) = v["folder"].as_str() {
        return Some(Attach::Folder(PathBuf::from(p)));
    }
    let s = v["special"].as_str()?;
    SPECIALS.iter().find(|(n, _)| *n == s).map(|(n, _)| Attach::Special(n))
}

impl Workbench {
    /// The chat shown changed whole (another chat): written again.
    pub(super) fn session_chat_changed(&mut self) {
        self.session.chat_written = None;
    }

    /// The chat's log, conversation and AI box back as they were.
    fn restore_chat(&mut self, v: &Value, log: Option<String>) {
        if let Some(log) = log {
            if !self.windows.iter().any(|w| w.special == Some("chat")) {
                self.append_chat("");
            }
            if let Some(w) = self.windows.iter_mut().find(|w| w.special == Some("chat")) {
                let end = w.ed.doc.rope.len_chars();
                w.ed.doc.replace_all_minimal(&log, end);
                w.ed.doc.dirty = false;
                w.ed.cursor = w.ed.doc.rope.len_chars();
                w.ed.line_bg = chat_line_colours(&w.ed.doc);
                self.session.chat_written = Some((w.ed.doc.rope.len_chars(), w.ed.doc.version));
            }
            self.layout_dock();
        }
        if !v.is_object() {
            return;
        }
        if self.chat_history.is_empty() {
            self.chat_history = v["history"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| Some(ChatMessage { role: m["role"].as_str()?.to_string(), content: m["content"].as_str()?.to_string() }))
                .collect();
        }
        if let (Some(k), Some(id)) = (v["cli_session"][0].as_str(), v["cli_session"][1].as_str()) {
            self.chat_cli_session.get_or_insert_with(|| (k.to_string(), id.to_string()));
        }
        let b = &mut self.shell.chat_box;
        if b.text.is_empty() && b.attached.is_empty() {
            b.text = v["draft"].as_str().unwrap_or("").to_string();
            b.cursor = v["cursor"].as_u64().map_or(b.text.len(), |c| (c as usize).min(b.text.len()));
            while !b.text.is_char_boundary(b.cursor) {
                b.cursor -= 1;
            }
            b.attached = v["attached"].as_array().into_iter().flatten().filter_map(attach_from).collect();
        }
    }
}

fn part_json(p: &crate::dock::Part) -> Value {
    json!({"size": p.size, "visible": p.visible, "active": p.active})
}

/// A side bar or the panel as last time (its tabs are the app's own).
fn restore_part(p: &mut crate::dock::Part, v: &Value) {
    if let Some(size) = v["size"].as_i64() {
        p.size = (size as i32).max(1);
    }
    if let Some(vis) = v["visible"].as_bool() {
        p.visible = vis && !p.tabs.is_empty();
    }
    if let Some(a) = v["active"].as_u64() {
        p.active = (a as usize).min(p.tabs.len().saturating_sub(1));
    }
}
