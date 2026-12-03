//! Several AI chats, as VS Code's and Cursor's: the chat shown is one of a
//! project's chats. Its title (from its first message) is in the chat's
//! top border with ▾: a click lists them all to switch to, New Chat and New
//! Temporary Chat; [+] starts a new one and [🗑] deletes the one shown. A
//! temporary chat is never kept: switched away from (or Turbine quit), it's
//! gone. Each chat keeps its log, its conversation and its CLI session.
//! The chat shown lives where it always has (the chat window, chat_history,
//! chat_cli_session); the others wait here.

use super::*;

/// A chat not shown now.
pub(super) struct ChatThread {
    pub id: u64,
    pub title: String,
    pub log: String,
    pub history: Vec<ChatMessage>,
    pub cli_session: Option<(String, String)>,
    /// Its log written to the session folder (chats/<id>.md) since it changed.
    pub saved: bool,
}

/// The chat shown.
pub(super) struct ChatMeta {
    pub id: u64,
    pub title: String,
    pub temporary: bool,
}

impl Default for ChatMeta {
    fn default() -> Self {
        ChatMeta { id: new_chat_id(), title: String::new(), temporary: false }
    }
}

/// A new chat's id: the time in ms, past the last one given (two chats in
/// one ms still differ).
fn new_chat_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as u64);
    let mut last = LAST.load(Ordering::SeqCst);
    loop {
        let id = now.max(last + 1);
        match LAST.compare_exchange(last, id, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return id,
            Err(l) => last = l,
        }
    }
}

/// A kept log as shown: a "thinking" line a restart left behind isn't
/// part of the chat.
pub(super) fn log_cleaned(log: String) -> String {
    let spin = |l: &str| l.chars().next().is_some_and(|c| ('\u{2800}'..='\u{28ff}').contains(&c)) && l.contains(" thinking");
    let long = |l: &str| l.starts_with("▶ ") && l.chars().count() > 70;
    if !log.lines().any(|l| spin(l) || long(l)) {
        return log;
    }
    // (And an older log's long steps - a whole file typed - kept short.)
    // (Its whole line under it, to unfold.)
    log.lines().filter(|l| !spin(l)).map(|l| if long(l) { format!("{}\n{}{}", super::cli_run::short_step(l), super::cli_run::STEP_TEXT, l.trim_start_matches("▶ ")) } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n"
}

/// A chat's title from its first message.
pub(super) fn title_of(q: &str) -> String {
    let line = q.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let mut t: String = line.chars().take(30).collect();
    if line.chars().count() > 30 {
        t.push('…');
    }
    t
}

impl Workbench {
    /// The shown chat's name for its border.
    pub(super) fn chat_title(&self) -> String {
        let t = if self.chat_meta.title.is_empty() { "New Chat".to_string() } else { self.chat_meta.title.clone() };
        if self.chat_meta.temporary { format!("{t} (temporary)") } else { t }
    }

    /// The first message names the chat.
    pub(super) fn chat_named(&mut self, q: &str) {
        if self.chat_meta.title.is_empty() {
            self.chat_meta.title = title_of(q);
        }
    }

    /// The top border's buttons: (place, what), in the chat part `r`.
    pub(super) fn chat_border_buttons(&self, r: Rect) -> Vec<(Rect, &'static str)> {
        // (At the edge's right end: thinking shown, new, delete.)
        let x = r.right() - 13;
        vec![(Rect::new(x, r.y, 3, 1), "chat.thinking"), (Rect::new(x + 4, r.y, 3, 1), "chat.new"), (Rect::new(x + 8, r.y, 3, 1), "chat.delete")]
    }

    /// The chat's [+] and delete on its part's top edge.
    pub(super) fn draw_chat_border(&self, c: &mut Canvas, r: Rect, theme: &Theme, focused: bool) {
        let s = &theme.scheme;
        let fs = if focused { s.frame_active } else { s.frame };
        let icons = theme.style.icons;
        for (b, what) in self.chat_border_buttons(r) {
            let label = match (what, icons) {
                ("chat.thinking", true) => if self.chat_show_thinking { "[\u{f0b02}]" } else { "[\u{f0b03}]" },
                ("chat.thinking", false) => if self.chat_show_thinking { "[T]" } else { "[t]" },
                ("chat.new", true) => "[\u{ea60}]",
                ("chat.new", false) => "[+]",
                (_, true) => "[\u{ea81}]",
                _ => "[×]",
            };
            c.print(b.x, b.y, label, fs);
        }
    }

    /// The chats to pick from, at `at`.
    pub(super) fn chat_list_popup(&mut self, at: Point) {
        let mut items: Vec<(String, String)> = vec![("+ New Chat".into(), String::new()), ("+ New Temporary Chat".into(), "not kept".into())];
        let mut acts: Vec<String> = vec!["chat:new".into(), "chat:temp".into()];
        items.push((format!("● {}", self.chat_title()), "shown".into()));
        acts.push("chat:none".into());
        for t in self.chats.iter().rev() {
            items.push((if t.title.is_empty() { "New Chat".into() } else { t.title.clone() }, format!("{} messages", t.history.iter().filter(|m| m.role == "user").count())));
            acts.push(format!("chat:switch:{}", t.id));
        }
        if !self.chats.is_empty() || !self.chat_history.is_empty() {
            items.push(("Delete This Chat".into(), String::new()));
            acts.push("chat:delete".into());
        }
        let mut popup = ListPopup::new(items);
        popup.max_rows = 18;
        popup.sel = 2;
        popup.place(at, self.screen());
        self.status_menu = Some((popup, at, acts));
    }

    /// A choice from the chats' list. True when it was one.
    pub(super) fn chat_thread_choice(&mut self, a: &str) -> bool {
        match a {
            "chat:new" => self.chat_new(false),
            "chat:temp" => self.chat_new(true),
            "chat:delete" => self.chat_delete(),
            "chat:none" => {}
            _ => {
                let Some(id) = a.strip_prefix("chat:switch:").and_then(|i| i.parse::<u64>().ok()) else { return false };
                self.chat_switch(id);
            }
        }
        true
    }

    /// Not while the AI works in this chat.
    fn chat_busy(&mut self) -> bool {
        let busy = self.agent.is_some() || self.cli_agent.is_some() || self.chat.sending.is_some();
        if busy {
            self.say("The AI is working in this chat: AI > Stop Agent first");
        }
        busy
    }

    /// The shown chat put away (a temporary one is dropped).
    fn chat_stash(&mut self) {
        let log = self.windows.iter().find(|w| w.special == Some("chat")).map(|w| w.ed.doc.rope.to_string()).unwrap_or_default();
        let history = std::mem::take(&mut self.chat_history);
        let cli_session = self.chat_cli_session.take();
        let meta = std::mem::take(&mut self.chat_meta);
        if meta.temporary || (history.is_empty() && !log.contains("## You")) {
            return;
        }
        self.chats.retain(|t| t.id != meta.id);
        self.chats.push(ChatThread { id: meta.id, title: meta.title, log, history, cli_session, saved: false });
    }

    /// Show a chat (its log, conversation, session) or a new empty one.
    pub(super) fn chat_show(&mut self, t: Option<ChatThread>, temporary: bool) {
        let (meta, log) = match t {
            Some(t) => {
                self.chat_history = t.history;
                self.chat_cli_session = t.cli_session;
                (ChatMeta { id: t.id, title: t.title, temporary: false }, t.log)
            }
            None => (ChatMeta { temporary, ..Default::default() }, "# AI Chat\n".to_string()),
        };
        self.chat_meta = meta;
        let log = log_cleaned(log);
        self.chat_streaming = None;
        self.chat_wait = None;
        if !self.windows.iter().any(|w| w.special == Some("chat")) {
            self.append_chat("");
        }
        if let Some(w) = self.windows.iter_mut().find(|w| w.special == Some("chat")) {
            w.ed.doc = Document::from_str(&log);
            w.ed.folds.clear();
            w.ed.doc.dirty = false;
            w.ed.cursor = w.ed.doc.rope.len_chars();
            w.ed.scroll_y = w.ed.doc.len_lines().saturating_sub(1);
            w.ed.ensure_cursor_visible();
            w.ed.line_bg = chat_line_colours(&w.ed.doc);
        }
        // (Thinking folded away while it's hidden.)
        if !self.chat_show_thinking {
            self.chat_fold_thinking();
        }
        self.chat_present();
        self.session_chat_changed();
        self.shell.focus = Focus::Chat;
    }

    pub(super) fn chat_new(&mut self, temporary: bool) {
        if self.chat_busy() {
            return;
        }
        self.chat_stash();
        self.chat_show(None, temporary);
        self.say(if temporary { "A temporary chat: not kept once you leave it" } else { "A new chat" });
    }

    pub(super) fn chat_switch(&mut self, id: u64) {
        if self.chat_busy() {
            return;
        }
        let Some(i) = self.chats.iter().position(|t| t.id == id) else { return };
        let t = self.chats.remove(i);
        self.chat_stash();
        self.chat_show(Some(t), false);
    }

    /// Delete the chat shown: the newest other one shows (or a new one).
    pub(super) fn chat_delete(&mut self) {
        if self.chat_busy() {
            return;
        }
        let gone = self.chat_title();
        self.chat_history.clear();
        self.chat_cli_session = None;
        self.chat_meta = ChatMeta::default();
        let next = self.chats.pop();
        self.chat_show(next, false);
        self.say(format!("Chat \"{gone}\" deleted"));
    }
}
