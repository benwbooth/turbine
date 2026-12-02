//! Persistent undo: each file's undo and redo, kept beside the sessions
//! (as Vim's undofile does) and put back when the file is opened again
//! with the same text — saved and reopened, or unsaved and brought back
//! by the session. A file changed elsewhere in between keeps its old
//! history out (only steps that fit the text are ever put back).
//!
//! Read and written off the UI thread: a file's history is looked for
//! when its window opens, and written a moment after it changes (and at
//! exit), never before the one kept was read.

use super::*;
use std::sync::mpsc::{Sender, channel};
use turbine_text::document::HistoryEdit;

/// Undo steps kept for a file, at most (the newest).
const KEEP_STEPS: usize = 500;

type Stacks = (Vec<Vec<HistoryEdit>>, Vec<Vec<HistoryEdit>>);

#[derive(Default)]
pub(super) struct UndoStore {
    /// Each window's document looked for: (its uid, version then).
    asked: HashMap<u32, (u64, u64)>,
    /// Documents whose kept history has been read (so it can be written).
    read: HashSet<u64>,
    /// The version last written, by document.
    written: HashMap<u64, u64>,
    found: Option<(Sender<(u32, u64, u64, Option<Stacks>)>, Receiver<(u32, u64, u64, Option<Stacks>)>)>,
    checked: Option<Instant>,
}

/// The history as kept: the text it's for (its hash), undo and redo.
fn to_json(path: &Path, hash: u64, (undo, redo): &Stacks) -> Value {
    let steps = |v: &[Vec<HistoryEdit>]| v.iter().map(|s| s.iter().map(|(a, r, i, c)| json!([a, r, i, c])).collect::<Vec<_>>()).collect::<Vec<_>>();
    let undo = &undo[undo.len().saturating_sub(KEEP_STEPS)..];
    json!({"path": path.display().to_string(), "hash": format!("{hash:016x}"), "undo": steps(undo), "redo": steps(redo)})
}

fn from_json(v: &Value, hash: u64) -> Option<Stacks> {
    if v["hash"].as_str()? != format!("{hash:016x}") {
        return None;
    }
    let steps = |x: &Value| -> Option<Vec<Vec<HistoryEdit>>> {
        x.as_array()?
            .iter()
            .map(|s| s.as_array()?.iter().map(|e| Some((e[0].as_u64()? as usize, e[1].as_str()?.to_string(), e[2].as_str()?.to_string(), e[3].as_u64()? as usize))).collect())
            .collect()
    };
    Some((steps(&v["undo"])?, steps(&v["redo"])?))
}

impl Workbench {
    /// Where a file's history is kept (None without a place for sessions:
    /// tests keep nothing). By host and path.
    fn undo_file(&self, path: &Path) -> Option<PathBuf> {
        use std::hash::{Hash, Hasher};
        let dir = self.look_path.as_ref()?.parent()?.join("undo");
        let mut h = std::collections::hash_map::DefaultHasher::new();
        turbine_host::current().name().hash(&mut h);
        path.hash(&mut h);
        Some(dir.join(format!("{:016x}.json", h.finish())))
    }

    pub(super) fn undo_store_tick(&mut self, now: Instant) {
        if self.look_path.is_none() {
            return;
        }
        let (tx, _) = self.undo_store.found.get_or_insert_with(channel);
        let tx = tx.clone();
        // Histories found: put back where nothing was typed meanwhile.
        let found: Vec<_> = self.undo_store.found.as_ref().map(|(_, rx)| rx.try_iter().collect()).unwrap_or_default();
        for (win, uid, version, stacks) in found {
            self.undo_store.read.insert(uid);
            let Some(w) = self.windows.iter_mut().find(|w| w.win.id == win) else { continue };
            if let Some((u, r)) = stacks.filter(|_| w.ed.doc.uid == uid && w.ed.doc.version == version) {
                w.ed.doc.set_history(u, r);
                self.undo_store.written.insert(uid, version);
            }
        }
        if self.undo_store.checked.is_some_and(|t| now.duration_since(t) < Duration::from_secs(1)) {
            return;
        }
        self.undo_store.checked = Some(now);
        self.undo_store_flush(false, &tx);
    }

    /// Look for each new document's history; write the ones that changed
    /// (`wait`: before returning, the app's last moment).
    pub(super) fn undo_store_flush(&mut self, wait: bool, tx: &Sender<(u32, u64, u64, Option<Stacks>)>) {
        let mut writes = Vec::new();
        let mut asks = Vec::new();
        for w in self.windows.iter().filter(|w| w.term.is_none() && w.special.is_none() && w.mirror.is_none()) {
            let Some(path) = w.ed.doc.path.clone() else { continue };
            let Some(file) = self.undo_file(&path) else { continue };
            let (uid, v) = (w.ed.doc.uid, w.ed.doc.version);
            if self.undo_store.asked.get(&w.win.id).map(|a| a.0) != Some(uid) {
                asks.push((w.win.id, uid, v, file, w.ed.doc.text_hash()));
                continue;
            }
            if !self.undo_store.read.contains(&uid) || self.undo_store.written.get(&uid) == Some(&v) {
                continue;
            }
            let stacks = w.ed.doc.history();
            if stacks.0.is_empty() && stacks.1.is_empty() {
                continue;
            }
            writes.push((uid, v, file, to_json(&path, w.ed.doc.text_hash(), &stacks)));
        }
        for (win, uid, v, file, hash) in asks {
            self.undo_store.asked.insert(win, (uid, v));
            let tx = tx.clone();
            std::thread::spawn(move || {
                let kept = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|j| from_json(&j, hash));
                let _ = tx.send((win, uid, v, kept));
            });
        }
        for (uid, v, file, j) in writes {
            self.undo_store.written.insert(uid, v);
            let text = serde_json::to_string(&j).unwrap_or_default();
            let job = move || write_whole(&file, &text);
            if wait {
                job();
            } else {
                std::thread::spawn(job);
            }
        }
        let live: HashSet<u32> = self.windows.iter().map(|w| w.win.id).collect();
        self.undo_store.asked.retain(|w, _| live.contains(w));
    }

    /// At exit: every changed history written before the app goes.
    pub(super) fn undo_store_final(&mut self) {
        if let Some((tx, _)) = &self.undo_store.found {
            let tx = tx.clone();
            self.undo_store_flush(true, &tx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_and_read_back() {
        let s: Stacks = (vec![vec![(0, String::new(), "a\"b\n".into(), 0)]], vec![vec![(1, "x".into(), String::new(), 1)]]);
        let j = to_json(Path::new("/p/f.rs"), 42, &s);
        assert_eq!(from_json(&j, 42), Some(s));
        assert_eq!(from_json(&j, 43), None);
    }
}
