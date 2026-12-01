//! The Testing view (VS Code's Test Explorer). The project's tests are
//! found by reading its files: Rust's #[test]s, pytest's test_ functions,
//! Go's TestXxx and Jest/Vitest's test() and it(). They're shown file by
//! file with how each last went.
//!
//! Tests run all together, one file's, one test, only the failed ones, or
//! the last run again; one can be debugged. Runs go off the UI thread and
//! their output is read line by line as it comes, into the Output window.
//! Each test in an editor gets "▶ Run Test | ⚙ Debug Test" above it, and
//! a failure's message shows as a lens over the line that failed.
//!
//! Keys (VS Code's): Ctrl+; then A (all), C (at the cursor), Ctrl+C (debug
//! at the cursor), F (failed), L (last run again), Ctrl+O (output). In the
//! view: Enter goes to a test, R runs, D debugs, O shows the output.
//!
//! This file finds tests, runs them and reads what the runners say; ui.rs
//! is the view and the editors' side.

use super::*;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, LazyLock};
use turbine_ui::list::Row;

mod ui;

/// Files read looking for tests, and folders looked in, at most.
const MAX_FILES: usize = 20_000;
const MAX_DIRS: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Lang {
    Rust,
    Python,
    Go,
    Js,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Status {
    NotRun,
    Queued,
    Running,
    Passed,
    Failed,
    Skipped,
}

impl Status {
    pub fn mark(self) -> &'static str {
        match self {
            Status::NotRun => "○",
            Status::Queued => "◌",
            Status::Running => "⟳",
            Status::Passed => "✓",
            Status::Failed => "✗",
            Status::Skipped => "–",
        }
    }
    fn colour(self) -> Option<turbine_ui::theme::Color> {
        match self {
            Status::Passed => Some(vga::LIGHT_GREEN),
            Status::Failed => Some(vga::LIGHT_RED),
            Status::Running | Status::Queued => Some(vga::YELLOW),
            Status::NotRun | Status::Skipped => None,
        }
    }
    /// Several as one (a file's): a failure wins, then running, then passed.
    fn combine(a: Status, b: Status) -> Status {
        let rank = |s| match s {
            Status::Failed => 5,
            Status::Running => 4,
            Status::Queued => 3,
            Status::Passed => 2,
            Status::Skipped => 1,
            Status::NotRun => 0,
        };
        if rank(a) >= rank(b) { a } else { b }
    }
}

/// How a test is run: the tests of one group run with one command.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Group {
    /// A Cargo package's target: the package's folder and name, and which
    /// target (--lib, --test x, --bin x).
    Cargo { dir: PathBuf, pkg: String, sel: Vec<String> },
    /// pytest, from its root folder.
    Pytest { root: PathBuf },
    /// A Go package: the module's folder, the package ("./x"), and its
    /// import path (as `go test -json` names it).
    Go { root: PathBuf, pkg: String, import: String },
    /// Jest or Vitest, one file, from its package's folder.
    Js { dir: PathBuf, runner: &'static str, file: PathBuf },
}

impl Group {
    /// The folder its runner names places from.
    fn cwd(&self) -> PathBuf {
        match self {
            Group::Cargo { dir, .. } => dir.clone(),
            Group::Pytest { root } => root.clone(),
            Group::Go { root, pkg, .. } => root.join(pkg),
            Group::Js { dir, .. } => dir.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Test {
    pub lang: Lang,
    pub group: Group,
    pub file: PathBuf,
    /// The line it's on (from 0).
    pub line: usize,
    /// Its name as shown.
    pub name: String,
    /// Its name as the runner knows it: a Rust path, a pytest node id,
    /// Go's TestXxx, Jest's full title.
    pub full: String,
    pub status: Status,
    /// Why it failed, and where (a line from 0).
    pub message: Option<String>,
    pub at: Option<(PathBuf, usize)>,
    pub output: String,
}

impl Test {
    fn new(lang: Lang, group: Group, file: &Path, line: usize, name: String, full: String) -> Test {
        Test { lang, group, file: file.to_path_buf(), line, name, full, status: Status::NotRun, message: None, at: None, output: String::new() }
    }
    fn same(&self, o: &Test) -> bool {
        self.file == o.file && self.full == o.full
    }
}

/// A command that runs some tests.
#[derive(Clone, Debug)]
pub(super) struct Job {
    pub group: Group,
    pub cmd: Vec<String>,
    pub cwd: PathBuf,
    /// Jest/Vitest's report, written here.
    pub report: Option<PathBuf>,
    /// The tests it runs (their runner's names).
    pub tests: Vec<String>,
}

enum Ev {
    Start(usize),
    Line(usize, String),
    Report(usize, String),
    Done(usize, Result<bool, String>),
}

/// What's being read from a job's output just now.
#[derive(Default)]
struct Parse {
    /// A failure's section (Rust's "---- x stdout ----", pytest's "___ x ___").
    section: Option<String>,
    buf: String,
    /// Output not about any one test (a build failing).
    loose: String,
}

struct Run {
    jobs: Vec<Job>,
    rx: Receiver<Ev>,
    cancel: Arc<AtomicBool>,
    pid: Arc<AtomicU32>,
    parse: Parse,
    started: Instant,
}

#[derive(Clone, Debug, PartialEq)]
enum RowRef {
    File(PathBuf),
    Test(usize),
}

#[derive(Default)]
pub(super) struct Testing {
    pub tests: Vec<Test>,
    pub list: ListView,
    rows: Vec<RowRef>,
    folded: HashSet<PathBuf>,
    /// The folder the tests were looked for in, and a look under way.
    root: Option<Vec<PathBuf>>,
    finding: Option<Receiver<Vec<Test>>>,
    /// Stops the look under way (the folders changed).
    cancel: Arc<AtomicBool>,
    /// A file saved (or Refresh): look again, a moment on.
    stale: Option<Instant>,
    run: Option<Run>,
    /// The last run's tests, for Run Last again.
    last: Vec<(PathBuf, String)>,
    /// The list as last shown (not set again for nothing).
    shown: Vec<Row>,
    /// What each editor's test lenses were made from, as last shown.
    lens_sig: HashMap<u32, u64>,
}

impl Testing {
    pub fn busy(&self) -> bool {
        self.finding.is_some() || self.run.is_some() || self.stale.is_some()
    }
    pub fn running(&self) -> bool {
        self.run.is_some()
    }
    /// Passed, failed, and not run yet (skipped ones aren't counted).
    pub fn counts(&self) -> (usize, usize, usize) {
        let n = |s: Status| self.tests.iter().filter(|t| t.status == s).count();
        (n(Status::Passed), n(Status::Failed), n(Status::NotRun))
    }
    /// A file was saved: if it could have tests, look again.
    pub fn file_saved(&mut self, p: &Path) {
        let could = matches!(p.extension().and_then(|e| e.to_str()), Some("rs" | "py" | "go" | "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs"));
        if could && self.root.as_ref().is_some_and(|rs| rs.iter().any(|r| p.starts_with(r))) {
            self.stale = Some(Instant::now());
        }
    }
    /// The tests in a file, with their indexes.
    pub fn in_file<'a>(&'a self, p: &'a Path) -> impl Iterator<Item = (usize, &'a Test)> + 'a {
        self.tests.iter().enumerate().filter(move |(_, t)| t.file == p)
    }
}

// ---- finding the tests (off the UI thread) -------------------------------------------

/// Folders never looked in.
fn skip_dir(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "target" | "node_modules" | "__pycache__" | "dist" | "build" | "result" | "venv" | "vendor")
}

/// Every test under a folder.
/// Every test in the workspace's folders, folder by folder.
pub(super) fn discover(roots: &[PathBuf], cancel: &AtomicBool) -> Vec<Test> {
    roots.iter().flat_map(|r| discover_in(r, cancel)).collect()
}

fn discover_in(root: &Path, cancel: &AtomicBool) -> Vec<Test> {
    let mut files = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    let mut seen = 0;
    'walk: while let Some(d) = dirs.pop() {
        seen += 1;
        if seen > MAX_DIRS || cancel.load(Ordering::Relaxed) {
            break;
        }
        // (On the window's host.)
        let Ok(rd) = turbine_host::fs::read_dir(&d) else { continue };
        for e in rd {
            let name = e.name.clone();
            if e.meta.is_dir {
                if !skip_dir(&name) && !e.meta.is_symlink {
                    dirs.push(e.path);
                }
            } else if e.meta.is_file && wanted(&name) {
                files.push(e.path);
                if files.len() >= MAX_FILES {
                    break 'walk;
                }
            }
        }
    }
    files.sort();
    let mut ctx = Ctx { root: root.to_path_buf(), ..Default::default() };
    let mut out = Vec::new();
    for f in files {
        let Ok(text) = turbine_host::fs::read_to_string(&f) else { continue };
        out.extend(tests_in(&f, &text, &mut ctx));
    }
    out
}

fn wanted(name: &str) -> bool {
    name.ends_with(".rs") || (name.ends_with(".py") && (name.starts_with("test_") || name.ends_with("_test.py"))) || name.ends_with("_test.go") || js_test_file(name)
}

fn js_test_file(name: &str) -> bool {
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\.(test|spec)\.(m?[jt]sx?|cjs)$").unwrap());
    RE.is_match(name)
}

/// What's been learned about folders (their Cargo.toml, go.mod, ...).
#[derive(Default)]
struct Ctx {
    root: PathBuf,
    cargo: HashMap<PathBuf, Option<(PathBuf, String)>>,
    gomod: HashMap<PathBuf, Option<(PathBuf, String)>>,
    pkgjson: HashMap<PathBuf, Option<(PathBuf, Option<&'static str>)>>,
    pyroot: HashMap<PathBuf, PathBuf>,
}

/// The nearest folder (up to the root) with a file `name` that `read`
/// makes something of; remembered for each folder asked about.
fn nearest<T: Clone>(cache: &mut HashMap<PathBuf, Option<(PathBuf, T)>>, root: &Path, dir: &Path, name: &str, read: impl Fn(&str) -> Option<T>) -> Option<(PathBuf, T)> {
    if let Some(v) = cache.get(dir) {
        return v.clone();
    }
    let mut found = None;
    for d in dir.ancestors() {
        if let Some(v) = turbine_host::fs::read_to_string(d.join(name)).ok().and_then(|t| read(&t)) {
            found = Some((d.to_path_buf(), v));
            break;
        }
        if d == root || !d.starts_with(root) {
            break;
        }
    }
    cache.insert(dir.to_path_buf(), found.clone());
    found
}

/// The tests in one file.
fn tests_in(f: &Path, text: &str, ctx: &mut Ctx) -> Vec<Test> {
    let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let dir = f.parent().unwrap_or(Path::new(".")).to_path_buf();
    let root = ctx.root.clone();
    if name.ends_with(".rs") {
        if !text.contains("test") {
            return Vec::new();
        }
        let Some((pdir, pkg)) = nearest(&mut ctx.cargo, &root, &dir, "Cargo.toml", |t| {
            let v: toml::Table = t.parse().ok()?;
            v.get("package")?.get("name")?.as_str().map(String::from)
        }) else {
            return Vec::new();
        };
        let Some((mods, sel)) = rust_target(&pdir, &pkg, f) else { return Vec::new() };
        return rust_scan(text)
            .into_iter()
            .map(|(line, inner, n)| {
                let full = mods.iter().chain(inner.iter()).chain(std::iter::once(&n)).cloned().collect::<Vec<_>>().join("::");
                Test::new(Lang::Rust, Group::Cargo { dir: pdir.clone(), pkg: pkg.clone(), sel: sel.clone() }, f, line, n, full)
            })
            .collect();
    }
    if name.ends_with(".py") {
        let proot = ctx
            .pyroot
            .entry(dir.clone())
            .or_insert_with(|| {
                for d in dir.ancestors() {
                    if ["pytest.ini", "pyproject.toml", "setup.cfg", "tox.ini", "setup.py"].iter().any(|n| turbine_host::fs::exists(d.join(n))) {
                        return d.to_path_buf();
                    }
                    if d == root || !d.starts_with(&root) {
                        break;
                    }
                }
                root.clone()
            })
            .clone();
        let rel = f.strip_prefix(&proot).unwrap_or(f).to_string_lossy().replace('\\', "/");
        return py_scan(text)
            .into_iter()
            .map(|(line, class, n)| {
                let (full, shown) = match &class {
                    Some(c) => (format!("{rel}::{c}::{n}"), format!("{c}.{n}")),
                    None => (format!("{rel}::{n}"), n),
                };
                Test::new(Lang::Python, Group::Pytest { root: proot.clone() }, f, line, shown, full)
            })
            .collect();
    }
    if name.ends_with("_test.go") {
        let Some((mroot, module)) = nearest(&mut ctx.gomod, &root, &dir, "go.mod", |t| t.lines().find_map(|l| l.trim().strip_prefix("module ").map(|m| m.trim().trim_matches('"').to_string()))) else {
            return Vec::new();
        };
        let rel = dir.strip_prefix(&mroot).unwrap_or(Path::new("")).to_string_lossy().replace('\\', "/");
        let (pkg, import) = if rel.is_empty() { (".".to_string(), module.clone()) } else { (format!("./{rel}"), format!("{module}/{rel}")) };
        return go_scan(text).into_iter().map(|(line, n)| Test::new(Lang::Go, Group::Go { root: mroot.clone(), pkg: pkg.clone(), import: import.clone() }, f, line, n.clone(), n)).collect();
    }
    if js_test_file(name) {
        let runner = |t: &str| {
            Some(if t.contains("vitest") {
                Some("vitest")
            } else if t.contains("jest") {
                Some("jest")
            } else {
                None
            })
        };
        let Some((pdir, Some(runner))) = nearest(&mut ctx.pkgjson, &root, &dir, "package.json", runner) else { return Vec::new() };
        return js_scan(text).into_iter().map(|(line, n, full)| Test::new(Lang::Js, Group::Js { dir: pdir.clone(), runner, file: f.to_path_buf() }, f, line, n, full)).collect();
    }
    Vec::new()
}

/// A Rust file's module path in its crate, and the Cargo target it's in.
fn rust_target(pdir: &Path, pkg: &str, f: &Path) -> Option<(Vec<String>, Vec<String>)> {
    let rel = f.strip_prefix(pdir).ok()?;
    let parts: Vec<String> = rel.iter().map(|s| s.to_string_lossy().into_owned()).collect();
    let stem = |s: &str| s.trim_end_matches(".rs").to_string();
    match parts.first().map(String::as_str) {
        Some("tests") if parts.len() == 2 => Some((Vec::new(), vec!["--test".into(), stem(&parts[1])])),
        Some("tests") if parts.len() == 3 && parts[2] == "main.rs" => Some((Vec::new(), vec!["--test".into(), parts[1].clone()])),
        Some("src") if parts.len() >= 3 && parts[1] == "bin" => {
            let bin = if parts.len() == 3 { stem(&parts[2]) } else { parts[2].clone() };
            Some((Vec::new(), vec!["--bin".into(), bin]))
        }
        Some("src") => {
            let n = parts.len();
            let mods: Vec<String> = parts[1..]
                .iter()
                .enumerate()
                .filter(|(k, p)| !(k + 2 == n && matches!(p.as_str(), "lib.rs" | "main.rs" | "mod.rs")))
                .map(|(_, p)| stem(p))
                .collect();
            let lib = turbine_host::fs::exists(pdir.join("src/lib.rs"));
            let sel = if lib && rel != Path::new("src/main.rs") { vec!["--lib".to_string()] } else { vec!["--bin".to_string(), pkg.to_string()] };
            Some((mods, sel))
        }
        _ => None,
    }
}

/// Rust source with comments and the insides of strings and characters
/// blanked (lines kept), so braces and words in them don't count.
fn rust_clean(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let blank = |out: &mut String, ch: char| out.push(if ch == '\n' { '\n' } else { ' ' });
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        let next = c.get(i + 1).copied();
        if ch == '/' && next == Some('/') {
            while i < c.len() && c[i] != '\n' {
                out.push(' ');
                i += 1;
            }
            continue;
        }
        if ch == '/' && next == Some('*') {
            let mut depth = 0;
            while i < c.len() {
                if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    blank(&mut out, c[i]);
                    i += 1;
                }
            }
            continue;
        }
        // Raw strings: r"..", r#".."#, br#".."#.
        if (ch == 'r' || (ch == 'b' && next == Some('r'))) && (i == 0 || !(c[i - 1].is_alphanumeric() || c[i - 1] == '_')) {
            let mut j = i + if ch == 'b' { 2 } else { 1 };
            let mut hashes = 0;
            while c.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if c.get(j) == Some(&'"') {
                out.push_str(&" ".repeat(j - i + 1));
                i = j + 1;
                while i < c.len() {
                    if c[i] == '"' && (0..hashes).all(|h| c.get(i + 1 + h) == Some(&'#')) {
                        out.push_str(&" ".repeat(hashes + 1));
                        i += hashes + 1;
                        break;
                    }
                    blank(&mut out, c[i]);
                    i += 1;
                }
                continue;
            }
        }
        if ch == '"' {
            out.push(' ');
            i += 1;
            while i < c.len() {
                if c[i] == '\\' {
                    out.push(' ');
                    if let Some(&n) = c.get(i + 1) {
                        blank(&mut out, n);
                    }
                    i += 2;
                    continue;
                }
                if c[i] == '"' {
                    out.push(' ');
                    i += 1;
                    break;
                }
                blank(&mut out, c[i]);
                i += 1;
            }
            continue;
        }
        // A character ('{', '\''), not a lifetime ('a).
        if ch == '\'' {
            let len = if next == Some('\\') {
                c.get(i + 2..).and_then(|r| r.iter().skip(1).position(|&x| x == '\'')).map(|p| p + 4)
            } else if c.get(i + 2) == Some(&'\'') {
                Some(3)
            } else {
                None
            };
            if let Some(n) = len.filter(|n| *n <= 12 && i + n <= c.len()) {
                out.push_str(&" ".repeat(n));
                i += n;
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }
    out
}

/// A Rust file's tests: (line, the modules they're in inside the file, name).
fn rust_scan(text: &str) -> Vec<(usize, Vec<String>, String)> {
    static FN: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?:^|\s)fn\s+([A-Za-z_][A-Za-z0-9_]*)").unwrap());
    static MOD: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{").unwrap());
    let clean = rust_clean(text);
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut mods: Vec<(String, i32)> = Vec::new();
    let mut pending = false;
    for (i, line) in clean.lines().enumerate() {
        let t = line.trim();
        let mut rest = t;
        // Attributes: a test's marks the next fn.
        while let Some(a) = rest.strip_prefix("#[") {
            let end = a.find(']').unwrap_or(a.len());
            let path = a[..end].split('(').next().unwrap_or("").trim();
            if path.ends_with("test") || path == "test_case" {
                pending = true;
            }
            rest = a.get(end + 1..).unwrap_or("").trim_start();
        }
        if pending {
            if let Some(m) = FN.captures(rest) {
                out.push((i, mods.iter().map(|m| m.0.clone()).collect(), m[1].to_string()));
                pending = false;
            } else if !rest.is_empty() {
                pending = false;
            }
        }
        if let Some(m) = MOD.captures(t) {
            mods.push((m[1].to_string(), depth));
        }
        for ch in line.chars() {
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth -= 1;
                while mods.last().is_some_and(|(_, d)| depth <= *d) {
                    mods.pop();
                }
            }
        }
    }
    out
}

/// A Python file's tests: (line, class, name).
fn py_scan(text: &str) -> Vec<(usize, Option<String>, String)> {
    static DEF: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^(\s*)(?:async\s+)?def\s+(test\w*)\s*\(").unwrap());
    static ANYDEF: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^(\s*)(?:async\s+)?def\s").unwrap());
    static CLASS: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^class\s+(\w+)").unwrap());
    let mut out = Vec::new();
    let mut class: Option<String> = None;
    let mut method_indent: Option<usize> = None;
    for (i, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 {
            if let Some(m) = CLASS.captures(line) {
                class = m[1].starts_with("Test").then(|| m[1].to_string());
                method_indent = None;
                continue;
            }
            if !t.starts_with('@') && !t.starts_with(')') {
                class = None;
            }
        }
        let Some(d) = ANYDEF.captures(line) else { continue };
        let ind = d[1].len();
        if class.is_some() && ind > 0 && method_indent.is_none() {
            method_indent = Some(ind);
        }
        let Some(m) = DEF.captures(line) else { continue };
        if ind == 0 {
            out.push((i, None, m[2].to_string()));
        } else if let Some(c) = &class {
            if Some(ind) == method_indent {
                out.push((i, Some(c.clone()), m[2].to_string()));
            }
        }
    }
    out
}

/// A Go file's tests: (line, name).
fn go_scan(text: &str) -> Vec<(usize, String)> {
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^func\s+(Test\w*)\s*\(\s*\w+\s+\*testing\.T\s*\)").unwrap());
    text.lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let n = RE.captures(l)?[1].to_string();
            // (TestXxx: not "Testable".)
            n[4..].chars().next().is_none_or(|c| !c.is_lowercase()).then_some((i, n))
        })
        .collect()
}

/// A Jest/Vitest file's tests: (line, title, full title with its describes).
fn js_scan(text: &str) -> Vec<(usize, String, String)> {
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"^(\s*)(describe|test|it)(?:\.(?:only|skip|concurrent|todo))?\s*\(\s*(?:'((?:\\.|[^'\\])*)'|"((?:\\.|[^"\\])*)"|`((?:\\.|[^`\\])*)`)"#).unwrap());
    let mut out = Vec::new();
    let mut stack: Vec<(usize, String)> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let Some(m) = RE.captures(line) else { continue };
        let indent = m[1].len();
        let title = m.get(3).or(m.get(4)).or(m.get(5)).map(|x| x.as_str().replace("\\'", "'").replace("\\\"", "\"")).unwrap_or_default();
        while stack.last().is_some_and(|(d, _)| *d >= indent) {
            stack.pop();
        }
        if &m[2] == "describe" {
            stack.push((indent, title));
        } else {
            let full = stack.iter().map(|s| s.1.as_str()).chain(std::iter::once(title.as_str())).collect::<Vec<_>>().join(" ");
            out.push((i, title, full));
        }
    }
    out
}

// ---- running them -----------------------------------------------------------------------

/// The commands that run these tests (indexes into `tests`), a group at a
/// time; a whole group's run without naming its tests.
fn jobs_for(tests: &[Test], which: &[usize], python: &dyn Fn(&Path) -> String) -> Vec<Job> {
    let mut groups: Vec<(Group, Vec<usize>)> = Vec::new();
    for &i in which {
        let g = &tests[i].group;
        match groups.iter_mut().find(|(x, _)| x == g) {
            Some((_, v)) => v.push(i),
            None => groups.push((g.clone(), vec![i])),
        }
    }
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
    let mut out = Vec::new();
    for (g, idx) in groups {
        let whole = tests.iter().filter(|t| t.group == g).count() == idx.len();
        let names: Vec<String> = idx.iter().map(|&i| tests[i].full.clone()).collect();
        let (cmd, cwd, report) = match &g {
            Group::Cargo { dir, pkg, sel } => {
                let mut c = s(&["cargo", "test", "-p", pkg]);
                c.extend(sel.iter().cloned());
                c.push("--no-fail-fast".into());
                if !whole {
                    c.push("--".into());
                    c.push("--exact".into());
                    c.extend(names.iter().cloned());
                }
                (c, dir.clone(), None)
            }
            Group::Pytest { root } => {
                let mut c = vec![python(root)];
                c.extend(s(&["-m", "pytest", "-rA", "--tb=short", "-q", "--color=no", "-p", "no:cacheprovider"]));
                if !whole {
                    c.extend(names.iter().cloned());
                }
                (c, root.clone(), None)
            }
            Group::Go { root, pkg, .. } => {
                let mut c = s(&["go", "test", "-json", "-count=1"]);
                if !whole {
                    c.push("-run".into());
                    c.push(format!("^({})$", names.join("|")));
                }
                c.push(pkg.clone());
                (c, root.clone(), None)
            }
            Group::Js { dir, runner, file } => {
                let report = std::env::temp_dir().join(format!("turbine-tests-{}-{}.json", std::process::id(), out.len()));
                let mut c = s(&["npx", "--no-install", runner]);
                if *runner == "vitest" {
                    c.extend(s(&["run", "--reporter=json"]));
                } else {
                    c.push("--json".into());
                }
                c.push("--outputFile".into());
                c.push(report.display().to_string());
                c.push(file.display().to_string());
                if !whole {
                    c.push("-t".into());
                    c.push(format!("^({})$", names.iter().map(|n| regex::escape(n)).collect::<Vec<_>>().join("|")));
                }
                (c, dir.clone(), Some(report))
            }
        };
        out.push(Job { group: g, cmd, cwd, report, tests: names });
    }
    out
}

/// Run the jobs one after another (on a thread of their own), telling how
/// they go: each line of output as it comes.
fn run_jobs(jobs: Vec<Job>, tx: Sender<Ev>, cancel: Arc<AtomicBool>, pid: Arc<AtomicU32>) {
    for (k, j) in jobs.into_iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            let _ = tx.send(Ev::Done(k, Ok(false)));
            continue;
        }
        let _ = tx.send(Ev::Start(k));
        // (On the window's host.)
        let mut cmd = turbine_host::command(j.cmd[0].clone()).args(j.cmd[1..].iter().cloned()).current_dir(&j.cwd).env("CARGO_TERM_COLOR", "never").env("NO_COLOR", "1").env("FORCE_COLOR", "0").build();
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(Ev::Done(k, Err(format!("{}: {e}", j.cmd[0]))));
                continue;
            }
        };
        pid.store(child.id(), Ordering::SeqCst);
        let streams: Vec<Box<dyn std::io::Read + Send>> =
            [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)].into_iter().flatten().collect();
        let readers: Vec<_> = streams
            .into_iter()
            .map(|r| {
                let tx = tx.clone();
                std::thread::spawn(move || {
                    use std::io::BufRead;
                    for line in std::io::BufReader::new(r).lines() {
                        let Ok(l) = line else { break };
                        let _ = tx.send(Ev::Line(k, l));
                    }
                })
            })
            .collect();
        for r in readers {
            let _ = r.join();
        }
        let status = child.wait();
        pid.store(0, Ordering::SeqCst);
        if let Some(p) = &j.report {
            if let Ok(t) = turbine_host::fs::read_to_string(p) {
                let _ = tx.send(Ev::Report(k, t));
            }
            let _ = turbine_host::fs::remove_file(p);
        }
        let _ = tx.send(Ev::Done(k, status.map(|s| s.success()).map_err(|e| e.to_string())));
    }
}

/// A runner's verdict on one test, from its output.
#[derive(Debug, PartialEq)]
struct Verdict {
    full: String,
    status: Status,
    message: Option<String>,
    /// Where it failed: a path as the runner wrote it, and a line (from 1).
    at: Option<(String, usize)>,
    output: Option<String>,
}

impl Verdict {
    fn new(full: &str, status: Status) -> Verdict {
        Verdict { full: full.to_string(), status, message: None, at: None, output: None }
    }
}

/// A failure's place in Rust's panic line ("panicked at src/a.rs:3:5:",
/// or the older "panicked at 'msg', src/a.rs:3:5"), and the message.
fn rust_panic(text: &str) -> (Option<String>, Option<(String, usize)>) {
    static NEW: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"panicked at ([^\s:]+):(\d+):\d+:?\s*$").unwrap());
    static OLD: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"panicked at '(.*)', ([^\s:]+):(\d+):\d+").unwrap());
    let lines: Vec<&str> = text.lines().collect();
    for (k, l) in lines.iter().enumerate() {
        if let Some(m) = NEW.captures(l) {
            let msg: Vec<&str> = lines[k + 1..].iter().take_while(|x| !x.starts_with("note:") && !x.trim().is_empty()).copied().collect();
            return (Some(msg.join("\n")).filter(|s| !s.is_empty()), Some((m[1].to_string(), m[2].parse().unwrap_or(1))));
        }
        if let Some(m) = OLD.captures(l) {
            return (Some(m[1].to_string()), Some((m[2].to_string(), m[3].parse().unwrap_or(1))));
        }
    }
    (None, None)
}

/// One line of libtest's output.
fn parse_rust(p: &mut Parse, line: &str, out: &mut Vec<Verdict>) {
    static RES: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^test (\S+)(?: - should panic)? \.\.\. (ok|FAILED|ignored(?:, .*)?)$").unwrap());
    static SEC: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^---- (\S+) std(?:out|err) ----$").unwrap());
    if let Some(m) = SEC.captures(line) {
        flush_rust(p, out);
        p.section = Some(m[1].to_string());
        return;
    }
    if p.section.is_some() {
        if line == "failures:" || line.starts_with("test result:") {
            flush_rust(p, out);
        } else {
            p.buf.push_str(line);
            p.buf.push('\n');
            return;
        }
    }
    if let Some(m) = RES.captures(line) {
        let st = match &m[2] {
            "ok" => Status::Passed,
            "FAILED" => Status::Failed,
            _ => Status::Skipped,
        };
        out.push(Verdict::new(&m[1], st));
        return;
    }
    if !line.starts_with("test ") && !line.starts_with("running ") && !line.trim().is_empty() {
        p.loose.push_str(line);
        p.loose.push('\n');
    }
}

fn flush_rust(p: &mut Parse, out: &mut Vec<Verdict>) {
    let Some(name) = p.section.take() else { return };
    let text = std::mem::take(&mut p.buf);
    let (message, at) = rust_panic(&text);
    out.push(Verdict { full: name, status: Status::Failed, message, at, output: Some(text.trim().to_string()) });
}

/// One line of pytest's (-rA --tb=short -q) output.
fn parse_pytest(p: &mut Parse, line: &str, out: &mut Vec<Verdict>) {
    static SEC: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^_{3,} (\S.*?) _{3,}$").unwrap());
    static RES: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^(PASSED|FAILED|ERROR|XFAIL|XPASS) (\S+?)(?:\[[^\]]*\])?(?: - (.*))?$").unwrap());
    static SKIP: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^SKIPPED \[\d+\] ([^:]+):(\d+): ?(.*)$").unwrap());
    if let Some(m) = SEC.captures(line) {
        flush_pytest(p, out);
        p.section = Some(m[1].to_string());
        return;
    }
    if line.starts_with("====") {
        flush_pytest(p, out);
        return;
    }
    if p.section.is_some() {
        p.buf.push_str(line);
        p.buf.push('\n');
        return;
    }
    if let Some(m) = RES.captures(line) {
        let st = if matches!(&m[1], "PASSED" | "XFAIL") { Status::Passed } else { Status::Failed };
        let mut v = Verdict::new(&m[2], st);
        v.message = m.get(3).map(|x| x.as_str().to_string());
        out.push(v);
        return;
    }
    if let Some(m) = SKIP.captures(line) {
        // (A skip names its place, not its test: "@file:line" is matched to
        // the test there.)
        let mut v = Verdict::new(&format!("@{}:{}", &m[1], &m[2]), Status::Skipped);
        v.message = Some(m[3].to_string());
        out.push(v);
    }
}

fn flush_pytest(p: &mut Parse, out: &mut Vec<Verdict>) {
    static AT: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^(\S+\.py):(\d+): ").unwrap());
    let Some(name) = p.section.take() else { return };
    let text = std::mem::take(&mut p.buf);
    // ("Class.test_x[param]": its node id's end, "::Class::test_x".)
    let base = name.split('[').next().unwrap_or(&name).replace('.', "::");
    let at = text.lines().filter_map(|l| AT.captures(l)).last().map(|m| (m[1].to_string(), m[2].parse().unwrap_or(1)));
    let message = text.lines().find(|l| l.starts_with("E ")).map(|l| l[1..].trim().to_string());
    out.push(Verdict { full: format!("::{base}"), status: Status::Failed, message, at, output: Some(text.trim().to_string()) });
}

/// One line of `go test -json`.
fn parse_go(p: &mut Parse, line: &str, import: &str, out: &mut Vec<Verdict>) {
    static AT: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^\s+(\w[\w.-]*\.go):(\d+): (.*)$").unwrap());
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        p.loose.push_str(line);
        p.loose.push('\n');
        return;
    };
    if v["Package"].as_str().is_some_and(|x| x != import) {
        return;
    }
    let action = v["Action"].as_str().unwrap_or("");
    let Some(test) = v["Test"].as_str() else {
        if action == "output" {
            p.loose.push_str(v["Output"].as_str().unwrap_or(""));
        }
        return;
    };
    let top = test.split('/').next().unwrap_or(test).to_string();
    match action {
        "output" => {
            let o = v["Output"].as_str().unwrap_or("");
            p.buf.push_str(o);
            if let Some(m) = AT.captures(o.trim_end()) {
                let mut v = Verdict::new(&top, Status::Running);
                v.at = Some((m[1].to_string(), m[2].parse().unwrap_or(1)));
                v.message = Some(m[3].to_string());
                out.push(v);
            }
        }
        "run" => out.push(Verdict::new(&top, Status::Running)),
        "pass" | "fail" | "skip" if test == top => {
            let st = match action {
                "pass" => Status::Passed,
                "fail" => Status::Failed,
                _ => Status::Skipped,
            };
            let mut v = Verdict::new(&top, st);
            v.output = Some(std::mem::take(&mut p.buf));
            out.push(v);
        }
        _ => {}
    }
}

/// Jest's or Vitest's JSON report: each test's file and verdict.
fn parse_js_report(text: &str) -> Vec<(PathBuf, Verdict)> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let mut out = Vec::new();
    for f in v["testResults"].as_array().into_iter().flatten() {
        let file = PathBuf::from(f["name"].as_str().unwrap_or(""));
        let fname = file.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        for a in f["assertionResults"].as_array().into_iter().flatten() {
            let st = match a["status"].as_str() {
                Some("passed") => Status::Passed,
                Some("failed") => Status::Failed,
                _ => Status::Skipped,
            };
            let text = a["failureMessages"].as_array().into_iter().flatten().filter_map(|m| m.as_str()).collect::<Vec<_>>().join("\n");
            // ("at Object.<anonymous> (/p/sum.test.js:9:17)": its line.)
            let at = text.lines().find_map(|l| {
                let i = l.find(&fname)?;
                l[i + fname.len()..].trim_start_matches(':').split(':').next()?.trim_end_matches(')').parse::<usize>().ok().map(|n| (file.display().to_string(), n))
            });
            let mut vd = Verdict::new(a["fullName"].as_str().unwrap_or(""), st);
            vd.message = text.lines().find(|l| !l.trim().is_empty()).map(|l| l.trim().to_string());
            vd.at = at;
            vd.output = (!text.is_empty()).then_some(text);
            out.push((file.clone(), vd));
        }
    }
    out
}

/// Files the runner couldn't run at all (a syntax error, an import that
/// fails): each file and why.
fn js_file_errors(text: &str) -> Vec<(PathBuf, String)> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    v["testResults"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["status"] == "failed" && f["assertionResults"].as_array().is_none_or(|a| a.is_empty()))
        .map(|f| (PathBuf::from(f["name"].as_str().unwrap_or("")), f["message"].as_str().or(f["failureMessage"].as_str()).unwrap_or("The file couldn't be run").to_string()))
        .collect()
}

/// A verdict on a test: its status (a running one's place only adds to
/// it; once failed in a run, a parametrized test stays failed), message,
/// place and output. `cwd`: where the runner names places from.
fn apply(t: &mut Test, v: Verdict, cwd: &Path) {
    if v.status != Status::Running && !(t.status == Status::Failed && v.status != Status::Failed) {
        t.status = v.status;
    }
    if v.message.is_some() {
        t.message = v.message;
    }
    if let Some((p, l)) = v.at {
        let pb = PathBuf::from(&p);
        let full = if pb.is_absolute() {
            pb
        } else if !turbine_host::fs::local() {
            // (On another host, not asked there from the UI thread: the
            // test's own file when it ends so, else from the workspace.)
            if t.file.ends_with(&pb) { t.file.clone() } else { turbine_host::workspace().first().map(|w| w.join(&pb)).unwrap_or_else(|| cwd.join(&pb)) }
        } else {
            // (Rust names places from the workspace's folder or the package's.)
            std::iter::once(t.file.parent().map(|d| d.join(&p)).unwrap_or_default()).chain(cwd.ancestors().map(|a| a.join(&p))).find(|x| x.is_file()).unwrap_or_else(|| cwd.join(&p))
        };
        t.at = Some((full, l.saturating_sub(1)));
    }
    if let Some(o) = v.output.filter(|o| !o.is_empty()) {
        t.output = o;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_tests_with_their_modules() {
        let src = r##"
fn helper() { let s = "{ not a brace"; let c = '{'; let e = '\''; }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adds() { assert_eq!(1, 1); }
    #[tokio::test]
    async fn waits() {}
    mod inner {
        #[test]
        #[should_panic]
        fn panics() { let r = r#"}}"#; }
    }
    #[test] fn same_line() {}
}
#[test]
fn top() {}
"##;
        let got: Vec<(Vec<String>, String)> = rust_scan(src).into_iter().map(|(_, m, n)| (m, n)).collect();
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(got, vec![(s(&["tests"]), "adds".into()), (s(&["tests"]), "waits".into()), (s(&["tests", "inner"]), "panics".into()), (s(&["tests"]), "same_line".into()), (vec![], "top".into())]);
    }

    #[test]
    fn python_found_in_several_folders() {
        let d = std::env::temp_dir().join(format!("turbine-tdisc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("api")).unwrap();
        std::fs::create_dir_all(d.join("web")).unwrap();
        std::fs::write(d.join("api/test_api.py"), "def test_api():\n    needle = 1\n").unwrap();
        std::fs::write(d.join("web/test_web.py"), "def test_web():\n    pass\n").unwrap();
        let found = discover(&[d.join("api"), d.join("web")], &AtomicBool::new(false));
        assert_eq!(found.iter().map(|t| t.full.as_str()).collect::<Vec<_>>(), ["test_api.py::test_api", "test_web.py::test_web"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rust_targets() {
        let d = std::env::temp_dir().join(format!("turbine-tt-{}", std::process::id()));
        std::fs::create_dir_all(d.join("src/a")).unwrap();
        std::fs::write(d.join("src/lib.rs"), "").unwrap();
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(rust_target(&d, "p", &d.join("src/a/b.rs")), Some((s(&["a", "b"]), s(&["--lib"]))));
        assert_eq!(rust_target(&d, "p", &d.join("src/a/mod.rs")), Some((s(&["a"]), s(&["--lib"]))));
        assert_eq!(rust_target(&d, "p", &d.join("src/lib.rs")), Some((vec![], s(&["--lib"]))));
        assert_eq!(rust_target(&d, "p", &d.join("src/main.rs")), Some((vec![], s(&["--bin", "p"]))));
        assert_eq!(rust_target(&d, "p", &d.join("tests/it.rs")), Some((vec![], s(&["--test", "it"]))));
        assert_eq!(rust_target(&d, "p", &d.join("src/bin/tool.rs")), Some((vec![], s(&["--bin", "tool"]))));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn python_go_and_js_tests() {
        let py = "import x\n\ndef test_a():\n    def test_nested(): pass\n\nclass TestThing:\n    def setup(self): pass\n    def test_b(self):\n        pass\n\nclass Helper:\n    def test_no(self): pass\n\nasync def test_c(): pass\n";
        assert_eq!(py_scan(py), vec![(2, None, "test_a".into()), (7, Some("TestThing".into()), "test_b".into()), (13, None, "test_c".into())]);
        let go = "package a\nfunc TestAdd(t *testing.T) {}\nfunc Testable(t *testing.T) {}\nfunc helper() {}\nfunc Test_x(t *testing.T) {}\n";
        assert_eq!(go_scan(go), vec![(1, "TestAdd".into()), (4, "Test_x".into())]);
        let js = "describe('math', () => {\n  it('adds', () => {});\n  describe(\"deep\", () => {\n    test(`more`, () => {});\n  });\n  it.skip('later', () => {});\n});\ntest('alone', () => {});\n";
        assert_eq!(js_scan(js), vec![(1, "adds".into(), "math adds".into()), (3, "more".into(), "math deep more".into()), (5, "later".into(), "math later".into()), (7, "alone".into(), "alone".into())]);
    }

    #[test]
    fn rust_output_read() {
        let out = "running 3 tests\ntest tests::a ... ok\ntest tests::b ... FAILED\ntest tests::c ... ignored\n\nfailures:\n\n---- tests::b stdout ----\n\nthread 'tests::b' panicked at src/lib.rs:12:9:\nassertion `left == right` failed\n  left: 1\n right: 2\nnote: run with `RUST_BACKTRACE=1`\n\n\nfailures:\n    tests::b\n\ntest result: FAILED. 1 passed; 1 failed; 1 ignored\n";
        let mut p = Parse::default();
        let mut v = Vec::new();
        for l in out.lines() {
            parse_rust(&mut p, l, &mut v);
        }
        flush_rust(&mut p, &mut v);
        let st: Vec<(&str, Status)> = v.iter().map(|v| (v.full.as_str(), v.status)).collect();
        assert_eq!(st, vec![("tests::a", Status::Passed), ("tests::b", Status::Failed), ("tests::c", Status::Skipped), ("tests::b", Status::Failed)]);
        assert_eq!(v[3].at, Some(("src/lib.rs".into(), 12)));
        assert!(v[3].message.as_deref().unwrap().starts_with("assertion `left == right` failed"), "{:?}", v[3].message);
    }

    #[test]
    fn pytest_output_read() {
        let out = "..F.s                                                  [100%]\n=================================== FAILURES ===================================\n__________________________________ test_bad ___________________________________\ntests/test_m.py:9: in test_bad\n    assert add(1, 1) == 3\nE   assert 2 == 3\n=========================== short test summary info ============================\nPASSED tests/test_m.py::test_ok\nPASSED tests/test_m.py::TestK::test_k[1]\nFAILED tests/test_m.py::test_bad - assert 2 == 3\nSKIPPED [1] tests/test_m.py:14: not today\n";
        let mut p = Parse::default();
        let mut v = Vec::new();
        for l in out.lines() {
            parse_pytest(&mut p, l, &mut v);
        }
        assert_eq!(v[0].full, "::test_bad");
        assert_eq!(v[0].at, Some(("tests/test_m.py".into(), 9)));
        assert_eq!(v[0].message.as_deref(), Some("assert 2 == 3"));
        let st: Vec<(&str, Status)> = v[1..].iter().map(|v| (v.full.as_str(), v.status)).collect();
        assert_eq!(st, vec![("tests/test_m.py::test_ok", Status::Passed), ("tests/test_m.py::TestK::test_k", Status::Passed), ("tests/test_m.py::test_bad", Status::Failed), ("@tests/test_m.py:14", Status::Skipped)]);
    }

    #[test]
    fn go_and_jest_output_read() {
        let lines = [
            r#"{"Action":"run","Package":"m/a","Test":"TestAdd"}"#,
            r#"{"Action":"output","Package":"m/a","Test":"TestAdd","Output":"    a_test.go:7: got 2, want 3\n"}"#,
            r#"{"Action":"fail","Package":"m/a","Test":"TestAdd","Elapsed":0}"#,
            r#"{"Action":"pass","Package":"m/a","Test":"TestSub/neg","Elapsed":0}"#,
            r#"{"Action":"pass","Package":"m/a","Test":"TestSub","Elapsed":0}"#,
            r#"{"Action":"pass","Package":"m/b","Test":"TestOther","Elapsed":0}"#,
        ];
        let mut p = Parse::default();
        let mut v = Vec::new();
        for l in lines {
            parse_go(&mut p, l, "m/a", &mut v);
        }
        let st: Vec<(&str, Status)> = v.iter().map(|v| (v.full.as_str(), v.status)).collect();
        assert_eq!(st, vec![("TestAdd", Status::Running), ("TestAdd", Status::Running), ("TestAdd", Status::Failed), ("TestSub", Status::Passed)]);
        assert_eq!(v[1].at, Some(("a_test.go".into(), 7)));
        let report = r#"{"testResults":[{"name":"/p/sum.test.js","assertionResults":[{"fullName":"math adds","status":"passed","failureMessages":[]},{"fullName":"math breaks","status":"failed","failureMessages":["Error: expect(received).toBe(expected)\n\n    at Object.<anonymous> (/p/sum.test.js:9:17)"]}]}]}"#;
        let r = parse_js_report(report);
        let broken = r#"{"testResults":[{"name":"/p/x.test.js","status":"failed","assertionResults":[],"message":"Vitest cannot be imported in a CommonJS module"}]}"#;
        assert_eq!(js_file_errors(broken), [(PathBuf::from("/p/x.test.js"), "Vitest cannot be imported in a CommonJS module".to_string())]);
        assert!(js_file_errors(report).is_empty());
        assert_eq!(r[0].1.status, Status::Passed);
        assert_eq!(r[1].1.status, Status::Failed);
        assert_eq!(r[1].1.at, Some(("/p/sum.test.js".into(), 9)));
    }

    #[test]
    fn jobs_group_and_name_their_tests() {
        let g = Group::Go { root: "/m".into(), pkg: "./a".into(), import: "m/a".into() };
        let tests = vec![Test::new(Lang::Go, g.clone(), Path::new("/m/a/a_test.go"), 1, "TestA".into(), "TestA".into()), Test::new(Lang::Go, g, Path::new("/m/a/a_test.go"), 5, "TestB".into(), "TestB".into())];
        let py = |_: &Path| "python3".to_string();
        assert_eq!(jobs_for(&tests, &[1], &py)[0].cmd, ["go", "test", "-json", "-count=1", "-run", "^(TestB)$", "./a"]);
        assert_eq!(jobs_for(&tests, &[0, 1], &py)[0].cmd, ["go", "test", "-json", "-count=1", "./a"]);
    }
}
