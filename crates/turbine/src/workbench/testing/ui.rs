//! The Testing view's workbench side: the view and its toolbar, the
//! commands, a run's progress, debugging one test, and the lenses in the
//! editors.

use super::*;
use std::sync::mpsc::channel;
use crate::dock::Tab;
use turbine_ui::list::ListOut;

/// What a test lens in an editor does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workbench) enum TestLens {
    Run(usize),
    Debug(usize),
    Output(usize),
}

impl Workbench {
    pub(in crate::workbench) fn testing_tick(&mut self) {
        let root = self.shell.explorer.roots();
        let t = &mut self.testing;
        // (Looked for again: a folder added or changed, or a test file saved.)
        if t.root.as_ref() != Some(&root) {
            t.root = Some(root.clone());
            t.stale = Some(Instant::now() - Duration::from_secs(5));
            // (A look under way for the old folders: stopped, not waited for.)
            t.cancel.store(true, Ordering::Relaxed);
            t.finding = None;
        }
        // (A host still being connected to: once it is.)
        if t.finding.is_none() && t.stale.is_some_and(|s| s.elapsed() > Duration::from_millis(800)) && turbine_host::current().is_connected() {
            t.stale = None;
            let (tx, rx) = channel();
            t.cancel = Arc::new(AtomicBool::new(false));
            let cancel = t.cancel.clone();
            std::thread::spawn(move || {
                let _ = tx.send(discover(&root, &cancel));
            });
            t.finding = Some(rx);
        }
        if let Some(Ok(mut found)) = t.finding.as_ref().map(|rx| rx.try_recv()) {
            t.finding = None;
            // (What's known of each test stays: matched by file and name.)
            for n in &mut found {
                if let Some(o) = t.tests.iter().find(|o| o.same(n)) {
                    n.status = o.status;
                    n.message = o.message.clone();
                    n.at = o.at.clone();
                    n.output = o.output.clone();
                }
            }
            // (A run under way names its tests by name, not index: fine.)
            t.tests = found;
        }
        self.testing_poll_run();
        self.update_testing_view();
        self.testing_lenses();
    }

    /// What the run in progress said since last time.
    fn testing_poll_run(&mut self) {
        let Some(run) = &self.testing.run else { return };
        let evs: Vec<Ev> = run.rx.try_iter().collect();
        let mut text = String::new();
        let mut finished = false;
        for e in evs {
            let Some(run) = &mut self.testing.run else { break };
            match e {
                Ev::Start(k) => {
                    run.parse = Parse::default();
                    let j = run.jobs[k].clone();
                    text.push_str(&format!("> {}  ({})\n", j.cmd.join(" "), j.cwd.display()));
                    for t in self.testing.tests.iter_mut().filter(|t| t.group == j.group && j.tests.contains(&t.full)) {
                        t.status = Status::Running;
                    }
                }
                Ev::Line(k, l) => {
                    text.push_str(&l);
                    text.push('\n');
                    let mut out = Vec::new();
                    let g = run.jobs[k].group.clone();
                    match &g {
                        Group::Cargo { .. } => parse_rust(&mut run.parse, &l, &mut out),
                        Group::Pytest { .. } => parse_pytest(&mut run.parse, &l, &mut out),
                        Group::Go { import, .. } => parse_go(&mut run.parse, &l, import, &mut out),
                        Group::Js { .. } => {}
                    }
                    self.testing_verdicts(&g, out);
                }
                Ev::Report(k, json) => {
                    let g = run.jobs[k].group.clone();
                    let cwd = g.cwd();
                    for (file, v) in parse_js_report(&json) {
                        if let Some(t) = self.testing.tests.iter_mut().find(|t| t.group == g && t.full == v.full && (file.as_os_str().is_empty() || t.file == file)) {
                            apply(t, v, &cwd);
                        }
                    }
                    // (A file that couldn't run at all: its tests failed, with why.)
                    for (file, why) in js_file_errors(&json) {
                        for t in self.testing.tests.iter_mut().filter(|t| t.group == g && t.file == file) {
                            t.status = Status::Failed;
                            t.message = why.lines().next().map(str::to_string);
                            t.output = why.clone();
                        }
                    }
                }
                Ev::Done(k, r) => {
                    let mut out = Vec::new();
                    flush_rust(&mut run.parse, &mut out);
                    flush_pytest(&mut run.parse, &mut out);
                    let j = run.jobs[k].clone();
                    let loose = std::mem::take(&mut run.parse.loose);
                    let stopped = run.cancel.load(Ordering::SeqCst);
                    finished = k + 1 >= run.jobs.len();
                    self.testing_verdicts(&j.group, out);
                    // (Tests it never got to: its build failed, or it was stopped.)
                    let why = match &r {
                        Err(e) => e.clone(),
                        Ok(_) => loose.lines().find(|l| l.trim_start().starts_with("error")).unwrap_or("It didn't run (see Output)").trim().to_string(),
                    };
                    for t in self.testing.tests.iter_mut().filter(|t| t.group == j.group && j.tests.contains(&t.full) && matches!(t.status, Status::Running | Status::Queued)) {
                        if stopped {
                            t.status = Status::NotRun;
                        } else {
                            t.status = Status::Failed;
                            t.message = Some(why.clone());
                            t.output = loose.clone();
                            t.at = None;
                        }
                    }
                    if let Err(e) = r {
                        text.push_str(&format!("{e}\n"));
                    }
                }
            }
        }
        if !text.is_empty() {
            self.append_output(&text);
        }
        if !finished {
            return;
        }
        let run = self.testing.run.take().unwrap();
        for t in self.testing.tests.iter_mut().filter(|t| matches!(t.status, Status::Running | Status::Queued)) {
            t.status = Status::NotRun;
        }
        let ran: HashSet<(&Group, &String)> = run.jobs.iter().flat_map(|j| j.tests.iter().map(move |n| (&j.group, n))).collect();
        let of_run = |s: Status| self.testing.tests.iter().filter(|t| t.status == s && ran.contains(&(&t.group, &t.full))).count();
        let (p, f) = (of_run(Status::Passed), of_run(Status::Failed));
        let secs = run.started.elapsed().as_secs_f64();
        let msg = if run.cancel.load(Ordering::SeqCst) {
            "Tests stopped".to_string()
        } else if f > 0 {
            format!("Tests: {f} failed, {p} passed ({secs:.1} s)")
        } else {
            format!("Tests: {p} passed ({secs:.1} s)")
        };
        self.say(msg);
    }

    /// A runner's verdicts, on the tests they're about.
    fn testing_verdicts(&mut self, g: &Group, out: Vec<Verdict>) {
        let cwd = g.cwd();
        for v in out {
            let tests = &mut self.testing.tests;
            let hit: Vec<usize> = if let Some(rest) = v.full.strip_prefix('@') {
                // (A pytest skip: the test at or just above its place.)
                let (f, l) = rest.rsplit_once(':').unwrap_or((rest, "1"));
                let line = l.parse::<usize>().unwrap_or(1).saturating_sub(1);
                let file = cwd.join(f);
                tests.iter().enumerate().filter(|(_, t)| &t.group == g && t.file == file && t.line <= line + 2).max_by_key(|(_, t)| t.line).map(|(i, _)| i).into_iter().collect()
            } else if v.full.starts_with("::") {
                // (A pytest failure's section: by the end of its node id.)
                tests.iter().enumerate().filter(|(_, t)| &t.group == g && t.full.ends_with(&v.full)).map(|(i, _)| i).collect()
            } else {
                tests.iter().enumerate().filter(|(_, t)| &t.group == g && t.full == v.full).map(|(i, _)| i).collect()
            };
            for i in hit {
                let v2 = Verdict { full: v.full.clone(), status: v.status, message: v.message.clone(), at: v.at.clone(), output: v.output.clone() };
                apply(&mut tests[i], v2, &cwd);
            }
        }
    }

    // ---- the view ----------------------------------------------------------------------

    fn update_testing_view(&mut self) {
        let t = &mut self.testing;
        let roots = t.root.clone().unwrap_or_default();
        let mut rows = Vec::new();
        let mut refs = Vec::new();
        let mut k = 0;
        while k < t.tests.len() {
            let file = t.tests[k].file.clone();
            let end = k + t.tests[k..].iter().take_while(|x| x.file == file).count();
            let st = t.tests[k..end].iter().fold(Status::NotRun, |a, x| Status::combine(a, x.status));
            let folded = t.folded.contains(&file);
            // (Several folders: which one, first.)
            let base = roots.iter().find(|r| file.starts_with(r));
            let rel = base.and_then(|b| file.strip_prefix(b).ok()).unwrap_or(&file).display().to_string();
            let rel = match base.and_then(|b| b.file_name()) {
                Some(f) if roots.len() > 1 => format!("{} · {rel}", f.to_string_lossy()),
                _ => rel,
            };
            let failed = t.tests[k..end].iter().filter(|x| x.status == Status::Failed).count();
            let detail = if failed > 0 { format!("{failed}/{}", end - k) } else { format!("{}", end - k) };
            let mut r = Row::new(rel).icon(if folded { "▸" } else { "▾" }).detail(detail).bold();
            if let Some(c) = st.colour() {
                r = r.badge(st.mark(), c);
            }
            rows.push(r);
            refs.push(RowRef::File(file.clone()));
            if !folded {
                for (i, x) in t.tests.iter().enumerate().take(end).skip(k) {
                    let mut r = Row::new(x.name.clone()).indent(1).icon(x.status.mark()).detail(format!("{}", x.line + 1));
                    if let Some(c) = x.status.colour() {
                        r = r.fg(c);
                    }
                    rows.push(r);
                    refs.push(RowRef::Test(i));
                }
            }
            k = end;
        }
        if rows.is_empty() {
            let msg = if t.finding.is_some() || t.stale.is_some() { "Looking for tests…" } else { "No tests found (Rust, pytest, Go, Jest, Vitest)" };
            rows.push(Row::new(msg));
            refs.push(RowRef::File(PathBuf::new()));
        }
        if rows != t.shown {
            let sel = t.list.selected;
            t.list.set_rows(rows.clone());
            t.list.selected = sel.min(rows.len() - 1);
            t.shown = rows;
        }
        t.rows = refs;
    }

    /// The toolbar's buttons: (where, command, label).
    pub(in crate::workbench) fn testing_buttons(&self, row: Rect) -> Vec<(Rect, &'static str, &'static str)> {
        let all: &[(&str, &str)] = if self.testing.running() { &[("■ Stop", "testing.stop")] } else { &[("▶ All", "testing.run_all"), ("▶ Failed", "testing.run_failed"), ("↻", "testing.refresh")] };
        let mut x = row.x + 1;
        let mut out = Vec::new();
        for (label, cmd) in all {
            let w = str_width(label) as i32;
            if x + w > row.right() {
                break;
            }
            out.push((Rect::new(x, row.y, w, 1), *cmd, *label));
            x += w + 2;
        }
        out
    }

    pub(in crate::workbench) fn draw_testing(&mut self, c: &mut Canvas, inner: Rect, theme: &Theme, focused: bool) {
        let s = &theme.scheme;
        let row = Rect::new(inner.x, inner.y, inner.w, 1);
        c.fill(row, " ", s.panel);
        let mut end = row.x;
        for (r, _, label) in self.testing_buttons(row) {
            c.print(r.x, r.y, label, Style { fg: turbine_ui::list::readable(s.menu_hotkey.fg, s.panel.bg), ..s.panel });
            end = r.right();
        }
        // (How they went, at the right.)
        let (p, f, n) = self.testing.counts();
        let parts: Vec<(String, turbine_ui::theme::Color)> = if self.testing.running() {
            vec![("running…".into(), vga::YELLOW)]
        } else {
            let mut v = vec![(format!("✓{p}"), vga::LIGHT_GREEN), (format!("✗{f}"), vga::LIGHT_RED)];
            if n > 0 {
                v.push((format!("○{n}"), s.panel.fg));
            }
            v
        };
        let w: i32 = parts.iter().map(|(t, _)| str_width(t) as i32 + 1).sum();
        let mut x = row.right() - w;
        if x > end + 1 {
            for (t, colour) in parts {
                c.print(x, row.y, &t, Style { fg: turbine_ui::list::readable(colour, s.panel.bg), ..s.panel });
                x += str_width(&t) as i32 + 1;
            }
        }
        self.testing.list.draw(c, Rect::new(inner.x, inner.y + 1, inner.w, (inner.h - 1).max(0)), theme, focused);
    }

    pub(in crate::workbench) fn testing_mouse(&mut self, m: &MouseEvent, content: Rect) {
        if m.pos.y == content.y {
            if matches!(m.kind, MouseKind::Down(Button::Left)) {
                if let Some((_, cmd, _)) = self.testing_buttons(Rect::new(content.x, content.y, content.w, 1)).into_iter().find(|b| b.0.contains(m.pos)) {
                    self.run_command(cmd);
                }
            }
            return;
        }
        let area = self.testing.list.area;
        match self.testing.list.mouse(m) {
            ListOut::Activated(i) => self.testing_activate(i),
            // (A click on a file's fold mark folds it.)
            ListOut::Selected(i) if matches!(m.kind, MouseKind::Down(Button::Left)) && m.pos.x <= area.x + 2 => {
                if let Some(RowRef::File(_)) = self.testing.rows.get(i) {
                    self.testing_fold(i, None);
                }
            }
            _ => {}
        }
    }

    pub(in crate::workbench) fn testing_key(&mut self, k: &KeyEvent) {
        let sel = self.testing.list.selected;
        let ch = |c: char| (k.key == Key::Char(c) || k.key == Key::Char(c.to_ascii_uppercase())) && !k.mods.ctrl && !k.mods.alt;
        if ch('r') {
            return self.testing_run_row(sel, false);
        }
        if ch('d') {
            return self.testing_run_row(sel, true);
        }
        if ch('o') {
            return self.run_command("testing.show_output");
        }
        match (k.key, self.testing.rows.get(sel).cloned()) {
            (Key::Right, Some(RowRef::File(_))) if k.mods == Mods::NONE => return self.testing_fold(sel, Some(false)),
            (Key::Left, Some(RowRef::File(_))) if k.mods == Mods::NONE => return self.testing_fold(sel, Some(true)),
            (Key::Left, Some(RowRef::Test(i))) if k.mods == Mods::NONE => {
                let f = RowRef::File(self.testing.tests[i].file.clone());
                if let Some(r) = self.testing.rows.iter().position(|x| *x == f) {
                    self.testing.list.select(r);
                }
                return;
            }
            _ => {}
        }
        if let ListOut::Activated(i) = self.testing.list.key(k) {
            self.testing_activate(i);
        }
    }

    fn testing_fold(&mut self, row: usize, fold: Option<bool>) {
        let Some(RowRef::File(f)) = self.testing.rows.get(row).cloned() else { return };
        if f.as_os_str().is_empty() {
            return;
        }
        let want = fold.unwrap_or(!self.testing.folded.contains(&f));
        if want {
            self.testing.folded.insert(f);
        } else {
            self.testing.folded.remove(&f);
        }
        self.update_testing_view();
    }

    /// Enter on a row: a file folds or opens; a test goes to where it
    /// failed, else to itself.
    fn testing_activate(&mut self, row: usize) {
        match self.testing.rows.get(row).cloned() {
            Some(RowRef::File(_)) => self.testing_fold(row, None),
            Some(RowRef::Test(i)) => {
                let t = &self.testing.tests[i];
                let (p, line) = t.at.clone().filter(|(p, _)| !turbine_host::fs::local() || p.is_file()).unwrap_or((t.file.clone(), t.line));
                self.goto_file(&p, Some(line), 0);
            }
            None => {}
        }
    }

    fn testing_run_row(&mut self, row: usize, debug: bool) {
        match self.testing.rows.get(row).cloned() {
            Some(RowRef::File(f)) if !debug && !f.as_os_str().is_empty() => {
                let which = self.testing.in_file(&f).map(|(i, _)| i).collect();
                self.testing_run(which);
            }
            Some(RowRef::Test(i)) if debug => self.testing_debug(i),
            Some(RowRef::Test(i)) => self.testing_run(vec![i]),
            _ => {}
        }
    }

    /// Run these tests (indexes), in the background.
    pub(in crate::workbench) fn testing_run(&mut self, which: Vec<usize>) {
        if which.is_empty() {
            return self.say("No tests to run");
        }
        if self.testing.run.is_some() {
            return self.say("Tests are running already (Stop first)");
        }
        self.save_all_quietly();
        let root = self.shell.explorer.root.clone();
        let python = move |dir: &Path| notebook::venv_python(dir, &root).map(|p| p.display().to_string()).unwrap_or_else(|| "python3".into());
        let jobs = jobs_for(&self.testing.tests, &which, &python);
        self.testing.last = which.iter().map(|&i| (self.testing.tests[i].file.clone(), self.testing.tests[i].full.clone())).collect();
        for &i in &which {
            let t = &mut self.testing.tests[i];
            t.status = Status::Queued;
            t.message = None;
            t.at = None;
            t.output.clear();
        }
        // (The run's output in the Output window, from the top.)
        let o = self.special_window("output");
        self.windows[o].ed.doc = Document::from_str("");
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let pid = Arc::new(AtomicU32::new(0));
        let (c2, p2, j2) = (cancel.clone(), pid.clone(), jobs.clone());
        std::thread::spawn(move || run_jobs(j2, tx, c2, p2));
        self.say(format!("Running {} test{}…", which.len(), if which.len() == 1 { "" } else { "s" }));
        self.testing.run = Some(Run { jobs, rx, cancel, pid, parse: Parse::default(), started: Instant::now() });
    }

    fn testing_stop(&mut self) {
        let Some(run) = &self.testing.run else { return self.say("No tests are running") };
        run.cancel.store(true, Ordering::SeqCst);
        let pid = run.pid.load(Ordering::SeqCst);
        // (Its whole process group: cargo's test programs, pytest's workers.)
        #[cfg(unix)]
        if pid != 0 {
            unsafe {
                libc::kill(-(pid as i32), libc::SIGTERM);
            }
        }
        let _ = pid;
    }

    /// Debug one test (a Rust one built for it first, off the UI thread).
    pub(in crate::workbench) fn testing_debug(&mut self, i: usize) {
        let t = self.testing.tests[i].clone();
        self.save_all_quietly();
        match &t.group {
            Group::Cargo { dir, pkg, sel } => {
                if self.lens.build.is_some() {
                    return self.say("A build for debugging is under way already");
                }
                let mut cargo = vec!["test".to_string(), "-p".into(), pkg.clone()];
                cargo.extend(sel.iter().cloned());
                let (dir, full) = (dir.clone(), t.full.clone());
                self.say(format!("Building {} for debugging…", t.name));
                let (tx, rx) = channel();
                std::thread::spawn(move || {
                    let _ = tx.send(lens::cargo_debug_build(&cargo, &dir).map(|p| (p, vec![full, "--exact".into(), "--nocapture".into()], dir)));
                });
                self.lens.build = Some(rx);
            }
            Group::Pytest { root } => {
                let mut extra = json!({"type": "python", "request": "launch", "name": t.name, "module": "pytest", "args": [t.full, "-q", "-p", "no:cacheprovider"], "cwd": root, "console": "internalConsole", "justMyCode": false, "redirectOutput": true});
                if let Some(p) = notebook::venv_python(root, &self.shell.explorer.root) {
                    extra["python"] = json!(p);
                }
                let launch = Launch { cwd: root.clone(), name: t.name.clone(), extra, exact: true, ..Default::default() };
                self.spawn_debugger("python".into(), launch, t.name.clone(), None);
            }
            Group::Go { root, pkg, .. } => {
                let dir = root.join(pkg);
                let extra = json!({"type": "go", "request": "launch", "name": t.name, "mode": "test", "program": dir, "args": ["-test.run", format!("^{}$", t.full)], "cwd": dir});
                let launch = Launch { cwd: dir.clone(), name: t.name.clone(), extra, exact: true, ..Default::default() };
                self.spawn_debugger("go".into(), launch, t.name.clone(), None);
            }
            Group::Js { .. } => self.say("Debugging JavaScript tests isn't supported yet: run it instead"),
        }
    }

    /// The test the cursor's in: the nearest above it in its file.
    fn test_at_cursor(&self) -> Option<usize> {
        let w = &self.windows[self.editor_index()?];
        let p = w.ed.doc.path.as_ref()?;
        let line = w.ed.cursor_line_col().0;
        self.testing.in_file(p).filter(|(_, t)| t.line <= line).max_by_key(|(_, t)| t.line).map(|(i, _)| i)
    }

    /// The test chosen in the view (when it has the keys), else the one at
    /// the cursor.
    fn test_chosen(&self) -> Option<usize> {
        if self.shell.focus == Focus::View(Tab::Testing) {
            if let Some(RowRef::Test(i)) = self.testing.rows.get(self.testing.list.selected) {
                return Some(*i);
            }
        }
        self.test_at_cursor()
    }

    pub(in crate::workbench) fn testing_command(&mut self, cmd: &str) -> bool {
        match cmd {
            "view.testing" => {
                if self.shell.dock.side_of(Tab::Testing).is_none() {
                    self.shell.dock.add(Side::Left, Tab::Testing);
                }
                self.show_tab(Tab::Testing);
            }
            "testing.run_all" => {
                let all = (0..self.testing.tests.len()).collect();
                self.testing_run(all);
            }
            "testing.run_failed" => {
                let f: Vec<usize> = self.testing.tests.iter().enumerate().filter(|(_, t)| t.status == Status::Failed).map(|(i, _)| i).collect();
                if f.is_empty() {
                    self.say("No failed tests");
                } else {
                    self.testing_run(f);
                }
            }
            "testing.run_last" => {
                let last = self.testing.last.clone();
                let which: Vec<usize> = self.testing.tests.iter().enumerate().filter(|(_, t)| last.iter().any(|(f, n)| *f == t.file && *n == t.full)).map(|(i, _)| i).collect();
                if which.is_empty() {
                    self.say("No test run yet");
                } else {
                    self.testing_run(which);
                }
            }
            "testing.run_file" => {
                let Some(p) = self.editor_index().and_then(|i| self.windows[i].ed.doc.path.clone()) else { return true };
                let which: Vec<usize> = self.testing.in_file(&p).map(|(i, _)| i).collect();
                if which.is_empty() {
                    self.say("No tests in this file");
                } else {
                    self.testing_run(which);
                }
            }
            "testing.run_at_cursor" | "testing.debug_at_cursor" => match self.test_chosen() {
                Some(i) if cmd == "testing.debug_at_cursor" => self.testing_debug(i),
                Some(i) => self.testing_run(vec![i]),
                None => self.say("No test at the cursor"),
            },
            "testing.stop" => self.testing_stop(),
            "testing.refresh" => {
                self.testing.stale = Some(Instant::now() - Duration::from_secs(5));
                self.say("Looking for tests…");
            }
            "testing.show_output" => {
                let text = self.test_chosen().map(|i| &self.testing.tests[i]).filter(|t| !t.output.is_empty() || t.message.is_some()).map(|t| {
                    let mut s = format!("{} {}  ({}:{})\n", t.status.mark(), t.full, t.file.display(), t.line + 1);
                    if let Some(m) = &t.message {
                        s.push_str(&format!("\n{m}\n"));
                    }
                    if let Some((p, l)) = &t.at {
                        s.push_str(&format!("  at {}:{}\n", p.display(), l + 1));
                    }
                    if !t.output.is_empty() {
                        s.push('\n');
                        s.push_str(&t.output);
                        s.push('\n');
                    }
                    s
                });
                // (Else the whole run's, as it is.)
                let i = self.special_window("output");
                if let Some(text) = text {
                    let ed = &mut self.windows[i].ed;
                    ed.doc = Document::from_str(&text);
                    ed.cursor = 0;
                    ed.scroll_y = 0;
                }
                self.windows[i].ed.doc.dirty = false;
                self.layout_dock();
                let id = self.windows[i].win.id;
                self.shell.dock.show(Tab::Pane(id));
            }
            _ => return false,
        }
        true
    }

    // ---- in the editors ----------------------------------------------------------------

    /// Each editor's test lenses, shown again when what they're made of changes.
    fn testing_lenses(&mut self) {
        use std::hash::{Hash, Hasher};
        let ids: Vec<(u32, Option<PathBuf>)> = self.windows.iter().filter(|w| w.term.is_none() && w.special.is_none()).map(|w| (w.win.id, w.ed.doc.path.clone())).collect();
        for (id, p) in ids {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            if let Some(p) = &p {
                for (_, t) in self.testing.in_file(p) {
                    (t.line, t.status, &t.full).hash(&mut h);
                }
                for t in self.testing.tests.iter().filter(|t| t.status == Status::Failed && t.at.as_ref().is_some_and(|a| &a.0 == p)) {
                    (&t.at, &t.message).hash(&mut h);
                }
            }
            let sig = h.finish();
            if self.testing.lens_sig.get(&id) != Some(&sig) {
                self.testing.lens_sig.insert(id, sig);
                self.show_lenses(id);
            }
        }
        let live: HashSet<u32> = self.windows.iter().map(|w| w.win.id).collect();
        self.testing.lens_sig.retain(|id, _| live.contains(id));
    }

    /// A window's test lenses, line by line: (title, what it does).
    pub(in crate::workbench) fn test_lenses(&self, win: u32) -> BTreeMap<usize, Vec<(String, TestLens)>> {
        let mut map: BTreeMap<usize, Vec<(String, TestLens)>> = BTreeMap::new();
        let Some(p) = self.windows.iter().find(|w| w.win.id == win).and_then(|w| w.ed.doc.path.clone()) else { return map };
        for (i, t) in self.testing.in_file(&p) {
            let mark = if t.status == Status::NotRun { String::new() } else { format!("{} ", t.status.mark()) };
            let e = map.entry(t.line).or_default();
            e.push((format!("{mark}▶ Run Test"), TestLens::Run(i)));
            if t.lang != Lang::Js {
                e.push(("⚙ Debug Test".into(), TestLens::Debug(i)));
            }
        }
        // (Where each failed: its message, over that line.)
        for (i, t) in self.testing.tests.iter().enumerate() {
            if let (Status::Failed, Some((ap, line))) = (t.status, &t.at) {
                if *ap == p {
                    let msg: String = t.message.as_deref().and_then(|m| m.lines().next()).unwrap_or("failed").chars().take(100).collect();
                    map.entry(*line).or_default().push((format!("✗ {}: {msg}", t.name), TestLens::Output(i)));
                }
            }
        }
        map
    }

    /// The `k`th test lens on a line of window `i`: run it. How many test
    /// lenses that line has.
    pub(in crate::workbench) fn run_test_lens(&mut self, i: usize, line: usize, k: usize) -> usize {
        let win = self.windows[i].win.id;
        let lenses = self.test_lenses(win).remove(&line).unwrap_or_default();
        match lenses.get(k).map(|l| l.1) {
            Some(TestLens::Run(t)) => self.testing_run(vec![t]),
            Some(TestLens::Debug(t)) => self.testing_debug(t),
            Some(TestLens::Output(t)) => {
                if let Some(r) = self.testing.rows.iter().position(|r| *r == RowRef::Test(t)) {
                    self.testing.list.select(r);
                }
                let f = self.shell.focus;
                self.shell.focus = Focus::View(Tab::Testing);
                self.run_command("testing.show_output");
                self.shell.focus = f;
            }
            None => {}
        }
        lenses.len()
    }

    /// The status bar's item: how the tests went, once they've run.
    pub(in crate::workbench) fn testing_item(&self) -> Option<(String, String, String)> {
        if self.testing.running() {
            return Some(("⟳ Testing…".into(), "view.testing".into(), "Tests are running: the Testing view".into()));
        }
        let (p, f, _) = self.testing.counts();
        (p + f > 0).then(|| (format!("✓ {p} ✗ {f}"), "view.testing".into(), "Tests passed and failed: the Testing view".into()))
    }
}
