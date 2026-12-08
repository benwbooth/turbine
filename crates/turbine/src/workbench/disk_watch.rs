//! Open files and config files (look.json, keybindings.json) changed on disk
//! by something else (a terminal, the AI, git):
//! as VS Code does, an open file with no unsaved edits shows the disk's text
//! (one edit, so Undo goes back; the cursor's line kept), one with edits keeps
//! them and says the file changed. Config changes (settings, theme, layout,
//! keybindings) are applied automatically. Looked at every two seconds, off
//! the UI thread; a file Turbine itself saved matches and is just noted. A
//! file deleted: its window closes (with no unsaved edits; else it stays, said).

use super::*;
use std::time::SystemTime;

/// A file's state on disk: when it changed (None: it's gone), and its text
/// if that's new.
type Seen = (u32, PathBuf, Option<SystemTime>, Option<String>);
type Stamp = (SystemTime, u64);

struct DiskPoll {
    files: Vec<Seen>,
    look: Option<(Stamp, Option<String>)>,
    keys: Option<(Option<Stamp>, Option<String>)>,
}

#[derive(Default)]
pub(super) struct DiskWatch {
    /// Each window's file as last seen: (its path, when it changed).
    pub(super) seen: HashMap<u32, (PathBuf, SystemTime)>,
    /// look.json as last seen / saved.
    pub(super) look_seen: Option<Stamp>,
    pub(super) look_text: Option<String>,
    pub(super) look_json: Option<Value>,
    /// keybindings.json as last seen / saved.
    pub(super) keys_seen: Option<Stamp>,
    pub(super) keys_text: Option<String>,
    rx: Option<Receiver<DiskPoll>>,
    pub(super) at: Option<Instant>,
}

impl Workbench {
    /// A look at the disk under way.
    pub(super) fn disk_pending(&self) -> bool {
        self.disk.rx.is_some()
    }

    pub(super) fn disk_watch_tick(&mut self) {
        if let Some(rx) = &self.disk.rx {
            let Ok(found) = rx.try_recv() else { return };
            self.disk.rx = None;
            for (id, path, when, text) in found.files {
                self.disk_seen(id, path, when, text);
            }
            if let Some((stamp, text)) = found.look {
                self.disk.look_seen = Some(stamp);
                if let Some(text) = text {
                    if self.disk.look_text.as_deref() != Some(text.as_str()) {
                        if let Ok(v) = serde_json::from_str::<Value>(&text) {
                            self.reload_look(v, text);
                        }
                    }
                }
            }
            if let Some((stamp, text)) = found.keys {
                self.disk.keys_seen = stamp;
                match text {
                    Some(text) if self.disk.keys_text.as_deref() != Some(text.as_str()) => {
                        if self.apply_user_keys_text(&text) {
                            self.disk.keys_text = Some(text);
                        }
                    }
                    None if stamp.is_none() => {
                        self.disk.keys_text = None;
                        self.user_keys.clear();
                        self.apply_user_keys();
                    }
                    _ => {}
                }
            }
            return;
        }
        if self.disk.at.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        let files: Vec<(u32, PathBuf, Option<SystemTime>)> = if turbine_host::fs::local() {
            self.windows
                .iter()
                .filter(|w| w.term.is_none() && w.special.is_none())
                .filter_map(|w| w.ed.doc.path.clone().map(|p| (w.win.id, p)))
                .map(|(id, p)| {
                    let known = self.disk.seen.get(&id).filter(|(sp, _)| *sp == p).map(|(_, t)| *t);
                    (id, p, known)
                })
                .collect()
        } else {
            Vec::new()
        };
        let ids: HashSet<u32> = files.iter().map(|f| f.0).collect();
        self.disk.seen.retain(|id, _| ids.contains(id));
        let look_check = self.look_path.clone().map(|p| (p, self.disk.look_seen));
        let keys_check = self.look_path.as_ref().and_then(|p| p.parent()).map(|d| (d.join("keybindings.json"), self.disk.keys_seen));
        if files.is_empty() && look_check.is_none() {
            return;
        }
        self.disk.at = Some(Instant::now());
        let (tx, rx) = std::sync::mpsc::channel();
        self.disk.rx = Some(rx);
        std::thread::spawn(move || {
            let mut out = Vec::new();
            for (id, path, known) in files {
                let when = match std::fs::metadata(&path).and_then(|m| m.modified()) {
                    Ok(w) => w,
                    // (Deleted since it was seen.)
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound && known.is_some() => {
                        out.push((id, path, None, None));
                        continue;
                    }
                    Err(_) => continue,
                };
                match known {
                    // (First seen: noted.)
                    None => out.push((id, path, Some(when), None)),
                    Some(k) if k == when => {}
                    // (Changed: its text, read as a file is opened.)
                    Some(_) => {
                        let text = std::fs::read(&path).ok().filter(|b| b.len() < 16 << 20).map(|b| turbine_text::encoding::decode_for(&b, Some(&path)).text);
                        out.push((id, path, Some(when), text));
                    }
                }
            }
            let look = look_check.and_then(|(path, known)| {
                let meta = std::fs::metadata(&path).ok()?;
                let stamp = (meta.modified().ok()?, meta.len());
                if known == Some(stamp) {
                    return None;
                }
                let text = std::fs::read_to_string(&path).ok();
                Some((stamp, text))
            });
            let keys = keys_check.and_then(|(path, known)| match std::fs::metadata(&path) {
                Ok(meta) => {
                    let stamp = (meta.modified().ok()?, meta.len());
                    if known == Some(stamp) {
                        return None;
                    }
                    let text = std::fs::read_to_string(&path).ok();
                    Some((Some(stamp), text))
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && known.is_some() => Some((None, None)),
                Err(_) => None,
            });
            let _ = tx.send(DiskPoll { files: out, look, keys });
        });
    }

    pub(super) fn apply_look_appearance(&mut self, v: &Value) {
        // (A theme by name; else, as kept before themes, a style and a scheme.)
        if let Some(t) = v["theme"].as_str().and_then(Theme::named) {
            self.apply_theme(t);
        } else {
            if let Some(st) = v["style"].as_str().and_then(|n| ControlStyle::all().into_iter().find(|s| s.name == n)) {
                self.apply_style(st);
            }
            if let Some(sc) = v["scheme"].as_str().and_then(|n| Scheme::all().into_iter().find(|s| s.name == n)) {
                self.theme.scheme = sc;
            }
        }
    }

    /// Apply changes made to look.json externally without clobbering the open
    /// project, session, or active workspace overrides.
    fn reload_look(&mut self, v: Value, text: String) {
        let prev = self.disk.look_json.take();
        let prev = prev.as_ref();
        if prev.is_none_or(|p| p["theme"] != v["theme"] || p["style"] != v["style"] || p["scheme"] != v["scheme"]) {
            self.apply_look_appearance(&v);
        }
        if v["layout"].is_object() && prev.is_none_or(|p| p["layout"] != v["layout"]) {
            self.apply_layout_json(&v["layout"]);
        }
        if let Some(obj) = v["settings"].as_object() {
            let diff: serde_json::Map<String, Value> = match prev.and_then(|p| p["settings"].as_object()) {
                Some(old) => obj.iter().filter(|(k, val)| old.get(*k) != Some(*val)).map(|(k, val)| (k.clone(), val.clone())).collect(),
                None => obj.clone(),
            };
            if !diff.is_empty() {
                let changed = Value::Object(diff);
                if self.workspace.overrides.is_object() {
                    let overrides = std::mem::replace(&mut self.workspace.overrides, Value::Null);
                    let user = std::mem::replace(&mut self.workspace.user, Value::Null);
                    if user.is_object() {
                        self.apply_settings_json(&user);
                    }
                    self.apply_settings_json(&changed);
                    self.workspace_settings(overrides);
                } else {
                    self.apply_settings_json(&changed);
                }
            }
        }
        self.disk.look_text = Some(text);
        self.disk.look_json = Some(v);
        self.sync_menu_checks();
    }

    /// A window's file deleted: closed (its problems go with it), unless
    /// it has edits not saved - those stay, and it says so.
    fn disk_gone(&mut self, id: u32, path: &Path) {
        self.disk.seen.remove(&id);
        let Some(w) = self.windows.iter().find(|w| w.win.id == id && w.ed.doc.path.as_deref() == Some(path)) else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if w.ed.doc.dirty {
            self.say(format!("{name} was deleted on disk - your unsaved copy is kept (save it to keep it)"));
            return;
        }
        self.close_windows(&[id]);
        self.say(format!("{name} was deleted on disk: closed"));
    }

    fn disk_seen(&mut self, id: u32, path: PathBuf, when: Option<SystemTime>, text: Option<String>) {
        let Some(when) = when else { return self.disk_gone(id, &path) };
        self.disk.seen.insert(id, (path.clone(), when));
        let Some(text) = text else { return };
        let Some(w) = self.windows.iter_mut().find(|w| w.win.id == id && w.ed.doc.path.as_deref() == Some(path.as_path())) else { return };
        if w.ed.doc.rope.to_string() == text {
            return;
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if w.ed.doc.dirty {
            self.say(format!("{name} changed on disk - your unsaved edits are kept (File > Revert takes the disk's)"));
            return;
        }
        // (The disk's text, as one edit; the cursor on its line.)
        let (line, col) = w.ed.cursor_line_col();
        let scroll = w.ed.scroll_y;
        let cursor = w.ed.cursor;
        w.ed.doc.replace_all_minimal(&text, cursor);
        w.ed.doc.mark_saved();
        // Trigger `textDocument/didSave` on the next LSP tick so servers that run
        // diagnostics on save (like rust-analyzer's checkOnSave / clippy) refresh.
        w.was_dirty = true;
        let last = w.ed.doc.len_lines().saturating_sub(1);
        let l = line.min(last);
        let t = w.ed.doc.line(l);
        w.ed.cursor = w.ed.doc.line_byte_to_char(l, t.char_indices().nth(col).map_or(t.trim_end_matches('\n').len(), |(b, _)| b));
        w.ed.anchor = None;
        w.ed.scroll_y = scroll.min(last);
        self.say(format!("{name} changed on disk: reloaded"));
    }
}
