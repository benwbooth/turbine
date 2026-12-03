//! The AI chats, kept for the whole app (not per project): a conversation
//! goes on when the AI opens or makes another project. In `chats/` next to
//! look.json: index.json (every chat's id, title, conversation and CLI
//! session, which one shows, the AI box's unsent text and attachments) and
//! each chat's log as <id>.md. Read once at start, off the UI thread;
//! written a moment after anything changes. The first time, the chats
//! projects' sessions kept (before this) are gathered into it.

use super::*;
use chat_threads::{ChatMeta, ChatThread};
use std::sync::mpsc::Receiver as Rx;

#[derive(Default)]
pub(super) struct ChatStore {
    /// Read already (nothing is written before: an empty store would go
    /// over the real one).
    pub loaded: bool,
    loading: Option<Rx<Loaded>>,
    /// The index last written.
    last: String,
    /// The shown chat's log as last written: (chat, length, version).
    written: Option<(u64, usize, u64)>,
    checked: Option<Instant>,
    /// Each write's number, and the newest written: a slow write of older
    /// chats never lands after a newer one.
    generation: u64,
    newest: std::sync::Arc<std::sync::Mutex<u64>>,
}

/// The store as read: the index, and each chat's log.
struct Loaded {
    index: Value,
    logs: HashMap<u64, String>,
    /// Gathered from the projects' sessions (not read from the store): to
    /// be written.
    gathered: bool,
}

fn msgs_json(h: &[ChatMessage]) -> Value {
    Value::Array(h.iter().map(|m| json!({"role": m.role, "content": m.content})).collect())
}

fn msgs_from(v: &Value) -> Vec<ChatMessage> {
    v.as_array().into_iter().flatten().filter_map(|m| Some(ChatMessage { role: m["role"].as_str()?.to_string(), content: m["content"].as_str()?.to_string() })).collect()
}

fn session_from(v: &Value) -> Option<(String, String)> {
    Some((v[0].as_str()?.to_string(), v[1].as_str()?.to_string()))
}

fn mtime_ms(p: &Path) -> u64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)
}

/// Read the store (or, the first time, gather the projects' chats).
fn load(dir: &Path) -> Loaded {
    let mut logs = HashMap::new();
    if let Ok(t) = std::fs::read_to_string(dir.join("index.json")) {
        if let Ok(index) = serde_json::from_str::<Value>(&t) {
            for c in index["chats"].as_array().into_iter().flatten() {
                if let Some(id) = c["id"].as_u64() {
                    logs.insert(id, std::fs::read_to_string(dir.join(format!("{id}.md"))).unwrap_or_default());
                }
            }
            // (A store with no chat's log in it isn't one yet: gathered again.)
            if logs.values().any(|l| !l.trim().is_empty()) || index["chats"].as_array().is_some_and(|c| c.is_empty()) {
                return Loaded { index, logs, gathered: false };
            }
            logs.clear();
        }
    }
    // (Before the store: each project's session had its chats.)
    let sessions = dir.parent().map(|p| p.join("sessions")).unwrap_or_default();
    let mut chats: Vec<(u64, Value)> = Vec::new();
    // (Parts of one chat in two projects' sessions: the AI opened another
    // project partway. Joined in time order.)
    let mut parts: Vec<(u64, u64, String, Value)> = Vec::new();
    for e in std::fs::read_dir(&sessions).into_iter().flatten().flatten() {
        let s = e.path();
        let Ok(v) = std::fs::read_to_string(s.join("session.json")).and_then(|t| serde_json::from_str::<Value>(&t).map_err(std::io::Error::other)) else { continue };
        let c = &v["chat"];
        let when = mtime_ms(&s.join("chat.md")).max(mtime_ms(&s.join("session.json")));
        // Its chat shown then.
        let log = std::fs::read_to_string(s.join("chat.md")).unwrap_or_default();
        // (Any text: a part may start mid-answer, after the project switched.)
        if !log.trim().trim_start_matches("# AI Chat").trim().is_empty() || c["history"].as_array().is_some_and(|h| !h.is_empty()) {
            let id = c["threads"]["id"].as_u64().unwrap_or(when);
            let title = c["threads"]["title"].as_str().unwrap_or("").to_string();
            parts.push((when, id, log, json!({"id": id, "title": title, "history": c["history"], "cli_session": c["cli_session"]})));
        }
        // Its others.
        for o in c["threads"]["others"].as_array().into_iter().flatten() {
            let Some(id) = o["id"].as_u64() else { continue };
            logs.insert(id, std::fs::read_to_string(s.join("chats").join(format!("{id}.md"))).unwrap_or_default());
            chats.push((when.min(id), o.clone()));
        }
    }
    parts.sort_by_key(|p| p.0);
    for (when, id, log, v) in parts {
        match chats.iter_mut().find(|(_, c)| c["id"].as_u64() == Some(id)) {
            Some((w, c)) => {
                let joined = format!("{}\n{}", logs.get(&id).map(String::as_str).unwrap_or("").trim_end(), log.trim_start_matches("# AI Chat\n"));
                logs.insert(id, joined);
                let mut h = c["history"].as_array().cloned().unwrap_or_default();
                h.extend(v["history"].as_array().cloned().unwrap_or_default());
                c["history"] = Value::Array(h);
                if v["cli_session"].is_array() {
                    c["cli_session"] = v["cli_session"].clone();
                }
                *w = when;
            }
            None => {
                logs.insert(id, log);
                chats.push((when, v));
            }
        }
    }
    chats.sort_by_key(|(w, _)| *w);
    let current = chats.last().and_then(|(_, c)| c["id"].as_u64());
    let index = json!({"current": current, "chats": chats.into_iter().map(|(_, c)| c).collect::<Vec<_>>()});
    Loaded { index, logs, gathered: true }
}

impl Workbench {
    fn chat_store_dir(&self) -> Option<PathBuf> {
        Some(self.look_path.as_ref()?.parent()?.join("chats"))
    }

    /// Read the chats (once, when the look is set).
    pub(super) fn chat_store_load(&mut self) {
        if self.chat_store.loaded || self.chat_store.loading.is_some() {
            return;
        }
        let Some(dir) = self.chat_store_dir() else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(load(&dir));
        });
        self.chat_store.loading = Some(rx);
    }

    /// Each tick: the chats, once read, back; then written when they change.
    pub(super) fn chat_store_tick(&mut self, now: Instant) {
        if let Some(rx) = &self.chat_store.loading {
            let Ok(l) = rx.try_recv() else { return };
            self.chat_store.loading = None;
            self.chat_store.loaded = true;
            self.chat_store_apply(l);
            return;
        }
        if !self.chat_store.loaded || self.chat_store.checked.is_some_and(|t| now.duration_since(t) < Duration::from_secs(1)) {
            return;
        }
        self.chat_store.checked = Some(now);
        self.chat_store_save(false);
    }

    fn chat_store_apply(&mut self, l: Loaded) {
        let v = &l.index;
        let current = v["current"].as_u64();
        let mut shown: Option<ChatThread> = None;
        for c in v["chats"].as_array().into_iter().flatten() {
            let Some(id) = c["id"].as_u64() else { continue };
            if self.chats.iter().any(|t| t.id == id) || self.chat_meta.id == id {
                continue;
            }
            let t = ChatThread {
                id,
                title: c["title"].as_str().unwrap_or("").to_string(),
                log: l.logs.get(&id).cloned().unwrap_or_default(),
                history: msgs_from(&c["history"]),
                cli_session: session_from(&c["cli_session"]),
                saved: true,
            };
            if Some(id) == current {
                shown = Some(t);
            } else {
                self.chats.push(t);
            }
        }
        // The chat shown last time shows, unless one's going already.
        let busy = !self.chat_history.is_empty() || self.agent.is_some() || self.cli_agent.is_some();
        if let Some(t) = shown {
            if busy {
                self.chats.push(t);
            } else {
                self.chat_show_restored(t);
            }
        }
        // The AI box's unsent text and attachments.
        let b = &mut self.shell.chat_box;
        if b.text.is_empty() && b.attached.is_empty() {
            b.text = v["draft"].as_str().unwrap_or("").to_string();
            b.cursor = v["cursor"].as_u64().map_or(b.text.len(), |c| (c as usize).min(b.text.len()));
            while !b.text.is_char_boundary(b.cursor) {
                b.cursor -= 1;
            }
            b.attached = v["attached"].as_array().into_iter().flatten().filter_map(session::attach_from).collect();
        }
        // (A turn the AI was in the middle of: it goes on.)
        if let Some(r) = v["running"].as_object() {
            if current == Some(self.chat_meta.id) {
                self.chat_resume_turn(r.get("user").and_then(Value::as_str).unwrap_or("").to_string());
            }
        }
        // (Kept as read: written again only when something changes; the
        // first time, what was gathered is written now.)
        self.chat_store.last = if l.gathered { String::new() } else { self.chat_index_json().to_string() };
        if l.gathered {
            for t in &mut self.chats {
                t.saved = false;
            }
        }
        self.chat_store.written = if l.gathered { None } else { self.windows.iter().find(|w| w.special == Some("chat")).map(|w| (self.chat_meta.id, w.ed.doc.rope.len_chars(), w.ed.doc.version)) };
    }

    /// The index as it is now.
    fn chat_index_json(&self) -> Value {
        let mut chats: Vec<Value> = self
            .chats
            .iter()
            .map(|t| json!({"id": t.id, "title": t.title, "history": msgs_json(&t.history), "cli_session": t.cli_session.as_ref().map(|(k, i)| json!([k, i]))}))
            .collect();
        if !self.chat_meta.temporary {
            chats.push(json!({"id": self.chat_meta.id, "title": self.chat_meta.title, "history": msgs_json(&self.chat_history), "cli_session": self.chat_cli_session.as_ref().map(|(k, i)| json!([k, i]))}));
        }
        // (A turn going on now: next time it goes on.)
        let running = (self.agent.is_some() || self.cli_agent.is_some()).then(|| json!({"user": self.chat_running_user()}));
        json!({
            "current": (!self.chat_meta.temporary).then_some(self.chat_meta.id),
            "chats": chats,
            "draft": self.shell.chat_box.text,
            "cursor": self.shell.chat_box.cursor,
            "attached": self.shell.chat_box.attached.iter().map(session::attach_json).collect::<Vec<_>>(),
            "running": running,
        })
    }

    /// Write what changed (`wait`: before returning, the app's last moment).
    pub(super) fn chat_store_save(&mut self, wait: bool) {
        if !self.chat_store.loaded {
            return;
        }
        let Some(dir) = self.chat_store_dir() else { return };
        let index = self.chat_index_json().to_string();
        let mut writes: Vec<(PathBuf, String)> = Vec::new();
        // The shown chat's log, when it changed.
        if !self.chat_meta.temporary {
            if let Some(w) = self.windows.iter().find(|w| w.special == Some("chat")) {
                let ver = (self.chat_meta.id, w.ed.doc.rope.len_chars(), w.ed.doc.version);
                if self.chat_store.written != Some(ver) {
                    self.chat_store.written = Some(ver);
                    writes.push((dir.join(format!("{}.md", self.chat_meta.id)), w.ed.doc.rope.to_string()));
                }
            }
        }
        // The others' that changed.
        for t in &mut self.chats {
            if !t.saved {
                t.saved = true;
                writes.push((dir.join(format!("{}.md", t.id)), t.log.clone()));
            }
        }
        // (At the app's last moment it's written whatever: a write still on
        // its way mustn't be what's left.)
        if index == self.chat_store.last && writes.is_empty() && !wait {
            return;
        }
        if wait {
            if let Some(w) = self.windows.iter().find(|w| w.special == Some("chat")).filter(|_| !self.chat_meta.temporary) {
                if !writes.iter().any(|(p, _)| p.ends_with(format!("{}.md", self.chat_meta.id))) {
                    writes.push((dir.join(format!("{}.md", self.chat_meta.id)), w.ed.doc.rope.to_string()));
                }
            }
            for t in &self.chats {
                if !writes.iter().any(|(p, _)| p.ends_with(format!("{}.md", t.id))) {
                    writes.push((dir.join(format!("{}.md", t.id)), t.log.clone()));
                }
            }
        }
        self.chat_store.last = index.clone();
        let mut keep: HashSet<u64> = self.chats.iter().map(|t| t.id).collect();
        if !self.chat_meta.temporary {
            keep.insert(self.chat_meta.id);
        }
        self.chat_store.generation += 1;
        let generation = self.chat_store.generation;
        let newest = self.chat_store.newest.clone();
        let job = move || {
            let mut n = newest.lock().unwrap_or_else(|e| e.into_inner());
            if *n > generation {
                return;
            }
            *n = generation;
            let _ = std::fs::create_dir_all(&dir);
            for (p, t) in writes {
                let _ = std::fs::write(&p, t);
            }
            // (Deleted chats' logs go.)
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let id = e.file_name().to_string_lossy().strip_suffix(".md").and_then(|n| n.parse::<u64>().ok());
                if id.is_some_and(|id| !keep.contains(&id)) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
            let tmp = dir.join("index.json.tmp");
            if std::fs::write(&tmp, index).is_ok() {
                let _ = std::fs::rename(&tmp, dir.join("index.json"));
            }
        };
        if wait {
            job();
        } else {
            std::thread::spawn(job);
        }
    }

    /// The chat shown changed whole (another chat): its log written again.
    pub(super) fn session_chat_changed(&mut self) {
        self.chat_store.written = None;
    }

    /// A chat read from the store, shown (its meta, log, conversation).
    pub(super) fn chat_show_restored(&mut self, t: ChatThread) {
        self.chat_history = t.history;
        self.chat_cli_session = t.cli_session;
        self.chat_meta = ChatMeta { id: t.id, title: t.title, temporary: false };
        if self.chat_meta.title.is_empty() {
            if let Some(q) = self.chat_history.iter().find(|m| m.role == "user") {
                self.chat_meta.title = chat_threads::title_of(&q.content);
            } else if let Some(after) = t.log.split("## You").nth(1) {
                self.chat_meta.title = chat_threads::title_of(after);
            }
        }
        if t.log.trim().is_empty() {
            return;
        }
        if !self.windows.iter().any(|w| w.special == Some("chat")) {
            self.append_chat("");
        }
        if let Some(w) = self.windows.iter_mut().find(|w| w.special == Some("chat")) {
            w.ed.doc = Document::from_str(&chat_threads::log_cleaned(t.log));
            w.ed.folds.clear();
            w.ed.doc.dirty = false;
            w.ed.cursor = w.ed.doc.rope.len_chars();
            w.ed.line_bg = chat_line_colours(&w.ed.doc);
            if w.ed.area().h > 0 {
                w.ed.ensure_cursor_visible();
            }
        }
        // (Thinking folded away while it's hidden.)
        if !self.chat_show_thinking {
            self.chat_fold_thinking();
        }
        self.chat_present();
        self.layout_dock();
    }
}
