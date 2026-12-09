//! The IDE itself: menu bar, desktop of editor windows, dialogs, status
//! bar, and the automation endpoint agents drive it through.

use crate::agent::{Driver, Output, Step};
use crate::dock::Side;
use crate::views::{Explorer, Extensions, LineInput, Outline, Scm, Search};
use crate::vim::{self, Keymap};
use turbine_text::unicode::str_width;
use turbine_ui::list::ListView;
use turbine_ui::theme::vga;
use turbine_ui::Canvas;
use turbine_ui::Picture;

mod asks;
mod build;
mod chat_attach;
mod chat_present;
mod disk_watch;
mod chat_pickers;
mod chat_store;
mod chat_threads;
mod cli_run;
mod debug_more;
mod debug_panel;
mod dbg_install;
mod devcontainer;
pub use devcontainer::read_devcontainer;
mod docview;
mod docwin;
mod explorer_ops;
mod emmet_keys;
mod extras;
mod extensions;
pub use extensions::extension_dirs;
mod find;
mod git;
mod gitlines;
mod groups;
mod images;
mod inline_ai;
mod keymap;
mod lens;
mod lsp_health;
mod lsp_more;
mod merge;
mod navigate;
mod notebook;
mod notify_keys;
mod panels;
mod peek;
mod new_project;
mod preview;
mod remote;
mod top_row;
mod scm;
mod sections;
mod session;
mod session_more;
mod vim_host;
mod tooltip;
mod undo_store;
mod settings;
mod shell;
mod snippets;
mod tabs;
mod term_profiles;
mod testing;
mod welcome;
mod workspace;
use find::FindBar;
use shell::{Focus, Shell};
use turbine_term::{MouseOutcome, Spawn, TerminalView};
use turbine_services::ai::{self, Ai, AiEvent, ChatMessage};
use turbine_services::dap::{self, DapClient, DapEvent, Frame, Launch, Variable};
use turbine_services::lsp::{self, CompletionItem, LspClient, LspEvent, Pos};
use std::collections::{BTreeMap, BTreeSet};
use turbine_ui::editor::DiagMark;
use turbine_ui::popup::{ListPopup, PopupResult};
use turbine_vi::{ExAction, Out as VimOut, Session};
use std::collections::{HashMap, HashSet};

/// Turbine's manual (Help > Contents).
const MANUAL: &str = include_str!("../../../docs/manual.md");

/// A language server is keyed by language and project folder.
type LspKey = (String, PathBuf);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LspReq {
    Hover,
    Definition,
    /// Declaration, type definition, implementations: the LSP method.
    Places(&'static str),
    References,
    /// Shown in Peek's box: the LSP method (definition, references...).
    Peek(&'static str),
    Rename,
}

/// An editor's text to its language server: its edits since the version
/// last sent where the server takes them, else the whole text.
pub(super) fn sync_doc(c: &mut LspClient, path: &Path, doc: &Document) {
    let edits = |since: i64| {
        let v = u64::try_from(since).ok()?;
        Some(doc.changes_since(v)?.into_iter().map(|c| lsp::TextChange { start: c.start, end: c.end, text: c.text }).collect())
    };
    c.sync(path, doc.version as i64, doc.uid, edits, || doc.rope.to_string());
}

/// What a file on another host turned out to be.
enum RemoteOpen {
    Text(Document),
    /// Not there: a new file.
    New,
    /// Not text: its hex dump.
    Hex(String),
    /// A picture, copied here to be shown.
    Image(PathBuf),
    /// Opened in this machine's app for it (a copy), or why not.
    Outside(Result<(), String>),
    Failed(String),
}

/// A copy here of a file on the window's host (for this machine's apps and
/// picture viewer), in the cache, under its own name.
pub(crate) fn fetch_copy(p: &Path) -> Result<PathBuf, String> {
    let host = turbine_host::current();
    if host.files_local() {
        return Ok(p.to_path_buf());
    }
    let bytes = host.read(p).map_err(|e| e.to_string())?;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (host.name(), p).hash(&mut h);
    let dir = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir()).join("turbine/remote").join(format!("{:016x}", h.finish()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let local = dir.join(p.file_name().unwrap_or_default());
    std::fs::write(&local, bytes).map_err(|e| e.to_string())?;
    Ok(local)
}

/// Write a settings file whole: to a file beside it, then renamed over it,
/// so it's never read (or left, by a crash) half written.
pub(super) fn write_whole(p: &Path, text: &str) {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = p.with_extension(format!("tmp{}-{n}", std::process::id()));
    if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, p).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// Match a line that defines `word` (e.g. `def foo`, `pub fn foo`, `foo()`),
/// returning `(tier, byte_col)` where lower tier is a stronger match.
fn def_match_col(line: &str, word: &str) -> Option<(u8, usize)> {
    if !line.contains(word) {
        return None;
    }
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    let trimmed = line.trim_start();
    let lead = line.len() - trimmed.len();
    let mut s = trimmed;
    let mut had_vis = false;
    loop {
        let next = if let Some(r) = s.strip_prefix("pub(") {
            r.find(')').and_then(|i| r.get(i + 1..)).and_then(|r| r.strip_prefix(' '))
        } else {
            [
                "pub ", "export ", "default ", "async ", "unsafe ", "extern ", "override ", "abstract ",
                "final ", "inline ", "virtual ", "private ", "protected ", "public ", "local ",
            ]
            .iter()
            .find_map(|p| s.strip_prefix(p))
        };
        match next {
            Some(r) => {
                if s.starts_with("pub") || s.starts_with("export") {
                    had_vis = true;
                }
                s = r.trim_start();
            }
            None => break,
        }
    }
    for kw in [
        "def ", "defmacro ", "defop ", "fn ", "function ", "func ", "sub ", "proc ", "class ",
        "struct ", "enum ", "trait ", "interface ", "type ", "mod ", "module ", "macro_rules! ",
        "macro ", "alias ",
    ] {
        if let Some(rest) = s.strip_prefix(kw) {
            let rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix(word) {
                if after.chars().next().is_none_or(|c| !is_ident(c)) {
                    return Some((0, line.len() - rest.len()));
                }
            }
        }
    }
    if lead == 0 || had_vis {
        for kw in ["const ", "static ", "let ", "var ", "val "] {
            if let Some(rest) = s.strip_prefix(kw) {
                let rest = rest.trim_start();
                if let Some(after) = rest.strip_prefix(word) {
                    if after.chars().next().is_none_or(|c| !is_ident(c)) {
                        return Some((1, line.len() - rest.len()));
                    }
                }
            }
        }
    }
    if let Some(after) = trimmed.strip_prefix(word) {
        let after_ws = after.trim_start();
        if after_ws.starts_with("()") {
            return Some((1, lead));
        }
        if lead == 0 && after_ws.starts_with('=') && !after_ws.starts_with("==") {
            return Some((1, lead));
        }
    }
    None
}

/// What a Peek request finds, for its title.
fn peek_noun(method: &str) -> &'static str {
    match method {
        "declaration" => "Declarations",
        "typeDefinition" => "Type definitions",
        "implementation" => "Implementations",
        "references" => "References",
        _ => "Definitions",
    }
}

/// An open (or about to open) completion list.
struct Completion {
    win_id: u32,
    /// Char offset where the word being completed starts.
    anchor: usize,
    line: usize,
    /// Waiting for this request's answer.
    waiting: Option<(LspKey, i64)>,
    items: Vec<CompletionItem>,
    /// Indexes into `items` that match what's typed.
    shown: Vec<usize>,
    popup: ListPopup,
    /// The server's items start before the word (`--col`, `src/fo`): what's
    /// typed may hold any but spaces, matched against their filter text.
    wide: bool,
}

/// Starts a debug adapter for a language: None when there is none.
/// It runs off the UI thread (finding an adapter may run a program — is
/// debugpy there? — and starting one spawns it).
pub type DapSpawner = std::sync::Arc<dyn Fn(&str, Launch, BTreeMap<PathBuf, BTreeSet<u32>>) -> Option<std::io::Result<DapClient>> + Send + Sync>;

/// `TURBINE_DAP_<LANG>` ("fake" = the built-in test adapter), else the
/// first installed adapter for the language.
fn default_dap_spawner() -> DapSpawner {
    std::sync::Arc::new(|lang, launch, bps| {
        let var = format!("TURBINE_DAP_{}", lang.to_uppercase().replace('-', "_"));
        let argv: Vec<String> = match std::env::var(&var) {
            Ok(v) if v.trim() == "fake" => {
                return Some(turbine_services::fake::fake_debug_adapter().map(|rpc| DapClient::with_rpc(rpc, launch, bps)));
            }
            Ok(v) if matches!(v.trim(), "none" | "off" | "0") => return None,
            Ok(v) if !v.trim().is_empty() => v.split_whitespace().map(str::to_string).collect(),
            // (The language's adapter: installed, else from nixpkgs; over
            // stdin/stdout or a port.)
            _ => {
                let (a, _) = dap::adapter_in(lang, &HashMap::new())?;
                return Some(DapClient::start_adapter(&a, launch, bps, &HashMap::new()));
            }
        };
        Some(DapClient::start(&argv, launch, bps))
    })
}

/// Turbine's assistant working the UI with tools.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TurnStart {
    New,
    /// Going on after Turbine restarted.
    Resumed,
    /// Sent while the AI worked (already shown in the chat).
    Queued,
}

/// The chat log's runs of thinking and steps, as (first line, last line).
fn thinking_runs(doc: &Document) -> Vec<(usize, usize)> {
    let n = doc.len_lines();
    let part = |l: &str| l.starts_with("▶ ") || l.starts_with(cli_run::STEP_TEXT) || l.starts_with("   → ") || l.starts_with("*Thought") || l.starts_with("> ") || l == ">";
    let mut runs = Vec::new();
    let mut i = 0;
    while i < n {
        let l = doc.line(i);
        if !(l.starts_with("▶ ") || l.starts_with("*Thought")) {
            i += 1;
            continue;
        }
        // (Blank lines inside a run belong to it; not at its end.)
        let (a, mut b, mut j) = (i, i, i + 1);
        while j < n {
            let t = doc.line(j);
            if part(&t) {
                b = j;
            } else if !t.trim().is_empty() {
                break;
            }
            j += 1;
        }
        if b > a {
            runs.push((a, b));
        }
        i = b + 1;
    }
    runs
}

/// The button back to where the AI works.
const AI_BACK: &str = "↩ Back to AI";
/// The button beside the lock that stops the AI (as Esc does).
const AI_STOP: &str = "■ STOP";
/// How long the AI's view takes to sweep through what it reads.
const AI_READ_FOR: Duration = Duration::from_millis(1500);

/// How long the person is quiet before an agent they paused goes on.
const AGENT_QUIET: Duration = Duration::from_secs(3);

/// An agent the person paused by typing or clicking.
struct AgentHold {
    /// Their last key or click.
    last: Instant,
    /// Space paused it: it waits for AI > Resume Agent.
    held: bool,
    /// Where the agent was working.
    focus: Focus,
    front: Option<u32>,
}

struct AgentRun {
    model: ai::Model,
    messages: Vec<Value>,
    /// The model turn being waited for.
    waiting: Option<u64>,
    /// Tool calls still to run: (call id, tool, arguments).
    calls: std::collections::VecDeque<(String, String, Value)>,
    /// The tool call running now, and where its result arrives.
    current: Option<(String, String, Receiver<Value>)>,
    /// A terminal command waiting for the person's yes.
    approving: Option<(String, String, Value)>,
    /// The person said yes to all terminal commands this run.
    terminal_ok: bool,
    turns: usize,
    /// The person's message (for the conversation), and what it answered.
    user: String,
    answer: String,
}

const AGENT_PROMPT: &str = "You are the AI in Turbine's chat, and you can work the whole IDE yourself. Answer questions \
in plain text (Markdown). When the person asks you to do something in the IDE (start a project, write or change code, \
build, run, debug, use git, search, change a setting...), do it yourself with the tools, step by step on screen; never \
tell them to do it themselves or hand them code to paste. Code you type into an editor is reindented for its \
language once typed, so type it plainly (well indented, or not at all). Turbine is a DOS-style code editor (menus, windows, \
dialogs, editors, terminals) and you work it like a person, with tools: look at the screen, open menus, \
click widgets, type, press keys, read a window's text, wait for text. The person watches everything you \
do. Start with look. After each action that changes the screen, look again before the next. To write \
code, focus an editor and type it (newlines become Enter; the lines you type are reindented after). Save with \
F2. Terminals run a real shell: type a command and a newline to run it, then wait for its output. When the \
task is done, answer briefly in plain text without calling a tool.\n\nUse Turbine's own features before a terminal: \
File > New Project... starts a project from a template (a page of them: Rust, C, Python, web, ... and DOS games with \
DJGPP, Open Watcom or Turbo C++, mode 13h graphics, run in DOSBox-X); its dialog asks the name and the folder, \
and the new project becomes the one the Explorer shows. A folder you make another way (a terminal) you open with \
File > Open Folder, so the person sees it; work inside the project's folder, with paths you've seen exist. \
Run > Make builds the project (a DOS one with its DOS compiler, which Turbine fetches itself the first time: \
don't look for compilers, just Make; it's done when the Output panel says \"succeeded\" or \"failed\": wait for \
\"succeeded\" (a few minutes at most the first time) and read the Output panel if it failed), \
Run > Run runs it, Run > Start Debugging debugs it. \
The keys differ by keymap: use the menu tool (menus show their shortcuts) rather than guessing keys. \
A dialog's text field starts with its text selected (typing replaces it) when reached with Tab; after a click \
press Ctrl+A first to replace what's there.";

/// A debugging session.
struct Debug {
    client: DapClient,
    frames: Vec<Frame>,
    scopes: Vec<(String, Vec<Variable>)>,
    /// Breakpoint set by Go to Cursor, removed at the next stop.
    temp: Option<(PathBuf, u32)>,
}

/// Starts a language server for (language, project root): None when there
/// is none for the language.
/// It runs off the UI thread (finding a server walks PATH and the
/// project; starting it spawns a process).
pub type LspSpawner = std::sync::Arc<dyn Fn(&str, &Path) -> Option<std::io::Result<LspClient>> + Send + Sync>;

/// The default: `TURBINE_LSP_<LANG>` ("fake" = the built-in test server),
/// else the first installed server for the language.
fn default_lsp_spawner() -> LspSpawner {
    std::sync::Arc::new(|lang, root| {
        let var = format!("TURBINE_LSP_{}", lang.to_uppercase().replace('-', "_"));
        let argv: Vec<String> = match std::env::var(&var) {
            Ok(v) if v.trim() == "fake" => {
                return Some(turbine_services::fake::fake_server().map(|rpc| LspClient::with_rpc(rpc, root, lang)));
            }
            Ok(v) if matches!(v.trim(), "none" | "off" | "0") => return None,
            Ok(v) if !v.trim().is_empty() => v.split_whitespace().map(str::to_string).collect(),
            // In the project's environment (direnv's), from its PATH, else
            // from nixpkgs with `nix shell` (nothing to install).
            _ => {
                let env = match turbine_services::env::project_env(root) {
                    turbine_services::env::Env::Ready(e) => e,
                    turbine_services::env::Env::Loading => Default::default(),
                };
                let (argv, _from_nix) = lsp::server_in(lang, &env)?;
                // (A DOS project's clangd: its toolchain's headers and keywords.)
                let argv = if matches!(lang, "c" | "cpp") { turbine_services::dos::clangd(root, &argv).unwrap_or(argv) } else { argv };
                return Some(LspClient::start_env(&argv, root, lang, &env));
            }
        };
        Some(LspClient::start(&argv, root, lang))
    })
}
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use turbine_text::encoding::{LineEnding, TextEncoding};
use turbine_text::Document;
use turbine_ui::automation::Node;
use crate::file_dialog::FileDialog;
use turbine_ui::dialog::{self as ui, Dialog, DialogResult};
use turbine_ui::editor::EditorView;
use turbine_ui::event::{Button, Event, Key, KeyEvent, KeyKind, Mods, MouseEvent, MouseKind};
use turbine_ui::menu::{Menu, MenuBar, MenuItem, MenuResult};
use turbine_ui::statusbar::{StatusBar, StatusItem};
use turbine_ui::theme::{ControlStyle, Scheme, Style, Theme};
use turbine_ui::window::{Hit, Window};
use turbine_ui::{App, Point, Rect, Surface};

/// A request from the automation socket (or a script).
pub struct Request {
    pub cmd: Value,
    pub reply: Sender<Value>,
}

struct EdWin {
    win: Window,
    ed: EditorView,
    /// The window's vim state while the Vim keymap is on.
    vim: Option<Session>,
    /// Set for terminal windows (then `ed` is an unused empty editor).
    term: Option<TerminalView>,
    /// The terminal's screen as text, refreshed when it changes (for agents).
    term_text: String,
    /// Syntax: the language, what it was detected for, the version sent.
    lang: Option<String>,
    lang_for: Option<Option<PathBuf>>,
    /// A language chosen by hand (Change Language Mode): it wins.
    lang_fixed: Option<String>,
    hl_sent: Option<u64>,
    /// Language server: which one, the version it has, dirty last tick.
    lsp_key: Option<LspKey>,
    lsp_sent: Option<u64>,
    was_dirty: bool,
    /// "output" or "debug" for those windows.
    special: Option<&'static str>,
    /// Docked in a part (the panel, a side bar) instead of on the desktop.
    dock: Option<Side>,
    /// Windows showing the same document share a group: an edit in one
    /// shows in the others (a split of one file).
    mirror: Option<u32>,
}

/// Before a save: trailing spaces trimmed and a final line break, when
/// those settings are on.
fn prepare_save(ed: &mut EditorView, trim: bool, newline: bool) {
    if trim {
        ed.trim_trailing_whitespace();
    }
    if newline && ed.doc.rope.len_chars() > 0 && ed.doc.rope.char(ed.doc.rope.len_chars() - 1) != '\n' {
        let end = ed.doc.rope.len_chars();
        let c = ed.cursor;
        ed.doc.insert(end, "\n", c);
    }
}

impl EdWin {
    /// What it's called in lists and tabs: its file's name, else its
    /// window's title (a hover's page, a help page), else Untitled.
    fn name(&self) -> String {
        if self.ed.doc.path.is_some() || self.win.title.trim().is_empty() {
            self.ed.doc.title()
        } else {
            self.win.title.clone()
        }
    }

    fn is_terminal(&self) -> bool {
        self.term.is_some()
    }
}

pub struct Workbench {
    theme: Theme,
    menubar: MenuBar,
    status: StatusBar,
    /// Windows bottom to top; the last one is active.
    windows: Vec<EdWin>,
    dialog: Option<Dialog>,
    /// The Open / Save As dialog's state (with `dialog` of kind "filedlg").
    file_dlg: Option<FileDialog>,
    /// "Replace it?" over the Save As dialog.
    overwrite_q: Option<Dialog>,
    /// Folders files were opened from or saved to, newest first.
    recent_dirs: Vec<PathBuf>,
    clipboard: String,
    size: (i32, i32),
    quit: bool,
    next_id: u32,
    message: Option<(String, Instant)>,
    driver: Driver,
    /// The agent paused by the person's keys or clicks: it goes on by itself
    /// once they've been quiet a moment (unless Space held it).
    agent_hold: Option<AgentHold>,
    requests: Option<Receiver<Request>>,
    /// Window index being moved/resized with the mouse.
    dragging: Option<usize>,
    /// A window whose scroll bar thumb is being dragged.
    scroll_drag: Option<(usize, bool, usize)>,
    /// Editor (window index) selecting with the mouse.
    selecting: Option<usize>,
    last_click: Option<(Point, Instant)>,
    keymap: Keymap,
    /// True while applying an agent's input (it types literal text).
    from_agent: bool,
    /// Copied text for the system clipboard (the front end takes it).
    clipboard_out: Option<String>,
    highlighter: turbine_syntax::Highlighter,
    /// Highlight requests not answered yet.
    hl_pending: usize,
    lsp: HashMap<LspKey, LspClient>,
    /// Languages with no server (or whose server failed): not tried again.
    lsp_missing: HashSet<String>,
    /// Servers' logs, why one stopped, when to start it again.
    lsp_health: lsp_health::LspHealth,
    /// Terminal profiles: yours, the shells found, the default.
    term_profiles: term_profiles::TermProfiles,
    /// Tooltips made windows: their pages, Back and Forward.
    docwins: docwin::DocWins,
    lspx: lsp_more::LspExtra,
    lens: lens::Lenses,
    /// Peek's box (places, or the call hierarchy), its labels being read,
    /// and a call hierarchy asked for: (server, id, callers).
    peek: Option<peek::Peek>,
    /// Split terminals: each split's terminal -> the one whose tab they
    /// share (side by side in the panel, VS Code's terminal groups).
    term_split: HashMap<u32, u32>,
    /// The notifications centre; your keys (keybindings.json: key,
    /// command), each command's default key, and the shortcuts editor.
    notes: notify_keys::Notes,
    user_keys: Vec<(String, String)>,
    key_defaults: HashMap<String, String>,
    keys_ed: Option<notify_keys::KeysEditor>,
    /// A chord's steps pressed so far, and when; replaying keys that were
    /// no chord (no chords then).
    chord_wait: Option<(Vec<KeyEvent>, Instant)>,
    chord_off: bool,
    /// Merge conflicts in the editors, and the merge editor.
    merge: merge::Merges,
    /// The Testing view: the project's tests, how they went, a run.
    testing: testing::Testing,
    /// A window on another machine: connecting, connected, or failed.
    remote: remote::Remote,
    /// The open .code-workspace file, if any.
    workspace: workspace::Workspace,
    /// The last local project and workspace (look.json's), kept as they
    /// were while the window is on another host.
    look_project: (Value, Value),
    /// The DOS keymap's menu labels (command -> key), as the menus were built.
    dos_keys: HashMap<String, String>,
    /// Emacs's keymap's state: a prefix typed, the mark, the last key a kill.
    emacs: keymap::Emacs,
    /// Each file's undo history, kept between runs.
    undo_store: undo_store::UndoStore,
    /// Notebooks (.ipynb) shown as cells; ones being read; ones shown as
    /// their text (not notebooks after all, or asked for).
    notebooks: HashMap<u32, notebook::Notebook>,
    nb_reading: HashMap<u32, Receiver<Result<(Value, Vec<notebook::ReadCell>), String>>>,
    nb_raw: HashSet<u32>,
    peek_labels: Option<Receiver<Vec<(usize, String)>>>,
    calls_req: Option<(LspKey, i64, bool)>,
    dbx: debug_more::DebugExtra,
    build: build::BuildState,
    preview: preview::PreviewState,
    git: git::GitState,
    extras: extras::Extras,
    /// File managers (XTree's look), by window.
    xtrees: HashMap<u32, crate::xtree::XTree>,
    /// Picture viewers, by window; where this frame's pictures go; and
    /// whether the front end can show them.
    viewers: HashMap<u32, images::Viewer>,
    image_places: Vec<Picture>,
    images_inline: bool,
    lsp_spawn: LspSpawner,
    lsp_requests: HashMap<(LspKey, i64), (LspReq, u32)>,
    completion: Option<Completion>,
    /// Breakpoints: file (canonical) → lines, 1-based.
    breakpoints: BTreeMap<PathBuf, BTreeSet<u32>>,
    /// Breakpoints set aside by Disable All Breakpoints.
    disabled_breakpoints: BTreeMap<PathBuf, BTreeSet<u32>>,
    debug: Option<Debug>,
    dap_spawn: DapSpawner,
    /// What Run starts, per project: (program, arguments).
    run_config: HashMap<PathBuf, (PathBuf, Vec<String>)>,
    /// Guides fetched in the background: (key, title, Markdown or error).
    guide_tx: std::sync::mpsc::Sender<(String, String, Result<String, String>)>,
    guide_rx: Receiver<(String, String, Result<String, String>)>,
    guides_fetching: usize,
    /// AI models (hearth's hub, or local fallbacks); None until started.
    ai: Option<Ai>,
    /// Cursor-style ghost-text completion while typing.
    tab_complete: bool,
    /// The last edit by a person: (when, window, doc version).
    last_edit: Option<(Instant, u32, u64)>,
    /// A completion asked for: (request, window, version, cursor).
    fim_pending: Option<(u64, u32, u64, usize)>,
    /// The chat so far, and the answer being streamed (request id).
    chat_history: Vec<ChatMessage>,
    chat_streaming: Option<(u64, String)>,
    /// The chat model the person picked (else the hub's loaded one).
    chat_model: Option<String>,
    /// Debugging waiting for its build: (language, launch).
    debug_after_build: Option<(String, Launch)>,
    /// Commands run from the palette lately, latest first (they lead it).
    recent_commands: Vec<String>,
    /// Pinned editor tabs (window ids); the tab a tab menu is about;
    /// files open at the last look, and those closed since (Reopen Closed
    /// Editor), with their cursor lines.
    pinned: HashSet<u32>,
    /// Big files being read in the background: their windows (with the
    /// line asked for meanwhile), and what was read.
    loading: HashMap<u32, Option<usize>>,
    #[allow(clippy::type_complexity)]
    loaded: (std::sync::mpsc::Sender<(u32, PathBuf, Result<Document, String>)>, std::sync::mpsc::Receiver<(u32, PathBuf, Result<Document, String>)>),
    /// Files on another host, read in the background: what each turned out to be.
    remote_opened: (std::sync::mpsc::Sender<(u32, PathBuf, RemoteOpen)>, std::sync::mpsc::Receiver<(u32, PathBuf, RemoteOpen)>),
    /// File checks whose commands are being found: (file, project, the
    /// command), and how many are out.
    #[allow(clippy::type_complexity)]
    check_ready: (std::sync::mpsc::Sender<(PathBuf, PathBuf, Option<String>)>, std::sync::mpsc::Receiver<(PathBuf, PathBuf, Option<String>)>),
    checks_finding: usize,
    /// The Welcome page being made.
    welcome_job: Option<std::sync::mpsc::Receiver<String>>,
    /// A debugger being started off the UI thread: (language, what's
    /// debugged, a configuration's type, its result).
    #[allow(clippy::type_complexity)]
    dap_starting: Option<(String, String, Option<String>, std::sync::mpsc::Receiver<Option<std::io::Result<DapClient>>>)>,
    /// Replace All's count or writes, done in the background.
    replace_job: Option<std::sync::mpsc::Receiver<find::ReplaceStep>>,
    /// A new project being written (its folder, first file, note).
    project_making: Option<std::sync::mpsc::Receiver<Result<(PathBuf, PathBuf, String), String>>>,
    /// A debugger being installed: its language, progress and end.
    dbg_install: Option<(String, std::sync::mpsc::Receiver<String>, std::sync::mpsc::Receiver<Result<(), String>>)>,
    /// Language servers being started off the UI thread, and their results.
    lsp_starting: HashSet<LspKey>,
    lsp_started: (std::sync::mpsc::Sender<(LspKey, Option<std::io::Result<LspClient>>)>, std::sync::mpsc::Receiver<(LspKey, Option<std::io::Result<LspClient>>)>),
    /// When each project's direnv environment was last looked at.
    env_checked: HashMap<PathBuf, Instant>,
    /// Saves written off the UI thread: their answers (window, the saved
    /// text's mark, its version, whether to tell, how it went), how many
    /// are out, and the text that failed (auto save leaves it).
    saves: (std::sync::mpsc::Sender<(u32, (usize, u64), u64, bool, Result<(), String>)>, std::sync::mpsc::Receiver<(u32, (usize, u64), u64, bool, Result<(), String>)>),
    saves_pending: usize,
    save_failed: HashMap<u32, u64>,
    /// Questions for the background (smart indent, a language's snippets
    /// and closing words) and the snippets learned, by language.
    asks: asks::Asker,
    snippet_cache: HashMap<String, Vec<turbine_services::lsp::CompletionItem>>,
    /// Editing and saving settings; a save waiting for its formatting
    /// (the window, when it was asked).
    prefs: settings::Prefs,
    save_after_format: Option<(u32, Instant)>,
    /// The theme before the Theme dialog's preview (Cancel goes back).
    theme_before: Option<Theme>,
    /// When an overlay scroll bar shown for a scroll goes (to draw again).
    slider_wake: Option<Instant>,
    /// When something last happened that more may follow soon (a terminal's
    /// output, an agent's request): ticks come fast for a while after.
    busy_at: Option<Instant>,
    /// In the desktop app's own window, the only front end with a window
    /// to move, minimize or close: the title row is for it alone (a
    /// terminal or a browser tab has its own title).
    app_window: bool,
    /// The left button went down with no dialog open: its release may
    /// follow a page's link (a press that closed a dialog mustn't).
    page_press: bool,
    /// Where the text last changed (Last Edit Location), and the front
    /// editor's (window, version) at the last look.
    edit_place: Option<(PathBuf, usize)>,
    edit_seen: Option<(u32, u64)>,
    tab_target: Option<u32>,
    open_files: Vec<(u32, PathBuf, usize)>,
    closed_files: Vec<(PathBuf, usize)>,
    /// Editor groups (VS Code's split editors).
    groups: groups::Groups,
    /// How hard the chat's model thinks ("off" … "high"; None: its own way).
    chat_thinking: Option<String>,
    /// Where the chat's "thinking…" stands until the answer's first words.
    chat_wait: Option<usize>,
    /// The answer's thinking so far, and when it started (shown as it comes).
    chat_thought: (String, Option<Instant>),
    /// Since when the chat's "thinking" shows, and its text last drawn.
    chat_wait_since: Option<(Instant, String)>,
    /// A question asked before the model list arrived.
    pending_question: Option<String>,
    agent: Option<AgentRun>,
    /// A modifier key down, maybe to be tapped alone.
    taps: turbine_ui::TapWatch,
    /// When open files not on disk were last looked for (the tree's).
    unsaved_checked: Option<Instant>,
    /// The AI's thinking shown in the chat (else folded under its headings).
    chat_show_thinking: bool,
    /// Vim keys held for a host sequence (z, [, ], gc): vim_host.rs.
    vim_hold: String,
    /// Vim's shell commands running: (window, kind, command, lines, result).
    vim_shell_jobs: Vec<(u32, String, String, usize, usize, Receiver<Result<std::process::Output, String>>)>,
    /// Lines finished with Enter are reindented (setting).
    auto_reindent: bool,
    /// Where an agent's typing began: (window, line).
    typing_from: Option<(u32, usize)>,
    /// The project's other AI chats, and the one shown (chat_threads.rs).
    chats: Vec<chat_threads::ChatThread>,
    chat_meta: chat_threads::ChatMeta,
    chat_store: chat_store::ChatStore,
    /// A turn a restart interrupted, to go on once the models are known.
    pending_resume: Option<String>,
    /// Where the agent types while the person types in the chat (each has
    /// their own focus then).
    agent_focus: Focus,
    /// Messages sent while the AI worked: they go to it once it's done.
    chat_queue: Vec<String>,
    /// The chat's code blocks' colours, kept while they stay the same.
    chat_code: chat_present::CodeCache,
    /// The width the chat's tables were laid out for.
    chat_present_w: usize,
    /// Open files changed on disk: noticed, reloaded.
    disk: disk_watch::DiskWatch,
    /// Input the lock kept from the IDE: it flashes.
    lock_flash: Option<Instant>,
    /// The person scrolled or looked away from where the AI works: the
    /// view stops following it (Back to AI brings it back).
    ai_view_left: bool,
    /// The window the AI works in (its last action's front window).
    ai_window: Option<u32>,
    /// The AI reading a window: its view sweeps through it, marking lines.
    ai_reading: Option<(u32, Instant)>,
    /// A window's text gliding on after the wheel (drawn again soon).
    gliding: bool,
    /// The wheel's momentum on (off in a terminal: its wheel is coarse and
    /// its frames few).
    wheel_momentum: bool,
    /// The chat's CLI conversation to go on with: (which CLI, model and
    /// project; its session id).
    chat_cli_session: Option<(String, String)>,
    /// Each terminal's output as last kept (a hash of its screen).
    session_terms: HashMap<u32, u64>,
    session_terms_at: Option<Instant>,
    /// The window in front when last looked (renumber).
    front_seen: Option<u32>,
    /// Keys go to the empty editor area, not the docked window in front.
    editor_area_keys: bool,
    /// The AI box's @ list, attachments being read (chat_attach.rs).
    chat: chat_attach::ChatAttach,
    /// The agent a coding-agent CLI is running (cli_run.rs).
    cli_agent: Option<cli_run::CliAgentRun>,
    /// A socket agent's terminal command waiting for Allow: (agent, command, reply).
    socket_approving: Option<(String, Value, Sender<Value>)>,
    /// Socket agents allowed to run terminal commands without asking.
    socket_terminal_ok: HashSet<String>,
    /// The next socket command was just allowed.
    socket_allow_once: bool,
    /// Model servers you added (AI > Model Servers).
    ai_servers: Vec<ai::Server>,
    /// A task given before the model list arrived.
    pending_task: Option<String>,
    /// The automation socket, told to programs in terminals (TURBINE_SOCKET).
    socket_path: Option<PathBuf>,
    /// Where the chosen colours and style are kept.
    look_path: Option<PathBuf>,
    /// The docked parts and their views (Explorer, Search, ...).
    shell: Shell,
    /// Find and Replace in the editor.
    find: FindBar,
    /// The Explorer's file operations and right-click menu.
    ex: explorer_ops::ExOps,
    /// Ctrl+K: an inline AI edit in progress.
    inline: Option<inline_ai::InlineEdit>,
    /// WebAssembly extensions (started by the front end).
    exts: extensions::ExtState,
    session: session::SessionState,
    tip: tooltip::TipState,
    docviews: HashMap<u32, docview::DocView>,
    /// The editor's right-click menu: its list, where, each item's command.
    ed_menu: Option<(ListPopup, Point, Vec<&'static str>)>,
    /// What the front end's window should do (its own title bar's buttons):
    /// 1 minimize, 2 maximize or restore, 3 close, 4 start a move.
    window_op: i32,
    /// What git knows of each open file's lines (marks, blame).
    gitlines: gitlines::GitLines,
    /// Projects whose environment note was shown (loading, blocked).
    env_note: HashSet<PathBuf>,
    /// A status item's drop-up: its list, where, and each choice's action
    /// ("lang:rust", "enc:3", "eol:CRLF").
    status_menu: Option<(ListPopup, Point, Vec<String>)>,
    /// The whole window in cells (one row more than Turbine's own with its
    /// own title bar).
    outer: (i32, i32),
    /// The last key, click or move: for a moment after it, ticks come at
    /// screen rate, so what it started (a listing, colours, a preview)
    /// shows the moment it's ready.
    last_input: Option<Instant>,
}

/// The menu bar: VS Code's menus (File, Edit, Selection, View, Go, Run,
/// Terminal, Help), with Turbine's AI and Tools (Turbo Pascal's: the
/// programs that come with it, Git, extensions'), Borland's ≡ system menu,
/// and the DOS IDEs' items folded in: Search's in Edit, Options' under File
/// > Preferences, Window's under View > Editor Layout and Windows. Items
/// whose feature isn't built yet are shown disabled.
fn menus() -> Vec<Menu> {
    let it = MenuItem::new;
    let sep = MenuItem::separator;
    let sub = MenuItem::sub;
    vec![
        Menu::new(
            "≡",
            vec![
                it("~A~bout Turbine...", "", "help.about"),
                sep(),
                it("~R~epaint Desktop", "", "app.repaint"),
            ],
        ),
        Menu::new(
            "~F~ile",
            vec![
                it("~N~ew Text File", "Ctrl+N", "file.new"),
                it("New Pro~j~ect...", "", "file.new_project"),
                it("New ~W~indow", "Ctrl+Shift+N", "file.new_window"),
                it("Connect to ~H~ost...", "", "remote.connect"),
                it("Reopen in ~C~ontainer", "", "remote.reopen_in_container"),
                it("Rebuild Container", "", "remote.rebuild_container"),
                it("Reopen Locally", "", "remote.reopen_locally"),
                sep(),
                it("~O~pen File...", "F3", "file.open"),
                it("Open ~F~older...", "", "file.open_folder"),
                it("Add Folder to Wor~k~space...", "", "file.add_folder"),
                it("Open Wor~k~space from File...", "", "file.open_workspace"),
                it("Save Workspace As...", "", "file.save_workspace_as"),
                it("Close Workspace", "", "file.close_workspace"),
                it("Open ~R~ecent", "", "file.recent"),
                sep(),
                it("~S~ave", "F2", "file.save"),
                it("Save ~A~s...", "", "file.save_as"),
                it("Save A~l~l", "Ctrl+Alt+S", "file.save_all"),
                sep(),
                it("Re~v~ert File", "", "file.revert"),
                sub(
                    "~E~ncoding",
                    vec![it("~R~eopen with Encoding...", "", "file.reopen_encoding"), it("~S~ave with Encoding...", "", "file.save_encoding")],
                ),
                it("~C~lose Editor", "Ctrl+Shift+W", "window.close"),
                it("Close A~l~l", "Ctrl+K Ctrl+W", "window.close_all"),
                sep(),
                sub(
                    "~P~references",
                    vec![
                        it("~S~ettings...", "Ctrl+,", "options.settings"),
                        it("~K~eymap...", "", "options.keymap"),
                        it("~T~heme...", "", "options.theme"),
                        sep(),
                        it("~E~ditor...", "", "options.editor"),
                        it("~D~irectories...", "", "options.dirs"),
                        it("Keyboard S~h~ortcuts", "", "options.keyboard_shortcuts"),
                        it("User S~n~ippets", "", "options.snippets"),
                    ],
                ),
                sep(),
                it("DOS S~h~ell", "", "view.terminal"),
                it("E~x~it", "Alt+X", "app.quit"),
            ],
        ),
        Menu::new(
            "~E~dit",
            vec![
                it("~U~ndo", "Ctrl+Z", "edit.undo"),
                it("~R~edo", "Ctrl+Y", "edit.redo"),
                sep(),
                it("Cu~t~", "Ctrl+X", "edit.cut"),
                it("~C~opy", "Ctrl+C", "edit.copy"),
                it("~P~aste", "Ctrl+V", "edit.paste"),
                sep(),
                it("~F~ind...", "Ctrl+F", "search.find"),
                it("R~e~place...", "Ctrl+H", "search.replace"),
                it("Search A~g~ain", "Enter", "search.again"),
                it("Search ~P~revious", "", "search.prev"),
                it("Find in F~i~les...", "Ctrl+Shift+F", "search.files"),
                it("Repl~a~ce in Files...", "Ctrl+Shift+H", "search.replace_files"),
                sep(),
                it("Toggle Line C~o~mment", "Ctrl+/", "edit.comment"),
                it("Toggle ~B~lock Comment", "Shift+Alt+A", "edit.block_comment"),
                it("Format ~D~ocument", "Ctrl+Shift+I", "edit.format"),
                it("Rei~n~dent Lines", "", "edit.reindent"),
                it("Trim Trailing ~W~hitespace", "", "edit.trim"),
                sep(),
                it("Trigger ~S~uggest", "Ctrl+Space", "lsp.complete"),
                it("Parameter ~H~ints", "Ctrl+Shift+Space", "lsp.signature"),
                it("~Q~uick Fix...", "Ctrl+.", "edit.quick_fix"),
                it("Emmet: E~x~pand Abbreviation", "", "edit.emmet"),
                it("Re~n~ame Symbol...", "Shift+F2", "edit.rename"),
                it("Change ~L~anguage Mode...", "", "edit.language"),
                it("Install Language Ser~v~er...", "", "lsp.install"),
                it("Restart Language Server", "", "lsp.restart"),
            ],
        ),
        Menu::new(
            "Se~l~ection",
            vec![
                it("Select ~A~ll", "Ctrl+A", "edit.select_all"),
                it("~E~xpand Selection", "Shift+Alt+Right", "selection.expand"),
                it("~S~hrink Selection", "Shift+Alt+Left", "selection.shrink"),
                sep(),
                it("Copy Line ~U~p", "Shift+Alt+Up", "selection.copy_up"),
                it("Copy Line ~D~own", "Shift+Alt+Down", "selection.copy_down"),
                it("Delete Line", "Ctrl+Shift+K", "edit.delete_line"),
                it("Insert Line Below", "", "edit.insert_line_below"),
                it("Insert Line Above", "", "edit.insert_line_above"),
                it("Indent Line", "", "edit.indent"),
                it("Outdent Line", "", "edit.outdent"),
                it("Mo~v~e Line Up", "Alt+Up", "selection.move_up"),
                it("Move Line Do~w~n", "Alt+Down", "selection.move_down"),
                sep(),
                it("Add Cursor A~b~ove", "Ctrl+Alt+Up", "selection.cursor_above"),
                it("Add Cursor Be~l~ow", "Ctrl+Alt+Down", "selection.cursor_below"),
                it("Add ~N~ext Match", "Ctrl+D", "selection.add_next"),
                it("Select All ~O~ccurrences", "Ctrl+Shift+L", "selection.all_matches"),
                it("Add Cursors to L~i~ne Ends", "Shift+Alt+I", "selection.line_ends"),
                it("Duplica~t~e Selection", "", "selection.duplicate"),
                it("~C~olumn Selection Mode", "", "selection.column"),
            ],
        ),
        Menu::new(
            "~V~iew",
            vec![
                it("~C~ommand Palette...", "Ctrl+Shift+P", "view.palette"),
                sep(),
                it("~E~xplorer", "Ctrl+Shift+E", "view.files"),
                it("O~u~tline", "", "view.outline"),
                it("Searc~h~", "Ctrl+Shift+F", "view.search"),
                it("~S~ource Control", "Ctrl+Shift+G", "view.scm"),
                it("~R~un and Debug", "Ctrl+Shift+D", "view.debug"),
                it("Tes~t~ing", "", "view.testing"),
                it("E~x~tensions", "Ctrl+Shift+X", "view.extensions"),
                sep(),
                it("~P~roblems", "Ctrl+Shift+M", "view.problems"),
                it("~O~utput", "Ctrl+Shift+U", "view.output"),
                it("~T~erminal", "Ctrl+`", "view.terminal"),
                it("AI Ch~a~t", "Ctrl+L", "ai.chat"),
                sep(),
                sub(
                    "Appeara~n~ce",
                    vec![
                        it("~F~ull Screen", "F11", "view.full_screen"),
                        it("~Z~en Mode", "", "view.zen"),
                        sep(),
                        it("Primary Side ~B~ar", "Ctrl+B", "view.sidebar"),
                        it("~P~anel", "Ctrl+J", "view.panel"),
                        it("Secondar~y~ Side Bar", "Ctrl+Alt+B", "view.secondary"),
                        it("~S~tatus Bar", "", "view.status_bar"),
                        sep(),
                        it("Editor ~T~abs", "", "view.editor_tabs"),
                        it("Brea~d~crumbs", "", "view.breadcrumbs"),
                        it("~M~inimap", "", "view.minimap"),
                        it("Stic~k~y Scroll", "", "view.sticky_scroll"),
                        it("~L~ine Numbers", "", "view.line_numbers"),
                        it("Render ~W~hitespace", "", "view.whitespace"),
                        it("~R~ight to Left", "", "view.rtl"),
                        sep(),
                        it("Reset La~y~out", "", "view.reset_layout"),
                    ],
                ),
                sub(
                    "Editor ~L~ayout",
                    vec![
                        it("Split ~R~ight", "Ctrl+\\", "view.split_right"),
                        it("Split ~D~own", "", "view.split_down"),
                        it("Split ~L~eft", "", "view.split_left"),
                        it("Split ~U~p", "", "view.split_up"),
                        sep(),
                        it("~S~ingle", "", "view.single_group"),
                        it("Two C~o~lumns", "", "view.two_columns"),
                        it("T~h~ree Columns", "", "view.three_columns"),
                        it("Two Ro~w~s", "", "view.two_rows"),
                        it("~G~rid (2×2)", "", "view.grid"),
                        sep(),
                        it("Move to Ne~x~t Group", "Ctrl+Alt+Right", "view.next_group_editor"),
                        it("Move to ~P~revious Group", "Ctrl+Alt+Left", "view.prev_group_editor"),
                        it("~C~lose Group", "", "view.close_group"),
                        sep(),
                        it("~T~ile", "", "window.tile"),
                        it("C~a~scade", "", "window.cascade"),
                        it("~M~aximize All", "", "window.maximize_all"),
                    ],
                ),
                sub(
                    "~W~indows",
                    vec![
                        it("~Z~oom", "F5", "window.zoom"),
                        it("~N~ext", "F6", "window.next"),
                        it("~P~revious", "Shift+F6", "window.prev"),
                        it("~C~lose", "Alt+F3", "window.close"),
                        it("C~l~ose All", "Ctrl+K Ctrl+W", "window.close_all"),
                        sep(),
                        it("L~i~st...", "Alt+0", "window.list"),
                    ],
                ),
                sep(),
                it("Word Wr~a~p", "Alt+Z", "view.wrap"),
                it("Markdown Pre~v~iew", "Ctrl+Shift+V", "view.preview"),
                sep(),
                it("~F~old", "Ctrl+Shift+[", "view.fold"),
                it("Unfol~d~", "Ctrl+Shift+]", "view.unfold"),
                it("Fold A~l~l", "", "view.fold_all"),
                it("Unfold All", "", "view.unfold_all"),
            ],
        ),
        Menu::new(
            "~G~o",
            vec![
                it("~B~ack", "Alt+Left", "go.back"),
                it("~F~orward", "Alt+Right", "go.forward"),
                sep(),
                it("Go to F~i~le...", "Ctrl+P", "go.file"),
                it("Go to ~S~ymbol...", "Ctrl+Shift+O", "go.symbol"),
                it("Go to Symbol in ~W~orkspace...", "Ctrl+T", "go.workspace_symbol"),
                it("Go to ~D~efinition", "F12", "go.definition"),
                it("Go to Decl~a~ration", "", "go.declaration"),
                it("Go to ~T~ype Definition", "", "go.type_definition"),
                it("Go to I~m~plementations", "Ctrl+F12", "go.implementation"),
                it("Go to ~R~eferences", "Shift+F12", "go.references"),
                sub(
                    "P~e~ek",
                    vec![
                        it("Peek ~D~efinition", "Alt+F12", "go.peek_definition"),
                        it("Peek Decl~a~ration", "", "go.peek_declaration"),
                        it("Peek ~T~ype Definition", "", "go.peek_type_definition"),
                        it("Peek ~I~mplementations", "Ctrl+Shift+F12", "go.peek_implementation"),
                        it("Peek ~R~eferences", "", "go.peek_references"),
                        it("~F~ind All References", "Shift+Alt+F12", "go.find_all_references"),
                        sep(),
                        it("Show ~C~allers (Call Hierarchy)", "Shift+Alt+H", "go.calls_in"),
                        it("Show Calls ~O~ut", "", "go.calls_out"),
                    ],
                ),
                it("Go to ~L~ine...", "Ctrl+G", "search.goto"),
                it("Go to Brac~k~et", "Ctrl+Shift+\\", "go.bracket"),
                it("~N~ext Definition", "Alt+PgDn", "go.next_def"),
                it("~P~revious Definition", "Alt+PgUp", "go.prev_def"),
                sep(),
                it("Next C~h~ange", "Alt+F5", "go.next_change"),
                it("Previo~u~s Change", "Shift+Alt+F5", "go.prev_change"),
                it("Last Edit Lo~c~ation", "", "go.last_edit"),
                sep(),
                it("Ne~x~t Problem", "Alt+F8", "go.next_problem"),
                it("Previous Pr~o~blem", "Alt+F7", "go.prev_problem"),
                sep(),
                sub(
                    "Switch ~E~ditor",
                    vec![
                        it("~N~ext Editor", "Ctrl+PgDn", "editor.next"),
                        it("~P~revious Editor", "Ctrl+PgUp", "editor.prev"),
                        it("~L~ast Used Editor", "Ctrl+Tab", "editor.recent"),
                    ],
                ),
                sub(
                    "Switch ~G~roup",
                    vec![
                        it("Group ~1~", "Ctrl+1", "view.focus_group_1"),
                        it("Group ~2~", "Ctrl+2", "view.focus_group_2"),
                        it("Group ~3~", "Ctrl+3", "view.focus_group_3"),
                        it("Group ~4~", "Ctrl+4", "view.focus_group_4"),
                    ],
                ),
            ],
        ),
        Menu::new(
            "~R~un",
            vec![
                it("~R~un", "Ctrl+F9", "run.run"),
                it("Start ~D~ebugging", "", "run.debug"),
                it("Run ~W~ithout Debugging", "Ctrl+F5", "run.without_debug"),
                it("Program R~e~set", "Ctrl+F2", "run.reset"),
                it("Restart Debugging", "Ctrl+Shift+F5", "run.restart"),
                it("~G~o to Cursor", "F4", "run.to_cursor"),
                it("~T~race Into", "F7", "run.step_into"),
                it("~S~tep Over", "F8", "run.step_over"),
                it("Step O~u~t", "", "run.step_out"),
                it("~P~ause", "", "run.pause"),
                it("~A~rguments...", "", "run.arguments"),
                sep(),
                it("Toggle ~B~reakpoint", "Ctrl+F8", "run.breakpoint"),
                it("Breakpoint Con~d~ition...", "Ctrl+Shift+F8", "run.bp_condition"),
                sub(
                    "All Brea~k~points",
                    vec![
                        it("~E~nable All Breakpoints", "", "run.enable_breakpoints"),
                        it("~D~isable All Breakpoints", "", "run.disable_breakpoints"),
                        it("~R~emove All Breakpoints", "", "run.remove_breakpoints"),
                    ],
                ),
                it("Add ~W~atch...", "Ctrl+F7", "run.watch"),
                it("Break When Value ~C~hanges...", "", "run.watchpoint"),
                it("E~v~aluate/Modify...", "Ctrl+F4", "run.evaluate"),
                it("~I~mmediate Window", "Ctrl+Shift+Y", "run.immediate"),
                sub(
                    "Debugger Setup",
                    vec![
                        it("Debug ~C~onfigurations...", "", "run.configurations"),
                        it("~I~nstall Debugger...", "", "run.install_debugger"),
                        it("Setup ~G~uide", "", "run.debugger_guide"),
                    ],
                ),
                it("~C~all Stack", "Ctrl+F3", "run.stack"),
                sep(),
                sub(
                    "Te~s~ts",
                    vec![
                        it("Run ~A~ll Tests", "Ctrl+; A", "testing.run_all"),
                        it("Run Test at ~C~ursor", "Ctrl+; C", "testing.run_at_cursor"),
                        it("~D~ebug Test at Cursor", "Ctrl+; Ctrl+C", "testing.debug_at_cursor"),
                        it("Run Tests in Current ~F~ile", "Ctrl+; Ctrl+F", "testing.run_file"),
                        it("Rerun F~a~iled Tests", "Ctrl+; F", "testing.run_failed"),
                        it("Rerun ~L~ast Run", "Ctrl+; L", "testing.run_last"),
                        it("~S~top Tests", "", "testing.stop"),
                        sep(),
                        it("Show Test ~O~utput", "Ctrl+; Ctrl+O", "testing.show_output"),
                        it("~R~efresh Tests", "", "testing.refresh"),
                        it("~T~esting View", "", "view.testing"),
                    ],
                ),
                sep(),
                it("C~o~mpile", "Alt+F9", "build.compile"),
                it("~M~ake", "F9", "build.make"),
                it("Bui~l~d All", "", "build.all"),
                it("Stop B~u~ild", "", "build.stop"),
            ],
        ),
        Menu::new(
            "Ter~m~inal",
            vec![
                it("~N~ew Terminal", "Ctrl+Shift+`", "terminal.new"),
                it("New Terminal With ~P~rofile...", "", "terminal.new_with_profile"),
                it("~S~plit Terminal", "", "terminal.split"),
                it("~K~ill Terminal", "", "terminal.kill"),
                sep(),
                it("Select ~D~efault Profile...", "", "terminal.select_default_profile"),
                it("~C~reate Terminal Profile...", "", "terminal.create_profile"),
                it("D~e~lete Terminal Profile...", "", "terminal.delete_profile"),
                sep(),
                it("~F~ind...", "Ctrl+Shift+F", "terminal.find"),
                it("~P~revious Command", "Ctrl+Up", "terminal.prev_command"),
                it("Ne~x~t Command", "Ctrl+Down", "terminal.next_command"),
                sep(),
                it("~R~un Task...", "", "terminal.task"),
                it("Run ~B~uild Task...", "Ctrl+Shift+B", "terminal.build"),
            ],
        ),
        Menu::new(
            "~A~I",
            vec![
                it("~C~hat...", "Ctrl+L", "ai.chat"),
                it("~I~nline Edit", "Ctrl+K", "ai.inline"),
                it("~A~gent...", "Ctrl+I", "ai.agent"),
                it("~T~ab Completion", "", "ai.tab"),
                it("~M~odels...", "", "ai.models"),
                it("Model Se~r~vers...", "", "ai.servers"),
                sep(),
                it("Show Thin~k~ing and Steps", "", "chat.thinking"),
                it("Typing Spee~d~...", "", "ai.speed"),
                it("~N~ew Chat", "", "chat.new"),
                it("New Tem~p~orary Chat", "", "chat.temp"),
                it("C~h~ats...", "", "chat.list"),
                it("D~e~lete Chat", "", "chat.delete"),
                sep(),
                it("Agent ~D~emo", "", "agent.demo"),
                it("Res~u~me Agent", "", "agent.resume"),
                it("~S~top Agent", "Esc", "agent.stop"),
            ],
        ),
        // Turbo Pascal 7's Tools menu: the programs that come with Turbine,
        // Git (VS Code keeps it in Source Control's view), and extensions'
        // items at the end.
        Menu::new(
            "~T~ools",
            vec![
                it("~F~ile Manager", "Ctrl+Alt+F", "tools.file_manager"),
                it("~C~alculator", "", "tools.calculator"),
                it("Show C~l~ipboard", "", "edit.show_clipboard"),
                sep(),
                sub(
                    "G~i~t",
                    vec![
                        it("Open ~C~hanges", "", "git.diff_file"),
                        it("~A~ll Changes", "", "git.diff_all"),
                        it("~S~taged Changes", "", "git.diff_staged"),
                        sep(),
                        it("~H~istory", "", "git.log"),
                        it("~F~ile History", "", "git.log_file"),
                        it("~W~ho Changed This Line", "", "git.blame"),
                        sep(),
                        it("Switch ~B~ranch...", "", "git.checkout"),
                        it("~P~ull", "", "git.pull"),
                        it("P~u~sh", "", "git.push"),
                        it("F~e~tch", "", "git.fetch"),
                        it("S~t~ash", "", "git.stash"),
                        it("P~o~p Stash", "", "git.stash_pop"),
                    ],
                ),
                sep(),
                it("~G~rep (Find in Files)...", "Ctrl+Shift+F", "search.files"),
                it("New ~T~erminal", "Ctrl+Shift+`", "terminal.new"),
                it("Command ~P~alette...", "Ctrl+Shift+P", "view.palette"),
            ],
        ),
        Menu::new(
            "~H~elp",
            vec![
                it("~W~elcome", "", "help.welcome"),
                it("Show All ~C~ommands", "Ctrl+Shift+P", "view.palette"),
                sep(),
                it("C~o~ntents", "F1", "help.contents"),
                it("~I~ndex", "Shift+F1", "help.index"),
                it("~T~opic Search", "Ctrl+F1", "help.topic"),
                sep(),
                it("~L~anguage Guide", "", "help.language"),
                it("Language ~G~uides...", "", "help.guides"),
                it("Download ~A~ll Guides", "", "help.download_all"),
                sep(),
                it("~K~eyboard...", "", "help.keys"),
                it("~V~im Keys...", "", "help.vim"),
                sep(),
                it("~R~eport Issue", "", "help.report_issue"),
                it("A~b~out...", "", "help.about"),
            ],
        ),
    ]
}

/// A file this big (or bigger) is read off the UI thread.
const BIG_FILE: u64 = 2 << 20;

const DEMO_CODE: &str = "fn main() {\n    let name = \"Turbine\";\n    for i in 1..=3 {\n        println!(\"{i}: hello from {name}!\");\n    }\n}\n";

impl Workbench {
    pub fn new(files: &[PathBuf]) -> Self {
        // (ssh://host/path: a window on that host, connected in the background.)
        let container_arg = files.iter().find_map(|f| remote::parse_container(f));
        let files: Vec<PathBuf> = files.iter().filter(|f| remote::parse_container(f).is_none()).cloned().collect();
        let (remote_arg, files) = remote::split_args(&files);
        let files = &files[..];
        let (guide_tx, guide_rx) = std::sync::mpsc::channel();
        let mut wb = Workbench {
            theme: Theme::default(),
            menubar: MenuBar::new(menus()),
            status: StatusBar {
                items: vec![
                    StatusItem::new("F1", "Help", "help.contents"),
                    StatusItem::new("F2", "Save", "file.save"),
                    StatusItem::new("F3", "Open", "file.open"),
                    StatusItem::new("Alt+F3", "Close", "window.close"),
                    StatusItem::new("F5", "Zoom", "window.zoom"),
                    StatusItem::new("F6", "Next", "window.next"),
                    StatusItem::new("F10", "Menu", "menu"),
                ],
                ..Default::default()
            },
            windows: Vec::new(),
            dialog: None,
            file_dlg: None,
            overwrite_q: None,
            recent_dirs: Vec::new(),
            clipboard: String::new(),
            size: (80, 25),
            quit: false,
            next_id: 1,
            message: None,
            driver: Driver::new(),
            agent_hold: None,
            requests: None,
            dragging: None,
            scroll_drag: None,
            selecting: None,
            last_click: None,
            keymap: Keymap::Cua,
            from_agent: false,
            clipboard_out: None,
            highlighter: turbine_syntax::Highlighter::new(),
            hl_pending: 0,
            lsp: HashMap::new(),
            lsp_missing: HashSet::new(),
            lsp_health: Default::default(),
            term_profiles: Default::default(),
            docwins: Default::default(),
            lspx: Default::default(),
            lens: Default::default(),
            peek: None,
            term_split: HashMap::new(),
            notes: Default::default(),
            user_keys: Vec::new(),
            key_defaults: HashMap::new(),
            keys_ed: None,
            chord_wait: None,
            chord_off: false,
            merge: Default::default(),
            testing: Default::default(),
            remote: Default::default(),
            workspace: Default::default(),
            look_project: (Value::Null, Value::Null),
            dos_keys: HashMap::new(),
            emacs: Default::default(),
            undo_store: Default::default(),
            notebooks: HashMap::new(),
            nb_reading: HashMap::new(),
            nb_raw: HashSet::new(),
            peek_labels: None,
            calls_req: None,
            dbx: Default::default(),
            build: Default::default(),
            preview: Default::default(),
            git: Default::default(),
            extras: Default::default(),
            xtrees: HashMap::new(),
            viewers: HashMap::new(),
            image_places: Vec::new(),
            images_inline: false,
            lsp_spawn: default_lsp_spawner(),
            lsp_requests: HashMap::new(),
            completion: None,
            breakpoints: BTreeMap::new(),
            disabled_breakpoints: BTreeMap::new(),
            debug: None,
            dap_spawn: default_dap_spawner(),
            run_config: HashMap::new(),
            guide_tx,
            guide_rx,
            guides_fetching: 0,
            ai: None,
            tab_complete: true,
            last_edit: None,
            fim_pending: None,
            chat_history: Vec::new(),
            chat_streaming: None,
            chat_model: None,
            debug_after_build: None,
            recent_commands: Vec::new(),
            pinned: HashSet::new(),
            loading: HashMap::new(),
            loaded: std::sync::mpsc::channel(),
            remote_opened: std::sync::mpsc::channel(),
            check_ready: std::sync::mpsc::channel(),
            checks_finding: 0,
            welcome_job: None,
            dap_starting: None,
            replace_job: None,
            project_making: None,
            dbg_install: None,
            lsp_starting: HashSet::new(),
            lsp_started: std::sync::mpsc::channel(),
            env_checked: HashMap::new(),
            saves: std::sync::mpsc::channel(),
            saves_pending: 0,
            save_failed: HashMap::new(),
            asks: asks::Asker::default(),
            snippet_cache: HashMap::new(),
            prefs: settings::Prefs::default(),
            save_after_format: None,
            theme_before: None,
            slider_wake: None,
            busy_at: None,
            app_window: false,
            page_press: false,
            edit_place: None,
            edit_seen: None,
            tab_target: None,
            open_files: Vec::new(),
            closed_files: Vec::new(),
            groups: groups::Groups::default(),
            chat_thinking: None,
            chat_wait: None,
            chat_thought: (String::new(), None),
            chat_wait_since: None,
            pending_question: None,
            agent: None,
            taps: Default::default(),
            unsaved_checked: None,
            chat_show_thinking: true,
            vim_hold: String::new(),
            vim_shell_jobs: Vec::new(),
            auto_reindent: true,
            typing_from: None,
            chats: Vec::new(),
            chat_meta: Default::default(),
            chat_store: Default::default(),
            pending_resume: None,
            agent_focus: Focus::Editors,
            chat_queue: Vec::new(),
            chat_code: Default::default(),
            chat_present_w: 0,
            disk: Default::default(),
            lock_flash: None,
            ai_view_left: false,
            ai_window: None,
            ai_reading: None,
            gliding: false,
            wheel_momentum: true,
            chat_cli_session: None,
            session_terms: HashMap::new(),
            session_terms_at: None,
            front_seen: None,
            editor_area_keys: false,
            chat: Default::default(),
            cli_agent: None,
            socket_approving: None,
            socket_terminal_ok: HashSet::new(),
            socket_allow_once: false,
            ai_servers: Vec::new(),
            pending_task: None,
            socket_path: None,
            look_path: None,
            shell: Shell::new(shell::project_of(files), !files.is_empty()),
            find: FindBar::default(),
            ex: explorer_ops::ExOps::default(),
            inline: None,
            exts: extensions::ExtState::default(),
            session: session::SessionState::default(),
            tip: tooltip::TipState::default(),
            docviews: HashMap::new(),
            ed_menu: None,
            window_op: 0,
            gitlines: gitlines::GitLines::default(),
            env_note: HashSet::new(),
            status_menu: None,
            outer: (80, 25),
            last_input: None,
        };
        if let Some(root) = container_arg {
            // (Its files are here: listed now; its programs wait for it.)
            wb.shell.explorer = crate::views::Explorer::new(root.clone());
            wb.shell.explicit_project = true;
            wb.container_connect(root, false, files.to_vec());
        } else if let Some((host, path)) = remote_arg {
            // (Nothing listed here meanwhile: the folder is the host's.)
            wb.shell.explorer = crate::views::Explorer::waiting(path.clone().unwrap_or_else(|| PathBuf::from("~")));
            wb.shell.explicit_project = true;
            wb.remote_connect(host, path, files.to_vec());
        } else {
            for f in files {
                // (A folder is the project: the Explorer shows it.)
                if !f.is_dir() {
                    wb.open_path(f);
                }
            }
        }
        if wb.windows.is_empty() {
            wb.new_window(Document::new());
        }
        wb.sync_menu_checks();
        // (The shells here, for terminal profiles: looked for in the background.)
        wb.term_profiles_look();
        // (The menus show the default chords.)
        // (The DOS keymap's labels noted before any of yours go on them.)
        wb.note_dos_keys();
        wb.apply_user_keys();
        // (DOSBox-X windows a debug session left when Turbine last quit or
        // restarted - their program frozen, waiting for a debugger that's
        // gone: closed, in the background. Not in tests: those mustn't
        // touch the desktop's.)
        #[cfg(not(test))]
        std::thread::spawn(|| {
            for pid in turbine_services::dos::orphan_debuggers() {
                // SAFETY: a signal to a process id just read from /proc.
                unsafe { libc::kill(pid, libc::SIGTERM) };
            }
        });
        wb
    }

    pub fn set_keymap(&mut self, k: Keymap) {
        self.keymap = k;
        for w in &mut self.windows {
            match k {
                Keymap::Vim => {
                    if w.vim.is_none() {
                        let mut v = vim::attach(&mut w.ed);
                        // (The Immediate window: ready to type, at its end.)
                        if w.special == Some("immediate") {
                            vim::key(&mut w.ed, &mut v, &KeyEvent::plain(Key::Char('G')));
                            vim::key(&mut w.ed, &mut v, &KeyEvent::plain(Key::Char('A')));
                        }
                        w.vim = Some(v);
                    }
                }
                Keymap::Cua | Keymap::VsCode | Keymap::Emacs => {
                    w.vim = None;
                    vim::detach(&mut w.ed);
                }
            }
        }
        // (The menus and the status bar show the keymap's keys.)
        self.relabel_for_keymap();
    }

    /// The system clipboard's text, from a front end that has one (the Qt
    /// app), so pasting in Turbine pastes what the desktop copied.
    pub fn set_clipboard(&mut self, text: String) {
        if !text.is_empty() {
            self.clipboard = text;
        }
    }

    /// Run a scroll bar action on window `i`'s view: its text, or the
    /// rendered page when it shows its Preview.
    fn bar_at<T>(&mut self, i: usize, f: impl FnOnce(&mut EdWin) -> T) -> T {
        let id = self.windows[i].win.id;
        let page = self.doc_mode(id) == docview::Mode::Preview && self.docviews.contains_key(&id);
        if page {
            std::mem::swap(&mut self.windows[i].ed, &mut self.docviews.get_mut(&id).unwrap().alt);
        }
        let out = f(&mut self.windows[i]);
        if page {
            std::mem::swap(&mut self.windows[i].ed, &mut self.docviews.get_mut(&id).unwrap().alt);
        }
        out
    }

    /// A right-click in the front editor's text: the cursor there (unless
    /// it's in the selection), and the editor's menu, as VS Code's.
    fn ed_menu_open(&mut self, p: Point) -> bool {
        let Some(w) = self.windows.last_mut().filter(|w| w.term.is_none() && w.dock.is_none() && w.special.is_none() && !self.xtrees.contains_key(&w.win.id)) else { return false };
        if self.docviews.get(&w.win.id).is_some_and(|d| d.mode != docview::Mode::Source) {
            return false;
        }
        let Some(ch) = w.ed.char_at(p) else { return false };
        if !w.ed.selection().is_some_and(|(a, b)| ch >= a && ch < b) {
            w.ed.cursor = ch;
            w.ed.anchor = None;
        }
        let has_sel = w.ed.selection().is_some();
        let lsp = w.lsp_key.is_some();
        let mut items: Vec<(&str, &str, &'static str)> = Vec::new();
        if lsp {
            items.push(("Go to Definition", "F12", "go.definition"));
            items.push(("Go to References", "Shift+F12", "go.references"));
            items.push(("Peek Definition", "Alt+F12", "go.peek_definition"));
            items.push(("Show Call Hierarchy", "Shift+Alt+H", "go.calls_in"));
            items.push(("Rename Symbol...", "Shift+F2", "edit.rename"));
            items.push(("Quick Fix...", "Ctrl+.", "edit.quick_fix"));
        }
        if has_sel {
            items.push(("Cut", "Ctrl+X", "edit.cut"));
            items.push(("Copy", "Ctrl+C", "edit.copy"));
        }
        items.push(("Paste", "Ctrl+V", "edit.paste"));
        items.push(("Select All", "Ctrl+A", "edit.select_all"));
        items.push(("Toggle Line Comment", "Ctrl+/", "edit.comment"));
        if lsp {
            items.push(("Format Document", "Ctrl+Shift+I", "edit.format"));
        }
        items.push(("Command Palette...", "Ctrl+Shift+P", "view.palette"));
        let mut popup = ListPopup::new(items.iter().map(|(l, k, _)| (l.to_string(), k.to_string())).collect());
        popup.max_rows = 14;
        popup.place(p, self.screen());
        self.ed_menu = Some((popup, p, items.iter().map(|i| i.2).collect()));
        true
    }

    /// A right-click in the AI chat's conversation: copy, select, the
    /// chat's own commands.
    fn chat_log_menu_open(&mut self, p: Point) -> bool {
        let Some(w) = self.windows.iter_mut().find(|w| w.special == Some("chat")) else { return false };
        if !w.ed.area().contains(p) || !self.chat_part_rect().is_some_and(|r| r.contains(p)) {
            return false;
        }
        let w = self.windows.iter_mut().find(|w| w.special == Some("chat")).unwrap();
        let has_sel = w.ed.selection().is_some_and(|(a, b)| b > a);
        let mut items: Vec<(&str, &str, &'static str)> = Vec::new();
        if has_sel {
            items.push(("Copy", "Ctrl+C", "chat.copy"));
        }
        items.push(("Select All", "Ctrl+A", "chat.select_all"));
        items.push(("Copy Whole Chat", "", "chat.copy_all"));
        items.push((if self.chat_show_thinking { "Hide Thinking and Steps" } else { "Show Thinking and Steps" }, "", "chat.thinking"));
        items.push(("New Chat", "", "chat.new"));
        items.push(("Chats...", "", "chat.list"));
        let mut popup = ListPopup::new(items.iter().map(|(l, k, _)| (l.to_string(), k.to_string())).collect());
        popup.place(p, self.screen());
        self.ed_menu = Some((popup, p, items.iter().map(|i| i.2).collect()));
        true
    }

    /// A right-click in the front terminal, when its program isn't using
    /// the mouse itself: copy, paste, and the like.
    fn term_menu_open(&mut self, p: Point) -> bool {
        let Some(w) = self.windows.last_mut().filter(|w| w.win.inner().contains(p)) else { return false };
        let Some(t) = w.term.as_mut() else { return false };
        if t.terminal().is_some_and(|t| t.wants_mouse()) {
            return false;
        }
        let has_sel = t.selected_text().is_some();
        let mut items: Vec<(&str, &str, &'static str)> = Vec::new();
        if has_sel {
            items.push(("Copy", "Ctrl+Shift+C", "terminal.copy"));
        }
        items.push(("Paste", "Ctrl+Shift+V", "terminal.paste"));
        items.push(("Select All", "", "terminal.select_all"));
        items.push(("Find...", "Ctrl+Shift+F", "terminal.find"));
        items.push(("Clear", "Ctrl+L", "terminal.clear"));
        items.push(("New Terminal", "Ctrl+Shift+`", "terminal.new"));
        items.push(("Split Terminal", "", "terminal.split"));
        items.push(("Kill Terminal", "", "terminal.kill"));
        let mut popup = ListPopup::new(items.iter().map(|(l, k, _)| (l.to_string(), k.to_string())).collect());
        popup.place(p, self.screen());
        self.ed_menu = Some((popup, p, items.iter().map(|i| i.2).collect()));
        true
    }

    /// A status item's drop-up (file type, encoding, line ends): true when
    /// the command is one of those.
    fn status_menu_open(&mut self, cmd: &str, at: Point) -> bool {
        let Some(w) = self.windows.last().filter(|w| w.term.is_none()) else { return false };
        let (items, acts, sel): (Vec<(String, String)>, Vec<String>, usize) = match cmd {
            "edit.language" => {
                let mut names: Vec<String> = turbine_syntax::BUILTIN.iter().map(|b| b.0.to_string()).collect();
                for n in turbine_syntax::grammars::known() {
                    if !names.contains(&n) {
                        names.push(n);
                    }
                }
                names.sort_by_key(|n| turbine_syntax::label(n).to_lowercase());
                let cur = w.lang.clone().unwrap_or_default();
                let mut items = vec![("Auto Detect".to_string(), String::new())];
                let mut acts = vec!["lang:".to_string()];
                for n in &names {
                    items.push((turbine_syntax::label(n), n.clone()));
                    acts.push(format!("lang:{n}"));
                }
                let sel = names.iter().position(|n| *n == cur).map_or(0, |i| i + 1);
                (items, acts, sel)
            }
            "file.reopen_encoding" => {
                let list = crate::file_dialog::encodings();
                let cur = w.ed.doc.encoding.name();
                let mut items = vec![("Detect it".to_string(), "reopen".to_string())];
                let mut acts = vec!["enc:detect".to_string()];
                let mut sel = 0;
                for (i, (name, _, _)) in list.iter().enumerate() {
                    if name.starts_with(cur) && sel == 0 {
                        sel = i + 1;
                    }
                    items.push((name.clone(), "reopen".into()));
                    acts.push(format!("enc:{i}"));
                }
                (items, acts, sel)
            }
            "file.line_ending" => {
                let crlf = w.ed.doc.line_ending == turbine_text::encoding::LineEnding::CrLf;
                (vec![("LF".into(), "Unix, macOS".into()), ("CRLF".into(), "Windows, DOS".into())], vec!["eol:LF".into(), "eol:CRLF".into()], usize::from(crlf))
            }
            _ => return false,
        };
        let mut popup = ListPopup::new(items);
        popup.max_rows = 16;
        popup.sel = sel;
        popup.place(at, self.screen());
        self.status_menu = Some((popup, at, acts));
        true
    }

    fn status_choice(&mut self, a: &str) {
        if let Some(x) = a.strip_prefix("scm:") {
            self.scm_action(x);
            return;
        }
        if self.chat_picker_choice(a) || self.chat_thread_choice(a) || self.text_field_choice(a) || self.term_profile_choice(a) {
            return;
        }
        let Some(w) = self.windows.iter_mut().rev().find(|w| w.term.is_none() && w.special.is_none()) else { return };
        if let Some(lang) = a.strip_prefix("lang:") {
            w.lang_fixed = (!lang.is_empty()).then(|| lang.to_string());
            w.lang_for = None;
        } else if let Some(e) = a.strip_prefix("enc:") {
            let list = crate::file_dialog::encodings();
            let enc = e.parse::<usize>().ok().and_then(|i| list.get(i)).and_then(|(_, l, _)| turbine_text::encoding::TextEncoding::for_label(l));
            let r = w.ed.doc.reopen_as(enc);
            w.ed.cursor = w.ed.cursor.min(w.ed.doc.rope.len_chars());
            w.hl_sent = None;
            let name = w.ed.doc.encoding.name();
            self.say(match r {
                Ok(()) => format!("Reopened as {name}"),
                Err(e) => format!("Can't reopen: {e}"),
            });
        } else if let Some(e) = a.strip_prefix("eol:") {
            use turbine_text::encoding::LineEnding;
            let want = if e == "CRLF" { LineEnding::CrLf } else { LineEnding::Lf };
            if w.ed.doc.line_ending != want {
                w.ed.doc.line_ending = want;
                w.ed.doc.dirty = true;
                self.say(format!("Line ends: {e} (saved as such)"));
            }
        }
    }

    /// The Borland line:column cells before the sideways bar in a window's bottom edge.
    fn hbar_skip(&self) -> i32 {
        if self.theme.style.window_numbers { 13 } else { 2 }
    }

    /// Whether window `i`'s sideways bar is over its last row (its bottom
    /// edge being the panel's top).
    fn hbar_inside(&self, i: usize) -> bool {
        let w = &self.windows[i];
        let l = self.layout();
        let shared = l.bottom.is_some_and(|b| b.y == w.win.rect.bottom() - 1) || (self.group_count() > 1 && w.dock.is_none() && w.win.rect.bottom() != l.editors.bottom());
        shared && w.ed.hbar_inside_shown()
    }

    /// The menu model, for native menu bars (the desktop's global menu).
    pub fn menus(&self) -> &[Menu] {
        &self.menubar.menus
    }

    /// The active window's title (for a desktop window's title).
    pub fn title(&self) -> String {
        let t = self.windows.last().map(|w| w.win.title.clone()).unwrap_or_default();
        // (A workspace's name, and the host a window is on, as VS Code's say.)
        let t = match self.workspace.name() {
            Some(n) if t.is_empty() => format!("{n} (Workspace)"),
            Some(n) => format!("{t} - {n} (Workspace)"),
            None => t,
        };
        let kind = self.remote.kind();
        match &self.remote.host {
            Some(h) if t.is_empty() => format!("[{kind}: {h}]"),
            Some(h) => format!("{t} [{kind}: {h}]"),
            None => t,
        }
    }

    /// A whole theme: its controls' look (and what comes with it), then
    /// its colours.
    pub fn apply_theme(&mut self, t: Theme) {
        self.apply_style(t.style);
        self.theme.scheme = t.scheme;
    }

    /// A control style, and the rest of its look when it has one (QBasic:
    /// its colours, no line numbers, editors filling the screen).
    pub fn apply_style(&mut self, style: ControlStyle) {
        // (A family's other colours kept: VS Code Light under VS Code's style.)
        let family = |n: &str| n.split(' ').take(2).collect::<Vec<_>>().join(" ");
        if let Some(name) = style.scheme.filter(|n| family(n) != family(self.theme.scheme.name)) {
            if let Some(sc) = Scheme::all().into_iter().find(|s| s.name == name) {
                self.theme.scheme = sc;
            }
        }
        let numbers = style.line_numbers;
        let full = style.dos_status;
        self.theme.style = style;
        let desk = self.desktop();
        for w in &mut self.windows {
            if w.special.is_none() && w.term.is_none() {
                w.ed.line_numbers = numbers;
            }
            // QBasic's editors fill the screen (Window > Tile still splits them).
            if full && w.special.is_none() && !w.win.zoomed {
                w.win.toggle_zoom(desk);
            }
        }
        self.sync_menu_checks();
    }

    /// Lay out open dialogs for the screen and control style (their
    /// controls' places come from this).
    fn layout_dialogs(&mut self) {
        let screen = self.screen();
        let theme = self.theme.clone();
        for d in [&mut self.dialog, &mut self.overwrite_q].into_iter().flatten() {
            d.layout(screen, &theme);
        }
        if let (Some(f), Some(d)) = (&mut self.file_dlg, &mut self.dialog) {
            f.fit(d);
        }
    }

    /// The colours and control style in use.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Where the chosen look is kept (set by the front end; tests keep none).
    pub fn set_look_path(&mut self, p: PathBuf) {
        self.disk.look_seen = std::fs::metadata(&p).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
        if let Ok(text) = std::fs::read_to_string(&p) {
            self.disk.look_text = Some(text.clone());
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                self.disk.look_json = Some(v.clone());
                self.apply_look_appearance(&v);
                self.apply_layout_json(&v["layout"]);
                self.apply_settings_json(&v["settings"]);
                // Started without a file or folder: the last project (or
                // workspace) again.
                // (Kept as the home folder by an older build: the project
                // last used instead, by its session.)
                let saved = v["project"].as_str().map(PathBuf::from).filter(|p| p.is_dir() && !Self::not_a_project(p));
                let project = saved.or_else(|| p.parent().and_then(|d| Self::last_session_project(&d.join("sessions"))));
                self.look_project = (project.as_ref().map_or(v["project"].clone(), |p| json!(p.display().to_string())), v["workspace"].clone());
                if !self.shell.explicit_project {
                    if let Some(w) = v["workspace"].as_str().map(PathBuf::from).filter(|w| w.is_file()) {
                        self.open_workspace(&w);
                    } else if let Some(p) = project {
                        self.shell.explorer.set_root(p);
                    }
                }
            }
        }
        self.look_path = Some(p);
        self.load_user_keys();
        self.restore_session();
    }

    /// The project whose session changed last (not the home folder).
    fn last_session_project(sessions: &Path) -> Option<PathBuf> {
        let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
        for e in std::fs::read_dir(sessions).ok()?.flatten() {
            let f = e.path().join("session.json");
            let Ok(t) = std::fs::metadata(&f).and_then(|m| m.modified()) else { continue };
            let Some(p) = std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v["project"].as_str().map(PathBuf::from)) else { continue };
            if p.is_dir() && !Self::not_a_project(&p) && best.as_ref().is_none_or(|(bt, _)| t > *bt) {
                best = Some((t, p));
            }
        }
        best.map(|(_, p)| p)
    }

    /// A folder too broad to be a project to reopen: the home folder, /.
    fn not_a_project(p: &Path) -> bool {
        p.parent().is_none() || std::env::var_os("HOME").is_some_and(|h| Path::new(&h) == p)
    }

    /// Keep the look and layout for next time (written off the UI thread).
    fn save_look(&mut self) {
        if let Some(p) = self.look_path.clone() {
            let v = self.look_json();
            let text = serde_json::to_string_pretty(&v).unwrap_or_default();
            self.disk.look_text = Some(text.clone());
            self.disk.look_json = Some(v);
            std::thread::spawn(move || write_whole(&p, &text));
        }
    }

    /// What look.json keeps.
    fn look_json(&self) -> Value {
        {
            json!({
                "theme": self.theme.name(),
                "style": self.theme.style.name,
                "scheme": self.theme.scheme.name,
                "layout": self.layout_json(),
                // (Yours: a workspace's settings over them aren't kept.)
                "settings": self.user_settings_json(),
                // (A window on another host keeps this machine's last project.)
                // (The home folder or / isn't a project to come back to: the
                // last real one is kept.)
                "project": if turbine_host::fs::local() && !Self::not_a_project(&self.shell.explorer.root) { json!(self.shell.explorer.root.display().to_string()) } else { self.look_project.0.clone() },
                "workspace": if turbine_host::fs::local() { json!(self.workspace.file.as_ref().map(|f| f.display().to_string())) } else { self.look_project.1.clone() },
            })
        }
    }

    /// An agent (or a question for it) is still at work.
    pub fn agent_running(&self) -> bool {
        self.agent.is_some() || self.cli_agent.is_some() || self.pending_task.is_some() || self.chat_streaming.is_some() || self.pending_question.is_some()
    }

    /// Its own title bar unless the settings say otherwise (the app's default).
    pub fn default_own_title_bar(&mut self, on: bool) {
        self.shell.own_title_bar = on;
    }

    /// Drawn in the desktop app's window (its title row can be shown).
    pub fn set_app_window(&mut self) {
        self.app_window = true;
    }

    /// The app's window drawn with Turbine's own title bar (no desktop frame).
    pub fn own_title_bar(&self) -> bool {
        self.shell.own_title_bar
    }

    /// The window action asked for by the title bar's buttons (0: none).
    pub fn take_window_op(&mut self) -> i32 {
        std::mem::take(&mut self.window_op)
    }

    /// The front end can draw pictures (the app; a kitty-graphics terminal).
    pub fn set_images_inline(&mut self, on: bool) {
        self.images_inline = on;
    }

    pub fn set_socket_path(&mut self, p: PathBuf) {
        self.socket_path = Some(p);
    }

    pub fn set_requests(&mut self, rx: Receiver<Request>) {
        self.requests = Some(rx);
    }

    pub fn driver_mut(&mut self) -> &mut Driver {
        &mut self.driver
    }

    /// Where the editor windows go (between the docked parts).
    fn desktop(&self) -> Rect {
        self.layout().editors
    }

    /// Rows the status line takes (none when it's hidden).
    fn status_rows(&self) -> i32 {
        i32::from(self.shell.status_bar)
    }

    /// Zen mode: only the editors (no side bars, panel or status line),
    /// full screen; again (or Esc Esc), all back as it was.
    fn toggle_zen(&mut self) {
        let d = &mut self.shell.dock;
        match self.shell.zen.take() {
            Some((l, b, r, st, fs)) => {
                d.left.visible = l;
                d.bottom.visible = b;
                d.right.visible = r;
                self.shell.status_bar = st;
                if !fs && self.shell.full_screen {
                    self.shell.full_screen = false;
                    self.window_op = 7;
                }
            }
            None => {
                self.shell.zen = Some((d.left.visible, d.bottom.visible, d.right.visible, self.shell.status_bar, self.shell.full_screen));
                d.left.visible = false;
                d.bottom.visible = false;
                d.right.visible = false;
                self.shell.status_bar = false;
                if !self.shell.full_screen {
                    self.shell.full_screen = true;
                    self.window_op = 6;
                }
                self.focus_editor();
                self.say("Zen Mode: Esc Esc to leave");
            }
        }
        self.layout_dock();
        self.sync_menu_checks();
    }

    fn screen(&self) -> Rect {
        Rect::new(0, 0, self.size.0, self.size.1)
    }

    fn say(&mut self, m: impl Into<String>) {
        let m = m.into();
        // (Kept in the notifications centre; in the status line unless
        // Do Not Disturb.)
        self.notes.add(&m);
        if !self.notes.dnd {
            self.message = Some((m, Instant::now()));
        }
    }

    fn active(&mut self) -> Option<&mut EdWin> {
        self.windows.last_mut()
    }

    fn renumber(&mut self) {
        self.note_closed();
        // (The window in front closed and a docked one is left in front, as
        // the panel's terminal once the last file closes: the keys stay
        // with the empty editor area, as VS Code's, until you go to it.)
        let front = self.windows.last().map(|w| (w.win.id, w.dock.is_some()));
        let gone = self.front_seen.is_some_and(|id| !self.windows.iter().any(|w| w.win.id == id));
        self.editor_area_keys = match front {
            Some((_, true)) if gone => true,
            Some((id, _)) if Some(id) != self.front_seen => false,
            None => false,
            _ => self.editor_area_keys,
        };
        self.front_seen = front.map(|f| f.0);
        let mut n = 0;
        for w in self.windows.iter_mut() {
            if w.dock.is_some() {
                w.win.number = None;
            } else {
                n += 1;
                w.win.number = Some(n);
            }
        }
    }

    /// An editor for a document, with the settings every editor has.
    fn fresh_editor(&self, doc: Document) -> EditorView {
        let mut ed = EditorView::new(doc);
        ed.line_numbers = self.shell.line_numbers.unwrap_or(self.theme.style.line_numbers);
        ed.wrap = self.shell.word_wrap;
        ed.wrap_column = self.shell.word_wrap_column;
        ed.show_whitespace = self.shell.show_whitespace;
        ed.rainbow_brackets = self.shell.rainbow_brackets;
        ed.indent_guides = self.shell.indent_guides;
        ed.match_brackets = self.shell.match_brackets;
        ed.auto_close = self.prefs.auto_close;
        ed
    }

    fn new_window(&mut self, doc: Document) {
        let d = self.desktop();
        let n = self.windows.len() as i32;
        let off = (n * 2) % (d.h / 2).max(1);
        let rect = Rect::new(d.x + off, d.y + off / 2, (d.w - off).max(20), (d.h - off / 2).max(6));
        let title = doc.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| doc.title());
        let mut win = Window::new(self.next_id, &title, rect);
        // (Editors fill their area, one per tab, as in Cursor; Window >
        // Tile and Cascade still lay them out DOS style.)
        win.toggle_zoom(d);
        self.next_id += 1;
        let ed = self.fresh_editor(doc);
        let mut ew = EdWin { win, ed, vim: None, term: None, term_text: String::new(), lang: None, lang_for: None, lang_fixed: None, hl_sent: None, lsp_key: None, lsp_sent: None, was_dirty: false, special: None, dock: None, mirror: None };
        if self.keymap == Keymap::Vim {
            ew.vim = Some(vim::attach(&mut ew.ed));
        }
        self.windows.push(ew);
        self.renumber();
    }

    #[allow(dead_code)] // tests
    pub fn set_dap_spawner(&mut self, f: DapSpawner) {
        self.dap_spawn = f;
    }

    /// A path resolved (links followed): asked many times a tick, so kept
    /// a few seconds rather than asking the disk each time.
    fn canon(p: &Path) -> PathBuf {
        thread_local! {
            static MEMO: std::cell::RefCell<HashMap<PathBuf, (PathBuf, Instant)>> = Default::default();
        }
        MEMO.with(|m| {
            if let Some((r, t)) = m.borrow().get(p) {
                if t.elapsed() < Duration::from_secs(10) {
                    return r.clone();
                }
            }
            // (On another host: as it is, not asked there from the UI thread.)
            let r = if turbine_host::fs::local() { std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()) } else { p.to_path_buf() };
            let mut m = m.borrow_mut();
            if m.len() > 4096 {
                m.clear();
            }
            m.insert(p.to_path_buf(), (r.clone(), Instant::now()));
            r
        })
    }

    /// The window that shows a special pane ("output", "debug"), made if needed.
    fn special_window(&mut self, kind: &'static str) -> usize {
        if let Some(i) = self.windows.iter().position(|w| w.special == Some(kind)) {
            return i;
        }
        let d = self.desktop();
        let (title, rect) = match kind {
            "output" => ("Output", Rect::new(d.x, d.bottom() - (d.h / 3).max(6), d.w / 2, (d.h / 3).max(6))),
            "immediate" => ("Immediate", Rect::new(d.x, d.bottom() - (d.h / 4).max(5), d.w, (d.h / 4).max(5))),
            _ => ("Debug", Rect::new(d.x + d.w / 2, d.bottom() - (d.h / 3).max(6), d.w - d.w / 2, (d.h / 3).max(6))),
        };
        let mut win = Window::new(self.next_id, title, rect);
        win.min_h = 4;
        self.next_id += 1;
        let mut ed = EditorView::new(Document::new());
        ed.line_numbers = false;
        let mut w = EdWin {
            win,
            ed,
            vim: None,
            term: None,
            term_text: String::new(),
            lang: None,
            lang_for: Some(None),
            lang_fixed: None,
            hl_sent: None,
            lsp_key: None,
            lsp_sent: None,
            was_dirty: false,
            special: Some(kind),
            dock: Some(Side::Bottom),
            mirror: None,
        };
        w.win.number = None;
        // Below the active window, so the code stays in front.
        let at = self.windows.len().saturating_sub(1);
        self.windows.insert(at, w);
        self.renumber();
        at
    }

    fn append_output(&mut self, text: &str) {
        let i = self.special_window("output");
        let ed = &mut self.windows[i].ed;
        let end = ed.doc.rope.len_chars();
        ed.doc.insert(end, text, end);
        ed.doc.dirty = false;
        ed.cursor = ed.doc.rope.len_chars();
    }

    fn show_debug_info(&mut self) {
        let Some(d) = &self.debug else { return };
        let mut t = String::new();
        if !self.dbx.watches.is_empty() {
            t.push_str("Watch\n");
            for l in self.watch_lines() {
                t.push_str(&l);
                t.push('\n');
            }
            t.push('\n');
        }
        t.push_str("Call stack\n");
        for f in &d.frames {
            let place = f.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            t.push_str(&format!("  {}  {}:{}\n", f.name, place, f.line));
        }
        for (scope, vars) in &d.scopes {
            t.push_str(&format!("\n{scope}\n"));
            for v in vars {
                let kind = if v.kind.is_empty() { String::new() } else { format!(": {}", v.kind) };
                t.push_str(&format!("  {}{kind} = {}\n", v.name, v.value));
            }
        }
        let i = self.special_window("debug");
        let ed = &mut self.windows[i].ed;
        ed.doc = Document::from_str(&t);
        ed.cursor = 0;
    }

    /// Guess what Run should start for the active file.
    /// The source of the program to run or debug, and its language: the
    /// front file when its language can be debugged; else the editor last
    /// in front that can be (a Makefile in front: the program's source,
    /// not the Makefile); else, in a DOS project, its main source.
    fn program_source(&self) -> Option<(PathBuf, String)> {
        // (Every language but a build's or data's files: those aren't a
        // program to run.)
        let debuggable = |l: &str| {
            !matches!(
                l,
                "" | "make" | "cmake" | "meson" | "just" | "json" | "jsonc" | "yaml" | "toml" | "ini" | "xml" | "csv" | "markdown" | "text" | "css" | "dockerfile" | "gitignore" | "gitattributes" | "git-config" | "gitcommit" | "git-rebase" | "diff" | "nginx" | "caddyfile" | "gomod" | "gowork"
            )
        };
        // (Not a header - a .h is no program - and, with a project open,
        // one of its files: one opened from elsewhere, as Turbine's DOS
        // debugger stub in its cache, isn't what's being debugged.)
        let header = |p: &Path| p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "h" | "hh" | "hpp" | "hxx" | "inc" | "inl"));
        let project = Some(self.shell.explorer.root.clone()).filter(|r| r.is_dir() && !Workbench::not_a_project(r)).map(|r| Self::canon(&r));
        let in_project = |p: &Path| project.as_ref().is_none_or(|r| Self::canon(p).starts_with(r));
        let files: Vec<(PathBuf, String)> = self.windows.iter().rev().filter(|w| w.term.is_none() && w.special.is_none()).filter_map(|w| Some((w.ed.doc.path.clone()?, w.lang.clone().unwrap_or_default()))).collect();
        let front = files.first().map(|f| f.0.clone());
        if let Some(f) = files.iter().find(|(p, l)| debuggable(l) && !header(p) && in_project(p)) {
            return Some(f.clone());
        }
        let root = match &project {
            Some(r) => r.clone(),
            None => lsp::project_root(&front?),
        };
        let main = turbine_services::dos::main_source(&root)?;
        let lang = if main.extension().is_some_and(|e| e == "c" || e == "C") { "c" } else { "cpp" };
        Some((main, lang.to_string()))
    }

    fn guess_program(&self) -> Option<(PathBuf, PathBuf, String)> {
        let (path, lang) = self.program_source()?;
        let root = lsp::project_root(&path);
        if let Some((p, _)) = self.run_config.get(&root) {
            return Some((root.clone(), p.clone(), lang));
        }
        let program = match lang.as_str() {
            "rust" => {
                let name = turbine_host::fs::read_to_string(root.join("Cargo.toml"))
                    .ok()
                    .and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("name").map(|r| r.trim_start_matches([' ', '=']).trim().trim_matches('"').to_string())))
                    .unwrap_or_else(|| "main".into());
                root.join("target/debug").join(name)
            }
            "c" | "cpp" => path.with_extension(""),
            _ => path.clone(),
        };
        Some((root, program, lang))
    }

    fn arguments_dialog(&mut self) {
        let Some((root, program, _)) = self.guess_program() else {
            self.say("Open a file of the program first");
            return;
        };
        let args = self.run_config.get(&root).map(|(_, a)| a.join(" ")).unwrap_or_default();
        let d = Dialog::new(&format!("arguments:{}", root.display()), "Program and Arguments")
            .body(ui::col(vec![
                ui::input("program", "~P~rogram to run:", &program.display().to_string()).chars(50),
                ui::input("args", "~A~rguments:", &args).chars(50),
            ]))
            .buttons(vec![ui::button("ok", "O~K~", true), ui::button("cancel", "Cancel", false)]);
        self.dialog = Some(d);
    }

    fn start_debugging(&mut self, stop_on_entry: bool) {
        if self.start_with_config(stop_on_entry) {
            return;
        }
        let Some((root, program, lang)) = self.guess_program() else {
            self.say("Open a file of the program to debug first");
            return;
        };
        let args = self.run_config.get(&root).map(|(_, a)| a.clone()).unwrap_or_default();
        // (The language's way: a build with debug information first when
        // it's compiled, then the program it makes; none when the program
        // was set by hand, in Run > Arguments.)
        let file = self.program_source().map(|(f, _)| f);
        let prep = match (&file, self.run_config.contains_key(&root)) {
            (Some(f), false) => dap::prepare(&lang, f, &root),
            _ => dap::Prep { program: program.clone(), cwd: root.clone(), ..Default::default() },
        };
        let launch = Launch { program: prep.program.clone(), args, cwd: prep.cwd.clone(), stop_on_entry, extra: prep.extra.clone(), ..Default::default() };
        // (A DOS program's debugger is GDB's, through the emulator's port.)
        let lang = prep.adapter_lang.clone().unwrap_or(lang);
        if let Some(build) = prep.build {
            self.save_all_quietly();
            // (Watcom's and Turbo C++'s own debuggers: the task opens them.)
            if let Some(name) = &prep.external {
                let t = turbine_services::build::Task { label: format!("Debug in {name}"), command: build, cwd: root.clone(), group: String::new(), default: false };
                self.run_task(&t);
                return;
            }
            let t = turbine_services::build::Task { label: "Build for debugging".into(), command: build, cwd: root.clone(), group: String::new(), default: false };
            self.run_task(&t);
            self.debug_after_build = Some((lang, launch));
            return;
        }
        self.launch_debugger(lang, launch);
    }

    /// Start the language's adapter on a program (built if it had to be).
    pub(super) fn launch_debugger(&mut self, lang: String, launch: Launch) {
        let what = launch.program.display().to_string();
        self.spawn_debugger(lang, launch, what, None);
    }

    /// Find and start the adapter on a thread of its own; `dap_tick` takes
    /// it. `kind`: a launch.json configuration's type (said if there's no
    /// adapter for it).
    pub(super) fn spawn_debugger(&mut self, lang: String, launch: Launch, what: String, kind: Option<String>) {
        if self.dap_starting.is_some() {
            self.say("The debugger is starting already");
            return;
        }
        let (spawn, bps, (tx, rx)) = (self.dap_spawn.clone(), self.breakpoints.clone(), std::sync::mpsc::channel());
        let l = lang.clone();
        std::thread::spawn(move || {
            let _ = tx.send(spawn(&l, launch, bps));
        });
        self.say(format!("Starting the debugger for {what}…"));
        self.dap_starting = Some((lang, what, kind, rx));
    }

    /// Each tick: a debugger started in the background, taken.
    fn dap_tick(&mut self) {
        let Some((_, _, _, rx)) = &self.dap_starting else { return };
        let Ok(r) = rx.try_recv() else { return };
        let (lang, what, kind, _) = self.dap_starting.take().unwrap();
        match r {
            None => match kind {
                Some(k) => self.say(format!("No debugger for \"{k}\" ({lang}): Run > Debugger Setup")),
                None => self.offer_debugger(&lang),
            },
            Some(Err(e)) => self.say(format!("Debugger didn't start: {e}")),
            Some(Ok(mut c)) => {
                c.options = self.dbx.bp_opts.clone();
                self.say(format!("Debugging {what} with {}", c.name()));
                self.debug_started(c);
            }
        }
    }

    fn debug_started(&mut self, c: DapClient) {
        let mut c = c;
        c.watchpoints = self.dbx.watchpoints.clone();
        self.debug = Some(Debug { client: c, frames: Vec::new(), scopes: Vec::new(), temp: None });
        for v in &mut self.dbx.watch_vals {
            *v = None;
        }
        self.debug_layout();
    }

    fn debug_command(&mut self, cmd: &str) {
        let paused = self.debug.as_ref().is_some_and(|d| !d.client.running);
        match cmd {
            "run.run" if paused => self.debug.as_mut().unwrap().client.continue_(),
            "run.run" | "run.debug" if self.debug.is_none() => self.start_debugging(false),
            "run.step_into" if self.debug.is_none() => self.start_debugging(true),
            "run.step_into" if paused => self.debug.as_mut().unwrap().client.step_in(),
            "run.step_over" if self.debug.is_none() => self.start_debugging(true),
            "run.step_over" if paused => self.debug.as_mut().unwrap().client.step_over(),
            "run.step_out" if paused => self.debug.as_mut().unwrap().client.step_out(),
            "run.pause" => {
                if let Some(d) = &mut self.debug {
                    d.client.pause();
                }
            }
            "run.reset" => {
                if let Some(mut d) = self.debug.take() {
                    d.client.stop();
                    self.clear_exec_line();
                    self.say("Program reset");
                }
            }
            "run.to_cursor" => {
                let Some(w) = self.windows.last() else { return };
                let Some(path) = w.ed.doc.path.clone().map(|p| Self::canon(&p)) else { return };
                let line = w.ed.cursor_line_col().0 as u32 + 1;
                let added = self.breakpoints.entry(path.clone()).or_default().insert(line);
                let lines = self.breakpoints.get(&path).cloned().unwrap_or_default();
                match &mut self.debug {
                    Some(d) => {
                        d.client.set_breakpoints(&path, lines);
                        if added {
                            d.temp = Some((path, line));
                        }
                        if !d.client.running {
                            d.client.continue_();
                        }
                    }
                    None => {
                        self.start_debugging(false);
                        if let (Some(d), true) = (&mut self.debug, added) {
                            d.temp = Some((path, line));
                        }
                    }
                }
            }
            "run.breakpoint" => {
                let Some(w) = self.windows.last() else { return };
                let Some(path) = w.ed.doc.path.clone().map(|p| Self::canon(&p)) else {
                    self.say("Save the file first to set breakpoints in it");
                    return;
                };
                let line = w.ed.cursor_line_col().0 as u32 + 1;
                self.toggle_breakpoint(path, line);
            }
            "run.stack" => {
                self.special_window("debug");
                self.show_debug_info();
            }
            "run.restart" => {
                if let Some(mut d) = self.debug.take() {
                    d.client.stop();
                    self.clear_exec_line();
                }
                self.start_debugging(false);
            }
            "run.remove_breakpoints" | "run.disable_breakpoints" | "run.enable_breakpoints" => {
                // (Disabled ones are kept aside, sent as none, until enabled.)
                let before: Vec<PathBuf> = self.breakpoints.keys().chain(self.disabled_breakpoints.keys()).cloned().collect();
                match cmd {
                    "run.remove_breakpoints" => {
                        self.breakpoints.clear();
                        self.disabled_breakpoints.clear();
                    }
                    "run.disable_breakpoints" => {
                        for (p, set) in std::mem::take(&mut self.breakpoints) {
                            self.disabled_breakpoints.entry(p).or_default().extend(set);
                        }
                    }
                    _ => {
                        for (p, set) in std::mem::take(&mut self.disabled_breakpoints) {
                            self.breakpoints.entry(p).or_default().extend(set);
                        }
                    }
                }
                if let Some(d) = &mut self.debug {
                    for p in before {
                        d.client.set_breakpoints(&p, self.breakpoints.get(&p).cloned().unwrap_or_default());
                    }
                }
                let n: usize = self.disabled_breakpoints.values().map(|s| s.len()).sum();
                self.say(match cmd {
                    "run.remove_breakpoints" => "All breakpoints removed".to_string(),
                    "run.disable_breakpoints" => format!("{n} breakpoints disabled (Run > Enable All Breakpoints)"),
                    _ => "Breakpoints enabled".to_string(),
                });
            }
            _ if self.debug.as_ref().is_some_and(|d| d.client.running) => self.say("The program is running (Run > Pause stops it)"),
            _ => {}
        }
    }

    /// Open a language's guide in a Help window (fetched in the background
    /// the first time, then kept for offline reading).
    fn open_guide(&mut self, key: &str) {
        use turbine_services::guides;
        let Some(g) = guides::find(key) else {
            self.say(format!("No guide for {key}"));
            return;
        };
        let (key, title) = (g.key().to_string(), g.title.to_string());
        if let Some(i) = self.windows.iter().position(|w| w.special == Some("help") && w.win.title == format!("HELP: {title}")) {
            let w = self.windows.remove(i);
            self.windows.push(w);
            self.renumber();
            return;
        }
        self.show_help(&title, &format!("# {title}\n\nFetching this guide from its site... (it's kept for offline reading after this)\n"));
        if !guides::is_kept(&key) {
            self.say(format!("Fetching the {title} guide..."));
        }
        let tx = self.guide_tx.clone();
        self.guides_fetching += 1;
        std::thread::spawn(move || {
            let r = guides::guide_markdown(&key, false);
            let _ = tx.send((key, title, r));
        });
    }

    /// Show Markdown in a read-only Help window (one per title).
    /// A read-only window of Markdown, rendered.
    fn show_help(&mut self, title: &str, md: &str) {
        self.show_rendered(title, md, None);
    }

    /// A read-only window of plain text.
    fn show_plain(&mut self, title: &str, md: &str) {
        let name = format!("HELP: {title}");
        let i = match self.windows.iter().position(|w| w.special == Some("help") && w.win.title == name) {
            Some(i) => i,
            None => {
                let d = self.desktop();
                let mut win = Window::new(self.next_id, &name, Rect::new(d.x + 2, d.y + 1, (d.w - 4).max(20), (d.h - 2).max(6)));
                win.min_h = 4;
                // (Filling the editors' area, as every editor window does.)
                win.toggle_zoom(d);
                self.next_id += 1;
                let mut ed = EditorView::new(Document::new());
                ed.line_numbers = false;
                self.windows.push(EdWin {
                    win,
                    ed,
                    vim: None,
                    term: None,
                    term_text: String::new(),
                    lang: None,
                    lang_for: Some(None),
                    lang_fixed: None,
                    hl_sent: None,
                    lsp_key: None,
                    lsp_sent: None,
                    was_dirty: false,
                    special: Some("help"),
                    dock: None,
                    mirror: None,
                });
                self.renumber();
                self.windows.len() - 1
            }
        };
        // (In front: the window asked for.)
        let w = self.windows.remove(i);
        self.windows.push(w);
        self.renumber();
        let w = self.windows.last_mut().unwrap();
        w.ed.doc = Document::from_str(md);
        w.ed.help_look = true;
        w.ed.highlights.clear();
        w.ed.line_bg.clear();
        w.ed.words.clear();
        w.ed.cursor = 0;
        w.ed.scroll_y = 0;
        w.hl_sent = None;
        let id = w.win.id;
        self.preview.previews.remove(&id);
    }

    fn guides_index(&mut self) {
        use turbine_services::guides;
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        let mut keys = Vec::new();
        for g in guides::GUIDES {
            if seen.insert(g.key()) {
                items.push(format!("{}{}", if guides::is_kept(g.key()) { "√ " } else { "  " }, g.title));
                keys.push(g.key().to_string());
            }
        }
        let d = Dialog::new(&format!("guides:{}", keys.join("\u{1f}")), "Language Guides (√ = kept offline)")
            .body(ui::list("guides", items, 0).activates().lines(18))
            .buttons(vec![ui::button("ok", "~O~pen", true), ui::button("cancel", "Cancel", false)]);
        self.dialog = Some(d);
    }

    fn update_guides(&mut self) {
        let done: Vec<_> = self.guide_rx.try_iter().collect();
        for (key, title, r) in done {
            self.guides_fetching = self.guides_fetching.saturating_sub(1);
            // (A Topic Search's page closed before its search was done: it
            // stays closed, rather than coming back over what's in front.)
            if key == "topic" && !self.windows.iter().any(|w| w.special == Some("help") && w.win.title == format!("HELP: {title}")) {
                continue;
            }
            match r {
                Ok(md) => self.show_help(&title, &md),
                Err(e) => self.show_help(&title, &format!("# {title}\n\nThis guide couldn't be fetched:\n\n    {e}\n")),
            }
        }
    }

    /// Connect to the AI models (hearth's hub when it's there).
    pub fn start_ai(&mut self) {
        if self.ai.is_none() {
            let mut ai = Ai::start(self.ai_servers.clone());
            ai.thinking = self.chat_thinking.clone();
            self.ai = Some(ai);
        }
    }

    #[allow(dead_code)] // tests
    pub fn set_ai(&mut self, ai: Ai) {
        self.ai = Some(ai);
    }

    fn chat_model(&self) -> Option<ai::Model> {
        let models = &self.ai.as_ref()?.models;
        if let Some(name) = &self.chat_model {
            if let Some(m) = models.iter().find(|m| &m.name == name) {
                return Some(m.clone());
            }
        }
        ai::pick_chat(models).cloned()
    }

    fn ask_dialog(&mut self) {
        if self.ai.is_none() {
            self.start_ai();
        }
        let has_sel = self.windows.last().is_some_and(|w| w.ed.selection().is_some());
        let title = if has_sel { "Ask AI about the selection" } else { "Ask AI" };
        let d = Dialog::new("ask", title)
            .body(ui::input("q", "~Q~uestion:", "").chars(60))
            .buttons(vec![ui::button("ok", "~A~sk", true), ui::button("cancel", "Cancel", false)]);
        self.dialog = Some(d);
    }

    /// The code the question is about: the selection, else lines around the cursor.
    fn chat_context(&self) -> String {
        let Some(w) = self.windows.iter().rev().find(|w| w.special.is_none() && w.term.is_none()) else { return String::new() };
        let name = w.ed.doc.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| w.ed.doc.title());
        let lang = w.lang.clone().unwrap_or_default();
        let code = match w.ed.selected_text() {
            Some(t) => t,
            None => {
                let (line, _) = w.ed.cursor_line_col();
                let from = line.saturating_sub(60);
                let to = (line + 60).min(w.ed.doc.len_lines());
                (from..to).map(|i| w.ed.doc.line(i)).collect::<Vec<_>>().join("\n")
            }
        };
        format!("File: {name}\n```{lang}\n{code}\n```")
    }

    fn ask(&mut self, q: &str) {
        self.ask_with(q, "");
    }

    /// Ask, with context the person attached (else the code around the
    /// cursor).
    fn ask_with(&mut self, q: &str, attached: &str) {
        // (What the editor shows, so "this file" means something; the AI
        // can look and read for more.)
        let ctx = if attached.trim().is_empty() { self.chat_context() } else { attached.to_string() };
        let for_model = if ctx.trim().is_empty() { q.to_string() } else { format!("{q}\n\n{ctx}") };
        self.chat_turn(q, &for_model);
    }

    /// Change the chat's log (`f` edits its end): it follows to the new end
    /// only when you aren't selecting and were at the end (its end in view,
    /// or the cursor there); else your cursor, selection and scroll stay.
    fn chat_log_edit(&mut self, f: impl FnOnce(&mut Document)) {
        let Some(w) = self.windows.iter_mut().find(|w| w.special == Some("chat")) else { return };
        let ed = &mut w.ed;
        let end = ed.doc.rope.len_chars();
        // (The cursor follows the end unless something's selected.)
        let follow = ed.anchor.is_none() && (ed.cursor >= end || ed.stick_to_end);
        f(&mut ed.doc);
        ed.doc.dirty = false;
        let len = ed.doc.rope.len_chars();
        if follow {
            ed.cursor = len;
        } else {
            ed.cursor = ed.cursor.min(len);
            ed.anchor = ed.anchor.map(|a| a.min(len));
        }
        ed.line_bg = chat_line_colours(&ed.doc);
        if !self.chat_show_thinking {
            self.chat_fold_thinking();
        }
        self.chat_present();
        // (The view: kept at the end as it's drawn while it sticks there -
        // EditorView::stick_to_end, which the person's scrolling sets.)
    }

    /// Take the chat's "thinking…" away (its answer is coming, or failed).
    fn clear_chat_wait(&mut self) {
        self.chat_wait_since = None;
        let Some(at) = self.chat_wait.take() else { return };
        let (thought, since) = std::mem::take(&mut self.chat_thought);
        self.chat_log_edit(|d| {
            let end = d.rope.len_chars();
            if at <= end {
                d.remove(at, end, end);
            }
        });
        // (It thought: "Thought for 4s", as Cursor's, its thinking under
        // it, dim, folded away while thinking's hidden.)
        if let (false, Some(t)) = (thought.trim().is_empty(), since) {
            let q: Vec<String> = thought.trim().lines().take(400).map(|l| if l.trim().is_empty() { ">".to_string() } else { format!("> {}", l.trim_end()) }).collect();
            self.append_chat(&format!("*Thought for {} s*\n{}\n\n", t.elapsed().as_secs().max(1), q.join("\n")));
        }
    }

    /// The chat's thinking and the AI's steps folded (hidden) or open, as
    /// the setting says: each run of them (its "Thought…" lines and their
    /// quotes, its "▶ look" and "→ ok" lines) folds under its first line,
    /// and what the AI says to you stays.
    fn chat_fold_thinking(&mut self) {
        let show = self.chat_show_thinking;
        let Some(w) = self.windows.iter_mut().find(|w| w.special == Some("chat")) else { return };
        let ed = &mut w.ed;
        let runs = if show { Vec::new() } else { thinking_runs(&ed.doc) };
        ed.set_folds(runs);
    }

    /// The model's thinking so far, live where the answer will go: its last
    /// few lines in a quote (a stream to watch, not to read back).
    fn show_chat_thinking(&mut self, text: &str) {
        let Some(at) = self.chat_wait else { return };
        let _ = at;
        let (thought, since) = &mut self.chat_thought;
        since.get_or_insert_with(Instant::now);
        thought.push_str(text);
        self.chat_wait_draw(true);
    }

    /// "thinking" in the chat while the model works, from now on (until
    /// its words or its next step come).
    fn chat_wait_start(&mut self) {
        if self.chat_wait.is_some() {
            return;
        }
        self.chat_wait = Some(self.windows.iter().find(|w| w.special == Some("chat")).map_or(0, |w| w.ed.doc.rope.len_chars()));
        self.chat_wait_since = Some((Instant::now(), String::new()));
        self.chat_wait_draw(true);
    }

    /// The "thinking" line, animated: a spinner, dots, the seconds so far,
    /// and the model's thinking (its last lines) under it. Drawn again when
    /// it changes (`force`: now).
    fn chat_wait_draw(&mut self, force: bool) {
        let Some(at) = self.chat_wait else { return };
        const SPIN: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        let since = self.chat_wait_since.get_or_insert_with(|| (Instant::now(), String::new())).0;
        let ms = since.elapsed().as_millis() as usize;
        let secs = ms / 1000;
        let dots = ".".repeat(ms / 400 % 4);
        let head = format!("{} thinking{dots:<3}{}", SPIN[ms / 100 % SPIN.len()], if secs > 0 { format!(" {secs} s") } else { String::new() });
        let lines: Vec<&str> = if self.chat_show_thinking { self.chat_thought.0.lines().filter(|l| !l.trim().is_empty()).collect() } else { Vec::new() };
        let tail = lines[lines.len().saturating_sub(8)..].iter().map(|l| format!("> {}", l.trim())).collect::<Vec<_>>().join("\n");
        let shown = if tail.is_empty() { format!("{head}\n") } else { format!("{head}\n\n{tail}\n") };
        if !force && self.chat_wait_since.as_ref().is_some_and(|(_, last)| *last == shown) {
            return;
        }
        if let Some((_, last)) = &mut self.chat_wait_since {
            *last = shown.clone();
        }
        self.chat_log_edit(|d| {
            let end = d.rope.len_chars();
            if at <= end {
                d.replace(at, end, &shown, end);
            }
        });
    }

    fn append_chat(&mut self, text: &str) {
        let i = match self.windows.iter().position(|w| w.special == Some("chat")) {
            Some(i) => i,
            None => {
                let d = self.desktop();
                let mut win = Window::new(self.next_id, "AI Chat", Rect::new(d.x + d.w / 2, d.y, d.w - d.w / 2, d.h));
                win.min_h = 4;
                self.next_id += 1;
                let mut ed = EditorView::new(Document::from_str("# AI Chat\n"));
                ed.line_numbers = false;
                // (Answers are prose: wrapped to the side bar.)
                ed.wrap = true;
                // (Its last line at the bottom at most: no empty rows under it.)
                ed.no_scroll_past_end = true;
                self.windows.push(EdWin {
                    win,
                    ed,
                    vim: None,
                    term: None,
                    term_text: String::new(),
                    lang: Some("markdown".into()),
                    lang_for: Some(None),
                    lang_fixed: None,
                    hl_sent: None,
                    lsp_key: None,
                    lsp_sent: None,
                    was_dirty: false,
                    special: Some("chat"),
                    dock: Some(Side::Right),
                    mirror: None,
                });
                // (Behind the active window: the log never takes focus.)
                let n = self.windows.len();
                if n >= 2 {
                    self.windows.swap(n - 1, n - 2);
                }
                self.renumber();
                self.windows.len().saturating_sub(2).min(n - 1)
            }
        };
        let _ = i;
        self.chat_log_edit(|d| {
            let end = d.rope.len_chars();
            d.insert(end, text, end);
        });
    }

    fn agent_dialog(&mut self) {
        self.start_ai();
        let d = Dialog::new("agent", "Agent: what should I do?")
            .body(ui::input("task", "~T~ask:", "").chars(60))
            .buttons(vec![ui::button("ok", "~S~tart", true), ui::button("cancel", "Cancel", false)]);
        self.dialog = Some(d);
    }

    /// The agent dialog's task (Ctrl+I), or a task from elsewhere: a turn
    /// of the chat.
    fn start_agent(&mut self, task: &str) {
        self.chat_turn(task, task);
    }

    /// One message to the AI (`shown` in the log; `for_model` with any
    /// context): it answers, and does what's asked with the IDE's tools,
    /// on screen. One conversation: it remembers earlier messages (a CLI's
    /// session, else the history sent again).
    pub(super) fn chat_turn(&mut self, shown: &str, for_model: &str) {
        self.chat_turn_as(shown, for_model, false);
    }

    /// The person's message of the turn going on (kept, to go on after a restart).
    pub(super) fn chat_running_user(&self) -> String {
        self.agent.as_ref().map(|a| a.user.clone()).or_else(|| self.cli_agent.as_ref().map(|r| r.user().to_string())).unwrap_or_default()
    }

    /// A turn Turbine's restart interrupted goes on: the same conversation
    /// (its CLI session), told to look and carry on.
    pub(super) fn chat_resume_turn(&mut self, user: String) {
        if self.chat_model().is_none() {
            self.pending_resume = Some(user);
            return;
        }
        let prompt = format!(
            "Turbine restarted while you were working on this (the person's message: {user:?}). Look at the screen and carry on where you left off; don't redo what's done."
        );
        self.chat_turn_as(&user, &prompt, true);
    }

    fn chat_turn_as(&mut self, shown: &str, for_model: &str, resumed: bool) {
        self.chat_turn_start(shown, for_model, if resumed { TurnStart::Resumed } else { TurnStart::New });
    }

    /// Messages sent while the AI worked go to it once it's done (together).
    fn chat_queue_tick(&mut self) {
        if self.chat_queue.is_empty() || self.agent.is_some() || self.cli_agent.is_some() || self.chat.sending.is_some() || self.driver.busy() || self.pending_question.is_some() {
            return;
        }
        let q = std::mem::take(&mut self.chat_queue).join("\n\n");
        self.chat_turn_start(&q, &q, TurnStart::Queued);
    }

    fn chat_turn_start(&mut self, shown: &str, for_model: &str, how: TurnStart) {
        let resumed = how == TurnStart::Resumed;
        let Some(model) = self.chat_model() else {
            if resumed {
                self.pending_resume = Some(shown.to_string());
            } else {
                self.pending_task = Some(for_model.to_string());
            }
            self.say("Waiting for the AI model list...");
            return;
        };
        if self.agent.is_some() || self.cli_agent.is_some() {
            if resumed {
                return;
            }
            // (Kept, and shown, until the AI is done: then it's sent. The
            // AI's heading again after it: what it goes on writing is its
            // own, not drawn in your bubble.)
            let label = if model.label.is_empty() { model.name.clone() } else { model.label.clone() };
            self.append_chat(&format!("\n## You\n\n{shown}\n\n*(Sent to the AI when it finishes what it's doing - Stop or Esc sends it now)*\n\n## {label}\n\n"));
            self.chat_queue.push(for_model.to_string());
            self.say("The AI gets this when it's done");
            return;
        }
        // (A pause left from a turn that ended paused: not this one's.)
        self.driver.paused = false;
        self.agent_hold = None;
        self.ai_view_left = false;
        // (The agent's own focus: where the person is, unless that's the chat.)
        self.agent_focus = if self.shell.focus == Focus::Chat { Focus::Editors } else { self.shell.focus };
        let label = if model.label.is_empty() { model.name.clone() } else { model.label.clone() };
        self.chat_named(shown);
        if resumed {
            self.append_chat(&format!("\n\n*(Turbine restarted while the AI worked: it goes on)*\n\n## {label}\n\n"));
        } else if how == TurnStart::Queued {
            self.append_chat(&format!("\n## {label}\n\n"));
        } else {
            self.append_chat(&format!("\n## You\n\n{shown}\n\n## {label}\n\n"));
        }
        // (A model starting, or thinking first, takes a while: say so.)
        self.chat_wait_start();
        if self.start_cli_agent(&model, shown, for_model) {
            return;
        }
        let mut messages = vec![json!({"role": "system", "content": AGENT_PROMPT})];
        messages.extend(self.chat_history.iter().filter(|m| m.role != "system").map(|m| json!({"role": m.role, "content": m.content})));
        messages.push(json!({"role": "user", "content": for_model}));
        let id = self.ai.as_mut().unwrap().chat_with_tools(&model, messages.clone(), crate::tools::openai_tools());
        self.driver.agent_name = format!("AI ({})", model.name);
        self.agent = Some(AgentRun {
            model,
            messages,
            waiting: Some(id),
            calls: Default::default(),
            current: None,
            approving: None,
            terminal_ok: false,
            turns: 0,
            user: shown.to_string(),
            answer: String::new(),
        });
    }

    fn stop_agent(&mut self, why: &str) {
        if self.stop_cli_agent(why) {
            return;
        }
        if self.agent.take().is_some() {
            self.driver.agent_name = "Agent".into();
            self.append_chat(&format!("\n*(Agent stopped: {why})*\n"));
        }
    }

    /// The model answered a turn: run its tool calls, or it's done.
    fn agent_message(&mut self, id: u64, message: Value) {
        let Some(a) = &mut self.agent else { return };
        if a.waiting != Some(id) {
            return;
        }
        a.waiting = None;
        a.turns += 1;
        self.clear_chat_wait();
        // (Its thinking this step, dim, before what it says and does.)
        let thought = message["reasoning_content"].as_str().or(message["reasoning"].as_str()).unwrap_or("").trim().to_string();
        if !thought.is_empty() {
            let q: Vec<String> = thought.lines().map(|l| if l.trim().is_empty() { ">".to_string() } else { format!("> {}", l.trim()) }).collect();
            self.append_chat(&format!("*Thought*\n{}\n\n", q.join("\n")));
        }
        let Some(a) = &mut self.agent else { return };
        a.messages.push(message.clone());
        let text = message["content"].as_str().unwrap_or("").trim().to_string();
        let calls: Vec<(String, String, Value)> = message["tool_calls"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, c)| {
                let f = &c["function"];
                let args = match &f["arguments"] {
                    Value::String(s) => serde_json::from_str(s).unwrap_or(json!({})),
                    v => v.clone(),
                };
                (c["id"].as_str().map(str::to_string).unwrap_or_else(|| format!("call{i}")), f["name"].as_str().unwrap_or("").to_string(), args)
            })
            .collect();
        let done = calls.is_empty();
        let too_long = a.turns > 40;
        a.calls.extend(calls);
        if !text.is_empty() {
            a.answer.push_str(&text);
            a.answer.push_str("\n\n");
            self.append_chat(&format!("{text}\n\n"));
        }
        if done {
            let a = self.agent.take().unwrap();
            // (Steps it left queued go: the keys are the person's again.)
            self.driver.cancel();
            self.driver.agent_name = "Agent".into();
            self.chat_history.push(ChatMessage { role: "user".into(), content: a.user });
            self.chat_history.push(ChatMessage { role: "assistant".into(), content: a.answer.trim().to_string() });
        } else if too_long {
            self.stop_agent("too many steps");
        }
    }

    /// Run the next tool call, collect results, and ask the model again.
    fn agent_step(&mut self) {
        let Some(a) = &mut self.agent else { return };
        if a.approving.is_some() || a.waiting.is_some() {
            return;
        }
        if let Some((call_id, name, rx)) = &a.current {
            let Ok(reply) = rx.try_recv() else { return };
            let text = crate::tools::result_text(name, &reply);
            let short = if reply["ok"] == true { if name == "look" || name == "read" { "seen".to_string() } else { "ok".to_string() } } else { text.clone() };
            a.messages.push(json!({"role": "tool", "tool_call_id": call_id, "content": text}));
            a.current = None;
            self.append_chat(&format!("   → {short}\n"));
            return;
        }
        if let Some((call_id, name, args)) = a.calls.pop_front() {
            // A command typed into a terminal waits for the person's yes.
            let in_terminal = self.windows.last().is_some_and(|w| w.term.is_some());
            let runs = match name.as_str() {
                "type" => args["text"].as_str().is_some_and(|t| t.contains('\n')),
                "key" => args["key"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("enter")),
                _ => false,
            };
            if in_terminal && runs && !a.terminal_ok {
                let what = args["text"].as_str().unwrap_or("Enter").trim().to_string();
                a.approving = Some((call_id, name, args));
                let d = Dialog::new("agent_approve", "Agent wants to run a command")
                    .body(ui::col(vec![ui::label("In the terminal:"), ui::label(&cli_run::wrap(&what, 70))]))
                    .buttons(vec![
                        ui::button("allow", "~A~llow", true),
                        ui::button("always", "Allow A~l~ways", false),
                        ui::button("deny", "~D~eny", false),
                    ]);
                self.dialog = Some(d);
                return;
            }
            self.agent_run_call(call_id, name, args);
            return;
        }
        // Every call answered: the model's next turn.
        let (model, msgs) = (a.model.clone(), a.messages.clone());
        let id = self.ai.as_mut().map(|ai| ai.chat_with_tools(&model, msgs, crate::tools::openai_tools()));
        if let (Some(a), Some(id)) = (&mut self.agent, id) {
            a.waiting = Some(id);
        }
        // (Its next step coming: "thinking" again meanwhile.)
        self.chat_wait_start();
    }

    fn agent_run_call(&mut self, call_id: String, name: String, args: Value) {
        self.append_chat(&cli_run::shown_call(&name, &args));
        let (tx, rx) = std::sync::mpsc::channel();
        match crate::tools::to_command(&name, &args) {
            Ok(cmd) => self.request(cmd, tx),
            Err(e) => {
                let _ = tx.send(json!({"ok": false, "error": e}));
            }
        }
        if let Some(a) = &mut self.agent {
            a.current = Some((call_id, name, rx));
        }
    }

    fn models_dialog(&mut self) {
        self.start_ai();
        // (Asked again: what's loaded changes; a hub that wasn't there may be.)
        if let Some(a) = &mut self.ai {
            a.refresh();
        }
        let Some(a) = &self.ai else { return };
        if a.models.is_empty() {
            self.say("No AI models found yet (looking...)");
            return;
        }
        let cur = self.chat_model().map(|m| m.name);
        let items: Vec<String> = a
            .models
            .iter()
            .map(|m| {
                let tags = [m.loaded.then_some("loaded"), m.fim.then_some("tab completion"), (!m.chat).then_some("no chat")]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{}  [{}{}]", m.name, m.provider, if tags.is_empty() { String::new() } else { format!("; {tags}") })
            })
            .collect();
        let sel = a.models.iter().position(|m| Some(&m.name) == cur.as_ref()).unwrap_or(0);
        let d = Dialog::new("models", &format!("AI Models ({})", a.source))
            .body(ui::col(vec![ui::label("Chat model:"), ui::list("models", items, sel).activates()]))
            .buttons(vec![ui::button("ok", "O~K~", true), ui::button("cancel", "Cancel", false)]);
        self.dialog = Some(d);
    }

    /// Ghost-text completion after typing pauses, and AI answers.
    fn update_ai(&mut self, now: Instant) {
        let Some(a) = &mut self.ai else { return };
        let events = a.poll();
        for e in events {
            match e {
                AiEvent::Models(models) => {
                    if let Some(t) = self.pending_task.take() {
                        self.start_agent(&t);
                    }
                    if let Some(u) = self.pending_resume.take() {
                        self.chat_resume_turn(u);
                    }
                    if let Some(q) = self.pending_question.take() {
                        if models.iter().any(|m| m.chat) {
                            self.ask(&q);
                        } else {
                            self.say("No chat model: start Ollama or llama.cpp (hearth's AI hub lists them)");
                        }
                    }
                }
                AiEvent::HubGone(why) => self.say(format!("AI hub: {why}")),
                AiEvent::Thinking { id, text } => {
                    if self.chat_streaming.as_ref().is_some_and(|(i, _)| *i == id) {
                        self.show_chat_thinking(&text);
                    }
                }
                AiEvent::Chunk { id, text } if self.inline_chunk(id, &text) => {}
                AiEvent::Done { id } if self.inline_done(id) => {}
                AiEvent::Error { id, ref message } if self.inline_error(id, message) => {}
                AiEvent::Chunk { id, text } => {
                    if self.chat_streaming.as_ref().is_some_and(|(i, _)| *i == id) {
                        self.clear_chat_wait();
                        self.chat_streaming.as_mut().unwrap().1.push_str(&text);
                        self.append_chat(&text);
                    }
                }
                AiEvent::Done { id } => {
                    if let Some((i, answer)) = self.chat_streaming.take() {
                        if i == id {
                            self.clear_chat_wait();
                            self.chat_history.push(ChatMessage { role: "assistant".into(), content: answer });
                            self.append_chat("\n");
                        } else {
                            self.chat_streaming = Some((i, answer));
                        }
                    }
                }
                AiEvent::Message { id, message } => self.agent_message(id, message),
                AiEvent::Error { id, message } => {
                    if self.agent.as_ref().is_some_and(|a| a.waiting == Some(id)) {
                        self.agent = None;
                        self.driver.agent_name = "Agent".into();
                        self.append_chat(&format!("\n*(Agent stopped: the model didn't answer: {message})*\n"));
                        continue;
                    }
                    if self.chat_streaming.as_ref().is_some_and(|(i, _)| *i == id) {
                        self.chat_streaming = None;
                        self.clear_chat_wait();
                        self.append_chat(&format!("\n*(The model didn't answer: {message})*\n"));
                    } else if self.fim_pending.as_ref().is_some_and(|p| p.0 == id) {
                        self.fim_pending = None;
                    }
                }
                AiEvent::Completion { id, text } => {
                    let Some((rid, win, version, cursor)) = self.fim_pending.take() else { continue };
                    if rid != id {
                        self.fim_pending = Some((rid, win, version, cursor));
                        continue;
                    }
                    if let Some(w) = self.windows.last_mut() {
                        if w.win.id == win && w.ed.doc.version == version && w.ed.cursor == cursor {
                            // (Up to a blank line, three lines at most.)
                            let ghost: String = text.trim_end().split("\n\n").next().unwrap_or("").lines().take(3).collect::<Vec<_>>().join("\n");
                            let doc = w.ed.doc.rope.slice(..w.ed.doc.rope.len_chars().min(20_000)).to_string();
                            if !ghost.trim().is_empty() && ai::fits_text(&ghost, &doc) {
                                w.ed.ghost = Some(ghost);
                            }
                        }
                    }
                }
            }
        }
        self.agent_step();
        // Ask for a completion once typing has paused.
        let Some((at, win, version)) = self.last_edit else { return };
        if now.duration_since(at) < Duration::from_millis(350) || self.fim_pending.is_some() {
            return;
        }
        self.last_edit = None;
        let Some(w) = self.windows.last() else { return };
        if w.win.id != win || w.ed.doc.version != version || w.ed.selection().is_some() {
            return;
        }
        let Some(a) = &mut self.ai else { return };
        let Some(model) = ai::pick_fim(&a.models).cloned() else { return };
        let rope = &w.ed.doc.rope;
        let cur = w.ed.cursor;
        let before = rope.slice(cur.saturating_sub(3000)..cur).to_string();
        let after = rope.slice(cur..(cur + 1500).min(rope.len_chars())).to_string();
        // (With little to go on a base model rambles, often in Chinese: ask
        // only once there's some code before the cursor.)
        if before.split_whitespace().map(str::len).sum::<usize>() < 24 {
            return;
        }
        let id = a.complete(&model, before, after);
        self.fim_pending = Some((id, win, version, cur));
    }

    /// Output and Debug along the bottom, code windows above them.
    fn debug_layout(&mut self) {
        // The debugger's output and state in the panel, the Run and Debug
        // view in the side bar.
        let o = self.special_window("output");
        let id = self.windows[o].win.id;
        self.special_window("debug");
        self.layout_dock();
        self.shell.dock.show(crate::dock::Tab::Pane(id));
        self.shell.dock.show(crate::dock::Tab::Debug);
    }

    /// A breakpoint on or off at a line (1-based).
    fn toggle_breakpoint(&mut self, path: PathBuf, line: u32) {
        let set = self.breakpoints.entry(path.clone()).or_default();
        if !set.remove(&line) {
            set.insert(line);
        }
        let lines = set.clone();
        if lines.is_empty() {
            self.breakpoints.remove(&path);
        }
        if let Some(d) = &mut self.debug {
            d.client.set_breakpoints(&path, lines);
        }
    }

    fn clear_exec_line(&mut self) {
        for w in &mut self.windows {
            w.ed.exec_line = None;
        }
    }

    /// Breakpoint marks into editors, and the debugger's events.
    fn update_debug(&mut self) {
        // (A dot in an editor's margin clicked: its breakpoint on or off.)
        for i in 0..self.windows.len() {
            let Some(line) = self.windows[i].ed.breakpoint_click.take() else { continue };
            match self.windows[i].ed.doc.path.clone() {
                Some(p) => self.toggle_breakpoint(Self::canon(&p), line as u32 + 1),
                None => self.say("Save the file first to set breakpoints in it"),
            }
        }
        for w in &mut self.windows {
            if w.term.is_some() || w.special.is_some() {
                continue;
            }
            let path = w.ed.doc.path.as_ref().map(|p| Self::canon(p));
            let want = path.as_ref().and_then(|p| self.breakpoints.get(p));
            w.ed.breakpoints = want.map(|s| s.iter().map(|l| *l as usize - 1).collect()).unwrap_or_default();
            let opts = path.as_ref().and_then(|p| self.dbx.bp_opts.get(p));
            w.ed.bp_kinds = opts
                .map(|m| m.iter().filter_map(|(l, o)| {
                    let k = if !o.log_message.is_empty() { 2 } else if !o.condition.is_empty() || !o.hit_condition.is_empty() { 1 } else { return None };
                    Some((*l as usize - 1, k))
                }).collect())
                .unwrap_or_default();
        }
        let Some(d) = &mut self.debug else { return };
        let events = d.client.poll();
        for e in events {
            match e {
                DapEvent::Stopped { reason, frames, .. } => {
                    self.debug_stopped_reset();
                    let top = frames.first().cloned();
                    if let Some(d) = &mut self.debug {
                        d.frames = frames;
                        if let Some((p, l)) = d.temp.take() {
                            if let Some(set) = self.breakpoints.get_mut(&p) {
                                set.remove(&l);
                                let lines = set.clone();
                                d.client.set_breakpoints(&p, lines);
                            }
                        }
                    }
                    self.clear_exec_line();
                    if let Some(f) = top {
                        if let Some(p) = &f.path {
                            let target = Self::canon(p);
                            match self.windows.iter().position(|w| w.ed.doc.path.as_ref().is_some_and(|q| Self::canon(q) == target)) {
                                Some(i) => {
                                    let w = self.windows.remove(i);
                                    self.windows.push(w);
                                    self.renumber();
                                }
                                None => self.open_path(p),
                            }
                            if let Some(w) = self.windows.last_mut() {
                                let line = (f.line as usize).saturating_sub(1).min(w.ed.doc.len_lines().saturating_sub(1));
                                w.ed.exec_line = Some(line);
                                w.ed.cursor = w.ed.doc.rope.line_to_char(line);
                                w.ed.anchor = None;
                            }
                        }
                        self.say(format!("Stopped ({reason}) in {} at line {}", f.name, f.line));
                    }
                    self.eval_watches();
                    self.show_debug_info();
                }
                DapEvent::Evaluated { id, result } => self.debug_evaluated(id, result),
                DapEvent::Children { id, vars } => self.debug_children(id, vars),
                DapEvent::Variables { scopes } => {
                    if let Some(d) = &mut self.debug {
                        d.scopes = scopes;
                    }
                    self.show_debug_info();
                }
                // (Running: where it stopped is gone, from the editor and
                // the Run and Debug view - not left showing as if stopped.)
                DapEvent::Continued => {
                    self.clear_exec_line();
                    if let Some(d) = &mut self.debug {
                        d.frames.clear();
                        d.scopes.clear();
                    }
                    self.update_debug_view();
                }
                DapEvent::Output { category, text } => {
                    if category != "telemetry" {
                        self.append_output(&text);
                    }
                }
                DapEvent::Breakpoint { line, verified: false, .. } => self.say(format!("Breakpoint at line {line} can't be set there")),
                DapEvent::Breakpoint { .. } | DapEvent::Log(_) => {}
                DapEvent::Failed(m) => self.say(format!("Debugger: {m}")),
                DapEvent::Terminated | DapEvent::Exited(_) => {
                    self.debug = None;
                    self.clear_exec_line();
                    self.say("Program finished");
                    break;
                }
            }
        }
    }

    #[allow(dead_code)] // used by tests; settings will choose servers later
    pub fn set_lsp_spawner(&mut self, f: LspSpawner) {
        self.lsp_spawn = f;
    }

    /// Start servers for open files, keep them in sync, and act on what
    /// they send.
    fn update_lsp(&mut self) {
        let mut started = Vec::new();
        // Servers started in the background.
        while let Ok((key, r)) = self.lsp_started.1.try_recv() {
            self.lsp_starting.remove(&key);
            let lang = key.0.clone();
            match r {
                None => {
                    self.lsp_missing.insert(lang);
                }
                Some(Err(e)) => {
                    // (Tried again a few times, as one that stops: it may
                    // have failed for a moment.)
                    self.lsp_stopped(key, format!("didn't start: {e}"));
                }
                Some(Ok(c)) => {
                    let from_nix = if c.name() == "nix" { " from nixpkgs (the first time downloads it)" } else { "" };
                    let again = if self.lsp_health.exits.contains_key(&key) { "Started again" } else { "Started" };
                    started.push(format!("{again} {}{from_nix} for {}", c.name(), key.1.display()));
                    self.lsp.insert(key, c);
                }
            }
        }
        for i in 0..self.windows.len() {
            let w = &self.windows[i];
            if w.term.is_some() {
                continue;
            }
            let (Some(path), Some(lang)) = (w.ed.doc.path.clone(), w.lang.clone()) else { continue };
            let key: LspKey = (lang.clone(), lsp::project_root(&path));
            if !self.lsp.contains_key(&key) && !self.lsp_missing.contains(&lang) {
                // (One that stopped a moment ago starts again in a while.)
                if self.lsp_health.blocked(&key, Instant::now()) {
                    continue;
                }
                // (The project's direnv environment first: still loading,
                // the server waits for it.)
                // (Asked at most twice a second while it loads: it stats.)
                if self.env_checked.get(&key.1).is_some_and(|t| t.elapsed() < Duration::from_millis(500)) {
                    continue;
                }
                self.env_checked.insert(key.1.clone(), Instant::now());
                if matches!(turbine_services::env::project_env(&key.1), turbine_services::env::Env::Loading) {
                    if self.env_note.insert(key.1.clone()) {
                        started.push(format!("Loading {}'s environment (direnv)…", key.1.display()));
                    }
                    continue;
                }
                if let Some(e) = turbine_services::env::project_env_error(&key.1) {
                    if self.env_note.insert(key.1.join(".blocked")) {
                        started.push(e);
                    }
                }
                // (Started off the UI thread; taken when it's up.)
                if self.lsp_starting.insert(key.clone()) {
                    let (spawn, tx, k) = (self.lsp_spawn.clone(), self.lsp_started.0.clone(), key.clone());
                    std::thread::spawn(move || {
                        let r = spawn(&k.0, &k.1);
                        let _ = tx.send((k, r));
                    });
                }
                continue;
            }
            let w = &mut self.windows[i];
            let Some(c) = self.lsp.get_mut(&key) else { continue };
            let v = w.ed.doc.version;
            if !c.is_open(&path) {
                c.did_open(&path, v as i64, &w.ed.doc.rope.to_string());
                c.opened_as(&path, w.ed.doc.uid);
            } else if w.lsp_sent != Some(v) {
                sync_doc(c, &path, &w.ed.doc);
            }
            if w.was_dirty && !w.ed.doc.dirty {
                c.did_save(&path);
            }
            w.was_dirty = w.ed.doc.dirty;
            w.lsp_sent = Some(v);
            w.lsp_key = Some(key);
        }
        for m in started {
            self.say(m);
        }
        self.lsp_watch_binaries();
        let mut events = Vec::new();
        for (key, c) in self.lsp.iter_mut() {
            for e in c.poll() {
                events.push((key.clone(), e));
            }
        }
        for (key, e) in events {
            self.lsp_event(key, e);
        }
    }

    fn lsp_event(&mut self, key: LspKey, e: LspEvent) {
        if self.lsp_more_event(&key, &e) {
            return;
        }
        match e {
            LspEvent::Ready => {}
            LspEvent::Log(l) => self.lsp_log(&key, l),
            LspEvent::Diagnostics { path, items } => {
                let want = Workbench::canon(&path);
                self.lspx.diags.insert(want.clone(), items.iter().map(|d| d.raw.clone()).collect());
                for w in &mut self.windows {
                    let Some(p) = &w.ed.doc.path else { continue };
                    if Workbench::canon(&p) != want {
                        continue;
                    }
                    let doc = &w.ed.doc;
                    w.ed.diagnostics = items
                        .iter()
                        .map(|d| {
                            let line = d.start.line as usize;
                            let text = doc.line(line);
                            let start = lsp::byte_of_utf16(&text, d.start.character);
                            let end = if d.end.line as usize > line { text.len() } else { lsp::byte_of_utf16(&text, d.end.character) };
                            let msg = if d.source.is_empty() { d.message.clone() } else { format!("{}: {}", d.source, d.message) };
                            DiagMark { line, start, end, severity: d.severity, message: msg }
                        })
                        .collect();
                }
            }
            LspEvent::Completion { id, items } => {
                let Some(comp) = &mut self.completion else { return };
                if comp.waiting.as_ref() != Some(&(key, id)) {
                    return;
                }
                comp.waiting = None;
                comp.items = items;
                // (Snippets too: Turbine's and yours, after the server's.)
                if let Some(lang) = self.windows.iter().find(|w| w.win.id == comp.win_id).and_then(|w| w.lang.clone()) {
                    for sn in self.snippet_cache.get(&lang).cloned().unwrap_or_default() {
                        if !comp.items.iter().any(|i| i.label == sn.label && i.snippet) {
                            comp.items.push(sn);
                        }
                    }
                }
                // (Replacing from where the server says, when that's before
                // the word: a shell option's dashes, a path's folders.)
                if let (Some(start), Some(w)) = (comp.items.first().and_then(|i| i.start), self.windows.iter().find(|w| w.win.id == comp.win_id)) {
                    if start.line as usize == comp.line {
                        let line = w.ed.doc.line(comp.line);
                        let at = w.ed.doc.line_byte_to_char(comp.line, lsp::byte_of_utf16(&line, start.character));
                        if at < comp.anchor && at <= w.ed.cursor {
                            comp.anchor = at;
                            comp.wide = true;
                        }
                    }
                }
                if comp.items.is_empty() {
                    self.completion = None;
                    self.say("No completions here");
                    return;
                }
                self.refilter_completion();
            }
            LspEvent::Hover { id, text } => {
                if self.hover_answer(&key, id, &text) {
                    return;
                }
                if self.lsp_requests.remove(&(key, id)).is_none() {
                    return;
                }
                if text.trim().is_empty() {
                    self.say("Nothing to show here");
                    return;
                }
                let lines: Vec<String> = text.lines().filter(|l| !l.starts_with("```")).map(str::to_string).collect();
                let d = Dialog::new("hover", "Topic")
                    .body(ui::list("text", lines, 0).lines(20))
                    .buttons(vec![ui::button("ok", "O~K~", true)]);
                self.dialog = Some(d);
            }
            LspEvent::Definition { id, mut locations } => {
                let Some((what, _)) = self.lsp_requests.remove(&(key, id)) else { return };
                if locations.is_empty() && matches!(what, LspReq::Definition | LspReq::Peek("definition")) {
                    locations = self.fallback_definitions(matches!(what, LspReq::Peek(_)));
                }
                self.apply_definition_locations(what, locations);
            }
            LspEvent::References { id, locations } => {
                let Some((what, _)) = self.lsp_requests.remove(&(key, id)) else { return };
                if locations.is_empty() {
                    self.say("No references found");
                    return;
                }
                if matches!(what, LspReq::Peek(_)) {
                    let word = self.word_at_cursor();
                    self.peek_places(format!("References: {word}"), locations);
                    return;
                }
                let word = self.word_at_cursor();
                let places = locations.into_iter().map(|l| (l.path, l.start.line as usize)).collect();
                self.shell.search.show_places(&format!("References: {word}"), places);
                self.run_command("view.search");
                self.shell.search.in_field = false;
            }
            LspEvent::Rename { id, edits } => {
                if self.lsp_requests.remove(&(key, id)).is_none() {
                    return;
                }
                self.apply_rename(edits);
            }
            LspEvent::Failed { id, message } => {
                let ours = self.lsp_requests.remove(&(key.clone(), id)).is_some()
                    || self.completion.as_ref().is_some_and(|c| c.waiting.as_ref() == Some(&(key.clone(), id)));
                if ours {
                    if self.completion.as_ref().is_some_and(|c| c.waiting.is_some()) {
                        self.completion = None;
                    }
                    self.say(format!("Language server: {message}"));
                }
            }
            LspEvent::Exited(why) => self.lsp_stopped(key, why),
            _ => {}
        }
    }

    /// The active editor's server and the cursor's position for it.
    fn lsp_here(&mut self) -> Option<(LspKey, PathBuf, Pos)> {
        let w = self.windows.last_mut()?;
        let key = w.lsp_key.clone()?;
        let path = w.ed.doc.path.clone()?;
        // (The server has to have what was just typed before it's asked.)
        let v = w.ed.doc.version;
        if w.lsp_sent != Some(v) {
            if let Some(c) = self.lsp.get_mut(&key).filter(|c| c.is_open(&path)) {
                sync_doc(c, &path, &w.ed.doc);
                w.lsp_sent = Some(v);
            }
        }
        let w = self.windows.last()?;
        let (line, byte) = w.ed.doc.char_to_line_byte(w.ed.cursor);
        let text = w.ed.doc.line(line);
        Some((key, path, Pos { line: line as u32, character: lsp::utf16_col(&text, byte) }))
    }

    fn lsp_request(&mut self, what: LspReq) {
        if matches!(what, LspReq::Hover) {
            if let Some(w) = self.windows.last().filter(|w| w.term.is_none() && w.dock.is_none() && w.special.is_none()) {
                if turbine_services::asm::is_asm(w.lang.as_deref(), w.ed.doc.path.as_deref()) {
                    let (line, byte) = w.ed.doc.char_to_line_byte(w.ed.cursor);
                    let source = w.ed.doc.rope.to_string();
                    let path = w.ed.doc.path.clone();
                    let r = w.win.inner();
                    if let Some(h) = turbine_services::asm::hover(&source, line, byte, path.as_deref()) {
                        let title = docwin::hover_title(&h.markdown);
                        let box_r = Rect::new(r.x + 2, r.y + 2, (r.w - 4).clamp(40, 72), (r.h - 4).clamp(10, 22));
                        self.open_doc_window(&title, &h.markdown, box_r);
                        return;
                    }
                }
            }
        }
        let Some((key, path, pos)) = self.lsp_here() else {
            if matches!(what, LspReq::Definition | LspReq::Peek("definition")) {
                let locs = self.fallback_definitions(matches!(what, LspReq::Peek(_)));
                if !locs.is_empty() {
                    self.apply_definition_locations(what, locs);
                    return;
                }
            }
            self.no_server();
            return;
        };
        let Some(c) = self.lsp.get_mut(&key) else { return };
        let id = match what {
            LspReq::Hover => c.hover(&path, pos),
            LspReq::Definition => c.definition(&path, pos),
            LspReq::Places(m) => c.locations(m, &path, pos),
            LspReq::References => c.references(&path, pos),
            LspReq::Peek("references") => c.references(&path, pos),
            LspReq::Peek(m) => c.locations(m, &path, pos),
            // (Rename goes through lsp_rename, with the new name.)
            LspReq::Rename => return,
        };
        let win = self.windows.last().map(|w| w.win.id).unwrap_or(0);
        self.lsp_requests.insert((key, id), (what, win));
    }

    /// Rename the symbol at the cursor everywhere (the language server's edits).
    fn lsp_rename(&mut self, new_name: &str) {
        let Some((key, path, pos)) = self.lsp_here() else {
            self.no_server();
            return;
        };
        let Some(c) = self.lsp.get_mut(&key) else { return };
        let id = c.rename(&path, pos, new_name);
        let win = self.windows.last().map(|w| w.win.id).unwrap_or(0);
        self.lsp_requests.insert((key, id), (LspReq::Rename, win));
    }

    /// Help > Topic Search (Ctrl+F1, Borland's): the word at the cursor (or
    /// the selection; else it asks) looked up in the language's guide and
    /// Turbine's manual, every section it's in on one page; the language
    /// server's hover too, when there's one.
    pub(super) fn topic_search(&mut self, topic: Option<String>) {
        let sel = self.windows.last().and_then(|w| w.ed.selected_text()).filter(|t| !t.contains('\n') && t.len() < 80);
        let topic = topic.or(sel).unwrap_or_else(|| self.word_at_cursor()).trim().to_string();
        if topic.is_empty() {
            let d = Dialog::new("topic", "Topic Search")
                .body(ui::input("q", "~T~opic:", "").chars(40))
                .buttons(vec![ui::button("ok", "~S~earch", true), ui::button("cancel", "Cancel", false)]);
            self.dialog = Some(d);
            return;
        }
        let lang = self.windows.iter().rev().find(|w| w.special.is_none() && w.term.is_none()).and_then(|w| w.lang.clone());
        let in_editor = self.windows.last().is_some_and(|w| w.special.is_none() && w.term.is_none());
        if in_editor && self.lsp_here().is_some() {
            self.lsp_request(LspReq::Hover);
        }
        let title = format!("Topic: {topic}");
        self.show_help(&title, &format!("# {title}\n\nSearching the guides…\n"));
        let tx = self.guide_tx.clone();
        self.guides_fetching += 1;
        std::thread::spawn(move || {
            let mut sources: Vec<(String, String)> = Vec::new();
            if let Some(g) = lang.as_deref().and_then(turbine_services::guides::find) {
                if let Ok(md) = turbine_services::guides::guide_markdown(g.key(), false) {
                    sources.push((g.title.to_string(), md));
                }
            }
            sources.push(("Turbine".into(), MANUAL.to_string()));
            let _ = tx.send(("topic".into(), title.clone(), Ok(topic_page(&title, &topic, &sources))));
        });
    }

    /// The word at the cursor (for Rename's field).
    fn word_at_cursor(&self) -> String {
        let Some(w) = self.windows.last() else { return String::new() };
        let rope = &w.ed.doc.rope;
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let (mut a, mut b) = (w.ed.cursor, w.ed.cursor);
        while a > 0 && is_word(rope.char(a - 1)) {
            a -= 1;
        }
        while b < rope.len_chars() && is_word(rope.char(b)) {
            b += 1;
        }
        rope.slice(a..b).to_string()
    }

    fn apply_definition_locations(&mut self, what: LspReq, locations: Vec<lsp::Location>) {
        // (Peek's: in its box. Several — a trait's implementations —
        // in the box too, to pick from, as VS Code does.)
        if let LspReq::Peek(m) = what {
            let word = self.word_at_cursor();
            self.peek_places(format!("{}: {word}", peek_noun(m)), locations);
            return;
        }
        if locations.len() > 1 {
            let word = self.word_at_cursor();
            self.peek_places(format!("Definitions: {word}"), locations);
            return;
        }
        let Some(loc) = locations.into_iter().next() else {
            self.say("Nothing found");
            return;
        };
        self.nav_push();
        let same = self.windows.last().and_then(|w| w.ed.doc.path.clone()).map(|p| Workbench::canon(&p))
            == Some(Workbench::canon(&loc.path));
        if !same {
            if let Some(i) = self.windows.iter().position(|w| {
                w.ed.doc.path.as_ref().is_some_and(|p| Workbench::canon(p) == Workbench::canon(&loc.path))
            }) {
                let w = self.windows.remove(i);
                self.windows.push(w);
                self.renumber();
            } else {
                self.open_path(&loc.path);
            }
        }
        if let Some(w) = self.windows.last_mut() {
            let line = loc.start.line as usize;
            let text = w.ed.doc.line(line);
            let b = lsp::byte_of_utf16(&text, loc.start.character);
            w.ed.cursor = w.ed.doc.line_byte_to_char(line, b);
            w.ed.anchor = None;
        }
    }

    /// Workspace-wide definition fallback when the language server returns
    /// nothing (or isn't running): scans the file's project root for explicit
    /// definitions of the word at the cursor.
    fn fallback_definitions(&self, all_tiers: bool) -> Vec<lsp::Location> {
        let Some(w) = self.windows.last().filter(|w| w.term.is_none() && w.dock.is_none() && w.special.is_none()) else {
            return Vec::new();
        };
        let word = self.word_at_cursor();
        if word.is_empty() {
            return Vec::new();
        }
        let cur_path = w.ed.doc.path.clone();
        let cur_canon = cur_path.as_deref().map(Self::canon);
        let (cur_line, cur_byte) = w.ed.doc.char_to_line_byte(w.ed.cursor);
        // If the cursor is on a relative file path (e.g. `include_str!("../lib/eval-driver.tsh")`
        // or `load lib/modules.tsh`), jump directly to that file.
        if let Some(line_str) = w.ed.doc.rope.get_line(cur_line).map(|l| l.to_string()) {
            let is_path_ch = |b: u8| {
                b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-')
            };
            let bytes = line_str.as_bytes();
            let pos = cur_byte.min(bytes.len());
            let mut s = pos;
            while s > 0 && is_path_ch(bytes[s - 1]) {
                s -= 1;
            }
            let mut e = pos;
            while e < bytes.len() && is_path_ch(bytes[e]) {
                e += 1;
            }
            let tok = &line_str[s..e];
            if tok.contains('/') || tok.contains('.') {
                let root = cur_path
                    .as_deref()
                    .map(lsp::project_root)
                    .unwrap_or_else(|| self.shell.explorer.root.clone());
                let mut candidates = Vec::new();
                if let Some(parent) = cur_path.as_deref().and_then(Path::parent) {
                    candidates.push(parent.join(tok));
                }
                candidates.push(root.join(tok));
                for cand in candidates {
                    if cand.is_file() {
                        if let Ok(canon) = std::fs::canonicalize(&cand) {
                            return vec![lsp::Location {
                                path: canon,
                                start: Pos { line: 0, character: 0 },
                            }];
                        }
                    }
                }
            }
        }
        let is_stub = |p: &Path| {
            let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            n.ends_with(".pyi") || n.ends_with(".d.ts")
        };
        let mut hits: Vec<(u8, lsp::Location)> = Vec::new();
        // Check the active buffer in memory first.
        if let Some(p) = &cur_path {
            let text = w.ed.doc.rope.to_string();
            let stub_pen = u8::from(is_stub(p));
            for (li, line) in text.lines().enumerate() {
                if li == cur_line {
                    continue;
                }
                if let Some((tier, col)) = def_match_col(line, &word) {
                    let start = Pos { line: li as u32, character: lsp::utf16_col(line, col) };
                    hits.push((tier + stub_pen, lsp::Location { path: p.clone(), start }));
                }
            }
        }
        if turbine_host::fs::local() {
            let root = cur_path.as_deref().map(lsp::project_root).unwrap_or_else(|| self.shell.explorer.root.clone());
            let mut stack = vec![root];
            let mut scanned = 0usize;
            while let Some(dir) = stack.pop() {
                if scanned >= 5000 {
                    break;
                }
                let Ok(entries) = std::fs::read_dir(&dir) else { continue };
                for entry in entries.flatten() {
                    let p = entry.path();
                    let Ok(ft) = entry.file_type() else { continue };
                    if ft.is_symlink() {
                        continue;
                    }
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if ft.is_dir() {
                        if !name.starts_with('.') && !matches!(name.as_ref(), "target" | "node_modules" | "result" | "__pycache__" | "venv" | "dist" | "build" | "vendor") {
                            stack.push(p);
                        }
                        continue;
                    }
                    if !ft.is_file() {
                        continue;
                    }
                    if cur_canon.as_ref().is_some_and(|c| *c == Self::canon(&p)) {
                        continue;
                    }
                    if entry.metadata().is_ok_and(|m| m.len() > 2 << 20) {
                        continue;
                    }
                    scanned += 1;
                    let Ok(bytes) = std::fs::read(&p) else { continue };
                    if bytes.iter().take(4096).any(|&b| b == 0) {
                        continue;
                    }
                    let Ok(text) = std::str::from_utf8(&bytes) else { continue };
                    if !text.contains(&word) {
                        continue;
                    }
                    let stub_pen = u8::from(is_stub(&p));
                    for (li, line) in text.lines().enumerate() {
                        if let Some((tier, col)) = def_match_col(line, &word) {
                            let start = Pos { line: li as u32, character: lsp::utf16_col(line, col) };
                            hits.push((tier + stub_pen, lsp::Location { path: p.clone(), start }));
                        }
                    }
                }
            }
        }
        hits.sort_by(|(ta, a), (tb, b)| ta.cmp(tb).then_with(|| a.path.cmp(&b.path)).then_with(|| a.start.line.cmp(&b.start.line)));
        if !all_tiers {
            if let Some(best) = hits.first().map(|(t, _)| *t) {
                hits.retain(|(t, _)| *t == best);
            }
        }
        hits.into_iter().map(|(_, l)| l).collect()
    }

    /// Apply a rename's edits: open files get them, others open (in the
    /// background) with them, all left unsaved to look over.
    fn apply_rename(&mut self, edits: Vec<(PathBuf, Vec<(Pos, Pos, String)>)>) {
        let front = self.windows.last().map(|w| w.win.id);
        let mut files = 0;
        let mut n = 0;
        for (path, mut list) in edits {
            let want = Self::canon(&path);
            let i = match self.windows.iter().position(|w| w.dock.is_none() && w.ed.doc.path.as_ref().is_some_and(|q| Self::canon(q) == want)) {
                Some(i) => i,
                None => {
                    self.open_path(&path);
                    self.windows.len() - 1
                }
            };
            let ed = &mut self.windows[i].ed;
            // Last first, so earlier places stay put.
            list.sort_by(|a, b| (b.0.line, b.0.character).cmp(&(a.0.line, a.0.character)));
            let to_char = |ed: &EditorView, p: Pos| {
                let line = (p.line as usize).min(ed.doc.len_lines().saturating_sub(1));
                let text = ed.doc.line(line);
                ed.doc.line_byte_to_char(line, lsp::byte_of_utf16(&text, p.character))
            };
            ed.doc.break_undo_group();
            for (s, e, t) in list {
                let (a, b) = (to_char(ed, s), to_char(ed, e));
                ed.doc.replace(a, b, &t, ed.cursor);
                n += 1;
            }
            ed.doc.break_undo_group();
            ed.cursor = ed.cursor.min(ed.doc.rope.len_chars());
            files += 1;
        }
        if let Some(id) = front {
            if let Some(i) = self.windows.iter().position(|w| w.win.id == id) {
                let w = self.windows.remove(i);
                self.windows.push(w);
            }
        }
        self.renumber();
        self.say(if n == 0 { "Nothing to rename here".to_string() } else { format!("Renamed {n} places in {files} files (save to keep them)") });
    }

    fn start_completion(&mut self) {
        let snippets = self.windows.last().and_then(|w| w.lang.clone()).and_then(|l| self.snippet_cache.get(&l).cloned()).unwrap_or_default();
        let here = self.lsp_here();
        // (No language server: the snippets alone, when there are some.)
        if here.is_none() && snippets.is_empty() {
            self.no_server();
            return;
        }
        let w = self.windows.last().unwrap();
        let rope = &w.ed.doc.rope;
        let mut anchor = w.ed.cursor;
        while anchor > 0 {
            let c = rope.char(anchor - 1);
            if c.is_alphanumeric() || c == '_' {
                anchor -= 1;
            } else {
                break;
            }
        }
        let (line, _) = w.ed.doc.char_to_line_byte(w.ed.cursor);
        let win_id = w.win.id;
        let waiting = match here {
            Some((key, path, pos)) => match self.lsp.get_mut(&key) {
                Some(c) => {
                    let id = c.completion(&path, pos);
                    Some((key, id))
                }
                None => None,
            },
            None => None,
        };
        let pending = waiting.is_some();
        self.completion = Some(Completion {
            win_id,
            anchor,
            line,
            waiting,
            items: if pending { Vec::new() } else { snippets },
            shown: Vec::new(),
            popup: ListPopup::new(Vec::new()),
            wide: false,
        });
        if !pending {
            self.refilter_completion();
        }
    }

    /// Match the list to what's typed since it opened; close it when the
    /// cursor leaves the word.
    fn refilter_completion(&mut self) {
        let Some(comp) = &mut self.completion else { return };
        let Some(w) = self.windows.last() else {
            self.completion = None;
            return;
        };
        let (line, _) = w.ed.doc.char_to_line_byte(w.ed.cursor);
        if w.win.id != comp.win_id || line != comp.line || w.ed.cursor < comp.anchor {
            self.completion = None;
            return;
        }
        let typed: String = w.ed.doc.rope.slice(comp.anchor..w.ed.cursor).to_string();
        if typed.chars().any(|c| if comp.wide { c.is_whitespace() } else { !(c.is_alphanumeric() || c == '_') }) {
            self.completion = None;
            return;
        }
        if comp.waiting.is_some() {
            return;
        }
        let t = typed.to_lowercase();
        let key = |it: &CompletionItem| if comp.wide { it.filter.as_deref().unwrap_or(&it.insert).to_lowercase() } else { it.label.to_lowercase() };
        let mut shown: Vec<usize> = (0..comp.items.len()).filter(|&i| key(&comp.items[i]).starts_with(&t)).collect();
        if shown.is_empty() {
            shown = (0..comp.items.len()).filter(|&i| key(&comp.items[i]).contains(&t)).collect();
        }
        if shown.is_empty() {
            self.completion = None;
            return;
        }
        let sel_label = comp.shown.get(comp.popup.sel).map(|&i| comp.items[i].label.clone());
        comp.popup.items = shown.iter().map(|&i| (comp.items[i].label.clone(), comp.items[i].detail.clone())).collect();
        comp.popup.sel = sel_label.and_then(|l| shown.iter().position(|&i| comp.items[i].label == l)).unwrap_or(0);
        comp.shown = shown;
    }

    fn accept_completion(&mut self, i: usize) {
        let Some(comp) = self.completion.take() else { return };
        let Some(&idx) = comp.shown.get(i) else { return };
        let insert = comp.items[idx].insert.clone();
        // (A snippet: its stops, Tab from one to the next.)
        if comp.items[idx].snippet {
            let Some(cur) = self.windows.last().map(|w| w.ed.cursor) else { return };
            self.insert_snippet_text(comp.anchor, cur, &insert);
            return;
        }
        let Some(w) = self.windows.last_mut() else { return };
        let cur = w.ed.cursor;
        w.ed.doc.break_undo_group();
        w.ed.doc.replace(comp.anchor, cur, &insert, cur);
        w.ed.doc.break_undo_group();
        w.ed.cursor = comp.anchor + insert.chars().count();
        w.ed.anchor = None;
    }

    fn apply_lang(w: &mut EdWin, lang: Option<String>, auto_close: bool, learn: &mut Vec<String>) {
        w.ed.line_comment = lang.as_deref().and_then(turbine_syntax::line_comment).map(str::to_string);
        w.ed.block_comment = lang.as_deref().and_then(turbine_syntax::block_comment).map(|(a, b)| (a.to_string(), b.to_string()));
        w.ed.pairs = turbine_syntax::auto_pairs(lang.as_deref().unwrap_or("text")).to_vec();
        w.ed.auto_close = auto_close;
        w.ed.colon_indents = matches!(lang.as_deref(), Some("python" | "yaml" | "nim" | "bensh" | "tessh"));
        // (A Makefile's recipes start with a tab: its indent is one.)
        w.ed.hard_tabs = lang.as_deref() == Some("make");
        // (Smart indent as the language's indent query has it:
        // asked on Enter, briefly; none for a grammar not here.)
        w.ed.indent_queries = lang.is_some();
        w.ed.outdent_words = Vec::new();
        if let Some(l) = &lang {
            learn.push(l.clone());
        }
        w.lang = lang;
    }

    fn apply_analysis(w: &mut EdWin, version: u64, lines: Option<Vec<turbine_syntax::LineSpans>>, structure: Option<turbine_syntax::Structure>) {
        w.ed.highlights = lines.unwrap_or_default();
        if let Some(st) = structure {
            // (A language with no language server here and no
            // checker at all: the parse's own syntax errors.)
            // (A Makefile with .RECIPEPREFIX: its recipes don't start
            // with tabs, which the grammar doesn't know - no errors from it.)
            let recipe_prefix = w.lang.as_deref() == Some("make") && w.ed.doc.rope.to_string().contains(".RECIPEPREFIX");
            let is_asm = w.lang.as_deref().is_some_and(|l| matches!(l, "nasm" | "gas" | "asm"));
            let parse_checks = !recipe_prefix && w.lsp_key.is_none() && w.special.is_none() && (is_asm || w.lang.as_deref().is_some_and(|l| turbine_services::build::check_tools(l).is_empty()));
            if parse_checks && version == w.ed.doc.version {
                w.ed.diagnostics = st
                    .errors
                    .iter()
                    .map(|(line, a, b, msg)| DiagMark { line: *line, start: *a, end: *b, severity: 1, message: format!("{msg} (parse)") })
                    .collect();
            }
            w.ed.structure = turbine_ui::editor::Structure { folds: st.folds, nodes: st.nodes, defs: st.defs };
            w.ed.structure_version = version;
        }
    }

    /// Detect languages, send changed documents to the highlighter, and
    /// take its answers.
    fn update_highlights(&mut self) {
        let mut learn: Vec<String> = Vec::new();
        let auto_close = self.prefs.auto_close;
        for w in &mut self.windows {
            if w.term.is_some() {
                continue;
            }
            let path = w.ed.doc.path.clone();
            // Untitled documents are checked again as they're typed (a #! line).
            // (Help windows say their language themselves.)
            let fixed = matches!(w.special, Some("help" | "chat" | "preview"));
            let stale = !fixed && (w.lang_for.as_ref() != Some(&path) || (path.is_none() && w.hl_sent != Some(w.ed.doc.version)));
            if stale {
                // (Untitled: a guess from what's typed, as Tessera's input does.)
                let lang = turbine_syntax::detect(path.as_deref(), &w.ed.doc.line(0)).or_else(|| {
                    path.is_none().then(|| {
                        let end = w.ed.doc.rope.len_chars().min(4096);
                        turbine_syntax::guess(&w.ed.doc.rope.slice(..end).to_string()).map(str::to_string)
                    })?
                });
                let lang = w.lang_fixed.clone().or(lang);
                if lang != w.lang {
                    Self::apply_lang(w, lang, auto_close, &mut learn);
                    w.ed.highlights.clear();
                    w.hl_sent = None;
                }
                w.lang_for = Some(path);
            }
            // (Text no grammar covers is coloured too: "text" has none.)
            if w.hl_sent != Some(w.ed.doc.version) && !fixed && (w.lang.is_some() || w.lang_for.is_some() || w.special.is_some()) {
                // Freshly opened file with a known local grammar: highlight
                // synchronously within a tight budget so the first frame is
                // already coloured (no uncoloured flash). Edits and large or
                // uncached files stay async on the worker thread.
                if w.ed.highlights.is_empty() && w.ed.doc.rope.len_bytes() <= 256 * 1024 {
                    if let Some(lang) = w.lang.as_deref() {
                        let text = w.ed.doc.rope.to_string();
                        let fast = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            turbine_syntax::analyze_local(lang, &text, Duration::from_millis(40))
                        }))
                        .ok()
                        .flatten();
                        if let Some((lines, st)) = fast {
                            let v = w.ed.doc.version;
                            Self::apply_analysis(w, v, Some(lines), Some(st));
                            w.hl_sent = Some(v);
                            continue;
                        }
                    }
                }
                if w.lang.is_none() && w.lang_fixed.is_none() && w.special.is_none() {
                    self.highlighter.request_detect(w.win.id as u64, w.ed.doc.version, w.ed.doc.path.clone(), w.ed.doc.rope.to_string());
                } else {
                    let lang = w.lang.as_deref().unwrap_or("text");
                    self.highlighter.request(w.win.id as u64, w.ed.doc.version, lang, w.ed.doc.rope.to_string());
                }
                w.hl_sent = Some(w.ed.doc.version);
                self.hl_pending += 1;
            }
        }
        for r in self.highlighter.results() {
            self.hl_pending = self.hl_pending.saturating_sub(1);
            if let Some(w) = self.windows.iter_mut().find(|w| w.win.id as u64 == r.id) {
                if let Some(det) = r.detected_lang {
                    if w.lang.is_none() && w.lang_fixed.is_none() && r.version == w.ed.doc.version {
                        Self::apply_lang(w, Some(det), auto_close, &mut learn);
                    }
                }
                Self::apply_analysis(w, r.version, r.lines, r.structure);
            }
        }
        for l in learn {
            self.learn_language(&l);
        }
        self.poll_asks();
    }

    /// Put text on Turbine's clipboard and the system's.
    fn copy(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        self.clipboard_out = Some(text.clone());
        self.clipboard = text;
    }

    /// A terminal window running the user's shell (or `argv`).
    fn new_terminal(&mut self, argv: Vec<String>) {
        self.new_terminal_with(argv, Vec::new(), None, false);
    }

    /// A terminal running `argv` (empty: the login shell), with these
    /// variables, in `cwd` (else the project's folder); `shell`: argv is a
    /// shell, to get Turbine's integration.
    fn new_terminal_with(&mut self, argv: Vec<String>, extra_env: Vec<(String, String)>, cwd: Option<PathBuf>, shell: bool) {
        // (A shell, the login one or a profile's: its `exit` closes it, as
        // Kill Terminal does. Programs run in a terminal stay, to be read.)
        let closes = argv.is_empty() || shell;
        let d = self.desktop();
        // The lower part of the desktop, like VS Code's panel.
        let h = (d.h * 2 / 5).max(8).min(d.h);
        let rect = Rect::new(d.x, d.bottom() - h, d.w, h);
        let mut win = Window::new(self.next_id, "Terminal", rect);
        win.min_h = 4;
        self.next_id += 1;
        let env = self.socket_path.iter().map(|p| ("TURBINE_SOCKET".to_string(), p.display().to_string())).collect();
        // (In the project's folder and its direnv environment, when ready.)
        let root = self.shell.explorer.root.clone();
        let mut env: Vec<(String, String)> = env;
        if let turbine_services::env::Env::Ready(e) = turbine_services::env::project_env(&root) {
            env.extend(e);
        }
        env.extend(extra_env);
        let root = cwd.unwrap_or(root);
        // (On another host: ssh with a terminal, there, in the project's
        // folder; its login shell sets its own environment.)
        let host = turbine_host::current();
        let view = if host.is_local() {
            TerminalView::new(Spawn { argv, env, cwd: Some(root), shell })
        } else {
            TerminalView::new(Spawn { argv: host.terminal_argv(&root, &argv), env: Vec::new(), cwd: None, shell: false })
        };
        if let Some(e) = view.error() {
            self.say(format!("Terminal: {e}"));
        }
        let id = win.id;
        self.windows.push(EdWin { win, ed: EditorView::new(Document::new()), vim: None, term: Some(view), term_text: String::new(), lang: None, lang_for: None, lang_fixed: None, hl_sent: None, lsp_key: None, lsp_sent: None, was_dirty: false, special: None, dock: Some(Side::Bottom), mirror: None });
        if closes {
            self.term_profiles.close_on_exit.insert(id, Instant::now());
        }
        self.renumber();
    }

    fn open_path(&mut self, p: &Path) {
        // (A relative path, as typed in a shell: from the folder Turbine
        // started in. Its project, its server's folder and the session
        // all need the whole path.)
        let whole;
        let p = if p.is_relative() && turbine_host::current().is_local() {
            whole = std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf());
            whole.as_path()
        } else {
            p
        };
        // (On another host: never on the UI thread; still connecting, once it is.)
        if self.remote.connecting() {
            return self.remote.queue(p);
        }
        // (A .code-workspace file: its folders, not its text.)
        if workspace::is_workspace_file(p) {
            return self.open_workspace(p);
        }
        if !turbine_host::fs::local() {
            return self.open_remote(p);
        }
        // (A dev container's own files outside the project are there.)
        if !turbine_host::current().is_local() && !p.exists() && turbine_host::fs::exists(p) {
            return self.open_remote(p);
        }
        if !p.exists() {
            let mut d = Document::new();
            d.path = Some(p.to_path_buf());
            self.new_window(d);
            self.say(format!("New file {}", p.display()));
            return;
        }
        // Pictures, PDFs, media, archives: the desktop's app for them.
        match crate::filekind::classify(p) {
            crate::filekind::Kind::Text => {}
            crate::filekind::Kind::Binary => {
                let d = Dialog::new(&format!("binary:{}", p.display()), "Not a Text File")
                    .body(ui::label(&format!("{} isn't text.", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())))
                    .buttons(vec![ui::button("app", "Open in Its ~A~pp", true), ui::button("hex", "~H~ex View", false), ui::button("text", "As ~T~ext", false), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
                return;
            }
            // (Pictures show in a viewer where they can be drawn.)
            crate::filekind::Kind::Image if self.images_inline => {
                self.open_image(p);
                return;
            }
            _ => {
                match crate::filekind::open_outside(p) {
                    Ok(()) => self.say(format!("Opened {} in its app", p.display())),
                    Err(e) => self.say(format!("Can't open {}: {e}", p.display())),
                }
                return;
            }
        }
        self.open_text(p);
    }

    /// Open a file as text, whatever it is. A big one is read off the UI
    /// thread: its window says it's loading (read-only) until it's in.
    fn open_text(&mut self, p: &Path) {
        let size = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        if size >= BIG_FILE {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let ph = Document::from_str(&format!("Loading {} ({} MB)…\n", p.display(), size / (1 << 20)));
            self.new_window(ph);
            let w = self.windows.last_mut().unwrap();
            w.special = Some("loading");
            w.win.title = format!("{name} (loading)");
            let id = w.win.id;
            let (path, tx) = (p.to_path_buf(), self.loaded.0.clone());
            std::thread::spawn(move || {
                let r = Document::open(&path).map_err(|e| e.to_string());
                let _ = tx.send((id, path, r));
            });
            self.loading.insert(id, None);
            return;
        }
        match Document::open(p) {
            Ok(d) => {
                let note = if d.lossy { " (some bytes could not be decoded)" } else { "" };
                let msg = format!("Opened {} as {}{note}", p.display(), d.encoding.name());
                self.note_recent(p);
                // Replace an untouched empty window.
                if self.windows.len() == 1 && self.windows[0].ed.doc.path.is_none() && !self.windows[0].ed.doc.dirty {
                    self.windows.clear();
                }
                self.new_window(d);
                self.say(msg);
            }
            Err(e) => self.say(format!("Can't open {}: {e}", p.display())),
        }
    }

    /// Open a file on another host: a window that says it's loading, then
    /// what the file turns out to be (read in the background).
    fn open_remote(&mut self, p: &Path) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // (Instead of an untouched empty window.)
        if self.windows.len() == 1 && self.windows[0].ed.doc.path.is_none() && !self.windows[0].ed.doc.dirty && self.windows[0].special.is_none() && self.windows[0].term.is_none() {
            self.windows.clear();
        }
        self.new_window(Document::from_str(&format!("Loading {}…\n", p.display())));
        let w = self.windows.last_mut().unwrap();
        w.special = Some("loading");
        w.win.title = format!("{name} (loading)");
        let id = w.win.id;
        self.loading.insert(id, None);
        let (path, tx, inline) = (p.to_path_buf(), self.remote_opened.0.clone(), self.images_inline);
        std::thread::spawn(move || {
            use crate::filekind::Kind;
            let r = match turbine_host::fs::metadata(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => RemoteOpen::New,
                Err(e) => RemoteOpen::Failed(e.to_string()),
                Ok(m) if m.is_dir => RemoteOpen::Failed("it's a folder".into()),
                Ok(_) => match crate::filekind::classify(&path) {
                    Kind::Text => match Document::open(&path) {
                        Ok(d) => RemoteOpen::Text(d),
                        Err(e) => RemoteOpen::Failed(e.to_string()),
                    },
                    Kind::Binary => RemoteOpen::Hex(crate::filekind::hex_dump(&path)),
                    // (Pictures and the rest: a copy here, shown or opened in its app.)
                    kind => match fetch_copy(&path) {
                        Ok(local) if kind == Kind::Image && inline => RemoteOpen::Image(local),
                        Ok(local) => RemoteOpen::Outside(crate::filekind::open_outside(&local).map_err(|e| e.to_string())),
                        Err(e) => RemoteOpen::Failed(e),
                    },
                },
            };
            let _ = tx.send((id, path, r));
        });
    }

    /// Each tick: big files read in the background, put in their windows
    /// (at the line asked for meanwhile).
    fn loading_tick(&mut self) {
        while let Ok((id, path, r)) = self.remote_opened.1.try_recv() {
            let Some(i) = self.windows.iter().position(|w| w.win.id == id) else { continue };
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let text = match r {
                RemoteOpen::Text(d) => {
                    let _ = self.loaded.0.send((id, path, Ok(d)));
                    continue;
                }
                RemoteOpen::New => {
                    let mut d = Document::new();
                    d.path = Some(path.clone());
                    let _ = self.loaded.0.send((id, path.clone(), Ok(d)));
                    self.say(format!("New file {}", path.display()));
                    continue;
                }
                RemoteOpen::Hex(h) => {
                    let w = &mut self.windows[i];
                    w.ed.doc = Document::from_str(&h);
                    w.special = None;
                    w.win.title = format!("{name} (hex)");
                    self.loading.remove(&id);
                    continue;
                }
                RemoteOpen::Image(local) => {
                    self.windows.remove(i);
                    self.renumber();
                    self.loading.remove(&id);
                    self.open_image(&local);
                    continue;
                }
                RemoteOpen::Outside(Ok(())) => format!("Opened {name} in its app (a copy from {})", turbine_host::current().name().unwrap_or("the host")),
                RemoteOpen::Outside(Err(e)) | RemoteOpen::Failed(e) => format!("Can't open {}: {e}", path.display()),
            };
            self.windows.remove(i);
            self.renumber();
            self.loading.remove(&id);
            self.say(text);
        }
        while let Ok((id, path, r)) = self.loaded.1.try_recv() {
            let line = self.loading.remove(&id).flatten();
            let Some(i) = self.windows.iter().position(|w| w.win.id == id) else { continue };
            match r {
                Ok(d) => {
                    let note = if d.lossy { " (some bytes could not be decoded)" } else { "" };
                    let msg = format!("Opened {} as {}{note}", path.display(), d.encoding.name());
                    let mut ed = self.fresh_editor(d);
                    if let Some(l) = line {
                        let l = l.min(ed.doc.len_lines().saturating_sub(1));
                        ed.cursor = ed.doc.rope.line_to_char(l);
                    }
                    let vim = (self.keymap == Keymap::Vim).then(|| vim::attach(&mut ed));
                    let w = &mut self.windows[i];
                    w.ed = ed;
                    w.vim = vim;
                    w.special = None;
                    w.lang = None;
                    w.lang_for = None;
                    w.hl_sent = None;
                    w.win.title = path.display().to_string();
                    self.note_recent(&path);
                    self.say(msg);
                }
                Err(e) => {
                    self.windows.remove(i);
                    self.renumber();
                    self.say(format!("Can't open {}: {e}", path.display()));
                }
            }
        }
    }

    fn sync_menu_checks(&mut self) {
        let (ln, rtl) = self
            .windows
            .last()
            .map(|w| (w.ed.line_numbers, w.ed.base_rtl == Some(true)))
            .unwrap_or((true, false));
        let tab = self.tab_complete;
        let d = &self.shell.dock;
        let on = [
            ("view.line_numbers", ln),
            ("view.rtl", rtl),
            ("ai.tab", tab),
            ("view.sidebar", d.left.visible),
            ("view.panel", d.bottom.visible),
            ("view.secondary", d.right.visible),
            ("view.editor_tabs", d.editor_tabs),
            ("view.breadcrumbs", d.breadcrumbs),
            ("view.minimap", self.shell.minimap.unwrap_or(self.theme.style.icons)),
            ("view.sticky_scroll", self.shell.sticky_scroll),
            ("selection.column", self.windows.last().is_some_and(|w| w.ed.column_mode)),
            ("view.wrap", self.shell.word_wrap),
            ("view.whitespace", self.shell.show_whitespace),
            ("view.status_bar", self.shell.status_bar),
            ("view.full_screen", self.shell.full_screen),
            ("view.zen", self.shell.zen.is_some()),
        ];
        // (Where the window is: only the remote items that apply there.)
        let host = turbine_host::current();
        let usable = [
            ("remote.reopen_in_container", host.is_local()),
            ("remote.rebuild_container", matches!(host, turbine_host::Host::Container(_))),
            ("remote.reopen_locally", !host.is_local()),
        ];
        // (Submenus' items too: Appearance's toggles.)
        for m in &mut self.menubar.menus {
            m.for_each_item_mut(&mut |it| {
                if let Some((_, v)) = on.iter().find(|(c, _)| *c == it.command) {
                    it.checked = Some(*v);
                }
                if let Some((_, v)) = usable.iter().find(|(c, _)| *c == it.command) {
                    it.enabled = *v;
                }
            });
        }
    }

    // ----- commands ---------------------------------------------------------

    pub fn run_command(&mut self, cmd: &str) {
        // (Going to the terminal or panel: it gets the keys again.)
        if cmd.starts_with("terminal.") || cmd.starts_with("view.panel") || cmd.starts_with("view.terminal") {
            self.editor_area_keys = false;
        }
        if self.shell_command(cmd) {
            self.sync_menu_checks();
            return;
        }
        if self.term_profile_command(cmd) || self.ext_command(cmd) || self.notes_command(cmd) || self.merge_command(cmd) || self.notebook_command(cmd) || self.testing_command(cmd) || self.remote_command(cmd) || self.devcontainer_command(cmd) || self.workspace_command(cmd) {
            return;
        }
        let desk = self.desktop();
        match cmd {
            "file.new" => self.new_window(Document::new()),
            "options.keyboard_shortcuts" => self.open_keys_editor(),
            "terminal.copy" | "terminal.paste" | "terminal.select_all" | "terminal.clear" | "terminal.kill" | "terminal.find" | "terminal.prev_command" | "terminal.next_command" => {
                let clip = self.clipboard.clone();
                let Some(i) = self.windows.iter().rposition(|w| w.term.is_some()) else { return };
                let t = self.windows[i].term.as_mut().unwrap();
                match cmd {
                    "terminal.copy" => {
                        if let Some(s) = t.selected_text() {
                            self.copy(s);
                        }
                    }
                    "terminal.paste" => t.paste(&clip),
                    "terminal.select_all" => t.select_all(),
                    "terminal.find" => t.open_find(),
                    "terminal.prev_command" | "terminal.next_command" => {
                        let fwd = cmd == "terminal.next_command";
                        if !t.terminal().is_some_and(|t| !t.marks().is_empty() && { t.goto_mark(fwd); true }) {
                            self.say("No commands marked in this terminal: its shell doesn't say where they are (OSC 133)");
                        }
                    }
                    // (Ctrl+L: the shell clears its screen.)
                    "terminal.clear" => {
                        if let Some(t) = t.terminal() {
                            t.write(b"\x0c");
                        }
                    }
                    _ => {
                        self.windows.remove(i);
                        self.renumber();
                        self.layout_dock();
                    }
                }
            }
            // (The default profile, else the login shell; closes on `exit`.)
            "terminal.new" => self.new_shell_terminal(),
            "file.open" => self.open_dialog(std::env::current_dir().unwrap_or_default()),
            "options.settings" => self.open_settings(),
            "options.snippets" => self.edit_user_snippets(),
            "file.add_folder" => {
                let root = self.shell.explorer.root.clone();
                let start = root.parent().map(Path::to_path_buf).unwrap_or(root.clone());
                let (mut f, mut d) = FileDialog::folder(start, Some(root), &self.recent_dirs);
                f.add_to_workspace = true;
                d.title = "Add Folder to Workspace".into();
                self.file_dlg = Some(f);
                self.dialog = Some(d);
            }
            "file.open_folder" => {
                let root = self.shell.explorer.root.clone();
                let start = root.parent().map(Path::to_path_buf).unwrap_or(root.clone());
                let (f, d) = FileDialog::folder(start, Some(root), &self.recent_dirs);
                self.file_dlg = Some(f);
                self.dialog = Some(d);
            }
            "file.save" => self.save(false),
            "file.save_as" => self.save(true),
            "app.quit" => {
                // (Hot exit: unsaved text is kept in the session, as VS
                // Code keeps it, when there's a session to keep it in.)
                if self.windows.iter().any(|w| w.ed.doc.dirty) && !self.hot_exit() {
                    self.unsaved_dialog("quit");
                } else {
                    self.quit = true;
                }
            }
            "edit.undo" | "edit.redo" | "edit.cut" | "edit.copy" | "edit.paste" | "edit.select_all" => {
                let k = match cmd {
                    "edit.undo" => 'z',
                    "edit.redo" => 'y',
                    "edit.cut" => 'x',
                    "edit.copy" => 'c',
                    "edit.paste" => 'v',
                    _ => 'a',
                };
                if let Some(t) = self.windows.last_mut().and_then(|w| w.term.as_mut()) {
                    match k {
                        'c' | 'x' => {
                            if let Some(s) = t.selected_text() {
                                self.copy(s);
                            }
                        }
                        'v' => {
                            let c = self.clipboard.clone();
                            t.paste(&c);
                        }
                        'a' => t.select_all(),
                        _ => {}
                    }
                    return;
                }
                let before = self.clipboard.clone();
                let mut clip = std::mem::take(&mut self.clipboard);
                if let Some(w) = self.active() {
                    w.ed.handle_key(&KeyEvent::new(Key::Char(k), Mods::CTRL), &mut clip);
                }
                if clip != before {
                    self.copy(clip);
                } else {
                    self.clipboard = clip;
                }
            }
            "lsp.complete" => self.start_completion(),
            "ai.chat" => self.ask_dialog(),
            "ai.agent" => self.agent_dialog(),
            "ai.models" => self.models_dialog(),
            "chat.new" => self.chat_new(false),
            "chat.copy" | "chat.copy_all" | "chat.select_all" => {
                let all = cmd == "chat.copy_all";
                let Some(w) = self.windows.iter_mut().find(|w| w.special == Some("chat")) else { return };
                if cmd == "chat.select_all" {
                    w.ed.anchor = Some(0);
                    w.ed.cursor = w.ed.doc.rope.len_chars();
                } else {
                    // (Its Markdown, as the AI wrote it.)
                    let text = if all { w.ed.doc.rope.to_string() } else { w.ed.selected_text().unwrap_or_default() };
                    if !text.is_empty() {
                        self.copy(text);
                        self.say(if all { "The whole chat copied (as Markdown)" } else { "Copied" });
                    }
                }
            }
            "chat.thinking" => {
                self.chat_show_thinking = !self.chat_show_thinking;
                self.chat_fold_thinking();
                self.save_look();
                self.say(if self.chat_show_thinking { "Thinking shown" } else { "Thinking and steps hidden (what the AI says stays)" });
            }
            "chat.temp" => self.chat_new(true),
            "chat.delete" => self.chat_delete(),
            "chat.list" => {
                let at = self.chat_part_rect().map_or(Point::new(1, 1), |r| Point::new(r.x + 2, r.y + 1));
                self.chat_list_popup(at);
            }
            "ai.servers" => self.ai_servers_dialog(),
            "ai.tab" => {
                self.tab_complete = !self.tab_complete;
                if self.tab_complete {
                    self.start_ai();
                }
                self.say(if self.tab_complete { "AI tab completion on" } else { "AI tab completion off" });
            }
            "help.contents" => self.show_help("Turbine", MANUAL),
            "help.welcome" => self.open_welcome(),
            "help.report_issue" => {
                let url = "https://github.com/benwbooth/turbine/issues/new";
                let r = std::process::Command::new("xdg-open").arg(url).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
                self.say(match r {
                    Ok(_) => format!("Opening {url}"),
                    Err(e) => format!("Can't open {url}: {e}"),
                });
            }
            "help.back" => self.page_back(),
            "file.line_ending" => {
                // LF and CRLF, swapped (written so the next save).
                if let Some(w) = self.windows.last_mut().filter(|w| w.term.is_none()) {
                    use turbine_text::encoding::LineEnding;
                    w.ed.doc.line_ending = if w.ed.doc.line_ending == LineEnding::Lf { LineEnding::CrLf } else { LineEnding::Lf };
                    w.ed.doc.dirty = true;
                    let n = w.ed.doc.line_ending.name();
                    self.say(format!("Line ends: {n} (saved as such)"));
                }
            }
            "edit.language" => {
                let mut names: Vec<String> = turbine_syntax::BUILTIN.iter().map(|b| b.0.to_string()).collect();
                for n in turbine_syntax::grammars::known() {
                    if !names.contains(&n) {
                        names.push(n);
                    }
                }
                names.sort();
                names.insert(0, "Detect it".into());
                let cur = self.windows.last().and_then(|w| w.lang.clone()).unwrap_or_default();
                let sel = names.iter().position(|n| *n == cur).unwrap_or(0);
                let d = Dialog::new("language", "Change Language Mode")
                    .body(ui::list("lang", names, sel).activates().lines(16).chars(32))
                    .buttons(vec![ui::button("ok", "O~K~", true), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
            }
            "file.reopen_encoding" | "file.save_encoding" => {
                let save = cmd == "file.save_encoding";
                let Some(w) = self.windows.iter().rev().find(|w| w.term.is_none() && w.special.is_none()) else { return };
                if w.ed.doc.path.is_none() {
                    self.say("Save the file first");
                    return;
                }
                if !save && w.ed.doc.dirty {
                    self.say("Save or undo the changes first: reopening reads the file again");
                    return;
                }
                let cur = w.ed.doc.encoding;
                let mut items: Vec<String> = crate::file_dialog::encodings().into_iter().map(|(n, _, _)| n).collect();
                let mut sel = crate::file_dialog::encodings().iter().position(|(_, l, b)| TextEncoding::for_label(l) == Some(cur) && *b == w.ed.doc.bom).unwrap_or(0);
                if !save {
                    items.insert(0, "Detect it".into());
                    sel += 1;
                }
                let title = if save { "Save with Encoding" } else { "Reopen with Encoding" };
                let d = Dialog::new(if save { "encoding:save" } else { "encoding:reopen" }, title)
                    .body(ui::list("enc", items, sel).activates().lines(16).chars(40))
                    .buttons(vec![ui::button("ok", "O~K~", true), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
            }
            "help.index" => {
                // The manual's headings, to go to one.
                let items: Vec<String> = MANUAL
                    .lines()
                    .filter_map(|l| l.strip_prefix("## ").map(|h| h.to_string()).or_else(|| l.strip_prefix("### ").map(|h| format!("  {h}"))))
                    .collect();
                let d = Dialog::new("help_index", "Index")
                    .body(ui::list("topic", items, 0).activates().lines(18).chars(36))
                    .buttons(vec![ui::button("ok", "~G~o", true), ui::button("guides", "~L~anguage Guides", false), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
            }
            "help.language" => {
                let lang = self.windows.iter().rev().find(|w| w.special.is_none() && w.term.is_none()).and_then(|w| w.lang.clone());
                match lang.filter(|l| turbine_services::guides::find(l).is_some()) {
                    Some(l) => self.open_guide(&l),
                    None => self.guides_index(),
                }
            }
            "help.guides" => self.guides_index(),
            "help.download_all" => {
                let tx = self.guide_tx.clone();
                self.say("Downloading every language guide in the background...");
                self.guides_fetching += 1;
                std::thread::spawn(move || {
                    let (n, failed) = turbine_services::guides::download_all(|_, _, _| {});
                    let msg = format!("# Language guides\n\n{n} guides fetched and kept for offline reading.\n\n{}", if failed.is_empty() { String::new() } else { format!("Couldn't fetch:\n\n{}\n", failed.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n")) });
                    let _ = tx.send(("all".into(), "Download Report".into(), Ok(msg)));
                });
            }
            "run.frame_up" => self.frame_step(true),
            "run.frame_down" => self.frame_step(false),
            "run.run" | "run.debug" | "run.step_into" | "run.step_over" | "run.step_out" | "run.pause" | "run.reset"
            | "run.to_cursor" | "run.breakpoint" | "run.stack" | "run.restart" | "run.remove_breakpoints" | "run.disable_breakpoints" | "run.enable_breakpoints" => {
                self.debug_command(cmd)
            }
            "run.arguments" => self.arguments_dialog(),
            "lsp.hover" => self.lsp_request(LspReq::Hover),
            "help.topic" => self.topic_search(None),
            "go.definition" => self.lsp_request(LspReq::Definition),
            "go.peek_definition" => self.lsp_request(LspReq::Peek("definition")),
            "go.peek_declaration" => self.lsp_request(LspReq::Peek("declaration")),
            "go.peek_type_definition" => self.lsp_request(LspReq::Peek("typeDefinition")),
            "go.peek_implementation" => self.lsp_request(LspReq::Peek("implementation")),
            "go.peek_references" => self.lsp_request(LspReq::Peek("references")),
            "go.calls_in" => self.show_calls(true),
            "go.calls_out" => self.show_calls(false),
            "go.declaration" => self.lsp_request(LspReq::Places("declaration")),
            "go.type_definition" => self.lsp_request(LspReq::Places("typeDefinition")),
            "go.implementation" => self.lsp_request(LspReq::Places("implementation")),
            "build.make" | "build.all" | "build.compile" | "build.stop" | "terminal.task" | "terminal.build" | "run.without_debug" => self.build_command(cmd),
            "view.preview" => self.open_preview(),
            "view.whitespace" => {
                let on = !self.shell.show_whitespace;
                self.setting_set("show_whitespace", if on { "on" } else { "off" });
            }
            "view.wrap" => {
                let on = !self.windows.iter().rev().find(|w| w.term.is_none() && w.special.is_none()).is_some_and(|w| w.ed.wrap);
                self.setting_set("word_wrap", if on { "on" } else { "off" });
            }
            c if c.starts_with("git.") => self.git_command(c),
            c if self.extras_command(c) => {}
            c if self.tab_command(c) => {}
            c if self.go_command(c) => {}
            "view.zen" => self.toggle_zen(),
            "view.full_screen" => {
                self.shell.full_screen = !self.shell.full_screen;
                self.window_op = 5;
                self.sync_menu_checks();
            }
            "view.status_bar" => {
                self.shell.status_bar = !self.shell.status_bar;
                self.layout_dock();
                self.sync_menu_checks();
            }
            "run.install_debugger" | "run.debugger_guide" => {
                let Some(lang) = self.windows.last().and_then(|w| w.lang.clone()) else {
                    self.say("Open a file in the language to debug first");
                    return;
                };
                if cmd == "run.install_debugger" {
                    self.offer_debugger(&lang);
                } else {
                    let label = turbine_syntax::label(&lang);
                    self.show_help(&format!("Debugging {label}"), &turbine_services::debuggers::guide(&lang));
                }
            }
            "file.new_project" => self.new_project_page(),
            c if c.starts_with("project.new:") => {
                let key = c["project.new:".len()..].to_string();
                self.new_project_dialog(&key);
            }
            "search.replace_files" => {
                self.run_command("view.search");
                self.shell.search.in_field = true;
                self.shell.search.field = if self.shell.search.query.text.is_empty() { 0 } else { 1 };
            }
            "search.case" | "search.word" | "search.regex" | "search.replace_all" => self.search_button(cmd),
            "tools.file_manager" => self.open_file_manager(),
            "run.watch" => self.add_watch_dialog(),
            "run.watchpoint" => self.watchpoint_dialog(),
            "edit.comment" | "selection.expand" | "selection.shrink" | "selection.copy_up" | "selection.copy_down" | "selection.move_up" | "selection.move_down" | "go.bracket"
            | "go.next_def" | "go.prev_def" | "view.fold" | "view.unfold" | "view.fold_all" | "view.unfold_all" | "selection.cursor_above" | "selection.cursor_below"
            | "selection.add_next" | "selection.column" | "edit.block_comment" | "edit.trim" | "selection.all_matches" | "selection.line_ends" | "selection.duplicate"
            | "edit.delete_line" | "edit.insert_line_below" | "edit.insert_line_above" | "edit.indent" | "edit.outdent" => {
                let Some(w) = self.windows.last_mut().filter(|w| w.term.is_none()) else { return };
                let ed = &mut w.ed;
                let editable = w.special.is_none() || w.special == Some("immediate");
                let done = match cmd {
                    "edit.comment" if editable => ed.toggle_comment(),
                    "edit.block_comment" if editable => ed.toggle_block_comment(),
                    "edit.trim" if editable => ed.trim_trailing_whitespace() || true,
                    "selection.all_matches" => ed.select_all_occurrences(),
                    "selection.line_ends" => ed.cursors_at_line_ends(),
                    "selection.duplicate" if editable => ed.duplicate_selection(),
                    "selection.expand" => ed.expand_selection(),
                    "selection.shrink" => ed.shrink_selection(),
                    "edit.delete_line" if editable => ed.delete_lines(),
                    "edit.insert_line_below" if editable => ed.insert_line(true),
                    "edit.insert_line_above" if editable => ed.insert_line(false),
                    "edit.indent" if editable => {
                        ed.indent_lines(true);
                        true
                    }
                    "edit.outdent" if editable => {
                        ed.indent_lines(false);
                        true
                    }
                    "selection.copy_up" if editable => ed.move_lines(false, true),
                    "selection.copy_down" if editable => ed.move_lines(true, true),
                    "selection.move_up" if editable => ed.move_lines(false, false),
                    "selection.move_down" if editable => ed.move_lines(true, false),
                    "go.bracket" => ed.goto_bracket(),
                    "go.next_def" => ed.goto_definition_line(true),
                    "go.prev_def" => ed.goto_definition_line(false),
                    "selection.cursor_above" => {
                        ed.add_cursor_line(false);
                        true
                    }
                    "selection.cursor_below" => {
                        ed.add_cursor_line(true);
                        true
                    }
                    "selection.add_next" => {
                        ed.add_next_match();
                        true
                    }
                    "selection.column" => {
                        ed.column_mode = !ed.column_mode;
                        true
                    }
                    "view.fold" => ed.fold(true),
                    "view.unfold" => ed.fold(false),
                    "view.fold_all" => {
                        ed.fold_all(true);
                        true
                    }
                    "view.unfold_all" => {
                        ed.fold_all(false);
                        true
                    }
                    _ => false,
                };
                if !done && cmd == "edit.comment" {
                    self.say("This language has no line comments");
                }
            }
            "run.evaluate" => self.evaluate_dialog(),
            "run.bp_condition" => self.breakpoint_dialog(),
            "run.immediate" => self.open_immediate(),
            "run.configurations" => self.edit_launch_json(),
            "edit.format" => self.lsp_format(),
            "edit.reindent" => self.reindent_lines(),
            // (An agent's typing: where it started; then those lines reindented.)
            "edit.typing_from_here" => {
                self.typing_from = self.windows.last().filter(|w| w.term.is_none() && w.special.is_none()).map(|w| (w.win.id, w.ed.cursor_line_col().0));
            }
            "edit.reindent_typed" => {
                if let Some((id, from)) = self.typing_from.take() {
                    // (A Makefile's tabs are its syntax: as typed.)
                    if self.windows.last().is_some_and(|w| w.win.id == id && w.lang.is_some() && w.lang.as_deref() != Some("make")) {
                        let to = self.windows.last().unwrap().ed.cursor_line_col().0;
                        self.reindent_range(from, to, false);
                    }
                }
            }
            "edit.quick_fix" => self.lsp_quick_fix(),
            "edit.emmet" => {
                if !self.emmet_expand(true) {
                    self.say("No Emmet abbreviation before the cursor (HTML, JSX, CSS files)");
                }
            }
            "lsp.signature" => self.lsp_signature(),
            "lsp.restart" => self.lsp_restart(),
            "lsp.install" => {
                match self.windows.last().and_then(|w| w.lang.clone()) {
                    Some(l) => self.offer_install(&l),
                    None => self.say("This file has no language"),
                }
            }
            "go.workspace_symbol" => self.open_palette("#"),
            // (VS Code's: References in Peek's box; Find All References
            // in the Search view.)
            "go.references" => self.lsp_request(LspReq::Peek("references")),
            "go.find_all_references" => self.lsp_request(LspReq::References),
            "edit.rename" => {
                let word = self.word_at_cursor();
                if word.is_empty() {
                    self.say("Put the cursor on a name to rename it");
                } else {
                    let d = Dialog::new("rename_symbol", "Rename Symbol")
                        .body(ui::input("name", "New ~n~ame:", &word).chars(30))
                        .buttons(vec![ui::button("ok", "O~K~", true), ui::button("cancel", "Cancel", false)]);
                    self.dialog = Some(d);
                }
            }
            "go.next_problem" | "go.prev_problem" => {
                let fwd = cmd == "go.next_problem";
                let msg = self.windows.last_mut().and_then(|w| w.ed.goto_diagnostic(fwd));
                self.say(msg.unwrap_or_else(|| "No problems".into()));
            }
            "search.goto" => {
                let d = Dialog::new("goto", "Go to Line")
                    .body(ui::input("line", "~L~ine number:", "").chars(10))
                    .buttons(vec![ui::button("ok", "O~K~", true), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
            }
            "view.line_numbers" => {
                if let Some(w) = self.active() {
                    w.ed.line_numbers = !w.ed.line_numbers;
                }
            }
            "view.rtl" => {
                if let Some(w) = self.active() {
                    w.ed.base_rtl = if w.ed.base_rtl == Some(true) { None } else { Some(true) };
                }
            }
            // (One choice: the controls' look and their colours together.)
            "options.theme" | "options.colors" | "options.style" => {
                let names: Vec<String> = Theme::all().iter().map(|(n, _)| n.to_string()).collect();
                let now = self.theme.name();
                let cur = names.iter().position(|n| *n == now).unwrap_or(0);
                self.theme_before = Some(self.theme.clone());
                let d = Dialog::new("theme", "Theme")
                    .body(ui::col(vec![ui::label("Look (shown as you move):"), ui::list("theme", names, cur).lines(10).activates()]))
                    .buttons(vec![ui::button("ok", "O~K~", true), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
            }
            "window.tile" => self.tile(),
            // (Back to every editor filling the editors' place, after Tile or Cascade.)
            "window.maximize_all" => {
                for w in self.windows.iter_mut().filter(|w| w.dock.is_none()) {
                    if !w.win.zoomed {
                        w.win.toggle_zoom(desk);
                    }
                }
            }
            "window.cascade" => {
                for (i, w) in self.windows.iter_mut().enumerate() {
                    let o = i as i32;
                    w.win.zoomed = false;
                    w.win.rect = Rect::new(desk.x + o, desk.y + o, (desk.w - o).max(20), (desk.h - o).max(6));
                }
            }
            "window.prev" => {
                if let Some(i) = self.editor_index() {
                    let w = self.windows.remove(i);
                    self.windows.insert(0, w);
                    if let Some(j) = self.editor_index() {
                        let w = self.windows.remove(j);
                        self.windows.push(w);
                    }
                    self.renumber();
                }
            }
            "window.close_all" => {
                let ids: Vec<u32> = self.windows.iter().map(|w| w.win.id).collect();
                self.close_windows(&ids);
            }
            "window.list" => {
                let items: Vec<String> = self
                    .windows
                    .iter()
                    .rev()
                    .map(|w| format!("{}{}", w.win.title, if w.ed.doc.dirty { " *" } else { "" }))
                    .collect();
                if items.is_empty() {
                    return;
                }
                let d = Dialog::new("winlist", "Window List")
                    .body(ui::list("windows", items, 0).activates())
                    .buttons(vec![ui::button("ok", "~G~o to", true), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
            }
            "file.save_all" => self.vim_actions(vec![ExAction::WriteAll(false)]),
            "file.revert" => self.vim_actions(vec![ExAction::EditFile(String::new(), true)]),
            "app.repaint" => {}
            "options.keymap" => {
                let names: Vec<String> = Keymap::ALL.iter().map(|k| k.name().to_string()).collect();
                let cur = Keymap::ALL.iter().position(|k| *k == self.keymap).unwrap_or(0);
                let d = Dialog::new("keymap", "Keymap")
                    .body(ui::col(vec![ui::label("Editor keys:"), ui::list("keymap", names, cur).activates()]))
                    .buttons(vec![ui::button("ok", "O~K~", true), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
            }
            "help.vim" => {
                let md = vim_help_md();
                self.show_help("Vim Keys", &md);
            }
            "window.next" => {
                // (Editors only: docked windows have their tabs.)
                if let Some(i) = self.windows.iter().position(|w| w.dock.is_none()) {
                    if self.windows.iter().filter(|w| w.dock.is_none()).count() > 1 || self.windows.last().is_some_and(|w| w.dock.is_some()) {
                        let w = self.windows.remove(i);
                        self.windows.push(w);
                        self.renumber();
                    }
                }
            }
            "window.zoom" => {
                if let Some(w) = self.active() {
                    w.win.toggle_zoom(desk);
                }
            }
            "window.close" => {
                if self.windows.last().is_some_and(|w| w.ed.doc.dirty) {
                    self.unsaved_dialog("close");
                } else {
                    self.windows.pop();
                    self.renumber();
                }
            }
            "help.about" => {
                let d = Dialog::new("about", "About")
                    .body(ui::label(&format!(
                        "             T U R B I N E\n\nA retro, AI-first code editor and IDE\nVersion {}  -  MIT License\ngithub.com/benwbooth/turbine",
                        env!("CARGO_PKG_VERSION")
                    )))
                    .buttons(vec![ui::button("ok", "O~K~", true)]);
                self.dialog = Some(d);
            }
            "help.keys" => {
                let md = keys_help_md(&self.menubar.menus, self.keymap == Keymap::Vim);
                self.show_help("Keyboard", &md);
            }
            "agent.demo" => self.queue_demo(),
            "ai.speed" => {
                let s = self.screen();
                self.speed_popup(Point::new(s.w / 2 - 20, 2));
            }
            "agent.resume" => {
                if self.ai_working() {
                    self.agent_go_on();
                } else {
                    self.say("No agent is waiting to go on");
                }
            }
            "agent.stop" => {
                self.stop_agent("stopped from the menu");
                self.driver.cancel();
                self.say("Agent stopped");
            }
            "menu" => {
                self.menubar.active = true;
                self.menubar.title_sel = 0;
            }
            other => self.say(format!("{other}: not available yet")),
        }
        self.sync_menu_checks();
    }

    fn tile(&mut self) {
        let d = self.desktop();
        let n = self.windows.len() as i32;
        if n == 0 {
            return;
        }
        let cols = (n as f64).sqrt().ceil() as i32;
        let rows = (n + cols - 1) / cols;
        for (i, w) in self.windows.iter_mut().enumerate() {
            let i = i as i32;
            let (c, r) = (i % cols, i / cols);
            let x0 = d.x + d.w * c / cols;
            let x1 = d.x + d.w * (c + 1) / cols;
            let y0 = d.y + d.h * r / rows;
            let y1 = d.y + d.h * (r + 1) / rows;
            w.win.zoomed = false;
            w.win.rect = Rect::new(x0, y0, x1 - x0, y1 - y0);
        }
    }

    fn save(&mut self, ask: bool) {
        let Some(w) = self.windows.last() else { return };
        if ask || w.ed.doc.path.is_none() {
            let doc = &w.ed.doc;
            let dir = doc.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
            let name = doc.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let fmt = (Some((doc.encoding, doc.bom)), doc.line_ending);
            self.file_dialog(true, dir, &name, fmt);
            return;
        }
        // (Format on Save: the server formats it first; the save follows
        // its answer, or a moment later without one.)
        let id = w.win.id;
        if self.prefs.format_on_save && self.save_after_format.is_none() && w.lsp_key.is_some() && w.special.is_none() {
            self.save_after_format = Some((id, Instant::now()));
            self.lsp_format();
            if self.lspx.format.is_some() {
                return;
            }
            self.save_after_format = None;
        }
        self.save_after_format = None;
        let (trim, newline) = (self.prefs.trim_on_save, self.prefs.final_newline);
        let w = self.windows.last_mut().unwrap();
        prepare_save(&mut w.ed, trim, newline);
        // (A snippet file of yours: its snippets learned again.)
        if w.ed.doc.path.as_ref().is_some_and(|p| p.extension().is_some_and(|e| e == "code-snippets") || p.starts_with(snippets::user_dir())) {
            self.snippet_cache.clear();
        }
        let id = w.win.id;
        self.write_off_thread(id, true);
    }

    /// Save one window's file, quietly (trimmed and ended as the settings
    /// say), without asking for a name; written off the UI thread.
    pub(super) fn save_window(&mut self, id: u32) {
        if self.save_after_format.is_some_and(|(w, _)| w == id) {
            self.save_after_format = None;
        }
        let (trim, newline) = (self.prefs.trim_on_save, self.prefs.final_newline);
        if let Some(w) = self.windows.iter_mut().find(|w| w.win.id == id && w.ed.doc.path.is_some() && w.ed.doc.dirty) {
            prepare_save(&mut w.ed, trim, newline);
            self.write_off_thread(id, false);
        }
    }

    /// Write a window's document in the background; `say`: tell how it
    /// went when it's done (an explicit save), else only a failure.
    fn write_off_thread(&mut self, id: u32, say: bool) {
        // (A notebook: its cells into its text first.)
        self.notebook_to_doc(id);
        let Some(w) = self.windows.iter().find(|w| w.win.id == id) else { return };
        let Some((path, bytes, mark)) = w.ed.doc.save_job() else { return };
        let version = w.ed.doc.version;
        let tx = self.saves.0.clone();
        self.saves_pending += 1;
        std::thread::spawn(move || {
            // (Its folder made when it isn't there yet.)
            let r = path.parent().filter(|d| !d.as_os_str().is_empty()).map_or(Ok(()), turbine_host::fs::create_dir_all).and_then(|_| turbine_host::fs::write(&path, bytes)).map_err(|e| e.to_string());
            let _ = tx.send((id, mark, version, say, r));
        });
    }

    /// Writes that finished: their text counts as saved; a failure is told,
    /// and auto save leaves that text be until it changes.
    fn poll_saves(&mut self) {
        while let Ok((id, mark, version, say, r)) = self.saves.1.try_recv() {
            self.saves_pending = self.saves_pending.saturating_sub(1);
            let Some(path) = self.windows.iter().find(|w| w.win.id == id).and_then(|w| w.ed.doc.path.clone()) else { continue };
            match r {
                Ok(()) => {
                    // (Every window showing the file: a split shows it twice.)
                    for w in self.windows.iter_mut().filter(|w| w.ed.doc.path.as_ref() == Some(&path)) {
                        w.ed.doc.saved_as(mark);
                    }
                    self.testing.file_saved(&path);
                    let w = self.windows.iter().find(|w| w.win.id == id).unwrap();
                    if say {
                        let msg = format!("Saved {} ({}, {})", w.ed.doc.title(), w.ed.doc.encoding.name(), w.ed.doc.line_ending.name());
                        self.say(msg);
                    }
                }
                Err(e) => {
                    self.save_failed.insert(id, version);
                    let msg = format!("Save failed: {e}");
                    self.say(msg);
                }
            }
        }
    }

    fn open_dialog(&mut self, dir: PathBuf) {
        self.file_dialog(false, Some(dir), "", (None, LineEnding::Lf));
    }

    /// Open the Open (`save` false) or Save As dialog.
    fn file_dialog(&mut self, save: bool, dir: Option<PathBuf>, name: &str, fmt: (Option<(TextEncoding, bool)>, LineEnding)) {
        let cur = self.windows.last().and_then(|w| w.ed.doc.path.clone());
        let dir = dir
            .or_else(|| cur.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)))
            .or_else(|| self.recent_dirs.first().cloned())
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("/"));
        let project = cur.as_deref().map(turbine_services::lsp::project_root).or_else(|| std::env::current_dir().ok());
        let (f, d) = FileDialog::new(save, dir, name, project, &self.recent_dirs, fmt.0, fmt.1);
        self.file_dlg = Some(f);
        self.dialog = Some(d);
    }

    fn remember_dir(&mut self, p: &Path) {
        if let Some(d) = p.parent() {
            self.recent_dirs.retain(|x| x != d);
            self.recent_dirs.insert(0, d.to_path_buf());
            self.recent_dirs.truncate(8);
        }
    }

    /// The file dialog reacting to its controls changing or a row picked.
    /// Returns true when the dialog should close and `finish` with OK.
    fn file_dialog_event(&mut self, r: &DialogResult) -> bool {
        let (Some(f), Some(d)) = (&mut self.file_dlg, &mut self.dialog) else { return false };
        match r {
            DialogResult::Changed(id) => match id.as_str() {
                "places" => {
                    if let Some((_, p)) = d.selected_index("places").and_then(|i| f.places.get(i)) {
                        let p = p.clone();
                        f.go(p, d);
                    }
                }
                "fname" | "type" | "hidden" => {
                    f.refresh(d);
                    f.show_details(d);
                }
                "fname:backspace" | "files:backspace" => f.up(d),
                "files" if !f.save => f.show_details(d),
                "files" if f.save => {
                    // (Picking a file to save over fills in its name.)
                    if let Some(Some((p, false))) = f.selected(d) {
                        let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        d.set_value("fname", &n);
                    }
                    f.show_details(d);
                }
                _ => {}
            },
            DialogResult::Activated(id) if id == "places" => {
                if let Some((_, p)) = d.selected_index("places").and_then(|i| f.places.get(i)) {
                    let p = p.clone();
                    f.go(p, d);
                    d.focus_id("files");
                }
            }
            DialogResult::Activated(id) if id == "files" => match f.selected(d) {
                Some(None) => f.up(d),
                Some(Some((p, true))) => f.go(p, d),
                Some(Some((p, false))) => {
                    let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    d.set_value("fname", &n);
                    return true;
                }
                None => {}
            },
            DialogResult::Button(b) if b == "up" => f.up(d),
            DialogResult::Button(b) if b == "newdir" => match f.new_folder(d) {
                Ok(n) => self.message = Some((format!("Made the folder {n}"), Instant::now())),
                Err(e) => self.message = Some((format!("Can't make a folder: {e}"), Instant::now())),
            },
            DialogResult::Button(b) if b == "ok" => {
                // A folder typed or selected is entered, not returned
                // (Open Folder returns it).
                if let Some(t) = f.target(d) {
                    if turbine_host::fs::is_dir(&t) && !f.folder {
                        f.go(t, d);
                        return false;
                    }
                }
                return true;
            }
            _ => {}
        }
        false
    }

    /// OK in the file dialog: open, or save (asking before replacing).
    fn finish_file_dialog(&mut self, overwrite_ok: bool) {
        let (Some(f), Some(d)) = (self.file_dlg.as_ref(), self.dialog.as_ref()) else { return };
        let Some(p) = f.target(d) else { return };
        if f.folder {
            let add = f.add_to_workspace;
            self.dialog = None;
            self.file_dlg = None;
            let is_dir = turbine_host::fs::is_dir(&p);
            if is_dir && add {
                // (Another folder beside the project; its files' servers go
                // by their own projects.)
                self.shell.explorer.add_root(p.clone());
                self.say(format!("Added {} to the workspace", p.display()));
            } else if is_dir {
                self.open_folder(&p);
            } else {
                self.say(format!("{} isn't a folder", p.display()));
            }
            return;
        }
        if !f.save {
            self.dialog = None;
            self.file_dlg = None;
            self.remember_dir(&p);
            self.open_path(&p);
            return;
        }
        if d.value("fname").unwrap_or_default().trim().is_empty() {
            return;
        }
        if turbine_host::fs::exists(&p) && !overwrite_ok {
            // Ask over the file dialog; Yes comes back here.
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let q = Dialog::new("overwrite", "Replace File")
                .body(ui::label(&format!("{name} already exists. Replace it?")))
                .buttons(vec![ui::button("yes", "~Y~es", false), ui::button("cancel", "~N~o", true)]);
            self.overwrite_q = Some(q);
            return;
        }
        let fmt = f.format(d);
        self.dialog = None;
        self.file_dlg = None;
        self.remember_dir(&p);
        if let Some(w) = self.windows.last_mut() {
            if let Some((enc, bom, le)) = fmt {
                w.ed.doc.encoding = enc;
                w.ed.doc.bom = bom;
                w.ed.doc.line_ending = le;
            }
            let r = w.ed.doc.save_as(&p);
            w.win.title = p.display().to_string();
            w.lang_for = None;
            let msg = match r {
                Ok(()) => format!("Saved {} ({}, {})", p.display(), w.ed.doc.encoding.name(), w.ed.doc.line_ending.name()),
                Err(e) => format!("Save failed: {e}"),
            };
            self.say(msg);
        }
    }

    /// What a dialog's key, click or paste did.
    fn dialog_result(&mut self, r: DialogResult) {
        // (The overwrite question sits over the file dialog; a setting's
        // own little dialog over Settings.)
        if self.overwrite_q.as_ref().is_some_and(|q| q.kind.starts_with("setting:")) {
            match r {
                DialogResult::Button(b) if b == "yes" => {
                    let q = self.overwrite_q.take().unwrap();
                    self.setting_answer(&q, true);
                }
                DialogResult::Activated(_) => {
                    let q = self.overwrite_q.take().unwrap();
                    self.setting_answer(&q, true);
                }
                DialogResult::Button(_) | DialogResult::Cancel => {
                    let q = self.overwrite_q.take().unwrap();
                    self.setting_answer(&q, false);
                }
                _ => {}
            }
            return;
        }
        if self.settings_event(&r) {
            return;
        }
        if self.overwrite_q.is_some() {
            match r {
                DialogResult::Button(b) if b == "yes" => {
                    self.overwrite_q = None;
                    self.finish_file_dialog(true);
                }
                DialogResult::Button(_) | DialogResult::Cancel => self.overwrite_q = None,
                _ => {}
            }
            return;
        }
        if self.file_dlg.is_some() && self.dialog.as_ref().is_some_and(|d| d.kind == "filedlg") {
            match r {
                DialogResult::Cancel | DialogResult::Button(_) if !matches!(&r, DialogResult::Button(b) if matches!(b.as_str(), "ok" | "up" | "newdir")) => {
                    self.dialog = None;
                    self.file_dlg = None;
                }
                _ => {
                    if self.file_dialog_event(&r) {
                        self.finish_file_dialog(false);
                    }
                }
            }
            return;
        }
        // (The Theme list shows each look as you move; Cancel goes back.)
        if self.dialog.as_ref().is_some_and(|d| d.kind == "theme") {
            match &r {
                DialogResult::Changed(_) => {
                    if let Some((_, t)) = self.dialog.as_ref().and_then(|d| d.selected_index("theme")).and_then(|i| Theme::all().into_iter().nth(i)) {
                        self.apply_theme(t);
                    }
                    return;
                }
                DialogResult::Cancel | DialogResult::Button(_) if !matches!(&r, DialogResult::Button(b) if b == "ok") => {
                    if let Some(t) = self.theme_before.take() {
                        self.apply_theme(t);
                    }
                    self.dialog = None;
                    return;
                }
                _ => {}
            }
        }
        match r {
            DialogResult::None | DialogResult::Changed(_) => {}
            DialogResult::Cancel => {
                let d = self.dialog.take().unwrap();
                // (Closing the agent's question is a no.)
                if d.kind == "agent_approve" || d.kind == "sock_approve" {
                    self.finish_dialog(d, Some("deny".into()));
                }
            }
            DialogResult::Button(b) => {
                let d = self.dialog.take().unwrap();
                self.finish_dialog(d, Some(b));
            }
            // (A list's Enter or double-click is its dialog's OK.)
            DialogResult::Activated(_) => {
                let d = self.dialog.take().unwrap();
                let ok = d.controls.iter().find_map(|p| match &p.control {
                    turbine_ui::dialog::Control::Button { id, default: true, .. } => Some(id.clone()),
                    _ => None,
                });
                self.finish_dialog(d, Some(ok.unwrap_or_else(|| "ok".into())));
            }
        }
    }

    /// The dialog on top: the overwrite question, else the dialog.
    fn top_dialog(&mut self) -> Option<&mut Dialog> {
        if self.overwrite_q.is_some() { self.overwrite_q.as_mut() } else { self.dialog.as_mut() }
    }

    fn unsaved_dialog(&mut self, then: &str) {
        let name = self.windows.iter().rev().find(|w| w.ed.doc.dirty).map(|w| w.ed.doc.title()).unwrap_or_default();
        let d = Dialog::new(&format!("unsaved:{then}"), "Unsaved Changes")
            .body(ui::label(&format!("{name} has unsaved changes.")))
            .buttons(vec![
                ui::button("save", "~S~ave", true),
                ui::button("discard", "~D~on't Save", false),
                ui::button("cancel", "Cancel", false),
            ]);
        self.dialog = Some(d);
    }

    pub(super) fn unsaved_many_dialog(&mut self, ids: &[u32]) {
        let names: Vec<String> = ids
            .iter()
            .filter_map(|id| self.windows.iter().find(|w| w.win.id == *id && w.ed.doc.dirty))
            .map(|w| w.ed.doc.title())
            .collect();
        if names.is_empty() {
            return;
        }
        let body = if names.len() == 1 {
            format!("{} has unsaved changes.", names[0])
        } else {
            let shown: Vec<&str> = names.iter().take(5).map(String::as_str).collect();
            let mut msg = format!("Do you want to save the changes to {} files?\n\n{}", names.len(), shown.join("\n"));
            if names.len() > 5 {
                msg.push_str(&format!("\n...and {} more", names.len() - 5));
            }
            msg
        };
        let save_label = if names.len() == 1 { "~S~ave" } else { "~S~ave All" };
        let csv = ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
        let d = Dialog::new(&format!("unsaved_many:{csv}"), "Unsaved Changes")
            .body(ui::label(&body))
            .buttons(vec![
                ui::button("save_all", save_label, true),
                ui::button("discard", "~D~on't Save", false),
                ui::button("cancel", "Cancel", false),
            ]);
        self.dialog = Some(d);
    }

    fn finish_dialog(&mut self, d: Dialog, button: Option<String>) {
        let Some(b) = button else { return };
        if b == "cancel" {
            return;
        }
        let kind = d.kind.clone();
        if self.debugger_dialog_done(&kind, &b) {
            return;
        }
        if self.ex_dialog_done(&kind, &d) || self.scm_dialog_done(&kind, &d) || self.tree_edit_done(&kind, &d) || self.tree_struct_done(&kind, &d) {
            return;
        }
        if let Some(rest) = kind.strip_prefix("install:") {
            if let Some((lang, cmd)) = rest.split_once('\u{1f}') {
                let (lang, cmd) = (lang.to_string(), cmd.to_string());
                self.run_install(&lang, &cmd);
            }
            return;
        }
        if let Some(root) = kind.strip_prefix("task:") {
            let root = root.to_string();
            self.task_chosen(&d, &root);
            return;
        }
        if let Some(path) = kind.strip_prefix("binary:") {
            let p = PathBuf::from(path);
            match b.as_str() {
                "app" => {
                    if let Err(e) = crate::filekind::open_outside(&p) {
                        self.say(format!("Can't open {}: {e}", p.display()));
                    }
                }
                "hex" => {
                    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    self.show_plain(&format!("{name} (hex)"), &crate::filekind::hex_dump(&p));
                }
                "text" => self.open_text(&p),
                _ => {}
            }
            return;
        }
        if let Some(rest) = kind.strip_prefix("encoding:") {
            let save = rest == "save";
            let i = d.selected_index("enc").unwrap_or(0);
            let list = crate::file_dialog::encodings();
            let Some(w) = self.windows.iter_mut().rev().find(|w| w.term.is_none() && w.special.is_none()) else { return };
            if save {
                if let Some((_, label, bom)) = list.get(i) {
                    w.ed.doc.encoding = TextEncoding::for_label(label).unwrap_or(TextEncoding::Utf8);
                    w.ed.doc.bom = *bom;
                    let r = w.ed.doc.save();
                    let name = w.ed.doc.encoding.name();
                    self.say(match r {
                        Ok(()) => format!("Saved as {name}"),
                        Err(e) => format!("Can't save: {e}"),
                    });
                }
            } else {
                // (The first choice is to detect it.)
                let enc = if i == 0 { None } else { list.get(i - 1).and_then(|(_, l, _)| TextEncoding::for_label(l)) };
                let r = w.ed.doc.reopen_as(enc);
                w.ed.cursor = w.ed.cursor.min(w.ed.doc.rope.len_chars());
                w.hl_sent = None;
                let name = w.ed.doc.encoding.name();
                self.say(match r {
                    Ok(()) => format!("Reopened as {name}"),
                    Err(e) => format!("Can't reopen: {e}"),
                });
            }
            return;
        }
        if kind == "language" {
            let pick = d.value("lang").unwrap_or_default();
            if let Some(w) = self.windows.iter_mut().rev().find(|w| w.term.is_none() && w.special.is_none()) {
                w.lang_fixed = (pick != "Detect it").then_some(pick);
                w.lang_for = None;
            }
            return;
        }
        if kind == "help_index" {
            if b == "guides" {
                self.guides_index();
                return;
            }
            let topic = d.value("topic").unwrap_or_default().trim().to_string();
            self.show_help("Turbine", MANUAL);
            if let Some(id) = self.windows.last().map(|w| w.win.id) {
                if let Some(p) = self.preview.previews.get_mut(&id) {
                    p.jump = Some(topic);
                }
            }
            return;
        }
        if matches!(kind.as_str(), "recent" | "calculator") {
            self.extras_dialog(d, &b);
            return;
        }
        if kind == "workspace_save" {
            self.workspace_dialog(&d, &b);
            return;
        }
        if kind.starts_with("remote_") {
            self.remote_dialog(d, &b);
            return;
        }
        if self.term_profile_dialog_answer(&d, &b) || self.socket_approve_answer(&kind, &b) || self.ai_servers_answer(&d, &b) {
            return;
        }
        if let Some(root) = kind.strip_prefix("checkout:") {
            let root = root.to_string();
            self.checkout_chosen(&d, &root);
            return;
        }
        if kind == "watch" {
            let e = d.value("expr").unwrap_or_default();
            self.add_watch(&e);
            return;
        }
        if kind == "watchpoint" {
            let e = d.value("expr").unwrap_or_default();
            self.add_watchpoint(&e);
            return;
        }
        if kind == "evaluate" {
            self.evaluate_button(d, &b);
            return;
        }
        if let Some(rest) = kind.strip_prefix("bp_opts:") {
            let rest = rest.to_string();
            self.breakpoint_done(&d, &b, &rest);
            return;
        }
        if let Some(rest) = kind.strip_prefix("launch_cfg:") {
            let (stop, root) = rest.split_once('\u{1f}').unwrap_or(("0", ""));
            let (stop, root) = (stop == "1", PathBuf::from(root));
            let name = d.value("config").unwrap_or_default();
            let (_, configs) = self.launch_configs();
            if let Some(c) = configs.into_iter().find(|c| c.name == name) {
                self.dbx.config.insert(root, name);
                self.start_config(c, stop);
            }
            return;
        }
        if kind == "rename_symbol" {
            let name = d.value("name").unwrap_or_default().trim().to_string();
            if !name.is_empty() {
                self.lsp_rename(&name);
            }
            return;
        }
        if kind == "agent" {
            let t = d.value("task").unwrap_or_default();
            if !t.trim().is_empty() {
                self.start_agent(t.trim());
            }
            return;
        }
        if kind == "agent_approve" {
            if let Some(a) = &mut self.agent {
                if let Some((call_id, name, args)) = a.approving.take() {
                    match b.as_str() {
                        "allow" | "always" => {
                            a.terminal_ok |= b == "always";
                            self.agent_run_call(call_id, name, args);
                        }
                        _ => {
                            a.messages.push(json!({"role": "tool", "tool_call_id": call_id, "content": "The person said no: don't run that."}));
                            self.append_chat("   → denied\n");
                        }
                    }
                }
            }
            return;
        }
        if kind == "ask" {
            let q = d.value("q").unwrap_or_default();
            if !q.trim().is_empty() {
                self.ask(q.trim());
            }
            return;
        }
        if kind == "models" {
            if let (Some(i), Some(a)) = (d.selected_index("models"), &self.ai) {
                if let Some(m) = a.models.get(i) {
                    self.chat_model = Some(m.name.clone());
                    self.say(format!("Chat model: {}", m.name));
                }
            }
            return;
        }
        if let Some(keys) = kind.strip_prefix("guides:") {
            if let Some(i) = d.selected_index("guides") {
                if let Some(k) = keys.split('\u{1f}').nth(i) {
                    let k = k.to_string();
                    self.open_guide(&k);
                }
            }
            return;
        }
        if let Some(root) = kind.strip_prefix("arguments:") {
            let program = PathBuf::from(d.value("program").unwrap_or_default().trim());
            let args: Vec<String> = d.value("args").unwrap_or_default().split_whitespace().map(str::to_string).collect();
            self.run_config.insert(PathBuf::from(root), (program, args));
            return;
        }
        match kind.as_str() {
            "replace_all" => self.search_replace_all(),
            "new_project" => self.new_project_done(&d),
            "topic" => {
                let q = d.value("q").unwrap_or_default();
                if !q.trim().is_empty() {
                    self.topic_search(Some(q));
                }
            }
            "goto" => {
                if let Ok(n) = d.value("line").unwrap_or_default().trim().parse::<usize>() {
                    if let Some(w) = self.active() {
                        let line = n.saturating_sub(1).min(w.ed.doc.len_lines().saturating_sub(1));
                        w.ed.cursor = w.ed.doc.rope.line_to_char(line);
                        w.ed.anchor = None;
                    }
                }
            }
            "theme" => {
                if let Some((_, t)) = d.selected_index("theme").and_then(|i| Theme::all().into_iter().nth(i)) {
                    self.apply_theme(t);
                }
                self.theme_before = None;
                self.save_look();
            }
            "keymap" => {
                let k = d.selected_index("keymap").and_then(|i| Keymap::ALL.get(i).copied()).unwrap_or(Keymap::Cua);
                self.set_keymap(k);
                self.say(format!("Keymap: {}", k.name()));
            }
            "winlist" => {
                if let Some(i) = d.selected_index("windows") {
                    let n = self.windows.len();
                    if i < n {
                        let w = self.windows.remove(n - 1 - i);
                        self.windows.push(w);
                        self.renumber();
                    }
                }
            }
            k if k.starts_with("unsaved:") => {
                let then = &k["unsaved:".len()..];
                let idx = self.windows.iter().rposition(|w| w.ed.doc.dirty);
                match b.as_str() {
                    "save" => {
                        if let Some(i) = idx {
                            let w = self.windows.remove(i);
                            self.windows.push(w);
                            if self.windows.last().unwrap().ed.doc.path.is_none() {
                                self.save(true);
                                return;
                            }
                            self.save(false);
                        }
                    }
                    "discard" => {
                        if let Some(i) = idx {
                            self.windows[i].ed.doc.dirty = false;
                        }
                    }
                    _ => return,
                }
                if then == "close" {
                    self.windows.pop();
                    self.renumber();
                } else if then == "quit" {
                    self.run_command("app.quit");
                }
            }
            k if k.starts_with("unsaved_many:") => {
                let ids: Vec<u32> = k["unsaved_many:".len()..]
                    .split(',')
                    .filter_map(|s| s.parse::<u32>().ok())
                    .collect();
                match b.as_str() {
                    "save_all" => {
                        let mut needs_save_as = None;
                        for &id in &ids {
                            if let Some(w) = self.windows.iter().find(|w| w.win.id == id && w.ed.doc.dirty) {
                                if w.ed.doc.path.is_none() {
                                    needs_save_as = Some(id);
                                    continue;
                                }
                                self.activate_pane(id);
                                self.save(false);
                            }
                        }
                        let close_set: HashSet<u32> = ids
                            .iter()
                            .copied()
                            .filter(|id| self.windows.iter().any(|w| w.win.id == *id && !w.ed.doc.dirty))
                            .collect();
                        self.windows.retain(|w| !close_set.contains(&w.win.id));
                        for id in &close_set {
                            self.pinned.remove(id);
                        }
                        self.renumber();
                        if let Some(id) = needs_save_as {
                            self.activate_pane(id);
                            self.save(true);
                        }
                    }
                    "discard" => {
                        let drop_set: HashSet<u32> = ids.into_iter().collect();
                        for w in &mut self.windows {
                            if drop_set.contains(&w.win.id) {
                                w.ed.doc.dirty = false;
                            }
                        }
                        self.windows.retain(|w| !drop_set.contains(&w.win.id));
                        for id in &drop_set {
                            self.pinned.remove(id);
                        }
                        self.renumber();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    // ----- input ------------------------------------------------------------

    /// Input from the person while an agent drives: Esc stops it, Space
    /// or any other key or click pauses it. True when the input was used
    /// for that (not to go on to the app). Once paused, the keys are the
    /// person's again (AI > Resume Agent lets it go on).
    fn human_input(&mut self, ev: &Event) -> bool {
        if !self.ai_working() {
            return false;
        }
        let paused = self.driver.paused;
        let on_lock = |wb: &Self, p: Point| wb.lock_rect().is_some_and(|r| r.contains(p));
        let on_back = |wb: &Self, p: Point| wb.ai_back_rect().is_some_and(|r| r.contains(p));
        let on_stop = |wb: &Self, p: Point| wb.ai_stop_rect().is_some_and(|r| r.contains(p));
        let in_chat = |wb: &Self, p: Point| wb.chat_part_rect().is_some_and(|r| r.contains(p));
        match ev {
            // Back to where the AI works.
            Event::Mouse(MouseEvent { kind: MouseKind::Down(_), pos, .. }) if on_back(self, *pos) => {
                self.ai_view_back();
                true
            }
            Event::Mouse(m) if on_back(self, m.pos) => !matches!(m.kind, MouseKind::Moved),
            // Stop: the AI's turn ends (what you sent meanwhile goes to it).
            Event::Mouse(MouseEvent { kind: MouseKind::Down(_), pos, .. }) if on_stop(self, *pos) => {
                self.driver.cancel();
                self.say("Agent stopped");
                self.stop_agent("you clicked Stop");
                true
            }
            Event::Mouse(m) if on_stop(self, m.pos) => !matches!(m.kind, MouseKind::Moved),
            // The lock: a click pauses the AI (the IDE is yours), another
            // lets it go on.
            Event::Mouse(MouseEvent { kind: MouseKind::Down(_), pos, .. }) if on_lock(self, *pos) => {
                if paused {
                    self.agent_go_on();
                    self.say(format!("{} goes on", self.driver.agent_name));
                } else {
                    self.agent_pause();
                }
                true
            }
            Event::Mouse(m) if on_lock(self, m.pos) => !matches!(m.kind, MouseKind::Moved),
            Event::Key(k) if k.key == Key::Esc && self.shell.focus == Focus::Chat && (self.chat.popup.is_some() || self.shell.chat_box.anchor.is_some()) => false,
            Event::Key(k) if k.key == Key::Esc && k.kind != KeyKind::Release => {
                self.driver.cancel();
                self.say("Agent stopped");
                self.stop_agent("you pressed Esc");
                true
            }
            // (Paused, the IDE is the person's; looking elsewhere, the view
            // stays where they put it.)
            Event::Mouse(m) if paused && !in_chat(self, m.pos) && !matches!(m.kind, MouseKind::Moved | MouseKind::Up(_)) => {
                self.ai_view_left = true;
                false
            }
            _ if paused => false,
            // (Scrolling around is allowed while it works: the view stops
            // following the AI until Back to AI.)
            Event::Mouse(m) if matches!(m.kind, MouseKind::ScrollUp | MouseKind::ScrollDown | MouseKind::ScrollLeft | MouseKind::ScrollRight) => {
                if !in_chat(self, m.pos) {
                    self.ai_view_left = true;
                }
                false
            }
            // (The AI asking the person - may it run this? - is theirs to answer.)
            _ if self.dialog.as_ref().is_some_and(|d| matches!(d.kind.as_str(), "sock_approve" | "agent_approve")) => false,
            // (The chat is always yours: typing and clicking in it, and its
            // lists - @, the chats, the models - wherever they open.)
            _ if self.chat.popup.is_some() || (self.status_menu.is_some() && self.shell.focus == Focus::Chat) => false,
            Event::Key(_) | Event::Paste(_) if self.shell.focus == Focus::Chat => false,
            Event::Mouse(m) if self.chat_part_rect().is_some_and(|r| r.contains(m.pos)) => false,
            Event::Mouse(m) if matches!(m.kind, MouseKind::Moved) => false,
            // (Looking around the debugger is yours too: its rows picked,
            // variables opened, frames looked at - nothing changed. Its
            // toolbar and Delete change things: locked.)
            Event::Mouse(m) if self.debug_view_shown() && self.shell.debug_view.area.contains(m.pos) => false,
            Event::Key(k) if self.shell.focus == Focus::View(crate::dock::Tab::Debug) && matches!(k.key, Key::Up | Key::Down | Key::Left | Key::Right | Key::Enter | Key::PageUp | Key::PageDown | Key::Home | Key::End) => false,
            // Anything else while it works: locked (the lock flashes).
            Event::Key(_) | Event::Paste(_) | Event::Mouse(_) => {
                if !matches!(ev, Event::Key(k) if k.kind == KeyKind::Release) && !matches!(ev, Event::Mouse(MouseEvent { kind: MouseKind::Up(_), .. })) {
                    self.lock_flash = Some(Instant::now());
                }
                true
            }
            _ => false,
        }
    }

    /// The Run and Debug view is shown (in a side bar or the panel).
    fn debug_view_shown(&self) -> bool {
        [Side::Left, Side::Bottom, Side::Right].into_iter().any(|s| self.shell.dock.part(s).current() == Some(crate::dock::Tab::Debug))
    }

    /// The AI is at work in this chat (thinking, or driving the IDE).
    fn ai_working(&self) -> bool {
        self.agent.is_some() || self.cli_agent.is_some() || self.driver.busy()
    }

    /// The person takes the IDE back: the AI waits (its next action doesn't
    /// run) until the lock is clicked again.
    fn agent_pause(&mut self) {
        self.agent_hold = Some(AgentHold { last: Instant::now(), held: true, focus: if self.shell.focus == Focus::Chat { self.agent_focus } else { self.shell.focus }, front: self.windows.iter().rev().find(|w| w.special != Some("chat")).map(|w| w.win.id) });
        self.driver.paused = true;
        self.say(format!("{} paused: the IDE is yours - click the lock to let it go on", self.driver.agent_name));
    }

    /// The lock's text, while the AI works (its tooltip says more).
    fn lock_label(&self, icons: bool) -> Option<String> {
        if !self.ai_working() {
            return None;
        }
        // (A padlock: shut while it works, open while it's paused.)
        let (icon, text) = match (self.driver.paused, icons) {
            (false, true) => ("\u{f023}", "AI WORKING"),
            (true, true) => ("\u{f09c}", "AI PAUSED"),
            (false, false) => ("🔒", "AI WORKING"),
            (true, false) => ("🔓", "AI PAUSED"),
        };
        Some(format!("{icon} {text}"))
    }

    /// The lock's tooltip.
    fn lock_tip(&self) -> &'static str {
        if self.driver.paused {
            "The AI is paused: the IDE is yours to use.\nClick to let the AI go on. Esc stops it."
        } else {
            "The AI is working the IDE: keys and clicks outside the AI chat are locked (the chat is always yours).\nClick to pause the AI and use the IDE; click again to let it go on. Esc stops it."
        }
    }

    /// The lock: a button at the editors' lower right.
    fn lock_rect(&self) -> Option<Rect> {
        let label = self.lock_label(false)?;
        let d = self.desktop();
        let w = (str_width(&label) as i32 + 4).min(d.w);
        // (At the editors' lower right, over the minimap, not the code; the
        // scroll bar's column left clear.)
        Some(Rect::new((d.right() - 2 - w).max(d.x), d.bottom() - 4, w, 3))
    }

    /// Stop, left of the lock.
    fn ai_stop_rect(&self) -> Option<Rect> {
        let lock = self.lock_rect()?;
        let d = self.desktop();
        let w = str_width(AI_STOP) as i32 + 4;
        (lock.x - 1 - w >= d.x).then(|| Rect::new(lock.x - 1 - w, lock.y, w, 3))
    }

    /// "Back to AI", above the lock, once the person has looked away.
    fn ai_back_rect(&self) -> Option<Rect> {
        if !self.ai_view_left {
            return None;
        }
        let lock = self.lock_rect()?;
        let d = self.desktop();
        let w = str_width(AI_BACK) as i32 + 4;
        // (Above the lock, at the same right edge.)
        Some(Rect::new((lock.right() - w).max(d.x), (lock.y - 3).max(d.y), w, 3))
    }

    /// The view goes back to where the AI works, and follows it again.
    fn ai_view_back(&mut self) {
        self.ai_view_left = false;
        if let Some(id) = self.ai_window {
            self.activate_window_id(id);
        }
        if let Some(w) = self.windows.iter_mut().rev().find(|w| w.special.is_none()) {
            w.ed.ensure_cursor_visible();
        }
    }

    /// After the AI's action: where it works now, its typing marked.
    fn ai_note_window(&mut self) {
        if let Some(w) = self.windows.iter().rev().find(|w| w.special != Some("chat") && w.dock.is_none()) {
            self.ai_window = Some(w.win.id);
        }
    }

    /// The AI reading the front window: its view sweeps through it.
    fn ai_read_start(&mut self) {
        if let Some(w) = self.windows.iter().rev().find(|w| w.special != Some("chat") && w.term.is_none()) {
            self.ai_reading = Some((w.win.id, Instant::now()));
        }
    }

    fn ai_read_tick(&mut self, now: Instant) {
        let Some((id, start)) = self.ai_reading else { return };
        let left = self.ai_view_left;
        let Some(w) = self.windows.iter_mut().find(|w| w.win.id == id) else {
            self.ai_reading = None;
            return;
        };
        let ed = &mut w.ed;
        let n = ed.doc.len_lines();
        let h = (ed.area().h.max(1)) as usize;
        let p = (now.saturating_duration_since(start).as_secs_f64() / AI_READ_FOR.as_secs_f64()).min(1.0);
        let max = n.saturating_sub(h);
        if !left {
            ed.scroll_y = ((max as f64) * p).round() as usize;
        }
        let top = if left { ed.scroll_y } else { ed.scroll_y };
        for l in top..(top + h).min(n) {
            ed.agent_marks.insert(l, now);
        }
        if p >= 1.0 {
            self.ai_reading = None;
            // (Back to where it was working.)
            if !left {
                ed.ensure_cursor_visible();
            }
        }
    }

    fn draw_lock(&self, c: &mut Canvas, theme: &Theme) {
        let (Some(r), Some(label)) = (self.lock_rect(), self.lock_label(theme.style.icons)) else { return };
        let flash = self.lock_flash.is_some_and(|t| t.elapsed() < Duration::from_millis(400));
        let (fg, bg) = if self.driver.paused { (vga::WHITE, vga::BLUE) } else { (vga::BLACK, vga::YELLOW) };
        let (fg, bg) = if flash { (bg, fg) } else { (fg, bg) };
        let mut st = Style::new(fg, bg);
        st.attrs.bold = true;
        c.fill(r, " ", st);
        turbine_ui::frame::draw_frame(c, r, turbine_ui::theme::DOUBLE, st);
        let x = r.x + (r.w - str_width(&label) as i32) / 2;
        c.print(x.max(r.x + 1), r.y + 1, &label, st);
        if let Some(b) = self.ai_stop_rect() {
            let mut ss = Style::new(vga::WHITE, vga::RED);
            ss.attrs.bold = true;
            c.fill(b, " ", ss);
            turbine_ui::frame::draw_frame(c, b, turbine_ui::theme::SINGLE, ss);
            c.print(b.x + 2, b.y + 1, AI_STOP, ss);
        }
        if let Some(b) = self.ai_back_rect() {
            let mut bs = Style::new(vga::BLACK, vga::LIGHT_CYAN);
            bs.attrs.bold = true;
            c.fill(b, " ", bs);
            turbine_ui::frame::draw_frame(c, b, turbine_ui::theme::SINGLE, bs);
            c.print(b.x + 2, b.y + 1, AI_BACK, bs);
        }
    }

    /// A paused agent goes on: where it was working comes back to the front.
    fn agent_go_on(&mut self) {
        self.driver.paused = false;
        if let Some(h) = self.agent_hold.take() {
            if let Some(id) = h.front {
                self.activate_window_id(id);
            }
            // (The person in the chat stays there: the agent has its own focus.)
            if self.shell.focus == Focus::Chat {
                self.agent_focus = h.focus;
            } else {
                self.shell.focus = h.focus;
            }
        }
    }

    /// The person quiet a moment (and nothing of theirs open, a dialog or
    /// menu): the agent they paused by typing or clicking goes on.
    fn agent_hold_tick(&mut self, now: Instant) {
        if !self.ai_working() {
            self.ai_view_left = false;
        }
        if !self.driver.busy() || !self.driver.paused {
            if !self.driver.paused {
                self.agent_hold = None;
            }
            return;
        }
        let Some(h) = &self.agent_hold else { return };
        if h.held || now.saturating_duration_since(h.last) < AGENT_QUIET || self.dialog.is_some() || self.menubar.is_open() || self.status_menu.is_some() {
            return;
        }
        self.agent_go_on();
        self.say(format!("{} goes on", self.driver.agent_name));
    }

    fn dispatch(&mut self, ev: Event) {
        self.tip_event(&ev);
        match ev {
            Event::Resize(w, h) => {
                let old = self.desktop();
                self.size = (w, h);
                self.menubar.width = self.menus_width();
                let d = self.desktop();
                // Windows keep their place and share of the desktop as it
                // grows or shrinks (zoomed ones fill it).
                for win in &mut self.windows {
                    let r = win.win.rect;
                    if old.w > 0 && old.h > 0 && !win.win.zoomed {
                        let sx = |v: i32| d.x + ((v - old.x) as i64 * d.w as i64 / old.w as i64) as i32;
                        let sy = |v: i32| d.y + ((v - old.y) as i64 * d.h as i64 / old.h as i64) as i32;
                        let (x0, y0, x1, y1) = (sx(r.x), sy(r.y), sx(r.right()), sy(r.bottom()));
                        win.win.rect = Rect::new(x0, y0, (x1 - x0).max(win.win.min_w), (y1 - y0).max(win.win.min_h));
                    }
                    win.win.fit(d);
                }
            }
            Event::Key(k) => self.key(k),
            Event::Mouse(m) => self.mouse(m),
            // (Taken by event(): they come back as Key::Tap.)
            Event::ModKey(..) | Event::ScrollTouch(_) => {}
            Event::Paste(s) => {
                if let Some(d) = self.top_dialog() {
                    let r = d.handle_paste(&s);
                    self.dialog_result(r);
                } else if self.shell.focus == Focus::Chat {
                    self.chat_box_paste(&s);
                } else if let Some(f) = self.focused_text_field() {
                    // (Search, Find, the palette, the commit message...)
                    f.insert_text(&s);
                } else if self.shell.focus == Focus::Editors && self.notebook_paste(&s) {
                } else if let Some(w) = self.active() {
                    match &mut w.term {
                        Some(t) => t.paste(&s),
                        None => w.ed.insert_text(&s),
                    }
                }
            }
            Event::Focus(_) => {}
        }
    }

    fn key(&mut self, k: KeyEvent) {
        if k.kind == KeyKind::Release {
            // (Let go: only a terminal in front wants to know, for programs
            // that asked kitty's keyboard protocol for it.)
            if self.dialog.is_none() && !self.menubar.is_open() {
                if let Some(t) = self.windows.last_mut().and_then(|w| w.term.as_mut()) {
                    t.handle_key(&k);
                }
            }
            return;
        }
        // The shortcuts editor has every key while it's open; the
        // notifications centre its own.
        if self.keys_editor_key(&k) || (self.dialog.is_none() && self.notes_key(&k)) {
            return;
        }
        // A modifier tapped alone: Right Shift a new line in the AI box,
        // Left Shift takes the grey AI suggestion; else nothing.
        if let Key::Tap(m) = k.key {
            self.tap_key(m);
            return;
        }
        // The quick fix menu, then the completion list take their keys
        // first; the rest type on.
        if self.dialog.is_none() && self.lsp_menu_key(&k) {
            return;
        }
        // (Peek's box: its list's keys, while the editor has the focus.)
        if self.dialog.is_none() && self.completion.is_none() && self.shell.focus == Focus::Editors && self.peek_key(&k) {
            return;
        }
        if let Some((popup, _, acts)) = &mut self.status_menu {
            match popup.handle_key(&k) {
                PopupResult::Accept(i) => {
                    let a = acts[i].clone();
                    self.status_menu = None;
                    self.status_choice(&a);
                }
                PopupResult::Close => self.status_menu = None,
                _ => {}
            }
            return;
        }
        if let Some((popup, _, cmds)) = &mut self.ed_menu {
            match popup.handle_key(&k) {
                PopupResult::Accept(i) => {
                    let c = cmds[i];
                    self.ed_menu = None;
                    self.run_command(c);
                }
                PopupResult::Close => self.ed_menu = None,
                _ => {}
            }
            return;
        }
        if let Some((popup, ids, _)) = &mut self.shell.tab_menu {
            match popup.handle_key(&k) {
                PopupResult::Accept(i) => {
                    let id = ids[i];
                    self.shell.tab_menu = None;
                    if let Some(i) = self.windows.iter().position(|w| w.win.id == id) {
                        let w = self.windows.remove(i);
                        self.windows.push(w);
                        self.renumber();
                    }
                }
                PopupResult::Close => self.shell.tab_menu = None,
                _ => {}
            }
            return;
        }
        if self.dialog.is_none() {
            if let Some(comp) = &mut self.completion {
                if comp.waiting.is_none() {
                    match comp.popup.handle_key(&k) {
                        PopupResult::Accept(i) => return self.accept_completion(i),
                        PopupResult::Close => {
                            self.completion = None;
                            return;
                        }
                        PopupResult::Consumed => return,
                        PopupResult::Ignored => {}
                    }
                } else if k.key == Key::Esc {
                    self.completion = None;
                    return;
                }
            }
        }
        let before = self.windows.last().map(|w| (w.win.id, w.ed.doc.version));
        self.key_inner(k);
        if self.dialog.is_none() && before.is_some_and(|b| self.windows.last().is_some_and(|w| w.win.id == b.0)) {
            self.lsp_after_key(&k);
        }
        if self.completion.is_some() {
            self.refilter_completion();
        }
        // A person typed in an editor: maybe suggest a completion soon.
        let after = self.windows.last().filter(|w| w.special.is_none() && w.term.is_none() && w.vim.is_none()).map(|w| (w.win.id, w.ed.doc.version));
        if self.tab_complete && !self.from_agent && after.is_some() && after != before {
            let (win, v) = after.unwrap();
            self.last_edit = Some((Instant::now(), win, v));
        } else if after != before {
            self.last_edit = None;
        }
    }

    /// A window you can see: on the desktop, or docked in a part that's
    /// shown with its tab current.
    fn window_showing(&self, w: &EdWin) -> bool {
        let Some(side) = w.dock else { return true };
        if self.editor_area_keys && self.windows.last().is_some_and(|l| l.win.id == w.win.id) {
            return false;
        }
        let id = self.term_split.get(&w.win.id).copied().unwrap_or(w.win.id);
        let p = self.shell.dock.part(side);
        p.visible && p.current() == Some(crate::dock::Tab::Pane(id))
    }

    /// The text field that has the keys, when one does: the palette's, the
    /// shortcuts editor's, the AI box, Find's, the inline AI prompt,
    /// Search's, the commit message, the Problems filter.
    fn focused_text_field(&mut self) -> Option<&mut dyn crate::views::TextEdit> {
        use crate::dock::Tab;
        if self.shell.palette.is_some() {
            return self.shell.palette.as_mut().map(|p| &mut p.input as &mut dyn crate::views::TextEdit);
        }
        if self.keys_ed.is_some() {
            return self.keys_ed.as_mut().map(|k| &mut k.input as &mut dyn crate::views::TextEdit);
        }
        match self.shell.focus {
            Focus::Chat => Some(&mut self.shell.chat_box),
            Focus::Find => Some(if self.find.in_replace { &mut self.find.replace } else { &mut self.find.query }),
            Focus::Inline => self.inline.as_mut().map(|i| &mut i.prompt as &mut dyn crate::views::TextEdit),
            Focus::View(Tab::Search) => Some(self.shell.search.field_mut()),
            Focus::View(Tab::Scm) if self.shell.scm.in_field => Some(&mut self.shell.scm.message),
            _ if self.shell.pfilter.in_field => Some(&mut self.shell.pfilter.input),
            _ => None,
        }
    }

    /// Copy, cut, paste and select all in whatever text field has the keys
    /// (Ctrl+C / X / V / A, Ctrl+Insert, Shift+Delete, Shift+Insert), and
    /// paste into a dialog's field. True when it was one of those.
    /// Reindent Lines (Vim's `=` for any keymap): the selected lines, else
    /// the whole file, indented as the language wants, as one edit.
    fn reindent_lines(&mut self) {
        let Some(w) = self.windows.last().filter(|w| w.term.is_none() && w.special.is_none()) else { return };
        let ed = &w.ed;
        let (l1, l2) = match ed.selection() {
            Some((a, b)) => (ed.doc.rope.char_to_line(a), ed.doc.rope.char_to_line(b.saturating_sub(1).max(a))),
            None => (0, ed.doc.len_lines().saturating_sub(1)),
        };
        let changed = self.reindent_range(l1, l2, true);
        self.say(if changed == 0 { "Already indented as it should be".to_string() } else { format!("Reindented {changed} line{}", if changed == 1 { "" } else { "s" }) });
    }

    #[cfg(test)]
    fn auto_close_off_for_test(&mut self) {
        self.prefs.auto_close = false;
    }

    /// The indent to reindent with: the file's own when it's indented
    /// cleanly (each indented line a multiple of the smallest indent, and
    /// lines stepping in a level at a time), else the settings' (Tab Size,
    /// Insert Spaces). A messy file (as an AI typed it) doesn't decide.
    fn reindent_unit(text: &str) -> String {
        let (size, spaces, _) = turbine_ui::editor::indentation();
        let default = if spaces { " ".repeat(size) } else { "\t".into() };
        let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).take(2000).collect();
        let tabs = lines.iter().filter(|l| l.starts_with('\t')).count();
        let spaced: Vec<usize> = lines.iter().map(|l| l.len() - l.trim_start_matches(' ').len()).collect();
        if tabs > spaced.iter().filter(|n| **n > 0).count() {
            return "\t".into();
        }
        let Some(unit) = spaced.iter().copied().filter(|n| *n > 0).min() else { return default };
        let indented = spaced.iter().filter(|n| **n > 0).count();
        let even = spaced.iter().filter(|n| **n > 0 && **n % unit == 0).count();
        let steps: Vec<usize> = spaced.windows(2).filter(|w| w[1] > w[0]).map(|w| w[1] - w[0]).collect();
        let level_steps = steps.iter().filter(|d| **d == unit).count();
        if indented >= 2 && (2..=8).contains(&unit) && even * 10 >= indented * 9 && level_steps * 10 >= steps.len() * 8 {
            " ".repeat(unit)
        } else {
            default
        }
    }

    /// Lines l1..=l2 of the front editor indented as its language wants, as
    /// one edit (`drop_selection`: the selection goes). How many changed.
    fn reindent_range(&mut self, l1: usize, l2: usize, drop_selection: bool) -> usize {
        let Some(w) = self.windows.last_mut().filter(|w| w.term.is_none() && w.special.is_none()) else { return 0 };
        let lang = w.lang.clone().unwrap_or_default();
        let ed = &mut w.ed;
        let last = ed.doc.len_lines().saturating_sub(1);
        let (l1, l2) = (l1.min(last), l2.min(last));
        let text = ed.doc.rope.to_string();
        let levels = turbine_syntax::reindent_levels(&lang, &text, l1, l2, Duration::from_millis(800));
        let unit = Self::reindent_unit(&text);
        let mut changed = 0;
        let mut out = String::new();
        for (k, lv) in levels.iter().enumerate() {
            let line = ed.doc.line(l1 + k);
            let new = match lv {
                Some(_) if line.trim().is_empty() => String::new(),
                Some(lv) => format!("{}{}", unit.repeat(*lv), line.trim_start()),
                None => line.to_string(),
            };
            changed += usize::from(new != line);
            if k > 0 {
                out.push('\n');
            }
            out.push_str(&new);
        }
        let a = ed.doc.rope.line_to_char(l1);
        let b = ed.doc.rope.line_to_char(l2) + ed.doc.line(l2).chars().count();
        if changed > 0 {
            // (The cursor keeps its place in its line's text.)
            let (cl, cc) = ed.cursor_line_col();
            let old_ws = ed.doc.line(cl).chars().take_while(|c| *c == ' ' || *c == '\t').count();
            let c = ed.cursor;
            ed.doc.replace(a, b, &out, c);
            let new_ws = ed.doc.line(cl).chars().take_while(|c| *c == ' ' || *c == '\t').count();
            let line_start = ed.doc.rope.line_to_char(cl.min(ed.doc.len_lines().saturating_sub(1)));
            let in_text = cc.saturating_sub(old_ws);
            let _ = cc;
            ed.cursor = (line_start + new_ws + in_text).min(ed.doc.rope.len_chars());
            if drop_selection {
                ed.anchor = None;
            }
        }
        changed
    }

    /// Enter at the end of a line you were writing: that line indented as
    /// the language wants first (a `}` typed at the wrong level steps back).
    fn reindent_on_enter(&mut self, k: &KeyEvent) {
        if !self.auto_reindent || !k.is(Key::Enter, Mods::NONE) || self.top_dialog().is_some() || self.menubar.is_open() || self.completion.is_some() || self.shell.focus != Focus::Editors {
            return;
        }
        let Some(w) = self.windows.last().filter(|w| w.term.is_none() && w.special.is_none() && w.lang.as_deref() != Some("make")) else { return };
        // (Vim: in Insert mode only.)
        if w.vim.as_ref().is_some_and(|s| s.vi.mode_name() != "INSERT") || (self.keymap == Keymap::Vim && w.vim.is_none()) {
            return;
        }
        if w.lang.is_none() || w.ed.selection().is_some() {
            return;
        }
        let (line, _) = w.ed.cursor_line_col();
        let text = w.ed.doc.line(line);
        let t = text.trim_start();
        // (Only a line that starts by closing a block: a } or end typed at
        // the wrong level. Others are being written in code not finished
        // yet, which the language can't place.)
        let first_word: String = t.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let closer = t.starts_with([')', ']', '}']) || (!first_word.is_empty() && w.ed.outdent_words.iter().any(|o| *o == first_word));
        if t.is_empty() || !closer {
            return;
        }
        // (Only when the code around it is whole: else it can't be placed.)
        let lang = w.lang.clone().unwrap_or_default();
        let whole = w.ed.doc.rope.to_string();
        if turbine_syntax::reindent_levels_whole(&lang, &whole, line, line, Duration::from_millis(200)).is_none() {
            return;
        }
        self.reindent_range(line, line, false);
    }

    /// Ctrl+`c` in the text field with the keys (the field menu's).
    pub(super) fn run_field_key(&mut self, c: char) {
        self.field_clipboard_key(&KeyEvent::new(Key::Char(c), Mods::CTRL));
    }

    fn field_clipboard_key(&mut self, k: &KeyEvent) -> bool {
        let ch = |c: char| k.mods.ctrl && !k.mods.alt && matches!(k.key, Key::Char(x) if x.eq_ignore_ascii_case(&c));
        let copy = ch('c') || k.is(Key::Insert, Mods::CTRL);
        let cut = ch('x') || k.is(Key::Delete, Mods::SHIFT);
        let paste = ch('v') || k.is(Key::Insert, Mods::SHIFT);
        let all = ch('a');
        if !(copy || cut || paste || all) {
            return false;
        }
        if self.top_dialog().is_some() {
            if !paste {
                return false;
            }
            let c = self.clipboard.clone();
            let r = self.top_dialog().unwrap().handle_paste(&c);
            self.dialog_result(r);
            return true;
        }
        if self.menubar.is_open() {
            return false;
        }
        let clip = self.clipboard.clone();
        let Some(f) = self.focused_text_field() else { return false };
        let mut out = None;
        if copy {
            out = f.selected_text();
        } else if cut {
            out = f.take_selection();
        } else if paste {
            f.insert_text(&clip);
        } else {
            f.select_all();
        }
        if let Some(t) = out.filter(|t| !t.is_empty()) {
            self.copy(t);
        }
        if self.shell.focus == Focus::Chat {
            self.chat_after_edit();
        }
        true
    }

    fn key_inner(&mut self, k: KeyEvent) {
        // (Esc on a tooltip's popup closes it.)
        if k.key == Key::Esc && k.kind != KeyKind::Release && self.dialog.is_none() && self.shell.focus == Focus::Editors && self.windows.last().is_some_and(|w| self.is_tip_window(w.win.id)) {
            let id = self.windows.last().map(|w| w.win.id);
            self.close_tip_windows(None);
            let _ = id;
            return;
        }
        if self.field_clipboard_key(&k) {
            return;
        }
        // (The line you're leaving with Enter: indented first.)
        self.reindent_on_enter(&k);
        // Ctrl+C (Ctrl+Insert) with text selected copies it, in any
        // keymap (Vim's too, as VS Code's Vim does); in a window you only
        // read (the chat's log, Help, Output, a page) Ctrl+A selects it all.
        if self.top_dialog().is_none() && !self.menubar.is_open() && self.shell.focus == Focus::Editors {
            let copy = k.is_ctrl('c') && !k.mods.shift || k.is(Key::Insert, Mods::CTRL);
            if let Some(w) = self.windows.last_mut().filter(|w| w.term.is_none()) {
                if copy {
                    if let Some(t) = w.ed.selected_text().filter(|t| !t.is_empty()) {
                        self.copy(t);
                        return;
                    }
                }
                if k.is_ctrl('a') && !k.mods.shift && (w.special.is_some() || w.ed.help_look) {
                    w.ed.anchor = Some(0);
                    w.ed.cursor = w.ed.doc.rope.len_chars();
                    return;
                }
            }
        }
        // (A window in front you can't see, as a terminal in a hidden panel
        // once the last file closed, doesn't get the keys: the one in front
        // that shows does, else Turbine's own keys (Ctrl+N...).)
        if self.windows.last().is_some_and(|w| !self.window_showing(w)) {
            if let Some(i) = self.windows.iter().rposition(|w| w.dock.is_none()) {
                let w = self.windows.remove(i);
                self.windows.push(w);
                self.renumber();
            }
        }
        if let Some(d) = self.top_dialog() {
            let r = d.handle_key(&k);
            self.dialog_result(r);
            return;
        }
        // Your keys (keybindings.json) before the built-in ones.
        if !self.menubar.is_open() && self.shell.palette.is_none() && self.chord_key(&k) {
            return;
        }
        // Emacs's keys, in an editor, before Turbine's own and the menus'.
        if !self.menubar.is_open() && self.shell.palette.is_none() && self.emacs_key(&k) {
            return;
        }
        // Layout keys, and keys for a side bar or panel view.
        if !self.menubar.is_open() && self.shell_key(&k) {
            return;
        }
        // A terminal gets every key except the few Turbine keeps: F10 (menus),
        // Alt+F3 (close) and Alt+0..9 (windows). Shells need Alt+letters.
        let reserved = k.is(Key::F(10), Mods::NONE)
            || k.is(Key::F(3), Mods::ALT)
            || (k.mods.alt && !k.mods.ctrl && matches!(k.key, Key::Char('0'..='9')));
        // A file manager takes every key but the menus' and windows'.
        if !self.menubar.is_open() && !reserved && !k.mods.alt {
            if let Some(id) = self.windows.last().map(|w| w.win.id).filter(|id| self.xtrees.contains_key(id)) {
                let out = self.xtrees.get_mut(&id).unwrap().key(&k);
                self.xtree_out(id, out);
                return;
            }
        }
        if !self.menubar.is_open() && !reserved && self.windows.last().is_some_and(|w| w.is_terminal() && self.window_showing(w)) {
            let from_agent = self.from_agent;
            let w = self.windows.last_mut().unwrap();
            let mut k = k;
            // Agents type literal text: their newline is a plain Enter here.
            if from_agent && k.key == Key::Enter {
                k.mods = Mods::NONE;
            }
            let t = w.term.as_mut().unwrap();
            // Copy and paste keys (Ctrl+C itself belongs to the program).
            let ch = |c: char| matches!(k.key, Key::Char(x) if x.eq_ignore_ascii_case(&c));
            let copy = (k.mods.ctrl && k.mods.shift && ch('c')) || k.is(Key::Insert, Mods::CTRL);
            let paste = (k.mods.ctrl && k.mods.shift && ch('v')) || k.is(Key::Insert, Mods::SHIFT);
            if copy {
                if let Some(s) = t.selected_text() {
                    self.copy(s);
                }
            } else if paste {
                let c = self.clipboard.clone();
                t.paste(&c);
            } else if k.mods.ctrl && k.mods.shift && !k.mods.alt && ch('f') {
                // (Find in the scrollback: the shell keeps Ctrl+F.)
                t.open_find();
            } else {
                t.handle_key(&k);
            }
            return;
        }
        match self.menubar.handle_key(&k) {
            MenuResult::Command(c) => return self.run_command(&c),
            MenuResult::Consumed => return,
            MenuResult::Ignored => {}
        }
        // A notebook's cells have the keys.
        if self.shell.focus == Focus::Editors && self.notebook_key(&k) {
            return;
        }
        // A Markdown or data file's Preview or Tree has the keys (and Alt+Z).
        if self.shell.focus == Focus::Editors && self.docview_key(&k) {
            return;
        }
        // Vim gets every key but the F-keys and Alt chords (menus).
        let vim_on = self.keymap == Keymap::Vim && self.windows.last().is_some_and(|w| !w.is_terminal());
        // (Vim's keys for the editor around the text: scrolling, folds, the
        // language server, editors, jumps, comments.)
        if vim_on && self.vim_host_key(&k) {
            return;
        }
        if vim_on && !matches!(k.key, Key::F(_)) && !k.mods.alt {
            // (vi's clipboard is Turbine's, and so the desktop's: a yank
            // copies, p pastes what was copied anywhere.)
            let put: std::rc::Rc<std::cell::RefCell<Option<String>>> = Default::default();
            let have = self.clipboard.clone();
            let w = self.windows.last_mut().unwrap();
            // (The Immediate window's first key: typing, at its end - in
            // normal mode "watch x" lost its first letters as commands.)
            if w.vim.is_none() && w.special == Some("immediate") {
                let mut v = vim::attach(&mut w.ed);
                vim::key(&mut w.ed, &mut v, &KeyEvent::plain(Key::Char('G')));
                vim::key(&mut w.ed, &mut v, &KeyEvent::plain(Key::Char('A')));
                w.vim = Some(v);
            }
            let session = w.vim.get_or_insert_with(Session::new);
            let p2 = put.clone();
            session.vi.clip_set = Some(Box::new(move |s: &str| *p2.borrow_mut() = Some(s.to_string())));
            session.vi.clip_get = Some(Box::new(move || Some(have.clone())));
            // (`=` reindents as the file's language wants, with the file's
            // own indent when it's clean.)
            let lang = w.lang.clone().unwrap_or_default();
            let unit = Self::reindent_unit(&w.ed.doc.rope.to_string());
            session.indent = if unit == "\t" {
                turbine_vi::text::Indent { mode: turbine_vi::text::IndentMode::Tabs, size: turbine_ui::editor::tab_width() }
            } else {
                turbine_vi::text::Indent { mode: turbine_vi::text::IndentMode::Spaces, size: unit.len() }
            };
            session.ex.line_comment = w.ed.line_comment.clone().or_else(|| turbine_syntax::line_comment(&lang).map(str::to_string));
            session.ex.reindent = Some(std::rc::Rc::new(move |t: &str, a: usize, b: usize| turbine_syntax::reindent_levels(&lang, t, a, b, Duration::from_millis(800))));
            let out = vim::key(&mut w.ed, session, &k);
            session.vi.clip_set = None;
            session.vi.clip_get = None;
            if let Some(text) = put.borrow_mut().take() {
                self.copy(text);
            }
            match out {
                VimOut::Handled => return,
                VimOut::Actions(a) => return self.vim_actions(a),
                VimOut::Window(c) => return self.vim_window(c),
                VimOut::NotMine => {}
            }
        }
        // VS Code's keys first, in its keymap (Some(""): a DOS key VS Code
        // doesn't have, kept from doing the DOS thing).
        if self.keymap == Keymap::VsCode {
            if let Some(c) = self.vscode_key(&k) {
                if !c.is_empty() {
                    self.run_command(c);
                }
                return;
            }
        }
        let shortcut = if k.mods.ctrl && k.mods.shift && !k.mods.alt && matches!(k.key, Key::Char('v' | 'V')) {
            Some("view.preview")
        } else if (k.mods.ctrl && k.mods.shift && !k.mods.alt && matches!(k.key, Key::Char('i' | 'I'))) || (k.mods.shift && k.mods.alt && !k.mods.ctrl && matches!(k.key, Key::Char('f' | 'F'))) {
            Some("edit.format")
        } else if k.is_ctrl('i') && k.key != Key::Tab {
            Some("ai.agent")
        } else if k.is_ctrl('l') {
            Some("ai.chat")
        } else if k.is(Key::Char(' '), Mods::CTRL) {
            Some("lsp.complete")
        } else if k.is(Key::Char(' '), Mods { ctrl: true, shift: true, ..Mods::NONE }) {
            Some("lsp.signature")
        } else if k.is_ctrl('.') {
            Some("edit.quick_fix")
        } else if k.is_alt('z') {
            Some("view.wrap")
        } else if k.mods.ctrl && k.mods.alt && !k.mods.shift && matches!(k.key, Key::Char('f' | 'F')) {
            Some("tools.file_manager")
        } else if k.is(Key::Left, Mods::ALT) && self.windows.last().is_some_and(|w| w.term.is_none()) {
            Some("go.back")
        } else if k.is(Key::Right, Mods::ALT) && self.windows.last().is_some_and(|w| w.term.is_none()) {
            Some("go.forward")
        } else if k.is(Key::PageDown, Mods::ALT) {
            Some("go.next_def")
        } else if k.is(Key::PageUp, Mods::ALT) {
            Some("go.prev_def")
        } else if k.is(Key::F(12), Mods::ALT) {
            Some("go.peek_definition")
        } else if k.is(Key::F(12), Mods { shift: true, alt: true, ..Mods::NONE }) {
            Some("go.find_all_references")
        } else if k.is(Key::F(12), Mods { ctrl: true, shift: true, ..Mods::NONE }) {
            Some("go.peek_implementation")
        } else if k.mods.shift && k.mods.alt && !k.mods.ctrl && k.kind != KeyKind::Release && matches!(k.key, Key::Char('h' | 'H')) {
            Some("go.calls_in")
        } else if k.is(Key::F(12), Mods::NONE) {
            Some("go.definition")
        } else if k.is(Key::F(12), Mods::SHIFT) {
            Some("go.references")
        } else if k.is(Key::F(12), Mods::CTRL) {
            Some("go.implementation")
        } else if k.is(Key::F(11), Mods::NONE) {
            Some("view.full_screen")
        } else if k.is(Key::F(5), Mods { ctrl: true, shift: true, ..Mods::NONE }) {
            Some("run.restart")
        } else if k.is(Key::F(5), Mods::ALT) {
            Some("go.next_change")
        } else if k.is(Key::F(5), Mods { shift: true, alt: true, ..Mods::NONE }) {
            Some("go.prev_change")
        } else if k.is(Key::F(2), Mods::SHIFT) {
            Some("edit.rename")
        } else if k.is(Key::F(1), Mods::CTRL) {
            Some("help.topic")
        } else if k.is(Key::F(9), Mods::CTRL) {
            Some("run.run")
        } else if k.is(Key::F(9), Mods::NONE) {
            Some("build.make")
        } else if k.is(Key::F(9), Mods::ALT) {
            Some("build.compile")
        } else if k.is(Key::F(5), Mods::CTRL) {
            Some("run.without_debug")
        } else if k.mods.ctrl && k.mods.shift && !k.mods.alt && matches!(k.key, Key::Char('b' | 'B')) {
            Some("terminal.build")
        } else if k.is(Key::F(7), Mods::CTRL) {
            Some("run.watch")
        } else if k.is(Key::F(4), Mods::CTRL) {
            Some("run.evaluate")
        } else if k.is(Key::F(8), Mods { ctrl: true, shift: true, ..Mods::NONE }) {
            Some("run.bp_condition")
        } else if k.mods.ctrl && k.mods.shift && !k.mods.alt && matches!(k.key, Key::Char('y' | 'Y')) {
            Some("run.immediate")
        } else if k.is(Key::F(7), Mods::NONE) {
            Some("run.step_into")
        } else if k.is(Key::F(8), Mods::NONE) && self.debug.is_some() {
            Some("run.step_over")
        } else if k.is(Key::F(4), Mods::NONE) {
            Some("run.to_cursor")
        } else if k.is(Key::F(2), Mods::CTRL) {
            Some("run.reset")
        } else if k.is(Key::F(8), Mods::CTRL) {
            Some("run.breakpoint")
        } else if k.is(Key::F(3), Mods::CTRL) {
            Some("run.stack")
        } else if k.is(Key::F(8), Mods::NONE) || k.is(Key::F(8), Mods::ALT) {
            Some("go.next_problem")
        } else if k.is(Key::F(8), Mods::SHIFT) || k.is(Key::F(7), Mods::ALT) {
            Some("go.prev_problem")
        } else if k.is(Key::Char('`'), Mods::CTRL) {
            Some("view.terminal")
        } else if k.is(Key::Char('`'), Mods::CTRL.with_shift()) || k.is(Key::Char('~'), Mods::CTRL.with_shift()) {
            // (Shift+` is '`' with Shift from kitty's keys and the web, '~' from Qt.)
            Some("terminal.new")
        } else if k.is(Key::F(6), Mods::SHIFT) {
            Some("window.prev")
        } else if k.is_alt('0') {
            Some("window.list")
        } else if k.is_ctrl('n') {
            Some("file.new")
        } else if k.is(Key::F(3), Mods::NONE) || k.is_ctrl('o') {
            Some("file.open")
        } else if k.is(Key::F(2), Mods::NONE) || k.is_ctrl('s') {
            Some("file.save")
        } else if k.is_alt('x') || k.is_ctrl('q') {
            Some("app.quit")
        } else if k.is(Key::F(6), Mods::NONE) {
            Some("window.next")
        } else if k.is(Key::F(5), Mods::NONE) {
            Some("window.zoom")
        } else if k.is(Key::F(3), Mods::ALT) || k.is_ctrl('w') {
            Some("window.close")
        } else if k.is(Key::F(1), Mods::ALT) && self.windows.last().is_some_and(|w| matches!(w.special, Some("help" | "preview"))) {
            Some("help.back")
        } else if k.is(Key::F(1), Mods::NONE) {
            Some("help.contents")
        } else if k.is(Key::F(1), Mods::SHIFT) {
            Some("help.index")
        } else if k.is_ctrl('g') {
            Some("search.goto")
        } else {
            None
        };
        if let Some(c) = shortcut {
            return self.run_command(c);
        }
        if k.mods.alt && !k.mods.ctrl {
            if let Key::Char(c @ '1'..='9') = k.key {
                let n = c as usize - '1' as usize;
                if n < self.windows.len() {
                    let w = self.windows.remove(n);
                    self.windows.push(w);
                    self.renumber();
                }
                return;
            }
        }
        if self.image_key(&k) {
            return;
        }
        // The Immediate window runs its lines.
        if self.immediate_key(&k) {
            return;
        }
        // Enter on a rendered page's link follows it.
        if k.key == Key::Enter && k.mods == Mods::NONE && self.windows.last().is_some_and(|w| matches!(w.special, Some("help" | "preview"))) && self.follow_link() {
            return;
        }
        // A diff's or a history's keys (s, n, p, Enter).
        if self.windows.last().is_some_and(|w| matches!(w.special, Some("help" | "preview"))) && self.page_key(&k) {
            return;
        }
        // Help, Debug and Output windows are read-only: only moving around.
        if self.windows.last().is_some_and(|w| w.special.is_some() && w.special != Some("immediate")) {
            let editing = matches!(k.key, Key::Char(_) | Key::Enter | Key::Backspace | Key::Delete | Key::Tab)
                && !(k.mods.ctrl && matches!(k.key, Key::Char('c' | 'C' | 'a' | 'A')));
            if editing {
                return;
            }
        }
        // In vim, only paging keys vim doesn't take reach the editor.
        if vim_on && !matches!(k.key, Key::PageUp | Key::PageDown) {
            return;
        }
        // (Tab after an Emmet abbreviation: expanded.)
        if k.is(Key::Tab, Mods::NONE) && self.shell.focus == Focus::Editors && self.emmet_expand(false) {
            return;
        }
        let before = self.clipboard.clone();
        let mut clip = std::mem::take(&mut self.clipboard);
        if let Some(w) = self.windows.last_mut() {
            w.ed.handle_key(&k, &mut clip);
        }
        if clip != before {
            self.copy(clip);
        } else {
            self.clipboard = clip;
        }
    }

    /// What vim's ex commands ask of Turbine: files and windows.
    fn vim_actions(&mut self, actions: Vec<ExAction>) {
        let mut split: Option<bool> = None;
        for a in actions {
            match a {
                ExAction::Write(p, _) => {
                    if p.is_empty() {
                        self.save(false);
                    } else if let Some(w) = self.windows.last_mut() {
                        let path = PathBuf::from(&p);
                        let msg = match w.ed.doc.save_as(&path) {
                            Ok(()) => {
                                w.win.title = path.display().to_string();
                                format!("\"{}\" written", path.display())
                            }
                            Err(e) => format!("E212: Can't open file for writing: {e}"),
                        };
                        self.say(msg);
                    }
                }
                ExAction::WriteAll(_) => {
                    let mut n = 0;
                    for w in &mut self.windows {
                        if w.ed.doc.dirty && w.ed.doc.path.is_some() && w.ed.doc.save().is_ok() {
                            n += 1;
                        }
                    }
                    self.say(format!("{n} file(s) written"));
                }
                ExAction::Quit(bang) => {
                    let Some(w) = self.windows.last_mut() else { continue };
                    if w.ed.doc.dirty && !bang {
                        self.say("E37: No write since last change (add ! to override)");
                        return;
                    }
                    self.windows.pop();
                    self.renumber();
                    if self.windows.is_empty() {
                        self.quit = true;
                    }
                }
                ExAction::QuitAll(bang) => {
                    if !bang && self.windows.iter().any(|w| w.ed.doc.dirty) {
                        self.say("E37: No write since last change (add ! to override)");
                        return;
                    }
                    self.quit = true;
                }
                ExAction::EditFile(p, bang) => {
                    if let Some(vertical) = split.take() {
                        self.open_path(Path::new(&p));
                        self.arrange_split(vertical);
                        continue;
                    }
                    let Some(w) = self.windows.last_mut() else { continue };
                    if w.ed.doc.dirty && !bang {
                        self.say("E37: No write since last change (add ! to override)");
                        return;
                    }
                    let path = if p.is_empty() { w.ed.doc.path.clone() } else { Some(PathBuf::from(&p)) };
                    let Some(path) = path else {
                        self.say("E32: No file name");
                        return;
                    };
                    let doc = if turbine_host::fs::exists(&path) {
                        match Document::open(&path) {
                            Ok(d) => d,
                            Err(e) => {
                                self.say(format!("Can't open {}: {e}", path.display()));
                                return;
                            }
                        }
                    } else {
                        let mut d = Document::new();
                        d.path = Some(path.clone());
                        d
                    };
                    let msg = format!("\"{}\" {} lines, {}", path.display(), doc.len_lines(), doc.encoding.name());
                    w.win.title = path.display().to_string();
                    w.ed = EditorView::new(doc);
                    if let Some(old) = w.vim.take() {
                        drop(old);
                        w.vim = Some(vim::attach(&mut w.ed));
                    }
                    self.say(msg);
                }
                ExAction::Window(c) => match c.as_str() {
                    "split" | "vsplit" => split = Some(c == "vsplit"),
                    "new" | "vnew" => {
                        self.new_window(Document::new());
                        self.arrange_split(c == "vnew");
                    }
                    // (A new file; the one shown stays open, as Vim's buffer does.)
                    "enew" => self.new_window(Document::new()),
                    "only" => {
                        let n = self.windows.len();
                        let mut kept = 0;
                        let mut i = 0;
                        self.windows.retain(|w| {
                            i += 1;
                            let keep = i == n || w.ed.doc.dirty;
                            if keep && i != n {
                                kept += 1;
                            }
                            keep
                        });
                        self.renumber();
                        let desk = self.desktop();
                        if let Some(w) = self.windows.last_mut() {
                            if !w.win.zoomed {
                                w.win.toggle_zoom(desk);
                            }
                        }
                        if kept > 0 {
                            self.say("E445: Other window contains changes");
                        }
                    }
                    "bnext" => self.run_command("window.next"),
                    "bprev" => self.run_command("window.prev"),
                    _ => {}
                },
                ExAction::Host(name, arg, bang) => self.vim_host_ex(&name, arg.trim(), bang),
                ExAction::Shell { kind, cmd, l1, l2, input } => self.vim_shell(kind, cmd, l1, l2, input),
                ExAction::SetOption(name, value) => {
                    let on = value != "false" && value != "0";
                    match name.as_str() {
                        "number" | "nu" => {
                            if let Some(w) = self.windows.last_mut() {
                                w.ed.line_numbers = on;
                            }
                        }
                        "rightleft" | "rl" => {
                            if let Some(w) = self.windows.last_mut() {
                                w.ed.base_rtl = if on { Some(true) } else { None };
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        // (:sp / :vs with no file: this one again, in a group below / beside.)
        if let Some(vertical) = split {
            self.split_editor(vertical, false);
        }
        self.sync_menu_checks();
    }

    /// Ctrl-W commands.
    fn vim_window(&mut self, c: &str) {
        match c {
            "next" => self.run_command("window.next"),
            "prev" => self.run_command("window.prev"),
            "close" => self.vim_actions(vec![ExAction::Quit(false)]),
            "only" => self.vim_actions(vec![ExAction::Window("only".into())]),
            "new" => self.vim_actions(vec![ExAction::Window("new".into())]),
            "split" => self.split_editor(false, false),
            "vsplit" => self.split_editor(true, false),
            dir => self.focus_direction(dir),
        }
    }

    /// Focus the nearest window to the left/right/above/below.
    fn focus_direction(&mut self, dir: &str) {
        let Some(cur) = self.windows.last().map(|w| w.win.rect.center()) else { return };
        let best = self
            .windows
            .iter()
            .enumerate()
            .filter_map(|(i, w)| {
                let c = w.win.rect.center();
                let (dx, dy) = (c.x - cur.x, c.y - cur.y);
                let ok = match dir {
                    "left" => dx < 0,
                    "right" => dx > 0,
                    "up" => dy < 0,
                    "down" => dy > 0,
                    _ => false,
                };
                ok.then_some((i, dx.abs() + dy.abs() * 2))
            })
            .min_by_key(|&(_, d)| d);
        if let Some((i, _)) = best {
            let w = self.windows.remove(i);
            self.windows.push(w);
            self.renumber();
        }
    }

    /// Put the two top windows side by side (vertical) or stacked.
    fn arrange_split(&mut self, vertical: bool) {
        let n = self.windows.len();
        if n < 2 {
            return;
        }
        let d = self.desktop();
        let (a, b) = if vertical {
            let half = d.w / 2;
            (Rect::new(d.x, d.y, half, d.h), Rect::new(d.x + half, d.y, d.w - half, d.h))
        } else {
            let half = d.h / 2;
            (Rect::new(d.x, d.y, d.w, half), Rect::new(d.x, d.y + half, d.w, d.h - half))
        };
        self.windows[n - 2].win.zoomed = false;
        self.windows[n - 2].win.rect = a;
        self.windows[n - 1].win.zoomed = false;
        self.windows[n - 1].win.rect = b;
    }

    fn mouse(&mut self, m: MouseEvent) {
        // (Overlay scroll bars show while the mouse is over their view.)
        turbine_ui::frame::set_pointer(Some((m.pos.x, m.pos.y)));
        // The AI box's @ list, over everything: its clicks, wheel, hover;
        // then the box's own text (selecting, its menu).
        if self.dialog.is_none() && (self.chat_popup_mouse(&m) || self.chat_box_mouse(&m)) {
            return;
        }
        // (A click anywhere but a tooltip's popup closes it, as Eclipse's.)
        if matches!(m.kind, MouseKind::Down(_)) && self.dialog.is_none() {
            let on = self.windows.iter().rev().find(|w| w.dock.is_none() && w.win.rect.contains(m.pos)).map(|w| w.win.id).filter(|id| self.is_tip_window(*id));
            self.close_tip_windows(on);
        }
        if matches!(m.kind, MouseKind::Down(Button::Left)) {
            self.page_press = self.dialog.is_none();
        }
        // (A release whose press was the page's: not one that pressed a
        // dialog's Cancel, which would follow the link that opened it again.)
        let click = matches!(m.kind, MouseKind::Up(Button::Left)) && self.dialog.is_none() && std::mem::take(&mut self.page_press);
        self.mouse_inner(m);
        // A click on a rendered page's link follows it.
        if click && self.windows.last().is_some_and(|w| matches!(w.special, Some("help" | "preview")) && w.ed.selection().is_none()) {
            self.follow_link();
        }
    }

    fn mouse_inner(&mut self, m: MouseEvent) {
        let screen = self.screen();
        let desk = self.desktop();
        if self.keys_editor_mouse(&m) || self.notes_mouse(&m) || (self.dialog.is_none() && self.merge_mouse(&m)) {
            return;
        }
        if self.dialog.is_none() && self.lspx.menu.is_some() && self.lsp_menu_mouse(&m) {
            return;
        }
        if self.dialog.is_none() && self.peek_mouse(&m) {
            return;
        }
        if let Some((popup, _, acts)) = &mut self.status_menu {
            match popup.handle_mouse(&m) {
                PopupResult::Accept(i) => {
                    let a = acts[i].clone();
                    self.status_menu = None;
                    self.status_choice(&a);
                }
                PopupResult::Close => self.status_menu = None,
                PopupResult::Ignored if matches!(m.kind, MouseKind::Down(_)) => self.status_menu = None,
                _ => {}
            }
            return;
        }
        // The editor's right-click menu.
        if let Some((popup, _, cmds)) = &mut self.ed_menu {
            match popup.handle_mouse(&m) {
                PopupResult::Accept(i) => {
                    let c = cmds[i];
                    self.ed_menu = None;
                    self.run_command(c);
                }
                PopupResult::Close => self.ed_menu = None,
                PopupResult::Ignored if matches!(m.kind, MouseKind::Down(_)) => self.ed_menu = None,
                _ => {}
            }
            return;
        }
        if self.dialog.is_none() && matches!(m.kind, MouseKind::Down(Button::Right)) && (self.chat_log_menu_open(m.pos) || self.ed_menu_open(m.pos) || self.term_menu_open(m.pos)) {
            return;
        }
        if let Some((popup, ids, _)) = &mut self.shell.tab_menu {
            match popup.handle_mouse(&m) {
                PopupResult::Accept(i) => {
                    let id = ids[i];
                    self.shell.tab_menu = None;
                    if let Some(i) = self.windows.iter().position(|w| w.win.id == id) {
                        let w = self.windows.remove(i);
                        self.windows.push(w);
                        self.renumber();
                    }
                }
                PopupResult::Close => self.shell.tab_menu = None,
                PopupResult::Consumed => {}
                PopupResult::Ignored => {
                    if matches!(m.kind, MouseKind::Down(_)) {
                        self.shell.tab_menu = None;
                    }
                }
            }
            return;
        }
        if self.dialog.is_none() {
            if let Some(comp) = &mut self.completion {
                match comp.popup.handle_mouse(&m) {
                    PopupResult::Accept(i) => return self.accept_completion(i),
                    PopupResult::Close => self.completion = None,
                    PopupResult::Consumed => return,
                    PopupResult::Ignored => {}
                }
            }
        }
        if let Some(d) = self.top_dialog() {
            let r = d.handle_mouse(&m);
            self.dialog_result(r);
            return;
        }
        // The top row: ← →, the command center, the toggles, the window's
        // buttons and its free space (the menus' titles are the menu bar's).
        if self.top_mouse(&m) {
            return;
        }
        match self.menubar.handle_mouse(&m, screen) {
            MenuResult::Command(c) => return self.run_command(&c),
            MenuResult::Consumed => return,
            MenuResult::Ignored => {}
        }
        // A file manager under the pointer.
        if let Some(id) = self.windows.iter().rev().find(|w| self.xtrees.contains_key(&w.win.id) && w.win.rect.contains(m.pos)).map(|w| w.win.id) {
            if matches!(m.kind, MouseKind::Down(_)) && self.windows.last().is_some_and(|w| w.win.id != id) {
                if let Some(i) = self.windows.iter().position(|w| w.win.id == id) {
                    let w = self.windows.remove(i);
                    self.windows.push(w);
                    self.renumber();
                }
            }
            let out = self.xtrees.get_mut(&id).unwrap().mouse(&m);
            self.xtree_out(id, out);
            return;
        }
        if let Some((i, horizontal, grab)) = self.scroll_drag {
            match m.kind {
                MouseKind::Drag(Button::Left) if i < self.windows.len() => {
                    let skip = self.hbar_skip();
                    let inside = self.hbar_inside(i);
                    self.bar_at(i, |w| bar_drag(w, horizontal, inside, skip, m.pos, grab));
                }
                MouseKind::Drag(_) => {}
                _ => self.scroll_drag = None,
            }
            return;
        }
        if self.shell_mouse(&m) || self.find_mouse(&m) || (self.dialog.is_none() && (self.notebook_mouse(&m) || self.docview_mouse(&m))) {
            return;
        }
        if let Some(i) = self.dragging {
            match m.kind {
                MouseKind::Drag(Button::Left) => self.windows[i].win.drag_to(m.pos, desk),
                _ => {
                    self.windows[i].win.end_drag();
                    self.dragging = None;
                }
            }
            return;
        }
        if let Some(i) = self.selecting {
            let done = !matches!(m.kind, MouseKind::Drag(_) | MouseKind::Moved);
            if i < self.windows.len() {
                if let Some(t) = &mut self.windows[i].term {
                    t.handle_mouse(&m);
                    // Copy on select, as X terminals do.
                    if done {
                        if let Some(s) = t.selected_text() {
                            self.copy(s);
                        }
                    }
                } else {
                    self.windows[i].ed.handle_mouse(&m);
                }
            }
            if done {
                self.selecting = None;
            }
            return;
        }
        // Other buttons and motion over the active terminal go to it (programs
        // that track the mouse, and middle-click paste).
        if let Some(w) = self.windows.last_mut() {
            if let Some(t) = &mut w.term {
                let inside = w.win.inner().contains(m.pos);
                let other = matches!(m.kind, MouseKind::Down(Button::Right | Button::Middle) | MouseKind::Up(_) | MouseKind::Moved);
                if inside && other {
                    if t.handle_mouse(&m) == MouseOutcome::PasteRequest {
                        let c = self.clipboard.clone();
                        t.paste(&c);
                    }
                    return;
                }
            }
        }
        if m.pos.y == self.size.1 - 1 && self.status_rows() > 0 {
            if let MouseKind::Down(Button::Left) = m.kind {
                if let Some(c) = self.status.hit(m.pos, self.size.1 - 1) {
                    // (The file's items open a list right above them.)
                    if self.status_menu_open(&c, m.pos) {
                        return;
                    }
                    self.run_command(&c);
                }
            }
            return;
        }
        let Some(i) = self.windows.iter().rposition(|w| w.win.rect.contains(m.pos)) else { return };
        match m.kind {
            MouseKind::Down(Button::Left) => {
                if i != self.windows.len() - 1 {
                    let w = self.windows.remove(i);
                    self.windows.push(w);
                    self.renumber();
                }
                let i = self.windows.len() - 1;
                let double = self.last_click.is_some_and(|(p, t)| p == m.pos && t.elapsed() < Duration::from_millis(400));
                self.last_click = Some((m.pos, Instant::now()));
                let on_inside_bar = self.windows[i].term.is_none() && self.hbar_inside(i) && m.pos.y == self.windows[i].ed.area().bottom() - 1;
                let on_inside_vbar = {
                    let w = &self.windows[i];
                    let r = w.win.rect;
                    w.ed.vbar_inside && m.pos.x == r.right() - 2 && m.pos.y > r.y && m.pos.y < r.bottom() - 1
                };
                let skip = if self.theme.style.window_numbers && self.windows[i].win.rect.w > 20 { 13 } else { 2 };
                let w = &mut self.windows[i];
                // (A docked window's frame belongs to its part: no moving,
                // resizing, closing or zooming it from there.)
                let hit = match w.win.hit(m.pos) {
                    h @ (Hit::Inside | Hit::VScroll) => h,
                    _ if w.dock.is_some() => Hit::None,
                    h => h,
                };
                match hit {
                    Hit::Close => self.run_command("window.close"),
                    Hit::Zoom => w.win.toggle_zoom(desk),
                    Hit::Title if double => w.win.toggle_zoom(desk),
                    h @ (Hit::Title | Hit::Left | Hit::Right | Hit::Bottom | Hit::BottomLeft | Hit::BottomRight) => {
                        if w.win.begin_drag(h, m.pos) {
                            self.dragging = Some(i);
                        }
                    }
                    Hit::VScroll | Hit::HScroll if w.term.is_none() || hit == Hit::VScroll => {
                        let horizontal = hit == Hit::HScroll;
                        if let Some(grab) = self.bar_at(i, |w| bar_press(w, horizontal, false, skip, m.pos)) {
                            self.scroll_drag = Some((i, horizontal, grab));
                        }
                    }
                    // The up-down bar a column in (the right side bar beside it).
                    Hit::Inside if on_inside_vbar => {
                        if let Some(grab) = self.bar_at(i, |w| bar_press(w, false, true, skip, m.pos)) {
                            self.scroll_drag = Some((i, false, grab));
                        }
                    }
                    // The sideways bar over the last row (the panel under it).
                    Hit::Inside if on_inside_bar => {
                        if let Some(grab) = self.bar_at(i, |w| bar_press(w, true, true, skip, m.pos)) {
                            self.scroll_drag = Some((i, true, grab));
                        }
                    }
                    Hit::Inside if w.term.is_some() => {
                        let t = w.term.as_mut().unwrap();
                        let out = t.handle_mouse(&m);
                        if out == MouseOutcome::Selection || out == MouseOutcome::Reported {
                            self.selecting = Some(i);
                        }
                    }
                    Hit::Inside => {
                        if w.ed.handle_mouse(&m) {
                            self.selecting = Some(i);
                        }
                    }
                    _ => {}
                }
            }
            MouseKind::ScrollUp | MouseKind::ScrollDown | MouseKind::ScrollLeft | MouseKind::ScrollRight => {
                let w = &mut self.windows[i];
                let mut m2 = m;
                m2.pos = w.win.inner().center();
                match &mut w.term {
                    Some(t) => {
                        // At the pointer: programs that track the mouse want where.
                        t.handle_mouse(&m);
                    }
                    None => {
                        w.ed.handle_mouse(&m2);
                    }
                }
            }
            _ => {}
        }
    }

    // ----- automation -------------------------------------------------------

    pub fn tree(&self) -> Node {
        let screen = self.screen();
        let mut root = Node::new("workbench", "application", "Turbine", screen);
        let mut bar = Node::new("menubar", "menubar", "Menu", Rect::new(0, 0, screen.w, 1));
        let titles = self.menubar.title_rects();
        for (i, m) in self.menubar.menus.iter().enumerate() {
            let key = m.plain_title().to_lowercase();
            let mut mn = Node::new(format!("menu.{key}"), "menu", m.plain_title(), titles[i]);
            if self.menubar.open == Some(i) {
                mn.focused = true;
                for (j, it) in m.items.iter().enumerate() {
                    if it.is_separator() {
                        continue;
                    }
                    let mut n = Node::new(
                        format!("menuitem.{}", it.command),
                        "menuitem",
                        it.plain_label(),
                        self.menubar.item_rect(i, j, screen),
                    )
                    .enabled(it.enabled);
                    if let Some(c) = it.checked {
                        n = n.value(if c { "checked" } else { "unchecked" });
                    }
                    mn = mn.child(n);
                }
                // (An open submenu's items, beside it.)
                if let Some(parent) = m.items.get(self.menubar.item_sel).filter(|_| self.menubar.sub_open) {
                    for (j, it) in parent.submenu.iter().enumerate() {
                        if it.is_separator() {
                            continue;
                        }
                        let Some(r) = self.menubar.sub_item_rect(j, screen) else { continue };
                        let mut n = Node::new(format!("menuitem.{}", it.command), "menuitem", it.plain_label(), r).enabled(it.enabled);
                        if let Some(c) = it.checked {
                            n = n.value(if c { "checked" } else { "unchecked" });
                        }
                        mn = mn.child(n);
                    }
                }
            }
            bar = bar.child(mn);
        }
        for it in self.top_items() {
            let id = if it.action.starts_with("view.") { format!("layout.{}", it.action) } else { format!("top.{}", it.action) };
            let mut n = Node::new(id, "button", it.name, it.rect).tip(it.name);
            if it.action.starts_with("view.") {
                n = n.value(if it.on { "on" } else { "off" });
            }
            bar = bar.child(n);
        }
        root = root.child(bar);
        let top = self.windows.len().saturating_sub(1);
        for (i, w) in self.windows.iter().enumerate() {
            let id = w.win.id;
            let (line, col) = w.ed.cursor_line_col();
            let mut wn = Node::new(format!("window.{id}"), "window", w.win.title.clone(), w.win.rect)
                .focused(i == top && self.dialog.is_none());
            wn = wn.child(Node::new(format!("window.{id}.close"), "button", "Close", w.win.close_rect()));
            wn = wn.child(Node::new(format!("window.{id}.zoom"), "button", "Zoom", w.win.zoom_rect()));
            if w.term.is_some() {
                let tn = Node::new(format!("terminal.{id}"), "terminal", w.win.title.clone(), w.win.inner())
                    .focused(i == top && self.dialog.is_none())
                    .value(w.term_text.clone());
                wn = wn.child(tn);
                root = root.child(wn);
                continue;
            }
            let mut ed = Node::new(format!("editor.{id}"), "editor", w.name(), w.win.inner())
                .focused(i == top && self.dialog.is_none())
                .value(format!(
                    "line {} col {} of {} lines{}",
                    line + 1,
                    col + 1,
                    w.ed.doc.len_lines(),
                    if w.ed.doc.dirty { ", modified" } else { "" }
                ));
            if let Some(v) = &w.vim {
                ed.value = Some(format!("{}, vim {}", ed.value.unwrap_or_default(), v.vi.mode_name()));
            }
            ed.enabled = true;
            wn = wn.child(ed);
            root = root.child(wn);
        }
        root = self.shell_nodes(root);
        root = self.find_nodes(root);
        root = self.ex_nodes(root);
        root = self.inline_nodes(root);
        root = self.lsp_more_nodes(root);
        root = self.docview_nodes(root);
        if let Some(d) = &self.dialog {
            root = root.child(d.automation_node());
        }
        if let Some(q) = &self.overwrite_q {
            root = root.child(q.automation_node());
        }
        if let Some(comp) = self.completion.as_ref().filter(|c| !c.popup.items.is_empty()) {
            let mut list = Node::new("completion", "list", "Completions", comp.popup.rect()).focused(true);
            for (i, (label, detail)) in comp.popup.items.iter().enumerate() {
                if let Some(r) = comp.popup.item_rect(i) {
                    let mut n = Node::new(format!("completion.{i}"), "listitem", label.clone(), r).focused(i == comp.popup.sel);
                    if !detail.is_empty() {
                        n = n.value(detail.clone());
                    }
                    list = list.child(n);
                }
            }
            root = root.child(list);
        }
        let srow = self.size.1 - 1;
        let mut sb = Node::new("statusbar", "statusbar", "Status", Rect::new(0, srow, screen.w, 1));
        if self.status.left.is_empty() && self.status.right.is_empty() {
            for (it, r) in self.status.items.iter().zip(self.status.item_rects(srow)) {
                sb = sb.child(Node::new(format!("status.{}", it.command), "button", format!("{} {}", it.key, it.label), r));
            }
        }
        for (r, cmd, tip, text) in self.status.segment_rects(Rect::new(0, srow, screen.w, 1)) {
            let id = if cmd.is_empty() { format!("status.{text}") } else { format!("status.{cmd}") };
            sb = sb.child(Node::new(id, "button", text, r).tip(tip));
        }
        root.child(sb)
    }

    /// One line on what has focus: for agents after each action.
    fn focus_summary(&self) -> String {
        if let Some(d) = &self.dialog {
            let f = d.controls.get(d.focus).map(|c| format!("{} {}", c.control.role(), c.control.id().unwrap_or(""))).unwrap_or_default();
            return format!("dialog \"{}\" is open (focus: {f})", d.title);
        }
        if let Some(i) = self.menubar.open {
            return format!("menu {} is open", self.menubar.menus[i].plain_title());
        }
        match self.windows.last() {
            None => "no windows open".into(),
            Some(w) if w.term.is_some() => format!("terminal window \"{}\" has focus", w.win.title),
            Some(w) => {
                let (l, c) = w.ed.cursor_line_col();
                let kind = w.special.unwrap_or("editor");
                format!(
                    "{kind} \"{}\" has focus, cursor at line {} col {} of {} lines{}",
                    w.win.title,
                    l + 1,
                    c + 1,
                    w.ed.doc.len_lines(),
                    if w.ed.doc.dirty { ", unsaved changes" } else { "" }
                )
            }
        }
    }

    /// Queue the steps that click a widget like a person would.
    fn queue_click(&mut self, target: &str) {
        self.driver.queue.push_back(Step::MoveToTarget(target.into()));
        self.driver.queue.push_back(Step::Press(Button::Left));
        self.driver.queue.push_back(Step::Release(Button::Left));
    }

    fn queue_menu(&mut self, path: &str) {
        let parts: Vec<&str> = path.split('/').map(str::trim).filter(|s| !s.is_empty()).collect();
        if let Some((first, rest)) = parts.split_first() {
            self.queue_click(&format!("menu:{first}"));
            for p in rest {
                self.queue_click(&format!("menuitem:{p}"));
            }
        }
    }

    fn queue_type(&mut self, text: &str) {
        // (Several lines into an editor: indented as the language wants
        // once typed, however the agent indented them.)
        let lines = text.contains('\n');
        if lines {
            self.driver.queue.push_back(Step::Command("edit.typing_from_here".into()));
        }
        // (Into an editor, typed as a person writes code: pairs both at
        // once and filled in, a block opened up before its body. Elsewhere -
        // a terminal, a field, Vim's keys - just the characters.)
        let editor = self.dialog.is_none()
            && self.keymap != Keymap::Vim
            && self.shell.focus != Focus::Chat
            && self.windows.last().is_some_and(|w| w.term.is_none() && w.special.is_none() && w.vim.is_none() && w.dock.is_none());
        let steps = if editor { crate::agent::human_steps(text) } else { crate::agent::plain_steps(text) };
        self.driver.queue.extend(steps);
        if lines {
            self.driver.queue.push_back(Step::Command("edit.reindent_typed".into()));
        }
    }

    fn queue_demo(&mut self) {
        self.driver.agent_name = "Demo agent".into();
        self.queue_menu("File/New Text File");
        self.driver.queue.push_back(Step::Pause(Duration::from_millis(300)));
        self.queue_type(DEMO_CODE);
        self.driver.queue.push_back(Step::Pause(Duration::from_millis(400)));
        self.queue_menu("View/Editor Layout/Tile");
        self.queue_menu("File/Preferences/Colors");
        self.queue_click("listitem:Borland Cyan");
        self.queue_click("button:OK");
    }

    /// Handle one automation request. Actions reply when they finish.
    pub fn request(&mut self, cmd: Value, reply: Sender<Value>) {
        let name = cmd.get("cmd").and_then(Value::as_str).unwrap_or("").to_string();
        if self.hold_socket_command(&name, &cmd, &reply) {
            return;
        }
        let s = |k: &str| cmd.get(k).and_then(Value::as_str).map(str::to_string);
        let ok = json!({"ok": true});
        match name.as_str() {
            // Every language server: running, starting, stopped (why, its
            // log) or missing.
            "lsp" => {
                let _ = reply.send(self.lsp_report());
                return;
            }
            "snapshot" => {
                self.layout_dialogs();
                let mut v = json!({"ok": true, "tree": self.tree(), "focus": self.focus_summary()});
                if cmd.get("screen").and_then(Value::as_bool).unwrap_or(false) {
                    let mut surf = Surface::new(self.size.0, self.size.1);
                    self.render(&mut surf);
                    v["screen"] = Value::String(surf.to_text());
                }
                let _ = reply.send(v);
                return;
            }
            "text" => {
                if self.agent.is_some() || self.cli_agent.is_some() {
                    self.ai_read_start();
                }
                let t = self
                    .windows
                    .last()
                    .map(|w| if w.term.is_some() { w.term_text.clone() } else { w.ed.doc.rope.to_string() })
                    .unwrap_or_default();
                let _ = reply.send(json!({"ok": true, "text": t}));
                return;
            }
            "speed" => {
                if let Some(c) = cmd.get("cps").and_then(Value::as_f64) {
                    self.driver.cps = c;
                }
                let _ = reply.send(json!({"ok": true, "cps": self.driver.cps}));
                return;
            }
            "click" => {
                if let (Some(x), Some(y)) = (cmd.get("x").and_then(Value::as_i64), cmd.get("y").and_then(Value::as_i64)) {
                    self.driver.queue.push_back(Step::MoveTo(Point::new(x as i32, y as i32)));
                    self.driver.queue.push_back(Step::Press(Button::Left));
                    self.driver.queue.push_back(Step::Release(Button::Left));
                } else if let Some(t) = s("target") {
                    self.queue_click(&t);
                } else {
                    let _ = reply.send(json!({"ok": false, "error": "click needs target or x,y"}));
                    return;
                }
            }
            "drag" => {
                let p = |k: &str| {
                    cmd.get(k).and_then(|v| Some(Point::new(v.get(0)?.as_i64()? as i32, v.get(1)?.as_i64()? as i32)))
                };
                let (Some(a), Some(b)) = (p("from"), p("to")) else {
                    let _ = reply.send(json!({"ok": false, "error": "drag needs from:[x,y] and to:[x,y]"}));
                    return;
                };
                self.driver.queue.push_back(Step::MoveTo(a));
                self.driver.queue.push_back(Step::Press(Button::Left));
                self.driver.queue.push_back(Step::MoveTo(b));
                self.driver.queue.push_back(Step::Release(Button::Left));
            }
            "key" => {
                let chord = s("key").unwrap_or_default();
                match KeyEvent::parse(&chord) {
                    Some(k) => self.driver.queue.push_back(Step::Key(k)),
                    None => {
                        let _ = reply.send(json!({"ok": false, "error": format!("bad key {chord:?}")}));
                        return;
                    }
                }
            }
            "type" => self.queue_type(&s("text").unwrap_or_default()),
            "paste" => self.driver.queue.push_back(Step::Paste(s("text").unwrap_or_default())),
            "menu" => self.queue_menu(&s("path").unwrap_or_default()),
            "command" => self.driver.queue.push_back(Step::Command(s("name").unwrap_or_default())),
            "open" => {
                let p = PathBuf::from(s("path").unwrap_or_default());
                self.open_path(&p);
            }
            "wait" => {
                if let Some(t) = s("text") {
                    let ms = cmd.get("timeout_ms").and_then(Value::as_u64).unwrap_or(10_000);
                    self.driver.queue.push_back(Step::WaitText(t, Duration::from_millis(ms)));
                }
            }
            "stop" => self.driver.cancel(),
            _ => {
                let _ = reply.send(json!({"ok": false, "error": format!("unknown cmd {name:?}")}));
                return;
            }
        }
        if let Some(a) = s("agent") {
            self.driver.agent_name = a;
        }
        self.driver.queue.push_back(Step::Reply(reply, ok));
    }

    /// The agent's work done with its own focus while the person types in
    /// the chat (its keys go where it works, not into the chat box); then
    /// the chat has the person's keys again.
    fn as_agent<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        // (Only an AI's turn: a script driving Turbine is the person's hands.)
        let working = self.agent.is_some() || self.cli_agent.is_some();
        if !working || self.shell.focus != Focus::Chat {
            let r = f(self);
            if working && self.shell.focus != Focus::Chat {
                self.agent_focus = self.shell.focus;
            }
            if working {
                self.ai_note_window();
            }
            return r;
        }
        self.shell.focus = self.agent_focus;
        let r = f(self);
        self.ai_note_window();
        if self.shell.focus != Focus::Chat {
            self.agent_focus = self.shell.focus;
        }
        self.shell.focus = Focus::Chat;
        r
    }

    /// Where the person scrolled the windows to, while they look away from
    /// the AI: its typing doesn't pull them back.
    fn ai_view_kept(&self) -> Vec<(u32, usize, usize)> {
        if !self.ai_view_left {
            return Vec::new();
        }
        self.windows.iter().filter(|w| w.term.is_none()).map(|w| (w.win.id, w.ed.scroll_y, w.ed.scroll_x)).collect()
    }

    fn ai_view_keep(&mut self, kept: Vec<(u32, usize, usize)>) {
        for (id, y, x) in kept {
            if let Some(w) = self.windows.iter_mut().find(|w| w.win.id == id) {
                w.ed.scroll_y = y;
                w.ed.scroll_x = x;
            }
        }
    }

    /// The lines the AI's typing went over, marked (in an AI's turn).
    fn ai_mark_typing(&mut self, before: Option<(u32, usize)>) {
        if self.agent.is_none() && self.cli_agent.is_none() {
            return;
        }
        let Some((id, from)) = before else { return };
        let Some(w) = self.windows.last_mut().filter(|w| w.win.id == id && w.term.is_none() && w.special.is_none()) else { return };
        let to = w.ed.doc.char_to_line_byte(w.ed.cursor.min(w.ed.doc.rope.len_chars())).0;
        let now = Instant::now();
        for l in from.min(to)..=from.max(to) {
            w.ed.agent_marks.insert(l, now);
        }
    }

    fn apply_driver(&mut self, outs: Vec<Output>) {
        self.as_agent(|wb| wb.apply_driver_now(outs));
    }

    fn apply_driver_now(&mut self, outs: Vec<Output>) {
        for o in outs {
            match o {
                Output::Pointer(p, held) => {
                    let kind = held.map(MouseKind::Drag).unwrap_or(MouseKind::Moved);
                    self.dispatch(Event::Mouse(MouseEvent { kind, pos: p, mods: Mods::NONE }));
                }
                Output::Press(p, b) => {
                    self.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Down(b), pos: p, mods: Mods::NONE }));
                }
                Output::Release(p, b) => {
                    self.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Up(b), pos: p, mods: Mods::NONE }));
                }
                Output::Key(k) => {
                    self.from_agent = true;
                    // (An agent types the text as it means it: nothing
                    // closes itself.)
                    let closing: Vec<bool> = self.windows.iter().map(|w| w.ed.auto_close).collect();
                    for w in &mut self.windows {
                        w.ed.auto_close = false;
                    }
                    let before = self.windows.last().map(|w| (w.win.id, w.ed.doc.char_to_line_byte(w.ed.cursor.min(w.ed.doc.rope.len_chars())).0));
                    let kept = self.ai_view_kept();
                    self.dispatch(Event::Key(k));
                    self.ai_view_keep(kept);
                    self.ai_mark_typing(before);
                    for (w, c) in self.windows.iter_mut().zip(closing) {
                        w.ed.auto_close = c;
                    }
                    self.from_agent = false;
                }
                Output::Paste(s) => {
                    let before = self.windows.last().map(|w| (w.win.id, w.ed.doc.char_to_line_byte(w.ed.cursor.min(w.ed.doc.rope.len_chars())).0));
                    let kept = self.ai_view_kept();
                    self.dispatch(Event::Paste(s));
                    self.ai_view_keep(kept);
                    self.ai_mark_typing(before);
                }
                Output::Command(c) => self.run_command(&c),
                Output::Resolve(t) => match {
                    self.layout_dialogs();
                    self.tree().find_target(&t).cloned()
                } {
                    Some(n) if n.enabled => self.driver.push_front(Step::MoveTo(n.click_point())),
                    Some(_) => {
                        self.say(format!("Agent: {t} is disabled"));
                        self.fail_queue(format!("{t} is disabled"));
                    }
                    None => {
                        self.say(format!("Agent: can't find {t}"));
                        self.fail_queue(format!("can't find {t}"));
                    }
                },
                Output::Reply(tx, mut v) => {
                    // Every finished action says where focus is now.
                    if v["ok"] == true {
                        v["focus"] = json!(self.focus_summary());
                    }
                    let _ = tx.send(v);
                }
            }
        }
    }

    /// Drop the rest of the current action and report the error.
    fn fail_queue(&mut self, err: String) {
        while let Some(s) = self.driver.queue.pop_front() {
            if let Step::Reply(tx, _) = s {
                let _ = tx.send(json!({"ok": false, "error": err}));
                break;
            }
        }
    }
}

/// The window's layout: the client area is all of it. (With Turbine's own
/// title bar, the menu bar's row is the title bar too, as VS Code's: the
/// window's buttons at its right end, its free space moves the window.)
impl Workbench {
    /// The client area's place in the window (where Turbine's row 0 is).
    pub fn client_area(&self) -> Rect {
        let (w, h) = self.outer;
        Rect::new(0, 0, w, h.max(4))
    }

    /// An event in the window's terms.
    fn frame_event(&mut self, ev: Event) {
        // (With a title row above it all, the rest is a row lower: it gets
        // a row less, and the mouse a row up; the row is the window's.)
        let tr = self.title_rows();
        let ev = match ev {
            Event::Resize(w, h) => {
                self.outer = (w, h);
                Event::Resize(w, (h - tr).max(1))
            }
            Event::Mouse(m) if tr > 0 && m.pos.y >= 0 && m.pos.y < tr => {
                self.title_row_mouse(&m);
                return;
            }
            Event::Mouse(mut m) if tr > 0 && m.pos.y >= tr => {
                m.pos.y -= tr;
                Event::Mouse(m)
            }
            e => e,
        };
        self.event_inner(ev);
    }

    /// Rows of the title row above the menus (0 or 1).
    pub(super) fn title_rows(&self) -> i32 {
        i32::from(self.decorated() && self.shell.title_row)
    }

    /// Its own window decorations (a title row, or the window's buttons in
    /// the menu row): the setting, in the desktop app only.
    pub(super) fn decorated(&self) -> bool {
        self.shell.own_title_bar && self.app_window
    }

    /// The title row's buttons: (rect, action, label).
    fn title_row_buttons(&self) -> Vec<(Rect, i32, &'static str)> {
        let w = self.outer.0;
        vec![(Rect::new(w - 9, 0, 3, 1), 1, " – "), (Rect::new(w - 6, 0, 3, 1), 2, " □ "), (Rect::new(w - 3, 0, 3, 1), 3, " × ")]
    }

    /// A press on the title row: its buttons, else the window moves (two
    /// quick ones maximize).
    fn title_row_mouse(&mut self, m: &MouseEvent) {
        if !matches!(m.kind, MouseKind::Down(Button::Left)) {
            return;
        }
        if let Some((_, op, _)) = self.title_row_buttons().into_iter().find(|(r, _, _)| r.contains(m.pos)) {
            self.window_op = op;
            return;
        }
        let double = self.last_click.is_some_and(|(p, t)| p.y == -2 && (p.x - m.pos.x).abs() < 3 && t.elapsed() < Duration::from_millis(400));
        self.last_click = Some((Point::new(m.pos.x, -2), Instant::now()));
        self.window_op = if double { 2 } else { 4 };
    }

    /// Draw the title row: the window's title in the middle, its buttons.
    fn draw_title_row(&self, surf: &mut Surface) {
        let s = &self.theme.scheme;
        let w = self.outer.0;
        let mut c = surf.canvas();
        let st = Style { fg: s.title_inactive.fg, bg: s.menu.bg, ..s.menu };
        c.fill(Rect::new(0, 0, w, 1), " ", st);
        let title = match self.title() {
            t if t.is_empty() => "Turbine".to_string(),
            t => format!("{t} — Turbine"),
        };
        let tw = str_width(&title) as i32;
        c.print(((w - tw) / 2).max(0), 0, &title, st);
        for (r, op, label) in self.title_row_buttons() {
            let _ = op;
            c.print(r.x, r.y, label, Style { fg: s.menu.fg, ..st });
        }
    }
}

impl Workbench {
    fn event_inner(&mut self, ev: Event) {
        self.last_input = Some(Instant::now());
        // (A tooltip the pointer is on takes its wheel and clicks.)
        if let Event::Mouse(m) = &ev {
            if self.tip_mouse(m) {
                return;
            }
        }
        // (The mouse leaving the window: only the tooltip cares.)
        if matches!(&ev, Event::Mouse(m) if m.pos.x < 0 || m.pos.y < 0) {
            self.tip_event(&ev);
            return;
        }
        if self.human_input(&ev) {
            return;
        }
        // (Typing in the chat while the agent works in a dialog it opened:
        // the keys go to the chat, the dialog stays the agent's.)
        let working = self.agent.is_some() || self.cli_agent.is_some() || self.driver.busy();
        if working && self.shell.focus == Focus::Chat && matches!(ev, Event::Key(_) | Event::Paste(_)) && self.dialog.is_some() {
            let d = self.dialog.take();
            self.dispatch(ev);
            if self.dialog.is_none() {
                self.dialog = d;
            }
            return;
        }
        self.dispatch(ev);
    }

}

impl Workbench {
    /// The wheel's momentum on or off (a terminal's front end turns it off).
    pub fn set_wheel_momentum(&mut self, on: bool) {
        self.wheel_momentum = on;
    }
}

impl App for Workbench {
    fn event(&mut self, ev: Event) {
        // A modifier tapped alone becomes a key of its own (Key::Tap):
        // anything else while it's down (a key, a click) makes it a chord.
        match &ev {
            Event::ModKey(k, true) => {
                self.taps.press(*k);
                return;
            }
            Event::ModKey(k, false) => {
                if let Some(t) = self.taps.release(*k) {
                    self.frame_event(Event::Key(t));
                }
                return;
            }
            // (Fingers on the trackpad or lifted: every editor follows them,
            // and glides on from the one they moved.)
            Event::ScrollTouch(down) => {
                let now = Instant::now();
                for w in &mut self.windows {
                    if *down {
                        w.ed.touch_down();
                    } else {
                        w.ed.touch_up(now);
                    }
                }
                return;
            }
            Event::Key(k) if k.kind != KeyKind::Release => self.taps.other(),
            Event::Mouse(m) if matches!(m.kind, MouseKind::Down(_)) => {
                self.taps.other();
                // (A click puts the keys where it lands.)
                self.editor_area_keys = false;
            }
            _ => {}
        }
        self.frame_event(ev);
    }

    fn tick(&mut self, now: Instant) -> Option<Instant> {
        self.agent_hold_tick(now);
        // (The wheel's glide in any window still moving.)
        let mut gliding = false;
        for w in &mut self.windows {
            if self.wheel_momentum {
                gliding |= w.ed.glide(now);
            } else if w.ed.gliding() {
                w.ed.stop_glide();
            }
        }
        self.gliding = gliding;
        self.ai_read_tick(now);
        self.chat_present_tick();
        self.chat_queue_tick();
        self.note_edit();
        self.poll_saves();
        self.dbg_install_tick();
        self.new_project_tick();
        self.replace_tick();
        self.dap_tick();
        self.welcome_tick();
        self.loading_tick();
        self.restore_tick();
        self.disk_watch_tick();
        // (The Open dialog's folder and file details, read in the background.)
        if let (Some(f), Some(d)) = (&mut self.file_dlg, &mut self.dialog) {
            if d.kind == "filedlg" {
                f.poll(d);
            }
        }
        // (Format on Save with no answer from the server: saved anyway.)
        if let Some((id, t)) = self.save_after_format {
            if now.duration_since(t) > Duration::from_millis(2500) {
                self.lspx.format = None;
                self.save_window(id);
            }
        }
        // Auto save, after a second without typing.
        if self.prefs.auto_save == "After Delay" && self.last_input.is_some_and(|t| now.duration_since(t) > Duration::from_secs(1)) {
            let ids: Vec<u32> = self
                .windows
                .iter()
                .filter(|w| w.term.is_none() && w.special.is_none() && w.ed.doc.dirty && w.ed.doc.path.is_some())
                // (Not again while a write is out, nor the text that failed.)
                .filter(|w| self.saves_pending == 0 && self.save_failed.get(&w.win.id) != Some(&w.ed.doc.version))
                .map(|w| w.win.id)
                .collect();
            for id in ids {
                self.save_window(id);
            }
        }
        // (Agents find controls by where they are: lay dialogs and parts out
        // now, not only when the screen is drawn.)
        self.sync_mirrors();
        self.layout_dock();
        self.update_views();
        self.ex_poll();
        self.ext_poll();
        self.layout_dialogs();
        let mut any_term = false;
        for w in &mut self.windows {
            if let Some(t) = &mut w.term {
                any_term = true;
                t.layout(w.win.inner());
                if t.pump() {
                    self.busy_at = Some(now);
                    w.term_text = t.screen_text();
                    w.win.title = t.title().unwrap_or_else(|| "Terminal".into());
                }
            }
        }
        // (A shell opened as one closes when it exits without an error.)
        self.close_exited_shells();
        self.update_highlights();
        self.update_lsp();
        self.lsp_more_tick(now);
        self.lens_tick();
        self.peek_tick();
        self.chord_tick();
        self.merge_tick();
        self.notebook_tick();
        self.testing_tick();
        self.remote_tick();
        self.workspace_tick();
        self.build_tick();
        self.preview_tick(now);
        self.doc_tick();
        self.cli_agent_tick();
        self.vim_shell_tick();
        self.chat_wait_draw(false);
        self.chat_box_tick();
        self.git_tick();
        self.preview_tab_tick();
        self.images_tick();
        self.session_tick(now);
        self.chat_store_tick(now);
        self.undo_store_tick(now);
        self.docview_tick();
        self.gitlines_tick();
        // (Closed file managers' state goes; the rest take their answers.)
        let ids: HashSet<u32> = self.windows.iter().map(|w| w.win.id).collect();
        self.xtrees.retain(|id, _| ids.contains(id));
        for x in self.xtrees.values_mut() {
            x.poll();
        }
        self.update_debug();
        self.update_guides();
        self.update_ai(now);
        if let Some(rx) = &self.requests {
            let reqs: Vec<Request> = rx.try_iter().collect();
            if !reqs.is_empty() {
                self.busy_at = Some(now);
            }
            for r in reqs {
                self.as_agent(|wb| wb.request(r.cmd, r.reply));
            }
        }
        if let Some((text, deadline)) = self.driver.waiting.clone() {
            // (In any window you can see: the one in front, the Output
            // panel or a terminal in its part, not the chat's own log, which
            // names the text it waits for; or the status line.)
            let front = self.windows.last().map(|w| w.win.id);
            let shown = self.windows.iter().filter(|w| w.special != Some("chat") && (Some(w.win.id) == front || (w.dock.is_some() && self.window_showing(w)))).any(|w| {
                if w.term.is_some() { w.term_text.contains(&text) } else { w.ed.doc.rope.to_string().contains(&text) }
            }) || self.message.as_ref().is_some_and(|(m, _)| m.contains(&text));
            if shown {
                self.driver.waiting = None;
            } else if now >= deadline {
                self.driver.waiting = None;
                self.fail_queue(format!("timed out waiting for {text:?}"));
            }
        }
        let mut next = None;
        for _ in 0..10_000 {
            let (outs, n) = self.driver.tick(now);
            let progressed = !outs.is_empty();
            self.apply_driver(outs);
            next = n;
            // Instant mode, or a resolve that pushed a step: keep going.
            if !(progressed && (self.driver.instant() || n == Some(now))) {
                break;
            }
        }
        if let Some((_, t)) = &self.message {
            if t.elapsed() > Duration::from_secs(4) {
                self.message = None;
            }
        }
        let msg_tick = self.message.as_ref().map(|(_, t)| *t + Duration::from_secs(4));
        // Fast while things happen; when all is quiet, a few looks a second
        // (each tick draws the screen: an idle window shouldn't cost a core).
        let active = self.busy_at.is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(1500));
        let quiet = Duration::from_millis(250);
        let poll = self.requests.as_ref().map(|_| now + if active { Duration::from_millis(50) } else { quiet });
        // Terminals are read on ticks: ~60 a second while one is printing.
        let lsp_waiting = self.lsp.values().any(|c| c.waiting() > 0)
            || self.debug.is_some()
            || self.guides_fetching > 0
            || self.fim_pending.is_some()
            || self.chat_streaming.is_some()
            || self.pending_question.is_some()
            || self.agent.is_some()
            || self.cli_agent.is_some()
            || self.chat_wait.is_some()
            || !self.vim_shell_jobs.is_empty()
            || self.pending_task.is_some()
            || self.asks.pending > 0
            || self.dbg_install.is_some()
            || self.project_making.is_some()
            || self.replace_job.is_some()
            || self.dap_starting.is_some()
            || self.welcome_job.is_some()
            || !self.loading.is_empty()
            || self.session.restoring.is_some()
            || self.checks_finding > 0
            || self.file_dlg.as_ref().is_some_and(|f| f.busy())
            || !self.lsp_starting.is_empty()
            || self.saves_pending > 0
            || self.last_edit.is_some()
            || self.build_busy()
            || self.lens.busy()
            || self.peek_busy()
            || self.chord_wait.is_some()
            || self.merge.busy()
            || self.notebook_busy()
            || self.testing.busy()
            || self.remote.busy()
            || self.docwins.busy()
            || self.workspace.busy()
            || self.preview_busy()
            || self.disk_pending();
        let term_tick = ((any_term && active) || self.hl_pending > 0 || lsp_waiting).then(|| now + Duration::from_millis(16));
        let idle_term = any_term.then(|| now + quiet);
        // Servers send diagnostics unasked: look a few times a second.
        let lsp_tick = (!self.lsp.is_empty()).then(|| now + quiet);
        let tip_tick = self.tip_tick(now);
        let lively = self.last_input.filter(|t| now.saturating_duration_since(*t) < Duration::from_millis(1500)).map(|_| now + Duration::from_millis(16));
        // (An overlay scroll bar shown for a scroll: drawn again as it goes.)
        let slider_tick = self.slider_wake.filter(|t| *t > now).map(|t| t + Duration::from_millis(20));
        // (Marks fading, a read sweeping: drawn again as they go.)
        let ai_tick = (self.ai_reading.is_some() || self.ai_working()).then(|| now + Duration::from_millis(50));
        let glide_tick = self.gliding.then(|| now + Duration::from_millis(16));
        let hold_tick = self.agent_hold.as_ref().filter(|h| !h.held).map(|h| h.last + AGENT_QUIET);
        let disk_tick = self.disk.at.map(|t| t + Duration::from_secs(2));
        [next, msg_tick, poll, term_tick, idle_term, lsp_tick, tip_tick, lively, slider_tick, hold_tick, ai_tick, glide_tick, disk_tick].into_iter().flatten().min()
    }

    fn render(&mut self, surf: &mut Surface) {
        let tr = self.title_rows();
        if tr == 0 {
            self.render_client(surf);
        } else {
            // (Everything a row lower, under the title row.)
            let (w, h) = self.outer;
            if surf.w != w || surf.h != h {
                *surf = Surface::new(w, h);
            }
            let mut inner = Surface::new(self.size.0, self.size.1);
            self.render_client(&mut inner);
            {
                let mut c = surf.canvas();
                for y in 0..inner.h {
                    for x in 0..inner.w {
                        if let Some(cell) = inner.get(x, y) {
                            c.put_cell(x, y + tr, cell.clone());
                        }
                    }
                }
            }
            surf.cursor = inner.cursor.map(|(p, shape)| (Point::new(p.x, p.y + tr), shape));
            surf.cursor_blink = inner.cursor_blink;
            surf.images = inner.images.iter().map(|im| Picture { rect: Rect::new(im.rect.x, im.rect.y + tr, im.rect.w, im.rect.h), clip: Rect::new(im.clip.x, im.clip.y + tr, im.clip.w, im.clip.h), path: im.path.clone() }).collect();
            self.draw_title_row(surf);
        }
        self.slider_wake = turbine_ui::frame::take_slider_wake();
    }

    fn should_quit(&self) -> bool {
        self.quit
    }

    fn take_clipboard(&mut self) -> Option<String> {
        self.clipboard_out.take()
    }
}

impl Workbench {
    fn render_client(&mut self, surf: &mut Surface) {
        turbine_ui::cut::clear();
        // The cursor setting: editors insert with it; fields and dialogs use
        // it too (vim's normal mode keeps its block).
        let shape = match self.shell.cursor_style.as_str() {
            "Underline" => turbine_ui::CursorShape::Underline,
            "Bar" => turbine_ui::CursorShape::Bar,
            _ => turbine_ui::CursorShape::Block,
        };
        for w in &mut self.windows {
            w.ed.insert_shape = shape;
        }
        if surf.w != self.size.0 || surf.h != self.size.1 {
            *surf = Surface::new(self.size.0, self.size.1);
        }
        surf.cursor = None;
        let theme = self.theme.clone();
        // (The style decides how the bar and status line are laid out.)
        self.menubar.help_right = theme.style.help_right;
        self.menubar.hotkeys_when_active = theme.style.hotkeys_when_active;
        self.menubar.hide_system = theme.style.hide_system_menu;
        self.status.dos = theme.style.dos_status;
        self.status.rules = theme.style.status_rules;
        let screen = self.screen();
        let desk = self.desktop();
        let mut c = surf.canvas();
        c.fill(desk, theme.scheme.desktop_char, theme.scheme.desktop);
        let n = self.windows.len();
        let has_modal = self.dialog.is_some() || self.menubar.is_open();
        let panel_top = self.layout().bottom.map(|b| b.y);
        let right_edge = self.layout().right.map(|r| r.x);
        // (Editor groups: an edge shared with another group is like one
        // shared with a part: the bars a row or column in.)
        let ed_area = self.layout().editors;
        let grouped = self.group_count() > 1;
        let bottom_shared = |r: Rect| panel_top == Some(r.bottom() - 1) || (grouped && r.bottom() != ed_area.bottom());
        self.image_places.clear();
        let mut to_view: Vec<(u32, Rect)> = Vec::new();
        let nb_ids: HashSet<u32> = self.notebooks.keys().copied().collect();
        let mut to_notebook: Vec<(u32, Rect, bool)> = Vec::new();
        // (Where the AI works follows it - its cursor in its colour - unless
        // the person looked away.)
        let ai_follow = self.ai_working() && !self.ai_view_left;
        // (Looking away while it works: nothing pulls the view back.)
        let looked_away = self.ai_working() && self.ai_view_left;
        let ai_cursor = (self.ai_working() && self.shell.focus != Focus::Editors).then_some(theme.scheme.agent_pointer);
        for (i, w) in self.windows.iter_mut().enumerate() {
            if w.dock.is_some() {
                continue;
            }
            let active = i + 1 == n && self.shell.focus == Focus::Editors;
            let ai_here = ai_follow && i + 1 == n;
            w.ed.agent_cursor = if i + 1 == n { ai_cursor } else { None };
            let mut wc = c.sub(desk);
            if theme.style.shadows {
                wc.shadow(w.win.rect, theme.scheme.shadow);
            }
            // (A help page's frame in the help colours: QBasic's white lines
            // on black, VB-DOS's none at the sides.)
            if w.ed.help_look {
                let mut ht = theme.clone();
                let h = theme.scheme.help;
                let line = if theme.style.title_bar { Style::new(h.bg, h.bg) } else { Style::new(h.fg, h.bg) };
                ht.scheme.frame = line;
                ht.scheme.frame_active = line;
                w.win.draw_frame(&mut wc, &ht, active);
            } else {
                w.win.draw_frame(&mut wc, &theme, active);
            }
            let inner = w.win.inner();
            if w.special == Some("image") {
                to_view.push((w.win.id, inner));
                continue;
            }
            // A file manager: XTree's screen over the whole window.
            if let Some(x) = self.xtrees.get_mut(&w.win.id) {
                x.draw(&mut wc, w.win.rect, active && !has_modal);
                continue;
            }
            if let Some(t) = &mut w.term {
                t.draw(&mut wc, inner, &theme, active && !has_modal);
                // (The scrollback's bar, once there is any.)
                if let Some((total, offset, len)) = t.terminal().and_then(|t| t.scrollbar()) {
                    if total > len {
                        let r = w.win.rect;
                        let max = total - len;
                        turbine_ui::frame::draw_vscroll(&mut wc, r.right() - 1, r.y + 1, r.h - 2, offset.min(max), len, total, theme.scheme.scrollbar, theme.style.scroll);
                    }
                }
                continue;
            }
            // (A notebook: its cells, drawn below.)
            if nb_ids.contains(&w.win.id) {
                to_notebook.push((w.win.id, w.win.inner(), active && !has_modal));
                continue;
            }
            // (Markdown and data files: a toolbar, and Preview or Tree.)
            let viewed = docview::draw(w, self.docviews.get_mut(&w.win.id), &mut wc, &theme, active && !has_modal);
            // (Against the right side bar: the bar a column in, the edge its.)
            w.ed.vbar_inside = w.term.is_none() && (right_edge == Some(w.win.rect.right() - 1) || (grouped && w.win.rect.right() != ed_area.right()));
            if !viewed {
                let mut body = Self::doc_body(w);
                if w.ed.vbar_inside {
                    body.w -= 1;
                }
                // (Known before it draws: a bar over its last row hides that
                // row, so scrolling to the cursor counts one row less.)
                w.ed.hbar_over_last_row = active && bottom_shared(w.win.rect);
                w.ed.draw(&mut wc, body, &theme, active && !has_modal, (active && !looked_away) || ai_here);
            }
            if active && !viewed {
                w.ed.draw_scrollbars(&mut wc, w.win.rect, &theme);
                // (Its bottom edge is the panel's top: the bar over the last row.)
                if bottom_shared(w.win.rect) {
                    w.ed.draw_hscroll_inside(&mut wc, w.win.rect, &theme);
                }
                if w.ed.doc.dirty {
                    wc.print(w.win.rect.x + 1, w.win.rect.bottom() - 1, "*", theme.scheme.frame_icons);
                }
                // Borland: the line and column in the bottom edge (═ 72:4 ═).
                if theme.style.window_numbers && w.win.rect.w > 20 {
                    let (l, col) = w.ed.cursor_line_col();
                    let r = w.win.rect;
                    let at = format!(" {}:{} ", l + 1, col + 1);
                    wc.fill(Rect::new(r.x + 2, r.bottom() - 1, 11, 1), theme.style.active_frame.h, theme.scheme.frame_active);
                    wc.print(r.x + 12 - turbine_text::unicode::str_width(&at) as i32, r.bottom() - 1, &at, theme.scheme.frame_active);
                }
            }
        }
        // Picture viewers (only the front one's picture, as windows overlap).
        for (id, inner) in to_view {
            let mut vc = c.sub(desk);
            self.draw_viewer(&mut vc, id, inner);
        }
        for (id, inner, active) in to_notebook {
            let mut vc = c.sub(desk);
            self.draw_notebook(id, &mut vc, inner, &theme, active);
        }
        let front = self.windows.iter().rev().find(|w| w.dock.is_none()).map(|w| w.win.id);
        let front_rect = self.windows.iter().find(|w| Some(w.win.id) == front).map(|w| w.win.rect);
        if let Some(fr) = front_rect {
            self.image_places.retain(|im| fr.contains(Point::new(im.clip.x, im.clip.y)));
        }
        self.sync_mirrors();
        self.layout_dock();
        self.draw_groups(&mut c, &theme);
        self.draw_shell(&mut c, &theme);
        // Status bar.
        let info = self
            .windows
            .last()
            .map(|w| {
                if let Some(t) = &w.term {
                    return match t.error() {
                        Some(_) => "Terminal (failed)".to_string(),
                        None => "Terminal  F10 menu".to_string(),
                    };
                }
                let (l, col) = w.ed.cursor_line_col();
                let lang = w
                    .lang
                    .as_deref()
                    .map(|l| turbine_syntax::BUILTIN.iter().find(|(n, _)| *n == l).map(|(_, label)| label.to_string()).unwrap_or_else(|| l.to_string()))
                    .unwrap_or_else(|| "Text".into());
                // QBasic/Edit: just the position, as 00001:001.
                if self.theme.style.dos_status {
                    return format!("{:05}:{:03}", l + 1, col + 1);
                }
                // As Cursor's: the branch and problem counts, then the file's.
                let file = self.windows.last().and_then(|w| w.ed.doc.path.as_deref());
                let branch = &self.shell.scm.branch_of(file);
                let (e, wn) = self.shell.problem_count;
                format!(
                    "{}■ {e} ▲ {wn}  {lang}  {}:{}  {} {}  {}",
                    if branch.is_empty() { String::new() } else { format!("{} {branch}  ", if self.theme.style.icons { "\u{e725}" } else { "⎇" }) },
                    l + 1,
                    col + 1,
                    w.ed.doc.encoding.name(),
                    w.ed.doc.line_ending.name(),
                    if w.vim.is_some() {
                        ""
                    } else if w.ed.overwrite {
                        "OVR"
                    } else {
                        "INS"
                    }
                )
            })
            .unwrap_or_default();
        let vim_line = self.windows.last().and_then(|w| w.vim.as_ref()).map(|v| (v.mode_line(), v.command_line()));
        self.status.info = match &vim_line {
            Some((mode, _)) => format!("{mode}  {info}"),
            None => info,
        };
        // VS Code's status items, each a click away (the key hints make
        // room for them).
        self.status.width_hint = self.size.0;
        self.status.left.clear();
        self.status.right.clear();
        // (Where the window is, first: VS Code's remote item.)
        if let Some(r) = self.remote_item() {
            self.status.left.push(r);
        }
        if let Some(w) = self.windows.last().filter(|w| w.term.is_none()) {
            let icons = self.theme.style.icons;
            let branch = self.shell.scm.branch_of(w.ed.doc.path.as_deref());
            if !branch.is_empty() {
                self.status.left.push((format!("{} {branch}", if icons { "\u{e725}" } else { "⎇" }), "view.scm".into(), format!("Branch {branch}: Source Control")));
            }
            let (e, wn) = self.shell.problem_count;
            self.status.left.push((format!("■ {e} ▲ {wn}"), "view.problems".into(), "Errors and warnings: the Problems panel".into()));
            if let Some((mode, _)) = &vim_line {
                self.status.right.push((mode.clone(), String::new(), "Vim's mode".into()));
            }
            let (l, col) = w.ed.cursor_line_col();
            self.status.right.push((format!("Ln {}, Col {}", l + 1, col + 1), "search.goto".into(), "Go to Line (Ctrl+G)".into()));
            if let Some((a, b)) = w.ed.selection() {
                self.status.right.push((format!("({} selected)", b - a), String::new(), "Characters selected".into()));
            }
            self.status.right.push((w.ed.doc.encoding.name().to_string(), "file.reopen_encoding".into(), "Reopen with Encoding".into()));
            self.status.right.push((w.ed.doc.line_ending.name().to_string(), "file.line_ending".into(), "Change the line ends (LF or CRLF)".into()));
            let lang = w.lang.as_deref().map(turbine_syntax::label).unwrap_or_else(|| "Plain Text".into());
            self.status.right.push((lang, "edit.language".into(), "Change Language Mode".into()));
            if w.vim.is_none() {
                self.status.right.push((if w.ed.overwrite { "OVR" } else { "INS" }.into(), String::new(), "Typing inserts (Insert switches to typing over)".into()));
            }
        }
        let cmdline = vim_line.and_then(|(_, c)| c);
        self.status.message = if self.ai_working() {
            Some(if self.driver.paused {
                format!("⏸ {} paused - click the lock to go on, Esc stops", self.driver.agent_name)
            } else {
                format!("🔒 {} works - click the lock to pause, Esc stops", self.driver.agent_name)
            })
        } else if let Some((line, _, _)) = &cmdline {
            Some(line.clone())
        } else if let Some((m, _)) = &self.message {
            Some(m.clone())
        } else {
            self.windows
                .last()
                .filter(|w| w.term.is_none())
                .and_then(|w| w.ed.diagnostic_at_cursor())
                .map(|d| format!("{} {}", if d.severity == 1 { "■ Error:" } else if d.severity == 2 { "■ Warning:" } else { "■" }, d.message))
        };
        // (How the tests went, once they've run.)
        if let Some(t) = self.testing_item() {
            self.status.left.push(t);
        }
        // (The bell, at the far right, every time.)
        let bell = self.bell_item();
        self.status.right.push(bell);
        // (Hidden, it still shows for vim's ':' line.)
        if self.status_rows() > 0 || cmdline.is_some() {
            self.status.draw(&mut c, &theme, Rect::new(0, self.size.1 - 1, self.size.0, 1));
        }
        self.draw_notes(&mut c, &theme);
        // Vim's ':' line: the commands it could be, with what each does,
        // in a box over the status line (Tab picks the lit one).
        if let Some(v) = self.windows.last().and_then(|w| w.vim.as_ref()).filter(|_| self.dialog.is_none()) {
            let (choices, pick) = v.command_choices();
            if !choices.is_empty() {
                let n = choices.len().min(10);
                let first = pick.saturating_sub(n - 1).min(choices.len() - n);
                let name_w = choices.iter().map(|c| str_width(&c.0)).max().unwrap_or(0).min(28);
                let w = (choices.iter().map(|c| name_w + 2 + str_width(&c.1)).max().unwrap_or(0) + 4).min(self.size.0 as usize - 2) as i32;
                let r = Rect::new(0, self.size.1 - 1 - n as i32 - 2, w, n as i32 + 2);
                let s = &theme.scheme;
                c.fill(r, " ", s.menu);
                turbine_ui::frame::draw_frame(&mut c, r, theme.style.menu_frame, s.menu);
                for (k, (name, help)) in choices.iter().enumerate().skip(first).take(n) {
                    let y = r.y + 1 + (k - first) as i32;
                    let st = if k == pick { s.menu_selected } else { s.menu };
                    let line = Rect::new(r.x + 1, y, r.w - 2, 1);
                    c.fill(line, " ", st);
                    let mut lc = c.sub(line);
                    lc.print(r.x + 2, y, name, Style { fg: if k == pick { st.fg } else { s.menu_hotkey.fg }, ..st });
                    lc.print(r.x + 2 + name_w as i32 + 2, y, help, st);
                }
                if theme.style.shadows {
                    c.shadow(r, s.shadow);
                }
            }
        }
        if let Some((_, Some(col), _)) = &cmdline {
            if self.dialog.is_none() && !self.driver.busy() {
                c.set_cursor(Point::new(1 + *col as i32, self.size.1 - 1), turbine_ui::CursorShape::Bar);
            }
        }
        self.menubar.width = self.menus_width();
        self.menubar.draw(&mut c, &theme, screen);
        // (The rest of the top row: ← → and the command center, the layout
        // toggles lit when their part shows, the window's buttons.)
        self.draw_top_items(&mut c, &theme);
        self.draw_merge(&mut c, &theme);
        self.draw_peek(&mut c, &theme);
        if let Some(comp) = &mut self.completion {
            let at = self.windows.last().filter(|w| w.win.id == comp.win_id).and_then(|w| w.ed.cursor_screen_pos());
            if let (Some(at), false) = (at, comp.popup.items.is_empty()) {
                comp.popup.draw(&mut c, at, desk, &theme);
            }
        }
        self.draw_lsp_more(&mut c, &theme);
        if let Some((popup, at, _)) = &mut self.ed_menu {
            let at = *at;
            popup.draw(&mut c, at, screen, &theme);
        }
        if let Some((popup, at, _)) = &mut self.status_menu {
            let at = *at;
            popup.draw(&mut c, at, screen, &theme);
        }
        if let Some((popup, _, at)) = &mut self.shell.tab_menu {
            let at = *at;
            popup.draw(&mut c, at, screen, &theme);
        }
        self.draw_ex(&mut c, &theme);
        self.draw_docview_menu(&mut c, &theme);
        self.draw_find(&mut c, &theme);
        self.draw_inline(&mut c, &theme);
        self.draw_palette(&mut c, &theme);
        self.draw_keys_editor(&mut c, &theme);
        self.layout_dialogs();
        for d in [&mut self.dialog, &mut self.overwrite_q].into_iter().flatten() {
            d.draw(&mut c, &theme);
            d.draw_overlays(&mut c, &theme);
        }
        self.menubar.draw_dropdown(&mut c, &theme, screen);
        self.draw_lock(&mut c, &theme);
        // The agent's pointer: the cell's colours inverted, as QBasic's
        // mouse cursor (on its blue, an orange block).
        // (Kept while the AI works, between its steps too: gone and back
        // looked like a jump.)
        if let Some(p) = self.driver.pointer {
            if self.driver.busy() || self.ai_working() {
                c.invert_at(p);
            }
        }
        // (Side bars and the panel share their border with the editors.)
        let l = self.layout();
        let mut parts: Vec<Rect> = [l.left, l.bottom, l.right].into_iter().flatten().collect();
        if self.group_count() > 1 {
            parts.extend(self.groups.rects.iter().map(|(_, r)| *r));
        }
        if self.dialog.is_none() && !self.menubar.is_open() {
            shell::join_borders(surf, &parts);
        }
        // (The AI box's @ list over everything.)
        if self.dialog.is_none() {
            self.draw_chat_popup(&mut surf.canvas(), &theme);
        }
        self.draw_tip(&mut surf.canvas(), &theme);
        surf.cursor_blink = self.shell.cursor_blink;
        // (No pictures under a dialog or a menu.)
        surf.images = if self.dialog.is_none() && !self.menubar.is_open() && self.shell.palette.is_none() { std::mem::take(&mut self.image_places) } else { Vec::new() };
        let in_editor = self.dialog.is_none() && self.overwrite_q.is_none() && self.shell.focus == Focus::Editors && self.shell.palette.is_none();
        if let Some((p, s)) = surf.cursor {
            if !in_editor && s != shape {
                surf.cursor = Some((p, shape));
            }
        }
    }
}

/// A window's view along a bar: (first shown, how many shown, of how
/// many). Editors: lines, or columns sideways; terminals: the scrollback.
fn bar_view(w: &mut EdWin, horizontal: bool) -> (usize, usize, usize) {
    if let Some(t) = &mut w.term {
        return match t.terminal().and_then(|t| t.scrollbar()) {
            Some((total, offset, len)) => (offset, len, total),
            None => (0, 1, 1),
        };
    }
    let e = &w.ed;
    if horizontal {
        let shown = e.text_width();
        (e.scroll_x, shown, e.longest_in_view().max(e.scroll_x + shown))
    } else {
        let shown = e.area().h.max(1) as usize;
        (e.scroll_y, shown, e.doc.len_lines().max(e.scroll_y + 1))
    }
}

/// Scroll the view (never the cursor, as VS Code's bars do).
fn set_bar_first(w: &mut EdWin, horizontal: bool, first: usize) {
    if let Some(t) = &mut w.term {
        if let Some(t) = t.terminal() {
            t.scroll_to_row(first);
        }
        return;
    }
    if horizontal {
        w.ed.scroll_x = first;
    } else {
        w.ed.scroll_y = first.min(w.ed.doc.len_lines().saturating_sub(1));
    }
}

/// A bar's track: (its first cell along the bar, its length), past the
/// arrows. `inside`: the sideways bar drawn over the last row.
fn bar_track(w: &EdWin, horizontal: bool, inside: bool, skip: i32) -> (i32, i32) {
    let r = w.win.rect;
    if !horizontal {
        // (A row shorter when the sideways bar is over the last row: the corner.)
        let corner = i32::from(w.ed.hbar_over_last_row && w.ed.hbar_inside_shown());
        return (r.y + 2, (r.h - 4 - corner).max(0));
    }
    if inside {
        let x = w.ed.area().x + (w.ed.area().w - w.ed.text_width() as i32);
        return (x + 1, (r.right() - 1 - x - 2).max(0));
    }
    (r.x + skip + 1, (r.w - skip - 4).max(0))
}

/// A press on a bar: an arrow scrolls a step; the track scrolls there at
/// once (the thumb centred on the press) and drags on; the thumb drags
/// from where it was taken. The grab point (within the thumb) to drag
/// with, unless it was an arrow.
fn bar_press(w: &mut EdWin, horizontal: bool, inside: bool, skip: i32, p: Point) -> Option<usize> {
    let (start, track) = bar_track(w, horizontal, inside, skip);
    let at = if horizontal { p.x } else { p.y };
    let (first, shown, total) = bar_view(w, horizontal);
    if at < start || at >= start + track {
        // The arrows: a step.
        let step = if horizontal { 4 } else { 1 };
        let to = if at < start { first.saturating_sub(step) } else { (first + step).min(total.saturating_sub(shown)) };
        set_bar_first(w, horizontal, to);
        return None;
    }
    let (t_at, t_len) = turbine_ui::frame::thumb(track as usize, first, shown, total);
    let off = (at - start) as usize;
    let grab = if t_len > 0 && off >= t_at && off < t_at + t_len { off - t_at } else { t_len / 2 };
    bar_drag(w, horizontal, inside, skip, p, grab);
    Some(grab)
}

/// Dragging a thumb: its start follows the pointer, less where it was held.
fn bar_drag(w: &mut EdWin, horizontal: bool, inside: bool, skip: i32, p: Point, grab: usize) {
    let (start, track) = bar_track(w, horizontal, inside, skip);
    let (_, shown, total) = bar_view(w, horizontal);
    let (_, t_len) = turbine_ui::frame::thumb(track as usize, 0, shown, total);
    let room = (track as usize).saturating_sub(t_len);
    let span = total.saturating_sub(shown);
    if room == 0 || span == 0 {
        return;
    }
    let at = (if horizontal { p.x } else { p.y }) - start - grab as i32;
    let at = at.clamp(0, room as i32) as usize;
    set_bar_first(w, horizontal, (at * span + room / 2) / room);
}

/// Topic Search's page: each section (under its heading) of each source
/// that has the topic as a word, the paragraph or code with it quoted.
fn topic_page(title: &str, topic: &str, sources: &[(String, String)]) -> String {
    let needle = topic.to_lowercase();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let has = |line: &str| {
        let l = line.to_lowercase();
        l.match_indices(&needle).any(|(i, _)| {
            let before = l[..i].chars().next_back().is_none_or(|c| !is_word(c));
            let after = l[i + needle.len()..].chars().next().is_none_or(|c| !is_word(c));
            before && after
        })
    };
    let mut md = format!("# {title}\n");
    let mut found = 0;
    for (name, text) in sources {
        let mut hits = String::new();
        let mut heading = String::new();
        let mut shown_heading = String::new();
        // (A paragraph or code block at a time: the one with the topic, quoted.)
        let mut block: Vec<&str> = Vec::new();
        let mut in_code = false;
        let mut n = 0;
        let flush = |block: &mut Vec<&str>, heading: &str, shown: &mut String, hits: &mut String, n: &mut usize| {
            if *n < 12 && block.iter().any(|l| has(l)) {
                if shown != heading {
                    hits.push_str(&format!("\n### {}\n\n", if heading.is_empty() { name.as_str() } else { heading }));
                    *shown = heading.to_string();
                }
                let lines: Vec<&str> = block.iter().take(14).copied().collect();
                hits.push_str(&lines.join("\n"));
                hits.push_str("\n\n");
                *n += 1;
            }
            block.clear();
        };
        for line in text.lines() {
            if line.trim_start().starts_with("```") {
                block.push(line);
                if in_code {
                    flush(&mut block, &heading, &mut shown_heading, &mut hits, &mut n);
                }
                in_code = !in_code;
                continue;
            }
            if in_code {
                block.push(line);
                continue;
            }
            if let Some(h) = line.strip_prefix('#') {
                flush(&mut block, &heading, &mut shown_heading, &mut hits, &mut n);
                heading = h.trim_start_matches('#').trim().to_string();
                continue;
            }
            if line.trim().is_empty() {
                flush(&mut block, &heading, &mut shown_heading, &mut hits, &mut n);
            } else {
                block.push(line);
            }
        }
        flush(&mut block, &heading, &mut shown_heading, &mut hits, &mut n);
        if n > 0 {
            md.push_str(&format!("\n## In {name}\n{hits}"));
            found += n;
        }
    }
    if found == 0 {
        md.push_str(&format!("\nNothing about `{topic}` in {}. Help > Language Guides lists every guide; Ctrl+Shift+F searches the project.\n", sources.iter().map(|s| s.0.as_str()).collect::<Vec<_>>().join(" or ")));
    }
    md
}

/// A table cell's text as code: its pipes escaped (a table's columns).
fn md_key(k: &str) -> String {
    format!("`{}`", k.replace('|', "\\|"))
}

/// Help > Vim Keys: each of vi's groups a table (keys, what they do), then
/// Turbine's own (macros, windows, files).
fn vim_help_md() -> String {
    let mut md = String::from("# Vim Keys\n\nOptions > Keymap > Vim turns these on. A count first repeats most of them (`3w`, `5j`); `:` opens the command line (Tab completes, with what each does).\n");
    let table = |md: &mut String, title: &str, rows: &[(&str, &str)]| {
        md.push_str(&format!("\n## {title}\n\n| Keys | What they do |\n|:--|:--|\n"));
        for (k, what) in rows {
            md.push_str(&format!("| {} | {} |\n", md_key(k), what.replace('|', "\\|")));
        }
    };
    for (section, keys) in turbine_vi::vi::Vi::help() {
        let title = section.strip_prefix("vi: ").unwrap_or(section);
        let mut t: String = title.chars().take(1).flat_map(char::to_uppercase).collect();
        t.push_str(&title.chars().skip(1).collect::<String>());
        table(&mut md, &t, &keys);
    }
    table(
        &mut md,
        "Turbine's own",
        &[
            ("q{reg} … q", "record a macro"),
            ("[n]@{reg}  @@", "play a macro (@: repeats the last :)"),
            ("Ctrl-W w  Ctrl-W W", "next / previous window"),
            ("Ctrl-W h j k l", "the window to the left, below, above, right"),
            ("Ctrl-W q  o  n", "close / only this one / new window"),
            (":e :w :q :wq :x", "files and windows, as vim"),
            (":sp :vs {file}", "open a file beside this one"),
            (":bn :bp :new :only", "windows as buffers"),
        ],
    );
    md
}

/// Help > Keyboard: every menu's shortcuts (from the menus themselves, so
/// it's never out of date), then the keys no menu shows.
fn keys_help_md(menus: &[Menu], vim: bool) -> String {
    let mut md = String::from("# Keyboard\n\nF10 or Alt and a menu's letter opens the menus; each item's keys are beside it. Ctrl+Shift+P finds any command by name.\n");
    if vim {
        md.push_str("\nThe Vim keymap is on: in Normal mode the letters are vim's (Help > Vim Keys); the Ctrl and F-keys below still work.\n");
    }
    for m in menus {
        let rows: Vec<(String, String)> = m.all_items().into_iter().filter(|i| !i.shortcut.is_empty() && !i.label.is_empty()).map(|i| (i.shortcut.clone(), i.label.replace('~', "").trim_end_matches("...").to_string())).collect();
        if rows.is_empty() {
            continue;
        }
        md.push_str(&format!("\n## {}\n\n| Keys | Does |\n|:--|:--|\n", m.plain_title()));
        for (k, what) in rows {
            md.push_str(&format!("| {} | {} |\n", md_key(&k), what));
        }
    }
    md.push_str("\n## Editing\n\n| Keys | Does |\n|:--|:--|\n");
    for (k, what) in [
        ("Shift+arrows", "select"),
        ("Ctrl+arrows", "a word at a time"),
        ("Alt+click", "another cursor"),
        ("Double / triple / quadruple click", "select a word / line / paragraph (drag for more)"),
        ("Ctrl+Shift+\\", "the matching bracket"),
        ("Ins", "overwrite"),
        ("Tab", "accept the grey suggestion"),
        ("Ctrl+Space", "completions"),
        ("Ctrl+.", "quick fix"),
        ("Alt+Z", "word wrap"),
        ("Ctrl+\\", "split the editors"),
        ("Ctrl+= Ctrl+- Ctrl+0", "zoom the text (the app)"),
    ] {
        md.push_str(&format!("| {} | {} |\n", md_key(k), what));
    }
    md.push_str("\n## Windows and parts\n\n| Keys | Does |\n|:--|:--|\n");
    for (k, what) in [
        ("Alt+1 … Alt+9", "go to a window by its number"),
        ("Ctrl+B", "the side bar"),
        ("Ctrl+J", "the panel"),
        ("Ctrl+`", "a terminal"),
        ("Ctrl+L", "the AI chat"),
        ("Ctrl+.  (in the chat)", "Ask or Agent"),
        ("Esc", "back to the editor"),
        ("Drag a title / an edge", "move / resize a window"),
    ] {
        md.push_str(&format!("| {} | {} |\n", md_key(k), what));
    }
    md.push_str("\n## The agent\n\n| Keys | Does |\n|:--|:--|\n| `Space` | pause or go on |\n| `Esc` | stop it |\n");
    md
}

/// The chat's placeholder while the model starts or thinks.

/// A chat's line colours: the user's turns (from a "## You" heading to the
/// next heading) as a bubble (4), each answer's heading a bar (3).
fn chat_line_colours(doc: &Document) -> Vec<u8> {
    let mut out = Vec::with_capacity(doc.len_lines());
    let mut mine = false;
    for i in 0..doc.len_lines() {
        let l = doc.line(i);
        if let Some(h) = l.strip_prefix("## ") {
            mine = h.starts_with("You");
            out.push(if mine { 4 } else { 3 });
        } else if !mine && (l.starts_with("> ") || l == ">" || l.starts_with("*Thought for") || l.chars().next().is_some_and(|c| ('\u{2800}'..='\u{28ff}').contains(&c)) && l.contains(" thinking")) {
            // (The model's thinking, and its "thinking" line: dim.)
            out.push(5);
        } else {
            out.push(if mine { 4 } else { 0 });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn run(wb: &mut Workbench, cmd: Value) -> Value {
        let (tx, rx) = mpsc::channel();
        wb.request(cmd, tx);
        // (By time, not ticks: optimised builds tick through a count before
        // a background job is done.)
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            wb.tick(Instant::now());
            if let Ok(v) = rx.try_recv() {
                return v;
            }
            std::thread::sleep(Duration::from_micros(200));
        }
        panic!("no reply");
    }

    fn bench() -> Workbench {
        let mut wb = Workbench::new(&[]);
        // (No real language servers in tests unless one asks for one.)
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        wb
    }

    #[test]
    fn agent_types_through_the_ui() {
        let mut wb = bench();
        assert_eq!(run(&mut wb, json!({"cmd": "menu", "path": "File/New Text File"}))["ok"], true);
        assert_eq!(wb.windows.len(), 2);
        run(&mut wb, json!({"cmd": "type", "text": "hello\nworld"}));
        assert_eq!(run(&mut wb, json!({"cmd": "text"}))["text"], "hello\nworld");
        run(&mut wb, json!({"cmd": "key", "key": "Ctrl+A"}));
        run(&mut wb, json!({"cmd": "key", "key": "Ctrl+X"}));
        assert_eq!(wb.clipboard, "hello\nworld");
    }

    #[test]
    fn agent_picks_a_color_scheme_in_a_dialog() {
        let mut wb = bench();
        run(&mut wb, json!({"cmd": "menu", "path": "File/Preferences/Theme..."}));
        assert!(wb.dialog.is_some());
        run(&mut wb, json!({"cmd": "click", "target": "listitem:QBasic / MS-DOS Edit"}));
        let r = run(&mut wb, json!({"cmd": "click", "target": "button:OK"}));
        assert_eq!(r["ok"], true);
        assert_eq!(wb.theme.scheme.name, "QBasic");
    }

    #[test]
    fn the_theme_dialog_previews_and_cancel_goes_back() {
        let mut wb = bench();
        run(&mut wb, json!({"cmd": "menu", "path": "File/Preferences/Theme..."}));
        run(&mut wb, json!({"cmd": "click", "target": "listitem:VS Code Light"}));
        assert_eq!((wb.theme.style.name, wb.theme.scheme.name), ("VS Code", "VS Code Light"), "shown as you move");
        keys(&mut wb, &["Esc"]);
        assert_eq!(wb.theme.name(), "Turbo Vision", "Cancel goes back");
        run(&mut wb, json!({"cmd": "menu", "path": "File/Preferences/Theme..."}));
        run(&mut wb, json!({"cmd": "click", "target": "listitem:VS Code Dark"}));
        run(&mut wb, json!({"cmd": "click", "target": "button:OK"}));
        assert_eq!(wb.theme.name(), "VS Code Dark");
        assert!(wb.theme.style.overlay_scroll);
    }

    #[test]
    fn vs_codes_slider_shows_when_the_editor_scrolls() {
        let dir = std::env::temp_dir().join(format!("turbine-slider-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("long.txt");
        std::fs::write(&f, (0..300).map(|i| format!("line {i}\n")).collect::<String>()).unwrap();
        let mut wb = Workbench::new(std::slice::from_ref(&f));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        wb.apply_theme(Theme::named("VS Code Dark").unwrap());
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        let sliders = |s: &Surface| (0..30).flat_map(|y| (0..100).map(move |x| (x, y))).filter(|&(x, y)| s.get(x, y).is_some_and(|c| c.text.starts_with('\u{10FF00}') || c.text.starts_with('\u{10FF01}') || c.text.starts_with('\u{10FF02}'))).count();
        assert_eq!(sliders(&surf), 0, "hidden until it scrolls");
        keys(&mut wb, &["PgDn"]);
        wb.render(&mut surf);
        assert!(sliders(&surf) > 0, "{}", surf.to_text());
        // (At the desktop app's size, with the side bar and panel, too.)
        wb.dispatch(Event::Resize(170, 45));
        let mut surf = Surface::new(170, 45);
        wb.render(&mut surf);
        keys(&mut wb, &["PgDn"]);
        wb.render(&mut surf);
        let at: Vec<(i32, i32)> = (0..45).flat_map(|y| (0..170).map(move |x| (x, y))).filter(|&(x, y)| surf.get(x, y).is_some_and(|c| c.text.chars().next().is_some_and(|ch| ('\u{10FF00}'..='\u{10FF07}').contains(&ch)))).collect();
        let r = wb.windows[wb.editor_index().unwrap()].win.rect;
        assert!(!at.is_empty() && at.iter().all(|p| p.0 == r.right() - 1), "on the editor's right edge: {at:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_trims_ends_and_auto_saves() {
        let dir = std::env::temp_dir().join(format!("turbine-saveprefs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.txt");
        std::fs::write(&f, "one").unwrap();
        let mut wb = Workbench::new(std::slice::from_ref(&f));
        wb.driver.cps = 0.0;
        wb.setting_set("trim_on_save", "on");
        wb.setting_set("final_newline", "on");
        keys(&mut wb, &["End"]);
        run(&mut wb, json!({"cmd": "type", "text": "  "}));
        wb.run_command("file.save");
        wait_until(&mut wb, "the write", |wb| wb.saves_pending == 0);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "one\n");
        // Auto-close off: brackets typed as they are.
        wb.setting_set("auto_close", "off");
        keys(&mut wb, &["Ctrl+End"]);
        run(&mut wb, json!({"cmd": "type", "text": "f("}));
        assert_eq!(wb.windows[wb.editor_index().unwrap()].ed.doc.line(1), "f(");
        // (Tab size is every editor's at once: not changed here, where
        // other tests run alongside.)
        keys(&mut wb, &["Home", "Tab"]);
        assert_eq!(wb.windows[wb.editor_index().unwrap()].ed.doc.line(1), "    f(");
        // After Delay: saved a second after the typing stops.
        wb.setting_set("auto_save", "After Delay");
        wb.last_input = Some(Instant::now() - Duration::from_secs(2));
        wb.tick(Instant::now());
        wait_until(&mut wb, "the write", |wb| wb.saves_pending == 0);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "one\n    f(\n");
        wb.setting_set("auto_save", "Off");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zen_mode_status_bar_and_full_screen() {
        let mut wb = bench();
        wb.dispatch(Event::Resize(100, 30));
        let editors = |wb: &Workbench| wb.layout().editors;
        let before = (wb.shell.dock.left.visible, wb.shell.dock.bottom.visible, editors(&wb));
        // The status bar off: its row goes to the editors.
        let h = editors(&wb).h;
        wb.run_command("view.status_bar");
        assert_eq!(editors(&wb).h, h + 1);
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        assert!(!surf.to_text().lines().last().unwrap().contains("Ln "), "no status line");
        wb.run_command("view.status_bar");
        // Zen: only the editors, full screen; Esc Esc and all is back.
        wb.run_command("view.zen");
        assert!(!wb.shell.dock.left.visible && !wb.shell.dock.bottom.visible && !wb.shell.status_bar);
        assert_eq!(wb.take_window_op(), 6);
        keys(&mut wb, &["Esc", "Esc"]);
        assert!(wb.shell.zen.is_none());
        assert_eq!((wb.shell.dock.left.visible, wb.shell.dock.bottom.visible, editors(&wb)), before);
        assert_eq!(wb.take_window_op(), 7);
        keys(&mut wb, &["F11"]);
        assert_eq!(wb.take_window_op(), 5);
    }

    #[test]
    fn the_welcome_page_starts_things() {
        let mut wb = bench();
        wb.dispatch(Event::Resize(100, 30));
        run(&mut wb, json!({"cmd": "menu", "path": "Help/Welcome"}));
        wait_until(&mut wb, "the page", |wb| wb.welcome_job.is_none() && wb.windows.iter().any(|w| w.win.title == "HELP: Welcome") && !wb.preview_busy());
        let i = wb.windows.iter().rposition(|w| w.win.title == "HELP: Welcome").expect("the Welcome page");
        let text = wb.windows[i].ed.doc.rope.to_string();
        assert!(text.contains("New Text File") && text.contains("Command Palette"), "{text}");
        // A link runs its command: New Text File opens an editor.
        let line = text.lines().position(|l| l.contains("New Text File")).unwrap();
        let col = text.lines().nth(line).unwrap().find("New").unwrap();
        let w = wb.windows.remove(i);
        wb.windows.push(w);
        let ed = &mut wb.windows.last_mut().unwrap().ed;
        ed.cursor = ed.doc.line_byte_to_char(line, col);
        let n = wb.windows.len();
        assert!(wb.follow_link());
        assert_eq!(wb.windows.len(), n + 1);
        assert!(wb.windows.last().unwrap().ed.doc.path.is_none() && wb.windows.last().unwrap().special.is_none());
    }

    /// Every language's support, as a table (cargo test -- --ignored
    /// language_coverage --nocapture).
    #[test]
    #[ignore]
    fn language_coverage() {
        let index = std::fs::read_dir(std::env::var("HOME").unwrap() + "/.cache/turbine")
            .ok()
            .and_then(|rd| rd.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "index")))
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        let mut langs = turbine_syntax::grammars::known();
        for (l, _) in turbine_syntax::BUILTIN {
            if !langs.iter().any(|x| x == l) {
                langs.push(l.to_string());
            }
        }
        langs.sort();
        let (mut n, mut lsp, mut dap, mut chk, mut ind) = (0, 0, 0, 0, 0);
        println!("{:<22} {:<28} {:<16} {:<14} {}", "language", "language server", "debugger", "check", "indent");
        for l in &langs {
            let s = turbine_services::lsp::server_names(l);
            let d = turbine_services::dap::adapter_names(l);
            let c = turbine_services::build::check_tools(l);
            let q = index.contains(&format!("/queries/{l}/indents.scm"));
            n += 1;
            lsp += usize::from(!s.is_empty());
            dap += usize::from(!d.is_empty());
            chk += usize::from(!c.is_empty());
            ind += usize::from(q);
            println!("{:<22} {:<28} {:<16} {:<14} {}", l, s.first().copied().unwrap_or("-"), d.first().copied().unwrap_or("-"), c.first().copied().unwrap_or("-"), if q { "queries" } else { "-" });
        }
        println!("TOTAL {n}: servers {lsp}, debuggers {dap}, checks {chk}, indent queries {ind}");
    }

    #[test]
    fn a_big_file_loads_in_the_background_at_its_line() {
        let dir = std::env::temp_dir().join(format!("turbine-big-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("big.txt");
        std::fs::write(&f, (0..100_000).map(|i| format!("line {i} of a big file\n")).collect::<String>()).unwrap();
        let mut wb = bench();
        wb.goto_file(&f, Some(5000), 0);
        let w = wb.windows.last().unwrap();
        assert_eq!(w.special, Some("loading"), "a loading window at once");
        wait_until(&mut wb, "the file", |wb| wb.loading.is_empty());
        let w = wb.windows.last().unwrap();
        assert!(w.special.is_none() && w.ed.doc.path.as_deref() == Some(f.as_path()));
        assert_eq!(w.ed.cursor_line_col().0, 5000, "at the line asked for");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_target_fails_cleanly() {
        let mut wb = bench();
        let r = run(&mut wb, json!({"cmd": "click", "target": "button:Nope"}));
        assert_eq!(r["ok"], false);
    }

    fn keys(wb: &mut Workbench, chords: &[&str]) {
        for c in chords {
            assert_eq!(run(wb, json!({"cmd": "key", "key": c}))["ok"], true, "{c}");
        }
    }

    /// The Open dialog as drawn (cargo test -- --ignored open_dialog_looks --nocapture).
    #[test]
    #[ignore]
    fn open_dialog_looks() {
        let mut wb = bench();
        wb.dispatch(Event::Resize(130, 40));
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        wb.open_dialog(dir);
        wait_until(&mut wb, "the folder", |wb| wb.file_dlg.as_ref().is_some_and(|f| !f.busy() && !f.entries.is_empty()));
        keys(&mut wb, &["Tab", "Down", "Down"]);
        wb.tick(Instant::now());
        wait_until(&mut wb, "details", |wb| wb.file_dlg.as_ref().is_some_and(|f| !f.busy()));
        let mut surf = Surface::new(130, 40);
        wb.render(&mut surf);
        println!("{}", surf.to_text());
    }

    #[test]
    fn file_dialog_opens_and_saves_as() {
        let dir = std::env::temp_dir().join(format!("turbine-fdlg-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/hello.bas"), "PRINT \"HI\"\r\n").unwrap();
        let mut wb = bench();
        wb.open_dialog(dir.clone());
        // Into "sub/" by typing its name and Enter, then a file by filter.
        run(&mut wb, json!({"cmd": "type", "text": "sub"}));
        keys(&mut wb, &["Enter"]);
        assert!(wb.file_dlg.as_ref().unwrap().dir.ends_with("sub"));
        // (The folder is read in the background: its files come a moment later.)
        wait_until(&mut wb, "the folder's files", |wb| wb.file_dlg.as_ref().is_some_and(|f| !f.busy() && !f.entries.is_empty()));
        run(&mut wb, json!({"cmd": "type", "text": "hel"}));
        keys(&mut wb, &["Enter"]);
        assert!(wb.dialog.is_none());
        assert_eq!(run(&mut wb, json!({"cmd": "text"}))["text"], "PRINT \"HI\"\n");
        // Save As over an existing file asks first; CP437 + CRLF chosen.
        std::fs::write(dir.join("out.txt"), "old").unwrap();
        wb.save(true);
        let d = wb.dialog.as_mut().unwrap();
        assert_eq!(d.value("fname").as_deref(), Some("hello.bas"));
        d.set_value("fname", &dir.join("out.txt").display().to_string());
        for p in &mut d.controls {
            if let turbine_ui::dialog::Control::Combo { id, selected, .. } = &mut p.control {
                *selected = if id == "encoding" { 4 } else { 1 };
            }
        }
        keys(&mut wb, &["Enter"]);
        assert!(wb.overwrite_q.is_some());
        keys(&mut wb, &["Alt+Y"]);
        assert!(wb.dialog.is_none() && wb.overwrite_q.is_none());
        assert_eq!(std::fs::read(dir.join("out.txt")).unwrap(), b"PRINT \"HI\"\r\n");
        assert_eq!(wb.recent_dirs.first(), Some(&std::fs::canonicalize(&dir).unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn window_scroll_bar_drags_to_the_end() {
        let mut wb = bench();
        let text: String = (0..300).map(|i| format!("line {i}\n")).collect();
        run(&mut wb, json!({"cmd": "type", "text": text}));
        keys(&mut wb, &["Ctrl+Home"]);
        let r = wb.windows.last().unwrap().win.rect;
        let m = |kind, y| Event::Mouse(MouseEvent { kind, pos: Point::new(r.right() - 1, y), mods: Mods::NONE });
        // (The bar scrolls the view; the cursor stays.)
        let line = |wb: &Workbench| wb.windows.last().unwrap().ed.scroll_y;
        // Grab the thumb at the top and drag it past the bottom.
        wb.dispatch(m(MouseKind::Down(Button::Left), r.y + 2));
        assert_eq!(line(&wb), 0);
        wb.dispatch(m(MouseKind::Drag(Button::Left), r.y + r.h / 2));
        let mid = line(&wb);
        assert!(mid > 100 && mid < 200, "{mid}");
        wb.dispatch(m(MouseKind::Drag(Button::Left), r.bottom() + 3));
        wb.dispatch(m(MouseKind::Up(Button::Left), r.bottom() + 3));
        let shown = (wb.windows.last().unwrap().ed.area().h.max(1)) as usize;
        let end = line(&wb);
        assert_eq!(end, 301 - shown);
        assert_eq!(wb.windows.last().unwrap().ed.cursor, 0);
        // The up arrow steps back a line.
        wb.dispatch(m(MouseKind::Down(Button::Left), r.y + 1));
        wb.dispatch(m(MouseKind::Up(Button::Left), r.y + 1));
        assert_eq!(line(&wb), end - 1);
    }

    #[test]
    fn vims_command_line_lists_what_it_could_be() {
        let mut wb = bench();
        wb.set_keymap(Keymap::Vim);
        run(&mut wb, json!({"cmd": "type", "text": ":wri"}));
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        let t = surf.to_text();
        assert!(t.contains("write"), "{t}");
        keys(&mut wb, &["Esc"]);
    }

    #[test]
    fn vim_yanks_reach_the_clipboard_and_paste_from_it() {
        let mut wb = bench();
        wb.set_keymap(Keymap::Vim);
        run(&mut wb, json!({"cmd": "type", "text": "ihello world"}));
        keys(&mut wb, &["Esc"]);
        run(&mut wb, json!({"cmd": "type", "text": "0yw"}));
        assert_eq!(wb.clipboard, "hello ");
        assert_eq!(wb.take_clipboard().as_deref(), Some("hello "), "to the desktop's");
        // What the desktop copied, p pastes.
        wb.set_clipboard("XY".into());
        run(&mut wb, json!({"cmd": "type", "text": "$p"}));
        assert_eq!(run(&mut wb, json!({"cmd": "text"}))["text"], "hello worldXY");
        // A line yanked pastes as a line.
        run(&mut wb, json!({"cmd": "type", "text": "yyp"}));
        assert_eq!(run(&mut wb, json!({"cmd": "text"}))["text"], "hello worldXY\nhello worldXY");
    }

    #[test]
    fn vim_undo_stops_at_the_file_as_opened() {
        let (dir, mut wb) = project("vimundo");
        wb.set_keymap(Keymap::Vim);
        wb.goto_file(&dir.join("notes.md"), Some(0), 0);
        run(&mut wb, json!({"cmd": "type", "text": "ix"}));
        keys(&mut wb, &["Esc"]);
        run(&mut wb, json!({"cmd": "type", "text": "uuuuu"}));
        assert_eq!(wb.windows.last().unwrap().ed.doc.rope.to_string(), "# Notes\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vim_edits_saves_and_quits() {
        let mut wb = bench();
        wb.set_keymap(Keymap::Vim);
        run(&mut wb, json!({"cmd": "type", "text": "ihello world"}));
        keys(&mut wb, &["Esc"]);
        run(&mut wb, json!({"cmd": "type", "text": "0dwyyp"}));
        assert_eq!(run(&mut wb, json!({"cmd": "text"}))["text"], "world\nworld");
        // Macro: append ";" to each line.
        run(&mut wb, json!({"cmd": "type", "text": "ggqqA;"}));
        keys(&mut wb, &["Esc"]);
        run(&mut wb, json!({"cmd": "type", "text": "jq@q"}));
        assert_eq!(run(&mut wb, json!({"cmd": "text"}))["text"], "world;\nworld;");
        // :w to a file, then :q closes the window and, being the last, quits.
        let dir = std::env::temp_dir().join(format!("turbine-vim-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("out.txt");
        run(&mut wb, json!({"cmd": "type", "text": format!(":w {}", f.display())}));
        keys(&mut wb, &["Enter"]);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "world;\nworld;");
        run(&mut wb, json!({"cmd": "type", "text": ":q"}));
        keys(&mut wb, &["Enter"]);
        assert!(wb.should_quit());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vim_refuses_to_quit_with_changes_and_menus_still_work() {
        let mut wb = bench();
        wb.set_keymap(Keymap::Vim);
        run(&mut wb, json!({"cmd": "type", "text": "ix"}));
        keys(&mut wb, &["Esc"]);
        run(&mut wb, json!({"cmd": "type", "text": ":q"}));
        keys(&mut wb, &["Enter"]);
        assert!(!wb.should_quit());
        assert!(wb.message.as_ref().unwrap().0.starts_with("E37"));
        // Ctrl-W n opens a window; F6 and menus work in vim mode.
        keys(&mut wb, &["Ctrl+W", "n"]);
        assert_eq!(wb.windows.len(), 2);
        run(&mut wb, json!({"cmd": "menu", "path": "View/Editor Layout/Tile"}));
        let snap = run(&mut wb, json!({"cmd": "snapshot"}));
        assert!(snap.to_string().contains("vim NORMAL"));
    }

    #[test]
    fn narrow_menu_bar_fits_or_stays_reachable() {
        let mut wb = bench();
        // (VS Code's menus and Borland's together: 84 columns for all.)
        wb.dispatch(Event::Resize(84, 25));
        let rects = wb.menubar.title_rects();
        assert!(rects.iter().all(|r| r.right() <= 84));
        assert!(rects.iter().all(|r| r.w > 0), "all menus fit at 84 columns");
        wb.dispatch(Event::Resize(40, 25));
        keys(&mut wb, &["Alt+H"]);
        assert!(wb.menubar.open.is_some(), "Help opens from the keyboard even when it doesn't fit");
    }

    #[test]
    fn terminal_programs_get_the_mouse_and_kitty_keys() {
        let (dir, mut wb) = project("termio");
        keys(&mut wb, &["Ctrl+`"]);
        let tid = wb.windows.last().unwrap().win.id;
        let screen = |wb: &Workbench| wb.windows.iter().find(|w| w.win.id == tid).map(|w| w.term_text.clone()).unwrap_or_default();
        let pump = |wb: &mut Workbench, what: &str, f: &dyn Fn(&str) -> bool| {
            let t = Instant::now();
            loop {
                wb.tick(Instant::now());
                let s = screen(wb);
                if f(&s) {
                    break;
                }
                assert!(t.elapsed() < Duration::from_secs(8), "{what}: {s}");
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        pump(&mut wb, "a prompt", &|s| !s.trim().is_empty());
        // A program asking for SGR mouse reports and kitty's keys.
        for c in "printf '\\033[?1000h\\033[?1006h\\033[>1u'; echo READY; cat -v\n".chars() {
            wb.event(Event::Key(KeyEvent::new(if c == '\n' { Key::Enter } else { Key::Char(c) }, Mods::NONE)));
        }
        pump(&mut wb, "ready", &|s| s.lines().any(|l| l.trim() == "READY"));
        let inner = wb.windows.iter().find(|w| w.win.id == tid).unwrap().win.inner();
        let at = Point::new(inner.x + 3, inner.y + 2);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: at, mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: at, mods: Mods::NONE }));
        pump(&mut wb, "the click reported", &|s| s.contains("^[[<0;4;3M"));
        // Kitty: Esc is CSI 27 u (disambiguated).
        wb.event(Event::Key(KeyEvent::new(Key::Esc, Mods::NONE)));
        wb.event(Event::Key(KeyEvent::new(Key::Enter, Mods::NONE)));
        pump(&mut wb, "kitty's Esc", &|s| s.contains("^[[27u"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn terminal_runs_a_shell_command_the_agent_types() {
        let mut wb = bench();
        wb.new_terminal(vec!["sh".into()]);
        let (tx, rx) = mpsc::channel();
        wb.request(json!({"cmd": "type", "text": "echo turbine-$((6*7))\n"}), tx.clone());
        wb.request(json!({"cmd": "wait", "text": "turbine-42", "timeout_ms": 5000}), tx);
        let start = Instant::now();
        let mut replies = Vec::new();
        while replies.len() < 2 && start.elapsed() < Duration::from_secs(8) {
            wb.tick(Instant::now());
            replies.extend(rx.try_iter());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(replies.len(), 2, "{replies:?}");
        assert!(replies.iter().all(|r| r["ok"] == true), "{replies:?}");
        let snap = run(&mut wb, json!({"cmd": "snapshot"}));
        assert!(snap.to_string().contains("\"role\":\"terminal\""));
        // Its screen drew into the window.
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        assert!(surf.to_text().contains("turbine-42"), "{}", surf.to_text());
    }

    #[test]
    fn terminal_drag_selects_and_copies() {
        let mut wb = bench();
        wb.new_terminal(vec!["sh".into(), "-c".into(), "printf 'alpha beta gamma\\n'; exec cat".into()]);
        let start = Instant::now();
        let mut surf = Surface::new(100, 30);
        let (x0, y) = loop {
            wb.tick(Instant::now());
            wb.render(&mut surf);
            let text = surf.to_text();
            if let Some((row, line)) = text.lines().enumerate().find(|(_, l)| l.contains("alpha beta")) {
                break (line.chars().take_while(|_| true).collect::<String>().find("alpha").map(|b| line[..b].chars().count()).unwrap() as i64, row as i64);
            }
            assert!(start.elapsed() < Duration::from_secs(5), "no output: {text}");
            std::thread::sleep(Duration::from_millis(10));
        };
        // Drag from "beta" to the end of "gamma".
        let r = run(&mut wb, json!({"cmd": "drag", "from": [x0 + 6, y], "to": [x0 + 15, y]}));
        assert_eq!(r["ok"], true);
        assert_eq!(wb.clipboard, "beta gamma");
        assert_eq!(wb.clipboard_out.as_deref(), Some("beta gamma"));
        // Shift+Insert pastes it back into the program (cat echoes it).
        run(&mut wb, json!({"cmd": "key", "key": "Shift+Insert"}));
        let start = Instant::now();
        loop {
            wb.tick(Instant::now());
            if wb.windows.last().unwrap().term_text.matches("beta gamma").count() >= 2 {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "{}", wb.windows.last().unwrap().term_text);
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn terminal_reports_clicks_to_programs_that_ask() {
        let mut wb = bench();
        let script = "printf '\\033[?1000h\\033[?1006hready\\n'; stty -icanon -echo; exec cat -v";
        wb.new_terminal(vec!["sh".into(), "-c".into(), script.into()]);
        let start = Instant::now();
        while !wb.windows.last().unwrap().term_text.contains("ready") {
            wb.tick(Instant::now());
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(100)); // let stty run
        let inner = wb.windows.last().unwrap().win.inner();
        run(&mut wb, json!({"cmd": "click", "x": inner.x + 4, "y": inner.y + 2}));
        let start = Instant::now();
        loop {
            wb.tick(Instant::now());
            let t = &wb.windows.last().unwrap().term_text;
            if t.contains("^[[<0;5;3M") && t.contains("^[[<0;5;3m") {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "{t}");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(wb.clipboard.is_empty(), "a reported click doesn't select");
    }

    #[test]
    fn opening_a_file_highlights_on_the_first_tick() {
        let (dir, mut wb) = project("firsttickhl");
        wb.open_path(&dir.join("src/main.rs"));
        wb.tick(Instant::now());
        let w = wb.windows.last().unwrap();
        assert_eq!(w.lang.as_deref(), Some("rust"));
        assert!(!w.ed.highlights.is_empty(), "highlighted on the very first tick without an uncolored frame");
        assert_eq!(wb.hl_pending, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rust_file_is_highlighted_in_borland_colours() {
        let dir = std::env::temp_dir().join(format!("turbine-hl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("main.rs");
        std::fs::write(&f, "fn main() { let s = \"hi\"; } // done\n").unwrap();
        let mut wb = Workbench::new(&[f]);
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        let start = Instant::now();
        while wb.windows[0].ed.highlights.is_empty() {
            wb.tick(Instant::now());
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        let fg_of = |needle: &str| {
            for y in 0..surf.h {
                let row: String = (0..surf.w).map(|x| surf.get(x, y).unwrap().text.clone()).collect();
                if let Some(i) = row.find(needle) {
                    let x = row[..i].chars().count() as i32;
                    return surf.get(x, y).unwrap().style.fg;
                }
            }
            panic!("{needle} not on screen");
        };
        use turbine_ui::theme::vga;
        assert_eq!(fg_of("fn main"), vga::WHITE);
        assert_eq!(fg_of("\"hi\""), vga::LIGHT_CYAN);
        assert_eq!(fg_of("// done"), vga::LIGHT_GRAY);
        assert!(wb.status.info.contains("  Rust  1:1"), "{}", wb.status.info);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn wait_until(wb: &mut Workbench, what: &str, mut f: impl FnMut(&mut Workbench) -> bool) {
        let start = Instant::now();
        while !f(wb) {
            wb.tick(Instant::now());
            assert!(
                start.elapsed() < Duration::from_secs(15),
                "timed out waiting for {what}: said {:?}, lsp requests {:?}, search {:?} busy {}, front {:?}",
                wb.message,
                wb.lsp_requests.keys().collect::<Vec<_>>(),
                wb.shell.search.status,
                wb.shell.search.busy(),
                wb.windows.last().map(|w| (&w.win.title, &w.lsp_key, w.special))
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A project folder with a few files, and a workbench on it.
    fn project(tag: &str) -> (PathBuf, Workbench) {
        let dir = std::env::temp_dir().join(format!("turbine-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/main.rs"), "fn main() {\n    let needle = 1;\n}\n").unwrap();
        std::fs::write(dir.join("notes.md"), "# Notes\n").unwrap();
        let dir = std::fs::canonicalize(&dir).unwrap();
        let mut wb = Workbench::new(&[dir.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(120, 36));
        (dir, wb)
    }

    fn title(wb: &Workbench) -> String {
        wb.windows.iter().rev().find(|w| w.dock.is_none()).map(|w| w.ed.doc.title()).unwrap_or_default()
    }

    #[test]
    fn explorer_opens_files_from_the_keyboard_and_the_agent() {
        let (dir, mut wb) = project("explorer");
        wait_until(&mut wb, "the explorer listing", |wb| wb.shell.explorer.list.rows.len() >= 4);
        keys(&mut wb, &["Ctrl+Shift+E"]);
        assert_eq!(wb.shell.focus, Focus::View(crate::dock::Tab::Explorer));
        // src/ opens, then main.rs (type-ahead, Enter).
        keys(&mut wb, &["s", "Enter"]);
        wait_until(&mut wb, "src listed", |wb| wb.shell.explorer.list.rows.iter().any(|r| r.text == "main.rs"));
        keys(&mut wb, &["Down", "Enter"]);
        assert_eq!(title(&wb), "main.rs");
        assert_eq!(wb.shell.focus, Focus::Editors);
        // The agent clicks notes.md in the tree (a double-click opens).
        let r = run(&mut wb, json!({"cmd": "click", "target": "listitem:notes.md"}));
        assert_eq!(r["ok"], true, "{r}");
        run(&mut wb, json!({"cmd": "click", "target": "listitem:notes.md"}));
        assert_eq!(title(&wb), "notes.md");
        // Two editors: two tabs; clicking the first brings it back.
        run(&mut wb, json!({"cmd": "click", "target": "tab:main.rs"}));
        assert_eq!(title(&wb), "main.rs");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ctrl_l_opens_the_chat_in_vim_mode_too() {
        let (dir, mut wb) = project("vimchat");
        wb.set_keymap(Keymap::Vim);
        wb.goto_file(&dir.join("src/main.rs"), Some(0), 0);
        keys(&mut wb, &["Ctrl+L"]);
        assert!(wb.shell.dock.right.visible, "the chat side bar shows");
        assert_eq!(wb.shell.focus, Focus::Chat);
        run(&mut wb, json!({"cmd": "type", "text": "hi"}));
        assert_eq!(wb.shell.chat_box.text, "hi");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_chat_side_bar_shares_the_editors_border() {
        let (dir, mut wb) = project("oneborder");
        std::fs::write(dir.join("long.txt"), "x\n".repeat(300)).unwrap();
        wb.goto_file(&dir.join("long.txt"), Some(0), 0);
        wb.run_command("view.secondary");
        wb.focus_editor();
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let right = wb.layout().right.unwrap();
        let ed = wb.windows.iter().rev().find(|w| w.dock.is_none()).unwrap().win.rect;
        assert_eq!(ed.right() - 1, right.x, "one column between them");
        let y = ed.y + ed.h / 2;
        let col = |x: i32| surf.get(x, y).unwrap().text.clone();
        // (The shared edge is the side bar's; the editor's bar a column in;
        // no second line anywhere beside them.)
        assert!(["│", "║"].contains(&col(right.x).as_str()), "{:?}", col(right.x));
        assert!(["▒", "░", "█", "▓"].contains(&col(right.x - 1).as_str()), "{:?}", col(right.x - 1));
        assert!(!["│", "║"].contains(&col(right.x + 1).as_str()) && !["│", "║"].contains(&col(right.x - 2).as_str()));
        // The edge drags to resize the side bar, beside the editor's rows too.
        let w0 = right.w;
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(right.x, y), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Drag(Button::Left), pos: Point::new(right.x - 6, y), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(right.x - 6, y), mods: Mods::NONE }));
        assert_eq!(wb.layout().right.unwrap().w, w0 + 6);
        // And the editor's bar still scrolls it: a click low on its track.
        wb.render(&mut surf);
        let ed = wb.windows.iter().rev().find(|w| w.dock.is_none()).unwrap().win.rect;
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(ed.right() - 2, ed.bottom() - 4), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(ed.right() - 2, ed.bottom() - 4), mods: Mods::NONE }));
        assert!(wb.windows.iter().rev().find(|w| w.dock.is_none()).unwrap().ed.scroll_y > 100);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_chat_tells_you_from_the_ai() {
        let doc = Document::from_str("# AI Chat\n\n## You\n\nwhy?\n\n## inkling-2-mini\n\nbecause\n");
        assert_eq!(chat_line_colours(&doc), vec![0, 0, 4, 4, 4, 4, 3, 0, 0, 0]);
    }

    #[test]
    fn the_chat_picks_its_model_and_how_hard_it_thinks() {
        let (dir, mut wb) = project("pickers");
        let m = |name: &str, label: &str, cloud: bool| ai::Model { provider: "p".into(), name: name.into(), label: label.into(), cloud, chat: true, base: "http://127.0.0.1:9/v1".into(), ..Default::default() };
        wb.set_ai(Ai::with_models(vec![m("service:x/inkling-2-mini", "Inkling 2 Mini", false), m("claude/sonnet", "Claude Code sonnet", true)]));
        wb.run_command("view.secondary");
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let r = wb.layout().right.unwrap();
        let pickers = wb.chat_pickers(r);
        assert!(pickers[0].2.contains("Inkling 2 Mini") && pickers[1].2.contains("Default"), "{pickers:?}");
        // The model's list: a click, the cloud one marked, picked.
        let at = Point::new(pickers[0].0.x + 1, pickers[0].0.y);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: at, mods: Mods::NONE }));
        let (popup, _, acts) = wb.status_menu.take().expect("the model list");
        assert_eq!(popup.items[1].0, "☁ Claude Code sonnet");
        wb.status_choice(&acts[1]);
        assert_eq!(wb.chat_model().unwrap().name, "claude/sonnet");
        // Thinking: High goes with every request.
        let at = Point::new(wb.chat_pickers(r)[1].0.x + 1, r.bottom() - 3);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: at, mods: Mods::NONE }));
        let (_, _, acts) = wb.status_menu.take().expect("the thinking list");
        wb.status_choice(acts.iter().find(|a| a.ends_with(":high")).unwrap());
        assert_eq!(wb.ai.as_ref().unwrap().thinking.as_deref(), Some("high"));
        assert!(wb.chat_pickers(r)[1].2.contains("High"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn maximize_all_undoes_tile() {
        let (dir, mut wb) = project("maxall");
        wb.goto_file(&dir.join("src/main.rs"), Some(0), 0);
        wb.goto_file(&dir.join("notes.md"), Some(0), 0);
        wb.run_command("window.tile");
        assert!(wb.windows.iter().filter(|w| w.dock.is_none()).all(|w| !w.win.zoomed));
        wb.run_command("window.maximize_all");
        let ed: Vec<_> = wb.windows.iter().filter(|w| w.dock.is_none()).collect();
        assert!(ed.len() >= 2 && ed.iter().all(|w| w.win.zoomed && w.win.rect == ed[0].win.rect));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn topic_search_finds_the_word_in_the_guides() {
        let guide = "# Rust\n\n## Loops\n\nUse `loop` for ever.\n\nA for loop: for x in v.\n\n## Matching\n\nmatch on enums.\n\n```rust\nmatch x { _ => {} }\n```\n";
        let md = topic_page("Topic: match", "match", &[("Rust".into(), guide.into()), ("Turbine".into(), "# Turbine\n\nNothing here.\n".into())]);
        assert!(md.contains("## In Rust") && md.contains("### Matching") && md.contains("match x { _ => {} }"), "{md}");
        assert!(!md.contains("Loops") && !md.contains("In Turbine"), "whole words, only where it is: {md}");
        let none = topic_page("Topic: zzz", "zzz", &[("Rust".into(), guide.into())]);
        assert!(none.contains("Nothing about `zzz` in Rust"));
        // With no word at the cursor: it asks.
        let mut wb = bench();
        wb.run_command("help.topic");
        assert_eq!(wb.dialog.as_ref().map(|d| d.kind.as_str()), Some("topic"));
    }

    #[test]
    fn the_secondary_side_bar_button_opens_the_chat() {
        let (dir, mut wb) = project("rightbar");
        assert!(wb.shell.dock.right.tabs.is_empty());
        wb.run_command("view.secondary");
        assert!(wb.shell.dock.right.visible && !wb.shell.dock.right.tabs.is_empty());
        assert_eq!(wb.shell.focus, Focus::Chat);
        wb.run_command("view.secondary");
        assert!(!wb.shell.dock.right.visible);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn panel_terminal_and_chat_dock_and_toggle() {
        let (dir, mut wb) = project("panel");
        assert!(!wb.shell.dock.bottom.visible);
        keys(&mut wb, &["Ctrl+`"]);
        assert!(wb.shell.dock.bottom.visible);
        let t = wb.windows.last().unwrap();
        assert!(t.term.is_some() && t.dock == Some(Side::Bottom), "a docked terminal in front");
        let panel = wb.layout().bottom.unwrap();
        assert!(panel.contains_rect(wb.windows.last().unwrap().win.rect), "the terminal fills the panel");
        // Ctrl+J hides the panel; the editor gets the keys back.
        keys(&mut wb, &["Ctrl+J"]);
        assert!(!wb.shell.dock.bottom.visible);
        // Ctrl+L: the chat at the right, typing into its field.
        keys(&mut wb, &["Ctrl+L"]);
        assert!(wb.shell.dock.right.visible);
        assert_eq!(wb.shell.focus, Focus::Chat);
        run(&mut wb, json!({"cmd": "type", "text": "hi"}));
        assert_eq!(wb.shell.chat_box.text, "hi");
        let tree = wb.tree();
        assert_eq!(tree.find_target("chat.input").and_then(|n| n.value.clone()).as_deref(), Some("hi"));
        keys(&mut wb, &["Esc"]);
        assert_eq!(wb.shell.focus, Focus::Editors);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_server_refused_in_one_folder_still_starts_in_another() {
        let (dir, mut wb) = project("lspgood");
        let bad = std::env::temp_dir().join(format!("turbine-lspbad-{}", std::process::id()));
        std::fs::create_dir_all(bad.join("src")).unwrap();
        std::fs::write(bad.join("Cargo.toml"), "[package]\nname = \"bad\"\n").unwrap();
        std::fs::write(bad.join("src/lib.rs"), "fn x() {}\n").unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"good\"\n").unwrap();
        // The server refuses the bad folder (as a wrapper refusing /tmp), works in the good one.
        wb.set_lsp_spawner(std::sync::Arc::new(|lang, root| {
            if root.to_string_lossy().contains("lspbad") {
                let argv = ["sh".to_string(), "-c".into(), "echo 'not a project' >&2; exit 1".into()];
                Some(turbine_services::rpc::RpcProcess::spawn(&argv, Some(root)).map(|rpc| LspClient::with_rpc(rpc, root, lang)))
            } else {
                Some(turbine_services::fake::fake_server().map(|rpc| LspClient::with_rpc(rpc, root, lang)))
            }
        }));
        // The bad one first (a stray file restored before the project's).
        wb.open_path(&bad.join("src/lib.rs"));
        let bad_key: LspKey = ("rust".into(), lsp::project_root(&bad.join("src/lib.rs")));
        wait_until(&mut wb, "giving up on the bad folder", |wb| wb.lsp_health.gave_up(&bad_key).is_some());
        wb.open_path(&dir.join("src/main.rs"));
        wait_until(&mut wb, "the good folder's server", |wb| wb.lsp.keys().any(|k| k.0 == "rust" && !k.1.to_string_lossy().contains("lspbad")));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&bad);
    }

    #[test]
    fn a_server_that_stops_starts_again_then_says_why() {
        let (dir, mut wb) = project("lspdies");
        let starts = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let n = starts.clone();
        // A server that says why on stderr and exits at once.
        wb.set_lsp_spawner(std::sync::Arc::new(move |lang, root| {
            n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let argv = ["sh".to_string(), "-c".into(), "echo 'boom: no workspace' >&2; exit 1".into()];
            Some(turbine_services::rpc::RpcProcess::spawn(&argv, Some(root)).map(|rpc| LspClient::with_rpc(rpc, root, lang)))
        }));
        wb.open_path(&dir.join("src/main.rs"));
        let key: LspKey = ("rust".into(), lsp::project_root(&dir.join("src/main.rs")));
        wait_until(&mut wb, "giving up", |wb| wb.lsp_health.gave_up(&key).is_some());
        // Started, then three times again; then not.
        for _ in 0..20 {
            wb.tick(Instant::now());
        }
        assert_eq!(starts.load(std::sync::atomic::Ordering::SeqCst), 4);
        // (Only that project: Rust elsewhere isn't "missing".)
        assert!(!wb.lsp_missing.contains("rust"));
        let why = wb.lsp_health.gave_up(&key).unwrap().why.clone();
        assert!(why.contains("boom: no workspace"), "{why}");
        // The request says so, with its log.
        let r = wb.lsp_report();
        assert_eq!(r["stopped"][0]["lang"], "rust");
        assert_eq!(r["stopped"][0]["gave_up"], true);
        assert!(r["stopped"][0]["log"].to_string().contains("boom"));
        // Hover says why, not "install one".
        wb.no_server();
        assert!(wb.message.as_ref().unwrap().0.contains("boom"), "{:?}", wb.message);
        assert!(wb.dialog.is_none());
        // Restart: tried again.
        wb.run_command("lsp.restart");
        assert!(wb.lsp_health.gave_up(&key).is_none());
        wait_until(&mut wb, "a start", |_| starts.load(std::sync::atomic::Ordering::SeqCst) > 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn problems_list_diagnostics_and_jump_to_them() {
        let (dir, mut wb) = project("problems");
        // (A server attached — the test's own — so no checker runs over it.)
        wb.set_lsp_spawner(std::sync::Arc::new(|lang, root| Some(turbine_services::fake::fake_server().map(|rpc| LspClient::with_rpc(rpc, root, lang)))));
        wb.open_path(&dir.join("src/main.rs"));
        wait_until(&mut wb, "the server", |wb| wb.windows.last().is_some_and(|w| w.lsp_key.is_some()) && wb.lsp.values().all(|c| c.is_ready()));
        for _ in 0..5 {
            wb.tick(Instant::now());
            std::thread::sleep(Duration::from_millis(20));
        }
        wb.windows.last_mut().unwrap().ed.diagnostics =
            vec![DiagMark { line: 1, start: 8, end: 14, severity: 1, message: "unused variable".into() }];
        keys(&mut wb, &["Ctrl+Shift+M"]);
        assert!(wb.shell.dock.bottom.visible);
        assert_eq!(wb.shell.problem_count, (1, 0));
        let rows: Vec<String> = wb.shell.problems.rows.iter().map(|r| r.text.clone()).collect();
        assert_eq!(rows, ["main.rs", "unused variable"]);
        keys(&mut wb, &["Down", "Enter"]);
        assert_eq!(wb.shell.focus, Focus::Editors);
        assert_eq!(wb.windows.last().unwrap().ed.cursor_line_col(), (1, 8));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn problems_filter_by_text_and_severity() {
        let (dir, mut wb) = project("pfilter");
        wb.set_lsp_spawner(std::sync::Arc::new(|lang, root| Some(turbine_services::fake::fake_server().map(|rpc| LspClient::with_rpc(rpc, root, lang)))));
        wb.open_path(&dir.join("src/main.rs"));
        wait_until(&mut wb, "the server", |wb| wb.windows.last().is_some_and(|w| w.lsp_key.is_some()) && wb.lsp.values().all(|c| c.is_ready()));
        for _ in 0..5 {
            wb.tick(Instant::now());
            std::thread::sleep(Duration::from_millis(20));
        }
        wb.windows.last_mut().unwrap().ed.diagnostics = vec![
            DiagMark { line: 1, start: 0, end: 1, severity: 1, message: "unused variable x".into() },
            DiagMark { line: 2, start: 0, end: 1, severity: 2, message: "unused import y".into() },
            DiagMark { line: 3, start: 0, end: 1, severity: 1, message: "mismatched types".into() },
        ];
        keys(&mut wb, &["Ctrl+Shift+M"]);
        let rows = |wb: &Workbench| wb.shell.problems.rows.iter().map(|r| r.text.clone()).collect::<Vec<_>>();
        assert_eq!(rows(&wb).len(), 4);
        // Ctrl+F: the field; "unused" keeps two; "!import" takes one away.
        keys(&mut wb, &["Ctrl+F"]);
        run(&mut wb, json!({"cmd": "type", "text": "unused"}));
        wb.tick(Instant::now());
        assert_eq!(rows(&wb), ["main.rs", "unused variable x", "unused import y"]);
        run(&mut wb, json!({"cmd": "type", "text": " !import"}));
        wb.tick(Instant::now());
        assert_eq!(rows(&wb), ["main.rs", "unused variable x"]);
        // (The counts stay every problem's.)
        assert_eq!(wb.shell.problem_count, (2, 1));
        // Esc clears it; the errors' toggle off leaves the warning.
        keys(&mut wb, &["Esc"]);
        assert!(wb.shell.pfilter.input.text.is_empty());
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let t = surf.to_text();
        let (y, line) = t.lines().enumerate().find(|(_, l)| l.contains("Filter (text")).expect("the filter row");
        let x = line.chars().collect::<Vec<_>>().windows(3).position(|w| w.iter().collect::<String>() == "■ 2").unwrap() as i32;
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(x, y as i32), mods: Mods::NONE }));
        wb.tick(Instant::now());
        assert_eq!(rows(&wb), ["main.rs", "unused import y"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_editors_lists_and_switches_and_closes() {
        let (dir, mut wb) = project("openeds");
        wb.open_path(&dir.join("src/main.rs"));
        wb.open_path(&dir.join("notes.md"));
        wb.run_command("view.open_editors");
        wb.tick(Instant::now());
        let rows = |wb: &Workbench| wb.shell.open_editors.rows.iter().map(|r| format!("{} {}", r.icon, r.text)).collect::<Vec<_>>();
        assert!(rows(&wb).iter().any(|r| r.ends_with("main.rs")) && rows(&wb).iter().any(|r| r.ends_with("notes.md")), "{:?}", rows(&wb));
        // The front one chosen; Enter on main.rs brings it to the front.
        let main = wb.shell.open_editors.rows.iter().position(|r| r.text == "main.rs").unwrap();
        wb.shell.focus = Focus::View(crate::dock::Tab::OpenEditors);
        wb.shell.open_editors.select(main);
        keys(&mut wb, &["Enter"]);
        assert_eq!(wb.windows.last().unwrap().ed.doc.title(), "main.rs");
        assert_eq!(wb.shell.focus, Focus::Editors);
        // An unsaved one is marked; Delete on a saved one closes it.
        run(&mut wb, json!({"cmd": "type", "text": "// x\n"}));
        wb.tick(Instant::now());
        assert!(rows(&wb).contains(&"● main.rs".to_string()), "{:?}", rows(&wb));
        let toml = wb.shell.open_editors.rows.iter().position(|r| r.text == "notes.md").unwrap();
        wb.shell.focus = Focus::View(crate::dock::Tab::OpenEditors);
        wb.shell.open_editors.select(toml);
        keys(&mut wb, &["Delete"]);
        wb.tick(Instant::now());
        assert!(!wb.windows.iter().any(|w| w.ed.doc.title() == "notes.md"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn search_finds_and_opens_a_line() {
        let (dir, mut wb) = project("search");
        keys(&mut wb, &["Ctrl+Shift+F"]);
        run(&mut wb, json!({"cmd": "type", "text": "needle"}));
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "search results", |wb| !wb.shell.search.busy() && wb.shell.search.hits.len() == 2);
        keys(&mut wb, &["Down", "Down", "Enter"]);
        assert_eq!(title(&wb), "main.rs");
        assert_eq!(wb.windows.last().unwrap().ed.cursor_line_col().0, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn palette_runs_commands_opens_files_and_goes_to_lines() {
        let (dir, mut wb) = project("palette");
        // Ctrl+Shift+P, "panel", Enter: the panel shows.
        keys(&mut wb, &["Ctrl+Shift+P"]);
        assert!(wb.shell.palette.is_some());
        run(&mut wb, json!({"cmd": "type", "text": "toggle pa"}));
        let first = wb.shell.palette.as_ref().unwrap().list.rows[0].text.clone();
        assert_eq!(first, "View: Toggle Panel", "{first}");
        keys(&mut wb, &["Enter"]);
        assert!(wb.shell.palette.is_none() && wb.shell.dock.bottom.visible);
        // Ctrl+P, a file's name: it opens; ":2" goes to its second line.
        keys(&mut wb, &["Ctrl+P"]);
        wait_until(&mut wb, "the file list", |wb| wb.shell.palette.as_ref().is_some_and(|p| p.list.rows.iter().any(|r| r.text == "main.rs")));
        run(&mut wb, json!({"cmd": "type", "text": "mainrs"}));
        keys(&mut wb, &["Enter"]);
        assert_eq!(title(&wb), "main.rs");
        keys(&mut wb, &["Ctrl+P"]);
        run(&mut wb, json!({"cmd": "type", "text": ":2"}));
        keys(&mut wb, &["Enter"]);
        assert_eq!(wb.windows.last().unwrap().ed.cursor_line_col().0, 1);
        // Ctrl+Shift+O: the file's symbols.
        keys(&mut wb, &["Ctrl+Shift+O"]);
        wait_until(&mut wb, "symbols", |wb| wb.shell.palette.as_ref().is_some_and(|p| p.list.rows.iter().any(|r| r.text.ends_with("main"))));
        keys(&mut wb, &["Esc"]);
        assert!(wb.shell.palette.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_and_replace_in_the_editor() {
        let mut wb = bench();
        run(&mut wb, json!({"cmd": "type", "text": "cat dog Cat\ncatalog cat"}));
        keys(&mut wb, &["Ctrl+Home", "Ctrl+F"]);
        assert_eq!(wb.shell.focus, Focus::Find);
        run(&mut wb, json!({"cmd": "type", "text": "cat"}));
        let ed = |wb: &Workbench| wb.windows.iter().rev().find(|w| w.dock.is_none()).unwrap().ed.found.clone();
        assert_eq!(ed(&wb).len(), 4, "case-insensitive by default");
        // Whole words only (Alt+W): "catalog" drops out.
        keys(&mut wb, &["Alt+W"]);
        assert_eq!(ed(&wb).len(), 3);
        // Match case (Alt+C): "Cat" drops out; Enter steps through the rest.
        keys(&mut wb, &["Alt+C"]);
        assert_eq!(ed(&wb), vec![(0, 3), (20, 23)]);
        keys(&mut wb, &["Enter"]);
        let w = wb.windows.iter().rev().find(|w| w.dock.is_none()).unwrap();
        assert_eq!((w.ed.found_current, w.ed.selected_text().as_deref()), (Some(1), Some("cat")));
        // Replace: one, then all.
        // (Ctrl+H with something to find: the cursor goes to Replace.)
        keys(&mut wb, &["Esc", "Ctrl+H"]);
        assert!(wb.find.in_replace);
        run(&mut wb, json!({"cmd": "type", "text": "fox"}));
        keys(&mut wb, &["Enter"]);
        let text = |wb: &mut Workbench| run(wb, json!({"cmd": "text"}))["text"].as_str().unwrap().to_string();
        assert_eq!(text(&mut wb).matches("fox").count(), 1);
        keys(&mut wb, &["Ctrl+Alt+Enter"]);
        assert_eq!(text(&mut wb), "fox dog Cat\ncatalog fox");
        // Undo puts back what Replace All changed in one step.
        keys(&mut wb, &["Esc", "Ctrl+Z"]);
        assert_eq!(text(&mut wb).matches("fox").count(), 1);
        // A bad regex says so instead of matching.
        keys(&mut wb, &["Ctrl+F", "Alt+R"]);
        keys(&mut wb, &["End"]);
        run(&mut wb, json!({"cmd": "type", "text": "("}));
        assert!(wb.find.error.is_some());
    }

    #[test]
    fn notifications_are_kept_counted_and_quietened() {
        let mut wb = bench();
        wb.dispatch(Event::Resize(120, 36));
        wb.say("Built OK");
        wb.say("Saved main.rs");
        wb.say("Saved main.rs");
        assert_eq!(wb.notes.list.len(), 2);
        assert_eq!(wb.notes.unread, 2);
        // The bell says how many; a click on it opens the centre.
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let t = surf.to_text();
        assert!(t.lines().last().unwrap().trim_end().ends_with("✉ 2") || t.lines().last().unwrap().contains(" 2"), "{}", t.lines().last().unwrap());
        wb.run_command("notifications.toggle");
        assert!(wb.notes.open && wb.notes.unread == 0);
        wb.render(&mut surf);
        let t = surf.to_text();
        assert!(t.contains("NOTIFICATIONS") && t.contains("Saved main.rs (×2)") && t.contains("Built OK"), "{t}");
        // Down to the older; Delete clears it; Esc closes.
        keys(&mut wb, &["Down", "Delete"]);
        assert_eq!(wb.notes.list.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["Saved main.rs"]);
        keys(&mut wb, &["Esc"]);
        assert!(!wb.notes.open);
        // Do Not Disturb: kept, not shown.
        wb.run_command("notifications.dnd");
        wb.say("Quiet one");
        assert!(wb.message.is_none());
        assert_eq!(wb.notes.list.last().unwrap().text, "Quiet one");
        wb.run_command("notifications.clear");
        assert!(wb.notes.list.is_empty());
    }

    #[test]
    fn merge_conflicts_resolve_inline_and_in_the_merge_editor() {
        let dir = std::env::temp_dir().join(format!("turbine-merge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let mut last = String::new();
            for _ in 0..20 {
                let out = std::process::Command::new("git").arg("-C").arg(&dir).args(args).env("GIT_AUTHOR_NAME", "T").env("GIT_AUTHOR_EMAIL", "t@x").env("GIT_COMMITTER_NAME", "T").env("GIT_COMMITTER_EMAIL", "t@x").output().unwrap();
                if out.status.success() {
                    return String::from_utf8_lossy(&out.stdout).into_owned();
                }
                last = String::from_utf8_lossy(&out.stderr).into_owned();
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("git {args:?}: {last}");
        };
        git(&["init", "-q"]);
        let f = dir.join("m.rs");
        std::fs::write(&f, "fn a() {}\n<<<<<<< HEAD\nlet x = 1;\n=======\nlet x = 2;\n>>>>>>> feature\nend\n<<<<<<< HEAD\nA\n=======\nB\n>>>>>>> feature\n").unwrap();
        let mut wb = Workbench::new(&[f.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.dispatch(Event::Resize(120, 40));
        // Found (in the background): coloured, the lenses over each.
        wait_until(&mut wb, "the conflicts", |wb| wb.windows.last().unwrap().ed.lenses.len() == 2);
        let ed = &wb.windows.last().unwrap().ed;
        assert_eq!(ed.lenses[&1], ["Accept Current", "Accept Incoming", "Accept Both", "Merge Editor"]);
        assert_eq!((ed.line_bg[2], ed.line_bg[4], ed.line_bg[6]), (1, 3, 0));
        // Accept Incoming on the first: its text, the markers gone, one undo.
        wb.windows.last_mut().unwrap().ed.lens_click = Some((1, 1));
        wb.tick(Instant::now());
        assert_eq!(wb.windows.last().unwrap().ed.doc.rope.to_string(), "fn a() {}\nlet x = 2;\nend\n<<<<<<< HEAD\nA\n=======\nB\n>>>>>>> feature\n");
        assert_eq!(wb.windows.last().unwrap().ed.lenses.keys().copied().collect::<Vec<_>>(), [3]);
        // The merge editor on the other: both sides, the result below.
        wb.run_command("merge.open");
        assert!(wb.merge.view.is_some());
        let text = |wb: &Workbench| wb.windows.iter().find(|w| w.ed.doc.path.as_ref() == Some(&f)).unwrap().ed.doc.rope.to_string();
        wb.merge_take_pub(0, (true, true));
        assert_eq!(text(&wb), "fn a() {}\nlet x = 2;\nend\nA\nB\n");
        wb.merge_take_pub(0, (false, true));
        assert_eq!(text(&wb), "fn a() {}\nlet x = 2;\nend\nB\n");
        wb.merge_take_pub(0, (false, false));
        assert!(text(&wb).contains("<<<<<<< HEAD\nA\n=======\nB\n>>>>>>> feature\n"), "{}", text(&wb));
        let mut surf = Surface::new(120, 40);
        wb.render(&mut surf);
        let t = surf.to_text();
        assert!(t.contains("Incoming: feature") && t.contains("Current: HEAD") && t.contains("[ ] Accept Current") && t.contains("1 left"), "{t}");
        // A click on Accept Current's box.
        let (y, line) = t.lines().enumerate().find(|(_, l)| l.contains("[ ] Accept Current")).unwrap();
        let x = line.chars().collect::<Vec<_>>().windows(3).position(|w| w.iter().collect::<String>() == "[ ]" ).unwrap();
        let x = line.chars().collect::<Vec<_>>().windows(14).position(|w| w.iter().collect::<String>() == "Accept Current").map(|p| p - 3).unwrap_or(x) as i32;
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(x, y as i32), mods: Mods::NONE }));
        assert_eq!(text(&wb), "fn a() {}\nlet x = 2;\nend\nA\n");
        wb.render(&mut surf);
        assert!(surf.to_text().contains("[X] Accept Current"));
        // Complete: saved and staged.
        wb.run_command("merge.complete");
        assert!(wb.merge.view.is_none());
        wait_until(&mut wb, "staged", |wb| wb.message.as_ref().is_some_and(|m| m.0.contains("staged")));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "fn a() {}\nlet x = 2;\nend\nA\n");
        assert!(git(&["diff", "--cached", "--name-only"]).contains("m.rs"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Incremental sync: a server that takes edits gets just them (typing,
    /// Enter, deleting, pasting lines, undo, redo, a wide character), and
    /// what it has is the editor's text every time.
    #[test]
    fn language_servers_get_just_the_edits() {
        let (dir, mut wb) = project("incsync");
        let f = dir.join("src/main.rs");
        std::fs::write(&f, "#echo\nfn main() {\n}\n").unwrap();
        wb.set_lsp_spawner(std::sync::Arc::new(|lang, root| Some(turbine_services::fake::fake_server().map(|rpc| LspClient::with_rpc(rpc, root, lang)))));
        wb.open_path(&f);
        // ("fake: OPEN:<text>": the server's name, how the text came, the text.)
        let echoed = |wb: &Workbench| wb.windows.last().unwrap().ed.diagnostics.iter().find_map(|d| d.message.strip_prefix("fake: ")?.split_once(':').map(|(h, t)| (h.to_string(), t.to_string())));
        wait_until(&mut wb, "the server", |wb| echoed(wb).is_some_and(|(h, _)| h == "OPEN"));
        let mut step = |wb: &mut Workbench, ks: &[&str]| {
            keys(wb, ks);
            let want = wb.windows.last().unwrap().ed.doc.rope.to_string();
            wait_until(wb, "the server's text", |wb| echoed(wb).is_some_and(|(_, t)| t == want));
            assert_eq!(echoed(wb).unwrap().0, "TEXT", "sent whole, not as edits");
        };
        keys(&mut wb, &["Down", "End", "Left"]);
        run(&mut wb, json!({"cmd": "type", "text": "let s = \"😀\";"}));
        step(&mut wb, &["Enter"]);
        step(&mut wb, &["Backspace", "Backspace"]);
        wb.clipboard = "one\ntwo\n".into();
        step(&mut wb, &["Ctrl+V"]);
        step(&mut wb, &["Ctrl+Z"]);
        step(&mut wb, &["Ctrl+Z", "Ctrl+Y"]);
        step(&mut wb, &["Ctrl+Shift+K"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Emmet: Tab after an abbreviation in HTML and CSS expands it, the
    /// cursor where there's something to fill in; a plain word keeps Tab.
    #[test]
    fn emmet_on_tab() {
        let (dir, mut wb) = project("emmet");
        let html = dir.join("index.html");
        std::fs::write(&html, "").unwrap();
        wb.open_path(&html);
        wait_until(&mut wb, "its language", |wb| wb.windows.last().is_some_and(|w| w.lang.as_deref() == Some("html")));
        run(&mut wb, json!({"cmd": "type", "text": "ul>li.item*2"}));
        keys(&mut wb, &["Tab"]);
        let text = |wb: &Workbench| wb.windows.last().unwrap().ed.doc.rope.to_string();
        assert!(text(&wb).starts_with("<ul>\n") && text(&wb).matches("<li class=\"item\"></li>").count() == 2, "{}", text(&wb));
        // (The cursor inside the first li.)
        run(&mut wb, json!({"cmd": "type", "text": "X"}));
        assert!(text(&wb).contains("<li class=\"item\">X</li>"), "{}", text(&wb));
        // A plain word: Tab is Tab.
        keys(&mut wb, &["Ctrl+End", "Enter"]);
        run(&mut wb, json!({"cmd": "type", "text": "hello"}));
        keys(&mut wb, &["Tab"]);
        assert!(text(&wb).ends_with("hello ") || text(&wb).contains("hello\t") || text(&wb).contains("hello  "), "{:?}", text(&wb));
        // CSS, inside a rule; a selector before its brace stays.
        let css = dir.join("site.css");
        std::fs::write(&css, "").unwrap();
        wb.open_path(&css);
        wait_until(&mut wb, "its language", |wb| wb.windows.last().is_some_and(|w| w.lang.as_deref() == Some("css")));
        run(&mut wb, json!({"cmd": "type", "text": "p"}));
        keys(&mut wb, &["Tab"]);
        assert!(!text(&wb).contains("padding"), "{}", text(&wb));
        keys(&mut wb, &["Ctrl+A", "Delete"]);
        run(&mut wb, json!({"cmd": "type", "text": "a {"}));
        keys(&mut wb, &["Enter"]);
        run(&mut wb, json!({"cmd": "type", "text": "m10-20"}));
        keys(&mut wb, &["Tab"]);
        assert!(text(&wb).contains("margin: 10px 20px;"), "{}", text(&wb));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Persistent undo: edits saved in one run undone in the next; a file
    /// changed elsewhere keeps its old history out.
    #[test]
    fn undo_survives_a_restart() {
        let (dir, mut wb) = project("pundo");
        let look = dir.join("cfg/look.json");
        std::fs::create_dir_all(dir.join("cfg")).unwrap();
        wb.set_look_path(look.clone());
        wait_until(&mut wb, "the session", |w| w.session.restoring.is_none());
        let f = dir.join("notes.md");
        std::fs::write(&f, "one\n").unwrap();
        wb.open_path(&f);
        keys(&mut wb, &["End"]);
        run(&mut wb, json!({"cmd": "type", "text": " two"}));
        keys(&mut wb, &["Ctrl+Down", "Ctrl+End"]);
        run(&mut wb, json!({"cmd": "paste", "text": "three\n"}));
        keys(&mut wb, &["Ctrl+S"]);
        wait_until(&mut wb, "the save", |_| std::fs::read_to_string(&f).is_ok_and(|t| t == "one two\nthree\n"));
        wait_until(&mut wb, "the history kept", |wb| {
            wb.tick(Instant::now() + Duration::from_secs(2));
            std::fs::read_dir(dir.join("cfg/undo")).is_ok_and(|mut d| d.next().is_some())
        });
        drop(wb);
        // Another run: the file opened again, its edits undone.
        let mut wb = Workbench::new(&[dir.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.dispatch(Event::Resize(120, 36));
        wb.set_look_path(look.clone());
        wait_until(&mut wb, "the session", |w| w.session.restoring.is_none());
        wb.open_path(&f);
        let text = |wb: &Workbench| wb.windows.iter().rev().find(|w| w.ed.doc.path.as_deref() == Some(f.as_path())).map(|w| w.ed.doc.rope.to_string()).unwrap_or_default();
        wait_until(&mut wb, "the history back", |wb| {
            wb.tick(Instant::now() + Duration::from_secs(2));
            wb.windows.last().is_some_and(|w| w.ed.doc.history().0.len() >= 2)
        });
        keys(&mut wb, &["Ctrl+Z"]);
        assert_eq!(text(&wb), "one two\n");
        keys(&mut wb, &["Ctrl+Z"]);
        assert_eq!(text(&wb), "one\n");
        keys(&mut wb, &["Ctrl+Y", "Ctrl+Y"]);
        assert_eq!(text(&wb), "one two\nthree\n");
        drop(wb);
        // Changed elsewhere: no history for it.
        std::fs::write(&f, "different\n").unwrap();
        let mut wb = Workbench::new(&[dir.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.set_look_path(look);
        wait_until(&mut wb, "the session", |w| w.session.restoring.is_none());
        wb.open_path(&f);
        for _ in 0..30 {
            wb.tick(Instant::now() + Duration::from_secs(2));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(wb.windows.last().unwrap().ed.doc.history().0.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Emacs's keymap: moving, the mark, kills that gather, yanking, C-x
    /// and M-x, the menus labelled its way.
    #[test]
    fn emacs_keymap() {
        let (dir, mut wb) = project("emacs");
        let f = dir.join("notes.md");
        std::fs::write(&f, "abc\ndef\nghi\n").unwrap();
        wb.open_path(&f);
        wb.set_keymap(Keymap::Emacs);
        let text = |wb: &Workbench| wb.windows.last().unwrap().ed.doc.rope.to_string();
        // C-n C-e: line 2's end; C-k there kills its newline.
        keys(&mut wb, &["Ctrl+N", "Ctrl+E", "Ctrl+K"]);
        assert_eq!(text(&wb), "abc\ndefghi\n");
        // C-a C-k C-k: the line and its newline, gathered in one kill.
        keys(&mut wb, &["Ctrl+A", "Ctrl+K", "Ctrl+K"]);
        assert_eq!(text(&wb), "abc\n");
        assert_eq!(wb.clipboard, "defghi\n");
        keys(&mut wb, &["Ctrl+Y"]);
        assert_eq!(text(&wb), "abc\ndefghi\n");
        // C-SPC, C-f C-f: a region; M-w copies it, the mark goes.
        keys(&mut wb, &["Ctrl+P", "Ctrl+P", "Ctrl+A", "Ctrl+Space", "Ctrl+F", "Ctrl+F", "Alt+W"]);
        assert_eq!(wb.clipboard, "ab");
        assert!(wb.windows.last().unwrap().ed.anchor.is_none());
        // Typing with the mark set inserts, not replacing.
        keys(&mut wb, &["Ctrl+Space", "Ctrl+F"]);
        run(&mut wb, json!({"cmd": "type", "text": "X"}));
        assert_eq!(text(&wb), "abcX\ndefghi\n");
        // C-x C-s saves; C-x then an unbound key says so.
        keys(&mut wb, &["Ctrl+X", "Ctrl+S"]);
        wait_until(&mut wb, "the save", |_| std::fs::read_to_string(&f).is_ok_and(|t| t == "abcX\ndefghi\n"));
        keys(&mut wb, &["Ctrl+X", "Z"]);
        assert!(wb.message.as_ref().is_some_and(|m| m.0.contains("is undefined")), "{:?}", wb.message);
        // M-x: the command palette.
        keys(&mut wb, &["Alt+X"]);
        assert!(wb.shell.palette.is_some());
        wb.shell.palette = None;
        // The menus say Emacs's keys.
        fn find(items: &[turbine_ui::menu::MenuItem], cmd: &str) -> Option<String> {
            items.iter().find_map(|it| if it.command == cmd { Some(it.shortcut.clone()) } else { find(&it.submenu, cmd) })
        }
        let label = |cmd: &str| wb.menubar.menus.iter().find_map(|m| find(&m.items, cmd)).unwrap_or_default();
        assert_eq!(label("file.save"), "Ctrl+X Ctrl+S");
        assert_eq!(label("edit.paste"), "Ctrl+Y");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// VS Code's keymap: its keys first (F9 a breakpoint, Ctrl+Shift+K,
    /// Ctrl+Enter), DOS-only keys quiet, the menus labelled its way; back
    /// to DOS's; your own key over either.
    #[test]
    fn vscode_keymap() {
        let (dir, mut wb) = project("vskeys");
        let f = dir.join("src/main.rs");
        wb.open_path(&f);
        let label = |wb: &Workbench, cmd: &str| -> String {
            fn find(items: &[turbine_ui::menu::MenuItem], cmd: &str) -> Option<String> {
                items.iter().find_map(|it| if it.command == cmd { Some(it.shortcut.clone()) } else { find(&it.submenu, cmd) })
            }
            wb.menubar.menus.iter().find_map(|m| find(&m.items, cmd)).unwrap_or_default()
        };
        assert_eq!(label(&wb, "file.save"), "F2");
        wb.set_keymap(Keymap::VsCode);
        assert_eq!((label(&wb, "file.save").as_str(), label(&wb, "run.breakpoint").as_str(), label(&wb, "run.step_over").as_str(), label(&wb, "window.zoom").as_str()), ("Ctrl+S", "F9", "F10", ""));
        assert!(wb.status.items.iter().any(|i| i.label == "Commands"));
        // F9: a breakpoint (not Make); Ctrl+Shift+K deletes the line; Ctrl+Enter a new one below.
        keys(&mut wb, &["F9"]);
        assert!(wb.breakpoints.values().any(|v| !v.is_empty()), "{:?}", wb.breakpoints);
        let text = |wb: &Workbench| wb.windows.last().unwrap().ed.doc.rope.to_string();
        keys(&mut wb, &["Ctrl+Shift+K"]);
        assert_eq!(text(&wb), "    let needle = 1;\n}\n");
        keys(&mut wb, &["Ctrl+Enter"]);
        assert_eq!(text(&wb), "    let needle = 1;\n    \n}\n");
        // F5 (DOS: zoom) and F4 (DOS: run to cursor) aren't the DOS ones.
        let zoomed = wb.windows.last().unwrap().win.zoomed;
        keys(&mut wb, &["F4"]);
        assert_eq!(wb.windows.last().unwrap().win.zoomed, zoomed);
        // Back to DOS's keys; a key of yours stays in either.
        wb.set_user_key("file.save", Some("Ctrl+Alt+S"));
        wb.set_keymap(Keymap::Cua);
        assert_eq!((label(&wb, "file.save").as_str(), label(&wb, "run.breakpoint").as_str()), ("Ctrl+Alt+S", "Ctrl+F8"));
        wb.set_keymap(Keymap::VsCode);
        assert_eq!(label(&wb, "file.save"), "Ctrl+Alt+S");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A .code-workspace file: its folders in the Explorer (one named),
    /// searched and tested together; a folder added writes the file again
    /// (its settings kept); its own session; closed back to one folder.
    #[test]
    fn multi_root_workspaces() {
        let dir = std::env::temp_dir().join(format!("turbine-ws-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["api", "web", "more"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        let dir = std::fs::canonicalize(&dir).unwrap();
        std::fs::write(dir.join("api/test_api.py"), "def test_api():\n    needle = 1\n").unwrap();
        std::fs::write(dir.join("web/test_web.py"), "def test_web():\n    needle = 2\n").unwrap();
        let ws = dir.join("all.code-workspace");
        std::fs::write(&ws, r#"{"folders": [{"path": "api"}, {"path": "web", "name": "Website"}], "settings": {"x": 1, "editor.wordWrap": "on"}}"#).unwrap();
        let mut wb = Workbench::new(&[ws.clone()]);
        let wrap_before = wb.shell.word_wrap;
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(120, 36));
        wait_until(&mut wb, "the workspace", |wb| wb.shell.explorer.roots().len() == 2);
        assert_eq!(wb.shell.explorer.roots(), [dir.join("api"), dir.join("web")]);
        assert_eq!(wb.project_name(), "all (Workspace)");
        assert!(wb.title().ends_with("all (Workspace)"), "{}", wb.title());
        // Its settings over yours while it's open; yours what's kept.
        assert!(wb.shell.word_wrap);
        assert_eq!(wb.user_settings_json()["word_wrap"], json!(wrap_before));
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let t = surf.to_text();
        assert!(t.contains("api") && t.contains("Website") && t.contains("all (Workspace)"), "{t}");
        // Searched together.
        wb.shell.search.query.set("needle");
        let roots = wb.shell.explorer.roots();
        wb.shell.search.run(&roots);
        wait_until(&mut wb, "the search", |wb| wb.shell.search.status.contains("results"));
        let files: Vec<PathBuf> = wb.shell.search.hits.iter().flatten().map(|h| h.0.clone()).collect();
        assert_eq!(files, [dir.join("api/test_api.py"), dir.join("web/test_web.py")]);
        // Tested together.
        wait_until(&mut wb, "the tests", |wb| wb.testing.tests.len() == 2);
        // Quick Open lists both folders' files.
        wb.run_command("go.file");
        wait_until(&mut wb, "the file list", |wb| wb.shell.palette.as_mut().is_some_and(|p| {
            p.poll();
            p.file_count() == 2
        }));
        wb.shell.palette = None;
        // A folder added: the file says so, its settings kept.
        wb.shell.explorer.add_root(dir.join("more"));
        wait_until(&mut wb, "the file written", |_| std::fs::read_to_string(&ws).is_ok_and(|t| t.contains("\"more\"")));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&ws).unwrap()).unwrap();
        assert_eq!(v["folders"][1]["name"], "Website");
        assert_eq!(v["settings"]["x"], 1);
        // Closed: the first folder alone.
        wb.run_command("file.close_workspace");
        assert_eq!(wb.shell.explorer.roots(), [dir.join("api")]);
        assert!(wb.workspace.file.is_none());
        assert_eq!(wb.shell.word_wrap, wrap_before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Testing view, end to end on a real Go module: found, shown,
    /// run, a failure's place and message in the editor, chords.
    #[test]
    fn testing_view_runs_go_tests() {
        if std::process::Command::new("go").arg("version").output().is_err() {
            eprintln!("no go: skipped");
            return;
        }
        let dir = std::env::temp_dir().join(format!("turbine-testing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = std::fs::canonicalize(&dir).unwrap();
        std::fs::write(dir.join("go.mod"), "module calc\n\ngo 1.21\n").unwrap();
        std::fs::write(dir.join("calc.go"), "package calc\n\nfunc Add(a, b int) int { return a + b }\n").unwrap();
        let test = dir.join("calc_test.go");
        std::fs::write(&test, "package calc\n\nimport \"testing\"\n\nfunc TestAdd(t *testing.T) {\n\tif Add(1, 2) != 3 {\n\t\tt.Fatal(\"no\")\n\t}\n}\n\nfunc TestBroken(t *testing.T) {\n\tif got := Add(1, 2); got != 4 {\n\t\tt.Errorf(\"got %d, want 4\", got)\n\t}\n}\n").unwrap();
        let mut wb = Workbench::new(&[dir.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(120, 36));
        wait_until(&mut wb, "the tests found", |wb| wb.testing.tests.len() == 2);
        assert_eq!(wb.testing.tests.iter().map(|t| (t.name.as_str(), t.line)).collect::<Vec<_>>(), [("TestAdd", 4), ("TestBroken", 10)]);
        // Each test gets its lenses in the editor.
        wb.open_path(&test);
        wait_until(&mut wb, "the lenses", |wb| wb.windows.last().unwrap().ed.lenses.get(&4).is_some_and(|l| l.iter().any(|t| t == "▶ Run Test")));
        // Run them all: one passes, one fails where it said so.
        wb.run_command("testing.run_all");
        let start = Instant::now();
        while wb.testing.running() {
            wb.tick(Instant::now());
            assert!(start.elapsed() < Duration::from_secs(120), "the run took too long");
            std::thread::sleep(Duration::from_millis(10));
        }
        let st: Vec<testing::Status> = wb.testing.tests.iter().map(|t| t.status).collect();
        assert_eq!(st, [testing::Status::Passed, testing::Status::Failed], "output: {:?}", wb.testing.tests[1].output);
        let broken = &wb.testing.tests[1];
        assert_eq!(broken.at, Some((test.clone(), 12)));
        assert_eq!(broken.message.as_deref(), Some("got 3, want 4"));
        wb.tick(Instant::now());
        let lenses = &wb.windows.last().unwrap().ed.lenses;
        assert_eq!(lenses[&4][0], "✓ ▶ Run Test");
        assert!(lenses[&12].iter().any(|t| t == "✗ TestBroken: got 3, want 4"), "{lenses:?}");
        assert!(wb.message.as_ref().is_some_and(|m| m.0.contains("1 failed, 1 passed")), "{:?}", wb.message);
        // The view: the file, its tests, how they went.
        wb.run_command("view.testing");
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let t = surf.to_text();
        assert!(t.contains("▶ All") && t.contains("calc_test.go") && t.contains("✓ TestAdd") && t.contains("✗ TestBroken") && t.contains("✓1 ✗1"), "{t}");
        // Ctrl+; F runs the failed one again.
        keys(&mut wb, &["Ctrl+;", "F"]);
        assert!(wb.testing.running());
        let run_names: Vec<String> = wb.testing.tests.iter().filter(|t| t.status == testing::Status::Queued).map(|t| t.name.clone()).collect();
        assert_eq!(run_names, ["TestBroken"]);
        wb.run_command("testing.stop");
        let start = Instant::now();
        while wb.testing.running() && start.elapsed() < Duration::from_secs(60) {
            wb.tick(Instant::now());
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn notebooks_run_cells_edit_and_save() {
        if std::process::Command::new("python3").arg("--version").output().is_err() {
            eprintln!("no python3: skipped");
            return;
        }
        let dir = std::env::temp_dir().join(format!("turbine-nb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("demo.ipynb");
        std::fs::write(&f, r##"{"cells": [{"cell_type": "markdown", "metadata": {}, "source": ["# Demo notebook"]}, {"cell_type": "code", "metadata": {}, "execution_count": null, "source": ["x = 6 * 7\n", "print('hi')\n", "x"], "outputs": []}], "metadata": {"kernelspec": {"name": "python3", "language": "python"}}, "nbformat": 4, "nbformat_minor": 5}"##).unwrap();
        let mut wb = Workbench::new(&[f.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.dispatch(Event::Resize(120, 40));
        wait_until(&mut wb, "the notebook", |wb| !wb.notebooks.is_empty());
        let id = *wb.notebooks.keys().next().unwrap();
        let mut surf = Surface::new(120, 40);
        wb.render(&mut surf);
        let t = surf.to_text();
        assert!(t.contains("Run All") && t.contains("Demo notebook") && t.contains("x = 6 * 7") && t.contains("[ ]"), "{t}");
        // Down to the code; Shift+Enter runs it (and adds a cell after the last).
        keys(&mut wb, &["Down", "Shift+Enter"]);
        wait_until(&mut wb, "the run", |wb| wb.notebooks[&id].cells[1].count.is_some() && !wb.notebooks[&id].cells[1].running);
        let nb = &wb.notebooks[&id];
        let outs: Vec<String> = nb.cells[1].outputs.iter().map(|o| match o { notebook::Output::Text { text, .. } => text.clone(), _ => "[picture]".into() }).collect();
        assert_eq!(outs, ["hi\n", "42"], "{outs:?}");
        assert_eq!((nb.cells.len(), nb.sel), (3, 2));
        // Enter edits the new cell; an error shows red; Ctrl+Enter runs.
        keys(&mut wb, &["Enter"]);
        run(&mut wb, json!({"cmd": "type", "text": "1/0"}));
        keys(&mut wb, &["Ctrl+Enter"]);
        wait_until(&mut wb, "the error", |wb| wb.notebooks[&id].cells[2].count.is_some() && !wb.notebooks[&id].cells[2].running);
        assert!(matches!(&wb.notebooks[&id].cells[2].outputs[0], notebook::Output::Text { text, err: true } if text.contains("ZeroDivisionError")));
        wb.render(&mut surf);
        assert!(surf.to_text().contains("ZeroDivisionError"));
        // b adds one below, dd takes it away again.
        keys(&mut wb, &["Esc", "b", "Esc", "d", "d"]);
        assert_eq!(wb.notebooks[&id].cells.len(), 3);
        // Saved: nbformat, the outputs kept.
        assert!(wb.windows.iter().any(|w| w.win.id == id && w.ed.doc.dirty));
        keys(&mut wb, &["Ctrl+S"]);
        wait_until(&mut wb, "the save", |_| std::fs::read_to_string(&f).is_ok_and(|t| t.contains("1/0")));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(v["cells"][1]["execution_count"], 1);
        assert_eq!(v["cells"][1]["outputs"][1]["data"]["text/plain"], "42");
        assert_eq!(v["cells"][2]["source"], json!(["1/0"]));
        assert_eq!(v["metadata"]["kernelspec"]["name"], "python3");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn chords_of_any_length_wait_run_and_fall_back() {
        let mut wb = bench();
        wb.dispatch(Event::Resize(120, 36));
        // Ctrl+K Ctrl+S: the shortcuts editor; the first step waits, said.
        keys(&mut wb, &["Ctrl+K"]);
        assert!(wb.chord_wait.is_some());
        assert!(wb.message.as_ref().is_some_and(|m| m.0.contains("(Ctrl+K) was pressed")), "{:?}", wb.message);
        keys(&mut wb, &["Ctrl+S"]);
        assert!(wb.keys_ed.is_some() && wb.chord_wait.is_none());
        keys(&mut wb, &["Esc"]);
        // The menus show the chords.
        let fold_all = wb.menubar.menus.iter().flat_map(|m| m.all_items()).find(|i| i.command == "view.fold_all").unwrap().shortcut.clone();
        assert_eq!(fold_all, "Ctrl+K Ctrl+0");
        // Ctrl+K left a moment: its own command (Inline AI).
        run(&mut wb, json!({"cmd": "type", "text": "let x = 1;"}));
        keys(&mut wb, &["Ctrl+K"]);
        wb.chord_wait.as_mut().unwrap().1 -= Duration::from_secs(2);
        wb.tick(Instant::now());
        assert!(wb.inline.is_some() && wb.chord_wait.is_none());
        keys(&mut wb, &["Esc"]);
        assert!(wb.inline.is_none());
        // Ctrl+K Esc: never mind.
        keys(&mut wb, &["Ctrl+K", "Esc"]);
        assert!(wb.inline.is_none() && wb.chord_wait.is_none());
        // Three steps of yours; one wrong is said, not its first key's.
        wb.set_user_key("view.panel", Some("Ctrl+Q Ctrl+W Z"));
        assert_eq!(wb.key_for("view.panel").0, "Ctrl+Q Ctrl+W Z");
        let before = wb.shell.dock.bottom.visible;
        keys(&mut wb, &["Ctrl+Q", "Ctrl+W"]);
        assert_eq!(wb.chord_wait.as_ref().map(|w| w.0.len()), Some(2));
        keys(&mut wb, &["Z"]);
        assert_ne!(wb.shell.dock.bottom.visible, before);
        keys(&mut wb, &["Ctrl+Q", "Ctrl+W", "X"]);
        assert!(wb.message.as_ref().is_some_and(|m| m.0.contains("(Ctrl+Q Ctrl+W X) is not a command")), "{:?}", wb.message);
        assert_ne!(wb.shell.dock.bottom.visible, before);
        // Recorded in the editor: steps one after another.
        wb.run_command("options.keyboard_shortcuts");
        let ed = wb.keys_ed.as_ref().unwrap();
        let at = ed.shown.iter().position(|&i| ed.rows[i].cmd == "view.wrap").unwrap();
        wb.keys_ed.as_mut().unwrap().list.select(at);
        keys(&mut wb, &["Enter", "Ctrl+K", "W", "Enter"]);
        assert_eq!(wb.key_for("view.wrap").0, "Ctrl+K W");
    }

    #[test]
    fn keyboard_shortcuts_rebind_a_command_and_keep_it() {
        let dir = std::env::temp_dir().join(format!("turbine-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let look = dir.join("look.json");
        let mut wb = bench();
        wb.set_look_path(look.clone());
        wb.dispatch(Event::Resize(120, 36));
        wb.run_command("options.keyboard_shortcuts");
        assert!(wb.keys_ed.is_some());
        run(&mut wb, json!({"cmd": "type", "text": "toggle panel"}));
        let ed = wb.keys_ed.as_ref().unwrap();
        let at = ed.shown.iter().position(|&i| ed.rows[i].cmd == "view.panel").expect("Toggle Panel listed");
        assert_eq!(ed.rows[ed.shown[at]].key, "Ctrl+J");
        wb.keys_ed.as_mut().unwrap().list.select(at);
        // Enter, the new keys, Enter: kept as yours; the old taken away.
        keys(&mut wb, &["Enter", "Ctrl+Alt+P", "Enter"]);
        assert!(wb.user_keys.contains(&("Ctrl+Alt+P".to_string(), "view.panel".to_string())), "{:?}", wb.user_keys);
        assert!(wb.user_keys.contains(&("Ctrl+J".to_string(), "-view.panel".to_string())), "{:?}", wb.user_keys);
        let ed = wb.keys_ed.as_ref().unwrap();
        let row = ed.rows.iter().find(|r| r.cmd == "view.panel").unwrap();
        assert_eq!((row.key.as_str(), row.source), ("Ctrl+Alt+P", "User"));
        // The menus show it.
        let shown = wb.menubar.menus.iter().flat_map(|m| m.all_items()).find(|i| i.command == "view.panel").unwrap().shortcut.clone();
        assert_eq!(shown, "Ctrl+Alt+P");
        keys(&mut wb, &["Esc", "Esc"]);
        assert!(wb.keys_ed.is_none());
        // The new key works; the old does nothing.
        let before = wb.shell.dock.bottom.visible;
        keys(&mut wb, &["Ctrl+Alt+P"]);
        assert_ne!(wb.shell.dock.bottom.visible, before);
        keys(&mut wb, &["Ctrl+J"]);
        assert_ne!(wb.shell.dock.bottom.visible, before);
        // Kept for next time, in keybindings.json.
        let file = dir.join("keybindings.json");
        wait_until(&mut wb, "keybindings.json", |_| std::fs::read_to_string(&file).is_ok_and(|t| t.contains("Ctrl+Alt+P")));
        let mut wb2 = bench();
        wb2.set_look_path(look);
        assert!(wb2.user_keys.contains(&("Ctrl+Alt+P".to_string(), "view.panel".to_string())));
        // Ctrl+R: back to the default.
        wb2.run_command("options.keyboard_shortcuts");
        let ed = wb2.keys_ed.as_ref().unwrap();
        let at = ed.shown.iter().position(|&i| ed.rows[i].cmd == "view.panel").unwrap();
        wb2.keys_ed.as_mut().unwrap().list.select(at);
        keys(&mut wb2, &["Ctrl+R"]);
        assert!(wb2.user_keys.is_empty(), "{:?}", wb2.user_keys);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn split_terminals_by_automation_have_one_tab() {
        let (dir, mut wb) = project("termsplit2");
        run(&mut wb, json!({"cmd": "command", "name": "terminal.new"}));
        run(&mut wb, json!({"cmd": "command", "name": "terminal.split"}));
        wait_until(&mut wb, "two terminals", |wb| wb.windows.iter().filter(|w| w.term.is_some()).count() == 2);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        // (One tab for the two: the first's.)
        let panes: Vec<_> = wb.shell.dock.bottom.tabs.iter().filter(|t| matches!(t, crate::dock::Tab::Pane(_))).collect();
        assert_eq!(panes.len(), 1, "{:?}", wb.shell.dock.bottom.tabs);
        assert_eq!(wb.term_split.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn split_terminals_share_a_tab_side_by_side() {
        let (dir, mut wb) = project("termsplit");
        let names = |wb: &Workbench| wb.tree().find_target("part.bottom").map(|p| p.children.iter().filter(|c| c.role == "tab").map(|c| c.name.clone()).collect::<Vec<_>>()).unwrap_or_default();
        wb.run_command("terminal.new");
        let first = wb.windows.last().unwrap().win.id;
        let tabs = names(&wb).len();
        let pane_tabs = |wb: &Workbench| wb.shell.dock.bottom.tabs.iter().filter(|t| matches!(t, crate::dock::Tab::Pane(_))).count();
        let panes = pane_tabs(&wb);
        // Split: a second terminal beside it, no tab of its own, the keys.
        wb.run_command("terminal.split");
        let second = wb.windows.last().unwrap().win.id;
        assert_ne!(first, second);
        assert!(wb.windows.last().unwrap().term.is_some());
        assert_eq!(names(&wb).len(), tabs, "{:?}", names(&wb));
        assert_eq!(pane_tabs(&wb), panes, "{:?}", wb.shell.dock.bottom.tabs);
        let rect = |wb: &Workbench, id: u32| wb.windows.iter().find(|w| w.win.id == id).unwrap().win.rect;
        let (a, b) = (rect(&wb, first), rect(&wb, second));
        assert!(a.w > 10 && b.w > 10 && a.y == b.y && a.h == b.h && a.right() - 1 == b.x, "{a:?} {b:?}");
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        // A third: three across.
        wb.run_command("terminal.split");
        let third = wb.windows.last().unwrap().win.id;
        assert!(rect(&wb, second).right() - 1 == rect(&wb, third).x && rect(&wb, third).right() == a.right() + (b.right() - a.right()));
        // Focus moves along the group, around.
        wb.run_command("terminal.focus_next");
        assert_eq!(wb.windows.last().unwrap().win.id, first);
        wb.run_command("terminal.focus_prev");
        assert_eq!(wb.windows.last().unwrap().win.id, third);
        // A click on one gives it the keys.
        let mid = rect(&wb, second);
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(mid.x + 3, mid.y + 2), mods: Mods::NONE }));
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(mid.x + 3, mid.y + 2), mods: Mods::NONE }));
        assert_eq!(wb.windows.last().unwrap().win.id, second);
        // The tab's own closed: the next leads the rest, in its tab.
        wb.run_command("terminal.focus_prev");
        assert_eq!(wb.windows.last().unwrap().win.id, first);
        wb.run_command("terminal.kill");
        wb.tick(Instant::now());
        assert!(!wb.windows.iter().any(|w| w.win.id == first));
        assert_eq!(wb.term_lead(third), second);
        assert_eq!(wb.shell.dock.bottom.current(), Some(crate::dock::Tab::Pane(second)));
        assert!(rect(&wb, second).x < rect(&wb, third).x && rect(&wb, second).w > 10);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_panel_has_vs_codes_tabs_and_resizes() {
        let (dir, mut wb) = project("paneltabs");
        keys(&mut wb, &["Ctrl+J"]);
        assert!(wb.shell.dock.bottom.visible);
        let names = |wb: &Workbench| wb.tree().find_target("part.bottom").map(|p| p.children.iter().filter(|c| c.role == "tab").map(|c| c.name.split_once(' ').map_or(c.name.clone(), |(_, n)| n.to_string())).collect::<Vec<_>>()).unwrap_or_default();
        let plain = |v: Vec<String>| v.into_iter().map(|n| n.trim_start_matches(|c: char| !c.is_ascii_alphabetic()).to_string()).collect::<Vec<_>>();
        assert_eq!(plain(names(&wb)), ["Problems", "Output", "Debug Console", "Terminal"]);
        // Terminal: one starts in its place; + starts a second beside it.
        run(&mut wb, json!({"cmd": "click", "target": "tab.terminal"}));
        assert!(wb.windows.last().unwrap().term.is_some());
        let r = run(&mut wb, json!({"cmd": "click", "target": "panel.new_terminal"}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(plain(names(&wb)), ["Problems", "Output", "Debug Console", "Terminal", "Terminal 2"]);
        // Maximize, then restore.
        let h = wb.layout().bottom.unwrap().h;
        run(&mut wb, json!({"cmd": "click", "target": "panel.maximize"}));
        // (Over the whole of the editors' place.)
        let l = wb.layout();
        assert!(l.bottom.unwrap().y <= l.editors.y && l.bottom.unwrap().h > h, "{l:?}");
        run(&mut wb, json!({"cmd": "click", "target": "panel.maximize"}));
        assert_eq!(wb.layout().bottom.unwrap().h, h);
        // The top edge (not on a tab) drags it taller.
        let b = wb.layout().bottom.unwrap();
        let x = b.x + 1;
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(x, b.y), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Drag(Button::Left), pos: Point::new(x, b.y - 4), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(x, b.y - 4), mods: Mods::NONE }));
        assert_eq!(wb.layout().bottom.unwrap().h, b.h + 4);
        // Close.
        run(&mut wb, json!({"cmd": "click", "target": "panel.close"}));
        assert!(!wb.shell.dock.bottom.visible);
        // The menu bar's layout toggles show and hide the parts.
        let left = wb.shell.dock.left.visible;
        let r = run(&mut wb, json!({"cmd": "click", "target": "layout.view.sidebar"}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(wb.shell.dock.left.visible, !left);
        run(&mut wb, json!({"cmd": "click", "target": "layout.view.panel"}));
        assert!(wb.shell.dock.bottom.visible);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_and_data_files_have_a_toolbar() {
        let (dir, mut wb) = project("docview");
        std::fs::write(dir.join("data.json"), "{\n  \"name\": \"turbine\",\n  \"deps\": {\n    \"needle\": 3\n  }\n}\n").unwrap();
        wb.goto_file(&dir.join("data.json"), Some(0), 0);
        wait_until(&mut wb, "the language", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("json"));
        // Tree: folding and a search; Enter on a value goes to its line.
        let r = run(&mut wb, json!({"cmd": "click", "target": "docview.tree"}));
        assert_eq!(r["ok"], true, "{r}");
        wait_until(&mut wb, "the tree", |wb| wb.tree().find_target("docview.treeview").is_some());
        keys(&mut wb, &["/"]);
        run(&mut wb, json!({"cmd": "type", "text": "needle"}));
        let v = wb.tree().find_target("docview.treeview").and_then(|n| n.value.clone()).unwrap_or_default();
        assert!(v.contains("1 found"), "{v}");
        keys(&mut wb, &["Enter", "Enter"]);
        assert_eq!(wb.doc_mode(wb.windows.last().unwrap().win.id), docview::Mode::Source);
        assert_eq!(wb.windows.last().unwrap().ed.cursor_line_col().0, 3);
        // Word wrap from the toolbar (and Alt+Z).
        let before = wb.windows.last().unwrap().ed.wrap;
        run(&mut wb, json!({"cmd": "click", "target": "docview.wrap"}));
        assert_eq!(wb.windows.last().unwrap().ed.wrap, !before);
        keys(&mut wb, &["Alt+Z"]);
        assert_eq!(wb.windows.last().unwrap().ed.wrap, before);
        // Markdown: Preview in the window itself.
        wb.goto_file(&dir.join("notes.md"), Some(0), 0);
        wait_until(&mut wb, "markdown", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("markdown"));
        run(&mut wb, json!({"cmd": "click", "target": "docview.preview"}));
        let id = wb.windows.last().unwrap().win.id;
        wait_until(&mut wb, "the rendered page", |wb| wb.docviews.get(&id).is_some_and(|d| d.alt.doc.rope.to_string().contains("Notes") && !d.alt.doc.rope.to_string().contains('#')));
        // Word Wrap off: the page's lines run on (rendered wide).
        let wrapped_lines = wb.docviews[&id].alt.doc.len_lines();
        let r = run(&mut wb, json!({"cmd": "click", "target": "docview.wrap"}));
        assert!(!wb.docviews[&id].preview_wrap, "{r}");
        let _ = wrapped_lines;
        // Typing doesn't change the file; Esc is back to Source.
        keys(&mut wb, &["x", "Esc"]);
        assert_eq!(wb.windows.last().unwrap().ed.doc.rope.to_string(), "# Notes\n");
        assert_eq!(wb.doc_mode(id), docview::Mode::Source);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn outline_and_timeline_sit_under_the_explorer() {
        let (dir, mut wb) = project("sections");
        // (Retried: the workbench's own git status, in the background, can
        // hold the index's lock a moment.)
        let git = |args: &[&str]| {
            let mut last = String::new();
            for _ in 0..20 {
                let out = std::process::Command::new("git").arg("-C").arg(&dir).args(args).env("GIT_AUTHOR_NAME", "T").env("GIT_AUTHOR_EMAIL", "t@x").env("GIT_COMMITTER_NAME", "T").env("GIT_COMMITTER_EMAIL", "t@x").output().unwrap();
                if out.status.success() {
                    return;
                }
                last = String::from_utf8_lossy(&out.stderr).into_owned();
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("git {args:?}: {last}");
        };
        git(&["init", "-q"]);
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "First commit"]);
        wb.goto_file(&dir.join("src/main.rs"), Some(0), 0);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        // Outline open below the Explorer: main's symbol listed.
        wait_until(&mut wb, "the outline", |wb| wb.shell.outline.list.rows.iter().any(|r| r.text.contains("main")));
        let l = wb.layout();
        let (main, secs) = wb.shell.dock.sections_in(Side::Left, l.left.unwrap()).unwrap();
        // (Open Editors first, folded as VS Code has it, above the folders;
        // then Outline, Timeline under them.)
        assert_eq!(secs.len(), 3);
        assert!(secs[0].1.y < main.y && secs[1].1.y >= main.bottom() && secs[2].1.y > secs[1].1.y, "Open Editors above the tree, the others under it");
        assert!(secs[0].2.is_none() && secs[1].2.is_some() && secs[2].2.is_none(), "Open Editors folded, Outline open, Timeline folded: {secs:?}");
        assert!(main.h >= 4 && wb.shell.outline.list.area == secs[1].2.unwrap());
        // Opened, it's as tall as its list; the folders get a header of their own.
        {
            wb.shell.dock.sections[0].1 = true;
            wb.update_open_editors();
            let (main, secs) = wb.shell.dock.sections_in(Side::Left, l.left.unwrap()).unwrap();
            assert_eq!(secs[0].2.unwrap().h, wb.shell.open_editors.rows.len() as i32);
            assert_eq!(wb.shell.dock.tree_header(Side::Left, l.left.unwrap()).unwrap().y, main.y - 1);
            wb.shell.dock.sections[0].1 = false;
        }
        // A click on an Outline row: the cursor (and view) at it.
        wb.goto_file(&dir.join("src/main.rs"), Some(2), 0);
        let ob = secs[1].2.unwrap();
        let row = wb.shell.outline.list.rows.iter().position(|r| r.text.contains("main")).unwrap();
        let at = Point::new(ob.x + 3, ob.y + (row - wb.shell.outline.list.scroll) as i32);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: at, mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: at, mods: Mods::NONE }));
        let ed = &wb.windows.iter().rev().find(|w| w.ed.doc.path.as_deref() == Some(dir.join("src/main.rs").as_path())).unwrap().ed;
        assert_eq!(ed.cursor_line_col().0, wb.shell.outline.lines[row], "the cursor at the item");
        // A tooltip made a window over it: the Outline stays with the file.
        {
            let d = wb.desktop();
            wb.open_doc_window("main", "# main\n\nwords\n", Rect::new(d.x + 10, d.y + 2, 10, 1));
            let mut surf = Surface::new(120, 36);
            wb.render(&mut surf);
            wb.tick(Instant::now());
            assert!(wb.shell.outline.list.rows.iter().any(|r| r.text.contains("main")), "the Outline kept");
            wb.close_tip_windows(None);
        }
        // Timeline: a click on its title opens it; it lists the commit.
        let th = secs[2].1;
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(th.x + 3, th.y), mods: Mods::NONE }));
        wait_until(&mut wb, "the timeline", |wb| wb.shell.timeline.list.rows.iter().any(|r| r.text == "First commit"));
        // Dragging the Outline's header resizes it.
        let (_, secs) = wb.shell.dock.sections_in(Side::Left, wb.layout().left.unwrap()).unwrap();
        let (h, oh) = (secs[1].1, secs[1].2.unwrap().h);
        let at = Point::new(h.right() - 3, h.y);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: at, mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Drag(Button::Left), pos: Point::new(at.x, at.y - 2), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(at.x, at.y - 2), mods: Mods::NONE }));
        let (_, secs) = wb.shell.dock.sections_in(Side::Left, wb.layout().left.unwrap()).unwrap();
        assert_eq!(secs[1].2.unwrap().h, oh + 2);
        // And down, with the Outline's own list under the pointer (it has the keys).
        wb.shell.focus = shell::Focus::View(crate::dock::Tab::Outline);
        let h = secs[1].1;
        let at = Point::new(h.right() - 3, h.y);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: at, mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Drag(Button::Left), pos: Point::new(at.x, at.y + 3), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(at.x, at.y + 3), mods: Mods::NONE }));
        let (_, secs) = wb.shell.dock.sections_in(Side::Left, wb.layout().left.unwrap()).unwrap();
        assert_eq!(secs[1].2.unwrap().h, oh - 1);
        // Enter on the commit: its change as a diff page.
        let (_, secs) = wb.shell.dock.sections_in(Side::Left, wb.layout().left.unwrap()).unwrap();
        let b = secs[2].2.unwrap();
        for _ in 0..2 {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(b.x + 3, b.y), mods: Mods::NONE }));
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(b.x + 3, b.y), mods: Mods::NONE }));
        }
        wait_until(&mut wb, "the diff", |wb| wb.windows.last().is_some_and(|w| w.win.title.contains("main.rs @")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scroll_bars_scroll_the_view_not_the_cursor() {
        let (dir, mut wb) = project("bars");
        let text: String = (0..300).map(|i| format!("line {i} {}\n", "x".repeat(i % 7 * 40))).collect();
        std::fs::write(dir.join("long.txt"), text).unwrap();
        wb.goto_file(&dir.join("long.txt"), Some(0), 0);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let r = wb.windows.last().unwrap().win.rect;
        let press = |wb: &mut Workbench, kind: MouseKind, p: Point| wb.event(Event::Mouse(MouseEvent { kind, pos: p, mods: Mods::NONE }));
        // A press halfway down the track: there at once; the cursor stays.
        let mid = Point::new(r.right() - 1, r.y + r.h / 2);
        press(&mut wb, MouseKind::Down(Button::Left), mid);
        let y1 = wb.windows.last().unwrap().ed.scroll_y;
        assert!(y1 > 100 && y1 < 200, "{y1}");
        assert_eq!(wb.windows.last().unwrap().ed.cursor, 0);
        // Dragging on from there.
        press(&mut wb, MouseKind::Drag(Button::Left), Point::new(mid.x, mid.y + 5));
        press(&mut wb, MouseKind::Up(Button::Left), Point::new(mid.x, mid.y + 5));
        let y2 = wb.windows.last().unwrap().ed.scroll_y;
        assert!(y2 > y1, "{y1} {y2}");
        // Drawing keeps the view where the bar put it.
        wb.render(&mut surf);
        assert_eq!(wb.windows.last().unwrap().ed.scroll_y, y2);
        // Sideways: the bottom edge's track.
        let skip = wb.hbar_skip();
        let at = Point::new(r.x + skip + 1 + (r.w - skip - 4) / 2, r.bottom() - 1);
        press(&mut wb, MouseKind::Down(Button::Left), at);
        press(&mut wb, MouseKind::Up(Button::Left), at);
        assert!(wb.windows.last().unwrap().ed.scroll_x > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn markdown_outline_jumps() {
        let (dir, mut wb) = project("mdoutline");
        std::fs::write(dir.join("doc.md"), "# One\n\ntext\n\n## Two\n\nmore\n\n## Three\n\nend\n").unwrap();
        wb.goto_file(&dir.join("doc.md"), Some(0), 0);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        wait_until(&mut wb, "the outline", |wb| wb.shell.outline.list.rows.iter().any(|r| r.text.contains("Three")));
        let rows: Vec<String> = wb.shell.outline.list.rows.iter().map(|r| r.text.clone()).collect();
        let i = rows.iter().position(|r| r.contains("Three")).unwrap();
        wb.outline_goto_pub(i, true);
        assert_eq!(wb.windows.last().unwrap().ed.cursor_line_col().0, 8, "{rows:?} {:?}", wb.shell.outline.lines);
        // In Preview: the page scrolls to the heading.
        let id = wb.windows.last().unwrap().win.id;
        wb.set_doc_mode(id, docview::Mode::Preview);
        wait_until(&mut wb, "the page", |wb| wb.docviews[&id].alt.doc.rope.to_string().contains("Three"));
        wb.outline_goto_pub(i, true);
        let alt = &wb.docviews[&id].alt;
        assert!(alt.doc.line(alt.scroll_y).contains("Three"), "{}", alt.doc.line(alt.scroll_y));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_data_tree_edits_values_and_has_a_menu() {
        let (dir, mut wb) = project("treeedit");
        std::fs::write(dir.join("d.json"), "{\n  \"name\": \"old\",\n  \"n\": [1, 2]\n}\n").unwrap();
        wb.goto_file(&dir.join("d.json"), Some(0), 0);
        wait_until(&mut wb, "json", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("json"));
        let id = wb.windows.last().unwrap().win.id;
        wb.set_doc_mode(id, docview::Mode::Tree);
        wait_until(&mut wb, "the tree", |wb| wb.docviews[&id].tree.as_ref().is_some_and(|t| t.rows() >= 2));
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        // Expand All and Collapse All: one toggle.
        assert!(wb.tree().find_target("docview.expand").is_some() && wb.tree().find_target("docview.collapse").is_none());
        run(&mut wb, json!({"cmd": "click", "target": "docview.expand"}));
        assert!(wb.tree().find_target("docview.collapse").is_some() && wb.tree().find_target("docview.expand").is_none());
        run(&mut wb, json!({"cmd": "click", "target": "docview.collapse"}));
        assert!(wb.tree().find_target("docview.expand").is_some());
        wb.render(&mut surf);
        // Right-click "name": the menu; Copy Path.
        let a = wb.docviews[&id].tree.as_ref().unwrap().area;
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Right), pos: Point::new(a.x + 4, a.y + 1), mods: Mods::NONE }));
        assert!(wb.docviews[&id].menu.is_some());
        let r = run(&mut wb, json!({"cmd": "click", "target": "menuitem:Copy Path"}));
        if r["ok"] != true {
            // (The menu's items aren't agent nodes: the action itself.)
            wb.tree_action(id, "copy_path");
        }
        assert_eq!(wb.clipboard, ".name");
        // F2: edit its value; the file's text changes (undoably).
        wb.docviews.get_mut(&id).unwrap().menu = None;
        keys(&mut wb, &["F2"]);
        assert_eq!(wb.dialog.as_ref().map(|d| d.title.as_str()), Some("Edit Value"));
        assert_eq!(wb.dialog.as_ref().and_then(|d| d.value("value")).as_deref(), Some("\"old\""));
        // (The old value is selected: typing replaces it.)
        run(&mut wb, json!({"cmd": "type", "text": "\"new\""}));
        keys(&mut wb, &["Enter"]);
        let text = wb.windows.iter().find(|w| w.win.id == id).unwrap().ed.doc.rope.to_string();
        assert!(text.contains("\"name\": \"new\""), "{text}");
        wait_until(&mut wb, "the tree again", |wb| wb.docviews[&id].tree.as_ref().and_then(|t| t.node(&[0]).and_then(|n| n.value.clone())).as_deref() == Some("new"));
        let text_of = |wb: &Workbench| wb.windows.iter().find(|w| w.win.id == id).unwrap().ed.doc.rope.to_string();
        // Ins on "name": an entry after it (key, then a value; null by default).
        keys(&mut wb, &["Insert"]);
        assert_eq!(wb.dialog.as_ref().map(|d| d.title.as_str()), Some("Add After"));
        run(&mut wb, json!({"cmd": "type", "text": "k"}));
        keys(&mut wb, &["Enter"]);
        assert!(text_of(&wb).contains("\"name\": \"new\",\n  \"k\": null,\n  \"n\""), "{}", text_of(&wb));
        // Del on it: gone again, commas and all.
        wait_until(&mut wb, "k listed", |wb| wb.docviews[&id].tree.as_ref().is_some_and(|t| t.node(&[1]).and_then(|n| n.key.clone()).as_deref() == Some("k")));
        keys(&mut wb, &["Down", "Delete"]);
        assert_eq!(text_of(&wb), "{\n  \"name\": \"new\",\n  \"n\": [1, 2]\n}\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_editor_has_a_right_click_menu() {
        let (dir, mut wb) = project("edmenu");
        wb.goto_file(&dir.join("notes.md"), Some(0), 0);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let a = wb.windows.last().unwrap().ed.area();
        let at = Point::new(a.x + a.w / 2, a.y);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Right), pos: at, mods: Mods::NONE }));
        assert!(wb.ed_menu.is_some());
        wb.render(&mut surf);
        let i = wb.ed_menu.as_ref().unwrap().2.iter().position(|c| *c == "edit.select_all").unwrap();
        let r = wb.ed_menu.as_ref().unwrap().0.item_rect(i).unwrap();
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(r.x + 1, r.y), mods: Mods::NONE }));
        assert!(wb.ed_menu.is_none());
        assert_eq!(wb.windows.last().unwrap().ed.selected_text().as_deref(), Some("# Notes\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_title_row_outside_the_app() {
        // (A terminal or a browser tab has its own title.)
        let mut wb = bench();
        wb.event(Event::Resize(120, 30));
        wb.setting_set("title_bar", "on");
        wb.setting_set("title_row", "on");
        assert_eq!(wb.title_rows(), 0);
        assert!(!wb.top_items().iter().any(|t| t.action.starts_with("win:")));
    }

    #[test]
    fn its_own_title_bar_is_the_menu_row_as_vs_codes() {
        let mut wb = bench();
        wb.set_app_window();
        wb.event(Event::Resize(120, 30));
        wb.setting_set("title_row", "off");
        wb.setting_set("title_bar", "on");
        // (One row: the menus, ← → and the command center, the toggles, the
        // window's buttons; the client area is the whole window.)
        assert_eq!(wb.client_area(), Rect::new(0, 0, 120, 30));
        assert_eq!(wb.size, (120, 30));
        assert!(wb.own_title_bar());
        let items = wb.top_items();
        let find = |a: &str| items.iter().find(|t| t.action == a).map(|t| t.rect).unwrap_or_else(|| panic!("{a}: {items:?}"));
        let (center, back, sidebar, close) = (find("center"), find("go.back"), find("view.sidebar"), find("win:3"));
        let titles = wb.menubar.title_rects();
        let last_menu = titles.iter().rev().find(|r| r.w > 0 && r.right() < center.x).unwrap();
        assert!(last_menu.right() < back.x && back.right() <= center.x && center.right() < sidebar.x && sidebar.right() <= close.x, "{items:?}");
        assert_eq!(close.right(), 120);
        let at = |r: Rect| Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(r.x + 1, 0), mods: Mods::NONE });
        wb.event(at(find("win:1")));
        assert_eq!(wb.take_window_op(), 1);
        wb.event(at(close));
        assert_eq!(wb.take_window_op(), 3);
        // The free part of the row: a move.
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(back.x - 1, 0), mods: Mods::NONE }));
        assert_eq!(wb.take_window_op(), 4);
        // The command center: Go to File.
        wb.event(at(center));
        assert!(wb.shell.palette.is_some());
        keys(&mut wb, &["Esc"]);
        let mut surf = Surface::new(120, 30);
        wb.render(&mut surf);
        let t = surf.to_text();
        let row = t.lines().next().unwrap();
        assert!(row.contains("File  Edit") && row.contains(" ← ") && row.contains("[▌]") && row.trim_end().ends_with("[▼][▲][■]"), "{row}");
        // A click on a menu's title still opens it.
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(3, 0), mods: Mods::NONE }));
        assert!(wb.menubar.is_open());
    }

    #[test]
    fn a_title_row_above_the_menus_moves_the_window() {
        let mut wb = bench();
        wb.set_app_window();
        wb.event(Event::Resize(120, 30));
        wb.setting_set("title_bar", "on");
        assert_eq!(wb.title_rows(), 1);
        // (The rest a row lower and a row shorter; the menu row has no
        // window buttons now.)
        assert_eq!(wb.size, (120, 29));
        assert!(!wb.top_items().iter().any(|t| t.action.starts_with("win:")));
        let mut surf = Surface::new(120, 30);
        wb.render(&mut surf);
        let t = surf.to_text();
        let mut rows = t.lines();
        let title = rows.next().unwrap();
        assert!(title.contains("Turbine") && title.trim_end().ends_with("×"), "{title}");
        assert!(rows.next().unwrap().contains("File  Edit"), "{t}");
        let down = |x: i32, y: i32| Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(x, y), mods: Mods::NONE });
        // Anywhere on it moves the window; twice quickly maximizes.
        wb.event(down(30, 0));
        assert_eq!(wb.take_window_op(), 4);
        wb.event(down(31, 0));
        assert_eq!(wb.take_window_op(), 2);
        // Its buttons.
        wb.event(down(118, 0));
        assert_eq!(wb.take_window_op(), 3);
        wb.event(down(112, 0));
        assert_eq!(wb.take_window_op(), 1);
        // A click on the menus' row (now row 1) opens a menu.
        wb.event(down(3, 1));
        assert!(wb.menubar.is_open());
        keys(&mut wb, &["Esc"]);
        // Off again: one row, the window whole.
        wb.setting_set("title_row", "off");
        assert_eq!(wb.size, (120, 30));
    }

    #[test]
    fn tooltips_render_markdown_in_colour() {
        let wb = bench();
        let rich = wb.markdown_rich("```rust\nfn area(w: u32) -> u32\n```\n---\nThe **area** of `w`.", 70);
        let text: Vec<String> = rich.iter().map(|l| l.iter().map(|(t, _)| t.as_str()).collect()).collect();
        assert!(text.iter().any(|l| l.contains("fn area")) && !text.iter().any(|l| l.contains("```")), "{text:?}");
        // The code's type in a colour of its own.
        let code = rich.iter().find(|l| l.iter().any(|(t, _)| t.contains("fn"))).unwrap();
        let ty = code.iter().find(|(t, _)| t == "u32").unwrap().1;
        assert_ne!(ty.fg, wb.theme.scheme.tooltip.fg, "{code:?}");
        // Inline code in the file's language: its type and its punctuation apart.
        let rich = wb.markdown_rich_in("Type: `const char *const[45]`", 70, Some("c"));
        let line = rich.iter().find(|l| l.iter().any(|(t, _)| t.contains("char"))).unwrap();
        let styles: std::collections::HashSet<_> = line.iter().filter(|(t, _)| !t.trim().is_empty() && !t.contains("Type")).map(|(_, s)| (s.fg.0, s.fg.1, s.fg.2)).collect();
        assert!(styles.len() >= 2, "{line:?}");
    }

    #[test]
    fn the_status_line_has_vs_codes_items() {
        let (dir, mut wb) = project("statusline");
        wb.goto_file(&dir.join("src/main.rs"), Some(1), 4);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let t = surf.to_text();
        let last = t.lines().last().unwrap().to_string();
        assert!(last.contains("Ln 2, Col 5") && last.contains("UTF-8"), "{last}");
        wait_until(&mut wb, "the language", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("rust"));
        wb.render(&mut surf);
        assert!(surf.to_text().lines().last().unwrap().contains("Rust"));
        // The line ends: a click opens a list above it; CRLF picked.
        let r = run(&mut wb, json!({"cmd": "click", "target": "status.file.line_ending"}));
        assert_eq!(r["ok"], true, "{r}");
        let (p, _, acts) = wb.status_menu.as_ref().expect("the drop-up");
        assert!(p.rect().bottom() <= 35 && acts.len() == 2);
        keys(&mut wb, &["Down", "Enter"]);
        assert_eq!(wb.windows.last().unwrap().ed.doc.line_ending, turbine_text::encoding::LineEnding::CrLf);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn terminals_have_a_right_click_menu() {
        let (dir, mut wb) = project("termmenu");
        keys(&mut wb, &["Ctrl+`"]);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let inner = wb.windows.last().unwrap().win.inner();
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Right), pos: Point::new(inner.x + 5, inner.y + 2), mods: Mods::NONE }));
        let cmds = wb.ed_menu.as_ref().map(|m| m.2.clone()).unwrap_or_default();
        assert!(cmds.contains(&"terminal.paste") && cmds.contains(&"terminal.kill"), "{cmds:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_workspace_holds_several_folders() {
        let (dir, mut wb) = project("workspace");
        let other = std::env::temp_dir().join(format!("turbine-workspace2-{}", std::process::id()));
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("second.txt"), "hi").unwrap();
        wait_until(&mut wb, "the listing", |wb| wb.shell.explorer.list.rows.len() >= 4);
        // File > Add Folder to Workspace: the folder, typed, Select.
        wb.run_command("file.add_folder");
        assert_eq!(wb.dialog.as_ref().map(|d| d.title.as_str()), Some("Add Folder to Workspace"));
        run(&mut wb, json!({"cmd": "type", "text": other.display().to_string()}));
        keys(&mut wb, &["Enter"]);
        assert_eq!(wb.shell.explorer.extra, vec![other.clone()]);
        // Both trees in the Explorer, each under its name.
        let name = other.file_name().unwrap().to_string_lossy().into_owned();
        wait_until(&mut wb, "both trees", |wb| wb.shell.explorer.list.rows.iter().any(|r| r.text == "second.txt") && wb.shell.explorer.list.rows.iter().any(|r| r.text == "notes.md"));
        assert!(wb.shell.explorer.list.rows.iter().any(|r| r.heading && r.text == name));
        // Each folder folds to its heading (▾ ▸), as VS Code's do.
        let i = wb.shell.explorer.list.rows.iter().position(|r| r.heading && r.text == name).unwrap();
        assert_eq!(wb.shell.explorer.list.rows[i].icon, "▾");
        assert_eq!(wb.shell.explorer.activate(i), None);
        assert_eq!(wb.shell.explorer.list.rows[i].icon, "▸");
        assert!(!wb.shell.explorer.list.rows.iter().any(|r| r.text == "second.txt"));
        assert!(wb.shell.explorer.list.rows.iter().any(|r| r.text == "notes.md"), "the other stays open");
        wb.shell.explorer.expand(i);
        assert!(wb.shell.explorer.list.rows.iter().any(|r| r.text == "second.txt"));
        // Right-click its heading: Remove Folder from Workspace.
        let i = wb.shell.explorer.list.rows.iter().position(|r| r.heading && r.text == name).unwrap();
        wb.ex_command("remove_root", i);
        assert!(wb.shell.explorer.extra.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::remove_dir_all(&other).unwrap();
    }

    #[test]
    fn the_wheel_scrolls_tabs_and_breadcrumbs_sideways() {
        let dir = std::env::temp_dir().join(format!("turbine-tabscroll-{}/a/very/deeply/nested/folder/structure/here", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut wb = bench();
        wb.dispatch(Event::Resize(90, 20));
        if wb.shell.dock.left.visible {
            wb.run_command("view.sidebar");
        }
        for i in 0..8 {
            let p = dir.join(format!("a_long_file_name_{i:02}.rs"));
            std::fs::write(&p, "fn main() {}\n").unwrap();
            wb.goto_file(&p, Some(0), 0);
        }
        let mut surf = Surface::new(90, 20);
        wb.render(&mut surf);
        let l = wb.layout();
        let tr = l.editor_tabs.unwrap();
        assert!(!wb.shell.tab_more.is_empty());
        let first = |wb: &Workbench| wb.shell.editor_tab_rects.first().map(|t| t.0);
        let before = first(&wb);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollUp, pos: Point::new(tr.x + 2, tr.y), mods: Mods::NONE }));
        wb.render(&mut surf);
        assert_ne!(first(&wb), before, "the wheel scrolls the tabs");
        // The breadcrumbs: cut at the start; the wheel shows it.
        let br = wb.layout().breadcrumbs.unwrap();
        let x0 = wb.shell.crumbs.first().map(|c| c.0.x).unwrap();
        for _ in 0..30 {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollUp, pos: Point::new(br.x + 3, br.y), mods: Mods::NONE }));
        }
        wb.render(&mut surf);
        assert!(wb.shell.crumbs.first().map(|c| c.0.x).unwrap() > x0, "scrolled to the start");
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("turbine-tabscroll-{}", std::process::id())));
    }

    #[test]
    fn a_long_tooltip_scrolls_without_shrinking() {
        let mut wb = bench();
        wb.dispatch(Event::Resize(100, 40));
        let text: String = (0..30).map(|i| format!("line {i}\n")).collect();
        wb.tip.at = Some((Point::new(10, 5), Instant::now()));
        wb.tip.shown = Some((Rect::new(10, 5, 1, 1), text));
        let mut surf = Surface::new(100, 40);
        wb.render(&mut surf);
        let r = wb.tip.drawn.get().unwrap();
        assert_eq!(r.h, 20, "half the screen");
        // Scrolling it moves smoothly in place without shrinking or popping out a window.
        let n = wb.windows.len();
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollDown, pos: Point::new(r.x + 1, r.y + 1), mods: Mods::NONE }));
        assert!(wb.tip.shown.is_some());
        assert_eq!(wb.windows.len(), n);
        assert_eq!(wb.tip.scroll.get(), 1);
        wb.render(&mut surf);
        let r2 = wb.tip.drawn.get().unwrap();
        assert_eq!(r2.h, r.h, "tooltip keeps its height while scrolling");
        // Clicking the bottom scrollbar track scrolls down to the bottom.
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(r2.right() - 1, r2.bottom() - 2), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(r2.right() - 1, r2.bottom() - 2), mods: Mods::NONE }));
        assert_eq!(wb.tip.scroll.get(), wb.tip.max_scroll.get());
        // Clicking the tooltip body pops it out into a window where it was.
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(r2.x + 1, r2.y + 1), mods: Mods::NONE }));
        assert!(wb.tip.shown.is_none());
        assert_eq!(wb.windows.len(), n + 1);
        let w = wb.windows.last().unwrap();
        assert!(w.ed.doc.rope.to_string().contains("line 29"));
        // (Where the tip was, kept inside the editors' area.)
        let d = wb.desktop();
        assert!(w.win.rect.y <= r.y && d.contains(Point::new(w.win.rect.x, w.win.rect.y)), "where the tip was: {:?} {r:?}", w.win.rect);
    }

    #[test]
    fn the_ai_box_takes_lines_mentions_and_attachments() {
        let (dir, mut wb) = project("aibox");
        std::fs::write(dir.join("notes.txt"), "remember the milk\n").unwrap();
        wb.dispatch(Event::Resize(140, 44));
        wb.run_command("ai.chat");
        wb.dialog = None;
        wb.shell.focus = Focus::Chat;
        // Shift+Enter and a tap of Right Shift: new lines; the box grows.
        for c in "one".chars() {
            wb.key(KeyEvent::plain(Key::Char(c)));
        }
        wb.key(KeyEvent::new(Key::Enter, Mods::SHIFT));
        wb.key(KeyEvent::plain(Key::Char('2')));
        wb.event(Event::ModKey(turbine_ui::ModKey::RightShift, true));
        wb.event(Event::ModKey(turbine_ui::ModKey::RightShift, false));
        wb.key(KeyEvent::plain(Key::Char('3')));
        assert_eq!(wb.shell.chat_box.text, "one\n2\n3");
        // (Shift held for a capital: no tap.)
        wb.event(Event::ModKey(turbine_ui::ModKey::RightShift, true));
        wb.event(Event::Key(KeyEvent::new(Key::Char('X'), Mods::SHIFT)));
        wb.event(Event::ModKey(turbine_ui::ModKey::RightShift, false));
        assert_eq!(wb.shell.chat_box.text, "one\n2\n3X");
        // @: the list of what can be attached; Enter attaches the pick.
        wb.key(KeyEvent::plain(Key::Char(' ')));
        for c in "@notes.t".chars() {
            wb.key(KeyEvent::plain(Key::Char(c)));
        }
        wait_until(&mut wb, "the @ list", |wb| wb.chat.popup.as_ref().is_some_and(|(p, _)| p.items.iter().any(|i| i.0 == "notes.txt")));
        wb.key(KeyEvent::plain(Key::Enter));
        assert!(wb.shell.chat_box.text.ends_with("@notes.txt "), "{:?}", wb.shell.chat_box.text);
        assert_eq!(wb.shell.chat_box.attached, [crate::chat_box::Attach::File(dir.join("notes.txt"))]);
        // (Drawn: its chip; its × takes it away.)
        let mut surf = Surface::new(140, 44);
        wb.render(&mut surf);
        assert!(surf.to_text().contains("notes.txt ×"), "{}", surf.to_text());
        let x = wb.shell.chat_box.chip_rects.borrow()[0].1;
        let r = wb.chat_part_rect().unwrap();
        wb.chat_box_click(r, Point::new(x.x, x.y));
        assert!(wb.shell.chat_box.attached.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ctrl_n_makes_a_file_with_none_open() {
        for km in ["DOS", "Vim", "VS Code"] {
            let (dir, mut wb) = project(&format!("ctrln-{km}"));
            wb.setting_set("keymap", km);
            wb.new_terminal(vec!["sh".into()]);
            wb.layout_dock();
            if let Some(id) = wb.windows.iter().find(|w| w.term.is_some()).map(|w| w.win.id) {
                wb.shell.dock.show(crate::dock::Tab::Pane(id));
            }
            wb.open_path(&dir.join("notes.md"));
            for _ in 0..6 {
                if !wb.windows.iter().any(|w| w.special.is_none() && w.term.is_none() && w.dock.is_none()) {
                    break;
                }
                wb.run_command("file.close");
                wb.dialog = None;
            }
            let before = wb.windows.iter().filter(|w| w.special.is_none() && w.term.is_none()).count();
            keys(&mut wb, &["Ctrl+N"]);
            let after = wb.windows.iter().filter(|w| w.special.is_none() && w.term.is_none()).count();
            assert_eq!(after, before + 1, "{km}: focus {:?}", wb.shell.focus);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn the_at_list_takes_keys_and_clicks() {
        let (dir, mut wb) = project("atlist");
        wb.dispatch(Event::Resize(140, 44));
        wb.run_command("view.secondary");
        wb.shell.focus = Focus::Chat;
        let mut surf = Surface::new(140, 44);
        wb.event(Event::Key(KeyEvent::plain(Key::Char('@'))));
        wait_until(&mut wb, "the @ list", |wb| wb.chat.popup.as_ref().is_some_and(|(p, _)| p.items.len() > 5));
        wb.render(&mut surf);
        // Keys: Down twice, Enter → the third item (@problems).
        wb.event(Event::Key(KeyEvent::plain(Key::Down)));
        wb.event(Event::Key(KeyEvent::plain(Key::Down)));
        wb.event(Event::Key(KeyEvent::plain(Key::Enter)));
        assert_eq!(wb.shell.chat_box.attached, [crate::chat_box::Attach::Special("problems")], "keys");
        // A click on an item picks it.
        wb.event(Event::Key(KeyEvent::plain(Key::Char('@'))));
        wb.render(&mut surf);
        let r = wb.chat.popup.as_ref().unwrap().0.item_rect(0).expect("drawn");
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(r.x + 2, r.y), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(r.x + 2, r.y), mods: Mods::NONE }));
        assert!(wb.shell.chat_box.attached.contains(&crate::chat_box::Attach::Special("file")), "click: {:?}", wb.shell.chat_box.attached);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn several_chats_new_switch_delete_temporary_and_kept() {
        let (dir, mut wb) = project("chats");
        let look = dir.join("look.json");
        wb.look_path = Some(look.clone());
        wb.restore_session();
        wait_until(&mut wb, "the session read", |wb| wb.session.restoring.is_none() && wb.chat_store.loaded);
        let log = |wb: &Workbench| wb.windows.iter().find(|w| w.special == Some("chat")).map(|w| w.ed.doc.rope.to_string()).unwrap_or_default();
        // A first chat, named by its first message.
        wb.chat_named("first question about the build");
        wb.append_chat("\n## You\n\nfirst question about the build\n\n## Model\n\nanswer one\n");
        wb.chat_history.push(ChatMessage { role: "user".into(), content: "first question about the build".into() });
        assert_eq!(wb.chat_title(), "first question about the build");
        // A second chat: empty; the first waits.
        wb.run_command("chat.new");
        assert!(!log(&wb).contains("answer one") && wb.chat_history.is_empty());
        wb.chat_named("second");
        wb.append_chat("\n## You\n\nsecond\n\n## Model\n\nanswer two\n");
        wb.chat_history.push(ChatMessage { role: "user".into(), content: "second".into() });
        assert_eq!(wb.chats.len(), 1);
        // The list switches back.
        let id = wb.chats[0].id;
        assert!(wb.chat_thread_choice(&format!("chat:switch:{id}")));
        assert!(log(&wb).contains("answer one"), "{}", log(&wb));
        assert_eq!(wb.chats.len(), 1, "the second waits now");
        // A temporary chat isn't kept once left.
        wb.run_command("chat.temp");
        wb.chat_named("scratch");
        wb.append_chat("\n## You\n\nscratch\n");
        wb.chat_history.push(ChatMessage { role: "user".into(), content: "scratch".into() });
        let other = wb.chats.iter().find(|t| t.title == "first question about the build").unwrap().id;
        wb.chat_switch(other);
        assert!(!wb.chats.iter().any(|t| t.title == "scratch"), "temporary gone");
        // Kept across a restart: both chats.
        wb.save_session(true);
        let mut wb2 = bench();
        wb2.shell.explorer.root = wb.shell.explorer.root.clone();
        wb2.look_path = Some(look);
        wb2.restore_session();
        wait_until(&mut wb2, "the session back", |wb| wb.session.restoring.is_none() && wb.chat_store.loaded);
        assert_eq!(wb2.chat_title(), "first question about the build");
        assert_eq!(wb2.chats.len(), 1);
        assert!(wb2.chats[0].log.contains("answer two"), "{:?}", wb2.chats[0].log);
        // Delete: the other shows.
        wb2.run_command("chat.delete");
        assert_eq!(wb2.chat_title(), "second");
        assert!(wb2.chats.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_and_paste_in_the_ai_pane() {
        let (dir, mut wb) = project("aicopy");
        wb.setting_set("keymap", "Vim");
        wb.dispatch(Event::Resize(140, 44));
        wb.run_command("view.secondary");
        wb.append_chat("\n## You\n\nhello there\n\n## Model\n\nthe answer text\n");
        // The AI box: Ctrl+V pastes; Ctrl+A then Ctrl+C copies; Ctrl+X cuts.
        wb.shell.focus = Focus::Chat;
        wb.set_clipboard("pasted words".into());
        wb.event(Event::Key(KeyEvent::new(Key::Char('v'), Mods::CTRL)));
        assert_eq!(wb.shell.chat_box.text, "pasted words", "Ctrl+V in the box");
        wb.event(Event::Key(KeyEvent::new(Key::Char('a'), Mods::CTRL)));
        wb.event(Event::Key(KeyEvent::new(Key::Char('c'), Mods::CTRL)));
        assert_eq!(wb.clipboard, "pasted words", "Ctrl+C in the box");
        wb.event(Event::Key(KeyEvent::new(Key::Char('x'), Mods::CTRL)));
        assert!(wb.shell.chat_box.text.is_empty(), "Ctrl+X in the box");
        // Shift+Left selects; typing replaces the selection.
        for c in "abcdef".chars() {
            wb.event(Event::Key(KeyEvent::plain(Key::Char(c))));
        }
        wb.event(Event::Key(KeyEvent::new(Key::Left, Mods::SHIFT)));
        wb.event(Event::Key(KeyEvent::new(Key::Left, Mods::SHIFT)));
        wb.event(Event::Key(KeyEvent::new(Key::Char('c'), Mods::CTRL)));
        assert_eq!(wb.clipboard, "ef");
        wb.event(Event::Key(KeyEvent::plain(Key::Char('Z'))));
        assert_eq!(wb.shell.chat_box.text, "abcdZ");
        // The log: a drag selects its text, Ctrl+C copies it.
        let mut surf = Surface::new(140, 44);
        wb.render(&mut surf);
        let text = surf.to_text();
        let row = text.lines().position(|l| l.contains("the answer text")).expect("drawn") as i32;
        let col = text.lines().nth(row as usize).unwrap().chars().collect::<Vec<_>>().iter().collect::<String>().find("the answer").unwrap();
        let col = text.lines().nth(row as usize).unwrap()[..col].chars().count() as i32;
        let m = |kind, x| Event::Mouse(MouseEvent { kind, pos: Point::new(x, row), mods: Mods::NONE });
        wb.event(m(MouseKind::Down(Button::Left), col));
        wb.event(m(MouseKind::Drag(Button::Left), col + 10));
        wb.event(m(MouseKind::Up(Button::Left), col + 10));
        wb.event(Event::Key(KeyEvent::new(Key::Char('c'), Mods::CTRL)));
        assert_eq!(wb.clipboard, "the answer", "Ctrl+C in the log");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_ai_box_selects_with_the_mouse_and_has_a_menu() {
        let (dir, mut wb) = project("aimouse");
        wb.dispatch(Event::Resize(140, 44));
        wb.run_command("view.secondary");
        wb.shell.focus = Focus::Chat;
        wb.shell.chat_box.insert("hello wide world");
        let mut surf = Surface::new(140, 44);
        wb.render(&mut surf);
        let r = wb.shell.chat_box.text_rect.get();
        let m = |wb: &mut Workbench, kind, x: i32, mods| wb.event(Event::Mouse(MouseEvent { kind, pos: Point::new(r.x + x, r.y), mods }));
        // A click puts the cursor there; a drag selects.
        m(&mut wb, MouseKind::Down(Button::Left), 6, Mods::NONE);
        assert_eq!(wb.shell.chat_box.cursor, 6);
        m(&mut wb, MouseKind::Drag(Button::Left), 10, Mods::NONE);
        m(&mut wb, MouseKind::Up(Button::Left), 10, Mods::NONE);
        assert_eq!(wb.shell.chat_box.selection(), Some((6, 10)));
        // Shift+click stretches it.
        m(&mut wb, MouseKind::Down(Button::Left), 16, Mods::SHIFT);
        m(&mut wb, MouseKind::Up(Button::Left), 16, Mods::SHIFT);
        assert_eq!(wb.shell.chat_box.selection(), Some((6, 16)));
        // A double click takes the word.
        std::thread::sleep(Duration::from_millis(450));
        m(&mut wb, MouseKind::Down(Button::Left), 1, Mods::NONE);
        m(&mut wb, MouseKind::Up(Button::Left), 1, Mods::NONE);
        m(&mut wb, MouseKind::Down(Button::Left), 1, Mods::NONE);
        m(&mut wb, MouseKind::Up(Button::Left), 1, Mods::NONE);
        assert_eq!(wb.shell.chat_box.selection(), Some((0, 5)));
        // The right button: Cut / Copy / Paste / Select All; Copy copies.
        m(&mut wb, MouseKind::Down(Button::Right), 2, Mods::NONE);
        let acts = wb.status_menu.as_ref().map(|(_, _, a)| a.clone()).expect("a menu");
        assert_eq!(acts, ["field:cut", "field:copy", "field:paste", "field:all"]);
        wb.status_menu = None;
        assert!(wb.text_field_choice("field:copy"));
        assert_eq!(wb.clipboard, "hello");
        wb.set_clipboard("HEY".into());
        assert!(wb.text_field_choice("field:paste"));
        assert_eq!(wb.shell.chat_box.text, "HEY wide world");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_person_types_in_the_chat_while_the_agent_types_in_its_file() {
        let (dir, mut wb) = project("agentchat");
        wb.open_path(&dir.join("notes.md"));
        wb.driver.cps = 0.0;
        wb.driver.queue.push_back(crate::agent::Step::WaitText("never shows".into(), Duration::from_secs(300)));
        wb.tick(Instant::now());
        // The person clicks into the chat and types: the agent isn't paused.
        wb.shell.focus = Focus::Chat;
        for c in "hey".chars() {
            wb.event(Event::Key(KeyEvent::plain(Key::Char(c))));
        }
        assert!(!wb.driver.paused);
        assert_eq!(wb.shell.chat_box.text, "hey");
        // An AI's turn: its keys go to its file; the chat keeps the person's.
        let model = ai::Model { name: "m".into(), chat: true, ..Default::default() };
        wb.agent = Some(AgentRun { model, messages: Vec::new(), waiting: Some(999), calls: Default::default(), current: None, approving: None, terminal_ok: false, turns: 0, user: "x".into(), answer: String::new() });
        wb.driver.cancel();
        for c in "ok".chars() {
            wb.driver.queue.push_back(crate::agent::Step::Char(c));
        }
        wb.driver.queue.push_back(crate::agent::Step::WaitText("never shows".into(), Duration::from_secs(300)));
        wb.tick(Instant::now());
        let text = wb.windows.iter().rev().find(|w| w.special.is_none()).unwrap().ed.doc.rope.to_string();
        assert!(text.contains("ok"), "{text:?}");
        assert_eq!(wb.shell.chat_box.text, "hey");
        assert_eq!(wb.shell.focus, Focus::Chat);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_the_ai_does_shows_and_the_person_can_look_away_and_back() {
        let (dir, mut wb) = project("aifollow");
        let long: String = (1..=200).map(|i| format!("line {i}\n")).collect();
        std::fs::write(dir.join("long.txt"), &long).unwrap();
        wb.open_path(&dir.join("long.txt"));
        let draw = |wb: &mut Workbench| {
            let mut surf = Surface::new(wb.size.0, wb.size.1);
            wb.render(&mut surf);
            surf
        };
        draw(&mut wb);
        // An AI's turn, the person's keys in the chat.
        let model = ai::Model { name: "m".into(), chat: true, ..Default::default() };
        wb.agent = Some(AgentRun { model, messages: Vec::new(), waiting: Some(999), calls: Default::default(), current: None, approving: None, terminal_ok: false, turns: 0, user: "x".into(), answer: String::new() });
        wb.shell.focus = Focus::Chat;
        wb.agent_focus = Focus::Editors;
        wb.driver.cps = 0.0;
        wb.driver.queue.push_back(crate::agent::Step::Key(KeyEvent::new(Key::End, Mods::CTRL)));
        for c in "THE END".chars() {
            wb.driver.queue.push_back(crate::agent::Step::Char(c));
        }
        wb.driver.queue.push_back(crate::agent::Step::WaitText("never shows".into(), Duration::from_secs(300)));
        wb.tick(Instant::now());
        let surf = draw(&mut wb);
        let ed = &wb.windows.iter().rev().find(|w| w.special.is_none()).unwrap().ed;
        assert!(ed.scroll_y > 100, "the view followed the AI's typing to the end: {}", ed.scroll_y);
        assert!(ed.agent_marks.contains_key(&200), "its line marked");
        assert!(surf.to_text().contains("THE END"));
        // The person scrolls away: allowed, and Back to AI shows.
        let at = wb.windows.iter().rev().find(|w| w.special.is_none()).unwrap().win.inner();
        let before = wb.windows.iter().rev().find(|w| w.special.is_none()).unwrap().ed.scroll_y;
        for _ in 0..10 {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollUp, pos: Point::new(at.x + 5, at.y + 3), mods: Mods::NONE }));
        }
        draw(&mut wb);
        let after = wb.windows.iter().rev().find(|w| w.special.is_none()).unwrap().ed.scroll_y;
        assert!(after < before, "scrolled: {before} -> {after}");
        // The AI types on: the view stays where the person put it.
        for c in "MORE".chars() {
            wb.driver.queue.push_front(crate::agent::Step::Char(c));
        }
        wb.tick(Instant::now());
        draw(&mut wb);
        assert_eq!(wb.windows.iter().rev().find(|w| w.special.is_none()).unwrap().ed.scroll_y, after, "not pulled back");
        let back = wb.ai_back_rect().expect("Back to AI shows");
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(turbine_ui::event::Button::Left), pos: Point::new(back.x + 2, back.y + 1), mods: Mods::NONE }));
        draw(&mut wb);
        assert!(!wb.ai_view_left && wb.ai_back_rect().is_none());
        assert!(wb.windows.iter().rev().find(|w| w.special.is_none()).unwrap().ed.scroll_y > 100, "back at the AI's place");
        // Reading sweeps through the file, marking what it reads.
        wb.ai_read_start();
        wb.ai_read_tick(Instant::now() + AI_READ_FOR / 2);
        let ed = &wb.windows.iter().rev().find(|w| w.special.is_none()).unwrap().ed;
        assert!(ed.agent_marks.contains_key(&ed.scroll_y));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_ai_typing_speed_is_picked_from_the_ai_menu_and_settings() {
        let (dir, mut wb) = project("speed");
        wb.run_command("ai.speed");
        let acts = wb.status_menu.as_ref().unwrap().2.clone();
        assert!(acts.contains(&"speed:0".to_string()) && acts.contains(&"speed:60".to_string()));
        assert!(wb.chat_picker_choice("speed:60"));
        assert_eq!(wb.driver.cps, 60.0);
        assert_eq!(wb.setting_value("agent_speed"), "Slow");
        wb.setting_set("agent_speed", "Very Fast");
        assert_eq!(wb.driver.cps, 800.0);
        wb.setting_set("agent_speed", "75");
        assert_eq!((wb.driver.cps, wb.setting_value("agent_speed")), (75.0, "75 a second".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_trackpad_scroll_follows_the_fingers_and_glides_once_they_lift() {
        let (dir, mut wb) = project("touch");
        let text: String = (0..5000).map(|i| format!("line {i}\n")).collect();
        std::fs::write(dir.join("t.txt"), text).unwrap();
        wb.open_path(&dir.join("t.txt"));
        let mut surf = Surface::new(120, 40);
        wb.render(&mut surf);
        let at = wb.windows.last().unwrap().win.inner();
        let p = Point::new(at.x + 10, at.y + 5);
        let y = |wb: &Workbench| wb.windows.last().unwrap().ed.scroll_y;
        // Fingers down: a line a step, quick steps or not.
        wb.event(Event::ScrollTouch(true));
        for _ in 0..12 {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollDown, pos: p, mods: Mods::NONE }));
        }
        assert_eq!(y(&wb), 12, "a line a step");
        // Still down: no glide, however long.
        let t0 = Instant::now();
        for k in 1..=40 {
            wb.tick(t0 + Duration::from_millis(16 * k));
        }
        assert_eq!(y(&wb), 12, "held: it stays with the fingers");
        // Lifted (moving quickly just then): it glides on, then stops.
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollDown, pos: p, mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollDown, pos: p, mods: Mods::NONE }));
        wb.event(Event::ScrollTouch(false));
        let t0 = Instant::now();
        for k in 1..=300 {
            wb.tick(t0 + Duration::from_millis(16 * k));
        }
        assert!(y(&wb) > 20, "it glided on: {}", y(&wb));
        assert!(!wb.windows.last().unwrap().ed.gliding());
        // Fingers down again stop a glide.
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollDown, pos: p, mods: Mods::NONE }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_ai_box_edits_by_words_lines_and_undoes() {
        let (dir, mut wb) = project("boxkeys");
        wb.run_command("view.secondary");
        wb.shell.focus = Focus::Chat;
        let key = |wb: &mut Workbench, k: &str| wb.event(Event::Key(KeyEvent::parse(k).unwrap()));
        let typed = |wb: &mut Workbench, t: &str| {
            for c in t.chars() {
                wb.event(Event::Key(KeyEvent::plain(Key::Char(c))));
            }
        };
        typed(&mut wb, "make a dos game");
        key(&mut wb, "Alt+Backspace");
        assert_eq!(wb.shell.chat_box.text, "make a dos ");
        key(&mut wb, "Ctrl+Backspace");
        assert_eq!(wb.shell.chat_box.text, "make a ");
        // Words left and right; the word after deleted.
        key(&mut wb, "Ctrl+Left");
        key(&mut wb, "Alt+Left");
        assert_eq!(wb.shell.chat_box.cursor, 0);
        key(&mut wb, "Ctrl+Delete");
        assert_eq!(wb.shell.chat_box.text, " a ");
        // Undo, one step at a time; redo.
        key(&mut wb, "Ctrl+Z");
        assert_eq!(wb.shell.chat_box.text, "make a ");
        key(&mut wb, "Ctrl+Z");
        key(&mut wb, "Ctrl+Z");
        assert_eq!(wb.shell.chat_box.text, "make a dos game");
        key(&mut wb, "Ctrl+Y");
        assert_eq!(wb.shell.chat_box.text, "make a dos ");
        // Ctrl+U: back to the line's start; Shift+Ctrl+Left selects a word.
        key(&mut wb, "End");
        key(&mut wb, "Ctrl+U");
        assert_eq!(wb.shell.chat_box.text, "");
        typed(&mut wb, "one two");
        key(&mut wb, "Ctrl+Shift+Left");
        assert_eq!(wb.shell.chat_box.selection().map(|(a, b)| wb.shell.chat_box.text[a..b].to_string()).as_deref(), Some("two"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_ai_box_selects_words_lines_paragraphs_and_drags_by_them() {
        let (dir, mut wb) = project("boxclicks");
        wb.dispatch(Event::Resize(160, 40));
        wb.run_command("view.secondary");
        wb.shell.chat_box.text = "make a game\nwith sprites\n\nand sound".into();
        let mut surf = Surface::new(160, 40);
        wb.render(&mut surf);
        let r = wb.shell.chat_box.text_rect.get();
        let at = |col: i32, row: i32| Point::new(r.x + col, r.y + row);
        let click = |wb: &mut Workbench, p: Point| {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: p, mods: Mods::NONE }));
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: p, mods: Mods::NONE }));
        };
        let sel = |wb: &Workbench| wb.shell.chat_box.selection().map(|(a, b)| wb.shell.chat_box.text[a..b].to_string()).unwrap_or_default();
        // Double-click: the word; dragged on, by whole words.
        click(&mut wb, at(7, 0));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: at(7, 0), mods: Mods::NONE }));
        assert_eq!(sel(&wb), "game");
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Drag(Button::Left), pos: at(1, 1), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: at(1, 1), mods: Mods::NONE }));
        assert_eq!(sel(&wb), "game\nwith");
        // Triple: its line; four: its paragraph.
        wb.chat.last_press = None;
        click(&mut wb, at(2, 1));
        click(&mut wb, at(2, 1));
        click(&mut wb, at(2, 1));
        assert_eq!(sel(&wb), "with sprites");
        click(&mut wb, at(2, 1));
        assert_eq!(sel(&wb), "make a game\nwith sprites");
        // Shown in reversed colours.
        wb.render(&mut surf);
        let cell = surf.get(r.x + 2, r.y + 1).unwrap().style;
        let plain = surf.get(r.x + 2, r.y + 3).unwrap().style;
        assert_eq!((cell.fg, cell.bg), (plain.bg, plain.fg), "selected: reversed");
        // A right-click anywhere in the box: its menu.
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Right), pos: Point::new(r.right(), r.y), mods: Mods::NONE }));
        assert!(wb.status_menu.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_changed_on_disk_is_reloaded_unless_edited() {
        let (dir, mut wb) = project("diskwatch");
        let f = dir.join("notes.md");
        wb.open_path(&f);
        let look = |wb: &mut Workbench| {
            wb.disk.at = None;
            wb.tick(Instant::now());
            wait_until(wb, "the disk's answer", |wb| !wb.disk_pending());
        };
        look(&mut wb);
        // Changed by something else: the editor shows it.
        std::fs::write(&f, "# Notes\n\nwritten by the AI\n").unwrap();
        let later = std::time::SystemTime::now() + Duration::from_secs(5);
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(later).unwrap();
        look(&mut wb);
        let text = |wb: &Workbench| wb.windows.iter().find(|w| w.ed.doc.path.as_deref() == Some(f.as_path())).unwrap().ed.doc.rope.to_string();
        assert_eq!(text(&wb), "# Notes\n\nwritten by the AI\n");
        assert!(!wb.windows.iter().find(|w| w.ed.doc.path.as_deref() == Some(f.as_path())).unwrap().ed.doc.dirty);
        // With unsaved edits: they're kept.
        let w = wb.windows.iter_mut().find(|w| w.ed.doc.path.as_deref() == Some(f.as_path())).unwrap();
        let end = w.ed.doc.rope.len_chars();
        w.ed.doc.insert(end, "mine\n", end);
        std::fs::write(&f, "other\n").unwrap();
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(later + Duration::from_secs(5)).unwrap();
        wb.message = None;
        look(&mut wb);
        assert!(text(&wb).ends_with("mine\n"), "{}", text(&wb));
        // Deleted: its window closes (no unsaved edits), its problems with it.
        let g = dir.join("gone.c");
        std::fs::write(&g, "int x;\n").unwrap();
        wb.open_path(&g);
        look(&mut wb);
        std::fs::remove_file(&g).unwrap();
        look(&mut wb);
        assert!(!wb.windows.iter().any(|w| w.ed.doc.path.as_deref() == Some(g.as_path())), "closed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_changes_on_disk_are_picked_up_automatically() {
        let (dir, mut wb) = project("cfgwatch");
        let cfg_dir = dir.join("cfg");
        std::fs::create_dir_all(&cfg_dir).unwrap();
        let look_path = cfg_dir.join("look.json");
        std::fs::write(&look_path, json!({"settings": {"word_wrap": false}}).to_string()).unwrap();
        wb.set_look_path(look_path.clone());
        let f = dir.join("notes.md");
        wb.open_path(&f);
        assert!(!wb.shell.word_wrap);
        assert!(!wb.windows.iter().find(|w| w.ed.doc.path.as_deref() == Some(f.as_path())).unwrap().ed.wrap);

        let poll = |wb: &mut Workbench| {
            wb.disk.at = None;
            let next = wb.tick(Instant::now());
            assert!(next.is_some(), "idle workbench still schedules config polling");
            wait_until(wb, "the disk's answer", |wb| !wb.disk_pending());
        };

        // External edit to look.json enables word_wrap on both shell and open editors.
        let later = std::time::SystemTime::now() + Duration::from_secs(5);
        std::fs::write(&look_path, json!({"settings": {"word_wrap": true}}).to_string()).unwrap();
        std::fs::File::options().write(true).open(&look_path).unwrap().set_modified(later).unwrap();
        poll(&mut wb);
        assert!(wb.shell.word_wrap);
        assert!(wb.windows.iter().find(|w| w.ed.doc.path.as_deref() == Some(f.as_path())).unwrap().ed.wrap);

        // Broken JSON mid-edit is ignored without clobbering current settings.
        std::fs::write(&look_path, "{ not valid json").unwrap();
        std::fs::File::options().write(true).open(&look_path).unwrap().set_modified(later + Duration::from_secs(5)).unwrap();
        poll(&mut wb);
        assert!(wb.shell.word_wrap);

        // External edit to keybindings.json is picked up automatically.
        let keys_path = cfg_dir.join("keybindings.json");
        std::fs::write(&keys_path, r#"[{"key": "Ctrl+Shift+W", "command": "view.wrap"}]"#).unwrap();
        poll(&mut wb);
        assert!(wb.user_keys.iter().any(|(k, c)| k == "Ctrl+Shift+W" && c == "view.wrap"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_agent_types_code_as_a_person_and_the_text_comes_out_the_same() {
        let (dir, mut wb) = project("humantype");
        std::fs::write(dir.join("t.c"), "").unwrap();
        wb.open_path(&dir.join("t.c"));
        wait_until(&mut wb, "c", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("c"));
        wb.driver.cps = 0.0;
        let code = "#include <stdio.h>\n\nint main(void) {\n    int a[3] = {1, 2, 3};\n    if (a[0] > 0) {\n        printf(\"%d it's (fine) {}\\n\", a[1]);\n    }\n    return 0;\n}\n";
        run(&mut wb, json!({"cmd": "type", "text": code}));
        assert_eq!(wb.windows.last().unwrap().ed.doc.rope.to_string(), code);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn debugging_from_a_makefile_debugs_the_program() {
        let (dir, mut wb) = project("debugmake");
        std::fs::write(dir.join("game.cpp"), "#include <dpmi.h>\nint main() { return 0; }\n").unwrap();
        std::fs::write(dir.join("Makefile"), "all:\n\tmake game\n").unwrap();
        // The program's source behind the Makefile: it's the one.
        wb.open_path(&dir.join("game.cpp"));
        wb.open_path(&dir.join("Makefile"));
        wait_until(&mut wb, "langs", |wb| wb.windows.iter().filter(|w| w.lang.is_some()).count() >= 2);
        assert_eq!(wb.program_source().map(|(f, l)| (f.file_name().unwrap().to_string_lossy().into_owned(), l)), Some(("game.cpp".into(), "cpp".into())));
        // Only the Makefile open: the project's main source.
        let i = wb.windows.iter().position(|w| w.ed.doc.path.as_deref() == Some(dir.join("game.cpp").as_path())).unwrap();
        wb.windows.remove(i);
        assert_eq!(wb.program_source().map(|(f, _)| f), Some(dir.join("game.cpp")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_makefile_gets_tabs_typed_and_kept() {
        let (dir, mut wb) = project("maketabs");
        std::fs::write(dir.join("Makefile"), "").unwrap();
        wb.open_path(&dir.join("Makefile"));
        wait_until(&mut wb, "make", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("make"));
        assert_eq!(wb.windows.last().unwrap().ed.indent_unit(), "\t", "a Makefile indents with tabs");
        // The agent types a recipe: its tab is a tab, and stays one.
        wb.driver.cps = 0.0;
        run(&mut wb, json!({"cmd": "type", "text": "all:\n\tgcc -o x x.c\n"}));
        let text = wb.windows.last().unwrap().ed.doc.rope.to_string();
        assert_eq!(text, "all:\n\tgcc -o x x.c\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_wheel_glides_on_more_in_a_long_file() {
        let coast = |lines: usize| -> usize {
            let (dir, mut wb) = project(&format!("glide{lines}"));
            let text: String = (0..lines).map(|i| format!("line {i}\n")).collect();
            std::fs::write(dir.join("t.txt"), text).unwrap();
            wb.open_path(&dir.join("t.txt"));
            let mut surf = Surface::new(120, 40);
            wb.render(&mut surf);
            let at = wb.windows.last().unwrap().win.inner();
            let p = Point::new(at.x + 10, at.y + 5);
            for _ in 0..5 {
                wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollDown, pos: p, mods: Mods::NONE }));
            }
            let turned = wb.windows.last().unwrap().ed.scroll_y;
            let t0 = Instant::now();
            for k in 1..=300 {
                wb.tick(t0 + Duration::from_millis(16 * k));
            }
            let after = wb.windows.last().unwrap().ed.scroll_y;
            assert!(!wb.windows.last().unwrap().ed.gliding(), "it stops");
            let _ = std::fs::remove_dir_all(&dir);
            after - turned
        };
        let short = coast(300);
        let long = coast(20_000);
        assert!(short > 0 && long > short * 5, "glides on: {short} lines in a short file, {long} in a long one");
    }

    #[test]
    fn the_lock_keeps_the_ide_from_the_person_until_they_click_it() {
        let (dir, mut wb) = project("agentkeys");
        wb.open_path(&dir.join("notes.md"));
        // An agent's steps queued (a long wait): the IDE is locked - keys
        // and clicks outside the chat do nothing; the lock shows.
        wb.driver.cps = 0.0;
        wb.driver.queue.push_back(crate::agent::Step::WaitText("never shows".into(), Duration::from_secs(300)));
        wb.tick(Instant::now());
        let lock = wb.lock_rect().expect("the lock shows");
        wb.event(Event::Key(KeyEvent::plain(Key::Char('x'))));
        assert!(!wb.driver.paused && wb.lock_flash.is_some());
        let text = wb.windows.last().unwrap().ed.doc.rope.to_string();
        assert!(!text.contains('x'), "{text:?}");
        // Its click pauses the agent: the keys are the person's.
        let click = |wb: &mut Workbench, p: Point| {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(turbine_ui::event::Button::Left), pos: p, mods: Mods::NONE }));
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(turbine_ui::event::Button::Left), pos: p, mods: Mods::NONE }));
        };
        click(&mut wb, Point::new(lock.x + 2, lock.y + 1));
        assert!(wb.driver.paused);
        for c in "hi".chars() {
            wb.event(Event::Key(KeyEvent::plain(Key::Char(c))));
        }
        let text = wb.windows.last().unwrap().ed.doc.rope.to_string();
        assert!(text.contains("hi"), "{text:?}");
        // Paused, it stays paused however long; a click again: it goes on.
        wb.tick(Instant::now() + Duration::from_secs(30));
        assert!(wb.driver.paused);
        let lock = wb.lock_rect().unwrap();
        click(&mut wb, Point::new(lock.x + 2, lock.y + 1));
        assert!(!wb.driver.paused && wb.driver.busy());
        // Esc stops it; then the keys are the person's, and no lock.
        wb.event(Event::Key(KeyEvent::plain(Key::Esc)));
        assert!(!wb.driver.busy() && wb.lock_rect().is_none());
        wb.event(Event::Key(KeyEvent::plain(Key::Char('z'))));
        assert!(wb.windows.last().unwrap().ed.doc.rope.to_string().contains('z'));
        // The Stop button beside the lock stops it too.
        wb.driver.queue.push_back(crate::agent::Step::WaitText("never shows".into(), Duration::from_secs(300)));
        wb.tick(Instant::now());
        let stop = wb.ai_stop_rect().expect("Stop shows beside the lock");
        assert!(stop.right() < wb.lock_rect().unwrap().x + 1);
        click(&mut wb, Point::new(stop.x + 2, stop.y + 1));
        assert!(!wb.driver.busy() && wb.ai_stop_rect().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn selecting_in_the_chat_log_stays_where_the_mouse_is() {
        let (dir, mut wb) = project("chatsel");
        wb.dispatch(Event::Resize(140, 44));
        wb.run_command("view.secondary");
        let long = "word ".repeat(40);
        // (A long log, scrolled to its end, wrapped lines above.)
        wb.append_chat("");
        let mut surf = Surface::new(140, 44);
        wb.render(&mut surf);
        for i in 0..30 {
            wb.append_chat(&format!("\n## You\n\nquestion {i}\n\n## Model\n\n{long}\n"));
        }
        wb.append_chat(&format!("\n## You\n\nfirst line\n\n## Model\n\n{long}\nalpha beta gamma\ndelta epsilon\n\nlast words here\n"));
        let mut surf = Surface::new(140, 44);
        wb.render(&mut surf);
        let text = surf.to_text();
        let find = |s: &str| {
            let (y, l) = text.lines().enumerate().find(|(_, l)| l.contains(s)).unwrap_or_else(|| panic!("{s} not shown:\n{text}"));
            let i = l.find(s).unwrap();
            Point::new(l[..i].chars().count() as i32, y as i32)
        };
        let (a, b) = (find("alpha"), find("epsilon"));
        let m = |wb: &mut Workbench, kind, p: Point| wb.event(Event::Mouse(MouseEvent { kind, pos: p, mods: Mods::NONE }));
        m(&mut wb, MouseKind::Down(Button::Left), a);
        m(&mut wb, MouseKind::Drag(Button::Left), Point::new(a.x + 3, a.y));
        m(&mut wb, MouseKind::Drag(Button::Left), Point::new(b.x + 7, b.y));
        m(&mut wb, MouseKind::Up(Button::Left), Point::new(b.x + 7, b.y));
        for _ in 0..5 {
            wb.tick(Instant::now());
        }
        let w = wb.windows.iter().find(|w| w.special == Some("chat")).unwrap();
        assert_eq!(w.ed.selected_text().as_deref(), Some("alpha beta gamma\ndelta epsilon"), "the selection");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_turn_a_restart_cut_short_goes_on() {
        let (dir, mut wb) = project("resume");
        let look = dir.join("look.json");
        wb.look_path = Some(look.clone());
        wb.restore_session();
        wait_until(&mut wb, "the chats read", |wb| wb.chat_store.loaded);
        // The AI is in the middle of a turn when Turbine stops.
        wb.chat_named("make a game");
        wb.append_chat("\n## You\n\nmake a game\n\n## Model\n\n▶ look\n");
        let model = ai::Model { name: "m".into(), chat: true, ..Default::default() };
        wb.agent = Some(AgentRun { model, messages: Vec::new(), waiting: Some(999), calls: Default::default(), current: None, approving: None, terminal_ok: false, turns: 0, user: "make a game".into(), answer: String::new() });
        wb.save_session(true);
        wb.agent = None;
        // Next time: it goes on (once the models are known).
        let mut wb2 = bench();
        wb2.shell.explorer.root = wb.shell.explorer.root.clone();
        wb2.look_path = Some(look);
        wb2.restore_session();
        wait_until(&mut wb2, "the chats back", |wb| wb.chat_store.loaded);
        assert_eq!(wb2.pending_resume.as_deref(), Some("make a game"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn up_down_and_pages_through_the_conversation() {
        let (dir, mut wb) = project("chathist");
        wb.dispatch(Event::Resize(140, 44));
        wb.run_command("view.secondary");
        wb.shell.focus = Focus::Chat;
        for q in ["first question", "second question"] {
            wb.chat_history.push(ChatMessage { role: "user".into(), content: q.into() });
            wb.chat_history.push(ChatMessage { role: "assistant".into(), content: "answer".into() });
        }
        for i in 0..80 {
            wb.append_chat(&format!("line {i} of the log\n"));
        }
        let mut surf = Surface::new(140, 44);
        wb.render(&mut surf);
        wb.shell.chat_box.insert("draft");
        let key = |wb: &mut Workbench, k: Key, m: Mods| wb.event(Event::Key(KeyEvent::new(k, m)));
        // Up: the newest sent, then the one before; Down back to the draft.
        key(&mut wb, Key::Up, Mods::NONE);
        assert_eq!(wb.shell.chat_box.text, "second question");
        key(&mut wb, Key::Up, Mods::NONE);
        assert_eq!(wb.shell.chat_box.text, "first question");
        key(&mut wb, Key::Down, Mods::NONE);
        assert_eq!(wb.shell.chat_box.text, "second question");
        key(&mut wb, Key::Down, Mods::NONE);
        assert_eq!(wb.shell.chat_box.text, "draft");
        // PgUp / PgDn scroll the log; Ctrl+Home / Ctrl+End its ends.
        let scroll = |wb: &Workbench| wb.windows.iter().find(|w| w.special == Some("chat")).unwrap().ed.scroll_y;
        key(&mut wb, Key::End, Mods::CTRL);
        let at_end = scroll(&wb);
        assert!(at_end > 0);
        key(&mut wb, Key::PageUp, Mods::NONE);
        assert!(scroll(&wb) < at_end, "PgUp");
        key(&mut wb, Key::PageDown, Mods::NONE);
        assert_eq!(scroll(&wb), at_end, "PgDn back");
        key(&mut wb, Key::Home, Mods::CTRL);
        assert_eq!(scroll(&wb), 0);
        key(&mut wb, Key::End, Mods::CTRL);
        assert_eq!(scroll(&wb), at_end);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vim_equals_and_reindent_lines_indent_by_the_language() {
        let (dir, mut wb) = project("reindent");
        let messy = "int main(void) {\nint x = 1;\n        if (x) {\nx++;\n  }\nreturn 0;\n}\n";
        let tidy = "int main(void) {\n    int x = 1;\n    if (x) {\n        x++;\n    }\n    return 0;\n}\n";
        std::fs::write(dir.join("game.c"), messy).unwrap();
        wb.setting_set("keymap", "Vim");
        wb.open_path(&dir.join("game.c"));
        wait_until(&mut wb, "the language", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("c"));
        let text = |wb: &Workbench| wb.windows.last().unwrap().ed.doc.rope.to_string();
        // Select all (ggVG) then =.
        keys(&mut wb, &["g", "g", "V", "G", "="]);
        assert_eq!(text(&wb), tidy, "ggVG=");
        // u puts it back; gg=G does it again; == one line.
        keys(&mut wb, &["u"]);
        assert_eq!(text(&wb), messy);
        keys(&mut wb, &["g", "g", "=", "G"]);
        assert_eq!(text(&wb), tidy, "gg=G");
        keys(&mut wb, &["u", "j", "=", "="]);
        // (Only the cursor's line: the if, under int x.)
        assert_eq!(text(&wb), "int main(void) {\nint x = 1;\n    if (x) {\nx++;\n  }\nreturn 0;\n}\n", "==");
        // Reindent Lines, any keymap.
        keys(&mut wb, &["u"]);
        wb.setting_set("keymap", "DOS");
        wb.run_command("edit.reindent");
        assert_eq!(text(&wb), tidy, "Reindent Lines");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn enter_and_agent_typing_indent_lines() {
        let (dir, mut wb) = project("autoindent");
        std::fs::write(dir.join("m.c"), "").unwrap();
        wb.open_path(&dir.join("m.c"));
        wait_until(&mut wb, "the language", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("c"));
        let text = |wb: &Workbench| wb.windows.last().unwrap().ed.doc.rope.to_string();
        // A person: a } typed too far in steps back when Enter ends the line.
        for c in "int f() {".chars() {
            wb.event(Event::Key(KeyEvent::plain(Key::Char(c))));
        }
        wb.event(Event::Key(KeyEvent::plain(Key::Enter)));
        for c in "return 1;".chars() {
            wb.event(Event::Key(KeyEvent::plain(Key::Char(c))));
        }
        wb.event(Event::Key(KeyEvent::plain(Key::Enter)));
        // (Auto-close may have put the } already: type it only if missing.)
        if !text(&wb).contains('}') {
            for c in "        }".chars() {
                wb.event(Event::Key(KeyEvent::plain(Key::Char(c))));
            }
            wb.event(Event::Key(KeyEvent::plain(Key::Enter)));
        }
        // (The } at the block's level; the cursor on the new line inside.)
        let t = text(&wb);
        assert!(t.starts_with("int f() {\n    return 1;\n"), "{t:?}");
        assert!(t.lines().any(|l| l == "}"), "{t:?}");
        // An agent typing code with no indentation: indented once typed.
        std::fs::write(dir.join("g.c"), "").unwrap();
        wb.open_path(&dir.join("g.c"));
        wait_until(&mut wb, "the language", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("c"));
        wb.auto_close_off_for_test();
        run(&mut wb, json!({"cmd": "type", "text": "int g() {\nif (1) {\nreturn 2;\n}\n}\n"}));
        assert_eq!(text(&wb), "int g() {\n    if (1) {\n        return 2;\n    }\n}\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vim_keys_for_the_editor_around_the_text() {
        let (dir, mut wb) = project("vimhost");
        let body: String = (0..120).map(|i| format!("int v{i} = {i};\n")).collect();
        std::fs::write(dir.join("v.c"), &body).unwrap();
        wb.setting_set("keymap", "Vim");
        wb.open_path(&dir.join("v.c"));
        wait_until(&mut wb, "the language", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("c"));
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let line = |wb: &Workbench| wb.windows.last().unwrap().ed.cursor_line_col().0;
        let scroll = |wb: &Workbench| wb.windows.last().unwrap().ed.scroll_y;
        // Ctrl-D half a page down, Ctrl-U back.
        keys(&mut wb, &["Ctrl+D"]);
        assert!(line(&wb) > 5, "Ctrl-D: line {}", line(&wb));
        keys(&mut wb, &["Ctrl+U"]);
        assert_eq!(line(&wb), 0);
        // 50G then zt: that line at the top; zz in the middle; H to the top line.
        keys(&mut wb, &["5", "0", "G", "z", "t"]);
        assert_eq!((line(&wb), scroll(&wb)), (49, 49), "zt");
        keys(&mut wb, &["z", "z"]);
        assert!(scroll(&wb) < 49 && scroll(&wb) > 30, "zz: {}", scroll(&wb));
        keys(&mut wb, &["H"]);
        assert_eq!(line(&wb), scroll(&wb), "H");
        // gcc comments the line; vim's own keys still work (gg, dd, guiw).
        keys(&mut wb, &["g", "g", "g", "c", "c"]);
        assert!(wb.windows.last().unwrap().ed.doc.line(0).starts_with("// int v0"), "gcc: {:?}", wb.windows.last().unwrap().ed.doc.line(0));
        keys(&mut wb, &["j", "d", "d"]);
        assert!(wb.windows.last().unwrap().ed.doc.line(1).starts_with("int v2"), "dd");
        keys(&mut wb, &["g", "U", "i", "w"]);
        assert!(wb.windows.last().unwrap().ed.doc.line(1).starts_with("INT v2"), "gUiw: {:?}", wb.windows.last().unwrap().ed.doc.line(1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vim_colon_commands_for_editors_terminal_and_build() {
        let (dir, mut wb) = project("vimex");
        wb.setting_set("keymap", "Vim");
        wb.open_path(&dir.join("src/main.rs"));
        wb.open_path(&dir.join("notes.md"));
        let ex = |wb: &mut Workbench, cmd: &str| {
            let mut k = vec![":".to_string()];
            k.extend(cmd.chars().map(|c| c.to_string()));
            k.push("Enter".into());
            let refs: Vec<&str> = k.iter().map(String::as_str).collect();
            keys(wb, &refs);
        };
        let front = |wb: &Workbench| wb.windows.last().unwrap().ed.doc.path.as_ref().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).unwrap_or_default();
        let editors = |wb: &Workbench| wb.windows.iter().filter(|w| w.term.is_none() && w.special.is_none() && w.dock.is_none()).count();
        // :enew keeps the file shown open; :b1 goes back to the first; :ls lists.
        let n = editors(&wb);
        ex(&mut wb, "enew");
        assert_eq!(editors(&wb), n + 1, ":enew opens beside");
        ex(&mut wb, "b1");
        assert!(front(&wb).ends_with(".rs") || front(&wb).ends_with(".md"), ":b1 → {}", front(&wb));
        ex(&mut wb, "ls");
        assert!(wb.message.as_ref().is_some_and(|(m, _)| m.contains("main.rs") && m.contains("notes.md")), "{:?}", wb.message);
        // :bd closes the one shown; :blast the last.
        let before = editors(&wb);
        ex(&mut wb, "bd");
        assert_eq!(editors(&wb), before - 1, ":bd");
        // :term opens a terminal; :copen shows Problems.
        ex(&mut wb, "term");
        assert!(wb.windows.iter().any(|w| w.term.is_some()), ":term");
        ex(&mut wb, "copen");
        assert!(wb.shell.dock.bottom.visible);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vim_shell_commands_read_write_and_filter() {
        let (dir, mut wb) = project("vimshell");
        std::fs::write(dir.join("f.txt"), "pear\napple\nfig\n").unwrap();
        wb.setting_set("keymap", "Vim");
        wb.open_path(&dir.join("f.txt"));
        let ex = |wb: &mut Workbench, cmd: &str| {
            let mut k = vec![":".to_string()];
            k.extend(cmd.chars().map(|c| c.to_string()));
            k.push("Enter".into());
            let refs: Vec<&str> = k.iter().map(String::as_str).collect();
            keys(wb, &refs);
            wait_until(wb, "the command", |wb| wb.vim_shell_jobs.is_empty());
        };
        let text = |wb: &Workbench| wb.windows.last().unwrap().ed.doc.rope.to_string();
        // :%!sort: the lines through sort.
        ex(&mut wb, "%!sort");
        assert_eq!(text(&wb), "apple\nfig\npear\n");
        // :r !cmd: its output under the cursor's line.
        ex(&mut wb, "r !echo kiwi");
        assert_eq!(text(&wb), "apple\nkiwi\nfig\npear\n");
        // :w !cmd: the text to it, its output said.
        ex(&mut wb, "w !wc -l");
        assert!(wb.message.as_ref().is_some_and(|(m, _)| m.trim() == "4"), "{:?}", wb.message);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vim_gc_and_gq_operators() {
        let (dir, mut wb) = project("vimgcgq");
        std::fs::write(dir.join("c.c"), "int a;\nint b;\nint c;\n\n// one two three four five six seven eight nine ten eleven twelve\n").unwrap();
        wb.setting_set("keymap", "Vim");
        wb.open_path(&dir.join("c.c"));
        wait_until(&mut wb, "the language", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("c"));
        let line = |wb: &Workbench, n: usize| wb.windows.last().unwrap().ed.doc.line(n).to_string();
        // gcj: two lines commented; gcip: the paragraph back.
        keys(&mut wb, &["g", "c", "j"]);
        assert_eq!((line(&wb, 0), line(&wb, 1), line(&wb, 2)), ("// int a;".into(), "// int b;".into(), "int c;".into()));
        keys(&mut wb, &["g", "c", "c"]);
        assert_eq!(line(&wb, 0), "int a;", "gcc uncomments");
        // :set tw=30 then gqq: the long comment reflowed, its leader kept.
        let ex = |wb: &mut Workbench, cmd: &str| {
            let mut k = vec![":".to_string()];
            k.extend(cmd.chars().map(|c| c.to_string()));
            k.push("Enter".into());
            let refs: Vec<&str> = k.iter().map(String::as_str).collect();
            keys(wb, &refs);
        };
        ex(&mut wb, "set tw=30");
        keys(&mut wb, &["G", "k", "g", "q", "q"]);
        let t = wb.windows.last().unwrap().ed.doc.rope.to_string();
        let tail: Vec<&str> = t.lines().skip(4).collect();
        assert!(tail.len() >= 3 && tail.iter().all(|l| l.starts_with("// ") && l.chars().count() <= 30), "{tail:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_home_folder_is_never_the_project_to_reopen() {
        let base = std::env::temp_dir().join(format!("turbine-lastproj-{}", std::process::id()));
        let proj = base.join("game");
        std::fs::create_dir_all(base.join("sessions/game-1")).unwrap();
        std::fs::create_dir_all(&proj).unwrap();
        let home = std::env::var("HOME").unwrap();
        // look.json says the home folder (as an older build kept it); the
        // session last used is the game's.
        std::fs::write(base.join("look.json"), json!({"project": home}).to_string()).unwrap();
        std::fs::write(base.join("sessions/game-1/session.json"), json!({"project": proj.display().to_string()}).to_string()).unwrap();
        let mut wb = bench();
        wb.set_look_path(base.join("look.json"));
        assert_eq!(wb.shell.explorer.root, proj, "the last real project");
        // Going up to the home folder doesn't make it the one kept.
        wb.shell.explorer.set_root(PathBuf::from(&home));
        assert_eq!(wb.look_json()["project"], json!(proj.display().to_string()));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_chat_follows_the_ai_until_the_person_scrolls_up() {
        let (dir, mut wb) = project("chatfollow");
        wb.dispatch(Event::Resize(250, 84));
        wb.run_command("view.secondary");
        let mut surf = Surface::new(250, 84);
        // (Filled before it's ever drawn: a restored chat.)
        for i in 0..120 {
            wb.append_chat(&format!("old line {i} with some words to wrap around the narrow chat pane here\n"));
        }
        wb.render(&mut surf);
        wb.chat_show_thinking = false;
        let chat = |wb: &Workbench| -> (usize, usize) {
            let ed = &wb.windows.iter().find(|w| w.special == Some("chat")).unwrap().ed;
            (ed.scroll_y, ed.last_top(ed.area().h as usize))
        };
        let answer = |wb: &mut Workbench, k: usize| {
            let mut surf = Surface::new(250, 84);
            wb.chat_wait_start();
            wb.render(&mut surf);
            wb.show_chat_thinking("hmm\n");
            wb.clear_chat_wait();
            for w in format!("Here is part {k} of the answer, which goes on for a while. ").split_inclusive(' ') {
                wb.append_chat(w);
            }
            wb.append_chat("\n\n");
            wb.append_chat(&cli_run::shown_call("type", &json!({"text": "a\nb\nc\n"})));
            wb.append_chat("   → ok\n");
            wb.render(&mut surf);
        };
        for k in 0..5 {
            answer(&mut wb, k);
            let (y, last) = chat(&wb);
            assert_eq!(y, last, "follows the AI ({k})");
        }
        // Scrolled up to read: it stays there as the AI goes on.
        let r = wb.chat_part_rect().unwrap();
        for _ in 0..5 {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollUp, pos: Point::new(r.x + 5, r.y + 5), mods: Mods::NONE }));
        }
        wb.render(&mut surf);
        let (kept, _) = chat(&wb);
        answer(&mut wb, 5);
        let (y, last) = chat(&wb);
        assert!(y == kept && y < last, "stays where scrolled: {y} {kept} {last}");
        // Back down to the end: it follows again.
        for _ in 0..40 {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollDown, pos: Point::new(r.x + 5, r.y + 5), mods: Mods::NONE }));
        }
        wb.render(&mut surf);
        answer(&mut wb, 6);
        let (y, last) = chat(&wb);
        assert_eq!(y, last, "follows again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn thinking_shows_or_folds_away_for_the_whole_chat() {
        let (dir, mut wb) = project("thinkfold");
        wb.dispatch(Event::Resize(140, 44));
        wb.run_command("view.secondary");
        wb.append_chat("\n## You\n\nq\n\n## Model\n\n*Thought for 3 s*\n> step one\n> step two\n\nThe answer.\n");
        let folds = |wb: &Workbench| wb.windows.iter().find(|w| w.special == Some("chat")).unwrap().ed.folds.clone();
        // The log scrolls no further than its last line at the bottom.
        {
            for i in 0..80 {
                wb.append_chat(&format!("line {i}\n"));
            }
            let mut surf = Surface::new(140, 44);
            wb.render(&mut surf);
            let w = wb.windows.iter_mut().find(|w| w.special == Some("chat")).unwrap();
            w.ed.scroll_y = 10_000;
            wb.render(&mut surf);
            let ed = &wb.windows.iter().find(|w| w.special == Some("chat")).unwrap().ed;
            let h = ed.area().h as usize;
            assert_eq!(ed.scroll_y, ed.last_top(h));
            assert!(ed.scroll_y + h >= ed.doc.len_lines() && ed.scroll_y > 0, "{} of {}", ed.scroll_y, ed.doc.len_lines());
        }
        assert!(folds(&wb).is_empty(), "shown at first");
        wb.run_command("chat.thinking");
        let f = folds(&wb);
        assert_eq!(f.len(), 1, "the block folded under its heading");
        let (a, b) = f.iter().next().map(|(a, b)| (*a, *b)).unwrap();
        let log = wb.windows.iter().find(|w| w.special == Some("chat")).unwrap();
        assert!(log.ed.doc.line(a).starts_with("*Thought for") && log.ed.doc.line(b) == "> step two");
        // (New thinking folds too while hidden.)
        wb.append_chat("*Thought*\n> more\n\nAgain.\n");
        assert_eq!(folds(&wb).len(), 2);
        // The AI's steps fold too, its words to you don't.
        wb.append_chat("\n▶ look \n   → ok\n▶ click \"editor.2\"\n\n   → ok\nI'll type it now.\n▶ type \"x\"\n");
        let f = folds(&wb);
        assert_eq!(f.len(), 3, "{f:?}");
        let log = wb.windows.iter().find(|w| w.special == Some("chat")).unwrap();
        let steps: Vec<(String, String)> = f.iter().filter(|(a, _)| log.ed.doc.line(**a).starts_with("▶")).map(|(a, b)| (log.ed.doc.line(*a).to_string(), log.ed.doc.line(*b).to_string())).collect();
        assert_eq!(steps, vec![("▶ look ".to_string(), "   → ok".to_string())]);
        wb.run_command("chat.thinking");
        assert!(folds(&wb).is_empty(), "shown again");
        // A chat shown (switched to, or the one restored at start) folds
        // while thinking's hidden, and a restart's leftover "thinking" line goes.
        wb.run_command("chat.thinking");
        wb.run_command("chat.new");
        wb.chat_show(Some(chat_threads::ChatThread { id: 7, title: "old".into(), log: "## Model\n\n*Thought*\n> hmm\n\n⠸ thinking..  4 s\nDone.\n".into(), history: Vec::new(), cli_session: None, saved: true }), false);
        assert_eq!(folds(&wb).len(), 1);
        let log = wb.windows.iter().find(|w| w.special == Some("chat")).unwrap().ed.doc.rope.to_string();
        assert!(!log.contains("thinking.."), "{log:?}");
        // The same for the chat restored at start.
        wb.chat_show_restored(chat_threads::ChatThread { id: 8, title: "kept".into(), log: "## Model\n\n*Thought*\n> a\n> b\n\n⠴ thinking.   8 s\nOk.\n".into(), history: Vec::new(), cli_session: None, saved: true });
        assert_eq!(folds(&wb).len(), 1);
        let log = wb.windows.iter().find(|w| w.special == Some("chat")).unwrap().ed.doc.rope.to_string();
        assert!(!log.contains("thinking."), "{log:?}");
        // Steps are one short line: what it typed is in the editor.
        assert_eq!(
            cli_run::shown_call("type", &json!({"text": "static void pset(int x, int y, int c)\n{\n  buf[y] = c;\n}\n"})),
            "▶ type \"static void pset(int x, int y, int c)\" +3 lines\n   ┆ static void pset(int x, int y, int c)\n   ┆ {\n   ┆   buf[y] = c;\n   ┆ }\n"
        );
        assert_eq!(cli_run::shown_call("key", &json!({"key": "F2"})), "▶ key \"F2\"\n");
        let long = format!("▶ type \"{}\"", "x".repeat(300));
        let cleaned = chat_threads::log_cleaned(long);
        assert_eq!(cleaned.lines().next().unwrap().chars().count(), 70);
        assert!(cleaned.lines().nth(1).unwrap().starts_with("   ┆ type \"xxx"), "the whole step under it");
        // Hidden, the step's text folds with it; shown, it's there.
        wb.run_command("chat.new");
        wb.append_chat(&format!("\n{}Done.\n", cli_run::shown_call("type", &json!({"text": "a\nb\nc\n"}))));
        let f = folds(&wb);
        assert_eq!(f.len(), 1, "{f:?}");
        let log = wb.windows.iter().find(|w| w.special == Some("chat")).unwrap();
        let (a, b) = f.iter().next().map(|(a, b)| (*a, *b)).unwrap();
        assert!(log.ed.doc.line(a).starts_with("▶ type") && log.ed.doc.line(b) == "   ┆ c");
        // Steps hidden, the AI answering: the view follows its words down,
        // past folded runs, the folds staying shut.
        {
            wb.run_command("chat.new");
            wb.chat_show_thinking = false;
            let mut surf = Surface::new(140, 44);
            for i in 0..30 {
                wb.append_chat(&format!("▶ look \n   → ok\n▶ click \"x{i}\"\n   → ok\nSaid {i}.\n"));
                wb.render(&mut surf);
            }
            wb.append_chat("▶ look \n   → ok\n");
            wb.render(&mut surf);
            assert!(surf.to_text().contains("Said 29."), "the latest words in view");
            let ed = &wb.windows.iter().find(|w| w.special == Some("chat")).unwrap().ed;
            assert!(!ed.folds.is_empty(), "folds");
            assert!(ed.shows_end(), "end: scroll {} of {} h {} last_top {}", ed.scroll_y, ed.doc.len_lines(), ed.area().h, ed.last_top(ed.area().h as usize));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unsaved_files_show_in_the_tree_and_saving_makes_their_folders() {
        let (dir, mut wb) = project("unsavedtree");
        let f = dir.join("dos-sprites/src/dmain.c");
        let mut d = Document::from_str("int main(void) { return 0; }\n");
        d.path = Some(f.clone());
        d.dirty = true;
        wb.new_window(d);
        wb.unsaved_checked = None;
        wb.tick(Instant::now());
        let names: Vec<String> = (0..500).filter_map(|i| wb.shell.explorer.path_at(i).map(|p| p.0.display().to_string())).collect();
        assert!(names.iter().any(|n| n.ends_with("dos-sprites")) && names.iter().any(|n| n.ends_with("dmain.c")), "{names:?}");
        // Saving makes dos-sprites/src.
        wb.run_command("file.save");
        wait_until(&mut wb, "the save", |wb| !wb.windows.last().unwrap().ed.doc.dirty);
        assert!(f.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_restart_looks_the_same() {
        let (dir, mut wb) = project("samelook");
        let look = dir.join("look.json");
        wb.look_path = Some(look.clone());
        wb.restore_session();
        wait_until(&mut wb, "the session read", |wb| wb.session.restoring.is_none() && wb.chat_store.loaded);
        // Two files in two groups side by side.
        wb.open_path(&dir.join("src/main.rs"));
        wb.open_path(&dir.join("notes.md"));
        wb.run_command("view.split_right");
        assert_eq!(wb.group_count(), 2);
        let groups_before = wb.groups.of.len();
        // A Help page, and a terminal with something in it.
        wb.show_rendered("About Turbine", "# About\n\nA page.", None);
        wb.new_terminal(vec!["sh".into()]);
        run(&mut wb, json!({"cmd": "type", "text": "echo marker-$((40+2))\n"}));
        wait_until(&mut wb, "the echo", |wb| wb.windows.iter().any(|w| w.term_text.contains("marker-42")));
        // A search and a commit message.
        wb.shell.search.query.set("needle");
        wb.shell.scm.message.set("half-written message");
        // A file's folds and word wrap.
        let mw = wb.windows.iter_mut().find(|w| w.ed.doc.path.as_ref().is_some_and(|p| p.ends_with("main.rs")) && w.mirror.is_none()).unwrap();
        mw.ed.folds.insert(0, 1);
        mw.ed.wrap = true;
        let kinds_before: Vec<String> = wb.windows.iter().map(|w| format!("{:?}/{}", w.special, w.term.is_some())).collect();
        wb.save_session(true);
        // Next time:
        let mut wb2 = bench();
        wb2.shell.explorer.root = wb.shell.explorer.root.clone();
        wb2.look_path = Some(look);
        wb2.dispatch(Event::Resize(120, 36));
        wb2.restore_session();
        wait_until(&mut wb2, "the session back", |wb| wb.session.restoring.is_none() && wb.chat_store.loaded);
        assert_eq!(wb2.group_count(), 2, "the groups");
        assert!(wb2.groups.of.len() >= groups_before.min(2));
        assert!(wb2.windows.iter().any(|w| w.win.title.ends_with("About Turbine")), "the Help page: {:?}", wb2.windows.iter().map(|w| (&w.win.title, w.special)).collect::<Vec<_>>());
        let t = wb2.windows.iter_mut().find(|w| w.term.is_some()).expect("the terminal");
        let text = t.term.as_mut().unwrap().screen_text();
        let all = t.term.as_ref().unwrap().history(100);
        assert!(text.contains("marker-42") || all.contains("marker-42"), "its output: {text}");
        assert_eq!(wb2.shell.search.query.text, "needle");
        assert_eq!(wb2.shell.scm.message.text, "half-written message");
        let mw = wb2.windows.iter().find(|w| w.ed.doc.path.as_ref().is_some_and(|p| p.ends_with("main.rs"))).unwrap();
        assert!(mw.ed.wrap && mw.ed.folds.get(&0) == Some(&1), "folds and wrap");
        let kinds_after: Vec<String> = wb2.windows.iter().map(|w| format!("{:?}/{}", w.special, w.term.is_some())).collect();
        assert_eq!(kinds_after.len(), kinds_before.len(), "{kinds_before:?} → {kinds_after:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_chat_and_ai_box_come_back_next_time() {
        let (dir, mut wb) = project("chatkeep");
        let look = dir.join("look.json");
        wb.look_path = Some(look.clone());
        wb.restore_session();
        wait_until(&mut wb, "the session read", |wb| wb.session.restoring.is_none() && wb.chat_store.loaded);
        wb.append_chat("\n## You\n\nwhat is 2+2?\n\n## Model\n\n4\n");
        wb.chat_history.push(ChatMessage { role: "user".into(), content: "what is 2+2?".into() });
        wb.shell.chat_box.insert("and 3+3?");
        wb.shell.chat_box.attach(crate::chat_box::Attach::Special("problems"));
        wb.shell.dock.right.visible = true;
        wb.save_session(true);
        // Next time:
        let mut wb2 = bench();
        wb2.shell.explorer.root = wb.shell.explorer.root.clone();
        wb2.look_path = Some(look);
        wb2.restore_session();
        wait_until(&mut wb2, "the session back", |wb| wb.session.restoring.is_none() && wb.chat_store.loaded);
        let log = wb2.windows.iter().find(|w| w.special == Some("chat")).expect("the chat").ed.doc.rope.to_string();
        assert!(log.contains("what is 2+2?") && log.contains("\n4\n"), "{log}");
        assert_eq!(wb2.chat_history.len(), 1);
        assert_eq!(wb2.shell.chat_box.text, "and 3+3?");
        assert_eq!(wb2.shell.chat_box.attached, [crate::chat_box::Attach::Special("problems")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn typing_exit_closes_any_shell() {
        let mut wb = bench();
        let terms = |wb: &Workbench| wb.windows.iter().filter(|w| w.term.is_some()).count();
        // A shell opened anywhere (the panel, the Explorer, a session): its
        // exit closes it, an error code too once it was used.
        wb.new_terminal_with(vec!["sh".into()], Vec::new(), None, true);
        assert_eq!(terms(&wb), 1);
        wb.term_profiles.close_on_exit.insert(wb.windows.last().unwrap().win.id, Instant::now() - Duration::from_secs(5));
        run(&mut wb, json!({"cmd": "type", "text": "false; exit 4\n"}));
        wait_until(&mut wb, "the terminal to close", |wb| wb.windows.iter().all(|w| w.term.is_none()));
        // A program run in a terminal (not a shell) stays when it ends.
        wb.new_terminal(vec!["sh".into(), "-c".into(), "exit 0".into()]);
        wait_until(&mut wb, "its exit", |wb| wb.windows.iter().any(|w| w.term.as_ref().and_then(|t| t.exited()).is_some()));
        for _ in 0..5 {
            wb.tick(Instant::now());
        }
        assert_eq!(terms(&wb), 1);
    }

    #[test]
    fn terminal_profiles_and_exits() {
        let (dir, mut wb) = project("tprof");
        let terms = |wb: &Workbench| wb.windows.iter().filter(|w| w.term.is_some()).count();
        // A profile made in the dialog: kept with the settings.
        wb.run_command("terminal.create_profile");
        let mut d = wb.dialog.take().unwrap();
        d.set_value("name", "quick");
        d.set_value("command", "sh -c 'sleep 0.3; exit 0'");
        assert!(wb.term_profile_dialog_answer(&d, "ok"));
        assert_eq!(wb.term_profiles.user.len(), 1);
        assert_eq!(wb.term_profiles.user[0].args, ["-c", "sleep 0.3; exit 0"]);
        assert_eq!(wb.settings_json()["terminal_profiles"][0]["name"], "quick");
        // Started from its picker's choice; the panel has Kill and the profiles' ▾.
        assert!(wb.term_profile_choice("tprof:new:quick"));
        assert_eq!(terms(&wb), 1);
        let acts: Vec<&str> = wb.panel_buttons().iter().map(|b| b.1).collect();
        assert!(acts.contains(&"kill") && acts.contains(&"profiles"), "{acts:?}");
        // It exits without an error: its terminal closes.
        wait_until(&mut wb, "the shell's exit", |wb| wb.windows.iter().all(|w| w.term.is_none()));
        // One that fails stays, its output there to read.
        wb.term_profiles.user.push(term_profiles::Profile { name: "fails".into(), path: "sh".into(), args: vec!["-c".into(), "exit 3".into()], ..Default::default() });
        wb.term_profile_choice("tprof:new:fails");
        wait_until(&mut wb, "its exit", |wb| wb.windows.iter().any(|w| w.term.as_ref().and_then(|t| t.exited()).is_some()));
        for _ in 0..5 {
            wb.tick(Instant::now());
        }
        assert_eq!(terms(&wb), 1);
        // The panel's kill button closes it.
        wb.panel_button("kill");
        assert_eq!(terms(&wb), 0);
        // The default profile: what New Terminal starts; settings read back.
        wb.term_profile_choice("tprof:default:quick");
        let v = wb.settings_json();
        let mut wb2 = bench();
        wb2.apply_settings_json(&v);
        assert_eq!(wb2.term_profiles.default.as_deref(), Some("quick"));
        assert_eq!(wb2.term_profiles.user.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_c_library_function_hover_says_what_it_does() {
        assert_eq!(tooltip::system_symbol("### function `printf`  \nprovided by `<stdio.h>`  \n\n---\n→ `int`"), Some("printf".into()));
        assert_eq!(tooltip::system_symbol("### function `play_sfx`  \n\n---\n→ `void`"), None, "the project's own: not asked");
        assert_eq!(tooltip::hover_name("### function `play_sfx`  \n\n---\n→ `void`"), Some("play_sfx".into()), "its own: Explain with AI");
        // C++'s standard library: the names cppreference may have it under.
        let sv = "### type-alias `string_view`  \nprovided by `<string_view>`  \n\n---\nType: `class std::basic_string_view<char>`  \n\n---\n```cpp\n// In namespace std\nusing string_view = basic_string_view<char>\n```";
        assert_eq!(tooltip::cpp_candidates(sv), vec!["std::string_view".to_string(), "std::basic_string_view".into()]);
        assert_eq!(docwin::hover_title(sv), "string_view");
        // Its man page's summary (kept on disk) under clangd's words.
        let (dir, mut wb) = project("manhover");
        let cache = dir.join("man");
        std::fs::create_dir_all(cache.join("man7-2")).unwrap();
        std::fs::write(cache.join("man7-2/printf.md"), "**printf(3)** — formatted output conversion\n\nWrites to stdout.\n").unwrap();
        turbine_services::mandoc::set_cache_dir(cache.clone());
        std::fs::write(dir.join("a.c"), "int main(void) { printf(\"hi\"); }\n").unwrap();
        wb.open_path(&dir.join("a.c"));
        wait_until(&mut wb, "c", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("c"));
        let anchor = Rect::new(20, 5, 6, 1);
        let key = ("c".to_string(), dir.clone());
        wb.tip.at = Some((Point::new(21, 5), Instant::now()));
        wb.tip.hover = Some((key.clone(), 7, anchor));
        assert!(wb.hover_answer(&key, 7, "### function `printf`  \nprovided by `<stdio.h>`  \n\n---\n→ `int`"));
        wait_until(&mut wb, "the tip", |wb| wb.tip.shown.is_some());
        let shown = wb.tip.shown.as_ref().unwrap().1.clone();
        assert!(shown.contains("printf") && shown.contains("formatted output conversion") && shown.contains("Writes to stdout."), "{shown}");
        // A link to another function in a summary: its summary in the
        // window, Back to the first.
        std::fs::write(cache.join("man7-2/memmove.md"), "**memmove(3)** — copy memory area\n\nCopies, overlapping or not.\n\n[memmove(3) on man7.org](https://man7.org/m.html)\n").unwrap();
        let d = wb.desktop();
        wb.open_doc_window("memcpy", "Use [memmove](cref:memmove) for overlaps.", Rect::new(d.x + 10, d.y + 2, 10, 1));
        let id = wb.windows.last().unwrap().win.id;
        assert!(wb.doc_link(id, "cref:memmove"));
        wait_until(&mut wb, "memmove's page", |wb| !wb.docwins.busy());
        assert_eq!(wb.windows.last().unwrap().win.title, "memmove");
        assert!(matches!(wb.preview.previews[&id].kind, preview::PageKind::Doc { back: true, browser: true, .. }));
        wb.doc_go(id, -1);
        assert_eq!(wb.windows.last().unwrap().win.title, "memcpy");
        wb.close_tip_windows(None);
        // The project's own function: Explain with AI asks the chat.
        wb.ai_explain("play_sfx");
        assert_eq!(wb.shell.focus, Focus::Chat);
        let asked = wb.pending_task.clone().unwrap_or_default() + &wb.chat_running_user();
        assert!(asked.contains("play_sfx") && asked.contains("a.c"), "{asked:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tooltip_made_a_window_keeps_its_colours() {
        let (dir, mut wb) = project("tipcolours");
        std::fs::write(dir.join("a.cpp"), "int main() {}\n").unwrap();
        wb.open_path(&dir.join("a.cpp"));
        wait_until(&mut wb, "cpp", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("cpp"));
        wb.dispatch(Event::Resize(120, 40));
        let md = "function `play_sfx`\n\n---\n\n→ `void`\nParameters:\n- `const Instrument * in`\n- `int note`\n\n```cpp\nstatic void play_sfx(const Instrument *in, int note, int len)\n```";
        let r = super::tooltip::render_tip(md, 70, Some("cpp"));
        let rich = wb.style_rich(&r);
        wb.tip.at = Some((Point::new(30, 6), Instant::now()));
        wb.tip.shown = Some((Rect::new(30, 6, 7, 1), md.into()));
        wb.tip.md = Some(md.into());
        wb.tip.rich = Some(rich);
        let mut surf = Surface::new(120, 40);
        wb.render(&mut surf);
        let dump = |surf: &Surface, needle: &str| {
            let t = surf.to_text();
            let (y, line) = t.lines().enumerate().find(|(_, l)| l.contains(needle)).unwrap();
            let x0 = line[..line.find(needle).unwrap()].chars().count() as i32;
            let mut out = String::new();
            let mut last = None;
            for (k, ch) in needle.chars().enumerate() {
                let st = surf.get(x0 + k as i32, y as i32).unwrap().style;
                if Some(st.fg) != last { out.push_str(&format!("[{:?}]", st.fg)); last = Some(st.fg); }
                out.push(ch);
            }
            out
        };
        let lines = ["static void play_sfx(const Instrument *in", "int note", "function play_sfx"];
        let tip: Vec<String> = lines.iter().map(|l| dump(&surf, l)).collect();
        let tr = wb.tip.drawn.get().unwrap();
        let at = Point::new(tr.x + 2, tr.bottom() - 1);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: at, mods: Mods::NONE }));
        wait_until(&mut wb, "the page", |wb| !wb.preview_busy());
        wb.render(&mut surf);
        assert!(wb.windows.last().unwrap().ed.tip_look, "the tooltip's look");
        let win: Vec<String> = lines.iter().map(|l| dump(&surf, l)).collect();
        assert_eq!(win, tip, "the window's colours are the tooltip's");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hover_tip_becomes_a_window_that_goes_back_and_forward() {
        let mut wb = bench();
        wb.dispatch(Event::Resize(120, 40));
        let md = "```rust\npub struct PathBuf {\n    inner: OsString,\n}\n```\n\nAn owned path, akin to [String](https://example.invalid/string.html).";
        wb.tip.at = Some((Point::new(30, 6), Instant::now()));
        wb.tip.shown = Some((Rect::new(30, 6, 7, 1), md.into()));
        wb.tip.md = Some(md.into());
        let mut surf = Surface::new(120, 40);
        wb.render(&mut surf);
        let tr = wb.tip.drawn.get().unwrap();
        // A click on the tip (not on a link): a window where it was.
        let at = Point::new(tr.x + 2, tr.bottom() - 1);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: at, mods: Mods::NONE }));
        let w = wb.windows.last().unwrap();
        assert_eq!(w.win.title, "PathBuf");
        assert!(w.win.closable && !w.win.zoomed);
        let id = w.win.id;
        // The editor under it is still the front editor (the Outline stays with it).
        assert!(wb.editor_index().is_some_and(|i| wb.windows[i].win.id != id));
        // A popup, not an editor: not in Open Editors, no tab, not kept.
        wb.update_open_editors();
        assert!(!wb.shell.open_editors.rows.iter().any(|r| r.text == "PathBuf"), "{:?}", wb.shell.open_editors.rows.iter().map(|r| r.text.clone()).collect::<Vec<_>>());
        assert!(!wb.windows_json()["windows"].as_array().unwrap().iter().any(|v| v["id"] == json!(id)), "not kept in the session");
        assert!(matches!(wb.preview.previews[&id].kind, preview::PageKind::Doc { back: false, forward: false, browser: false }), "nothing to go to: no buttons");
        // Its [×] drawn in the frame.
        wb.render(&mut surf);
        let r = wb.windows.last().unwrap().win.rect;
        let icon = if wb.theme.style.close_icon.is_empty() { "[×]" } else { wb.theme.style.close_icon };
        let row = surf.to_text().lines().nth(r.y as usize).unwrap().to_string();
        assert!(row.contains(icon), "{row}");
        // Back with nowhere to go; a second page (as a link fetched it), then back and forward.
        wb.doc_go(id, -1);
        assert!(wb.message.as_ref().unwrap().0.contains("Nowhere"));
        {
            let n = wb.docwins.nav.get_mut(&id).unwrap();
            n.pages.push(docwin::DocPage { url: Some("https://example.invalid/string.html".into()), md: "# Struct String\n\n<a id=\"method.push\"></a>\n\n#### fn push\n".into(), title: "Struct String".into(), line: 0 });
        }
        wb.doc_go(id, 1);
        assert_eq!(wb.windows.last().unwrap().win.title, "Struct String");
        // A link to a part of the page shown: there, not fetched again.
        assert!(wb.doc_link(id, "https://example.invalid/string.html#method.push"));
        assert_eq!(wb.preview.previews[&id].jump.as_deref(), Some("#method.push"));
        assert!(!wb.docwins.busy());
        wb.doc_go(id, -1);
        assert_eq!(wb.windows.last().unwrap().win.title, "PathBuf");
        // Alt+Right: forward again.
        keys(&mut wb, &["Alt+Right"]);
        assert_eq!(wb.windows.last().unwrap().win.title, "Struct String");
        // ◄Back► clicked: back (as Alt+Left).
        wait_until(&mut wb, "the page", |wb| !wb.preview_busy());
        wb.render(&mut surf);
        let screen = surf.to_text();
        let (y, line) = screen.lines().enumerate().find(|(_, l)| l.contains("Back►")).expect("◄Back► drawn");
        let x = line.chars().take_while(|_| true).collect::<Vec<_>>();
        let col = x.iter().collect::<String>().find("Back►").map(|b| line[..b].chars().count()).unwrap() as i32;
        let at = Point::new(col + 1, y as i32);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: at, mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: at, mods: Mods::NONE }));
        assert_eq!(wb.windows.last().unwrap().win.title, "PathBuf", "◄Back► clicked");
        // Its [×] closes it.
        let r = wb.windows.last().unwrap().win.rect;
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(r.x + 3, r.y), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(r.x + 3, r.y), mods: Mods::NONE }));
        wb.tick(Instant::now());
        assert!(!wb.windows.iter().any(|w| w.win.id == id));
        assert!(!wb.docwins.nav.contains_key(&id));
        // A click anywhere else closes one, as Eclipse's focused hover; so does Esc.
        let d = wb.desktop();
        wb.open_doc_window("Again", "# Again\n\nwords\n", Rect::new(d.x + 40, d.y + 2, 10, 1));
        let r = wb.windows.last().unwrap().win.rect;
        let away = Point::new(if r.x > d.x + 2 { d.x + 1 } else { r.right() + 1 }, d.bottom() - 2);
        assert!(!r.contains(away));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: away, mods: Mods::NONE }));
        assert!(!wb.windows.iter().any(|w| w.win.title == "Again"), "a click away closed it");
        wb.open_doc_window("Again", "# Again\n\nwords\n", Rect::new(d.x + 40, d.y + 2, 10, 1));
        wb.shell.focus = Focus::Editors;
        wb.event(Event::Key(KeyEvent::plain(Key::Esc)));
        assert!(!wb.windows.iter().any(|w| w.win.title == "Again"), "Esc closed it");
    }

    #[test]
    fn searches_highlight_every_match_until_noh() {
        let (dir, mut wb) = project("hlsearch");
        std::fs::write(dir.join("t.txt"), "foo bar\nfoo baz foo\nqux\n").unwrap();
        wb.set_keymap(Keymap::Vim);
        wb.open_path(&dir.join("t.txt"));
        let found = |wb: &Workbench| wb.windows.last().unwrap().ed.found.len();
        keys(&mut wb, &["Esc", "/", "f", "o", "o", "Enter"]);
        assert_eq!(found(&wb), 3, "/foo: every match");
        keys(&mut wb, &[":", "n", "o", "h", "Enter"]);
        assert_eq!(found(&wb), 0, ":noh clears");
        // * searches the word under the cursor; # too.
        keys(&mut wb, &["g", "g", "w", "*"]);
        assert_eq!(found(&wb), 1, "* on bar");
        keys(&mut wb, &[":", "n", "o", "h", "Enter", "g", "g", "#"]);
        assert_eq!(found(&wb), 3, "# on foo");
        // In black on yellow.
        assert_eq!(wb.theme.scheme.find_match.bg, turbine_ui::theme::vga::YELLOW);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Run and Debug view and margin dots as drawn (cargo test -- --ignored debug_view_looks --nocapture).
    #[test]
    #[ignore]
    fn debug_view_looks() {
        let (dir, mut wb) = project("dbglook");
        wb.open_path(&dir.join("src/main.rs"));
        let f = Workbench::canon(&dir.join("src/main.rs"));
        wb.toggle_breakpoint(f, 2);
        wb.add_watchpoint("game.lives");
        wb.show_tab(crate::dock::Tab::Debug);
        let mut surf = Surface::new(120, 20);
        wb.tick(Instant::now());
        wb.render(&mut surf);
        println!("{}", surf.to_text());
        // (The toolbar's icons are private-use glyphs to_text leaves out.)
        let row: Vec<String> = (0..30).filter_map(|x| surf.get(x, 2).map(|c| c.text.clone())).collect();
        println!("toolbar: {row:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn typing_in_the_ai_box_shows() {
        for vim in [false, true] {
            let (dir, mut wb) = project(if vim { "aiecho-vim" } else { "aiecho" });
            if vim {
                wb.set_keymap(Keymap::Vim);
            }
            wb.open_path(&dir.join("notes.md"));
            wb.run_command("ai.chat");
            let mut surf = Surface::new(120, 36);
            wb.render(&mut surf);
            // (The AI mid-turn: a model's turn, its steps queued.)
            let model = ai::Model { name: "m".into(), chat: true, ..Default::default() };
            wb.agent = Some(AgentRun { model, messages: Vec::new(), waiting: Some(999), calls: Default::default(), current: None, approving: None, terminal_ok: false, turns: 0, user: "x".into(), answer: String::new() });
            wb.agent_focus = Focus::Editors;
            wb.driver.cps = 0.0;
            wb.driver.queue.push_back(crate::agent::Step::WaitText("never shows".into(), Duration::from_secs(300)));
            wb.tick(Instant::now());
            // The person clicks into the AI box and types.
            let f = wb.chat_part_rect().map(|r| wb.chat_layout(r).field).unwrap();
            let p = Point::new(f.x + 2, f.y);
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(turbine_ui::event::Button::Left), pos: p, mods: Mods::NONE }));
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(turbine_ui::event::Button::Left), pos: p, mods: Mods::NONE }));
            for c in "hello there".chars() {
                wb.event(Event::Key(KeyEvent::plain(Key::Char(c))));
                wb.tick(Instant::now());
                wb.render(&mut surf);
            }
            eprintln!("vim {vim} focus {:?} box {:?}", wb.shell.focus, wb.shell.chat_box.text);
            assert!(surf.to_text().contains("hello there"), "vim {vim}:\n{}", surf.to_text());
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn the_debugger_can_be_looked_at_but_not_changed_while_the_ai_works() {
        let (dir, mut wb) = project("dbglook2");
        wb.add_watchpoint("game.lives");
        wb.add_watchpoint("music.row");
        wb.show_tab(crate::dock::Tab::Debug);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        // The AI at work.
        wb.driver.cps = 0.0;
        wb.driver.queue.push_back(crate::agent::Step::WaitText("never shows".into(), Duration::from_secs(300)));
        wb.tick(Instant::now());
        assert!(wb.ai_working());
        let click = |wb: &mut Workbench, p: Point| {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(turbine_ui::event::Button::Left), pos: p, mods: Mods::NONE }));
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(turbine_ui::event::Button::Left), pos: p, mods: Mods::NONE }));
        };
        // A row: picked, the lock quiet.
        let a = wb.shell.debug_view.area;
        let row = wb.shell.debug_view.rows.iter().position(|r| r.text == "music.row").unwrap();
        let y = a.y + row as i32 - wb.shell.debug_view.scroll as i32;
        click(&mut wb, Point::new(a.x + 4, y));
        assert_eq!(wb.shell.debug_view.selected, row);
        assert!(wb.lock_flash.is_none(), "looking isn't locked");
        // Keys move about it; Delete would change it: locked.
        wb.event(Event::Key(KeyEvent::plain(Key::Up)));
        assert_eq!(wb.shell.debug_view.selected, row - 1);
        wb.event(Event::Key(KeyEvent::plain(Key::Delete)));
        assert_eq!(wb.dbx.watchpoints.len(), 2, "nothing removed");
        assert!(wb.lock_flash.is_some(), "the lock flashed");
        // The toolbar runs the program: locked.
        wb.lock_flash = None;
        let bar = wb.dbx.bar;
        click(&mut wb, Point::new(bar.x + 1, bar.y));
        assert!(wb.lock_flash.is_some() && wb.debug.is_none() && wb.dap_starting.is_none(), "no debugging started");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_build_ends_a_wait_for_succeeded() {
        let (dir, mut wb) = project("waitfail");
        let (tx, rx) = std::sync::mpsc::channel();
        wb.driver.waiting = Some(("succeeded".into(), Instant::now() + Duration::from_secs(300)));
        wb.driver.queue.push_back(crate::agent::Step::Reply(tx, json!({"ok": true})));
        let t = turbine_services::build::Task { label: "Build for debugging".into(), command: "echo oops; exit 1".into(), cwd: dir.clone(), group: String::new(), default: false };
        wb.run_task(&t);
        wait_until(&mut wb, "the build to end", |wb| wb.windows.iter().any(|w| w.special == Some("output") && w.ed.doc.rope.to_string().contains("Build for debugging failed")));
        let r = rx.try_recv().expect("the wait answered at once");
        assert_eq!(r["ok"], false);
        assert!(r["error"].as_str().unwrap().contains("Build for debugging failed (exit 1)"), "{r}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn debugging_skips_headers_and_files_from_outside_the_project() {
        let (dir, mut wb) = project("dbgpick");
        std::fs::write(dir.join("src/game.cpp"), "int main() {}\n").unwrap();
        std::fs::write(dir.join("src/game.h"), "#pragma once\n").unwrap();
        let other = std::env::temp_dir().join(format!("turbine-dbgpick-stub-{}", std::process::id()));
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("gdbstub.c"), "void stub(void) {}\n").unwrap();
        wb.open_path(&dir.join("src/game.cpp"));
        wb.open_path(&dir.join("src/game.h"));
        wb.open_path(&other.join("gdbstub.c"));
        // (In front: a C file from elsewhere, then the project's header.)
        let (f, _) = wb.program_source().expect("a program");
        assert_eq!(Workbench::canon(&f), Workbench::canon(&dir.join("src/game.cpp")), "{f:?}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn the_immediate_window_takes_typing_in_vim_mode() {
        let (dir, mut wb) = project("immvim");
        wb.set_keymap(Keymap::Vim);
        wb.run_command("run.immediate");
        assert_eq!(wb.windows.last().unwrap().special, Some("immediate"));
        run(&mut wb, json!({"cmd": "type", "text": "watch music.row"}));
        assert_eq!(wb.windows.last().unwrap().ed.doc.rope.to_string(), "watch music.row");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn watchpoints_show_as_cyan_dots_and_delete() {
        let (dir, mut wb) = project("wpoint");
        wb.add_watchpoint("game.lives");
        wb.update_debug_view();
        let i = wb.shell.debug_view.rows.iter().position(|r| r.text == "game.lives").expect("listed");
        let r = &wb.shell.debug_view.rows[i];
        assert_eq!((r.icon.as_str(), r.icon_fg, r.detail.as_str()), ("●", Some(vga::LIGHT_CYAN), "when it changes"));
        // A click on it (as the AI did) and on the others: nothing breaks.
        wb.show_tab(crate::dock::Tab::Debug);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let a = wb.shell.debug_view.area;
        for row in 0..4 {
            let p = Point::new(a.x + 4, a.y + row);
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(turbine_ui::event::Button::Left), pos: p, mods: Mods::NONE }));
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(turbine_ui::event::Button::Left), pos: p, mods: Mods::NONE }));
            wb.tick(Instant::now());
            wb.render(&mut surf);
        }
        wb.shell.focus = Focus::View(crate::dock::Tab::Debug);
        wb.shell.debug_view.select(i);
        keys(&mut wb, &["Delete"]);
        assert!(wb.dbx.watchpoints.is_empty());
        wb.render(&mut surf);
        keys(&mut wb, &["Delete", "Delete"]);
        wb.render(&mut surf);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clicking_the_margin_dot_column_toggles_a_breakpoint() {
        let (dir, mut wb) = project("bpdot");
        std::fs::write(dir.join("m.c"), "int main() {\n    return 0;\n}\n").unwrap();
        wb.open_path(&dir.join("m.c"));
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        let a = wb.windows.last().unwrap().ed.area();
        let click = |wb: &mut Workbench, p: Point| {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(turbine_ui::event::Button::Left), pos: p, mods: Mods::NONE }));
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(turbine_ui::event::Button::Left), pos: p, mods: Mods::NONE }));
            wb.tick(Instant::now());
        };
        click(&mut wb, Point::new(a.x, a.y + 1));
        let f = Workbench::canon(&dir.join("m.c"));
        assert_eq!(wb.breakpoints.get(&f).map(|s| s.iter().copied().collect::<Vec<_>>()), Some(vec![2]));
        wb.render(&mut surf);
        assert!(surf.to_text().lines().any(|l| l.contains("●") && l.contains("return 0")), "a red dot, no bar\n{}", surf.to_text());
        click(&mut wb, Point::new(a.x, a.y + 1));
        assert!(wb.breakpoints.get(&f).is_none(), "a second click: off");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn searches_highlight_as_typed() {
        let (dir, mut wb) = project("incsearch");
        let mut text: String = "foo bar\nfob\n".into();
        text += &"filler\n".repeat(200);
        text += "fox here\n";
        std::fs::write(dir.join("t.txt"), &text).unwrap();
        wb.set_keymap(Keymap::Vim);
        wb.open_path(&dir.join("t.txt"));
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        let found = |wb: &Workbench| wb.windows.last().unwrap().ed.found.len();
        // / : each key shows what's typed so far's matches.
        keys(&mut wb, &["Esc", "/", "f"]);
        assert_eq!(found(&wb), 203, "/f: f's matches (foo, fob, filler x200, fox)");
        keys(&mut wb, &["o"]);
        assert_eq!(found(&wb), 3, "/fo");
        keys(&mut wb, &["x"]);
        assert_eq!(found(&wb), 1, "/fox");
        let w = wb.windows.last().unwrap();
        assert!(w.ed.scroll_y > 150, "the match scrolled into view: {}", w.ed.scroll_y);
        assert_eq!(w.ed.cursor, 0, "the cursor stays until Enter");
        // Esc: none shown, the view back.
        keys(&mut wb, &["Esc"]);
        let w = wb.windows.last().unwrap();
        assert_eq!((found(&wb), w.ed.scroll_y), (0, 0), "Esc: back as it was");
        // ? too; Enter goes there and keeps them.
        keys(&mut wb, &["?", "f", "o", "x", "Enter"]);
        assert_eq!(found(&wb), 1);
        assert_eq!(wb.windows.last().unwrap().ed.cursor_line_col().0, 202);
        // Ctrl+F's box: matches as typed too.
        keys(&mut wb, &[":", "n", "o", "h", "Enter"]);
        wb.open_find(false);
        wb.find.query.set("");
        keys(&mut wb, &["f", "o"]);
        assert_eq!(found(&wb), 3, "Ctrl+F: fo");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vim_line_jump_scrolls_to_it() {
        let (dir, mut wb) = project("vimjump");
        // (Long lines: the editor has a sideways scroll bar on its last row.)
        let text: String = (1..=100).map(|i| format!("line {i} {}\n", "x".repeat(300))).collect();
        std::fs::write(dir.join("long.txt"), &text).unwrap();
        wb.set_keymap(Keymap::Vim);
        // (QBasic's look: with the panel under it, the editor's sideways
        // bar sits over its last row.)
        wb.setting_set("theme", "QBasic / MS-DOS Edit");
        wb.run_command("view.panel");
        wb.open_path(&dir.join("long.txt"));
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        keys(&mut wb, &["Esc", "2", "9", "G"]);
        wb.render(&mut surf);
        let w = wb.windows.last().unwrap();
        assert_eq!(w.ed.cursor_line_col().0, 28);
        assert!(w.ed.hbar_over_last_row && w.ed.hbar_inside_shown(), "the case: the bar over the last row");
        assert!(surf.to_text().contains("29 line 29") || surf.to_text().contains("line 29 x"), "not scrolled to: scroll_y {}\n{}", w.ed.scroll_y, surf.to_text());
        // And back to the top.
        keys(&mut wb, &["g", "g"]);
        wb.render(&mut surf);
        assert!(surf.to_text().contains("line 1\n") || surf.to_text().contains("line 1 "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tooltip_stays_where_it_showed() {
        let mut wb = bench();
        wb.dispatch(Event::Resize(100, 40));
        wb.tip.at = Some((Point::new(10, 5), Instant::now()));
        wb.tip.shown = Some((Rect::new(10, 5, 1, 1), "A tip".into()));
        let mut surf = Surface::new(100, 40);
        wb.render(&mut surf);
        let first = wb.tip.drawn.get().unwrap();
        // The pointer moves on (toward the tip, or past it): the tip stays put.
        for x in [12, 20, 30] {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Moved, pos: Point::new(x, 9), mods: Mods::NONE }));
            wb.render(&mut surf);
            if wb.tip.shown.is_some() {
                assert_eq!(wb.tip.drawn.get().unwrap(), first);
            }
        }
    }

    #[test]
    fn assembly_tooltips_coloring_and_syntax_check() {
        let dir = std::env::temp_dir().join(format!("turbine-asm-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("demo.asm");
        std::fs::write(
            &file,
            "section .data\nmsg db \"hi\", 0\nsection .text\n_start:\n    mov rax, msg\n    mov rbx, [rax\n",
        )
        .unwrap();
        let mut wb = bench();
        wb.dispatch(Event::Resize(100, 30));
        wb.open_path(&file);
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);

        // Wait for built-in assembly syntax highlighting and live syntax check.
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            wb.tick(Instant::now());
            if !wb.windows.last().unwrap().ed.highlights.is_empty() && !wb.windows.last().unwrap().ed.diagnostics.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let w = wb.windows.last().unwrap();
        assert!(!w.ed.highlights.is_empty(), "assembly should be syntax-highlighted");
        assert!(w.ed.diagnostics.iter().any(|d| d.message.contains("Unclosed `[`")), "live syntax error expected: {:?}", w.ed.diagnostics);

        // Find screen cell of `rax` on line 4 (`    mov rax, msg`) and hover it.
        wb.render(&mut surf);
        let text = surf.to_text();
        let (hy, hx) = text
            .lines()
            .enumerate()
            .find_map(|(y, l)| l.find("rax").map(|b| (y as i32, str_width(&l[..b]) as i32)))
            .expect("rax should be visible on screen");
        let p = Point::new(hx + 1, hy);
        wb.tip.at = Some((p, Instant::now() - Duration::from_secs(2)));
        wb.tip.looked = false;
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            wb.tick(Instant::now());
            if wb.tip.shown.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let shown = wb.tip.shown.as_ref().expect("assembly hover tooltip should appear");
        assert!(shown.1.contains("rax") && shown.1.contains("x86-64"), "tooltip text: {}", shown.1);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tooltips_linger_and_their_links_work() {
        let mut wb = bench();
        wb.dispatch(Event::Resize(100, 40));
        wb.tip.at = Some((Point::new(10, 5), Instant::now()));
        wb.tip.shown = Some((Rect::new(10, 5, 1, 1), "See the guide".into()));
        wb.tip.links = vec![vec![(8, 13, "https://example.invalid/guide".into())]];
        let mut surf = Surface::new(100, 40);
        wb.render(&mut surf);
        // Off its control: still there for half a second.
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Moved, pos: Point::new(40, 20), mods: Mods::NONE }));
        wb.tick(Instant::now() + Duration::from_millis(200));
        assert!(wb.tip.shown.is_some(), "lingers");
        wb.tick(Instant::now() + Duration::from_millis(700));
        assert!(wb.tip.shown.is_none(), "then goes");
        // Its link drawn where it can be clicked.
        wb.tip.at = Some((Point::new(10, 5), Instant::now()));
        wb.tip.shown = Some((Rect::new(10, 5, 1, 1), "See the guide".into()));
        wb.tip.links = vec![vec![(8, 13, "https://example.invalid/guide".into())]];
        wb.render(&mut surf);
        let rects = wb.tip.link_rects.borrow().clone();
        assert_eq!(rects.len(), 5, "{rects:?}");
        let tr = wb.tip.drawn.get().unwrap();
        assert_eq!(rects[0].0.x, tr.x + 1 + 8);
    }

    #[test]
    fn git_marks_changes_and_blames_the_cursor_line() {
        let (dir, mut wb) = project("gitlines");
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git").arg("-C").arg(&dir).args(args).env("GIT_AUTHOR_NAME", "Ada").env("GIT_AUTHOR_EMAIL", "a@x").env("GIT_COMMITTER_NAME", "Ada").env("GIT_COMMITTER_EMAIL", "a@x").output().unwrap().status.success();
            assert!(ok, "git {args:?}");
        };
        git(&["init", "-q"]);
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "The first version"]);
        wb.goto_file(&dir.join("src/main.rs"), Some(0), 0);
        wait_until(&mut wb, "the blame", |wb| wb.windows.last().unwrap().ed.blame.as_ref().is_some_and(|(_, t)| t.contains("Ada") && t.contains("The first version")));
        // An edit: its line marked changed, and not committed.
        keys(&mut wb, &["End"]);
        run(&mut wb, json!({"cmd": "type", "text": " // changed"}));
        wait_until(&mut wb, "the mark", |wb| wb.windows.last().unwrap().ed.git_marks.first() == Some(&2));
        assert!(wb.windows.last().unwrap().ed.blame.as_ref().is_some_and(|(_, t)| t.contains("not committed")));
        // Hovering the mark: what it was.
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let a = wb.windows.last().unwrap().ed.area();
        let tip = wb.git_mark_tip(Point::new(a.x + 1, a.y)).map(|t| t.1).unwrap_or_default();
        assert!(tip.contains("- fn main() {") && tip.contains("+ fn main() { // changed"), "{tip}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn source_control_commits_ignores_and_switches_repositories() {
        let (dir, mut wb) = project("scmbar");
        let git = |d: &Path, args: &[&str]| {
            let ok = std::process::Command::new("git").arg("-C").arg(d).args(args).output().unwrap().status.success();
            assert!(ok, "git {args:?}");
        };
        let init = |d: &Path| {
            git(d, &["init", "-q", "-b", "main"]);
            git(d, &["config", "user.name", "Ada"]);
            git(d, &["config", "user.email", "a@x"]);
            git(d, &["add", "."]);
            git(d, &["commit", "-q", "-m", "first"]);
        };
        init(&dir);
        std::fs::write(dir.join("notes.md"), "# Notes\nmore\n").unwrap();
        wb.run_command("view.scm");
        wait_until(&mut wb, "the change", |wb| wb.shell.scm.has_changes() && wb.shell.scm.branch_of(None) == "main");
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        // Nothing staged: Commit commits every change (VS Code's smart commit).
        wb.shell.scm.message.set("second");
        assert_eq!(run(&mut wb, json!({"cmd": "click", "target": "button:✓ Commit"}))["ok"], true);
        wait_until(&mut wb, "the commit", |wb| !wb.shell.scm.has_changes() && wb.shell.scm.status != "Working…");
        let log = crate::views::git(&dir, &["log", "--format=%s"]).unwrap();
        assert_eq!(log.lines().collect::<Vec<_>>(), vec!["second", "first"]);
        // No upstream and nothing to commit: the button publishes the branch.
        wb.render(&mut surf);
        let inner = Rect::new(0, 0, 40, 20);
        assert_eq!(wb.scm_buttons(inner)[0].action, "publish");
        // A new file, added to .gitignore from its menu: gone from the list, dim in the Explorer.
        std::fs::write(dir.join("junk.log"), "x").unwrap();
        wb.shell.scm.refresh_all();
        wait_until(&mut wb, "the new file", |wb| wb.shell.scm.has_changes());
        let row = wb.shell.scm.entries.iter().position(|e| e.as_ref().is_some_and(|(_, p)| p == Path::new("junk.log"))).unwrap();
        wb.shell.scm.list.select(row);
        wb.scm_menu_open("file", Point::new(5, 5));
        let acts = wb.status_menu.as_ref().unwrap().2.clone();
        assert!(acts.contains(&"scm:f_ignore".to_string()) && acts.contains(&"scm:f_discard".to_string()), "{acts:?}");
        wb.status_menu = None;
        wb.scm_action("f_ignore");
        wait_until(&mut wb, "ignored", |wb| wb.shell.scm.entries.iter().flatten().all(|(_, p)| p != Path::new("junk.log")));
        assert_eq!(std::fs::read_to_string(dir.join(".gitignore")).unwrap(), "/junk.log\n");
        // A second project with its own repository: the branch menu lists both and switches.
        let other = dir.join("..").join(format!("turbine-scmbar2-{}", std::process::id()));
        std::fs::create_dir_all(&other).unwrap();
        let other = std::fs::canonicalize(&other).unwrap();
        std::fs::write(other.join("a.txt"), "a\n").unwrap();
        init(&other);
        git(&other, &["switch", "-q", "-c", "feature"]);
        std::fs::write(other.join("a.txt"), "b\n").unwrap();
        wb.shell.explorer.add_root(other.clone());
        wait_until(&mut wb, "both repositories", |wb| wb.shell.scm.repos.len() == 2 && wb.shell.scm.repos[1].branch == "feature");
        // (Stacked: each under its folder's name.)
        let texts: Vec<String> = wb.shell.scm.list.rows.iter().map(|r| r.text.clone()).collect();
        assert!(texts.contains(&format!("turbine-scmbar2-{}", std::process::id())) && texts.contains(&"a.txt".to_string()), "{texts:?}");
        wb.scm_menu_open("branch", Point::new(5, 5));
        let (popup, _, acts) = wb.status_menu.take().unwrap();
        assert_eq!(acts[1], "scm:repo:1");
        assert!(popup.items[1].1.contains("feature") && popup.items[1].1.contains("• 1"), "{:?}", popup.items);
        wb.scm_action("repo:1");
        assert!(wb.shell.scm.has_changes() && wb.shell.scm.active().unwrap().branch == "feature");
        assert_eq!(wb.scm_root(), other);
        assert!(wb.scm_buttons(inner).iter().any(|b| b.label.contains("turbine-scmbar2")));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::remove_dir_all(&other).unwrap();
    }

    #[test]
    fn scrolling_sideways() {
        let (dir, mut wb) = project("hscroll");
        std::fs::write(dir.join("wide.txt"), format!("{}\n", "x".repeat(400))).unwrap();
        wb.goto_file(&dir.join("wide.txt"), Some(0), 0);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let inner = wb.windows.last().unwrap().win.inner();
        let at = Point::new(inner.x + 10, inner.y + 1);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollRight, pos: at, mods: Mods::NONE }));
        assert_eq!(wb.windows.last().unwrap().ed.scroll_x, 3);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollDown, pos: at, mods: Mods::SHIFT }));
        assert_eq!(wb.windows.last().unwrap().ed.scroll_x, 9);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::ScrollLeft, pos: at, mods: Mods::NONE }));
        assert_eq!(wb.windows.last().unwrap().ed.scroll_x, 6);
        // (Drawing keeps it: the cursor didn't move.)
        wb.render(&mut surf);
        assert_eq!(wb.windows.last().unwrap().ed.scroll_x, 6);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hovering_a_right_click_menu_moves_its_highlight() {
        let (dir, mut wb) = project("menuhover");
        wait_until(&mut wb, "the listing", |wb| wb.shell.explorer.list.rows.len() >= 4);
        keys(&mut wb, &["Ctrl+Shift+E", "Shift+F10"]);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let r = wb.ex.menu.as_ref().and_then(|m| m.popup.item_rect(2)).expect("the menu");
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Moved, pos: Point::new(r.x + 2, r.y), mods: Mods::NONE }));
        assert_eq!(wb.ex.menu.as_ref().map(|m| m.popup.sel), Some(2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tooltips_name_icons_and_show_cut_names_whole() {
        let (dir, mut wb) = project("tips");
        std::fs::write(dir.join("a_very_long_file_name_that_will_not_fit_in_the_side_bar.txt"), "").unwrap();
        wait_until(&mut wb, "the listing", |wb| wb.shell.explorer.list.rows.iter().any(|r| r.text.starts_with("a_very")));
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let rest = |wb: &mut Workbench, p: Point| {
            wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Moved, pos: p, mods: Mods::NONE }));
            wb.tick(Instant::now() + Duration::from_millis(700));
            wb.tip.shown.as_ref().map(|(_, t)| t.clone())
        };
        // The New File icon in the Explorer's header.
        let b = wb.tree().find_target("explorer.new_file").map(|n| n.rect).expect("the button");
        assert_eq!(rest(&mut wb, Point::new(b.x, b.y)).as_deref(), Some("New File"));
        // A name cut short: whole.
        wb.render(&mut surf);
        let i = wb.shell.explorer.list.rows.iter().position(|r| r.text.starts_with("a_very")).unwrap();
        let a = wb.shell.explorer.list.area;
        let y = a.y + (i - wb.shell.explorer.list.scroll) as i32;
        let tip = rest(&mut wb, Point::new(a.x + 3, y)).unwrap_or_default();
        assert!(tip.contains("a_very_long_file_name_that_will_not_fit_in_the_side_bar.txt"), "{tip}");
        wb.render(&mut surf);
        assert!(surf.to_text().contains("rw-r--r--"), "drawn");
        // The pointer can cross onto it (it stays, past the half second it
        // waits once the mouse leaves its row).
        let tr = wb.tip.drawn.get().expect("drawn");
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Moved, pos: Point::new(tr.x + 1, tr.y), mods: Mods::NONE }));
        wb.tick(Instant::now() + Duration::from_millis(900));
        assert!(wb.tip.shown.is_some(), "still shown with the pointer on it");
        // A key hides it.
        keys(&mut wb, &["Down"]);
        assert!(wb.tip.shown.is_none());
        // A file's tooltip: its path, size, date, permissions.
        let i = wb.shell.explorer.list.rows.iter().position(|r| r.text == "notes.md").unwrap();
        let at = Point::new(a.x + 3, a.y + (i - wb.shell.explorer.list.scroll) as i32);
        let tip = rest(&mut wb, at).unwrap_or_default();
        assert!(tip.contains(&dir.join("notes.md").display().to_string()) && tip.contains("8 bytes") && tip.contains("Markdown file") && tip.contains("modified ") && tip.contains("rw"), "{tip}");
        // A folder's whole size, counted when asked.
        let i = wb.shell.explorer.list.rows.iter().position(|r| r.text == "src").unwrap();
        wb.ex_command("size", i);
        wait_until(&mut wb, "the size", |wb| wb.shell.explorer.sizes.get(&dir.join("src")).is_some_and(|s| s.is_some()));
        assert!(wb.shell.explorer.describe(i).unwrap().contains("in 1 file"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_session_comes_back_with_unsaved_text() {
        let (dir, mut wb) = project("session");
        let look = dir.join("cfg/look.json");
        wb.set_look_path(look.clone());
        wait_until(&mut wb, "the session", |w| w.session.restoring.is_none());
        wb.goto_file(&dir.join("src/main.rs"), Some(1), 4);
        run(&mut wb, json!({"cmd": "type", "text": "X"}));
        wb.run_command("file.new");
        run(&mut wb, json!({"cmd": "type", "text": "scratch"}));
        wb.goto_file(&dir.join("notes.md"), Some(0), 0);
        // Exit keeps it all without asking.
        wb.run_command("app.quit");
        assert!(wb.dialog.is_none() && wb.should_quit());
        wb.save_session(true);
        let mut wb2 = Workbench::new(&[dir.clone()]);
        wb2.set_look_path(look);
        wait_until(&mut wb2, "the session", |w| w.session.restoring.is_none());
        let open: Vec<(Option<PathBuf>, String, bool)> = wb2.windows.iter().filter(|w| w.term.is_none()).map(|w| (w.ed.doc.path.clone(), w.ed.doc.rope.to_string(), w.ed.doc.dirty)).collect();
        assert_eq!(open.len(), 3, "{open:?}");
        assert_eq!(open[0].0.as_deref(), Some(dir.join("src/main.rs").as_path()));
        assert!(open[0].1.contains("    Xlet needle") && open[0].2, "{open:?}");
        assert_eq!((open[1].0.clone(), open[1].1.as_str(), open[1].2), (None, "scratch", true));
        assert_eq!(title(&wb2), "notes.md");
        // The file's unsaved change undoes back to what's on disk.
        let w = wb2.windows.iter_mut().find(|w| w.ed.doc.path.as_deref() == Some(dir.join("src/main.rs").as_path())).unwrap();
        assert_eq!(w.ed.cursor, w.ed.doc.line_byte_to_char(1, 5));
        w.ed.doc.undo();
        assert!(!w.ed.doc.rope.to_string().contains('X'));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_folder_switches_the_project_and_it_comes_back_next_time() {
        let (dir, mut wb) = project("folder");
        let other = dir.join("src");
        let look = dir.join("look.json");
        wb.set_look_path(look.clone());
        wait_until(&mut wb, "the session", |w| w.session.restoring.is_none());
        wb.run_command("file.open_folder");
        assert_eq!(wb.dialog.as_ref().map(|d| d.title.as_str()), Some("Open Folder"));
        // Type the folder, Select: the Explorer shows it.
        run(&mut wb, json!({"cmd": "type", "text": other.display().to_string()}));
        keys(&mut wb, &["Enter"]);
        assert!(wb.dialog.is_none());
        assert_eq!(wb.shell.explorer.root, other);
        // Saved off the UI thread; a new start without a folder reopens it.
        wait_until(&mut wb, "look.json", |_| std::fs::read_to_string(&look).is_ok_and(|t| t.contains("\"project\"") && t.contains("/src\"")));
        let mut wb2 = Workbench::new(&[]);
        wb2.set_look_path(look.clone());
        wait_until(&mut wb2, "the session", |w| w.session.restoring.is_none());
        assert_eq!(wb2.shell.explorer.root, other);
        // Started on a folder: that one wins.
        let mut wb3 = Workbench::new(&[dir.clone()]);
        wb3.set_look_path(look);
        wait_until(&mut wb3, "the session", |w| w.session.restoring.is_none());
        assert_eq!(wb3.shell.explorer.root, dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn explorer_creates_renames_and_trashes_files() {
        let (dir, mut wb) = project("exops");
        // (A trash of the test's own: never the real one.)
        let trash = dir.join(".test-trash");
        // SAFETY: tests that read TURBINE_TRASH all set it to their own folder first.
        unsafe { std::env::set_var("TURBINE_TRASH", &trash) };
        wait_until(&mut wb, "the listing", |wb| wb.shell.explorer.list.rows.len() >= 4);
        keys(&mut wb, &["Ctrl+Shift+E"]);
        // The header's New File button (the project row), a name, OK: it
        // exists and opens.
        let r = run(&mut wb, json!({"cmd": "click", "target": "explorer.new_file"}));
        assert_eq!(r["ok"], true, "{r}");
        run(&mut wb, json!({"cmd": "type", "text": "new.txt"}));
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "the new file", |wb| title(wb) == "new.txt");
        assert!(dir.join("new.txt").is_file());
        // A folder from the right-click menu.
        keys(&mut wb, &["Ctrl+Shift+E", "Home", "Shift+F10"]);
        assert!(wb.ex.menu.is_some());
        run(&mut wb, json!({"cmd": "click", "target": "menuitem:New Folder"}));
        run(&mut wb, json!({"cmd": "type", "text": "docs"}));
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "the new folder", |_| dir.join("docs").is_dir());
        // Rename new.txt (F2): the open editor follows the file.
        wait_until(&mut wb, "new.txt and docs listed", |wb| ["new.txt", "docs"].iter().all(|n| wb.shell.explorer.list.rows.iter().any(|r| r.text == *n)));
        let i = wb.shell.explorer.list.rows.iter().position(|r| r.text == "new.txt").unwrap();
        wb.shell.explorer.list.select(i);
        // (The old name is highlighted: typing replaces it.)
        keys(&mut wb, &["Ctrl+Shift+E", "F2"]);
        run(&mut wb, json!({"cmd": "type", "text": "renamed.txt"}));
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "the rename", |_| dir.join("renamed.txt").is_file());
        wait_until(&mut wb, "the editor's path", |wb| wb.windows.iter().any(|w| w.ed.doc.path.as_deref() == Some(&dir.join("renamed.txt"))));
        // Delete: asks, then moves it to the trash (with its .trashinfo).
        wait_until(&mut wb, "renamed.txt listed", |wb| wb.shell.explorer.list.rows.iter().any(|r| r.text == "renamed.txt"));
        let i = wb.shell.explorer.list.rows.iter().position(|r| r.text == "renamed.txt").unwrap();
        wb.shell.explorer.list.select(i);
        keys(&mut wb, &["Ctrl+Shift+E", "Delete"]);
        assert_eq!(wb.dialog.as_ref().map(|d| d.title.as_str()), Some("Delete"));
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "the trash", |_| trash.join("files/renamed.txt").is_file());
        assert!(!dir.join("renamed.txt").exists());
        let info = std::fs::read_to_string(trash.join("info/renamed.txt.trashinfo")).unwrap();
        assert!(info.contains("Path=") && info.contains("renamed.txt"), "{info}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn split_editor_shows_one_file_twice_or_two_side_by_side() {
        let (dir, mut wb) = project("split");
        wb.goto_file(&dir.join("src/main.rs"), None, 0);
        wb.windows.retain(|w| w.dock.is_some() || w.ed.doc.path.is_some());
        // One editor: Ctrl+\ shows the same file beside it.
        wb.key(KeyEvent::new(Key::Char('\\'), Mods::CTRL));
        wb.tick(Instant::now());
        let views: Vec<usize> = (0..wb.windows.len()).filter(|&i| wb.windows[i].ed.doc.title() == "main.rs").collect();
        assert_eq!(views.len(), 2);
        let e = wb.layout().editors;
        let (l, r) = (wb.windows[views[0]].win.rect, wb.windows[views[1]].win.rect);
        // (Two groups sharing their edge: one column between them.)
        assert_eq!((l.x, r.x, l.w + r.w - 1, l.h), (e.x, l.right() - 1, e.w, e.h), "{l:?} {r:?} {e:?}");
        // Typing in one shows in the other; undo from the other takes it back.
        run(&mut wb, json!({"cmd": "type", "text": "hi "}));
        wb.tick(Instant::now());
        let line0 = |wb: &Workbench, i: usize| wb.windows[i].ed.doc.line(0);
        assert_eq!((line0(&wb, views[0]), line0(&wb, views[1])), ("hi fn main() {".to_string(), "hi fn main() {".to_string()));
        let other = wb.windows.remove(views[0]);
        wb.windows.push(other);
        keys(&mut wb, &["Ctrl+Z"]);
        wb.tick(Instant::now());
        assert!(wb.windows.iter().filter(|w| w.ed.doc.title() == "main.rs").all(|w| w.ed.doc.line(0) == "fn main() {"));
        // Saving from one: neither is marked changed.
        run(&mut wb, json!({"cmd": "type", "text": "x"}));
        keys(&mut wb, &["F2"]);
        wb.tick(Instant::now());
        wait_until(&mut wb, "the write", |wb| wb.saves_pending == 0);
        wb.tick(Instant::now());
        assert!(wb.windows.iter().filter(|w| w.ed.doc.title() == "main.rs").all(|w| !w.ed.doc.dirty));
        // Back to one group; then two files side by side (Ctrl+Alt+Right
        // moves the one in front into a new group at the right).
        wb.run_command("view.single_group");
        assert_eq!(wb.group_count(), 1);
        wb.goto_file(&dir.join("notes.md"), None, 0);
        keys(&mut wb, &["Ctrl+Alt+Right"]);
        wb.tick(Instant::now());
        let rect = |wb: &Workbench, name: &str| wb.windows.iter().rev().find(|w| w.ed.doc.title() == name).unwrap().win.rect;
        let half = |wb: &Workbench| wb.layout().editors.x + (wb.layout().editors.w + 1) / 2 - 1;
        assert_eq!(rect(&wb, "notes.md").x, half(&wb));
        assert_eq!(rect(&wb, "main.rs").x, wb.layout().editors.x);
        // The halves follow the side bar.
        keys(&mut wb, &["Ctrl+B"]);
        wb.tick(Instant::now());
        assert_eq!(rect(&wb, "notes.md").x, half(&wb));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn editor_groups_split_resize_take_tabs_and_close() {
        let (dir, mut wb) = project("groups");
        wb.goto_file(&dir.join("src/main.rs"), None, 0);
        wb.goto_file(&dir.join("notes.md"), None, 0);
        wb.windows.retain(|w| w.dock.is_some() || w.ed.doc.path.is_some());
        let mut surf = Surface::new(120, 36);
        // Split Down: notes.md above and below; each group its own tab row.
        wb.run_command("view.split_down");
        wb.render(&mut surf);
        assert_eq!(wb.group_count(), 2);
        let rs: Vec<Rect> = wb.groups.rects.iter().map(|g| g.1).collect();
        assert_eq!(rs[0].bottom() - 1, rs[1].y, "one row between them");
        let rows = wb.tab_rows(&wb.layout());
        assert_eq!(rows.len(), 2);
        let tabs_in = |wb: &Workbench, row: Rect| wb.shell.editor_tab_rects.iter().filter(|t| t.1.y == row.y).count();
        assert_eq!((tabs_in(&wb, rows[0].1), tabs_in(&wb, rows[1].1)), (2, 1), "the top has both files, the new group the one split off");
        // The shared edge drags: the top group taller.
        let edge = Point::new(rs[0].x + 20, rs[0].bottom() - 1);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: edge, mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Drag(Button::Left), pos: Point::new(edge.x, edge.y + 4), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(edge.x, edge.y + 4), mods: Mods::NONE }));
        assert_eq!(wb.groups.rects[0].1.h, rs[0].h + 4);
        // main.rs's tab dragged into the lower group: it moves there.
        wb.render(&mut surf);
        let main_id = wb.windows.iter().find(|w| w.ed.doc.title() == "main.rs").unwrap().win.id;
        let tab = wb.shell.editor_tab_rects.iter().find(|t| t.0 == main_id).unwrap().1;
        let lower = wb.groups.rects[1];
        let into = Point::new(lower.1.x + lower.1.w / 2, lower.1.y + 2);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(tab.x + 1, tab.y), mods: Mods::NONE }));
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Drag(Button::Left), pos: into, mods: Mods::NONE }));
        wb.render(&mut surf);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: into, mods: Mods::NONE }));
        assert_eq!(wb.groups.of.get(&main_id), Some(&lower.0));
        // Ctrl+1: the top group's editor in front.
        keys(&mut wb, &["Ctrl+1"]);
        assert_eq!(wb.groups.active, wb.groups.rects[0].0);
        assert_eq!(wb.windows[wb.editor_index().unwrap()].ed.doc.title(), "notes.md");
        // Its last editor closed: the group goes.
        wb.run_command("window.close");
        wb.layout_dock();
        assert_eq!(wb.group_count(), 1);
        // A preset makes empty groups; Close Group takes one away.
        wb.run_command("view.three_columns");
        wb.render(&mut surf);
        assert_eq!(wb.group_count(), 3);
        keys(&mut wb, &["Ctrl+3"]);
        wb.run_command("view.close_group");
        assert_eq!(wb.group_count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn breadcrumbs_show_folders_file_and_symbol_and_click_through() {
        let (dir, mut wb) = project("crumbs");
        wb.goto_file(&dir.join("src/main.rs"), Some(1), 4);
        let names = |wb: &Workbench| wb.shell.crumbs.iter().map(|(_, t, _)| t.clone()).collect::<Vec<_>>();
        wait_until(&mut wb, "the symbol", |wb| names(wb).iter().any(|t| t.ends_with(" main")));
        let n = names(&wb);
        let root = dir.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(n[0], root);
        assert_eq!(n[1], "src");
        assert!(n[2].ends_with("main.rs"), "{n:?}");
        // The "src" crumb: the Explorer opens there.
        let r = run(&mut wb, json!({"cmd": "click", "target": "button:src"}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(wb.shell.focus, Focus::View(crate::dock::Tab::Explorer));
        assert!(wb.shell.explorer.expanded.contains(&dir.join("src")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_wheel_and_the_minimap_scroll_without_jumping_back() {
        let mut wb = bench();
        wb.dispatch(Event::Resize(140, 40));
        let text: String = (0..400).map(|i| format!("fn line_{i}() {{}}\n")).collect();
        run(&mut wb, json!({"cmd": "type", "text": text}));
        keys(&mut wb, &["Ctrl+Home"]);
        let mut surf = Surface::new(140, 40);
        wb.render(&mut surf);
        let i = wb.editor_index().unwrap();
        let mr = wb.windows[i].ed.minimap_rect().expect("a minimap in a wide editor");
        // The wheel scrolls, and the next draw doesn't jump back to the cursor.
        let inner = wb.windows[i].win.inner();
        let wheel = MouseEvent { kind: MouseKind::ScrollDown, pos: Point::new(inner.x + 5, inner.y + 5), mods: Mods::NONE };
        wb.dispatch(Event::Mouse(wheel));
        wb.render(&mut surf);
        let i = wb.editor_index().unwrap();
        assert_eq!(wb.windows[i].ed.scroll_y, 3);
        // A click near the minimap's bottom: down to the lines shown there
        // (the minimap shows the stretch around the view), cursor unmoved.
        let click = |kind| Event::Mouse(MouseEvent { kind, pos: Point::new(mr.x + 2, mr.bottom() - 1), mods: Mods::NONE });
        wb.dispatch(click(MouseKind::Down(Button::Left)));
        wb.dispatch(click(MouseKind::Up(Button::Left)));
        wb.render(&mut surf);
        let ed = &wb.windows[wb.editor_index().unwrap()].ed;
        assert!(ed.scroll_y > 40, "{}", ed.scroll_y);
        assert_eq!(ed.cursor_line_col().0, 0);
        // View > Minimap turns it off.
        wb.run_command("view.minimap");
        wb.render(&mut surf);
        assert!(wb.windows[wb.editor_index().unwrap()].ed.minimap_rect().is_none());
    }

    #[test]
    fn extensions_list_each_languages_support() {
        let mut wb = bench();
        keys(&mut wb, &["Ctrl+Shift+X"]);
        assert_eq!(wb.shell.focus, Focus::View(crate::dock::Tab::Extensions));
        wait_until(&mut wb, "the list", |wb| wb.shell.extensions.list.rows.iter().any(|r| r.text == "Rust"));
        let rows = &wb.shell.extensions.list.rows;
        assert!(rows[0].heading && rows[0].text.starts_with("Installed"), "{:?}", rows[0]);
        let i = rows.iter().position(|r| r.text == "Rust").unwrap();
        wb.shell.extensions.list.select(i);
        keys(&mut wb, &["Enter"]);
        assert!(wb.message.as_ref().is_some_and(|(m, _)| m.starts_with("Rust:")), "{:?}", wb.message);
    }

    #[test]
    fn settings_search_change_and_come_back_next_time() {
        let (dir, mut wb) = project("settings");
        let look = dir.join("look.json");
        wb.set_look_path(look.clone());
        wait_until(&mut wb, "the session", |w| w.session.restoring.is_none());
        keys(&mut wb, &["Ctrl+,"]);
        assert_eq!(wb.dialog.as_ref().map(|d| d.kind.as_str()), Some("settings"));
        // Search narrows the list; Enter on an on/off setting flips it.
        run(&mut wb, json!({"cmd": "type", "text": "minimap"}));
        let rows = |wb: &Workbench| wb.dialog.as_ref().unwrap().automation_node().find_target("dialog.items").unwrap().children.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        assert_eq!(rows(&wb).len(), 1, "{:?}", rows(&wb));
        assert!(rows(&wb)[0].ends_with("on"));
        keys(&mut wb, &["Tab", "Enter"]);
        assert!(rows(&wb)[0].ends_with("off"), "{:?}", rows(&wb));
        assert_eq!(wb.shell.minimap, Some(false));
        // A choice: its list comes up over Settings; picking applies it.
        keys(&mut wb, &["Shift+Tab"]);
        for _ in 0..7 {
            keys(&mut wb, &["Backspace"]);
        }
        run(&mut wb, json!({"cmd": "type", "text": "theme"}));
        keys(&mut wb, &["Tab", "Enter"]);
        assert!(wb.overwrite_q.as_ref().is_some_and(|q| q.kind == "setting:theme"));
        run(&mut wb, json!({"cmd": "click", "target": "listitem:VB-DOS"}));
        keys(&mut wb, &["Enter"]);
        assert_eq!((wb.theme.style.name, wb.theme.scheme.name), ("VB-DOS", "VB-DOS"));
        assert!(wb.dialog.as_ref().is_some_and(|d| d.kind == "settings"), "Settings stays open");
        // The AI's typing speed, from its list.
        keys(&mut wb, &["Shift+Tab"]);
        for _ in 0..13 {
            keys(&mut wb, &["Backspace"]);
        }
        run(&mut wb, json!({"cmd": "type", "text": "typing speed"}));
        keys(&mut wb, &["Tab", "Enter"]);
        run(&mut wb, json!({"cmd": "click", "target": "listitem:Very Fast"}));
        keys(&mut wb, &["Enter"]);
        assert_eq!(wb.driver.cps, 800.0);
        // Kept: a new start reads them back.
        wait_until(&mut wb, "look.json", |_| std::fs::read_to_string(&look).is_ok_and(|t| t.contains("\"agent_speed\": 800")));
        let mut wb2 = Workbench::new(&[dir.clone()]);
        wb2.set_look_path(look);
        wait_until(&mut wb2, "the session", |w| w.session.restoring.is_none());
        assert_eq!((wb2.theme.style.name, wb2.shell.minimap, wb2.driver.cps), ("VB-DOS", Some(false), 800.0));
        // (look.json may still be being written off the UI thread.)
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_wasm_extension_adds_a_menu_item_and_edits_through_it() {
        // (Built and packed as extensions/build.sh does; turbine-ext's own
        // test builds the same extension.)
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../extensions/hello");
        let st = std::process::Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--release", "--target", "wasm32-unknown-unknown", "--manifest-path"])
            .arg(root.join("Cargo.toml"))
            .status()
            .unwrap();
        assert!(st.success());
        let core = std::fs::read(root.join("target/wasm32-unknown-unknown/release/turbine_hello.wasm")).unwrap();
        let (dir, mut wb) = project("wasm");
        std::fs::create_dir_all(dir.join("exts/hello")).unwrap();
        std::fs::write(dir.join("exts/hello/extension.wasm"), turbine_ext::pack(&core).unwrap()).unwrap();
        wb.start_extensions(vec![dir.join("exts")]);
        wait_until(&mut wb, "the Tools menu", |wb| wb.menubar.menus.iter().any(|m| m.plain_title() == "Tools" && m.items.iter().filter(|i| i.command.starts_with("ext:")).count() == 2));
        // The menu item, through the palette as a person would find it.
        wb.goto_file(&dir.join("notes.md"), Some(0), 0);
        keys(&mut wb, &["Ctrl+Shift+P"]);
        run(&mut wb, json!({"cmd": "type", "text": "uppercase line"}));
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "the edit", |wb| wb.windows.last().unwrap().ed.doc.line(0) == "# NOTES");
        // Its key binding, and its greeting on the status line.
        keys(&mut wb, &["Ctrl+Z"]);
        keys(&mut wb, &["Ctrl+Alt+U"]);
        wait_until(&mut wb, "the key", |wb| wb.windows.last().unwrap().ed.doc.line(0) == "# NOTES");
        wb.run_command("ext:hello:hello.greet");
        wait_until(&mut wb, "the greeting", |wb| wb.message.as_ref().is_some_and(|(m, _)| m.contains("Hello from a WebAssembly")));
        // The Extensions view lists it.
        wait_until(&mut wb, "the list", |wb| wb.shell.extensions.list.rows.iter().any(|r| r.text == "hello" && r.icon == "✓"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A server whose items replace more than the word (a shell's `--co`):
    /// the list stays open through dashes and the dashes aren't doubled.
    #[test]
    fn completion_replaces_from_the_servers_start() {
        let dir = std::env::temp_dir().join(format!("turbine-lsp-wide-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("main.rs");
        std::fs::write(&f, "ls --co\n").unwrap();
        let mut wb = Workbench::new(&[f.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|lang, root| Some(turbine_services::fake::fake_server().map(|rpc| LspClient::with_rpc(rpc, root, lang)))));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        wait_until(&mut wb, "the server", |wb| wb.windows[0].lsp_key.is_some() && wb.lsp.values().all(|c| c.is_ready()));
        keys(&mut wb, &["End", "Ctrl+Space"]);
        wait_until(&mut wb, "completion list", |wb| wb.completion.as_ref().is_some_and(|c| c.waiting.is_none() && !c.popup.items.is_empty()));
        let labels: Vec<String> = wb.completion.as_ref().unwrap().popup.items.iter().map(|i| i.0.clone()).collect();
        assert_eq!(labels, ["--color", "--columns"]);
        run(&mut wb, json!({"cmd": "type", "text": "lo"}));
        let labels: Vec<String> = wb.completion.as_ref().unwrap().popup.items.iter().map(|i| i.0.clone()).collect();
        assert_eq!(labels, ["--color"]);
        keys(&mut wb, &["Enter"]);
        assert_eq!(wb.windows[0].ed.doc.line(0), "ls --color");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn peek_shows_places_and_the_call_hierarchy() {
        let dir = std::env::temp_dir().join(format!("turbine-peek-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("main.rs");
        std::fs::write(&f, "fn helper() {\n}\nfn main() {\n    helper();\n    other();\n}\nfn other() {\n    helper();\n}\n").unwrap();
        let mut wb = Workbench::new(&[f.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|lang, root| Some(turbine_services::fake::fake_server().map(|rpc| LspClient::with_rpc(rpc, root, lang)))));
        wb.shell.explorer.set_root(dir.clone());
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(120, 36));
        wait_until(&mut wb, "the server", |wb| wb.windows[0].lsp_key.is_some() && wb.lsp.values().all(|c| c.is_ready()));
        // Shift+F12 on "helper": its three places in the box, under the line.
        wb.goto_file(&f, Some(0), 4);
        keys(&mut wb, &["Shift+F12"]);
        wait_until(&mut wb, "the peek", |wb| wb.peek.as_ref().is_some_and(|p| p.items.len() == 3 && p.items.iter().all(|i| !i.label.is_empty())));
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let t = surf.to_text();
        assert!(t.contains("References: helper — 3 places"), "{t}");
        assert!(t.contains("main.rs:4") && t.contains("helper();"), "{t}");
        // Down: the next place, shown at the left; the file's own text.
        keys(&mut wb, &["Down"]);
        let p = wb.peek.as_ref().unwrap();
        assert_eq!((p.sel, p.preview.cursor_line_col().0), (1, 3));
        // Enter: there, the box gone.
        keys(&mut wb, &["Enter"]);
        assert!(wb.peek.is_none());
        assert_eq!(wb.windows.last().unwrap().ed.cursor_line_col(), (3, 4));
        // The callers of helper: main and other, each opened for its own.
        wb.goto_file(&f, Some(0), 4);
        keys(&mut wb, &["Shift+Alt+H"]);
        wait_until(&mut wb, "the callers", |wb| wb.peek.as_ref().is_some_and(|p| p.items.len() == 3));
        let names: Vec<String> = wb.peek.as_ref().unwrap().items.iter().map(|i| format!("{}{}", " ".repeat(i.depth), i.label)).collect();
        assert_eq!(names, ["helper", " main", " other"]);
        keys(&mut wb, &["Down", "Down", "Right"]);
        wait_until(&mut wb, "other's callers", |wb| wb.peek.as_ref().is_some_and(|p| p.items.len() == 4));
        assert_eq!(wb.peek.as_ref().unwrap().items[3].label, "main");
        assert_eq!(wb.peek.as_ref().unwrap().items[3].depth, 2);
        // ⇄: the calls main makes, the other way.
        wb.goto_file(&f, Some(2), 4);
        wb.run_command("go.calls_out");
        wait_until(&mut wb, "main's calls", |wb| wb.peek.as_ref().is_some_and(|p| p.title == "Calls from main" && p.items.len() == 3));
        let names: Vec<&str> = wb.peek.as_ref().unwrap().items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(names, ["main", "helper", "other"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn code_lenses_show_after_their_lines_and_run() {
        let dir = std::env::temp_dir().join(format!("turbine-lens-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("main.rs");
        std::fs::write(&f, "// top\nfn main() {\n}\n").unwrap();
        let mut wb = Workbench::new(&[f.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|lang, root| Some(turbine_services::fake::fake_server().map(|rpc| LspClient::with_rpc(rpc, root, lang)))));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        wait_until(&mut wb, "the server", |wb| wb.windows[0].lsp_key.is_some() && wb.lsp.values().all(|c| c.is_ready()));
        // (The Run at once; the references once filled in.)
        wait_until(&mut wb, "its lenses", |wb| wb.windows[0].ed.lenses.get(&1).is_some_and(|t| t.len() == 2));
        assert_eq!(wb.windows[0].ed.lenses[&1], ["▶ Run", "2 references"]);
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        let t = surf.to_text();
        let row = t.lines().find(|l| l.contains("fn main() {")).unwrap().to_string();
        assert!(row.contains("▶ Run | 2 references"), "{row}");
        // A click on the references: the Search view lists them.
        let y = t.lines().position(|l| l.contains("fn main() {")).unwrap() as i32;
        let x = row.chars().collect::<Vec<_>>().windows(4).position(|w| w.iter().collect::<String>() == "2 re").unwrap() as i32;
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(x + 1, y), mods: Mods::NONE }));
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(x + 1, y), mods: Mods::NONE }));
        wait_until(&mut wb, "the references", |wb| wb.shell.search.query.text.contains("2 references"));
        // The Run: the server's own command (it adds a line).
        wb.windows[0].ed.lens_click = Some((1, 0));
        wait_until(&mut wb, "the command's edit", |wb| wb.windows.iter().any(|w| w.ed.doc.rope.to_string().contains("// applied")));
        // Off: gone.
        wb.setting_set("code_lens", "off");
        assert!(wb.windows[0].ed.lenses.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn snippets_complete_and_tab_through_their_stops() {
        let dir = std::env::temp_dir().join(format!("turbine-snippets-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".vscode")).unwrap();
        let f = dir.join("main.rs");
        std::fs::write(&f, "    fo\n").unwrap();
        // (A project's own snippets, VS Code's format, comments and all.)
        std::fs::write(dir.join(".vscode/my.code-snippets"), "{\n  // mine\n  \"Hello\": {\"prefix\": [\"hi\", \"hey\"], \"body\": [\"println!(\\\"hi ${1:name}\\\");\"], \"scope\": \"rust\"}\n}\n").unwrap();
        let mut wb = Workbench::new(&[f.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.shell.explorer.set_root(dir.clone());
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        wait_until(&mut wb, "its snippets", |wb| wb.snippet_cache.get("rust").is_some_and(|v| v.len() > 3));
        keys(&mut wb, &["End", "Ctrl+Space"]);
        let labels: Vec<String> = wb.completion.as_ref().expect("snippets with no server").popup.items.iter().map(|i| i.0.clone()).collect();
        assert_eq!(labels, ["for"]);
        keys(&mut wb, &["Enter"]);
        assert_eq!(wb.windows[0].ed.doc.rope.to_string(), "    for item in iter {\n        \n    }\n");
        assert_eq!(wb.windows[0].ed.selected_text().as_deref(), Some("item"));
        run(&mut wb, json!({"cmd": "type", "text": "x"}));
        keys(&mut wb, &["Tab"]);
        assert_eq!(wb.windows[0].ed.selected_text().as_deref(), Some("iter"));
        keys(&mut wb, &["Tab"]);
        assert_eq!(wb.windows[0].ed.cursor_line_col(), (1, 8), "at $0");
        // The project's snippet, by either prefix.
        keys(&mut wb, &["Ctrl+End"]);
        run(&mut wb, json!({"cmd": "type", "text": "hey"}));
        keys(&mut wb, &["Ctrl+Space", "Enter"]);
        assert!(wb.windows[0].ed.doc.rope.to_string().ends_with("println!(\"hi name\");"), "{}", wb.windows[0].ed.doc.rope);
        assert_eq!(wb.windows[0].ed.selected_text().as_deref(), Some("name"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn smart_indent_follows_each_languages_indent_query() {
        let dir = std::env::temp_dir().join(format!("turbine-indent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("m.lua");
        std::fs::write(&f, "").unwrap();
        let mut wb = Workbench::new(std::slice::from_ref(&f));
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        wait_until(&mut wb, "its closing words", |wb| !wb.windows[0].ed.outdent_words.is_empty());
        // (Typed as a person types: Enter indents, keys one by one; the
        // language is asked in the background, and answers between keys.)
        let enter = |wb: &mut Workbench| {
            wb.key(KeyEvent::plain(Key::Enter));
            wb.tick(Instant::now());
            wait_until(wb, "the language's answer", |wb| wb.asks.pending == 0);
        };
        for c in "function f()".chars() {
            wb.key(KeyEvent::plain(Key::Char(c)));
        }
        enter(&mut wb);
        for c in "if x then".chars() {
            wb.key(KeyEvent::plain(Key::Char(c)));
        }
        enter(&mut wb);
        for c in "y()".chars() {
            wb.key(KeyEvent::plain(Key::Char(c)));
        }
        enter(&mut wb);
        for c in "end".chars() {
            wb.key(KeyEvent::plain(Key::Char(c)));
        }
        enter(&mut wb);
        for c in "end".chars() {
            wb.key(KeyEvent::plain(Key::Char(c)));
        }
        let text = wb.windows[0].ed.doc.rope.to_string();
        let unit = wb.windows[0].ed.indent_unit();
        assert_eq!(text, format!("function f()\n{u}if x then\n{u}{u}y()\n{u}end\nend", u = unit), "{text:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn language_server_diagnostics_completion_definition_hover() {
        let dir = std::env::temp_dir().join(format!("turbine-lsp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("main.rs");
        std::fs::write(&f, "fn main() {\n    BAD;\n    pr\n}\n").unwrap();
        let mut wb = Workbench::new(&[f.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|lang, root| {
            Some(turbine_services::fake::fake_server().map(|rpc| LspClient::with_rpc(rpc, root, lang)))
        }));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));

        // Diagnostics: the BAD line is marked; F8 goes there and says why.
        wait_until(&mut wb, "diagnostics", |wb| !wb.windows[0].ed.diagnostics.is_empty());
        assert_eq!(wb.windows[0].ed.diagnostics[0].line, 1);
        wb.message = None;
        keys(&mut wb, &["F8"]);
        assert_eq!(wb.windows[0].ed.cursor_line_col(), (1, 4));
        assert!(wb.message.as_ref().unwrap().0.contains("BAD is not allowed"));

        // Completion after "pr": a list of matches; Enter puts one in.
        keys(&mut wb, &["Down", "End", "Ctrl+Space"]);
        wait_until(&mut wb, "completion list", |wb| wb.completion.as_ref().is_some_and(|c| !c.popup.items.is_empty()));
        let labels: Vec<String> = wb.completion.as_ref().unwrap().popup.items.iter().map(|i| i.0.clone()).collect();
        assert!(labels.iter().all(|l| l.starts_with("pr")), "{labels:?}");
        let snap = run(&mut wb, json!({"cmd": "snapshot"}));
        assert!(snap.to_string().contains("\"id\":\"completion\""), "agents see the list");
        run(&mut wb, json!({"cmd": "type", "text": "intl"}));
        let labels: Vec<String> = wb.completion.as_ref().unwrap().popup.items.iter().map(|i| i.0.clone()).collect();
        assert_eq!(labels, vec!["println!"]);
        keys(&mut wb, &["Enter"]);
        assert!(wb.completion.is_none());
        assert_eq!(wb.windows[0].ed.doc.line(2), "    println!");

        // F12 on "main" (line 0) jumps to where it's defined.
        keys(&mut wb, &["Ctrl+Home", "Right", "Right", "Right", "Right"]);
        wb.windows[0].ed.cursor = wb.windows[0].ed.doc.line_byte_to_char(2, 6);
        keys(&mut wb, &["F12"]);
        wait_until(&mut wb, "definition", |wb| wb.windows[0].ed.cursor_line_col() == (2, 4));

        // Ctrl+F1 shows what the server says about the word.
        keys(&mut wb, &["Ctrl+F1"]);
        wait_until(&mut wb, "hover", |wb| wb.dialog.as_ref().is_some_and(|d| d.kind == "hover"));
        let text = wb.dialog.as_ref().unwrap().value("text").unwrap_or_default();
        assert!(text.contains("fake hover: println"), "{text}");
        keys(&mut wb, &["Esc"]);
        // (And the guides' page for it, in front: closed again.)
        assert!(wb.windows.last().is_some_and(|w| w.win.title.starts_with("HELP: Topic: println")));
        wb.run_command("window.close");

        // The mouse resting on code: the server's hover in a tooltip.
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let inner = wb.windows.last().unwrap().win.inner();
        let gutter = wb.windows.last().unwrap().ed.area().x;
        let _ = gutter;
        let line2 = wb.windows.last().unwrap().ed.doc.line(2);
        let col = line2.find("println").unwrap() as i32;
        let area = wb.windows.last().unwrap().ed.area();
        let _ = inner;
        let ed = &wb.windows.last().unwrap().ed;
        let x = (area.x..area.right()).find(|&x| ed.char_at(Point::new(x, area.y + 2)).map(|c| ed.doc.char_to_line_byte(c)) == Some((2, col as usize + 1))).unwrap();
        let at = Point::new(x, area.y + 2);
        wb.event(Event::Mouse(MouseEvent { kind: MouseKind::Moved, pos: at, mods: Mods::NONE }));
        wb.tick(Instant::now() + Duration::from_millis(700));
        let start = Instant::now();
        while !wb.tip.shown.as_ref().is_some_and(|(_, t)| t.contains("fake hover")) {
            wb.tick(Instant::now());
            assert!(start.elapsed() < Duration::from_secs(15), "no hover tooltip: shown {:?}, asked {:?}, looked {}, at {:?}", wb.tip.shown, wb.tip.hover, wb.tip.looked, wb.tip.at);
            std::thread::sleep(Duration::from_millis(5));
        }

        // Shift+Alt+F12 on "println!" (Find All References): its uses, in
        // the Search view; Shift+F12, in Peek's box.
        keys(&mut wb, &["Shift+Alt+F12"]);
        wait_until(&mut wb, "references", |wb| !wb.shell.search.busy() && wb.shell.search.hits.iter().flatten().count() == 1);
        assert!(wb.shell.search.query.text.starts_with("References: println"));
        wb.run_command("view.focus_editor");
        keys(&mut wb, &["Shift+F12"]);
        wait_until(&mut wb, "peek", |wb| wb.peek.is_some());
        assert!(wb.peek.as_ref().unwrap().title.starts_with("References: println"));
        keys(&mut wb, &["Esc"]);
        assert!(wb.peek.is_none());

        // Shift+F2 renames "main" (line 0) everywhere it's used.
        wb.goto_file(&f, Some(0), 3);
        keys(&mut wb, &["Shift+F2"]);
        assert_eq!(wb.dialog.as_ref().map(|d| d.kind.as_str()), Some("rename_symbol"));
        run(&mut wb, json!({"cmd": "type", "text": "start"}));
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "the rename", |wb| wb.windows.iter().any(|w| w.ed.doc.line(0).starts_with("fn start")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn language_server_format_fixes_signatures_hints_symbols() {
        let dir = std::env::temp_dir().join(format!("turbine-lsp2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("main.rs");
        std::fs::write(&f, "fn main() {   \n    let x = Foo;\n    BAD;\n    add(\n}\n").unwrap();
        let mut wb = Workbench::new(&[f.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|lang, root| {
            Some(turbine_services::fake::fake_server().map(|rpc| LspClient::with_rpc(rpc, root, lang)))
        }));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        let ed = |wb: &Workbench| wb.windows.iter().find(|w| w.ed.doc.path.as_ref() == Some(&f)).unwrap().ed.doc.rope.to_string();
        wait_until(&mut wb, "diagnostics", |wb| !wb.windows[0].ed.diagnostics.is_empty());

        // Inlay hints after `let x`; semantic tokens make Foo a type.
        wait_until(&mut wb, "inlay hints", |wb| wb.windows[0].ed.inlays.get(&1).is_some_and(|h| h[0] == (9, ": i32".to_string())));
        wait_until(&mut wb, "semantic tokens", |wb| wb.windows[0].ed.semantic.get(1).is_some_and(|s| s.contains(&(12, 15, turbine_syntax::kind_index("type").unwrap()))));
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        assert!(surf.to_text().contains("let x: i32 = Foo;"), "the hint shows in the line");

        // Format Document: the trailing spaces go, as one undo step.
        keys(&mut wb, &["Ctrl+Shift+I"]);
        wait_until(&mut wb, "formatting", |wb| ed(wb).starts_with("fn main() {\n"));
        keys(&mut wb, &["Ctrl+Z"]);
        assert!(ed(&wb).starts_with("fn main() {   \n"));
        keys(&mut wb, &["Ctrl+Y"]);

        // Ctrl+. on the BAD line: the preferred fix first; Enter applies it.
        wb.goto_file(&f, Some(2), 5);
        keys(&mut wb, &["Ctrl+."]);
        wait_until(&mut wb, "quick fixes", |wb| wb.lspx.menu.is_some());
        let titles: Vec<String> = wb.lspx.menu.as_ref().unwrap().popup.items.iter().map(|i| i.0.clone()).collect();
        assert_eq!(titles, vec!["★ Replace BAD with GOOD", "Add a header", "Apply from the server"]);
        assert!(run(&mut wb, json!({"cmd": "snapshot"})).to_string().contains("\"id\":\"quick_fix\""));
        keys(&mut wb, &["Enter"]);
        assert!(ed(&wb).contains("    GOOD;"), "{}", ed(&wb));
        // One that's resolved first, and one the server applies itself.
        let choose = |wb: &mut Workbench, title: &str| {
            keys(wb, &["Ctrl+."]);
            wait_until(wb, "quick fixes", |wb| wb.lspx.menu.is_some());
            let i = wb.lspx.menu.as_ref().unwrap().popup.items.iter().position(|it| it.0 == title).unwrap();
            for _ in 0..i {
                keys(wb, &["Down"]);
            }
            keys(wb, &["Enter"]);
        };
        choose(&mut wb, "Add a header");
        wait_until(&mut wb, "the resolved action", |wb| ed(wb).starts_with("// header\n"));
        choose(&mut wb, "Apply from the server");
        wait_until(&mut wb, "the server's edit", |wb| ed(wb).ends_with("// applied\n"));

        // Typing ( shows the signature, the parameter by the commas.
        let line = ed(&wb).lines().position(|l| l.contains("add(")).unwrap();
        wb.goto_file(&f, Some(line), 8);
        run(&mut wb, json!({"cmd": "type", "text": "("}));
        wait_until(&mut wb, "signature", |wb| wb.lspx.signature.is_some());
        assert_eq!(wb.lspx.signature.as_ref().unwrap().2.active, Some((4, 10)));
        run(&mut wb, json!({"cmd": "type", "text": "1,"}));
        wait_until(&mut wb, "second parameter", |wb| wb.lspx.signature.as_ref().is_some_and(|s| s.2.active == Some((12, 18))));
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        assert!(surf.to_text().contains("add(a: i32, b: i32) -> i32"));
        run(&mut wb, json!({"cmd": "type", "text": "2)"}));
        assert!(wb.lspx.signature.is_none(), ") closes it");

        // Ctrl+T: the project's symbols; Enter goes there.
        keys(&mut wb, &["Ctrl+T"]);
        run(&mut wb, json!({"cmd": "type", "text": "mai"}));
        wait_until(&mut wb, "workspace symbols", |wb| wb.shell.palette.as_ref().is_some_and(|p| p.pick(0).is_some_and(|p| matches!(p, crate::palette::Pick::Place(..)))));
        keys(&mut wb, &["Enter"]);
        let w = wb.windows.last().unwrap();
        assert_eq!(w.ed.doc.path.as_ref(), Some(&f));
        assert_eq!(w.ed.cursor_line_col(), (1, 3));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_language_server_offers_an_install() {
        let dir = std::env::temp_dir().join(format!("turbine-lsp3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("main.go");
        std::fs::write(&f, "package main\n").unwrap();
        let mut wb = Workbench::new(&[f]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.dispatch(Event::Resize(100, 30));
        wait_until(&mut wb, "no server", |wb| wb.lsp_missing.contains("go"));
        keys(&mut wb, &["F12"]);
        let d = wb.dialog.as_ref().expect("the offer");
        assert!(d.kind.starts_with("install:go\u{1f}"), "{}", d.kind);
        keys(&mut wb, &["Esc"]);
        keys(&mut wb, &["F12"]);
        assert!(wb.dialog.is_none(), "offered once");
        assert!(wb.message.as_ref().unwrap().0.contains("Install Language Server"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn debugger_watches_evaluate_conditions_immediate() {
        let dir = std::env::temp_dir().join(format!("turbine-dbg2-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        let f = dir.join("prog.py");
        std::fs::write(&f, "print(a)\nx = 1\nprint(b)\nprint(c)\nprint(d)\n").unwrap();
        let mut wb = Workbench::new(&[f.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.set_dap_spawner(std::sync::Arc::new(|_, launch, bps| {
            Some(turbine_services::fake::fake_debug_adapter().map(|rpc| DapClient::with_rpc(rpc, launch, bps)))
        }));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        let special = |wb: &Workbench, k: &str| wb.windows.iter().find(|w| w.special == Some(k)).map(|w| w.ed.doc.rope.to_string()).unwrap_or_default();
        let set_bp = |wb: &mut Workbench, line: usize, fields: &[&str]| {
            wb.goto_file(&f, Some(line), 0);
            keys(wb, &["Ctrl+Shift+F8"]);
            assert!(wb.dialog.as_ref().is_some_and(|d| d.kind.starts_with("bp_opts:")));
            for (i, t) in fields.iter().enumerate() {
                if i > 0 {
                    keys(wb, &["Tab"]);
                }
                run(wb, json!({"cmd": "type", "text": t}));
            }
            keys(wb, &["Enter"]);
            assert!(wb.dialog.is_none());
        };
        // Line 2 never stops (its condition); line 3 logs; line 4 stops.
        set_bp(&mut wb, 1, &["line > 9"]);
        set_bp(&mut wb, 2, &["", "", "at line {line}"]);
        set_bp(&mut wb, 3, &["line == 4"]);
        assert_eq!(wb.breakpoints.get(&Workbench::canon(&f)).map(|s| s.len()), Some(3));

        // Watches, before running: not available yet.
        keys(&mut wb, &["Ctrl+F7"]);
        run(&mut wb, json!({"cmd": "type", "text": "text"}));
        keys(&mut wb, &["Enter"]);
        wb.add_watch("nope");
        wb.tick(Instant::now());
        assert!(wb.shell.debug_view.rows.iter().any(|r| r.text == "text: <not available>"));

        keys(&mut wb, &["Ctrl+F9"]);
        wait_until(&mut wb, "the conditional stop", |wb| wb.windows.iter().any(|w| w.ed.exec_line == Some(3)));
        assert!(special(&wb, "output").contains("at line 3\n"), "{}", special(&wb, "output"));
        wait_until(&mut wb, "watches", |wb| special(wb, "debug").contains("text: \"print(c)\"") && special(wb, "debug").contains("nope: <name 'nope' is not defined>"));

        // Ctrl+F4: evaluate, then modify.
        keys(&mut wb, &["Ctrl+F4"]);
        run(&mut wb, json!({"cmd": "type", "text": "line"}));
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "the result", |wb| wb.dialog.as_ref().and_then(|d| d.value("result")).as_deref() == Some("4"));
        let d = wb.dialog.as_mut().unwrap();
        d.set_value("expr", "x");
        d.set_value("value", "42");
        let d = wb.dialog.take().unwrap();
        wb.finish_dialog(d, Some("modify".into()));
        wait_until(&mut wb, "the change", |wb| wb.dialog.as_ref().and_then(|d| d.value("result")).as_deref() == Some("42"));
        keys(&mut wb, &["Esc"]);

        // The Immediate window runs what's typed in the stopped program.
        keys(&mut wb, &["Ctrl+Shift+Y"]);
        assert_eq!(wb.windows.last().unwrap().special, Some("immediate"));
        run(&mut wb, json!({"cmd": "type", "text": "x"}));
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "the answer", |wb| special(wb, "immediate") == "x\n42\n");

        // Delete removes a watch in Run and Debug.
        wb.show_tab(crate::dock::Tab::Debug);
        wb.shell.focus = Focus::View(crate::dock::Tab::Debug);
        wb.shell.debug_view.select(2);
        keys(&mut wb, &["Delete"]);
        assert_eq!(wb.dbx.watches, vec!["text".to_string()]);

        wb.shell.focus = Focus::Editors;
        keys(&mut wb, &["Ctrl+F9"]);
        wait_until(&mut wb, "finish", |wb| wb.debug.is_none());
        // (A check of the file may still be writing __pycache__.)
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn debugger_launch_configurations() {
        let dir = std::env::temp_dir().join(format!("turbine-dbg3-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::create_dir_all(dir.join(".vscode")).unwrap();
        std::fs::write(dir.join("one.py"), "print(one)\n").unwrap();
        std::fs::write(dir.join("two.py"), "print(two)\n").unwrap();
        std::fs::write(
            dir.join(".vscode/launch.json"),
            "{\n  // comments, as VS Code writes them\n  \"configurations\": [\n    {\"name\": \"One\", \"type\": \"debugpy\", \"request\": \"launch\", \"program\": \"${workspaceFolder}/one.py\"},\n    {\"name\": \"Two\", \"type\": \"debugpy\", \"request\": \"launch\", \"program\": \"${workspaceFolder}/two.py\",},\n  ],\n}\n",
        )
        .unwrap();
        let mut wb = Workbench::new(&[dir.join("one.py")]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        let langs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = langs.clone();
        wb.set_dap_spawner(std::sync::Arc::new(move |lang, launch, bps| {
            seen.lock().unwrap().push(lang.to_string());
            Some(turbine_services::fake::fake_debug_adapter().map(|rpc| DapClient::with_rpc(rpc, launch, bps)))
        }));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        wb.run_command("run.debug");
        let d = wb.dialog.as_ref().expect("which configuration");
        assert_eq!(d.title, "Select Debug Configuration");
        keys(&mut wb, &["Down", "Enter"]);
        let special = |wb: &Workbench, k: &str| wb.windows.iter().find(|w| w.special == Some(k)).map(|w| w.ed.doc.rope.to_string()).unwrap_or_default();
        wait_until(&mut wb, "finish", |wb| wb.debug.is_none() && special(wb, "output") == "two\n");
        assert_eq!(*langs.lock().unwrap(), vec!["python".to_string()]);
        // The choice is remembered.
        wb.run_command("run.debug");
        assert!(wb.dialog.is_none());
        wait_until(&mut wb, "again", |wb| wb.debug.is_none() && special(wb, "output") == "two\ntwo\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tree_sitter_folds_selects_and_moves_by_definition() {
        let dir = std::env::temp_dir().join(format!("turbine-ts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("m.rs");
        std::fs::write(&f, "fn a() {\n    let x = (1 + 2);\n}\n\nfn b() {\n    x();\n}\n").unwrap();
        let mut wb = Workbench::new(&[f]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.dispatch(Event::Resize(80, 25));
        wait_until(&mut wb, "structure", |wb| wb.windows[0].ed.structure_version == wb.windows[0].ed.doc.version && !wb.windows[0].ed.structure.folds.is_empty());
        assert_eq!(wb.windows[0].ed.line_comment.as_deref(), Some("//"));
        wb.run_command("view.fold_all");
        let mut surf = Surface::new(80, 25);
        wb.render(&mut surf);
        let t = surf.to_text();
        assert!(t.contains("fn a() { ⋯") && t.contains("fn b() { ⋯") && !t.contains("let x"), "{t}");
        wb.run_command("view.unfold_all");
        keys(&mut wb, &["Alt+PgDn"]);
        assert_eq!(wb.windows[0].ed.cursor_line_col(), (4, 0));
        keys(&mut wb, &["Alt+PgUp"]);
        assert_eq!(wb.windows[0].ed.cursor_line_col(), (0, 0));
        // Shift+Alt+Right grows from `1` out to the parentheses.
        wb.goto_file(&wb.windows[0].ed.doc.path.clone().unwrap(), Some(1), 13);
        keys(&mut wb, &["Shift+Alt+Right", "Shift+Alt+Right"]);
        assert_eq!(wb.windows[0].ed.selected_text().as_deref(), Some("1 + 2"));
        keys(&mut wb, &["Shift+Alt+Right"]);
        assert_eq!(wb.windows[0].ed.selected_text().as_deref(), Some("(1 + 2)"));
        keys(&mut wb, &["Esc", "Ctrl+/"]);
        assert_eq!(wb.windows[0].ed.doc.line(1), "    // let x = (1 + 2);");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn make_compile_and_checks_fill_problems() {
        let dir = std::env::temp_dir().join(format!("turbine-make-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(dir.join("a.c"), "int main() {\n  return x;\n}\n").unwrap();
        std::fs::write(dir.join("Makefile"), "all:\n\t@echo 'a.c:2:10: error: x undeclared'; echo 'a.c:1:5: warning: odd main'; false\n").unwrap();
        std::fs::write(dir.join("bad.sh"), "if true; then\n  echo hi\n").unwrap();
        let mut wb = Workbench::new(&[dir.join("bad.sh")]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.dispatch(Event::Resize(100, 30));
        // A shell file with no language server is checked when opened.
        wait_until(&mut wb, "bash -n", |wb| !wb.windows[0].ed.diagnostics.is_empty());
        assert_eq!(wb.windows[0].ed.diagnostics[0].severity, 1);
        // F9: the project's build; its messages go to Problems.
        keys(&mut wb, &["F9"]);
        wait_until(&mut wb, "the build", |wb| !wb.build_busy() && wb.message.as_ref().is_some_and(|m| m.0.contains("failed")));
        assert!(wb.message.as_ref().unwrap().0.contains("1 errors, 1 warnings"), "{:?}", wb.message);
        let out = wb.windows.iter().find(|w| w.special == Some("output")).unwrap().ed.doc.rope.to_string();
        assert!(out.starts_with("> make") && out.contains("a.c:2:10: error"), "{out}");
        wb.tick(Instant::now());
        let i = wb.shell.problems.rows.iter().position(|r| r.text == "x undeclared").expect("in Problems");
        wb.problem_goto(i);
        let w = wb.windows.last().unwrap();
        assert!(w.ed.doc.path.as_ref().unwrap().ends_with("a.c"));
        assert_eq!(w.ed.cursor_line_col(), (1, 9));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn help_manual_and_its_index() {
        let mut wb = Workbench::new(&[]);
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        keys(&mut wb, &["F1"]);
        assert_eq!(wb.windows.last().unwrap().win.title, "HELP: Turbine");
        // (The Contents / Index / Back row, then the page.)
        wait_until(&mut wb, "rendered", |wb| wb.windows.last().unwrap().ed.doc.line(2) == "Turbine");
        assert!(wb.windows.last().unwrap().ed.doc.line(0).trim_start().starts_with("◄Contents►  ◄Index►  ◄Back►"));
        keys(&mut wb, &["Shift+F1"]);
        let d = wb.dialog.as_mut().expect("the index");
        let items = match d.controls.iter().find_map(|c| match &c.control {
            turbine_ui::dialog::Control::List { items, .. } => Some(items.clone()),
            _ => None,
        }) {
            Some(v) => v,
            None => panic!("no list"),
        };
        let at = items.iter().position(|t| t == "Debugging").unwrap();
        assert!(items.iter().any(|t| t.trim() == "bensh"));
        for _ in 0..at {
            keys(&mut wb, &["Down"]);
        }
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "the heading", |wb| {
            let w = wb.windows.last().unwrap();
            w.ed.doc.line(w.ed.cursor_line_col().0) == "Debugging"
        });
    }

    #[test]
    fn reopen_with_encoding_and_binary_files() {
        let dir = std::env::temp_dir().join(format!("turbine-enc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Latin-1 bytes chardetng may call something else: reopen as CP850.
        std::fs::write(dir.join("a.txt"), b"caf\x82 na\x8bve\n").unwrap();
        std::fs::write(dir.join("b.bin"), [0u8, 1, 2, 3, 0, 9]).unwrap();
        let mut wb = Workbench::new(&[dir.join("a.txt")]);
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        wb.run_command("file.reopen_encoding");
        let d = wb.dialog.as_ref().unwrap();
        assert_eq!(d.title, "Reopen with Encoding");
        let items = match d.controls.iter().find_map(|c| match &c.control {
            turbine_ui::dialog::Control::List { items, .. } => Some(items.clone()),
            _ => None,
        }) {
            Some(v) => v,
            None => panic!("no list"),
        };
        let i = items.iter().position(|t| t.starts_with("CP850")).unwrap();
        let mut d = wb.dialog.take().unwrap();
        for p in &mut d.controls {
            if let turbine_ui::dialog::Control::List { selected, .. } = &mut p.control {
                *selected = i;
            }
        }
        wb.finish_dialog(d, Some("ok".into()));
        assert_eq!(wb.windows[0].ed.doc.line(0), "café naïve");
        assert_eq!(wb.windows[0].ed.doc.encoding.name(), "CP850");
        // A binary file asks; Hex View shows it.
        wb.open_path(&dir.join("b.bin"));
        assert!(wb.dialog.as_ref().unwrap().kind.starts_with("binary:"));
        let d = wb.dialog.take().unwrap();
        wb.finish_dialog(d, Some("hex".into()));
        assert!(wb.windows.last().unwrap().ed.doc.line(0).starts_with("00000000  00 01 02 03"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn untitled_text_guesses_its_language() {
        let mut wb = bench();
        run(&mut wb, json!({"cmd": "type", "text": "def f(x):\n    return x\nimport os\n"}));
        wait_until(&mut wb, "python", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("python"));
        // Chosen by hand, it stays.
        wb.run_command("edit.language");
        let mut d = wb.dialog.take().unwrap();
        let items = match d.controls.iter().find_map(|c| match &c.control {
            turbine_ui::dialog::Control::List { items, .. } => Some(items.clone()),
            _ => None,
        }) {
            Some(v) => v,
            None => panic!(),
        };
        let i = items.iter().position(|t| t == "bensh").unwrap();
        for p in &mut d.controls {
            if let turbine_ui::dialog::Control::List { selected, .. } = &mut p.control {
                *selected = i;
            }
        }
        wb.finish_dialog(d, Some("ok".into()));
        wait_until(&mut wb, "bensh", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("bensh"));
        run(&mut wb, json!({"cmd": "type", "text": "print(1)\n"}));
        wb.tick(Instant::now());
        assert_eq!(wb.windows.last().unwrap().lang.as_deref(), Some("bensh"));
    }

    #[test]
    fn markdown_preview_follows_its_file() {
        let dir = std::env::temp_dir().join(format!("turbine-md-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("r.md"), "# Read me\n\n- one\n").unwrap();
        let mut wb = Workbench::new(&[dir.join("r.md")]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(120, 30));
        wait_until(&mut wb, "markdown", |wb| wb.windows[0].lang.as_deref() == Some("markdown"));
        keys(&mut wb, &["Ctrl+Shift+V"]);
        let pv = wb.windows.last().unwrap().win.id;
        assert_eq!(wb.windows.last().unwrap().special, Some("preview"));
        let text = |wb: &Workbench| wb.windows.iter().find(|w| w.win.id == pv).unwrap().ed.doc.rope.to_string();
        wait_until(&mut wb, "rendered", |wb| text(wb).starts_with("Read me\n") && text(wb).contains("■ one"));
        // Typing in the file changes the preview a moment later.
        let src = wb.windows.iter().position(|w| w.special.is_none()).unwrap();
        let w = wb.windows.remove(src);
        wb.windows.push(w);
        keys(&mut wb, &["Ctrl+End"]);
        run(&mut wb, json!({"cmd": "type", "text": "- two\n"}));
        wait_until(&mut wb, "followed", |wb| text(wb).contains("■ two"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn git_changes_history_and_patches_like_delta() {
        let dir = std::env::temp_dir().join(format!("turbine-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sh = |c: &str| assert!(std::process::Command::new("sh").arg("-c").arg(c).current_dir(&dir).status().unwrap().success(), "{c}");
        sh("git init -q && git config user.email t@t && git config user.name T");
        std::fs::write(dir.join("m.py"), "def f():\n    return 1\n\nprint(f())\n").unwrap();
        sh("git add . && git commit -qm 'First commit'");
        std::fs::write(dir.join("m.py"), "def f():\n    return 2\n\nprint(f())\n").unwrap();
        let mut wb = Workbench::new(&[dir.join("m.py")]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(120, 30));
        wb.run_command("git.diff_file");
        let page = |wb: &Workbench| wb.windows.last().unwrap().ed.doc.rope.to_string();
        wait_until(&mut wb, "the diff", |wb| page(wb).contains("-    return 1"));
        let w = wb.windows.last().unwrap();
        let del = (0..w.ed.doc.len_lines()).find(|&l| w.ed.doc.line(l).ends_with("-    return 1")).unwrap();
        assert_eq!((w.ed.line_bg[del], w.ed.line_bg[del + 1]), (2, 1));
        // n goes to the change; Enter to the file at that line.
        keys(&mut wb, &["Ctrl+Home", "n"]);
        assert_eq!(wb.windows.last().unwrap().ed.cursor_line_col().0, del);
        keys(&mut wb, &["Down", "Enter"]);
        assert!(wb.windows.last().unwrap().ed.doc.path.as_ref().unwrap().ends_with("m.py"));
        assert_eq!(wb.windows.last().unwrap().ed.cursor_line_col().0, 1);
        // s: side by side.
        wb.run_command("git.diff_all");
        wait_until(&mut wb, "all changes", |wb| page(wb).contains("return 2"));
        keys(&mut wb, &["s"]);
        wait_until(&mut wb, "side by side", |wb| page(wb).lines().any(|l| l.contains("return 1") && l.contains("return 2")));
        // History, then the commit.
        wb.run_command("git.log");
        wait_until(&mut wb, "history", |wb| page(wb).contains("First commit"));
        keys(&mut wb, &["Ctrl+Home", "Enter"]);
        wait_until(&mut wb, "the commit", |wb| page(wb).contains("+    return 1") && page(wb).starts_with("commit "));
        // A patch file, rendered with Ctrl+Shift+V.
        sh("git diff > change.patch");
        wb.open_path(&dir.join("change.patch"));
        wait_until(&mut wb, "diff language", |wb| wb.windows.last().unwrap().lang.as_deref() == Some("diff"));
        keys(&mut wb, &["Ctrl+Shift+V"]);
        wait_until(&mut wb, "the patch", |wb| wb.windows.last().unwrap().special == Some("preview") && wb.windows.last().unwrap().ed.line_bg.contains(&2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn debugging_a_bensh_script() {
        // (Needs a bensh with --dap.)
        let has = std::process::Command::new("bensh").arg("--help").output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("--dap"));
        if !has {
            eprintln!("skipped: no bensh --dap");
            return;
        }
        let dir = std::env::temp_dir().join(format!("turbine-tsh-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        let f = dir.join("s.tsh");
        std::fs::write(&f, "total = 0\ndef add a b\n    c = $a + $b\n    return $c\nfor i in [1 2 3]\n    total = add $total $i\n    print \"total $total\"\necho done\n").unwrap();
        let mut wb = Workbench::new(&[f.clone()]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        let special = |wb: &Workbench, k: &str| wb.windows.iter().find(|w| w.special == Some(k)).map(|w| w.ed.doc.rope.to_string()).unwrap_or_default();
        wait_until(&mut wb, "bensh", |wb| wb.windows[0].lang.as_deref() == Some("bensh"));
        // A breakpoint in add, only when a is 1.
        wb.goto_file(&f, Some(2), 0);
        keys(&mut wb, &["Ctrl+Shift+F8"]);
        run(&mut wb, json!({"cmd": "type", "text": "a == 1"}));
        keys(&mut wb, &["Enter"]);
        keys(&mut wb, &["Ctrl+F9"]);
        let start = Instant::now();
        while !wb.windows.iter().any(|w| w.ed.exec_line == Some(2)) {
            wb.tick(Instant::now());
            assert!(start.elapsed() < Duration::from_secs(20), "no stop: {}", special(&wb, "output"));
            std::thread::sleep(Duration::from_millis(10));
        }
        wait_until(&mut wb, "variables", |wb| special(wb, "debug").contains("a: int = 1"));
        // The Immediate window: tessh's own syntax works there.
        wb.add_watch("a + b");
        wait_until(&mut wb, "the watch", |wb| special(wb, "debug").contains("a + b: 3"));
        keys(&mut wb, &["F8"]);
        wait_until(&mut wb, "step", |wb| wb.windows.iter().any(|w| w.ed.exec_line == Some(3)));
        keys(&mut wb, &["Ctrl+F9"]);
        let start = Instant::now();
        while wb.debug.is_some() {
            wb.tick(Instant::now());
            assert!(start.elapsed() < Duration::from_secs(20), "didn't finish");
            std::thread::sleep(Duration::from_millis(10));
        }
        let out = special(&wb, "output");
        assert!(out.contains("total 1\n") && out.contains("total 6\n") && out.contains("done\n"), "{out}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recent_files_and_back_and_forward() {
        let dir = std::env::temp_dir().join(format!("turbine-nav-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        std::fs::write(dir.join("b.txt"), "x\ny\n").unwrap();
        let mut wb = Workbench::new(&[dir.join("a.txt")]);
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        keys(&mut wb, &["Down", "Down"]);
        wb.goto_file(&dir.join("b.txt"), Some(1), 0);
        keys(&mut wb, &["Alt+Left"]);
        let w = wb.windows.last().unwrap();
        assert!(w.ed.doc.path.as_ref().unwrap().ends_with("a.txt"));
        assert_eq!(w.ed.cursor_line_col().0, 2);
        keys(&mut wb, &["Alt+Right"]);
        assert!(wb.windows.last().unwrap().ed.doc.path.as_ref().unwrap().ends_with("b.txt"));
        wb.run_command("file.recent");
        let d = wb.dialog.as_ref().unwrap();
        assert!(d.value("file").unwrap().ends_with("a.txt") || d.value("file").unwrap().ends_with("b.txt"));
        keys(&mut wb, &["Esc"]);
        wb.run_command("tools.calculator");
        run(&mut wb, json!({"cmd": "type", "text": "6*7"}));
        keys(&mut wb, &["Enter"]);
        assert_eq!(wb.dialog.as_ref().unwrap().value("result").as_deref(), Some("42  0x2A  0b101010"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn explorer_clicks_preview_files_like_vscode() {
        let dir = std::env::temp_dir().join(format!("turbine-preview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notes.md"), "# Notes\n").unwrap();
        std::fs::write(dir.join("other.txt"), "other\n").unwrap();
        let dir = std::fs::canonicalize(&dir).unwrap();
        let mut wb = Workbench::new(&[dir.clone()]);
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(120, 36));
        let rows = |wb: &Workbench, name: &str| wb.shell.explorer.list.rows.iter().position(|r| r.text.ends_with(name)).unwrap();
        wb.tick(Instant::now());
        let click = |wb: &mut Workbench, i: usize| {
            let a = wb.shell.explorer.list.area;
            let y = a.y + (i - wb.shell.explorer.list.scroll) as i32;
            let p = Point::new(a.x + 3, y);
            wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: p, mods: Mods::NONE }));
            wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: p, mods: Mods::NONE }));
        };
        wait_until(&mut wb, "files listed", |wb| wb.shell.explorer.list.rows.iter().any(|r| r.text.ends_with("notes.md")));
        let i = rows(&wb, "notes.md");
        click(&mut wb, i);
        let pv = wb.shell.preview_tab.expect("a preview tab");
        // (The untouched empty window gives way to it.)
        let n0 = wb.windows.len() - 1;
        // Another file replaces it.
        let j = rows(&wb, "other.txt");
        std::thread::sleep(Duration::from_millis(600));
        click(&mut wb, j);
        assert_eq!(wb.windows.len(), n0 + 1, "the preview was replaced");
        assert!(wb.windows.iter().all(|w| w.win.id != pv));
        assert!(wb.windows.iter().any(|w| w.ed.doc.path.as_ref().is_some_and(|p| p.ends_with("other.txt"))));
        // Editing keeps it; the next click opens a new tab.
        wb.goto_file(&dir.join("other.txt"), Some(0), 0);
        run(&mut wb, json!({"cmd": "type", "text": "x"}));
        wb.tick(Instant::now());
        assert!(wb.shell.preview_tab.is_none());
        std::thread::sleep(Duration::from_millis(600));
        let i = rows(&wb, "notes.md");
        click(&mut wb, i);
        assert_eq!(wb.windows.len(), n0 + 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn explorer_arrow_keys_preview_files_and_keep_focus() {
        let dir = std::env::temp_dir().join(format!("turbine-key-preview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "alpha\n").unwrap();
        std::fs::write(dir.join("b.txt"), "beta\n").unwrap();
        std::fs::write(dir.join("c.txt"), "gamma\n").unwrap();
        let dir = std::fs::canonicalize(&dir).unwrap();
        let mut wb = Workbench::new(&[dir.clone()]);
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(120, 36));
        wait_until(&mut wb, "files listed", |wb| wb.shell.explorer.list.rows.iter().any(|r| r.text.ends_with("c.txt")));
        keys(&mut wb, &["Ctrl+Shift+E"]);
        assert_eq!(wb.shell.focus, Focus::View(crate::dock::Tab::Explorer));
        // Arrow down to a.txt: opens in the preview tab while keeping Explorer focus.
        let a_row = wb.shell.explorer.list.rows.iter().position(|r| r.text.ends_with("a.txt")).unwrap();
        wb.shell.explorer.list.selected = a_row.saturating_sub(1);
        keys(&mut wb, &["Down"]);
        assert_eq!(title(&wb), "a.txt");
        assert!(wb.shell.preview_tab.is_some());
        assert_eq!(wb.shell.focus, Focus::View(crate::dock::Tab::Explorer));
        let pv = wb.shell.preview_tab.unwrap();
        // Arrow down to b.txt: replaces the preview tab and keeps Explorer focus.
        keys(&mut wb, &["Down"]);
        assert_eq!(title(&wb), "b.txt");
        assert!(wb.windows.iter().all(|w| w.win.id != pv));
        assert_eq!(wb.shell.focus, Focus::View(crate::dock::Tab::Explorer));
        // Enter promotes the preview tab and moves focus to the editor.
        keys(&mut wb, &["Enter"]);
        assert_eq!(title(&wb), "b.txt");
        assert!(wb.shell.preview_tab.is_none());
        assert_eq!(wb.shell.focus, Focus::Editors);
        // Back to Explorer: arrowing over an already-open file (b.txt) brings it to front without stealing Explorer focus.
        keys(&mut wb, &["Ctrl+Shift+E"]);
        keys(&mut wb, &["Down"]);
        assert_eq!(title(&wb), "c.txt");
        assert_eq!(wb.shell.focus, Focus::View(crate::dock::Tab::Explorer));
        keys(&mut wb, &["Up"]);
        assert_eq!(title(&wb), "b.txt");
        assert_eq!(wb.shell.focus, Focus::View(crate::dock::Tab::Explorer));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn explorer_menu_has_open_and_open_with_runs_command() {
        let (dir, mut wb) = project("openwith");
        wait_until(&mut wb, "files listed", |wb| wb.shell.explorer.list.rows.iter().any(|r| r.text == "notes.md"));
        let row = wb.shell.explorer.list.rows.iter().position(|r| r.text == "notes.md").unwrap();
        wb.open_ex_menu(row, Point::new(5, 5));
        let actions = wb.ex.menu.as_ref().unwrap().actions.clone();
        assert!(actions.contains(&"open_external"));
        assert!(actions.contains(&"open_with"));
        wb.ex.menu = None;
        // Open With... dialog runs a custom command with the file's path.
        let out = dir.join("opened.txt");
        wb.ex_command("open_with", row);
        let d = wb.dialog.as_ref().expect("open_with dialog");
        assert!(d.kind.starts_with("open_with:"));
        let cmd = format!("sh -c 'printf %s \"$1\" > {}' _ %f", out.display());
        run(&mut wb, json!({"cmd": "type", "text": cmd}));
        keys(&mut wb, &["Enter"]);
        assert!(wb.dialog.is_none());
        let target = std::fs::canonicalize(dir.join("notes.md")).unwrap();
        wait_until(&mut wb, "command ran", |_| std::fs::read_to_string(&out).ok().as_deref() == Some(target.to_string_lossy().as_ref()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn goto_definition_falls_back_to_workspace_definitions() {
        let dir = std::env::temp_dir().join(format!("turbine-def-fallback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pkgs")).unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
        std::fs::write(dir.join("pkgs/chatgpt.tsh"), "def recipe {fetch_latest deb_app} = rec\n  name = chatgpt\n  build = deb_app name=chatgpt\n").unwrap();
        std::fs::write(dir.join("lib/eval-driver.tsh"), "def deb_app name=None exec_rel=None\n  return \"\"\n").unwrap();
        std::fs::write(dir.join("src/eval.rs"), "const EVAL: &str = include_str!(\"../lib/eval-driver.tsh\");\n").unwrap();
        std::fs::write(dir.join("lib/types.pyi"), "def deb_app(name: str = \"\") -> str: ...\n").unwrap();
        let dir = std::fs::canonicalize(&dir).unwrap();
        let mut wb = Workbench::new(&[dir.clone()]);
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(120, 36));
        wb.open_path(&dir.join("pkgs/chatgpt.tsh"));
        // Place cursor on `deb_app` on line 3 (`  build = deb_app name=chatgpt`).
        let w = wb.windows.last_mut().unwrap();
        w.ed.cursor = w.ed.doc.line_byte_to_char(2, 11);
        wb.run_command("go.definition");
        wait_until(&mut wb, "jumped to lib/eval-driver.tsh", |wb| {
            wb.windows.last().and_then(|w| w.ed.doc.path.as_ref()).is_some_and(|p| p.ends_with("lib/eval-driver.tsh"))
        });
        let w = wb.windows.last().unwrap();
        assert_eq!(w.ed.cursor_line_col(), (0, 4));
        // Also verify F12 / go.definition on include_str!("../lib/eval-driver.tsh") in src/eval.rs.
        wb.open_path(&dir.join("src/eval.rs"));
        let w = wb.windows.last_mut().unwrap();
        w.ed.cursor = w.ed.doc.line_byte_to_char(0, 40);
        wb.run_command("go.definition");
        wait_until(&mut wb, "jumped from include_str! to lib/eval-driver.tsh", |wb| {
            wb.windows.last().and_then(|w| w.ed.doc.path.as_ref()).is_some_and(|p| p.ends_with("lib/eval-driver.tsh"))
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resizing_keeps_the_explorer_still() {
        let dir = std::env::temp_dir().join(format!("turbine-bounce-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..80 {
            std::fs::write(dir.join(format!("f{i:02}.txt")), "x").unwrap();
        }
        let dir = std::fs::canonicalize(&dir).unwrap();
        let mut wb = Workbench::new(&[dir.clone()]);
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(120, 36));
        wait_until(&mut wb, "listed", |wb| wb.shell.explorer.list.rows.len() > 70);
        wb.shell.explorer.list.select(40);
        let mut surf = Surface::new(120, 36);
        wb.render(&mut surf);
        let first = |wb: &Workbench| (wb.shell.explorer.list.scroll, wb.shell.explorer.list.selected);
        let before = first(&wb);
        // Dragging the side bar's edge a column at a time.
        let l = wb.layout();
        let edge = l.left.unwrap().right() - 1;
        let y = 10;
        let mut seen = vec![];
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(edge, y), mods: Mods::NONE }));
        for dx in 1..12 {
            wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Drag(Button::Left), pos: Point::new(edge + dx, y), mods: Mods::NONE }));
            wb.render(&mut surf);
            seen.push((wb.layout().left.unwrap().w, first(&wb), surf.to_text().lines().nth(3).unwrap_or("").chars().take(40).collect::<String>()));
        }
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(edge + 11, y), mods: Mods::NONE }));
        // Resizing the whole window.
        for w in (90..120).rev().step_by(3) {
            wb.dispatch(Event::Resize(w, 36));
            wb.render(&mut surf);
            seen.push((wb.layout().left.unwrap().w, first(&wb), surf.to_text().lines().nth(3).unwrap_or("").chars().take(40).collect::<String>()));
        }
        let widths: Vec<i32> = seen[..11].iter().map(|s| s.0).collect();
        assert!(widths.windows(2).all(|w| w[1] >= w[0]), "the edge followed the pointer: {widths:?}");
        assert!(seen.iter().all(|s| s.1 == before), "the list stayed put: {before:?} {seen:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tab_menu_closes_others_pins_and_reopens() {
        let dir = std::env::temp_dir().join(format!("turbine-tabmenu-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files: Vec<PathBuf> = (0..4).map(|i| {
            let p = dir.join(format!("f{i}.txt"));
            std::fs::write(&p, "x\ny\n").unwrap();
            p
        }).collect();
        let mut wb = Workbench::new(&files);
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(120, 30));
        let mut surf = Surface::new(120, 30);
        wb.render(&mut surf);
        let open = |wb: &Workbench| -> Vec<String> {
            let mut v: Vec<String> = wb.windows.iter().filter_map(|w| w.ed.doc.path.as_ref()).map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
            v.sort();
            v
        };
        let tab = |wb: &Workbench, name: &str| -> (u32, Rect) {
            let id = wb.windows.iter().find(|w| w.ed.doc.path.as_ref().is_some_and(|p| p.ends_with(name))).unwrap().win.id;
            (id, wb.shell.editor_tab_rects.iter().find(|t| t.0 == id).unwrap().1)
        };
        // Pin f0; right-click f1: Close Others leaves f1 and the pinned f0.
        let (f0, _) = tab(&wb, "f0.txt");
        wb.tab_target = Some(f0);
        wb.run_command("tab.pin");
        let (_, r1) = tab(&wb, "f1.txt");
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Right), pos: Point::new(r1.x + 1, r1.y), mods: Mods::NONE }));
        let cmds = wb.ed_menu.as_ref().map(|m| m.2.clone()).expect("the tab's menu");
        assert!(cmds.contains(&"tab.close_others") && cmds.contains(&"tab.pin"), "{cmds:?}");
        let i = cmds.iter().position(|c| *c == "tab.close_others").unwrap();
        let r = wb.ed_menu.as_ref().unwrap().0.item_rect(i).unwrap();
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(r.x + 1, r.y), mods: Mods::NONE }));
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Up(Button::Left), pos: Point::new(r.x + 1, r.y), mods: Mods::NONE }));
        assert_eq!(open(&wb), vec!["f0.txt", "f1.txt"]);
        // (The pinned tab leads, a pin for its ×.)
        wb.render(&mut surf);
        assert_eq!(wb.group_windows(wb.groups.active)[0], f0);
        // Reopen Closed Editor brings back the last closed.
        keys(&mut wb, &["Ctrl+Shift+T"]);
        assert_eq!(open(&wb).len(), 3);
        // Middle-click closes; Ctrl+PgDn goes round the tabs.
        wb.render(&mut surf);
        let (_, r1) = tab(&wb, "f1.txt");
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Middle), pos: Point::new(r1.x + 1, r1.y), mods: Mods::NONE }));
        assert!(!open(&wb).contains(&"f1.txt".to_string()));
        let before = wb.windows[wb.editor_index().unwrap()].win.id;
        keys(&mut wb, &["Ctrl+PgDn"]);
        assert_ne!(wb.windows[wb.editor_index().unwrap()].win.id, before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn go_to_changes_last_edit_and_all_breakpoints() {
        let dir = std::env::temp_dir().join(format!("turbine-gochg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.txt");
        std::fs::write(&f, "one\ntwo\nthree\nfour\nfive\nsix\n").unwrap();
        let mut wb = Workbench::new(std::slice::from_ref(&f));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        let i = wb.editor_index().unwrap();
        // (Lines 2 and 5 changed since the last commit.)
        wb.windows[i].ed.git_marks = vec![0, 2, 0, 0, 1, 0, 0];
        wb.run_command("go.next_change");
        assert_eq!(wb.windows[i].ed.cursor_line_col().0, 1);
        wb.run_command("go.next_change");
        assert_eq!(wb.windows[i].ed.cursor_line_col().0, 4);
        wb.run_command("go.next_change");
        assert_eq!(wb.windows[i].ed.cursor_line_col().0, 1, "around to the first");
        wb.run_command("go.prev_change");
        assert_eq!(wb.windows[i].ed.cursor_line_col().0, 4);
        // An edit on line 5, the cursor taken away: Last Edit Location.
        wb.tick(Instant::now());
        keys(&mut wb, &["End", "x"]);
        wb.tick(Instant::now());
        keys(&mut wb, &["Ctrl+Home"]);
        wb.run_command("go.last_edit");
        assert_eq!(wb.windows[wb.editor_index().unwrap()].ed.cursor_line_col().0, 4);
        // All breakpoints: disabled aside, enabled back, removed.
        wb.run_command("run.breakpoint");
        assert_eq!(wb.breakpoints.values().map(|s| s.len()).sum::<usize>(), 1);
        wb.run_command("run.disable_breakpoints");
        assert!(wb.breakpoints.is_empty() && !wb.disabled_breakpoints.is_empty());
        wb.run_command("run.enable_breakpoints");
        assert_eq!(wb.breakpoints.values().map(|s| s.len()).sum::<usize>(), 1);
        wb.run_command("run.remove_breakpoints");
        assert!(wb.breakpoints.is_empty() && wb.disabled_breakpoints.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn too_many_tabs_overflow_into_a_list() {
        let dir = std::env::temp_dir().join(format!("turbine-tabs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files: Vec<PathBuf> = (0..14).map(|i| {
            let p = dir.join(format!("file_number_{i:02}.txt"));
            std::fs::write(&p, "x").unwrap();
            p
        }).collect();
        let mut wb = Workbench::new(&files);
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        let (r, n, _) = *wb.shell.tab_more.first().expect("an overflow button");
        assert!(n > 0);
        // The front editor's tab stays in view.
        let front = wb.windows[wb.editor_index().unwrap()].win.id;
        assert!(wb.shell.editor_tab_rects.iter().any(|t| t.0 == front));
        assert!(surf.to_text().contains(&format!("▼ {n}")));
        wb.dispatch(Event::Mouse(MouseEvent { kind: MouseKind::Down(Button::Left), pos: Point::new(r.x, r.y), mods: Mods::NONE }));
        assert!(wb.shell.tab_menu.is_some());
        // (It lists only the tabs that didn't fit.)
        assert_eq!(wb.shell.tab_menu.as_ref().unwrap().1.len(), n);
        keys(&mut wb, &["Home", "Enter"]);
        assert!(wb.shell.tab_menu.is_none());
        let w = &wb.windows[wb.editor_index().unwrap()];
        assert!(w.ed.doc.path.as_ref().unwrap().ends_with("file_number_00.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pictures_open_in_a_viewer_fitted_to_it() {
        let dir = std::env::temp_dir().join(format!("turbine-img-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("wide.png");
        image::RgbImage::new(400, 100).save(&p).unwrap();
        let mut wb = Workbench::new(&[]);
        wb.driver.cps = 0.0;
        wb.set_images_inline(true);
        wb.dispatch(Event::Resize(100, 30));
        wb.open_path(&p);
        assert_eq!(wb.windows.last().unwrap().special, Some("image"));
        wait_until(&mut wb, "its size", |wb| wb.viewers.values().any(|v| v.dims == Some((400, 100))));
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);
        let Picture { rect: r, path, .. } = surf.images.first().cloned().expect("a picture placed");
        assert_eq!(path, p);
        // 4:1 with cells twice as tall as wide: twice as many columns as rows... times 4.
        assert!((r.w as f64 / r.h as f64 - 8.0).abs() < 1.0, "{r:?}");
        assert!(surf.to_text().contains("400 × 100"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn debugger_breakpoint_step_continue_output() {
        let dir = std::env::temp_dir().join(format!("turbine-dbg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("prog.py");
        std::fs::write(&f, "print(a)\nx = 1\nprint(b)\nprint(c)\n").unwrap();
        let mut wb = Workbench::new(&[f]);
        wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
        wb.set_dap_spawner(std::sync::Arc::new(|_, launch, bps| {
            Some(turbine_services::fake::fake_debug_adapter().map(|rpc| DapClient::with_rpc(rpc, launch, bps)))
        }));
        wb.driver.cps = 0.0;
        wb.dispatch(Event::Resize(100, 30));
        let code = |wb: &Workbench| wb.windows.iter().position(|w| w.special.is_none()).unwrap();
        let special = |wb: &Workbench, k: &str| wb.windows.iter().find(|w| w.special == Some(k)).map(|w| w.ed.doc.rope.to_string()).unwrap_or_default();

        keys(&mut wb, &["Down", "Down", "Ctrl+F8"]);
        wb.tick(Instant::now());
        assert_eq!(wb.windows[code(&wb)].ed.breakpoints, vec![2]);

        keys(&mut wb, &["Ctrl+F9"]);
        wait_until(&mut wb, "stop at the breakpoint", |wb| wb.windows.iter().any(|w| w.ed.exec_line == Some(2)));
        wait_until(&mut wb, "variables", |wb| special(wb, "debug").contains("line: int = 3"));
        assert_eq!(special(&wb, "output"), "a\n");
        // The bar colours: exec line wins over the breakpoint's red.
        let mut surf = Surface::new(100, 30);
        wb.render(&mut surf);

        keys(&mut wb, &["F8"]);
        wait_until(&mut wb, "step", |wb| wb.windows.iter().any(|w| w.ed.exec_line == Some(3)));
        assert_eq!(special(&wb, "output"), "a\nb\n");

        keys(&mut wb, &["Ctrl+F9"]);
        wait_until(&mut wb, "finish", |wb| wb.debug.is_none());
        assert_eq!(special(&wb, "output"), "a\nb\nc\n");
        assert!(wb.windows.iter().all(|w| w.ed.exec_line.is_none()));
        // F8 means "next problem" again when not debugging.
        keys(&mut wb, &["F8"]);
        assert!(wb.debug.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn help_windows_are_read_only_markdown_and_the_index_lists_guides() {
        let mut wb = bench();
        wb.show_help("Test Guide", "# Title\n\nSome `code` here, [a link](#title).\n");
        assert_eq!(wb.windows.last().unwrap().win.title, "HELP: Test Guide");
        wait_until(&mut wb, "rendered", |wb| wb.windows.last().unwrap().ed.doc.line(2) == "Title" && !wb.windows.last().unwrap().ed.highlights.is_empty());
        assert_eq!(wb.windows.last().unwrap().ed.doc.line(4), "Some code here, ◄a link►.");
        assert!(wb.windows.last().unwrap().ed.help_look);
        run(&mut wb, json!({"cmd": "type", "text": "xyz"}));
        assert!(wb.windows.last().unwrap().ed.doc.line(2) == "Title", "typing doesn't change help");
        // Enter on the link goes to its heading.
        let w = wb.windows.last_mut().unwrap();
        w.ed.cursor = w.ed.doc.rope.line_to_char(4) + "Some code here, ◄a l".len();
        keys(&mut wb, &["Enter"]);
        assert_eq!(wb.windows.last().unwrap().ed.cursor_line_col().0, 2);
        // Alt+F1 goes back.
        keys(&mut wb, &["Alt+F1"]);
        assert_eq!(wb.windows.last().unwrap().ed.cursor_line_col().0, 4);
        wb.run_command("help.guides");
        let d = wb.dialog.as_ref().expect("guide index");
        assert!(d.kind.starts_with("guides:"));
        assert!(d.kind.contains("rust") && d.kind.contains("python"));
    }

    /// A pretend model server: streamed chat, and Ollama-style FIM.
    fn fake_model_server() -> String {
        use std::io::{BufRead, BufReader, Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        std::thread::spawn(move || {
            for conn in l.incoming().flatten() {
                let mut r = BufReader::new(conn.try_clone().unwrap());
                let mut first = String::new();
                r.read_line(&mut first).unwrap();
                let mut len = 0;
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0; len];
                r.read_exact(&mut body).unwrap();
                let mut w = conn;
                let req: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                if first.contains("/v1/chat/completions") && req["stream"] == false {
                    // (A turn of the chat, which can use the IDE's tools.)
                    let out = json!({"choices": [{"message": {"role": "assistant", "content": "Hello <think>hmm</think>world"}}]}).to_string();
                    let _ = write!(w, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
                } else if first.contains("/v1/chat/completions") {
                    let chunk = |t: &str| format!("data: {}\n\n", json!({"choices": [{"delta": {"content": t}}]}));
                    let out = format!("{}{}{}data: [DONE]\n\n", chunk("Hello"), chunk(" <think>hmm</think>"), chunk("world"));
                    let _ = write!(w, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
                } else {
                    let out = json!({"response": "println!(\"hi\");\n"}).to_string();
                    let _ = write!(w, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
                }
            }
        });
        addr
    }

    #[test]
    fn ai_chat_streams_and_tab_completion_ghosts() {
        let addr = fake_model_server();
        let mut wb = bench();
        wb.set_ai(Ai::with_models(vec![ai::Model {
            provider: "ollama-test".into(),
            name: "test-model".into(),
            base: format!("http://{addr}/v1"),
            key: None,
            loaded: true,
            fim: true,
            chat: true,
            ..Default::default()
        }]));
        // Chat: the answer comes into the AI Chat window, thinking left out
        // (the AI could also have worked the IDE with its tools).
        wb.ask("what does this do?");
        wait_until(&mut wb, "chat answer", |wb| wb.agent.is_none() && !wb.chat_history.is_empty());
        let chat = wb.windows.iter().find(|w| w.special == Some("chat")).unwrap().ed.doc.rope.to_string();
        assert!(chat.contains("## You\n\nwhat does this do?"), "{chat}");
        assert!(wb.windows.last().unwrap().special.is_none(), "the chat window doesn't take focus");
        assert!(chat.contains("Hello world"), "{chat}");
        assert_eq!(wb.chat_history.last().unwrap().content, "Hello world");

        // Tab completion: a person types, pauses, and a ghost appears; a tap
        // of Left Shift takes it (Tab is the language server's).
        let ed = wb.windows.iter().position(|w| w.special.is_none()).unwrap();
        let w = wb.windows.remove(ed);
        wb.windows.push(w);
        // (Enough code before the cursor for the model to go on.)
        for c in "fn greet(name: &str) { let n = 1; ".chars() {
            wb.key(KeyEvent::plain(Key::Char(c)));
        }
        wait_until(&mut wb, "ghost text", |wb| wb.windows.last().unwrap().ed.ghost.is_some());
        assert_eq!(wb.windows.last().unwrap().ed.ghost.as_deref(), Some("println!(\"hi\");"));
        wb.event(Event::ModKey(turbine_ui::ModKey::LeftShift, true));
        wb.event(Event::ModKey(turbine_ui::ModKey::LeftShift, false));
        // (The brace closed itself as it was typed.)
        assert_eq!(wb.windows.last().unwrap().ed.doc.line(0), "fn greet(name: &str) { let n = 1; println!(\"hi\");}");
    }

    #[test]
    fn ctrl_k_rewrites_the_line_and_esc_puts_it_back() {
        let addr = fake_model_server();
        let mut wb = bench();
        wb.set_ai(Ai::with_models(vec![ai::Model {
            provider: "ollama-test".into(),
            name: "test-model".into(),
            base: format!("http://{addr}/v1"),
            key: None,
            loaded: true,
            fim: false,
            chat: true,
            ..Default::default()
        }]));
        wb.tab_complete = false;
        run(&mut wb, json!({"cmd": "type", "text": "let x = 1;\nkeep"}));
        // (Ctrl+K waits for a chord's next key: typing is no chord, so the
        // prompt opens with what's typed in it.)
        keys(&mut wb, &["Up", "Ctrl+K"]);
        run(&mut wb, json!({"cmd": "type", "text": "say hello"}));
        assert_eq!(wb.shell.focus, Focus::Inline);
        assert_eq!(wb.inline.as_ref().unwrap().prompt.text, "say hello");
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "the rewrite", |wb| matches!(wb.inline.as_ref().map(|i| &i.phase), Some(inline_ai::Phase::Review)));
        let text = |wb: &mut Workbench| run(wb, json!({"cmd": "text"}))["text"].as_str().unwrap().to_string();
        assert_eq!(text(&mut wb), "Hello world\nkeep");
        // Esc: the old line back, in one step.
        keys(&mut wb, &["Esc"]);
        assert_eq!(text(&mut wb), "let x = 1;\nkeep");
        assert!(wb.inline.is_none());
        // Again, and Enter keeps it.
        keys(&mut wb, &["Ctrl+Home", "Ctrl+K"]);
        run(&mut wb, json!({"cmd": "type", "text": "say hello"}));
        keys(&mut wb, &["Enter"]);
        wait_until(&mut wb, "the rewrite", |wb| matches!(wb.inline.as_ref().map(|i| &i.phase), Some(inline_ai::Phase::Review)));
        keys(&mut wb, &["Enter"]);
        assert_eq!(text(&mut wb), "Hello world\nkeep");
        assert!(wb.windows.last().unwrap().ed.found.is_empty(), "no highlight left");
    }

    /// A pretend tool-calling model: answers each chat turn from a script,
    /// and keeps the requests it got.
    fn fake_agent_server(script: Vec<Value>) -> (String, std::sync::Arc<std::sync::Mutex<Vec<Value>>>) {
        use std::io::{BufRead, BufReader, Read, Write};
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let seen2 = seen.clone();
        std::thread::spawn(move || {
            let mut turn = 0;
            for conn in l.incoming().flatten() {
                let mut r = BufReader::new(conn.try_clone().unwrap());
                let mut len = 0;
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0; len];
                r.read_exact(&mut body).unwrap();
                seen2.lock().unwrap().push(serde_json::from_slice::<Value>(&body).unwrap_or(Value::Null));
                let msg = script.get(turn).cloned().unwrap_or(json!({"role": "assistant", "content": "Done."}));
                turn += 1;
                let out = json!({"choices": [{"message": msg}]}).to_string();
                let mut w = conn;
                let _ = write!(w, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
            }
        });
        (addr, seen)
    }

    fn call(id: &str, name: &str, args: Value) -> Value {
        json!({"role": "assistant", "content": "", "tool_calls": [{"id": id, "type": "function", "function": {"name": name, "arguments": args.to_string()}}]})
    }

    fn agent_bench(addr: &str) -> Workbench {
        let mut wb = bench();
        wb.set_ai(Ai::with_models(vec![ai::Model {
            provider: "test".into(),
            name: "agent-model".into(),
            base: format!("http://{addr}/v1"),
            key: None,
            loaded: true,
            fim: false,
            chat: true,
            ..Default::default()
        }]));
        wb
    }

    #[test]
    fn agent_works_the_ui_with_tools() {
        let (addr, seen) = fake_agent_server(vec![
            call("c1", "look", json!({})),
            call("c2", "menu", json!({"path": "File/New Text File"})),
            call("c3", "type", json!({"text": "hello from the agent"})),
            json!({"role": "assistant", "content": "I wrote the greeting."}),
        ]);
        let mut wb = agent_bench(&addr);
        wb.start_agent("write a greeting in a new file");
        assert!(wb.driver.agent_name.contains("agent-model"));
        wait_until(&mut wb, "agent to finish", |wb| wb.agent.is_none());
        let code = wb.windows.iter().rev().find(|w| w.special.is_none()).unwrap();
        assert_eq!(code.ed.doc.rope.to_string(), "hello from the agent");
        let reqs = seen.lock().unwrap();
        assert_eq!(reqs.len(), 4);
        assert!(reqs[0]["tools"].as_array().unwrap().iter().any(|t| t["function"]["name"] == "look"));
        // The second turn saw the screen from look.
        let tool_msg = reqs[1]["messages"].as_array().unwrap().iter().find(|m| m["role"] == "tool").unwrap();
        assert!(tool_msg["content"].as_str().unwrap().contains("Widgets:"), "{tool_msg}");
        let chat = wb.windows.iter().find(|w| w.special == Some("chat")).unwrap().ed.doc.rope.to_string();
        assert!(chat.contains("▶ menu \"File/New Text File\""), "{chat}");
        assert!(chat.contains("I wrote the greeting."), "{chat}");
        // (Remembered for the next message.)
        assert_eq!(wb.chat_history.last().unwrap().content, "I wrote the greeting.");
    }

    #[test]
    fn agent_asks_before_running_a_terminal_command() {
        let (addr, seen) = fake_agent_server(vec![
            call("c1", "type", json!({"text": "echo nope\n"})),
            json!({"role": "assistant", "content": "OK, I won't."}),
        ]);
        let mut wb = agent_bench(&addr);
        wb.new_terminal(vec!["sh".into()]);
        wb.start_agent("run something");
        wait_until(&mut wb, "approval question", |wb| wb.dialog.as_ref().is_some_and(|d| d.kind == "agent_approve"));
        // The person says no (Esc).
        wb.key(KeyEvent::plain(Key::Esc));
        wait_until(&mut wb, "agent to finish", |wb| wb.agent.is_none());
        let reqs = seen.lock().unwrap();
        let tool_msg = reqs[1]["messages"].as_array().unwrap().iter().find(|m| m["role"] == "tool").unwrap().clone();
        assert!(tool_msg["content"].as_str().unwrap().contains("said no"), "{tool_msg}");
        assert!(!wb.windows.last().unwrap().term_text.contains("nope\nnope"), "nothing ran");
    }

    #[test]
    fn qbasic_style_looks_like_qbasic() {
        let mut wb = bench();
        // (The window alone, as the original showed it: no side bar or tabs.)
        wb.run_command("view.sidebar");
        wb.run_command("view.editor_tabs");
        wb.run_command("view.breadcrumbs");
        wb.dispatch(Event::Resize(80, 25));
        run(&mut wb, json!({"cmd": "menu", "path": "File/Preferences/Theme..."}));
        run(&mut wb, json!({"cmd": "click", "target": "listitem:QBasic / MS-DOS Edit"}));
        run(&mut wb, json!({"cmd": "click", "target": "button:OK"}));
        assert_eq!(wb.theme.scheme.name, "QBasic");
        let mut surf = Surface::new(80, 25);
        wb.render(&mut surf);
        let text = surf.to_text();
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].trim_end().ends_with("Help"), "Help at the right: {:?}", lines[0]);
        assert!(lines[1].starts_with("┌") && lines[1].contains(" Untitled ") && lines[1].contains("┤↑├"), "{:?}", lines[1]);
        assert!(lines[2].starts_with("│") && !lines[2].contains(" 1 "), "no line numbers: {:?}", lines[2]);
        // (VS Code's items in the status line, QBasic's │ between them.)
        assert!(lines[24].contains("│ Ln 1, Col 1") && lines[24].contains("│ UTF-8"), "{:?}", lines[24]);
        assert!(text.contains('↓') && text.contains('→'), "arrow scroll bars");
        // The title is in reverse video (blue on grey).
        let x = lines[1].find(" Untitled ").map(|b| lines[1][..b].chars().count()).unwrap() as i32 + 1;
        assert_eq!(surf.get(x, 1).unwrap().style.bg, turbine_ui::theme::vga::LIGHT_GRAY);
    }

    #[test]
    fn vbdos_style_has_title_bars() {
        let mut wb = bench();
        // (The window alone, as the original showed it: no side bar or tabs.)
        wb.run_command("view.sidebar");
        wb.run_command("view.editor_tabs");
        wb.run_command("view.breadcrumbs");
        wb.dispatch(Event::Resize(80, 25));
        wb.apply_style(turbine_ui::theme::ControlStyle::vbdos());
        assert_eq!(wb.theme.scheme.name, "VB-DOS");
        let mut surf = Surface::new(80, 25);
        wb.render(&mut surf);
        let text = surf.to_text();
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[1].contains("[1] Untitled") && lines[1].contains('▼') && lines[1].contains('▲'), "{:?}", lines[1]);
        assert_eq!(surf.get(3, 1).unwrap().style.bg, turbine_ui::theme::vga::MAGENTA);
        // The status line: VS Code's items.
        assert!(lines[24].contains("Ln 1, Col 1") && lines[24].contains("Plain Text"), "{:?}", lines[24]);
        // The control box at the left of the title bar; no black edge column.
        assert_eq!(lines[1].chars().next(), Some('■'));
        assert_eq!(surf.get(0, 5).unwrap().style.bg, turbine_ui::theme::vga::BLUE);
    }

    #[test]
    fn window_drag_resizes() {
        let mut wb = bench();
        let r0 = wb.windows[0].win.rect;
        let corner = [r0.right() - 1, r0.bottom() - 1];
        run(&mut wb, json!({"cmd": "drag", "from": corner, "to": [corner[0] - 20, corner[1] - 5]}));
        let r1 = wb.windows[0].win.rect;
        assert_eq!((r1.w, r1.h), (r0.w - 20, r0.h - 5));
    }
}
