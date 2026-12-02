//! Notebooks (.ipynb), as VS Code shows them: the cells one under another,
//! code with its run button, count and outputs (text, errors, pictures),
//! Markdown rendered until you edit it. Jupyter's keys: Enter edits a
//! cell and Esc leaves it; Shift+Enter runs and moves on, Ctrl+Enter
//! runs, Alt+Enter runs and adds one below; a/b add a cell above/below,
//! dd deletes, m/y make it Markdown/code, Alt+Up/Down move it.
//!
//! Cells run in a kernel through a helper process (nb_kernel.py): any
//! Jupyter kernel when jupyter_client is installed, else Python itself.
//! The file is read, coloured and the kernel started off the UI thread;
//! saving writes nbformat 4 back, keeping what it doesn't use.

use super::*;
use std::io::{BufRead, Write as _};
use std::sync::mpsc::channel;
use turbine_syntax::LineSpans;

const HELPER: &str = include_str!("nb_kernel.py");
/// The gutter: "[12] ▶ ┃".
const GUTTER: i32 = 9;
/// Output lines shown, at most, per output (the rest said).
const MAX_OUT: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Code,
    Markdown,
    Raw,
}

#[derive(Clone, Debug)]
pub(super) enum Output {
    /// Printed or shown text (an error's in red).
    Text { text: String, err: bool },
    /// A picture: its file (written from the notebook) and size.
    Image { path: PathBuf, size: (u32, u32) },
}

pub(super) struct Cell {
    pub kind: Kind,
    pub ed: EditorView,
    pub outputs: Vec<Output>,
    pub count: Option<u64>,
    pub running: bool,
    /// The cell as read (its metadata and the rest kept on save).
    raw: Value,
    /// The outputs as read/made, in the notebook's own JSON.
    raw_outputs: Vec<Value>,
    pub id: u64,
    hl_version: u64,
    md: Option<(u64, usize, crate::markdown::Rendered)>,
}

/// A message from the kernel's helper, made ready off the UI thread.
enum KMsg {
    Ready(String),
    Fatal(String),
    Count(u64, u64),
    Out(u64, Output, Value),
    Clear(u64),
    Done(u64),
    Restarted,
    Exited,
}

struct Kernel {
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    rx: Receiver<KMsg>,
    /// The helper's own process id (on the window's host), for a Ctrl+C.
    pid: std::sync::Arc<std::sync::atomic::AtomicU32>,
}

impl Drop for Kernel {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, "{}", json!({"op": "shutdown"}));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(super) struct Notebook {
    pub cells: Vec<Cell>,
    pub sel: usize,
    pub editing: bool,
    /// Rows scrolled.
    pub scroll: usize,
    raw: Value,
    pub lang: String,
    kernel_name: String,
    kernel: Option<Kernel>,
    starting: Option<Receiver<Result<Kernel, String>>>,
    /// Cells waiting for the kernel: (id, code).
    queue: Vec<(u64, String)>,
    pub state: String,
    next_id: u64,
    /// "d" pressed once (dd deletes).
    d_once: bool,
    hl: Option<Receiver<(u64, u64, Vec<LineSpans>)>>,
    /// Where things were drawn: the toolbar's buttons, each cell's rows
    /// (cell, its rect, its source's rect, the run button).
    buttons: Vec<(Rect, &'static str)>,
    places: Vec<(usize, Rect, Rect, Rect)>,
    last_click: Option<(usize, Instant)>,
    pub changed: bool,
}

/// The cell's text from the notebook's "source" (a string or lines).
fn source_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(Value::as_str).collect(),
        _ => String::new(),
    }
}

/// Text as nbformat keeps it: lines, each but the last with its newline.
fn as_lines(s: &str) -> Value {
    let mut v = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find('\n') {
        v.push(Value::String(rest[..=i].to_string()));
        rest = &rest[i + 1..];
    }
    if !rest.is_empty() {
        v.push(Value::String(rest.to_string()));
    }
    Value::Array(v)
}

/// ANSI colour codes out of a traceback.
fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Pictures go here, named for what's in them.
fn picture_dir() -> PathBuf {
    std::env::temp_dir().join(format!("turbine-nb-{}", std::process::id()))
}

/// An output in the notebook's JSON as Turbine shows it (pictures
/// written to files). Off the UI thread.
fn output_of(v: &Value) -> Option<Output> {
    match v["output_type"].as_str()? {
        "stream" => Some(Output::Text { text: source_of(&v["text"]), err: v["name"] == "stderr" }),
        "error" => {
            let tb: Vec<String> = v["traceback"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(strip_ansi).collect()).unwrap_or_default();
            let text = if tb.is_empty() { format!("{}: {}", v["ename"].as_str().unwrap_or(""), v["evalue"].as_str().unwrap_or("")) } else { tb.join("\n") };
            Some(Output::Text { text, err: true })
        }
        "execute_result" | "display_data" => data_output(&v["data"]),
        _ => None,
    }
}

fn data_output(d: &Value) -> Option<Output> {
    for (mime, ext) in [("image/png", "png"), ("image/jpeg", "jpg"), ("image/gif", "gif")] {
        if let Some(b64) = d[mime].as_str().map(|s| s.replace(['\n', '\r'], "")) {
            use base64::Engine;
            let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64.as_bytes()) else { continue };
            let dir = picture_dir();
            let _ = std::fs::create_dir_all(&dir);
            let mut h = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&bytes, &mut h);
            let path = dir.join(format!("{:016x}.{ext}", std::hash::Hasher::finish(&h)));
            if !path.exists() && std::fs::write(&path, &bytes).is_err() {
                continue;
            }
            let size = image::image_dimensions(&path).unwrap_or((400, 300));
            return Some(Output::Image { path, size });
        }
    }
    let text = if d["text/plain"].is_null() { d["text/markdown"].clone() } else { d["text/plain"].clone() };
    let t = source_of(&text);
    if !t.is_empty() {
        return Some(Output::Text { text: t, err: false });
    }
    d.as_object().and_then(|o| o.keys().next()).map(|k| Output::Text { text: format!("[{k}]"), err: false })
}

/// A cell read from the notebook: (kind, source, outputs, count, raw).
pub(super) type ReadCell = (Kind, String, Vec<Output>, Option<u64>, Value);

/// The notebook's JSON, read (off the UI thread).
fn read(text: &str) -> Result<(Value, Vec<ReadCell>), String> {
    let mut v: Value = serde_json::from_str(text).map_err(|e| format!("Not a notebook: {e}"))?;
    let cells = v.get_mut("cells").and_then(|c| c.as_array_mut()).map(std::mem::take).unwrap_or_default();
    let out = cells
        .into_iter()
        .map(|c| {
            let kind = match c["cell_type"].as_str() {
                Some("markdown") => Kind::Markdown,
                Some("raw") => Kind::Raw,
                _ => Kind::Code,
            };
            let outs = c["outputs"].as_array().map(|a| a.iter().filter_map(output_of).collect()).unwrap_or_default();
            (kind, source_of(&c["source"]), outs, c["execution_count"].as_u64(), c)
        })
        .collect();
    Ok((v, out))
}

impl Notebook {
    fn new(raw: Value, cells: Vec<ReadCell>) -> Notebook {
        let lang = raw["metadata"]["language_info"]["name"].as_str().or(raw["metadata"]["kernelspec"]["language"].as_str()).unwrap_or("python").to_lowercase();
        let kernel_name = raw["metadata"]["kernelspec"]["name"].as_str().unwrap_or("python3").to_string();
        let mut nb = Notebook {
            cells: Vec::new(),
            sel: 0,
            editing: false,
            scroll: 0,
            raw,
            lang,
            kernel_name,
            kernel: None,
            starting: None,
            queue: Vec::new(),
            state: "no kernel".into(),
            next_id: 1,
            d_once: false,
            hl: None,
            buttons: Vec::new(),
            places: Vec::new(),
            last_click: None,
            changed: false,
        };
        for (kind, src, outs, count, raw) in cells {
            let raw_outputs = raw["outputs"].as_array().cloned().unwrap_or_default();
            let c = nb.cell(kind, &src, raw);
            let c = Cell { outputs: outs, count, raw_outputs, ..c };
            nb.cells.push(c);
        }
        if nb.cells.is_empty() {
            let c = nb.cell(Kind::Code, "", json!({}));
            nb.cells.push(c);
        }
        nb
    }

    fn cell(&mut self, kind: Kind, src: &str, raw: Value) -> Cell {
        let mut ed = EditorView::new(Document::from_str(src));
        ed.line_numbers = false;
        let id = self.next_id;
        self.next_id += 1;
        Cell { kind, ed, outputs: Vec::new(), count: None, running: false, raw, raw_outputs: Vec::new(), id, hl_version: u64::MAX, md: None }
    }

    /// The notebook as nbformat 4 JSON (what wasn't changed, kept).
    pub fn to_json(&self) -> String {
        let mut v = self.raw.clone();
        let cells: Vec<Value> = self
            .cells
            .iter()
            .map(|c| {
                let mut o = c.raw.clone();
                if !o.is_object() {
                    o = json!({});
                }
                o["cell_type"] = json!(match c.kind {
                    Kind::Code => "code",
                    Kind::Markdown => "markdown",
                    Kind::Raw => "raw",
                });
                o["source"] = as_lines(&c.ed.doc.rope.to_string());
                if o.get("metadata").is_none() {
                    o["metadata"] = json!({});
                }
                if c.kind == Kind::Code {
                    o["outputs"] = Value::Array(c.raw_outputs.clone());
                    o["execution_count"] = c.count.map_or(Value::Null, |n| json!(n));
                } else if let Some(m) = o.as_object_mut() {
                    m.remove("outputs");
                    m.remove("execution_count");
                }
                o
            })
            .collect();
        v["cells"] = Value::Array(cells);
        if v.get("nbformat").is_none() {
            v["nbformat"] = json!(4);
            v["nbformat_minor"] = json!(5);
        }
        if v.get("metadata").is_none() {
            v["metadata"] = json!({});
        }
        serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"
    }

    /// Each cell's rows: its source (Markdown rendered when not edited),
    /// its outputs, a gap.
    fn rows_of(&self, i: usize, width: i32) -> (usize, usize) {
        let c = &self.cells[i];
        let src = match (c.kind, &c.md) {
            (Kind::Markdown, Some((_, _, r))) if !(self.editing && self.sel == i) => r.text.lines().count().max(1),
            _ => c.ed.doc.len_lines().max(1),
        };
        let out: usize = c.outputs.iter().map(|o| out_rows(o, width)).sum();
        (src, out)
    }

    fn top_of(&self, i: usize, width: i32) -> usize {
        (0..i).map(|k| {
            let (s, o) = self.rows_of(k, width);
            s + o + 1
        }).sum()
    }
}

/// An output's rows in a column `width` wide.
fn out_rows(o: &Output, width: i32) -> usize {
    match o {
        Output::Text { text, .. } => {
            let n = text.trim_end_matches('\n').lines().count().max(1);
            if n > MAX_OUT { MAX_OUT + 1 } else { n }
        }
        Output::Image { size, .. } => {
            let w = (width - GUTTER - 1).max(4) as f64;
            let cw = w.min(size.0 as f64 / 8.0).max(4.0);
            ((cw * size.1 as f64 / size.0.max(1) as f64 / 2.0).round() as usize).clamp(2, 24)
        }
    }
}

/// Kernel messages from the helper's lines (pictures written here, off
/// the UI thread).
fn kmsg(v: &Value) -> Option<KMsg> {
    let cell = v["cell"].as_u64().unwrap_or(0);
    Some(match v["type"].as_str()? {
        "ready" => KMsg::Ready(v["mode"].as_str().unwrap_or("").to_string()),
        "fatal" => KMsg::Fatal(v["text"].as_str().unwrap_or("").to_string()),
        "count" => KMsg::Count(cell, v["count"].as_u64().unwrap_or(0)),
        "clear" => KMsg::Clear(cell),
        "done" => KMsg::Done(cell),
        "restarted" => KMsg::Restarted,
        "stream" => {
            let raw = json!({"output_type": "stream", "name": v["name"], "text": as_lines(v["text"].as_str().unwrap_or(""))});
            KMsg::Out(cell, output_of(&raw)?, raw)
        }
        "error" => {
            let raw = json!({"output_type": "error", "ename": v["ename"], "evalue": v["evalue"], "traceback": v["traceback"]});
            KMsg::Out(cell, output_of(&raw)?, raw)
        }
        t @ ("execute_result" | "display_data") => {
            let raw = json!({"output_type": t, "data": v["data"], "metadata": {}});
            KMsg::Out(cell, data_output(&v["data"])?, raw)
        }
        _ => return None,
    })
}

/// The project's own Python: a .venv (or venv) in the notebook's folder or
/// any folder above it up to the project's root.
pub(super) fn venv_python(dir: &Path, root: &Path) -> Option<PathBuf> {
    let top = if dir.starts_with(root) { root } else { dir };
    for d in dir.ancestors() {
        if let Some(p) = [".venv/bin/python", "venv/bin/python"].iter().map(|v| d.join(v)).find(|p| turbine_host::fs::exists(p)) {
            return Some(p);
        }
        if d == top {
            break;
        }
    }
    None
}

/// Start the helper for a notebook (off the UI thread).
fn start_kernel(name: String, cwd: PathBuf, root: PathBuf) -> Result<Kernel, String> {
    // (The helper and Python on the window's host: here a file of it; on
    // another host or in a container, given inline.)
    let python = venv_python(&cwd, &root).unwrap_or_else(|| PathBuf::from("python3"));
    let mut cmd = turbine_host::command(python.display().to_string()).arg("-u");
    if turbine_host::current().is_local() {
        let script = std::env::temp_dir().join(format!("turbine-nb-kernel-{}.py", std::process::id()));
        std::fs::write(&script, HELPER).map_err(|e| e.to_string())?;
        cmd = cmd.arg(script.display().to_string());
    } else {
        cmd = cmd.arg("-c").arg(HELPER);
    }
    let mut child = cmd
        .arg(&name)
        .arg(cwd.display().to_string())
        .current_dir(&cwd)
        .build()
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("{}: {e}", python.display()))?;
    let stdin = child.stdin.take().ok_or("no stdin")?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let (tx, rx) = channel();
    let pid = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let pid2 = pid.clone();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
            let v = serde_json::from_str::<Value>(&line).ok();
            if let Some(p) = v.as_ref().filter(|v| v["type"] == "ready").and_then(|v| v["pid"].as_u64()) {
                pid2.store(p as u32, std::sync::atomic::Ordering::Relaxed);
            }
            if let Some(m) = v.as_ref().and_then(kmsg) {
                if tx.send(m).is_err() {
                    return;
                }
            }
        }
        let _ = tx.send(KMsg::Exited);
    });
    Ok(Kernel { child, stdin, rx, pid })
}

impl Workbench {
    fn is_notebook_file(w: &EdWin) -> bool {
        w.term.is_none() && w.special.is_none() && w.dock.is_none() && w.ed.doc.path.as_ref().is_some_and(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ipynb")))
    }

    /// The front window's notebook, when it is one.
    pub(super) fn front_notebook(&self) -> Option<u32> {
        let i = self.editor_index()?;
        let id = self.windows[i].win.id;
        (self.notebooks.contains_key(&id) && i + 1 == self.windows.len()).then_some(id)
    }

    /// Each tick: notebooks opened read (in the background); kernels'
    /// answers taken; cells' colours made.
    pub(super) fn notebook_tick(&mut self) {
        let ids: HashSet<u32> = self.windows.iter().map(|w| w.win.id).collect();
        self.notebooks.retain(|id, _| ids.contains(id));
        self.nb_reading.retain(|id, _| ids.contains(id));
        for w in self.windows.iter().filter(|w| Self::is_notebook_file(w)) {
            let id = w.win.id;
            if self.notebooks.contains_key(&id) || self.nb_reading.contains_key(&id) || self.nb_raw.contains(&id) {
                continue;
            }
            let rope = w.ed.doc.rope.clone();
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send(read(&rope.to_string()));
            });
            self.nb_reading.insert(id, rx);
        }
        let mut read_done = Vec::new();
        for (id, rx) in &self.nb_reading {
            if let Ok(r) = rx.try_recv() {
                read_done.push((*id, r));
            }
        }
        for (id, r) in read_done {
            self.nb_reading.remove(&id);
            match r {
                Ok((raw, cells)) => {
                    self.notebooks.insert(id, Notebook::new(raw, cells));
                }
                Err(e) => {
                    // (Not one after all: shown as its text.)
                    self.nb_raw.insert(id);
                    self.say(e);
                }
            }
        }
        let mut dirty = Vec::new();
        let mut said = Vec::new();
        for (id, nb) in self.notebooks.iter_mut() {
            if let Some(Ok(r)) = nb.starting.as_ref().map(|rx| rx.try_recv()) {
                nb.starting = None;
                match r {
                    Ok(k) => {
                        nb.kernel = Some(k);
                        nb.state = "starting".into();
                    }
                    Err(e) => {
                        nb.state = "no kernel".into();
                        said.push(format!("The notebook's kernel didn't start: {e}"));
                        for c in &mut nb.cells {
                            c.running = false;
                        }
                        nb.queue.clear();
                    }
                }
            }
            let mut msgs = Vec::new();
            if let Some(k) = &nb.kernel {
                while let Ok(m) = k.rx.try_recv() {
                    msgs.push(m);
                }
            }
            for m in msgs {
                match m {
                    KMsg::Ready(mode) => {
                        nb.state = if mode == "plain" { "Python (no Jupyter)".into() } else { nb.kernel_name.clone() };
                        let q = std::mem::take(&mut nb.queue);
                        for (cell, code) in q {
                            if let Some(k) = &mut nb.kernel {
                                let _ = writeln!(k.stdin, "{}", json!({"op": "run", "cell": cell, "code": code}));
                            }
                        }
                    }
                    KMsg::Fatal(t) => {
                        said.push(t);
                        nb.kernel = None;
                        nb.state = "no kernel".into();
                        for c in &mut nb.cells {
                            c.running = false;
                        }
                    }
                    KMsg::Exited => {
                        nb.kernel = None;
                        nb.state = "no kernel".into();
                        for c in &mut nb.cells {
                            c.running = false;
                        }
                    }
                    KMsg::Restarted => {
                        nb.state = nb.kernel_name.clone();
                        for c in &mut nb.cells {
                            c.running = false;
                        }
                    }
                    KMsg::Count(cell, n) => {
                        if let Some(c) = nb.cells.iter_mut().find(|c| c.id == cell) {
                            c.count = Some(n);
                        }
                    }
                    KMsg::Clear(cell) => {
                        if let Some(c) = nb.cells.iter_mut().find(|c| c.id == cell) {
                            c.outputs.clear();
                            c.raw_outputs.clear();
                        }
                    }
                    KMsg::Out(cell, o, raw) => {
                        if let Some(c) = nb.cells.iter_mut().find(|c| c.id == cell) {
                            // (Printing as it goes: one stream output.)
                            match (c.outputs.last_mut(), &o) {
                                (Some(Output::Text { text, err }), Output::Text { text: t, err: e }) if *err == *e && raw["output_type"] == "stream" && c.raw_outputs.last().is_some_and(|r| r["output_type"] == "stream" && r["name"] == raw["name"]) => {
                                    text.push_str(t);
                                    if let Some(last) = c.raw_outputs.last_mut() {
                                        last["text"] = as_lines(text);
                                    }
                                }
                                _ => {
                                    c.outputs.push(o);
                                    c.raw_outputs.push(raw);
                                }
                            }
                            nb.changed = true;
                        }
                    }
                    KMsg::Done(cell) => {
                        if let Some(c) = nb.cells.iter_mut().find(|c| c.id == cell) {
                            c.running = false;
                        }
                        nb.changed = true;
                    }
                }
            }
            // (Colours: one cell at a time, the first changed.)
            if let Some(Ok((cell, v, hl))) = nb.hl.as_ref().map(|rx| rx.try_recv()) {
                nb.hl = None;
                if let Some(c) = nb.cells.iter_mut().find(|c| c.id == cell) {
                    if c.ed.doc.version == v {
                        c.ed.highlights = hl;
                        c.hl_version = v;
                    }
                }
            }
            if nb.hl.is_none() {
                if let Some(c) = nb.cells.iter().find(|c| c.kind == Kind::Code && c.hl_version != c.ed.doc.version) {
                    let (cell, v, text, lang) = (c.id, c.ed.doc.version, c.ed.doc.rope.to_string(), nb.lang.clone());
                    let (tx, rx) = channel();
                    std::thread::spawn(move || {
                        let hl = turbine_syntax::highlight(&lang, &text, Duration::from_millis(300)).unwrap_or_default();
                        let _ = tx.send((cell, v, hl));
                    });
                    nb.hl = Some(rx);
                }
            }
            if nb.changed {
                nb.changed = false;
                dirty.push(*id);
            }
        }
        for id in dirty {
            if let Some(w) = self.windows.iter_mut().find(|w| w.win.id == id) {
                w.ed.doc.dirty = true;
            }
        }
        for s in said {
            self.say(s);
        }
    }

    pub(super) fn notebook_busy(&self) -> bool {
        !self.nb_reading.is_empty() || self.notebooks.values().any(|n| n.starting.is_some() || n.hl.is_some() || n.cells.iter().any(|c| c.running))
    }

    /// Before saving a notebook's window: its text, the notebook's JSON.
    pub(super) fn notebook_to_doc(&mut self, id: u32) {
        let Some(nb) = self.notebooks.get(&id) else { return };
        let json = nb.to_json();
        if let Some(w) = self.windows.iter_mut().find(|w| w.win.id == id) {
            let cur = w.ed.cursor;
            if w.ed.doc.replace_all_minimal(&json, cur) {
                w.ed.cursor = 0;
            }
        }
    }

    /// Run cells (Markdown ones just leave editing).
    fn nb_run(&mut self, id: u32, which: Vec<usize>) {
        let root = self.shell.explorer.root.clone();
        let Some(nb) = self.notebooks.get_mut(&id) else { return };
        let dir = self.windows.iter().find(|w| w.win.id == id).and_then(|w| w.ed.doc.path.as_ref()?.parent().map(Path::to_path_buf)).unwrap_or_else(|| root.clone());
        for i in which {
            let Some(c) = nb.cells.get_mut(i) else { continue };
            if c.kind != Kind::Code {
                continue;
            }
            let code = c.ed.doc.rope.to_string();
            if code.trim().is_empty() {
                continue;
            }
            c.outputs.clear();
            c.raw_outputs.clear();
            c.running = true;
            c.count = None;
            match &mut nb.kernel {
                Some(k) if nb.state != "starting" => {
                    let _ = writeln!(k.stdin, "{}", json!({"op": "run", "cell": c.id, "code": code}));
                }
                _ => nb.queue.push((c.id, code)),
            }
        }
        if nb.kernel.is_none() && nb.starting.is_none() && !nb.queue.is_empty() {
            let (name, cwd) = (nb.kernel_name.clone(), dir);
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send(start_kernel(name, cwd, root));
            });
            nb.starting = Some(rx);
            nb.state = "starting".into();
        }
        nb.changed = true;
    }

    /// The notebook's commands (its toolbar's and the palette's).
    pub(super) fn notebook_command(&mut self, cmd: &str) -> bool {
        if !cmd.starts_with("notebook.") {
            return false;
        }
        let Some(id) = self.front_notebook() else {
            self.say("Open a notebook (.ipynb) first");
            return true;
        };
        match cmd {
            "notebook.run" => {
                let s = self.notebooks[&id].sel;
                self.nb_run(id, vec![s]);
            }
            "notebook.run_all" => {
                let n = self.notebooks[&id].cells.len();
                self.nb_run(id, (0..n).collect());
            }
            "notebook.run_above" => {
                let s = self.notebooks[&id].sel;
                self.nb_run(id, (0..s).collect());
            }
            "notebook.interrupt" => {
                let nb = self.notebooks.get_mut(&id).unwrap();
                if let Some(k) = &mut nb.kernel {
                    let _ = writeln!(k.stdin, "{}", json!({"op": "interrupt"}));
                    // (Python itself, with no Jupyter: a Ctrl+C, while a cell runs.)
                    if nb.state.starts_with("Python (") && nb.cells.iter().any(|c| c.running) {
                        // (Its own pid, where it runs: here, or on the host.)
                        let pid = match k.pid.load(std::sync::atomic::Ordering::Relaxed) {
                            0 => k.child.id(),
                            p => p,
                        }
                        .to_string();
                        std::thread::spawn(move || {
                            let _ = turbine_host::command("kill").args(["-INT", &pid]).output();
                        });
                    }
                }
            }
            "notebook.restart" => {
                let nb = self.notebooks.get_mut(&id).unwrap();
                if let Some(k) = &mut nb.kernel {
                    let _ = writeln!(k.stdin, "{}", json!({"op": "restart"}));
                    nb.state = "restarting".into();
                }
            }
            "notebook.add_code" | "notebook.add_markdown" => {
                let kind = if cmd.ends_with("code") { Kind::Code } else { Kind::Markdown };
                self.nb_insert(id, 1, kind);
            }
            "notebook.clear_outputs" => {
                let nb = self.notebooks.get_mut(&id).unwrap();
                for c in &mut nb.cells {
                    c.outputs.clear();
                    c.raw_outputs.clear();
                    c.count = None;
                }
                nb.changed = true;
            }
            "notebook.json" => {
                // (The notebook's text itself, to look at or fix by hand.)
                self.notebook_to_doc(id);
                self.notebooks.remove(&id);
                self.nb_raw.insert(id);
            }
            _ => return false,
        }
        true
    }

    /// A new cell above (0) or below (1) the chosen one, chosen, edited.
    fn nb_insert(&mut self, id: u32, below: usize, kind: Kind) {
        let Some(nb) = self.notebooks.get_mut(&id) else { return };
        let at = (nb.sel + below).min(nb.cells.len());
        let c = nb.cell(kind, "", json!({"metadata": {}}));
        nb.cells.insert(at, c);
        nb.sel = at;
        nb.editing = true;
        nb.changed = true;
    }

    /// The notebook's keys (Jupyter's). True: taken.
    pub(super) fn notebook_key(&mut self, k: &KeyEvent) -> bool {
        let Some(id) = self.front_notebook() else { return false };
        let shift_enter = k.is(Key::Enter, Mods { shift: true, ..Mods::NONE });
        let ctrl_enter = k.is(Key::Enter, Mods::CTRL);
        let alt_enter = k.is(Key::Enter, Mods::ALT);
        // (Run: the same in both modes.)
        if shift_enter || ctrl_enter || alt_enter {
            let nb = self.notebooks.get_mut(&id).unwrap();
            let s = nb.sel;
            nb.editing = false;
            self.nb_run(id, vec![s]);
            let nb = self.notebooks.get_mut(&id).unwrap();
            if shift_enter {
                if nb.sel + 1 >= nb.cells.len() {
                    self.nb_insert(id, 1, Kind::Code);
                    self.notebooks.get_mut(&id).unwrap().editing = false;
                } else {
                    nb.sel += 1;
                }
            } else if alt_enter {
                self.nb_insert(id, 1, Kind::Code);
            }
            self.nb_follow(id);
            return true;
        }
        // (The workbench's own: saving, the palette, menus, F-keys, tabs.)
        let global = matches!(k.key, Key::F(_))
            || (k.mods.alt && !matches!(k.key, Key::Up | Key::Down))
            || k.is_ctrl('s')
            || k.is_ctrl('p')
            || k.is_ctrl('w')
            || k.is_ctrl('b')
            || k.is_ctrl('j')
            || k.is_ctrl(',')
            || (k.mods.ctrl && matches!(k.key, Key::Tab | Key::PageUp | Key::PageDown));
        let nb = self.notebooks.get_mut(&id).unwrap();
        if nb.editing {
            if k.is(Key::Esc, Mods::NONE) {
                nb.editing = false;
                return true;
            }
            if global {
                return false;
            }
            let before = self.clipboard.clone();
            let mut clip = std::mem::take(&mut self.clipboard);
            let nb = self.notebooks.get_mut(&id).unwrap();
            let s = nb.sel;
            let v = nb.cells[s].ed.doc.version;
            nb.cells[s].ed.handle_key(k, &mut clip);
            if nb.cells[s].ed.doc.version != v {
                nb.changed = true;
            }
            if clip != before {
                self.copy(clip);
            } else {
                self.clipboard = clip;
            }
            self.nb_follow(id);
            return true;
        }
        if global {
            return false;
        }
        let ch = |c: char| k.mods == Mods::NONE && k.key == Key::Char(c);
        let d_was = std::mem::take(&mut nb.d_once);
        let n = nb.cells.len();
        if k.is(Key::Up, Mods::NONE) || ch('k') {
            nb.sel = nb.sel.saturating_sub(1);
        } else if k.is(Key::Down, Mods::NONE) || ch('j') {
            nb.sel = (nb.sel + 1).min(n - 1);
        } else if k.is(Key::Home, Mods::CTRL) || k.is(Key::Home, Mods::NONE) {
            nb.sel = 0;
        } else if k.is(Key::End, Mods::CTRL) || k.is(Key::End, Mods::NONE) {
            nb.sel = n - 1;
        } else if k.is(Key::PageDown, Mods::NONE) {
            nb.scroll += 10;
            return true;
        } else if k.is(Key::PageUp, Mods::NONE) {
            nb.scroll = nb.scroll.saturating_sub(10);
            return true;
        } else if k.is(Key::Enter, Mods::NONE) {
            nb.editing = true;
        } else if ch('a') {
            self.nb_insert(id, 0, Kind::Code);
        } else if ch('b') {
            self.nb_insert(id, 1, Kind::Code);
        } else if ch('d') {
            if d_was {
                let s = nb.sel;
                if nb.cells.len() > 1 {
                    nb.cells.remove(s);
                } else {
                    let c = nb.cell(Kind::Code, "", json!({}));
                    nb.cells[0] = c;
                }
                nb.sel = s.min(nb.cells.len() - 1);
                nb.changed = true;
            } else {
                nb.d_once = true;
            }
        } else if ch('m') || ch('y') || ch('r') {
            let s = nb.sel;
            nb.cells[s].kind = if ch('m') { Kind::Markdown } else if ch('y') { Kind::Code } else { Kind::Raw };
            nb.cells[s].outputs.clear();
            nb.cells[s].raw_outputs.clear();
            nb.cells[s].md = None;
            nb.cells[s].hl_version = u64::MAX;
            nb.cells[s].ed.highlights.clear();
            nb.changed = true;
        } else if k.is(Key::Up, Mods::ALT) || k.is(Key::Down, Mods::ALT) {
            let s = nb.sel;
            let t = if k.key == Key::Up { s.checked_sub(1) } else { (s + 1 < n).then_some(s + 1) };
            if let Some(t) = t {
                nb.cells.swap(s, t);
                nb.sel = t;
                nb.changed = true;
            }
        } else if k.mods.ctrl || k.mods.alt {
            return false;
        }
        self.nb_follow(id);
        true
    }

    /// Text pasted while a cell is edited goes in it.
    pub(super) fn notebook_paste(&mut self, text: &str) -> bool {
        let Some(id) = self.front_notebook() else { return false };
        let nb = self.notebooks.get_mut(&id).unwrap();
        if !nb.editing {
            return true;
        }
        let s = nb.sel;
        let ed = &mut nb.cells[s].ed;
        let (a, b) = ed.selection().unwrap_or((ed.cursor, ed.cursor));
        let cur = ed.cursor;
        ed.doc.replace(a, b, text, cur);
        ed.cursor = a + text.chars().count();
        ed.anchor = None;
        nb.changed = true;
        true
    }

    /// Keep the chosen cell (its cursor, when edited) in view.
    fn nb_follow(&mut self, id: u32) {
        let Some(w) = self.windows.iter().find(|w| w.win.id == id) else { return };
        let inner = w.win.inner();
        let (width, h) = (inner.w, (inner.h - 1).max(1) as usize);
        let Some(nb) = self.notebooks.get_mut(&id) else { return };
        let top = nb.top_of(nb.sel, width);
        let (src, out) = nb.rows_of(nb.sel, width);
        let (a, b) = if nb.editing {
            let l = nb.cells[nb.sel].ed.cursor_line_col().0;
            (top + l, top + l + 1)
        } else {
            (top, top + (src + out).min(h))
        };
        if a < nb.scroll {
            nb.scroll = a;
        } else if b > nb.scroll + h {
            nb.scroll = b - h;
        }
    }

    /// Clicks in a notebook: the toolbar, a cell's run button, a cell
    /// (twice, or in an edited one, into its text), the wheel.
    pub(super) fn notebook_mouse(&mut self, m: &MouseEvent) -> bool {
        let Some(id) = self.front_notebook() else { return false };
        let Some(inner) = self.windows.iter().find(|w| w.win.id == id).map(|w| w.win.inner()) else { return false };
        if !inner.contains(m.pos) {
            return false;
        }
        let nb = self.notebooks.get_mut(&id).unwrap();
        match m.kind {
            MouseKind::ScrollUp => nb.scroll = nb.scroll.saturating_sub(3),
            MouseKind::ScrollDown => nb.scroll += 3,
            MouseKind::Down(Button::Left) => {
                if let Some((_, cmd)) = nb.buttons.iter().find(|b| b.0.contains(m.pos)).copied() {
                    self.shell.focus = Focus::Editors;
                    self.run_command(cmd);
                    return true;
                }
                let Some(&(i, _, src, run)) = nb.places.iter().find(|p| p.1.contains(m.pos)) else { return true };
                self.shell.focus = Focus::Editors;
                if run.contains(m.pos) {
                    nb.sel = i;
                    self.nb_run(id, vec![i]);
                    return true;
                }
                let dbl = nb.last_click.is_some_and(|(c, t)| c == i && t.elapsed() < Duration::from_millis(400));
                nb.last_click = Some((i, Instant::now()));
                let was_editing = nb.editing && nb.sel == i;
                nb.sel = i;
                if was_editing || dbl || (src.contains(m.pos) && nb.cells[i].kind == Kind::Code) {
                    nb.editing = true;
                    if src.contains(m.pos) && nb.cells[i].kind == Kind::Code || was_editing {
                        nb.cells[i].ed.handle_mouse(m);
                    }
                } else {
                    nb.editing = false;
                }
            }
            MouseKind::Drag(_) | MouseKind::Up(_) => {
                let s = nb.sel;
                if nb.editing {
                    nb.cells[s].ed.handle_mouse(m);
                }
            }
            _ => {}
        }
        true
    }

    /// Draw a notebook in its window: the toolbar, then the cells.
    pub(super) fn draw_notebook(&mut self, id: u32, c: &mut Canvas, inner: Rect, theme: &Theme, focused: bool) {
        let mut images = Vec::new();
        let Some(nb) = self.notebooks.get_mut(&id) else { return };
        let s = &theme.scheme;
        let base = s.editor;
        c.fill(inner, " ", base);
        // The toolbar.
        let bar = Rect::new(inner.x, inner.y, inner.w, 1);
        let bs = if s.menu.bg == s.editor.bg { Style { bg: s.input.bg, ..s.menu } } else { s.menu };
        c.fill(bar, " ", bs);
        nb.buttons.clear();
        // The buttons come first; the kernel's state goes at the right,
        // shortened to "(idle)" when the whole of it would crowd them, and
        // left out when even that won't fit.
        const BUTTONS: [(&str, &str); 6] = [("▶ Run All", "notebook.run_all"), ("■ Interrupt", "notebook.interrupt"), ("↻ Restart", "notebook.restart"), ("⌫ Clear Outputs", "notebook.clear_outputs"), ("+ Code", "notebook.add_code"), ("+ Markdown", "notebook.add_markdown")];
        let buttons_end = bar.x + 1 + BUTTONS.iter().map(|(l, _)| str_width(l) as i32 + 3).sum::<i32>() - 3;
        let running = nb.cells.iter().any(|c| c.running);
        let busy = if running { "busy" } else { "idle" };
        let state = [format!("{} ({busy})", nb.state), format!("({busy})")]
            .into_iter()
            .find(|t| bar.right() - str_width(t) as i32 - 1 >= buttons_end + 2)
            .unwrap_or_default();
        let state_x = bar.right() - str_width(&state) as i32 - 1;
        let mut x = bar.x + 1;
        for (label, cmd) in BUTTONS {
            let w = str_width(label) as i32;
            if x + w > bar.right() - 1 || (!state.is_empty() && x + w > state_x - 2) {
                break;
            }
            c.print(x, bar.y, label, bs);
            nb.buttons.push((Rect::new(x, bar.y, w, 1), cmd));
            x += w + 3;
        }
        if !state.is_empty() {
            c.print(state_x, bar.y, &state, Style { fg: s.menu_disabled.fg, ..bs });
        }
        // The cells.
        let body = Rect::new(inner.x, inner.y + 1, inner.w, (inner.h - 1).max(0));
        let width = inner.w;
        nb.places.clear();
        let mut y = body.y - nb.scroll as i32;
        let accent = s.menu_hotkey.fg;
        let dim = s.editor_ghost.fg;
        let mut bc = c.sub(body);
        for i in 0..nb.cells.len() {
            let (src_rows, out_rows_n) = nb.rows_of(i, width);
            let total = (src_rows + out_rows_n) as i32;
            let cell_rect = Rect::new(body.x, y, body.w, total);
            if y + total < body.y {
                y += total + 1;
                continue;
            }
            if y >= body.bottom() {
                break;
            }
            let chosen = i == nb.sel;
            let editing = chosen && nb.editing;
            let cell = &mut nb.cells[i];
            // (The gutter: the count and the run button; the bar.)
            if cell.kind == Kind::Code {
                let count = if cell.running { "[*]".to_string() } else { cell.count.map_or("[ ]".to_string(), |n| format!("[{n}]")) };
                bc.print(body.x + 5 - str_width(&count) as i32, y, &count, Style { fg: if chosen { accent } else { dim }, ..base });
                bc.print(body.x + 6, y, "▶", Style { fg: if chosen { s.menu_hotkey.fg } else { dim }, ..base });
            }
            let bar_st = Style { fg: if editing { vga::LIGHT_GREEN } else if chosen { accent } else { s.frame.fg }, ..base };
            for r in 0..src_rows as i32 {
                bc.print(body.x + GUTTER - 1, y + r, if chosen { "┃" } else { "│" }, bar_st);
            }
            let src = Rect::new(body.x + GUTTER, y, body.w - GUTTER, src_rows as i32);
            nb.places.push((i, cell_rect, src, Rect::new(body.x + 6, y, 1, 1)));
            // (The source: cut by the view's top or bottom.)
            let shown = Rect::new(src.x, src.y.max(body.y), src.w, (src.bottom().min(body.bottom()) - src.y.max(body.y)).max(0));
            match (cell.kind, &cell.md) {
                (Kind::Markdown, _) if !editing => {
                    let wv = (src.w - 1).max(10) as usize;
                    let v = cell.ed.doc.version;
                    if cell.md.as_ref().is_none_or(|(mv, mw, _)| *mv != v || *mw != wv) {
                        let text = cell.ed.doc.rope.to_string();
                        let text = if text.trim().is_empty() { "*Empty Markdown cell: Enter to write*".to_string() } else { text };
                        cell.md = Some((v, wv, crate::markdown::render(&text, wv)));
                    }
                    let r = &cell.md.as_ref().unwrap().2;
                    let mut help = theme.clone();
                    help.scheme.help.bg = base.bg;
                    help.scheme.help_heading.bg = base.bg;
                    help.scheme.help_link.bg = base.bg;
                    help.scheme.help_code.bg = base.bg;
                    for (li, line) in r.text.lines().enumerate() {
                        let yy = src.y + li as i32;
                        if yy < body.y || yy >= body.bottom() {
                            continue;
                        }
                        let spans = r.spans.get(li).cloned().unwrap_or_default();
                        let mut x = src.x;
                        for (bi, ch) in line.char_indices() {
                            let kind = spans.iter().rev().find(|(a, b, _)| (*a as usize) <= bi && bi < *b as usize).map(|s| s.2 as usize);
                            let st = match kind.and_then(|k| turbine_ui::theme::SYNTAX_KINDS.get(k).copied()) {
                                Some("keyword" | "type" | "constant") => help.scheme.help_heading,
                                Some("function") => help.scheme.help_link,
                                Some("string") => help.scheme.help_code,
                                _ => Style { bg: base.bg, ..help.scheme.help },
                            };
                            x = bc.print(x, yy, &ch.to_string(), st);
                        }
                    }
                }
                _ => {
                    if shown.h > 0 {
                        cell.ed.scroll_y = (shown.y - src.y) as usize;
                        cell.ed.scroll_x = 0;
                        cell.ed.draw(&mut bc, shown, theme, editing && focused, false);
                    }
                }
            }
            // (The outputs, under the source.)
            let mut oy = y + src_rows as i32;
            for o in &cell.outputs {
                let n = out_rows(o, width) as i32;
                match o {
                    Output::Text { text, err } => {
                        let st = Style { fg: if *err { vga::LIGHT_RED } else { base.fg }, ..base };
                        let lines: Vec<&str> = text.trim_end_matches('\n').lines().collect();
                        for (li, l) in lines.iter().take(MAX_OUT).enumerate() {
                            let yy = oy + li as i32;
                            if yy >= body.y && yy < body.bottom() {
                                bc.print(body.x + GUTTER, yy, l, st);
                            }
                        }
                        if lines.len() > MAX_OUT {
                            let yy = oy + MAX_OUT as i32;
                            if yy >= body.y && yy < body.bottom() {
                                bc.print(body.x + GUTTER, yy, &format!("… {} more lines", lines.len() - MAX_OUT), Style { fg: dim, ..base });
                            }
                        }
                    }
                    Output::Image { path, size } => {
                        let rows = n;
                        let cw = ((rows as f64) * 2.0 * size.0 as f64 / size.1.max(1) as f64).round() as i32;
                        let r = Rect::new(body.x + GUTTER, oy, cw.min(body.w - GUTTER).max(4), rows);
                        // (Cut off at the body's edges when it's partly scrolled out.)
                        let top = r.y.max(body.y);
                        let bottom = r.bottom().min(body.bottom());
                        if bottom > top {
                            images.push(Picture { rect: r, clip: Rect::new(r.x, top, r.w, bottom - top), path: path.clone() });
                        }
                    }
                }
                oy += n;
            }
            y += total + 1;
        }
        self.image_places.extend(images);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn venv_found_up_to_the_root() {
        let t = std::env::temp_dir().join(format!("turbine-venv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(t.join("proj/.venv/bin")).unwrap();
        std::fs::create_dir_all(t.join("proj/notes/deep")).unwrap();
        std::fs::create_dir_all(t.join(".venv/bin")).unwrap();
        std::fs::write(t.join("proj/.venv/bin/python"), "").unwrap();
        std::fs::write(t.join(".venv/bin/python"), "").unwrap();
        let (root, deep) = (t.join("proj"), t.join("proj/notes/deep"));
        assert_eq!(venv_python(&deep, &root), Some(root.join(".venv/bin/python")));
        // (Not past the root: the outer .venv isn't the project's.)
        std::fs::remove_file(root.join(".venv/bin/python")).unwrap();
        assert_eq!(venv_python(&deep, &root), None);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn notebooks_read_and_write_back() {
        let text = r##"{"cells": [
            {"cell_type": "markdown", "metadata": {"tags": ["intro"]}, "source": ["# Title\n", "Some *text*"]},
            {"cell_type": "code", "metadata": {}, "execution_count": 2, "source": "x = 1\nprint(x)", "outputs": [{"output_type": "stream", "name": "stdout", "text": ["1\n"]}]},
            {"cell_type": "code", "metadata": {}, "execution_count": 3, "source": "1/0", "outputs": [{"output_type": "error", "ename": "ZeroDivisionError", "evalue": "division by zero", "traceback": ["\u001b[31mZeroDivisionError\u001b[0m: division by zero"]}]}
        ], "metadata": {"kernelspec": {"name": "python3", "language": "python"}, "custom": 7}, "nbformat": 4, "nbformat_minor": 5}"##;
        let (raw, cells) = read(text).unwrap();
        let nb = Notebook::new(raw, cells);
        assert_eq!(nb.cells.len(), 3);
        assert_eq!(nb.cells[0].kind, Kind::Markdown);
        assert_eq!(nb.cells[1].ed.doc.rope.to_string(), "x = 1\nprint(x)");
        assert!(matches!(&nb.cells[1].outputs[0], Output::Text { text, err: false } if text == "1\n"));
        assert!(matches!(&nb.cells[2].outputs[0], Output::Text { text, err: true } if text == "ZeroDivisionError: division by zero"));
        assert_eq!(nb.lang, "python");
        let back: Value = serde_json::from_str(&nb.to_json()).unwrap();
        assert_eq!(back["metadata"]["custom"], 7);
        assert_eq!(back["cells"][0]["metadata"]["tags"][0], "intro");
        assert_eq!(back["cells"][0]["source"], json!(["# Title\n", "Some *text*"]));
        assert_eq!(back["cells"][1]["execution_count"], 2);
        assert_eq!(back["cells"][1]["outputs"][0]["text"], json!(["1\n"]));
        assert!(back["cells"][0].get("outputs").is_none());
    }
}
