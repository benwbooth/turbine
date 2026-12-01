//! Code lenses (VS Code's): what the language server says about a line —
//! "3 references", "▶ Run | Debug" — dimmed after it, each a link. Asked
//! for when typing pauses, the ones near the view filled in (resolved);
//! a click runs its command: the server's own commands by the server,
//! references in the Search view, rust-analyzer's Run in a terminal and
//! Debug after a build (off the UI thread) in the debugger.

use super::*;
use turbine_services::lsp::CodeLens;

/// Lenses being filled in at once, at most.
const RESOLVING: usize = 24;

#[derive(Default)]
pub(super) struct Lenses {
    pub off: bool,
    /// Requests out: window -> (server, id, version).
    req: HashMap<u32, (LspKey, i64, u64)>,
    /// Each window's lenses, for the version they're of.
    by_win: HashMap<u32, (u64, Vec<CodeLens>)>,
    /// Resolves out: (server, id) -> (window, version, which).
    resolving: HashMap<(LspKey, i64), (u32, u64, usize)>,
    /// None came back (a server still loading): when, and how often, so
    /// it's asked again a few seconds on (a few times).
    empty: HashMap<u32, (u64, Instant, u32)>,
    /// A Debug lens's build: the program it made, its arguments, folder.
    pub(super) build: Option<Receiver<Result<(PathBuf, Vec<String>, PathBuf), String>>>,
}

impl Lenses {
    pub fn busy(&self) -> bool {
        self.build.is_some()
    }
}

impl Workbench {
    pub(super) fn lens_tick(&mut self) {
        // (A lens clicked in an editor.)
        for i in 0..self.windows.len() {
            if let Some((line, k)) = self.windows[i].ed.lens_click.take() {
                // (A merge conflict's lenses first, then the tests', then the server's.)
                let n = self.conflict_lens(i, line, k);
                if k >= n {
                    let m = self.run_test_lens(i, line, k - n);
                    if k - n >= m {
                        self.run_lens(i, line, k - n - m);
                    }
                }
            }
        }
        if let Some(Ok(r)) = self.lens.build.as_ref().map(|rx| rx.try_recv()) {
            self.lens.build = None;
            match r {
                Ok((program, args, cwd)) => {
                    let launch = Launch { program, args, cwd, extra: json!({"sourceLanguages": ["rust"]}), ..Default::default() };
                    self.launch_debugger("rust".into(), launch);
                }
                Err(e) => self.say(e),
            }
        }
        if self.lens.off {
            return;
        }
        let Some(i) = self.editor_index() else { return };
        let w = &self.windows[i];
        let (Some(key), Some(path)) = (w.lsp_key.clone(), w.ed.doc.path.clone()) else { return };
        let (id, v, top) = (w.win.id, w.ed.doc.version, w.ed.scroll_y);
        let idle = self.lspx.changed.get(&id).is_some_and(|(cv, t)| *cv == v && t.elapsed() > Duration::from_millis(500));
        let ready = self.lsp.get(&key).is_some_and(|c| c.is_ready() && c.is_open(&path)) && w.lsp_sent == Some(v);
        if !idle || !ready {
            return;
        }
        let have = self.lens.by_win.get(&id).is_some_and(|(lv, _)| *lv == v);
        let again = self.lens.empty.get(&id).is_some_and(|(ev, t, n)| *ev == v && *n < 8 && t.elapsed() > Duration::from_secs(3));
        if again {
            self.lens.by_win.remove(&id);
        }
        if (!have || again) && self.lens.req.get(&id).is_none_or(|r| r.2 != v) {
            let Some(c) = self.lsp.get_mut(&key) else { return };
            match c.code_lens(&path) {
                Some(rid) => {
                    self.lens.req.insert(id, (key, rid, v));
                }
                // (No lenses from this server: none asked for again.)
                None => {
                    self.lens.by_win.insert(id, (v, Vec::new()));
                }
            }
            return;
        }
        // The ones near the view, filled in.
        let Some((_, lenses)) = self.lens.by_win.get(&id).filter(|(lv, _)| *lv == v) else { return };
        let near = top.saturating_sub(20)..top + 150;
        let out = self.lens.resolving.values().filter(|r| r.0 == id && r.1 == v).count();
        let want: Vec<(usize, Value)> = lenses
            .iter()
            .enumerate()
            .filter(|(k, l)| l.command.is_none() && near.contains(&(l.line as usize)) && !self.lens.resolving.values().any(|r| *r == (id, v, *k)))
            .take(RESOLVING.saturating_sub(out))
            .map(|(k, l)| (k, l.raw.clone()))
            .collect();
        let Some(c) = self.lsp.get_mut(&key) else { return };
        for (k, raw) in want {
            let Some(rid) = c.resolve_code_lens(&raw) else { break };
            self.lens.resolving.insert((key.clone(), rid), (id, v, k));
        }
    }

    /// A server's lenses, or one filled in. True when it was one.
    pub(super) fn lens_event(&mut self, key: &LspKey, e: &LspEvent) -> bool {
        match e {
            LspEvent::CodeLenses { id, lenses } => {
                let Some((win, v)) = self.lens.req.iter().find(|(_, r)| (&r.0, r.1) == (key, *id)).map(|(w, r)| (*w, r.2)) else { return true };
                self.lens.req.remove(&win);
                self.lens.resolving.retain(|_, r| r.0 != win);
                if lenses.is_empty() {
                    let n = self.lens.empty.get(&win).filter(|e| e.0 == v).map_or(0, |e| e.2) + 1;
                    self.lens.empty.insert(win, (v, Instant::now(), n));
                } else {
                    self.lens.empty.remove(&win);
                }
                let mut lenses = lenses.clone();
                lenses.sort_by_key(|l| l.line);
                self.lens.by_win.insert(win, (v, lenses));
                self.show_lenses(win);
            }
            LspEvent::CodeLensResolved { id, lens } => {
                let Some((win, v, k)) = self.lens.resolving.remove(&(key.clone(), *id)) else { return true };
                if let Some((lv, ls)) = self.lens.by_win.get_mut(&win) {
                    if *lv == v && k < ls.len() {
                        let line = ls[k].line;
                        ls[k] = CodeLens { line, ..lens.clone() };
                    }
                }
                self.show_lenses(win);
            }
            LspEvent::Refresh => {
                self.lens.by_win.retain(|w, _| !self.windows.iter().any(|x| x.win.id == *w && x.lsp_key.as_ref() == Some(key)));
                self.lens.req.retain(|_, r| &r.0 != key);
                return false;
            }
            _ => return false,
        }
        true
    }

    /// A window's lenses with titles, line by line, for its editor to show.
    /// (A test's Run and Debug from the server are left to the Testing
    /// view's own, which show how it went.)
    fn shown_lenses(&self, win: u32) -> Vec<&CodeLens> {
        let path = self.windows.iter().find(|w| w.win.id == win).and_then(|w| w.ed.doc.path.clone());
        let tests: HashSet<usize> = path.as_deref().map(|p| self.testing.in_file(p).map(|(_, t)| t.line).collect()).unwrap_or_default();
        let ours = |l: &CodeLens| {
            let t = lens_title(l.title.as_deref().unwrap_or(""));
            tests.contains(&(l.line as usize)) && (t.contains("Run Test") || t.contains("Debug"))
        };
        self.lens.by_win.get(&win).map(|(_, ls)| ls.iter().filter(|l| l.title.as_deref().is_some_and(|t| !t.trim().is_empty()) && !ours(l)).collect()).unwrap_or_default()
    }

    pub(super) fn show_lenses(&mut self, win: u32) {
        // (A merge conflict's first, then the server's.)
        let mut map: BTreeMap<usize, Vec<String>> = self.conflict_titles(win);
        for (line, ts) in self.test_lenses(win) {
            map.entry(line).or_default().extend(ts.into_iter().map(|t| t.0));
        }
        for l in self.shown_lenses(win) {
            map.entry(l.line as usize).or_default().push(lens_title(l.title.as_deref().unwrap_or("")));
        }
        let v = self.lens.by_win.get(&win).map(|(v, _)| *v).unwrap_or(u64::MAX);
        if let Some(w) = self.windows.iter_mut().find(|w| w.win.id == win) {
            w.ed.lenses = map;
            w.ed.lenses_version = v;
        }
    }

    /// Lenses off (or on again): gone from the editors, asked for afresh.
    pub(super) fn set_lenses(&mut self, on: bool) {
        self.lens.off = !on;
        self.lens.by_win.clear();
        self.lens.req.clear();
        self.lens.resolving.clear();
        self.lens.empty.clear();
        for w in &mut self.windows {
            w.ed.lenses.clear();
            w.ed.lenses_version = u64::MAX;
        }
        // (A merge conflict's stay.)
        let ids: Vec<u32> = self.windows.iter().map(|w| w.win.id).collect();
        for id in ids {
            self.show_lenses(id);
        }
    }

    /// Run the `k`th lens shown on a line of window `i`.
    fn run_lens(&mut self, i: usize, line: usize, k: usize) {
        let win = self.windows[i].win.id;
        let Some(lens) = self.shown_lenses(win).into_iter().filter(|l| l.line as usize == line).nth(k).cloned() else { return };
        let Some(cmd) = lens.command.clone() else { return };
        let title = lens_title(lens.title.as_deref().unwrap_or(""));
        let name = cmd["command"].as_str().unwrap_or("").to_string();
        let args = cmd["arguments"].as_array().cloned().unwrap_or_default();
        // (The server's own command: it runs it.)
        if let Some(key) = self.windows[i].lsp_key.clone() {
            if let Some(c) = self.lsp.get_mut(&key).filter(|c| c.runs_command(&name)) {
                c.execute_command(&cmd);
                self.say(title);
                return;
            }
        }
        match name.as_str() {
            // (One place: there.)
            "rust-analyzer.gotoLocation" => {
                let Some(l) = args.first() else { return };
                if let Some(p) = l["uri"].as_str().and_then(lsp::uri_to_path) {
                    let at = &l["range"]["start"];
                    self.goto_file(&p, Some(at["line"].as_u64().unwrap_or(0) as usize), at["character"].as_u64().unwrap_or(0) as usize);
                }
            }
            "rust-analyzer.runSingle" | "rust-analyzer.debugSingle" => {
                let Some(r) = args.first().filter(|r| r["kind"] == "cargo") else {
                    self.say(format!("{title}: not a Cargo runnable"));
                    return;
                };
                let strs = |v: &Value| v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect::<Vec<_>>()).unwrap_or_default();
                let cargo = strs(&r["args"]["cargoArgs"]);
                let exe = strs(&r["args"]["executableArgs"]);
                let cwd = r["args"]["cwd"].as_str().or(r["args"]["workspaceRoot"].as_str()).map(PathBuf::from).unwrap_or_else(|| self.shell.explorer.root.clone());
                if name.ends_with("runSingle") {
                    self.save_all_quietly();
                    let mut line = format!("cd {} && cargo", sh_quote(&cwd.display().to_string()));
                    for a in &cargo {
                        line.push(' ');
                        line.push_str(&sh_quote(a));
                    }
                    if !exe.is_empty() {
                        line.push_str(" --");
                        for a in &exe {
                            line.push(' ');
                            line.push_str(&sh_quote(a));
                        }
                    }
                    self.new_terminal(vec!["sh".into(), "-c".into(), format!("{line}; echo; echo '[{}]'; read _", r["label"].as_str().unwrap_or("done"))]);
                } else {
                    if self.lens.build.is_some() {
                        self.say("A build for debugging is under way already");
                        return;
                    }
                    self.save_all_quietly();
                    self.say(format!("Building {} for debugging…", r["label"].as_str().unwrap_or("it")));
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(cargo_debug_build(&cargo, &cwd).map(|p| (p, exe, cwd)));
                    });
                    self.lens.build = Some(rx);
                }
            }
            _ => {
                // (A list of places among its arguments: references,
                // implementations — shown in the Search view.)
                let places: Vec<(PathBuf, usize)> = args
                    .iter()
                    .filter_map(Value::as_array)
                    .flatten()
                    .filter_map(|l| {
                        let uri = l["uri"].as_str().or(l["targetUri"].as_str())?;
                        let range = if l["range"].is_object() { &l["range"] } else { &l["targetSelectionRange"] };
                        Some((lsp::uri_to_path(uri)?, range["start"]["line"].as_u64().unwrap_or(0) as usize))
                    })
                    .collect();
                if !places.is_empty() {
                    self.shell.search.show_places(&title, places);
                    self.run_command("view.search");
                    self.shell.search.in_field = false;
                } else if args.iter().any(|a| a.as_array().is_some_and(|a| a.is_empty())) {
                    self.say(format!("{title}: none"));
                } else {
                    self.say(format!("{title}: Turbine can't run {name} yet"));
                }
            }
        }
    }
}

/// A lens's title as shown: VS Code's icon names ("$(play)") as marks.
fn lens_title(t: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(at) = rest.find("$(") {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find(')') else { break };
        let icon = &rest[at + 2..at + end];
        out.push_str(match icon {
            "play" | "run" | "debug-start" => "▶",
            "debug" | "debug-alt" | "bug" => "⚙",
            "references" => "⇄",
            _ => "",
        });
        rest = &rest[at + end + 1..];
    }
    out.push_str(rest);
    out.replace('\u{fe0e}', "").trim().to_string()
}

/// Quoted for sh, when it needs it.
fn sh_quote(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=+@,".contains(c)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// Build what a Cargo runnable runs, with debug information, and find the
/// program it made (a test's binary for `cargo test`). Runs off the UI
/// thread.
pub(super) fn cargo_debug_build(cargo: &[String], cwd: &Path) -> Result<PathBuf, String> {
    let mut args: Vec<String> = cargo.to_vec();
    match args.first().map(String::as_str) {
        Some("test") => args.insert(1, "--no-run".into()),
        Some("run") => args[0] = "build".into(),
        Some("bench") => args.insert(1, "--no-run".into()),
        _ => {}
    }
    args.push("--message-format=json".into());
    let out = std::process::Command::new("cargo").args(&args).current_dir(cwd).stdin(std::process::Stdio::null()).output().map_err(|e| format!("cargo: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut program = None;
    let mut first_error = None;
    for line in text.lines() {
        let Ok(m) = serde_json::from_str::<Value>(line) else { continue };
        match m["reason"].as_str() {
            Some("compiler-artifact") => {
                if let Some(p) = m["executable"].as_str() {
                    program = Some(PathBuf::from(p));
                }
            }
            Some("compiler-message") if first_error.is_none() && m["message"]["level"] == "error" => {
                first_error = m["message"]["message"].as_str().map(String::from);
            }
            _ => {}
        }
    }
    if !out.status.success() {
        return Err(format!("Build failed: {}", first_error.unwrap_or_else(|| String::from_utf8_lossy(&out.stderr).lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("cargo failed").to_string())));
    }
    program.ok_or_else(|| "The build made no program to debug".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_and_quoting() {
        assert_eq!(lens_title("$(play) Run Test"), "▶ Run Test");
        assert_eq!(lens_title("▶\u{fe0e} Run"), "▶ Run");
        assert_eq!(sh_quote("tests::a"), "tests::a");
        assert_eq!(sh_quote("it's"), "'it'\\''s'");
    }

    /// (Runs cargo: `cargo test -p turbine -- --ignored debug_builds`.)
    #[test]
    #[ignore]
    fn debug_builds_find_the_test_program() {
        let dir = std::env::temp_dir().join(format!("turbine-lens-build-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"lb\"\nversion = \"0.1.0\"\nedition = \"2021\"\n").unwrap();
        std::fs::write(dir.join("src/main.rs"), "fn main() {}\n#[test]\nfn t() {}\n").unwrap();
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let test = cargo_debug_build(&args(&["test", "--package", "lb", "--bin", "lb"]), &dir).unwrap();
        assert!(test.starts_with(dir.join("target/debug/deps")) && test.exists(), "{test:?}");
        let run = cargo_debug_build(&args(&["run", "--package", "lb", "--bin", "lb"]), &dir).unwrap();
        assert_eq!(run, dir.join("target/debug/lb"));
        std::fs::write(dir.join("src/main.rs"), "fn main() { nope }\n").unwrap();
        let err = cargo_debug_build(&args(&["run", "--package", "lb", "--bin", "lb"]), &dir).unwrap_err();
        assert!(err.contains("nope"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
