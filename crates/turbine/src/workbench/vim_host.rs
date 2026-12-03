//! Vim's keys for what the editor around the text does (the vim engine,
//! turbine-vi, edits the text): scrolling (Ctrl-D/U/F/B/E/Y, zz zt zb,
//! H M L), folds (za zc zo zR zM), the language server (gd gD gy gr gi K
//! Ctrl-]), problems and changes ([d ]d [c ]c [m ]m), editors (gt gT), the
//! jump list (Ctrl-O, Ctrl-I / Tab), comments (gcc; gc on a selection), and
//! what's under the cursor (gx a link, gf a file). Only in Normal mode (gc
//! in Visual too) with no operator waiting, so dd, gg, gu… stay vim's.

use super::*;

/// A key as vim names it ("d", "<C-d>").
fn vim_name(k: &KeyEvent) -> Option<String> {
    match k.key {
        Key::Char(c) if k.mods.ctrl && !k.mods.alt => Some(format!("<C-{}>", c.to_ascii_lowercase())),
        Key::Char(c) if !k.mods.alt => Some(c.to_string()),
        Key::Tab if k.mods == Mods::NONE => Some("<Tab>".into()),
        _ => None,
    }
}

/// The keys this layer takes (with what's pending before them), as the
/// commands they run ("" for the ones done here).
const KEYS: &[(&str, &str)] = &[
    ("<C-d>", ""), ("<C-u>", ""), ("<C-f>", ""), ("<C-b>", ""), ("<C-e>", ""), ("<C-y>", ""),
    ("H", ""), ("M", ""), ("L", ""), ("zz", ""), ("zt", ""), ("zb", ""),
    ("za", ""), ("zc", "view.fold"), ("zo", "view.unfold"), ("zR", "view.unfold_all"), ("zM", "view.fold_all"),
    ("gd", "go.definition"), ("gD", "go.definition"), ("<C-]>", "go.definition"), ("gy", "go.type_definition"),
    ("gr", "go.references"), ("gI", "go.implementation"), ("K", "lsp.hover"),
    ("[d", "go.prev_problem"), ("]d", "go.next_problem"), ("[c", "go.prev_change"), ("]c", "go.next_change"),
    ("[m", "go.prev_def"), ("]m", "go.next_def"),
    ("gt", "editor.next"), ("gT", "editor.prev"),
    ("<C-o>", "go.back"), ("<C-i>", "go.forward"), ("<Tab>", "go.forward"),
    ("gx", ""), ("gf", ""),
];

impl Workbench {
    /// One of those keys, for the front editor's vim: done. True when taken.
    pub(super) fn vim_host_key(&mut self, k: &KeyEvent) -> bool {
        let Some(name) = vim_name(k) else { return false };
        let Some(w) = self.windows.last() else { return false };
        let Some(s) = &w.vim else { return false };
        // (A : or / line being typed is its own: every key goes in it.)
        if s.cmd.kind != '\0' {
            return false;
        }
        let mode = s.vi.mode_name();
        let pending = s.vi.pending.clone();
        // (Prefixes vim itself has no use for, held here: z [ ] gc.)
        let held = std::mem::take(&mut self.vim_hold);
        let seq = format!("{held}{pending}{name}");
        if mode != "NORMAL" {
            return false;
        }
        if ["z", "[", "]"].contains(&seq.as_str()) {
            self.vim_clear_pending();
            self.vim_hold = seq;
            return true;
        }
        // (A prefix of one of them vim knows (g): vim keeps it pending.)
        let Some(&(_, cmd)) = KEYS.iter().find(|(s, _)| *s == seq) else { return false };
        self.vim_clear_pending();
        if !cmd.is_empty() {
            self.run_command(cmd);
            return true;
        }
        let Some(w) = self.windows.last_mut() else { return true };
        let ed = &mut w.ed;
        let h = ed.area().h.max(1);
        let (line, _) = ed.cursor_line_col();
        let first_non_blank = |ed: &EditorView, l: usize| {
            let start = ed.doc.rope.line_to_char(l);
            start + ed.doc.line(l).chars().take_while(|c| c.is_whitespace()).count()
        };
        let last = ed.doc.len_lines().saturating_sub(1);
        match seq.as_str() {
            // (Half a page / a page: the view and the cursor together.)
            "<C-d>" | "<C-u>" | "<C-f>" | "<C-b>" => {
                let n = if seq == "<C-d>" || seq == "<C-u>" { (h / 2).max(1) } else { (h - 2).max(1) } as usize;
                let down = seq == "<C-d>" || seq == "<C-f>";
                let to = if down { (line + n).min(last) } else { line.saturating_sub(n) };
                ed.scroll_y = if down { (ed.scroll_y + n).min(last) } else { ed.scroll_y.saturating_sub(n) };
                ed.cursor = first_non_blank(ed, to);
                ed.anchor = None;
                ed.ensure_cursor_visible();
            }
            // (A line of the view; the cursor stays unless it'd leave it.)
            "<C-e>" | "<C-y>" => {
                ed.scroll_y = if seq == "<C-e>" { (ed.scroll_y + 1).min(last) } else { ed.scroll_y.saturating_sub(1) };
                let top = ed.scroll_y;
                let bottom = (ed.scroll_y + h as usize).saturating_sub(1).min(last);
                if line < top {
                    ed.cursor = first_non_blank(ed, top);
                } else if line > bottom {
                    ed.cursor = first_non_blank(ed, bottom);
                }
            }
            "H" | "M" | "L" => {
                let top = ed.scroll_y;
                let bottom = (ed.scroll_y + h as usize).saturating_sub(1).min(last);
                let to = match seq.as_str() {
                    "H" => top,
                    "M" => (top + bottom) / 2,
                    _ => bottom,
                };
                ed.cursor = first_non_blank(ed, to);
            }
            "zz" => ed.scroll_y = line.saturating_sub(h as usize / 2),
            "zt" => ed.scroll_y = line,
            "zb" => ed.scroll_y = line.saturating_sub(h as usize - 1),
            "za" => {
                let folded = ed.folds.keys().any(|&a| a == line) || ed.folds.iter().any(|(&a, &b)| line > a && line <= b);
                self.run_command(if folded { "view.unfold" } else { "view.fold" });
            }
            "gx" | "gf" => {
                let word = Self::word_under_cursor(ed);
                if seq == "gx" || word.starts_with("http://") || word.starts_with("https://") {
                    if word.contains("://") {
                        self.open_in_browser(&word);
                    } else {
                        self.say("No link under the cursor");
                    }
                } else {
                    let base = w.ed.doc.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| self.shell.explorer.root.clone());
                    let p = if Path::new(&word).is_absolute() { PathBuf::from(&word) } else { base.join(&word) };
                    if p.is_file() {
                        self.open_path(&p);
                    } else {
                        self.say(format!("No file {word}"));
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// A `:` command Turbine carries out (the vim engine handed it on).
    pub(super) fn vim_host_ex(&mut self, name: &str, arg: &str, bang: bool) {
        // (The editors, in order: what :ls lists and :b N picks.)
        let editors: Vec<(u32, String, bool)> = self
            .windows
            .iter()
            .filter(|w| w.term.is_none() && w.special.is_none() && w.dock.is_none() && w.mirror.is_none_or(|m| m == w.win.id))
            .map(|w| (w.win.id, w.ed.doc.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| w.ed.doc.title()), w.ed.doc.dirty))
            .collect();
        match name {
            "buffer" => {
                if arg.is_empty() {
                    return;
                }
                let pick = match arg.parse::<usize>() {
                    Ok(n) => editors.get(n.saturating_sub(1)).map(|e| e.0),
                    Err(_) => editors.iter().find(|e| e.1.contains(arg)).map(|e| e.0),
                };
                match pick {
                    Some(id) => self.activate_window_id(id),
                    None => self.say(format!("E94: No matching buffer for {arg}")),
                }
            }
            "bdelete" | "bwipeout" | "tabclose" => {
                if self.windows.last().is_some_and(|w| w.ed.doc.dirty) && !bang {
                    self.say("E89: No write since last change (add ! to override)");
                } else if bang {
                    if let Some(w) = self.windows.last_mut() {
                        w.ed.doc.dirty = false;
                    }
                    self.run_command("window.close");
                } else {
                    self.run_command("window.close");
                }
            }
            "bfirst" | "brewind" | "tabfirst" | "tabrewind" => {
                if let Some(e) = editors.first() {
                    self.activate_window_id(e.0);
                }
            }
            "blast" | "tablast" => {
                if let Some(e) = editors.last() {
                    self.activate_window_id(e.0);
                }
            }
            "tabonly" => {
                let keep = self.windows.last().map(|w| w.win.id);
                let others: Vec<u32> = editors.iter().filter(|e| Some(e.0) != keep && (bang || !e.2)).map(|e| e.0).collect();
                let left = editors.iter().filter(|e| Some(e.0) != keep && e.2 && !bang).count();
                self.windows.retain(|w| !others.contains(&w.win.id));
                self.renumber();
                if left > 0 {
                    self.say("E445: Other window contains changes");
                }
            }
            "ls" | "buffers" | "files" | "tabs" => {
                let front = self.windows.last().map(|w| w.win.id);
                let list: Vec<String> = editors.iter().enumerate().map(|(i, e)| format!("{}{} {}{}", i + 1, if Some(e.0) == front { "%a" } else { "" }, e.1, if e.2 { " +" } else { "" })).collect();
                self.say(list.join("   "));
            }
            "terminal" => {
                if arg.is_empty() {
                    self.run_command("terminal.new");
                } else {
                    self.new_terminal(term_profiles::split_words(arg));
                    self.layout_dock();
                }
            }
            "shell" => self.run_command("terminal.new"),
            // (:!cmd: run in a terminal, its output there until Enter.)
            "!" => {
                if arg.is_empty() {
                    self.run_command("terminal.new");
                } else {
                    self.new_terminal(vec!["sh".into(), "-c".into(), format!("{arg}; echo; printf '[Press Enter]'; read _")]);
                    self.layout_dock();
                }
            }
            "make" => self.run_command("build.make"),
            "cnext" => self.run_command("go.next_problem"),
            "cprevious" | "cNext" => self.run_command("go.prev_problem"),
            "cfirst" | "crewind" | "clast" => {
                let rows: Vec<usize> = self.shell.problem_at.iter().enumerate().filter(|(_, p)| p.is_some()).map(|(i, _)| i).collect();
                let pick = if name == "clast" { rows.last() } else { rows.first() };
                match pick {
                    Some(&i) => self.problem_goto(i),
                    None => self.say("E42: No Errors"),
                }
            }
            "copen" | "cwindow" => self.run_command("view.problems"),
            "cclose" => {
                if self.shell.dock.bottom.visible {
                    self.run_command("view.panel");
                }
            }
            "grep" | "vimgrep" => {
                // (:vimgrep /pat/ files: the pattern between its slashes.)
                let pat = if let Some(rest) = arg.strip_prefix('/') { rest.split('/').next().unwrap_or("").to_string() } else { arg.split_whitespace().next().unwrap_or("").to_string() };
                if pat.is_empty() {
                    self.run_command("search.files");
                } else {
                    self.shell.search.query.set(&pat);
                    self.run_command("search.files");
                    let mut roots = vec![self.shell.explorer.root.clone()];
                    roots.extend(self.shell.explorer.extra.iter().cloned());
                    self.shell.search.run(&roots);
                }
            }
            "find" => self.open_palette(arg),
            "Explore" | "Vexplore" | "Sexplore" | "Lexplore" => self.run_command("view.files"),
            "cd" | "lcd" => {
                let base = self.windows.last().and_then(|w| w.ed.doc.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf))).unwrap_or_else(|| self.shell.explorer.root.clone());
                let p = if arg.is_empty() { std::env::var_os("HOME").map(PathBuf::from).unwrap_or(base) } else if arg.starts_with('/') { PathBuf::from(arg) } else if let Some(r) = arg.strip_prefix("~/") { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(r) } else { base.join(arg) };
                if p.is_dir() {
                    self.open_folder(&p);
                } else {
                    self.say(format!("E344: Can't find directory \"{arg}\""));
                }
            }
            "colorscheme" => {
                if arg.is_empty() {
                    self.run_command("options.theme");
                } else if turbine_ui::theme::Theme::all().iter().any(|(n, _)| n.eq_ignore_ascii_case(arg)) {
                    let n = turbine_ui::theme::Theme::all().into_iter().find(|(n, _)| n.eq_ignore_ascii_case(arg)).unwrap().0;
                    self.setting_set("theme", n);
                    self.save_look();
                } else {
                    self.say(format!("E185: Cannot find color scheme '{arg}'"));
                }
            }
            "help" => self.run_command("help.vim"),
            // (:vert split / :vert new: side by side.)
            "vertical" | "botright" | "aboveleft" | "topleft" => {
                let word = arg.split_whitespace().next().unwrap_or("");
                let rest = arg[word.len()..].trim();
                if ["sp", "spl", "spli", "split", "new", "vs", "vsplit"].contains(&word) {
                    if rest.is_empty() {
                        if word.starts_with('n') {
                            self.new_window(Document::new());
                        } else if let Some(i) = self.windows.iter().rposition(|w| w.term.is_none() && w.special.is_none() && w.dock.is_none()) {
                            let id = self.mirror_window(i);
                            let _ = id;
                        }
                    } else {
                        self.open_path(Path::new(rest));
                    }
                    self.arrange_split(name == "vertical");
                } else {
                    self.say(format!("Not here: :{name} {arg}"));
                }
            }
            _ => self.say(format!("E492: Not an editor command: {name}")),
        }
    }

    /// `:r !cmd`, `:w !cmd`, `:{range}!cmd`: the command run off the UI
    /// thread (on the file's host, in its folder); its output applied when
    /// it's done (vim_shell_tick).
    pub(super) fn vim_shell(&mut self, kind: String, cmd: String, l1: usize, l2: usize, input: String) {
        let Some(w) = self.windows.last() else { return };
        let id = w.win.id;
        let dir = w.ed.doc.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| self.shell.explorer.root.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let c = cmd.clone();
        std::thread::spawn(move || {
            use std::io::Write;
            let r = (|| -> std::io::Result<std::process::Output> {
                let mut p = turbine_host::command("sh").args(["-c", c.as_str()]).current_dir(dir).build();
                p.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
                let mut child = p.spawn()?;
                if let Some(mut si) = child.stdin.take() {
                    let _ = si.write_all(input.as_bytes());
                }
                child.wait_with_output()
            })();
            let _ = tx.send(r.map_err(|e| e.to_string()));
        });
        self.say(format!("Running {cmd}…"));
        self.vim_shell_jobs.push((id, kind, cmd, l1, l2, rx));
    }

    /// Each tick: shell commands done, their output where it goes.
    pub(super) fn vim_shell_tick(&mut self) {
        let mut done = Vec::new();
        self.vim_shell_jobs.retain(|j| match j.5.try_recv() {
            Ok(r) => {
                done.push((j.0, j.1.clone(), j.2.clone(), j.3, j.4, r));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        for (id, kind, cmd, l1, l2, r) in done {
            let out = match r {
                Ok(o) => o,
                Err(e) => {
                    self.say(format!("E282: Can't run {cmd}: {e}"));
                    continue;
                }
            };
            let stdout = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            let failed = !out.status.success();
            if kind == "write" {
                // (Its output to read: the Output panel, and its first line said.)
                self.append_output(&format!("> {cmd}\n{stdout}{stderr}\n"));
                let first = stdout.lines().chain(stderr.lines()).next().unwrap_or("").to_string();
                self.say(if failed { format!("shell returned {}: {first}", out.status.code().unwrap_or(-1)) } else { first });
                continue;
            }
            if failed && stdout.is_empty() {
                self.say(format!("shell returned {}: {}", out.status.code().unwrap_or(-1), stderr.lines().next().unwrap_or("")));
                continue;
            }
            let Some(w) = self.windows.iter_mut().find(|w| w.win.id == id) else { continue };
            let ed = &mut w.ed;
            let last = ed.doc.len_lines().saturating_sub(1);
            let body = stdout.strip_suffix('\n').unwrap_or(&stdout).to_string();
            let n = if body.is_empty() { 0 } else { body.split('\n').count() };
            let c = ed.cursor;
            if kind == "read" {
                // (Under line l2: at the next line's start, or the text's end.)
                let at_line = l2.min(last);
                let at = ed.doc.rope.line_to_char(at_line) + ed.doc.line(at_line).chars().count();
                ed.doc.insert(at, &format!("\n{body}"), c);
                ed.cursor = ed.doc.rope.line_to_char((at_line + 1).min(ed.doc.len_lines().saturating_sub(1)));
            } else {
                // (filter: lines l1..=l2 become its output.)
                let (a_line, b_line) = (l1.min(last), l2.min(last));
                let a = ed.doc.rope.line_to_char(a_line);
                let b = ed.doc.rope.line_to_char(b_line) + ed.doc.line(b_line).chars().count();
                ed.doc.replace(a, b, &body, c);
                ed.cursor = ed.doc.rope.line_to_char(a_line.min(ed.doc.len_lines().saturating_sub(1)));
            }
            ed.anchor = None;
            self.say(format!("{n} line{} {}", if n == 1 { "" } else { "s" }, if kind == "read" { "read" } else { "filtered" }));
        }
    }

    /// The non-blank run under the cursor (a path, a link), its brackets
    /// and quotes left off.
    fn word_under_cursor(ed: &EditorView) -> String {
        let (line, _) = ed.cursor_line_col();
        let text = ed.doc.line(line);
        let start = ed.doc.rope.line_to_char(line);
        let at = ed.cursor.saturating_sub(start);
        let chars: Vec<char> = text.chars().collect();
        let stop = |c: char| c.is_whitespace() || "\"'<>()[]{},;`".contains(c);
        let mut a = at.min(chars.len());
        while a > 0 && !stop(chars[a - 1]) {
            a -= 1;
        }
        let mut b = at.min(chars.len());
        while b < chars.len() && !stop(chars[b]) {
            b += 1;
        }
        chars[a..b].iter().collect::<String>().trim_end_matches(['.', ':']).to_string()
    }

    /// What vim had pending goes (this layer took the keys).
    fn vim_clear_pending(&mut self) {
        if let Some(s) = self.windows.last_mut().and_then(|w| w.vim.as_mut()) {
            s.vi.pending.clear();
            s.vi.clear_keys();
        }
    }


}
