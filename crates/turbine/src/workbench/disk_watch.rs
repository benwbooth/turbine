//! Open files changed on disk by something else (a terminal, the AI, git):
//! as VS Code does, one with no unsaved edits shows the disk's text (one
//! edit, so Undo goes back; the cursor's line kept), one with edits keeps
//! them and says the file changed. Looked at every two seconds, off the UI
//! thread; a file Turbine itself saved matches and is just noted. A file
//! deleted: its window closes (with no unsaved edits; else it stays, said).

use super::*;
use std::time::SystemTime;

/// A file's state on disk: when it changed (None: it's gone), and its text
/// if that's new.
type Seen = (u32, PathBuf, Option<SystemTime>, Option<String>);

#[derive(Default)]
pub(super) struct DiskWatch {
    /// Each window's file as last seen: (its path, when it changed).
    pub(super) seen: HashMap<u32, (PathBuf, SystemTime)>,
    rx: Option<Receiver<Vec<Seen>>>,
    pub(super) at: Option<Instant>,
}

impl Workbench {
    /// A look at the disk under way.
    pub(super) fn disk_pending(&self) -> bool {
        self.disk.rx.is_some()
    }

    pub(super) fn disk_watch_tick(&mut self) {
        if !turbine_host::fs::local() {
            return;
        }
        if let Some(rx) = &self.disk.rx {
            let Ok(found) = rx.try_recv() else { return };
            self.disk.rx = None;
            for (id, path, when, text) in found {
                self.disk_seen(id, path, when, text);
            }
            return;
        }
        if self.disk.at.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        self.disk.at = Some(Instant::now());
        let files: Vec<(u32, PathBuf, Option<SystemTime>)> = self
            .windows
            .iter()
            .filter(|w| w.term.is_none() && w.special.is_none())
            .filter_map(|w| w.ed.doc.path.clone().map(|p| (w.win.id, p)))
            .map(|(id, p)| {
                let known = self.disk.seen.get(&id).filter(|(sp, _)| *sp == p).map(|(_, t)| *t);
                (id, p, known)
            })
            .collect();
        let ids: HashSet<u32> = files.iter().map(|f| f.0).collect();
        self.disk.seen.retain(|id, _| ids.contains(id));
        if files.is_empty() {
            return;
        }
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
                        let text = std::fs::read(&path).ok().filter(|b| b.len() < 16 << 20).map(|b| turbine_text::encoding::decode(&b).text);
                        out.push((id, path, Some(when), text));
                    }
                }
            }
            let _ = tx.send(out);
        });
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
        let last = w.ed.doc.len_lines().saturating_sub(1);
        let l = line.min(last);
        let t = w.ed.doc.line(l);
        w.ed.cursor = w.ed.doc.line_byte_to_char(l, t.char_indices().nth(col).map_or(t.trim_end_matches('\n').len(), |(b, _)| b));
        w.ed.anchor = None;
        w.ed.scroll_y = scroll.min(last);
        self.say(format!("{name} changed on disk: reloaded"));
    }
}
