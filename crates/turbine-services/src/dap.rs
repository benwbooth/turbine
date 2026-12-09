//! A debug adapter client (Debug Adapter Protocol) that never blocks:
//! commands go out at once; stops, frames, variables and output come back
//! as [`DapEvent`]s from [`DapClient::poll`].
//!
//! Session flow, as the protocol has it: initialize → launch → (the
//! adapter says `initialized`) → setBreakpoints per file →
//! configurationDone → running. On `stopped`, the client fetches the
//! thread's stack, the top frame's scopes and their variables by itself.

use crate::rpc::{Incoming, RpcProcess, on_path};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// A debug adapter: how to start it and talk to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Adapter {
    /// Its command. `{port}`: a free port (a TCP adapter's), `{program}`
    /// and `{cwd}`: what's being debugged (adapters that start the program
    /// themselves, as rdbg).
    pub argv: Vec<String>,
    /// It listens on `{port}` rather than talking on stdin and stdout.
    pub tcp: bool,
    /// "attach" when the adapter starts the program itself (rdbg).
    pub request: &'static str,
}

/// (command, over TCP, request, nixpkgs package(s) holding it) per
/// language, best first.
type Cand = (&'static [&'static str], bool, &'static str, &'static str);

fn adapter_candidates(lang: &str) -> &'static [Cand] {
    const LLDB: Cand = (&["lldb-dap"], false, "launch", "lldb");
    const GDB: Cand = (&["gdb", "-i", "dap"], false, "launch", "gdb");
    match lang {
        // (LLDB knows Rust's and Swift's types; GDB the rest as well.)
        "rust" | "c" | "cpp" | "zig" | "swift" | "objc" | "d" | "odin" | "nim" | "crystal" | "v" | "hare" => &[LLDB, GDB, (&["codelldb", "--port", "{port}"], true, "launch", "vscode-extensions.vadimcn.vscode-lldb")],
        "fortran" | "pascal" | "ada" | "basic" | "freebasic" | "cobol" | "vala" | "nasm" | "gas" => &[GDB, LLDB],
        "python" => &[(&["python3", "-m", "debugpy.adapter"], false, "launch", "expr:python3.withPackages (p: [ p.debugpy ])"), (&["python", "-m", "debugpy.adapter"], false, "launch", "")],
        "go" => &[(&["dlv", "dap", "--listen=127.0.0.1:{port}"], true, "launch", "delve go")],
        // (rdbg runs the program and waits for the debugger to connect.)
        "ruby" => &[(&["rdbg", "--open", "--host=127.0.0.1", "--port={port}", "{program}"], true, "attach", "rubyPackages.debug ruby")],
        "bensh" | "tessh" => &[(&["bensh", "--dap"], false, "launch", ""), (&["tessh", "--dap"], false, "launch", "")],
        // (VS Code's own JavaScript debugger: a parent session starts Node,
        // a child one — startDebugging — debugs it.)
        "javascript" | "typescript" | "tsx" => &[(&["js-debug", "{port}", "127.0.0.1"], true, "launch", "vscode-js-debug nodejs")],
        "c-sharp" | "fsharp" => &[(&["netcoredbg", "--interpreter=vscode"], false, "launch", "netcoredbg dotnet-sdk")],
        "dart" => &[(&["dart", "debug_adapter"], false, "launch", "dart")],
        "haskell" => &[(&["haskell-debug-adapter"], false, "launch", "haskellPackages.haskell-debug-adapter haskellPackages.ghci-dap ghc")],
        "ocaml" => &[(&["ocamlearlybird", "debug"], false, "launch", "ocamlPackages.earlybird ocaml")],
        "elixir" => &[(&["elixir-debug-adapter"], false, "launch", ""), (&["elixir-ls-debugger"], false, "launch", "")],
        "bash" => &[(&["bash-debug-adapter"], false, "launch", "")],
        "php" => &[(&["php-debug-adapter"], false, "launch", "")],
        "perl" => &[(&["perl-debug-adapter"], false, "launch", "")],
        "kotlin" => &[(&["kotlin-debug-adapter"], false, "launch", "")],
        // (A DJGPP program in DOSBox-X: GDB reads its COFF, attaches to the
        // stub through COM1's TCP port; the serial line is slow.)
        "dos-djgpp" => &[(&["gdb", "-i", "dap", "-ex", "set gnutarget coff-go32-exe", "-ex", "set remotetimeout 30", "-ex", "file {program}"], false, "attach", "gdb")],
        _ => &[],
    }
}

/// A language's debug adapters (their programs), best first.
pub fn adapter_names(lang: &str) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = adapter_candidates(lang).iter().map(|c| c.0[0]).collect();
    // (And the one Turbine can install itself.)
    if let Some(r) = crate::debuggers::recipe(lang) {
        v.push(r.key);
    }
    v
}

/// The adapter for a language in a project's environment: the first
/// installed (direnv's PATH, else the process's), else its nixpkgs package
/// through `nix shell` (the bool: from nixpkgs, its first start downloads it).
pub fn adapter_in(lang: &str, env: &HashMap<String, String>) -> Option<(Adapter, bool)> {
    let cands = adapter_candidates(lang);
    let installed = |c: &Cand| {
        let prog = c.0[0];
        if crate::env::find_program(prog, env).is_none() && !on_path(prog) {
            return false;
        }
        // (debugpy: only when the module is there.)
        if c.0.len() > 2 && c.0[1] == "-m" {
            return turbine_host::command(prog).args(["-c".to_string(), format!("import {}", c.0[2].split('.').next().unwrap_or(""))]).output().is_ok_and(|o| o.status.success());
        }
        true
    };
    let mk = |c: &Cand, argv: Vec<String>| Adapter { argv, tcp: c.1, request: c.2 };
    if let Some(c) = cands.iter().find(|c| installed(c)) {
        return Some((mk(c, c.0.iter().map(|s| s.to_string()).collect()), false));
    }
    // (One Turbine installed itself: Run > Install Debugger.)
    if let Some((argv, tcp, request)) = crate::debuggers::installed(lang) {
        return Some((Adapter { argv, tcp, request }, false));
    }
    if crate::env::has_nix() {
        if let Some(c) = cands.iter().find(|c| !c.3.is_empty()) {
            let argv: Vec<String> = c.0.iter().map(|s| s.to_string()).collect();
            return Some((mk(c, crate::env::nix_shell(c.3, &argv)), true));
        }
    }
    None
}

/// The adapter for a language (its command), the first installed.
pub fn adapter_for(lang: &str) -> Option<Vec<String>> {
    adapter_in(lang, &HashMap::new()).filter(|(_, nix)| !nix).map(|(a, _)| a.argv)
}

/// What to do before debugging a file, and how: the build that makes a
/// program with debug information (None: nothing to build), the program,
/// and the adapter's launch fields.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prep {
    pub build: Option<String>,
    pub program: PathBuf,
    pub cwd: PathBuf,
    pub extra: Value,
    /// The adapter is another language's ("dos-djgpp": GDB for a DOS program).
    pub adapter_lang: Option<String>,
    /// The build itself starts the debugger (Watcom's and Turbo C++'s own,
    /// in DOSBox-X): no adapter to start after it.
    pub external: Option<String>,
}

/// How to debug `file` (in the project at `root`) for its language.
pub fn prepare(lang: &str, file: &Path, root: &Path) -> Prep {
    let q = |p: &Path| crate::build::sh_quote(&p.display().to_string());
    let f = q(file);
    let dir = file.parent().unwrap_or(root).to_path_buf();
    let stem = file.with_extension("");
    let s = q(&stem);
    // (The project's files, on the window's host.)
    let cargo = turbine_host::fs::exists(root.join("Cargo.toml"));
    let mut p = Prep { build: None, program: file.to_path_buf(), cwd: root.to_path_buf(), extra: Value::Null, adapter_lang: None, external: None };
    // A DOS program: DJGPP's through GDB (a stub in the program, COM1 over
    // TCP from DOSBox-X); Watcom's and Turbo C++'s own debuggers in DOSBox-X.
    if matches!(lang, "c" | "cpp") && turbine_host::current().is_local() {
        if let Some(tc) = crate::dos::toolchain(file, root) {
            return dos_prep(tc, file, root);
        }
    }
    // (A compiled language: built with debug information, unoptimized, next to the file.)
    let mut compiled = |cmd: String| {
        p.build = Some(cmd);
        p.program = stem.clone();
    };
    match lang {
        "rust" if cargo => {
            let name = turbine_host::fs::read_to_string(root.join("Cargo.toml"))
                .ok()
                .and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("name").map(|r| r.trim_start_matches([' ', '=']).trim().trim_matches('"').to_string())))
                .unwrap_or_else(|| "main".into());
            p.build = Some("cargo build".into());
            p.program = root.join("target/debug").join(name);
            p.extra = json!({"sourceLanguages": ["rust"]});
        }
        "rust" => {
            compiled(format!("rustc --edition 2024 -g -C opt-level=0 -o {s} {f}"));
            p.extra = json!({"sourceLanguages": ["rust"]});
        }
        "c" => compiled(format!("cc -g -O0 -Wall -o {s} {f}")),
        "cpp" => compiled(format!("c++ -g -O0 -Wall -std=c++23 -o {s} {f}")),
        // (LLVM's backend: the self-hosted one's debug information has no locals yet.)
        "zig" => compiled(format!("zig build-exe -O Debug -fllvm -femit-bin={s} {f}")),
        "swift" => compiled(format!("swiftc -g -Onone -o {s} {f}")),
        "d" => compiled(format!("ldc2 -g -O0 -of={s} {f} || dmd -g -of={s} {f}")),
        "nim" => compiled(format!("nim c --debugger:native --opt:none -o:{s} {f}")),
        "crystal" => compiled(format!("crystal build --debug -o {s} {f}")),
        "odin" => compiled(format!("odin build {f} -file -debug -out:{s}")),
        "fortran" => compiled(format!("gfortran -g -O0 -o {s} {f}")),
        "pascal" => compiled(format!("fpc -g -O- -o{s} {f}")),
        "ada" => compiled(format!("gnatmake -g -O0 -o {s} {f}")),
        "v" => compiled(format!("v -g -o {s} {f}")),
        "hare" => compiled(format!("hare build -o {s} {f}")),
        "vala" => compiled(format!("valac -g -o {s} {f}")),
        "cobol" => compiled(format!("cobc -x -g -O0 -o {s} {f}")),
        // (Assembly: assembled with DWARF line information, linked bare;
        // its entry point is _start.)
        "nasm" => compiled(format!("nasm -f elf64 -g -F dwarf -o {s}.o {f} && ld -o {s} {s}.o")),
        "gas" => compiled(format!("as -g -o {s}.o {f} && ld -o {s} {s}.o")),
        "basic" | "freebasic" => {
            // (QBasic's dialect when the file has none of its own.)
            let qb = turbine_host::fs::read_to_string(file).is_ok_and(|t| !t.to_ascii_lowercase().contains("#lang"));
            // (Nix's compiler wrapper adds -Wformat-security, which fbc's
            // generated C trips over: off for its build.)
            compiled(format!("NIX_HARDENING_ENABLE= fbc -g {}{f} -x {s}", if qb { "-lang qb " } else { "" }));
        }
        "python" => {
            let mut e = json!({"type": "python", "console": "internalConsole", "justMyCode": true, "redirectOutput": true});
            // (The project's own Python, when it has a .venv.)
            let venv = root.join(".venv/bin/python");
            if turbine_host::fs::exists(&venv) {
                e["python"] = json!(venv);
            }
            p.extra = e;
        }
        "go" => {
            // (dlv builds the package the file is in itself.)
            p.program = dir;
            // (No repository: go's VCS stamping would fail the build.)
            p.extra = if turbine_host::fs::exists(root.join(".git")) { json!({"mode": "debug"}) } else { json!({"mode": "debug", "buildFlags": "-buildvcs=false"}) };
        }
        "c-sharp" | "fsharp" => {
            p.build = Some("dotnet build -c Debug".into());
            p.program = dotnet_dll(root).unwrap_or_else(|| root.join("bin/Debug"));
        }
        "ocaml" => {
            p.build = Some(format!("ocamlfind ocamlc -g -package str,unix -linkpkg -o {s}.bc {f} || ocamlc -g -o {s}.bc {f}"));
            p.program = stem.with_extension("bc");
        }
        "haskell" => {
            p.extra = json!({
                "type": "ghc", "workspace": root, "startup": file, "startupFunc": "", "startupArgs": "", "mainArgs": "",
                "ghciPrompt": "H>>= ", "ghciInitialPrompt": "ghci>", "ghciCmd": format!("ghci-dap --interactive -i -i{}", dir.display()),
                "ghciEnv": {}, "logFile": std::env::temp_dir().join("turbine-hda.log"), "logLevel": "WARNING", "forceInspect": false,
            });
        }
        "elixir" => p.extra = json!({"type": "mix_task", "task": "run", "taskArgs": [file], "projectDir": root}),
        "dart" => p.extra = json!({"type": "dart"}),
        "lua" => p.extra = json!({"type": "lua-local", "program": {"lua": "lua", "file": file}, "cwd": dir, "stopOnEntry": false}),
        "bash" => {
            let bd = crate::debuggers::root().join("bash-debug/extension/bashdb_dir");
            p.extra = json!({
                "type": "bashdb", "program": file, "cwd": dir, "args": [], "pathBash": "bash", "pathBashdb": bd.join("bashdb"), "pathBashdbLib": bd,
                "pathCat": "cat", "pathMkfifo": "mkfifo", "pathPkill": "pkill", "terminalKind": "debugConsole",
            });
        }
        "php" => p.extra = json!({"type": "php", "program": file, "cwd": dir, "port": 9003, "runtimeExecutable": "php"}),
        "powershell" => p.extra = json!({"type": "PowerShell", "script": file, "cwd": dir, "createTemporaryIntegratedConsole": false}),
        // (rdbg's paths are a remote machine's unless it's told they're ours.)
        "ruby" => p.extra = json!({"type": "rdbg", "localfs": true}),
        "javascript" => p.extra = json!({"type": "pwa-node", "console": "internalConsole", "outputCapture": "std", "sourceMaps": true}),
        // (Node runs TypeScript itself, its types stripped.)
        "typescript" | "tsx" => {
            p.extra = json!({"type": "pwa-node", "console": "internalConsole", "outputCapture": "std", "sourceMaps": true, "runtimeArgs": ["--experimental-strip-types"]})
        }
        _ => {}
    }
    // (Its compiler not installed: the build in a `nix shell` that has it.)
    if let Some(b) = &p.build {
        let tool = b.split_whitespace().find(|w| !w.contains('=')).unwrap_or("");
        let pkg = toolchain(lang);
        if !pkg.is_empty() && !on_path(tool) && crate::env::has_nix() {
            // (fbc links its runtime's libraries itself, so they need to be
            // on its path: nix's, as no compiler wrapper adds them.)
            let b = if lang == "vala" {
                // (nix shell sets no PKG_CONFIG_PATH: GLib's .pc files, and
                // the ones they need, pointed at by hand.)
                let pc = "$(nix --extra-experimental-features 'nix-command flakes' build --no-link --print-out-paths nixpkgs#glib.dev nixpkgs#libffi.dev nixpkgs#pcre2.dev nixpkgs#zlib.dev nixpkgs#util-linux.dev | sed 's|$|/lib/pkgconfig|' | tr '\\n' ':')";
                format!("export PKG_CONFIG_PATH=\"{pc}\"; {b}")
            } else if matches!(lang, "basic" | "freebasic") {
                let libs = "$(nix --extra-experimental-features 'nix-command flakes' build --no-link --print-out-paths nixpkgs#ncurses.out nixpkgs#libffi.out nixpkgs#gpm nixpkgs#xorg.libX11.out nixpkgs#xorg.libXext.out nixpkgs#xorg.libXpm.out nixpkgs#xorg.libXrandr.out nixpkgs#xorg.libXrender.out | sed 's|$|/lib|; s|^|-p |' | tr '\n' ' ')";
                b.replacen(" -x ", &format!(" {libs} -x "), 1)
            } else {
                b.clone()
            };
            let argv = crate::env::nix_shell(pkg, &["sh".to_string(), "-c".into(), b]);
            p.build = Some(argv.iter().map(|a| crate::build::sh_quote(a)).collect::<Vec<_>>().join(" "));
        }
    }
    p
}

/// The nixpkgs package(s) with a language's compiler (for a build when
/// it isn't installed).
pub fn toolchain(lang: &str) -> &'static str {
    match lang {
        "c" | "cpp" => "gcc",
        "rust" => "rustc cargo",
        "zig" => "zig",
        "swift" => "swift",
        "d" => "ldc",
        "nim" => "nim",
        "crystal" => "crystal",
        "odin" => "odin",
        "fortran" => "gfortran",
        "pascal" => "fpc",
        "ada" => "gnat",
        "v" => "vlang",
        "hare" => "hare",
        "vala" => "vala glib pkg-config gcc",
        "cobol" => "gnu-cobol",
        "nasm" => "nasm binutils",
        "gas" => "binutils",
        "basic" | "freebasic" => "fbc",
        "c-sharp" | "fsharp" => "dotnet-sdk",
        "ocaml" => "ocaml ocamlPackages.findlib",
        "go" => "go",
        _ => "",
    }
}

fn dos_prep(tc: crate::dos::Toolchain, file: &Path, root: &Path) -> Prep {
    use crate::dos::{Toolchain, build_command, dosbox, dosbox_conf, exe, turbo_dir};
    let dir = file.parent().unwrap_or(root).to_path_buf();
    let name = exe(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut p = Prep { program: exe(file), cwd: dir.clone(), ..Default::default() };
    match tc {
        Toolchain::Djgpp => {
            let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map(|a| a.port()).unwrap_or(5123);
            p.build = Some(crate::dos::debug_build(file, root, port));
            p.adapter_lang = Some("dos-djgpp".into());
            p.extra = json!({"target": format!("localhost:{port}")});
        }
        Toolchain::Watcom32 | Toolchain::Watcom16 => {
            // (WD inside DOSBox-X: WATCOM's own folder mounted as W:.)
            // (A DOS/4GW program through WD's RSI trap file.)
            let trap = if tc == Toolchain::Watcom32 { "/tr=rsi " } else { "" };
            let conf = dosbox_conf(&dir, &["set WATCOM=W:\\".into(), "set PATH=W:\\BINW;%PATH%".into(), format!("W:\\BINW\\WD.EXE {trap}{name}")], None, true);
            let mount = "W=${WATCOM:-$W}; ".to_string();
            p.build = Some(format!(
                "{} && {mount}sed -i \"s|^c:$|mount w \\\"$W\\\"\\nc:|\" {} && {} -fastlaunch -conf {}",
                build_command(tc, file, root, false),
                crate::build::sh_quote(&conf.display().to_string()),
                dosbox(),
                crate::build::sh_quote(&conf.display().to_string())
            ));
            p.external = Some("Watcom Debugger (in DOSBox-X)".into());
        }
        Toolchain::Turbo => {
            // (Turbo Debugger when your copy has it; else the IDE's own
            // debugger — Turbo C++ 3.0's — on the source: F7/F8 to step,
            // Ctrl+F7 to watch.)
            let tc_dir = turbo_dir(root);
            let td = tc_dir.as_ref().is_some_and(|d| d.join("BIN/TD.EXE").exists() || d.join("bin/td.exe").exists());
            let src = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let run = if td { format!("C:\\TC\\BIN\\TD.EXE {name}") } else { format!("C:\\TC\\BIN\\TC.EXE {src}") };
            p.build = Some(match crate::dos::turbo_conf(&dir, root, &run) {
                Some(conf) => format!("{} && {} -fastlaunch -conf {}", build_command(tc, file, root, false), dosbox(), crate::build::sh_quote(&conf.display().to_string())),
                None => build_command(tc, file, root, false),
            });
            p.external = Some(if td { "Turbo Debugger (in DOSBox-X)" } else { "Turbo C++'s debugger (in DOSBox-X)" }.into());
        }
    }
    p
}

/// A .NET project's built program (bin/Debug/<framework>/<project>.dll).
pub fn dotnet_dll(root: &Path) -> Option<PathBuf> {
    let proj = turbine_host::fs::read_dir(root).ok()?.into_iter().map(|e| e.path).find(|p| p.extension().is_some_and(|e| e == "csproj" || e == "fsproj"))?;
    let name = proj.file_stem()?.to_string_lossy().into_owned();
    let debug = root.join("bin/Debug");
    turbine_host::fs::read_dir(&debug).ok()?.into_iter().map(|e| e.path.join(format!("{name}.dll"))).find(|p| turbine_host::fs::exists(p))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub id: i64,
    pub name: String,
    pub path: Option<PathBuf>,
    /// 1-based, as DAP counts (the client says linesStartAt1).
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Variable {
    pub name: String,
    pub value: String,
    pub kind: String,
    /// Non-zero: it has children (fetch with `variables`).
    pub reference: i64,
}

#[derive(Debug)]
pub enum DapEvent {
    /// The program stopped: why, and its stack (top first).
    Stopped { reason: String, thread: i64, frames: Vec<Frame> },
    /// The top frame's variables, by scope name.
    Variables { scopes: Vec<(String, Vec<Variable>)> },
    Continued,
    /// Program (or adapter) output: category ("stdout", "stderr", "console").
    Output { category: String, text: String },
    /// A breakpoint the adapter moved or rejected: (path, requested line, actual line, verified).
    Breakpoint { path: PathBuf, line: u32, verified: bool },
    Terminated,
    /// An `evaluate` (or setExpression) answer: the value, its type and
    /// its children's reference; or why it failed.
    Evaluated { id: i64, result: Result<(String, String, i64), String> },
    /// A variable's children (from `children`).
    Children { id: i64, vars: Vec<Variable> },
    Failed(String),
    Log(String),
    Exited(String),
}

/// A breakpoint's extras: stop only when `condition` holds, or log a
/// message instead of stopping (`{expr}` in it is evaluated).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BreakpointOpts {
    pub condition: String,
    pub hit_condition: String,
    pub log_message: String,
}

#[derive(Clone, Debug)]
enum Pending {
    Initialize,
    Launch,
    SetBreakpoints(PathBuf),
    ConfigurationDone,
    Threads,
    StackTrace(i64, String),
    Scopes,
    Variables(String),
    Evaluate(i64),
    Children(i64),
    DataInfo(String),
    Other(String),
}

/// What to debug.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub stop_on_entry: bool,
    /// "launch" (the default) or "attach".
    pub request: String,
    /// The configuration's name (from launch.json).
    pub name: String,
    /// Extra fields for the adapter's launch request (adapter specific).
    pub extra: Value,
    /// Send `extra` as the request's arguments exactly (a child session's
    /// configuration, from the adapter itself).
    pub exact: bool,
}

pub struct DapClient {
    rpc: RpcProcess,
    seq: i64,
    pending: HashMap<i64, Pending>,
    launch: Launch,
    /// Breakpoints to send once the adapter is ready: path → lines (1-based).
    pub breakpoints: BTreeMap<PathBuf, BTreeSet<u32>>,
    configured: bool,
    /// Conditions and log messages: path → line → options.
    pub options: BTreeMap<PathBuf, BTreeMap<u32, BreakpointOpts>>,
    pub thread: Option<i64>,
    /// The frame being looked at (the top one at a stop): evaluations
    /// happen in it.
    pub frame: Option<i64>,
    /// What the adapter said it can do (initialize's answer).
    pub capabilities: Value,
    pub running: bool,
    /// Scopes being gathered for one stop: (name, variables) in order.
    gathering: Vec<(String, Option<Vec<Variable>>)>,
    dead: Option<String>,
    /// The session this one is a child of (js-debug's: the parent starts
    /// the program, the child debugs it), kept for its connection.
    parent: Option<Box<DapClient>>,
    /// A child session the adapter asked for: (configuration, request).
    child_wanted: Option<(Value, String)>,
    /// It has stopped before (the first stop may be the program's start).
    stopped_once: bool,
    /// Data watchpoints: expressions to stop at when their value changes.
    pub watchpoints: Vec<String>,
    /// Those the adapter has (as of the last send).
    watch_sent: Vec<String>,
    /// dataBreakpointInfo answers being gathered: (expression, dataId).
    data_ids: Vec<(String, Option<String>)>,
    /// Turbine set it going (continue, a step): said as Continued at the
    /// next poll - adapters (GDB's) don't send `continued` for what the
    /// client asked itself.
    resumed: bool,
}

impl DapClient {
    pub fn start(argv: &[String], launch: Launch, breakpoints: BTreeMap<PathBuf, BTreeSet<u32>>) -> std::io::Result<DapClient> {
        let rpc = RpcProcess::spawn(argv, Some(&launch.cwd))?;
        Ok(Self::with_rpc(rpc, launch, breakpoints))
    }

    /// Start an adapter (stdin/stdout or TCP) for `launch`, in the
    /// project's environment: `{program}` and `{cwd}` in its command filled
    /// in, attach when the adapter starts the program itself.
    pub fn start_adapter(a: &Adapter, mut launch: Launch, breakpoints: BTreeMap<PathBuf, BTreeSet<u32>>, env: &HashMap<String, String>) -> std::io::Result<DapClient> {
        let argv: Vec<String> = a
            .argv
            .iter()
            .map(|x| x.replace("{program}", &launch.program.display().to_string()).replace("{cwd}", &launch.cwd.display().to_string()))
            .collect();
        if a.request == "attach" && (launch.request.is_empty() || launch.request == "launch") {
            launch.request = "attach".into();
        }
        let rpc = if a.tcp { RpcProcess::spawn_tcp(&argv, Some(&launch.cwd), env)? } else { RpcProcess::spawn_env(&argv, Some(&launch.cwd), env)? };
        Ok(Self::with_rpc(rpc, launch, breakpoints))
    }

    pub fn with_rpc(rpc: RpcProcess, launch: Launch, breakpoints: BTreeMap<PathBuf, BTreeSet<u32>>) -> DapClient {
        let mut c = DapClient {
            rpc,
            seq: 1,
            pending: HashMap::new(),
            launch,
            breakpoints,
            options: BTreeMap::new(),
            configured: false,
            thread: None,
            frame: None,
            capabilities: Value::Null,
            running: false,
            gathering: Vec::new(),
            dead: None,
            parent: None,
            child_wanted: None,
            stopped_once: false,
            watchpoints: Vec::new(),
            watch_sent: Vec::new(),
            data_ids: Vec::new(),
            resumed: false,
        };
        c.request(
            Pending::Initialize,
            "initialize",
            json!({
                "clientID": "turbine", "clientName": "Turbine", "adapterID": "turbine",
                "linesStartAt1": true, "columnsStartAt1": true, "pathFormat": "path",
                "supportsVariableType": true, "supportsRunInTerminalRequest": false, "supportsStartDebuggingRequest": true
            }),
        );
        c
    }

    pub fn name(&self) -> &str {
        &self.rpc.name
    }

    pub fn dead(&self) -> Option<&str> {
        self.dead.as_deref()
    }

    fn request(&mut self, kind: Pending, command: &str, args: Value) -> i64 {
        let seq = self.seq;
        self.seq += 1;
        self.pending.insert(seq, kind);
        self.rpc.send(json!({"seq": seq, "type": "request", "command": command, "arguments": args}));
        seq
    }

    fn send_breakpoints(&mut self, path: &Path) {
        let lines: Vec<u32> = self.breakpoints.get(path).map(|s| s.iter().copied().collect()).unwrap_or_default();
        let opts = self.options.get(path);
        let bps: Vec<Value> = lines
            .iter()
            .map(|l| {
                let mut b = json!({"line": l});
                if let Some(o) = opts.and_then(|o| o.get(l)) {
                    for (k, v) in [("condition", &o.condition), ("hitCondition", &o.hit_condition), ("logMessage", &o.log_message)] {
                        if !v.trim().is_empty() {
                            b[k] = json!(v.trim());
                        }
                    }
                }
                b
            })
            .collect();
        self.request(
            Pending::SetBreakpoints(path.to_path_buf()),
            "setBreakpoints",
            json!({"source": {"path": path, "name": path.file_name().map(|n| n.to_string_lossy().into_owned())}, "breakpoints": bps, "lines": lines}),
        );
    }

    /// Change one file's breakpoints (sent now when the session is set up).
    pub fn set_breakpoints(&mut self, path: &Path, lines: BTreeSet<u32>) {
        if lines.is_empty() {
            self.breakpoints.remove(path);
        } else {
            self.breakpoints.insert(path.to_path_buf(), lines);
        }
        if self.configured {
            self.send_breakpoints(path);
        }
    }

    fn thread_args(&self) -> Value {
        json!({"threadId": self.thread.unwrap_or(1)})
    }

    pub fn continue_(&mut self) {
        let a = self.thread_args();
        self.request(Pending::Other("continue".into()), "continue", a);
        self.running = true;
        self.resumed = true;
    }

    pub fn step_over(&mut self) {
        let a = self.thread_args();
        self.request(Pending::Other("next".into()), "next", a);
        self.running = true;
        self.resumed = true;
    }

    pub fn step_in(&mut self) {
        let a = self.thread_args();
        self.request(Pending::Other("stepIn".into()), "stepIn", a);
        self.running = true;
        self.resumed = true;
    }

    pub fn step_out(&mut self) {
        let a = self.thread_args();
        self.request(Pending::Other("stepOut".into()), "stepOut", a);
        self.running = true;
        self.resumed = true;
    }

    pub fn pause(&mut self) {
        let a = self.thread_args();
        self.request(Pending::Other("pause".into()), "pause", a);
    }

    pub fn stop(&mut self) {
        let attached = self.launch.request == "attach";
        self.request(Pending::Other("disconnect".into()), "disconnect", json!({"terminateDebuggee": !attached}));
    }

    /// A line's condition / log message (sent now when set up).
    pub fn set_options(&mut self, path: &Path, line: u32, o: BreakpointOpts) {
        let m = self.options.entry(path.to_path_buf()).or_default();
        if o == BreakpointOpts::default() {
            m.remove(&line);
        } else {
            m.insert(line, o);
        }
        if self.configured {
            self.send_breakpoints(path);
        }
    }

    /// Evaluate an expression in the current frame. `context`: "watch",
    /// "repl" (the debug console: statements too) or "hover".
    pub fn evaluate(&mut self, expr: &str, context: &str) -> i64 {
        let mut a = json!({"expression": expr, "context": context});
        if let Some(f) = self.frame {
            a["frameId"] = json!(f);
        }
        let seq = self.seq;
        self.request(Pending::Evaluate(seq), "evaluate", a)
    }

    /// Give an expression (a variable, a field) a new value: with
    /// setExpression when the adapter has it, else as an assignment.
    pub fn set_expression(&mut self, expr: &str, value: &str) -> i64 {
        if self.capabilities["supportsSetExpression"].as_bool() == Some(true) {
            let mut a = json!({"expression": expr, "value": value});
            if let Some(f) = self.frame {
                a["frameId"] = json!(f);
            }
            let seq = self.seq;
            self.request(Pending::Evaluate(seq), "setExpression", a)
        } else {
            self.evaluate(&format!("{expr} = {value}"), "repl")
        }
    }

    /// Look at another frame of the stack: evaluations happen there, and
    /// its variables come (as a Variables event).
    pub fn select_frame(&mut self, id: i64) {
        self.frame = Some(id);
        self.request(Pending::Scopes, "scopes", json!({"frameId": id}));
    }

    /// Stop when one of these expressions' value changes (data
    /// watchpoints): sent now if stopped, else at the next stop.
    pub fn set_watchpoints(&mut self, list: Vec<String>) {
        self.watchpoints = list;
        if self.configured && !self.running {
            self.send_watchpoints();
        }
    }

    /// The watchpoints to the adapter: with DAP's data breakpoints when it
    /// has them, else (GDB) as its `watch` command in the console.
    fn send_watchpoints(&mut self) {
        if self.watchpoints == self.watch_sent {
            return;
        }
        if self.capabilities["supportsDataBreakpoints"].as_bool() == Some(true) {
            self.data_ids = self.watchpoints.iter().map(|w| (w.clone(), None)).collect();
            if self.data_ids.is_empty() {
                self.request(Pending::Other("setDataBreakpoints".into()), "setDataBreakpoints", json!({"breakpoints": []}));
            }
            for w in self.watchpoints.clone() {
                let mut a = json!({"name": w});
                if let Some(f) = self.frame {
                    a["frameId"] = json!(f);
                }
                self.request(Pending::DataInfo(w), "dataBreakpointInfo", a);
            }
        } else {
            for w in self.watch_sent.clone() {
                if !self.watchpoints.contains(&w) {
                    let q = w.replace('\\', "\\\\").replace('\'', "\\'");
                    let cmd = format!("python [b.delete() for b in gdb.breakpoints() if b.type in (gdb.BP_WATCHPOINT, gdb.BP_HARDWARE_WATCHPOINT) and b.expression == '{q}']");
                    self.request(Pending::Other("unwatch".into()), "evaluate", json!({"expression": cmd, "context": "repl"}));
                }
            }
            for w in self.watchpoints.clone() {
                if !self.watch_sent.contains(&w) {
                    self.request(Pending::Other("watch".into()), "evaluate", json!({"expression": format!("watch {w}"), "context": "repl"}));
                }
            }
        }
        self.watch_sent = self.watchpoints.clone();
    }

    /// A structured value's children (its `reference`).
    pub fn children(&mut self, reference: i64) -> i64 {
        let seq = self.seq;
        self.request(Pending::Children(seq), "variables", json!({"variablesReference": reference}))
    }

    pub fn poll(&mut self) -> Vec<DapEvent> {
        let mut evs = Vec::new();
        if std::mem::take(&mut self.resumed) {
            evs.push(DapEvent::Continued);
        }
        for inc in self.rpc.incoming() {
            match inc {
                Incoming::Log(l) => evs.push(DapEvent::Log(l)),
                Incoming::Exited(why) => {
                    if self.dead.is_none() {
                        self.dead = Some(why.clone());
                        evs.push(DapEvent::Exited(why));
                    }
                }
                Incoming::Message(m) => self.message(m, &mut evs),
            }
        }
        // (The parent's program output still shows; its own end is the child's.)
        if let Some(p) = &mut self.parent {
            for e in p.poll() {
                if matches!(e, DapEvent::Output { .. } | DapEvent::Log(_)) {
                    evs.push(e);
                }
            }
        }
        // A child session: it becomes this client (the one stepping and
        // stopping), the parent kept inside it.
        if let (Some((conf, request)), Some(port)) = (self.child_wanted.take(), self.rpc.port()) {
            match RpcProcess::connect_tcp(port, &self.rpc.name) {
                Ok(rpc) => {
                    let launch = Launch { request, extra: conf, exact: true, cwd: self.launch.cwd.clone(), name: self.launch.name.clone(), ..Default::default() };
                    let mut child = DapClient::with_rpc(rpc, launch, self.breakpoints.clone());
                    child.options = self.options.clone();
                    std::mem::swap(self, &mut child);
                    self.parent = Some(Box::new(child));
                }
                Err(e) => evs.push(DapEvent::Failed(format!("child session: {e}"))),
            }
        }
        evs
    }

    fn message(&mut self, m: Value, evs: &mut Vec<DapEvent>) {
        match m["type"].as_str() {
            Some("event") => self.event(&m, evs),
            Some("response") => {
                let seq = m["request_seq"].as_i64().unwrap_or(0);
                let Some(kind) = self.pending.remove(&seq) else { return };
                if m["success"].as_bool() == Some(false) {
                    let msg = m["message"].as_str().unwrap_or("failed").to_string();
                    let detail = m["body"]["error"]["format"].as_str().map(|f| format!(": {f}")).unwrap_or_default();
                    if let Pending::Evaluate(id) = kind {
                        let why = m["body"]["error"]["format"].as_str().map(str::to_string).unwrap_or(msg);
                        evs.push(DapEvent::Evaluated { id, result: Err(why) });
                        return;
                    }
                    // (A scope that can't be read — registers a GDB stub
                    // doesn't send — shows empty; the others still show.)
                    if let Pending::Variables(_) = kind {
                        self.response(kind, &json!({"variables": []}), evs);
                        return;
                    }
                    evs.push(DapEvent::Failed(format!("{}{msg}{detail}", match &kind {
                        Pending::Launch => "launch: ",
                        Pending::Initialize => "initialize: ",
                        _ => "",
                    })));
                    return;
                }
                self.response(kind, &m["body"], evs);
            }
            Some("request") => {
                let seq = m["seq"].as_i64().unwrap_or(0);
                let cmd = m["command"].as_str().unwrap_or("");
                // startDebugging (js-debug's child sessions): a second
                // connection runs it, once this poll is done. runInTerminal:
                // not supported (programs run in the adapter's own console).
                if cmd == "startDebugging" && self.rpc.port().is_some() {
                    let a = &m["arguments"];
                    self.child_wanted = Some((a["configuration"].clone(), a["request"].as_str().unwrap_or("launch").to_string()));
                    self.rpc.send(json!({"seq": self.seq, "type": "response", "request_seq": seq, "success": true, "command": cmd}));
                } else {
                    self.rpc.send(json!({"seq": self.seq, "type": "response", "request_seq": seq, "success": false, "command": cmd, "message": "not supported"}));
                }
                self.seq += 1;
            }
            _ => {}
        }
    }

    fn event(&mut self, m: &Value, evs: &mut Vec<DapEvent>) {
        let b = &m["body"];
        match m["event"].as_str().unwrap_or("") {
            "initialized" => {
                let paths: Vec<PathBuf> = self.breakpoints.keys().cloned().collect();
                self.configured = true;
                for p in paths {
                    self.send_breakpoints(&p);
                }
                self.request(Pending::ConfigurationDone, "configurationDone", json!({}));
                self.running = true;
            }
            "stopped" => {
                let reason = b["reason"].as_str().unwrap_or("pause").to_string();
                // (An adapter that starts the program paused — rdbg; any
                // attach, whose first stop is where it caught the program,
                // as GDB's on a DOS program's stub — when Stop on Entry
                // wasn't asked for: on to the breakpoints.)
                let first = !self.stopped_once;
                self.stopped_once = true;
                if first && !self.launch.stop_on_entry && (reason == "entry" || self.launch.request == "attach") {
                    if let Some(t) = b["threadId"].as_i64() {
                        self.thread = Some(t);
                    }
                    // (Its main file is loaded only now — rdbg's: the
                    // breakpoints again, so they're placed in it.)
                    let paths: Vec<PathBuf> = self.breakpoints.keys().cloned().collect();
                    for p in paths {
                        self.send_breakpoints(&p);
                    }
                    self.request(Pending::Other("continue".into()), "continue", json!({"threadId": self.thread.unwrap_or(1)}));
                    return;
                }
                self.running = false;
                match b["threadId"].as_i64() {
                    Some(t) => {
                        self.thread = Some(t);
                        self.request(Pending::StackTrace(t, reason), "stackTrace", json!({"threadId": t, "startFrame": 0, "levels": 50}));
                    }
                    None => {
                        self.request(Pending::Threads, "threads", json!({}));
                        self.gathering.clear();
                        self.pending.insert(-1, Pending::Other(reason));
                    }
                }
            }
            "continued" => {
                self.running = true;
                evs.push(DapEvent::Continued);
            }
            "output" => {
                let category = b["category"].as_str().unwrap_or("console").to_string();
                if category != "telemetry" {
                    evs.push(DapEvent::Output { category, text: b["output"].as_str().unwrap_or("").to_string() });
                }
            }
            "breakpoint" => {
                let bp = &b["breakpoint"];
                if let Some(p) = bp["source"]["path"].as_str() {
                    evs.push(DapEvent::Breakpoint {
                        path: PathBuf::from(p),
                        line: bp["line"].as_u64().unwrap_or(0) as u32,
                        verified: bp["verified"].as_bool().unwrap_or(false),
                    });
                }
            }
            "terminated" | "exited" => {
                if self.running || m["event"] == "terminated" {
                    self.running = false;
                    evs.push(DapEvent::Terminated);
                }
            }
            _ => {}
        }
    }

    fn response(&mut self, kind: Pending, b: &Value, evs: &mut Vec<DapEvent>) {
        match kind {
            Pending::Initialize => {
                self.capabilities = b.clone();
                let request = if self.launch.request.is_empty() { "launch" } else { self.launch.request.as_str() };
                let mut args = json!({
                    "program": self.launch.program,
                    "args": self.launch.args,
                    "cwd": self.launch.cwd,
                    "stopOnEntry": self.launch.stop_on_entry,
                    "name": if self.launch.name.is_empty() { "Turbine" } else { self.launch.name.as_str() },
                    "request": request,
                });
                if request == "attach" {
                    if let Some(a) = args.as_object_mut() {
                        a.remove("program");
                        a.remove("args");
                        a.remove("stopOnEntry");
                    }
                }
                if let (Some(a), Some(extra)) = (args.as_object_mut(), self.launch.extra.as_object()) {
                    for (k, v) in extra {
                        a.insert(k.clone(), v.clone());
                    }
                }
                // (A child session's configuration goes as it came.)
                if self.launch.exact {
                    args = self.launch.extra.clone();
                }
                let command = if request == "attach" { "attach" } else { "launch" };
                self.request(Pending::Launch, command, args);
            }
            Pending::Launch | Pending::ConfigurationDone | Pending::Other(_) => {}
            Pending::SetBreakpoints(path) => {
                let wanted: Vec<u32> = self.breakpoints.get(&path).map(|s| s.iter().copied().collect()).unwrap_or_default();
                for (i, bp) in b["breakpoints"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                    let line = bp["line"].as_u64().map(|l| l as u32).or(wanted.get(i).copied()).unwrap_or(0);
                    evs.push(DapEvent::Breakpoint { path: path.clone(), line, verified: bp["verified"].as_bool().unwrap_or(false) });
                }
            }
            Pending::Threads => {
                let t = b["threads"][0]["id"].as_i64().unwrap_or(1);
                self.thread = Some(t);
                let reason = match self.pending.remove(&-1) {
                    Some(Pending::Other(r)) => r,
                    _ => "pause".into(),
                };
                self.request(Pending::StackTrace(t, reason), "stackTrace", json!({"threadId": t, "startFrame": 0, "levels": 50}));
            }
            Pending::StackTrace(thread, reason) => {
                let frames: Vec<Frame> = b["stackFrames"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|f| Frame {
                                id: f["id"].as_i64().unwrap_or(0),
                                name: f["name"].as_str().unwrap_or("?").to_string(),
                                path: f["source"]["path"].as_str().map(PathBuf::from),
                                line: f["line"].as_u64().unwrap_or(0) as u32,
                                column: f["column"].as_u64().unwrap_or(0) as u32,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if let Some(top) = frames.first() {
                    self.frame = Some(top.id);
                    self.request(Pending::Scopes, "scopes", json!({"frameId": top.id}));
                }
                // (Watchpoints set before it stopped: now, while it can.)
                self.send_watchpoints();
                evs.push(DapEvent::Stopped { reason, thread, frames });
            }
            Pending::Scopes => {
                self.gathering.clear();
                for s in b["scopes"].as_array().cloned().unwrap_or_default() {
                    let name = s["name"].as_str().unwrap_or("Scope").to_string();
                    let r = s["variablesReference"].as_i64().unwrap_or(0);
                    // Big scopes (registers, globals) stay folded.
                    if r != 0 && !s["expensive"].as_bool().unwrap_or(false) {
                        self.gathering.push((name.clone(), None));
                        self.request(Pending::Variables(name), "variables", json!({"variablesReference": r}));
                    }
                }
                if self.gathering.is_empty() {
                    evs.push(DapEvent::Variables { scopes: vec![] });
                }
            }
            Pending::Evaluate(id) => {
                let value = b["result"].as_str().or(b["value"].as_str()).unwrap_or("").to_string();
                let kind = b["type"].as_str().unwrap_or("").to_string();
                evs.push(DapEvent::Evaluated { id, result: Ok((value, kind, b["variablesReference"].as_i64().unwrap_or(0))) });
            }
            Pending::Children(id) => evs.push(DapEvent::Children { id, vars: variables(b) }),
            Pending::DataInfo(expr) => {
                let id = b["dataId"].as_str().map(str::to_string).unwrap_or_default();
                if id.is_empty() {
                    evs.push(DapEvent::Failed(format!("can't watch {expr}: {}", b["description"].as_str().unwrap_or("no data breakpoint there"))));
                }
                if let Some(slot) = self.data_ids.iter_mut().find(|(e, v)| *e == expr && v.is_none()) {
                    slot.1 = Some(id);
                }
                if self.data_ids.iter().all(|(_, v)| v.is_some()) {
                    let bps: Vec<Value> = self.data_ids.drain(..).filter_map(|(_, v)| v.filter(|v| !v.is_empty())).map(|id| json!({"dataId": id, "accessType": "write"})).collect();
                    self.request(Pending::Other("setDataBreakpoints".into()), "setDataBreakpoints", json!({"breakpoints": bps}));
                }
            }
            Pending::Variables(scope) => {
                let vars = variables(b);
                if let Some(slot) = self.gathering.iter_mut().find(|(n, v)| *n == scope && v.is_none()) {
                    slot.1 = Some(vars);
                }
                if self.gathering.iter().all(|(_, v)| v.is_some()) {
                    let scopes = self.gathering.drain(..).map(|(n, v)| (n, v.unwrap_or_default())).collect();
                    evs.push(DapEvent::Variables { scopes });
                }
            }
        }
    }
}

/// A variable's name as written in the source: FreeBASIC's debug
/// information calls TOTAL `TOTAL$0`.
fn plain_name(n: &str) -> String {
    match n.rsplit_once('$') {
        Some((a, d)) if !a.is_empty() && !d.is_empty() && d.chars().all(|c| c.is_ascii_digit()) && a.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') => a.to_string(),
        _ => n.to_string(),
    }
}

fn variables(b: &Value) -> Vec<Variable> {
    b["variables"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| Variable {
                    name: plain_name(v["name"].as_str().unwrap_or("")),
                    value: v["value"].as_str().unwrap_or("").to_string(),
                    kind: v["type"].as_str().unwrap_or("").to_string(),
                    reference: v["variablesReference"].as_i64().unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A debug configuration from `.turbine/launch.json` or
/// `.vscode/launch.json`, its `${...}` variables filled in.
#[derive(Clone, Debug, PartialEq)]
pub struct LaunchConfig {
    pub name: String,
    /// The adapter type ("lldb", "debugpy", "go", ...).
    pub kind: String,
    pub launch: Launch,
}

/// The language whose adapter a launch.json `type` means.
pub fn lang_for_type(kind: &str) -> &'static str {
    match kind {
        "lldb" | "lldb-dap" | "codelldb" | "cppdbg" | "cppvsdbg" | "gdb" => "cpp",
        "debugpy" | "python" => "python",
        "go" | "delve" => "go",
        "bashdb" => "bash",
        "coreclr" | "netcoredbg" => "c-sharp",
        "dart" => "dart",
        "ghc" => "haskell",
        "ocaml.earlybird" | "ocaml" => "ocaml",
        "mix_task" => "elixir",
        "rdbg" | "ruby_lsp" => "ruby",
        "bensh" | "tessh" => "bensh",
        _ => "",
    }
}

/// JSON with comments and trailing commas (as VS Code writes it) → JSON.
pub fn strip_jsonc(t: &str) -> String {
    let (mut out, mut chars) = (String::with_capacity(t.len()), t.chars().peekable());
    let mut in_str = false;
    while let Some(c) = chars.next() {
        if in_str {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"', _) => {
                in_str = true;
                out.push(c);
            }
            ('/', Some('/')) => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut prev = ' ';
                for n in chars.by_ref() {
                    if prev == '*' && n == '/' {
                        break;
                    }
                    prev = n;
                }
            }
            _ => out.push(c),
        }
    }
    // Trailing commas: a comma whose next non-space is } or ].
    let b: Vec<char> = out.chars().collect();
    let mut res = String::with_capacity(b.len());
    let mut in_str = false;
    for i in 0..b.len() {
        let c = b[i];
        if in_str {
            in_str = !(c == '"' && b[..i].iter().rev().take_while(|&&x| x == '\\').count() % 2 == 0);
        } else if c == '"' {
            in_str = true;
        } else if c == ',' && b[i + 1..].iter().find(|x| !x.is_whitespace()).is_some_and(|&x| x == '}' || x == ']') {
            continue;
        }
        res.push(c);
    }
    res
}

/// The project's debug configurations. `file`: the active file (for
/// `${file}` and friends).
pub fn launch_configs(root: &Path, file: Option<&Path>) -> Vec<LaunchConfig> {
    let text = [".turbine/launch.json", ".vscode/launch.json"].iter().find_map(|f| turbine_host::fs::read_to_string(root.join(f)).ok());
    let Some(text) = text else { return Vec::new() };
    let Ok(v) = serde_json::from_str::<Value>(&strip_jsonc(&text)) else { return Vec::new() };
    let file_s = file.map(|f| f.display().to_string()).unwrap_or_default();
    let vars: Vec<(&str, String)> = vec![
        ("${workspaceFolder}", root.display().to_string()),
        ("${workspaceRoot}", root.display().to_string()),
        ("${workspaceFolderBasename}", root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        ("${file}", file_s.clone()),
        ("${relativeFile}", file.and_then(|f| f.strip_prefix(root).ok()).map(|f| f.display().to_string()).unwrap_or_default()),
        ("${fileBasename}", file.and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        ("${fileBasenameNoExtension}", file.and_then(|f| f.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        ("${fileDirname}", file.and_then(|f| f.parent()).map(|f| f.display().to_string()).unwrap_or_default()),
        ("${fileExtname}", file.and_then(|f| f.extension()).map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default()),
        ("${userHome}", std::env::var("HOME").unwrap_or_default()),
    ];
    fn fill(v: &mut Value, vars: &[(&str, String)]) {
        match v {
            Value::String(s) => {
                for (k, val) in vars {
                    if s.contains(k) {
                        *s = s.replace(k, val);
                    }
                }
                while let Some(i) = s.find("${env:") {
                    let Some(end) = s[i..].find('}') else { break };
                    let name = s[i + 6..i + end].to_string();
                    *s = format!("{}{}{}", &s[..i], std::env::var(&name).unwrap_or_default(), &s[i + end + 1..]);
                }
            }
            Value::Array(a) => a.iter_mut().for_each(|x| fill(x, vars)),
            Value::Object(o) => o.values_mut().for_each(|x| fill(x, vars)),
            _ => {}
        }
    }
    v["configurations"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|mut c| {
            fill(&mut c, &vars);
            let s = |k: &str| c[k].as_str().unwrap_or("").to_string();
            let cwd = c["cwd"].as_str().map(PathBuf::from).unwrap_or_else(|| root.to_path_buf());
            let mut extra = c.clone();
            if let Some(o) = extra.as_object_mut() {
                for k in ["name", "type", "request", "program", "args", "cwd", "stopOnEntry"] {
                    o.remove(k);
                }
            }
            let args = match &c["args"] {
                Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                Value::String(s) => s.split_whitespace().map(str::to_string).collect(),
                _ => Vec::new(),
            };
            LaunchConfig {
                name: s("name"),
                kind: s("type"),
                launch: Launch {
                    program: PathBuf::from(s("program")),
                    args,
                    cwd,
                    stop_on_entry: c["stopOnEntry"].as_bool().unwrap_or(false),
                    request: if s("request").is_empty() { "launch".into() } else { s("request") },
                    name: s("name"),
                    extra,
                    exact: false,
                },
            }
        })
        .collect()
}

impl Drop for DapClient {
    fn drop(&mut self) {
        if self.dead.is_none() {
            self.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait(c: &mut DapClient, mut f: impl FnMut(&DapEvent) -> bool) -> Vec<DapEvent> {
        let start = Instant::now();
        let mut all = Vec::new();
        loop {
            let evs = c.poll();
            let hit = evs.iter().any(&mut f);
            all.extend(evs);
            if hit {
                return all;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "{all:?}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn breakpoint_stack_variables_step_continue() {
        let dir = std::env::temp_dir().join(format!("turbine-dap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let prog = dir.join("prog.txt");
        std::fs::write(&prog, "print(one)\nx = 1\nprint(two)\nprint(three)\n").unwrap();
        let mut bps = BTreeMap::new();
        bps.insert(prog.clone(), BTreeSet::from([3]));
        let launch = Launch { program: prog.clone(), cwd: dir.clone(), ..Default::default() };
        let mut c = DapClient::with_rpc(crate::fake::fake_debug_adapter().unwrap(), launch, bps);
        let evs = wait(&mut c, |e| matches!(e, DapEvent::Variables { .. }));
        assert!(evs.iter().any(|e| matches!(e, DapEvent::Output { text, .. } if text == "one\n")));
        let frames = evs.iter().find_map(|e| if let DapEvent::Stopped { frames, .. } = e { Some(frames.clone()) } else { None }).unwrap();
        assert_eq!((frames[0].line, frames[0].path.as_deref()), (3, Some(prog.as_path())));
        let vars = evs.iter().find_map(|e| if let DapEvent::Variables { scopes } = e { Some(scopes.clone()) } else { None }).unwrap();
        assert_eq!(vars[0].0, "Locals");
        assert_eq!(vars[0].1[0].value, "3");
        c.step_over();
        let evs = wait(&mut c, |e| matches!(e, DapEvent::Stopped { .. }));
        assert!(evs.iter().any(|e| matches!(e, DapEvent::Output { text, .. } if text == "two\n")));
        c.continue_();
        let evs = wait(&mut c, |e| matches!(e, DapEvent::Terminated));
        assert!(evs.iter().any(|e| matches!(e, DapEvent::Output { text, .. } if text == "three\n")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Real adapters on real programs, a language at a time (they download
/// compilers and adapters through nix): `cargo test -p turbine-services
/// live_ -- --ignored --test-threads=1`.
#[cfg(test)]
mod live {
    use super::*;
    use std::time::{Duration, Instant};

    /// Debug `files[0]` (more files beside it: a project's) for `lang`, a
    /// breakpoint on `line`: it stops there, a variable called `var` among
    /// the top frame's.
    fn debug(lang: &str, files: &[(&str, &str)], line: u32, var: &str) {
        let dir = std::env::temp_dir().join(format!("turbine-live-{lang}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in files {
            std::fs::write(dir.join(name), text).unwrap();
        }
        let file = dir.join(files[0].0);
        let prep = prepare(lang, &file, &dir);
        // (A DOS program's build starts DOSBox-X: on a private X display,
        // never the desktop's.)
        let dos = prep.adapter_lang.is_some();
        let xvfb = dos.then(|| {
            std::process::Command::new("nix")
                .args(["shell", "nixpkgs#xorg.xvfb", "-c", "Xvfb", ":79", "-screen", "0", "1024x768x24"])
                .env_remove("WAYLAND_DISPLAY")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .unwrap()
        });
        if let Some(b) = &prep.build {
            let mut cmd = std::process::Command::new("sh");
            cmd.arg("-c").arg(b).current_dir(&dir);
            if dos {
                cmd.env_remove("WAYLAND_DISPLAY").env("DISPLAY", ":79").env("SDL_AUDIODRIVER", "dummy");
            }
            let out = cmd.output().unwrap();
            assert!(out.status.success(), "build `{b}`: {}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        }
        // (A .NET program is known once it's built.)
        let program = if matches!(lang, "c-sharp" | "fsharp") { dotnet_dll(&dir).unwrap_or(prep.program.clone()) } else { prep.program.clone() };
        let adapter_lang = prep.adapter_lang.clone().unwrap_or_else(|| lang.to_string());
        let (a, nix) = adapter_in(&adapter_lang, &HashMap::new()).unwrap_or_else(|| panic!("no adapter for {lang}"));
        eprintln!("{lang}: {:?} (nix: {nix})", a.argv);
        let launch = Launch { program, cwd: prep.cwd.clone(), extra: prep.extra.clone(), ..Default::default() };
        let bps = BTreeMap::from([(file.clone(), BTreeSet::from([line]))]);
        let mut c = DapClient::start_adapter(&a, launch, bps, &HashMap::new()).unwrap();
        let start = Instant::now();
        let mut log = Vec::new();
        let (mut stopped, mut vars) = (None, None);
        while start.elapsed() < Duration::from_secs(900) && vars.is_none() {
            for e in c.poll() {
                match &e {
                    DapEvent::Stopped { frames, .. } => stopped = frames.first().cloned(),
                    DapEvent::Variables { scopes } if stopped.is_some() => vars = Some(scopes.clone()),
                    DapEvent::Exited(w) | DapEvent::Failed(w) => panic!("{lang}: {w}\n{log:#?}"),
                    DapEvent::Terminated => panic!("{lang}: ended without stopping\n{log:#?}"),
                    _ => {}
                }
                log.push(format!("{e:?}"));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let f = stopped.unwrap_or_else(|| panic!("{lang}: never stopped\n{log:#?}"));
        assert_eq!(f.line, line, "{lang}: stopped at {f:?}");
        let vars = vars.unwrap();
        // (Nim numbers its locals: total_1.)
        let named = |n: &str| {
            let n = n.trim_start_matches(['$', '@']);
            n.eq_ignore_ascii_case(var) || n.rsplit_once('_').is_some_and(|(a, d)| a.eq_ignore_ascii_case(var) && d.chars().all(|c| c.is_ascii_digit()))
        };
        let has = vars.iter().any(|(_, vs)| vs.iter().any(|v| named(&v.name)));
        assert!(has, "{lang}: no `{var}` in {vars:#?}");
        c.stop();
        if let Some(mut x) = xvfb {
            let _ = std::process::Command::new("pkill").args(["-9", "-f", "dosbox-x -fastlaunch -conf"]).status();
            let _ = x.kill();
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore]
    fn live_c() {
        debug("c", &[("prog.c", "#include <stdio.h>\nint main(void) {\n    int total = 0;\n    for (int i = 0; i < 3; i++) total += i;\n    printf(\"%d\\n\", total);\n    return 0;\n}\n")], 5, "total");
    }

    #[test]
    #[ignore]
    fn live_cpp() {
        debug("cpp", &[("prog.cpp", "#include <iostream>\nint main() {\n    int total = 0;\n    for (int i = 0; i < 3; i++) total += i;\n    std::cout << total << std::endl;\n    return 0;\n}\n")], 5, "total");
    }

    #[test]
    #[ignore]
    fn live_rust() {
        debug("rust", &[("prog.rs", "fn main() {\n    let mut total = 0;\n    for i in 0..3 {\n        total += i;\n    }\n    println!(\"{total}\");\n}\n")], 6, "total");
    }

    #[test]
    #[ignore]
    fn live_go() {
        debug("go", &[("main.go", "package main\n\nimport \"fmt\"\n\nfunc main() {\n\ttotal := 0\n\tfor i := 0; i < 3; i++ {\n\t\ttotal += i\n\t}\n\tfmt.Println(total)\n}\n"), ("go.mod", "module prog\n\ngo 1.21\n")], 10, "total");
    }

    #[test]
    #[ignore]
    fn live_python() {
        debug("python", &[("prog.py", "total = 0\nfor i in range(3):\n    total += i\nprint(total)\n")], 4, "total");
    }

    #[test]
    #[ignore]
    fn live_zig() {
        debug("zig", &[("prog.zig", "const std = @import(\"std\");\npub fn main() void {\n    var total: u32 = 0;\n    for (0..3) |i| total += @intCast(i);\n    std.debug.print(\"{d}\\n\", .{total});\n}\n")], 5, "total");
    }

    #[test]
    #[ignore]
    fn live_fortran() {
        debug("fortran", &[("prog.f90", "program prog\n  integer :: total, i\n  total = 0\n  do i = 0, 2\n    total = total + i\n  end do\n  print *, total\nend program prog\n")], 7, "total");
    }

    #[test]
    #[ignore]
    fn live_basic() {
        debug("basic", &[("prog.bas", "DIM total AS INTEGER\ntotal = 0\nFOR i = 0 TO 2\n    total = total + i\nNEXT i\nPRINT total\n")], 6, "total");
    }

    #[test]
    #[ignore]
    fn live_vala() {
        debug("vala", &[("prog.vala", "void main () {\n    int total = 0;\n    for (int i = 0; i < 3; i++) total += i;\n    print (\"%d\\n\", total);\n}\n")], 4, "total");
    }

    #[test]
    #[ignore]
    fn live_pascal() {
        debug("pascal", &[("prog.pas", "program prog;\nvar total, i: integer;\nbegin\n  total := 0;\n  for i := 0 to 2 do\n    total := total + i;\n  writeln(total);\nend.\n")], 7, "total");
    }

    #[test]
    #[ignore]
    fn live_nim() {
        debug("nim", &[("prog.nim", "proc main() =\n  var total = 0\n  for i in 0..2:\n    total += i\n  echo total\n\nmain()\n")], 5, "total");
    }

    #[test]
    #[ignore]
    fn live_d() {
        debug("d", &[("prog.d", "import std.stdio;\nvoid main() {\n    int total = 0;\n    foreach (i; 0 .. 3) total += i;\n    writeln(total);\n}\n")], 5, "total");
    }

    #[test]
    #[ignore]
    fn live_csharp() {
        debug(
            "c-sharp",
            &[
                ("Program.cs", "int total = 0;\nfor (int i = 0; i < 3; i++) total += i;\nSystem.Console.WriteLine(total);\n"),
                ("prog.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net8.0</TargetFramework></PropertyGroup></Project>\n"),
            ],
            3,
            "total",
        );
    }

    #[test]
    #[ignore]
    fn live_javascript() {
        debug("javascript", &[("prog.js", "let total = 0;\nfor (let i = 0; i < 3; i++) total += i;\nconsole.log(total);\n")], 3, "total");
    }

    #[test]
    #[ignore]
    fn live_typescript() {
        debug("typescript", &[("prog.ts", "let total: number = 0;\nfor (let i = 0; i < 3; i++) total += i;\nconsole.log(total);\n")], 3, "total");
    }

    #[test]
    #[ignore]
    fn live_dos_djgpp() {
        debug("c", &[("hello.c", "#include <stdio.h>\n#include <dos.h>\nint main(void) {\n    int total = 0;\n    for (int i = 0; i < 3; i++) total += i;\n    printf(\"total %d\\n\", total);\n    return 0;\n}\n")], 6, "total");
    }

    #[test]
    #[ignore]
    fn live_ruby() {
        debug("ruby", &[("prog.rb", "total = 0\n3.times { |i| total += i }\nputs total\n")], 3, "total");
    }

    #[test]
    #[ignore]
    fn live_ocaml() {
        debug("ocaml", &[("prog.ml", "let () =\n  let total = ref 0 in\n  for i = 0 to 2 do total := !total + i done;\n  print_int !total\n")], 4, "total");
    }
}
