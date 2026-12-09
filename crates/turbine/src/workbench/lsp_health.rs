//! Language servers' health: what each wrote last (its log), why one
//! stopped, and starting it again. A server that stops is started again
//! (after 2, 4, 6 seconds) up to three times in ten minutes; then the
//! window says why and Edit > Restart Language Server tries once more.
//! All of it is per project: the same language's server in another
//! project starts as usual. It
//! used to be dropped for the rest of the session, with Turbine saying
//! there was no server at all (offering to install one).
//!
//! The `lsp` automation request reports all of it.

use super::*;
use std::collections::VecDeque;

/// Lines of a server's log kept.
const LOG_LINES: usize = 40;
/// Starts again before giving up (within `WINDOW`).
const RETRIES: u32 = 3;
const WINDOW: Duration = Duration::from_secs(600);
/// The wait before the nth start again: n times this.
const STEP: Duration = if cfg!(test) { Duration::from_millis(30) } else { Duration::from_secs(2) };

pub(super) struct Exit {
    pub why: String,
    pub count: u32,
    pub at: Instant,
    /// When it may start again (None: given up).
    pub retry_at: Option<Instant>,
}

#[derive(Default)]
pub(super) struct LspHealth {
    pub log: HashMap<LspKey, VecDeque<String>>,
    pub exits: HashMap<LspKey, Exit>,
    pub bin_check: Option<Instant>,
}

impl LspHealth {
    /// Not to be started (yet): it stopped a moment ago, or kept stopping.
    /// Only for that project: a server refused in one folder (a stray file
    /// in /tmp) mustn't keep it from the language's other projects.
    pub fn blocked(&self, key: &LspKey, now: Instant) -> bool {
        self.exits.get(key).is_some_and(|e| e.retry_at.is_none_or(|t| now < t))
    }

    /// Why this project's server stopped for good, if it did.
    pub fn gave_up(&self, key: &LspKey) -> Option<&Exit> {
        self.exits.get(key).filter(|e| e.retry_at.is_none())
    }

    pub fn note(&mut self, key: &LspKey, line: String) {
        let l = self.log.entry(key.clone()).or_default();
        l.push_back(line);
        while l.len() > LOG_LINES {
            l.pop_front();
        }
    }
}

impl Workbench {
    /// A server's last words to its log.
    pub(super) fn lsp_log(&mut self, key: &LspKey, line: String) {
        self.lsp_health.note(key, line);
    }

    /// A server stopped (or never started): start it again soon, or give
    /// up and say why.
    pub(super) fn lsp_stopped(&mut self, key: LspKey, why: String) {
        let name = self.lsp.remove(&key).map(|c| c.name().to_string()).unwrap_or_else(|| key.0.clone());
        // (Its files go to the new one from the start.)
        for w in &mut self.windows {
            if w.lsp_key.as_ref() == Some(&key) {
                w.lsp_key = None;
                w.lsp_sent = None;
            }
        }
        // ("closed its output" says little: its last log line says more.)
        let last = self.lsp_health.log.get(&key).and_then(|l| l.iter().rev().find(|s| !s.trim().is_empty())).cloned();
        let why = match last {
            Some(l) if why.contains("closed") || why.is_empty() => format!("{why}; its log: {}", l.trim()),
            _ => why,
        };
        let now = Instant::now();
        let e = self.lsp_health.exits.entry(key.clone()).or_insert(Exit { why: String::new(), count: 0, at: now, retry_at: None });
        if now.duration_since(e.at) > WINDOW {
            e.count = 0;
        }
        e.count += 1;
        e.why = why.clone();
        e.at = now;
        if e.count <= RETRIES {
            e.retry_at = Some(now + STEP * e.count);
            self.say(format!("{name} stopped ({why}): starting it again…"));
        } else {
            e.retry_at = None;
            self.say(format!("{name} keeps stopping: {why} (Edit > Restart Language Server)"));
        }
    }

    /// Restart any running language server whose executable was replaced on disk
    /// (e.g. `devloop` rebuilding `tessh` or a toolchain update), detected via
    /// `/proc/<pid>/exe` pointing to a ` (deleted)` binary on Linux.
    pub(super) fn lsp_watch_binaries(&mut self) {
        #[cfg(target_os = "linux")]
        {
            if self.lsp.is_empty() {
                return;
            }
            if self.lsp_health.bin_check.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                return;
            }
            self.lsp_health.bin_check = Some(Instant::now());
            let stale: Vec<LspKey> = self
                .lsp
                .iter()
                .filter_map(|(k, c)| {
                    let pid = c.pid()?;
                    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
                    exe.to_string_lossy().ends_with(" (deleted)").then(|| k.clone())
                })
                .collect();
            if stale.is_empty() {
                return;
            }
            let mut names = Vec::new();
            for k in &stale {
                if let Some(mut c) = self.lsp.remove(k) {
                    names.push(c.name().to_string());
                    c.shutdown();
                }
                self.lsp_health.exits.remove(k);
                for w in &mut self.windows {
                    if w.lsp_key.as_ref() == Some(k) {
                        w.lsp_key = None;
                        w.lsp_sent = None;
                    }
                }
            }
            names.dedup();
            self.say(format!("{} updated on disk: restarting…", names.join(", ")));
        }
    }

    /// Edit > Restart Language Server: the current file's server stopped
    /// and started afresh (one that gave up too).
    pub(super) fn lsp_restart(&mut self) {
        let Some(lang) = self.windows.last().and_then(|w| w.lang.clone()) else {
            self.say("This file has no language");
            return;
        };
        let keys: Vec<LspKey> = self.lsp.keys().filter(|k| k.0 == lang).cloned().collect();
        let mut names = Vec::new();
        for k in &keys {
            if let Some(mut c) = self.lsp.remove(k) {
                names.push(c.name().to_string());
                c.shutdown();
            }
        }
        self.lsp_health.exits.retain(|k, _| k.0 != lang);
        self.lsp_missing.remove(&lang);
        for w in &mut self.windows {
            if w.lsp_key.as_ref().is_some_and(|k| k.0 == lang) {
                w.lsp_key = None;
                w.lsp_sent = None;
            }
        }
        names.dedup();
        self.say(if names.is_empty() { format!("Starting {lang}'s language server…") } else { format!("Restarting {}…", names.join(", ")) });
    }

    /// The `lsp` request: every server, starting, stopped or missing.
    pub(super) fn lsp_report(&self) -> Value {
        let now = Instant::now();
        let log = |k: &LspKey| self.lsp_health.log.get(k).map(|l| l.iter().rev().take(20).rev().cloned().collect::<Vec<_>>()).unwrap_or_default();
        let servers: Vec<Value> = self
            .lsp
            .iter()
            .map(|(k, c)| {
                json!({
                    "lang": k.0, "root": k.1, "name": c.name(), "ready": c.is_ready(),
                    "waiting": c.waiting(), "pid": c.pid(), "log": log(k),
                })
            })
            .collect();
        let stopped: Vec<Value> = self
            .lsp_health
            .exits
            .iter()
            .filter(|(k, _)| !self.lsp.contains_key(*k))
            .map(|(k, e)| {
                json!({
                    "lang": k.0, "root": k.1, "why": e.why, "times": e.count,
                    "seconds_ago": now.duration_since(e.at).as_secs(),
                    "retry_in": e.retry_at.map(|t| t.saturating_duration_since(now).as_secs_f32()),
                    "gave_up": e.retry_at.is_none(), "log": log(k),
                })
            })
            .collect();
        let starting: Vec<Value> = self.lsp_starting.iter().map(|k| json!({"lang": k.0, "root": k.1})).collect();
        let mut missing: Vec<&String> = self.lsp_missing.iter().collect();
        missing.sort();
        json!({"ok": true, "servers": servers, "starting": starting, "stopped": stopped, "missing": missing})
    }
}
