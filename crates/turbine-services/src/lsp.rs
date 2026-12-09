//! A language server client that never blocks: requests return an id at
//! once, and answers, diagnostics and the server's death come back as
//! [`LspEvent`]s from [`LspClient::poll`] on the UI's ticks.

use crate::rpc::{Incoming, RpcProcess, on_path};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Which server to run for a language: the first one installed.
pub fn server_for(lang: &str) -> Option<Vec<String>> {
    all_candidates(lang).into_iter().find(|c| on_path(c[0])).map(|c| c.iter().map(|s| s.to_string()).collect())
}

/// A language's servers: Turbine's own list, else Helix's for it.
fn all_candidates(lang: &str) -> Vec<Vec<&'static str>> {
    let own = candidates(lang);
    if !own.is_empty() {
        return own.iter().map(|c| c.to_vec()).collect();
    }
    turbine_syntax::helix_langs::servers(lang)
}

/// The nixpkgs attribute holding a program Helix names (most are the
/// program's own name).
fn nix_attr_for(program: &str) -> String {
    match program {
        "haskell-language-server-wrapper" => "haskell-language-server",
        "vscode-json-language-server" | "vscode-css-language-server" | "vscode-html-language-server" | "vscode-eslint-language-server" => "vscode-langservers-extracted",
        "docker-langserver" => "dockerfile-language-server",
        "ada_language_server" => "ada-language-server",
        "elixir-ls" | "language_server.sh" => "elixir-ls",
        "erlang_ls" => "erlang-ls",
        "nimlangserver" => "nimlangserver",
        "OmniSharp" | "omnisharp" => "omnisharp-roslyn",
        "pylsp" => "python3Packages.python-lsp-server",
        "ruff" => "ruff",
        "tailwindcss-language-server" => "tailwindcss-language-server",
        "vscode-langservers-extracted" => "vscode-langservers-extracted",
        "ocamllsp" => "ocamlPackages.ocaml-lsp",
        "teal-language-server" => "luaPackages.teal-language-server",
        "gdscript" => "godot",
        p => p,
    }
    .to_string()
}

/// Which server to run in a project: the first one on its PATH (direnv's,
/// else the process's); none installed, its nixpkgs package through
/// `nix shell` when there's nix (nothing installed for it). The bool:
/// it comes from nixpkgs (its first start downloads it).
pub fn server_in(lang: &str, env: &HashMap<String, String>) -> Option<(Vec<String>, bool)> {
    let cands = all_candidates(lang);
    if let Some(c) = cands.iter().find(|c| crate::env::find_program(c[0], env).is_some()) {
        return Some((c.iter().map(|s| s.to_string()).collect(), false));
    }
    if crate::env::has_nix() {
        let argv: Vec<String> = cands.first()?.iter().map(|s| s.to_string()).collect();
        // (Turbine's table names the package; else, for Helix's servers,
        // its program's name in nixpkgs.)
        let pkg = match install_table(lang) {
            Some((_, pkg, _)) => pkg.to_string(),
            None => nix_attr_for(&argv[0]),
        };
        return Some((crate::env::nix_shell(&pkg, &argv), true));
    }
    None
}

/// The language servers Turbine knows for a language (their programs).
pub fn server_names(lang: &str) -> Vec<&'static str> {
    all_candidates(lang).into_iter().map(|c| c[0]).collect()
}

fn candidates(lang: &str) -> &'static [&'static [&'static str]] {
    // (Each language's servers, best first. `{data}`: a folder of the
    // server's own for this project, in Turbine's cache.)
    let candidates: &[&[&str]] = match lang {
        "bash" => &[&["bash-language-server", "start"]],
        "python" => &[&["basedpyright-langserver", "--stdio"], &["pyright-langserver", "--stdio"], &["pylsp"], &["ruff", "server"]],
        "javascript" | "typescript" | "tsx" => &[&["typescript-language-server", "--stdio"]],
        "rust" => &[&["rust-analyzer"]],
        "go" => &[&["gopls"]],
        // (clang-tidy's checks, the includes it adds, the whole signature in completions.)
        "c" | "cpp" => &[&["clangd", "--background-index", "--clang-tidy", "--header-insertion=iwyu", "--completion-style=detailed", "--function-arg-placeholders=false"]],
        "java" => &[&["jdtls", "-data", "{data}"]],
        "ruby" => &[&["ruby-lsp"], &["solargraph", "stdio"]],
        "lua" => &[&["lua-language-server"]],
        "json" => &[&["vscode-json-language-server", "--stdio"], &["vscode-json-languageserver", "--stdio"]],
        "yaml" => &[&["yaml-language-server", "--stdio"]],
        "toml" => &[&["taplo", "lsp", "stdio"]],
        "html" => &[&["vscode-html-language-server", "--stdio"], &["superhtml", "lsp"]],
        "css" | "scss" | "less" => &[&["vscode-css-language-server", "--stdio"]],
        "markdown" => &[&["marksman", "server"], &["markdown-oxide"]],
        "nix" => &[&["nixd"], &["nil"]],
        "zig" => &[&["zls"]],
        "haskell" => &[&["haskell-language-server-wrapper", "--lsp"]],
        "ocaml" => &[&["ocamllsp"]],
        "elixir" => &[&["elixir-ls"], &["lexical"], &["nextls", "--stdio"]],
        "kotlin" => &[&["kotlin-language-server"]],
        "c-sharp" => &[&["csharp-ls"], &["OmniSharp", "-lsp"]],
        "php" => &[&["intelephense", "--stdio"], &["phpactor", "language-server"]],
        "swift" => &[&["sourcekit-lsp"]],
        "dart" => &[&["dart", "language-server", "--protocol=lsp"]],
        "qml" | "qmljs" => &[&["qmlls"]],
        "sql" => &[&["sqls"]],
        "fish" => &[&["fish-lsp", "start"]],
        "nu" => &[&["nu", "--lsp"]],
        "svelte" => &[&["svelteserver", "--stdio"]],
        "vue" => &[&["vue-language-server", "--stdio"]],
        "astro" => &[&["astro-ls", "--stdio"]],
        "gleam" => &[&["gleam", "lsp"]],
        "elm" => &[&["elm-language-server"]],
        "typst" => &[&["tinymist"]],
        "latex" | "bibtex" => &[&["texlab"]],
        "cmake" => &[&["neocmakelsp", "--stdio"], &["cmake-language-server"]],
        "dockerfile" => &[&["docker-langserver", "--stdio"]],
        "hcl" => &[&["terraform-ls", "serve"]],
        "graphql" => &[&["graphql-lsp", "server", "-m", "stream"]],
        "scala" => &[&["metals"]],
        "clojure" => &[&["clojure-lsp"]],
        "erlang" => &[&["elp", "server"], &["erlang_ls"]],
        "fsharp" => &[&["fsautocomplete", "--adaptive-lsp-server-enabled"]],
        "d" => &[&["serve-d"]],
        "crystal" => &[&["crystalline"]],
        "nim" => &[&["nimlangserver"]],
        "odin" => &[&["ols"]],
        "v" => &[&["v-analyzer"]],
        "purescript" => &[&["purescript-language-server", "--stdio"]],
        "perl" => &[&["perlnavigator", "--stdio"]],
        "r" => &[&["R", "--slave", "-e", "languageserver::run()"]],
        "julia" => &[&["julia", "--startup-file=no", "-e", "using LanguageServer; runserver()"]],
        "glsl" => &[&["glsl_analyzer"]],
        "wgsl" => &[&["wgsl-analyzer"]],
        "solidity" => &[&["solc", "--lsp"]],
        "verilog" => &[&["verible-verilog-ls"]],
        "vhdl" => &[&["vhdl_ls"]],
        "lean" => &[&["lake", "serve"]],
        "gdscript" => &[],
        "just" => &[&["just-lsp"]],
        // (bensh's own: `bensh --lsp`, with fallback to legacy `tessh --lsp`.)
        "bensh" | "tessh" => &[&["bensh", "--lsp"], &["tessh", "--lsp"]],
        "awk" => &[&["awk-language-server"]],
        "hare" => &[],
        "jsonnet" => &[&["jsonnet-language-server"]],
        "nickel" => &[&["nls"]],
        "dhall" => &[&["dhall-lsp-server"]],
        "prisma" => &[&["prisma-language-server", "--stdio"]],
        "powershell" => &[],
        "groovy" => &[&["groovy-language-server"]],
        "ada" => &[&["ada_language_server"]],
        "fortran" => &[&["fortls"]],
        "pascal" => &[&["pasls"]],
        "racket" => &[&["racket", "-l", "racket-langserver"]],
        "tcl" => &[],
        "xml" => &[&["lemminx"]],
        "proto" | "protobuf" => &[&["protols"], &["buf", "lsp", "serve"]],
        "rego" => &[&["regal", "language-server"]],
        "meson" => &[&["mesonlsp", "--lsp"]],
        "hyprlang" => &[&["hyprls"]],
        "nasm" | "gas" | "asm" => &[&["asm-lsp"]],
        "beancount" => &[&["beancount-language-server"]],
        "slint" => &[&["slint-lsp"]],
        "templ" => &[&["templ", "lsp"]],
        "starlark" | "bzl" => &[&["starpls"]],
        "helm" => &[&["helm_ls", "serve"]],
        "vim" => &[&["vim-language-server", "--stdio"]],
        "make" | "autoconf" => &[&["autotools-language-server"]],
        _ => &[],
    };
    candidates
}

/// How to install a language's server: (server, shell command). With Nix
/// on the PATH it's a `nix profile install`, else the server's own way.
pub fn install_command(lang: &str) -> Option<(&'static str, String)> {
    let Some((server, nixpkg, other)) = install_table(lang) else {
        // (A server only Helix names: its nixpkgs package, when there's Nix.)
        let first = all_candidates(lang).first().map(|c| c[0])?;
        let has_nix = crate::env::has_nix();
        return has_nix.then(|| (first, format!("nix profile install nixpkgs#{}", nix_attr_for(first))));
    };
    let has_nix = crate::env::has_nix();
    if has_nix {
        // (An expression's packages aren't one installable: none to offer.)
        if nixpkg.starts_with("expr:") {
            return (!other.is_empty()).then(|| (server, other.to_string()));
        }
        Some((server, format!("nix profile install {}", nixpkg.split_whitespace().map(|p| format!("nixpkgs#{p}")).collect::<Vec<_>>().join(" "))))
    } else if !other.is_empty() {
        Some((server, other.to_string()))
    } else {
        None
    }
}

/// (server, nixpkgs attribute(s) holding the first candidate's program,
/// the other way to install it).
fn install_table(lang: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match lang {
        "bash" => ("bash-language-server", "bash-language-server", "npm install -g bash-language-server"),
        "python" => ("basedpyright", "basedpyright", "pip install --user basedpyright"),
        "javascript" | "typescript" | "tsx" => ("typescript-language-server", "typescript-language-server", "npm install -g typescript-language-server typescript"),
        "rust" => ("rust-analyzer", "rust-analyzer", "rustup component add rust-analyzer"),
        "go" => ("gopls", "gopls", "go install golang.org/x/tools/gopls@latest"),
        "c" | "cpp" => ("clangd", "clang-tools", "sudo apt install clangd"),
        "java" => ("jdtls", "jdt-language-server", ""),
        "ruby" => ("ruby-lsp", "ruby-lsp", "gem install ruby-lsp"),
        "lua" => ("lua-language-server", "lua-language-server", ""),
        "json" | "html" | "css" | "scss" | "less" => ("vscode-langservers-extracted", "vscode-langservers-extracted", "npm install -g vscode-langservers-extracted"),
        "yaml" => ("yaml-language-server", "yaml-language-server", "npm install -g yaml-language-server"),
        "toml" => ("taplo", "taplo", "cargo install taplo-cli --locked --features lsp"),
        "markdown" => ("marksman", "marksman", ""),
        "nix" => ("nixd", "nixd nixfmt", ""),
        "zig" => ("zls", "zls", ""),
        "haskell" => ("haskell-language-server", "haskell-language-server", "ghcup install hls"),
        "ocaml" => ("ocaml-lsp", "ocamlPackages.ocaml-lsp", "opam install ocaml-lsp-server"),
        "elixir" => ("elixir-ls", "elixir-ls", ""),
        "kotlin" => ("kotlin-language-server", "kotlin-language-server", ""),
        "c-sharp" => ("csharp-ls", "csharp-ls", "dotnet tool install --global csharp-ls"),
        "php" => ("intelephense", "intelephense", "npm install -g intelephense"),
        "swift" => ("sourcekit-lsp", "sourcekit-lsp", ""),
        "dart" => ("dart", "dart", ""),
        "qml" | "qmljs" => ("qmlls", "kdePackages.qtdeclarative", ""),
        "sql" => ("sqls", "sqls", "go install github.com/sqls-server/sqls@latest"),
        "fish" => ("fish-lsp", "fish-lsp", "npm install -g fish-lsp"),
        "nu" => ("nushell", "nushell", ""),
        "svelte" => ("svelte-language-server", "svelte-language-server", "npm install -g svelte-language-server"),
        "vue" => ("vue-language-server", "vue-language-server", "npm install -g @vue/language-server"),
        "astro" => ("astro-language-server", "astro-language-server", "npm install -g @astrojs/language-server"),
        "gleam" => ("gleam", "gleam", ""),
        "elm" => ("elm-language-server", "elmPackages.elm-language-server", "npm install -g @elm-tooling/elm-language-server"),
        "typst" => ("tinymist", "tinymist", "cargo install tinymist"),
        "latex" | "bibtex" => ("texlab", "texlab", "cargo install texlab"),
        "cmake" => ("neocmakelsp", "neocmakelsp", "cargo install neocmakelsp"),
        "dockerfile" => ("docker-langserver", "dockerfile-language-server", "npm install -g dockerfile-language-server-nodejs"),
        "hcl" => ("terraform-ls", "terraform-ls", ""),
        "scala" => ("metals", "metals", "cs install metals"),
        "clojure" => ("clojure-lsp", "clojure-lsp", ""),
        "erlang" => ("elp", "erlang-language-platform", ""),
        "fsharp" => ("fsautocomplete", "fsautocomplete", "dotnet tool install --global fsautocomplete"),
        "d" => ("serve-d", "serve-d", ""),
        "crystal" => ("crystalline", "crystalline", ""),
        "nim" => ("nimlangserver", "nimlangserver", "nimble install nimlangserver"),
        "odin" => ("ols", "ols", ""),
        "perl" => ("perlnavigator", "perlnavigator", "npm install -g perlnavigator-server"),
        "r" => ("languageserver", "expr:rWrapper.override { packages = [ rPackages.languageserver ]; }", ""),
        "glsl" => ("glsl_analyzer", "glsl_analyzer", ""),
        "wgsl" => ("wgsl-analyzer", "wgsl-analyzer", ""),
        "solidity" => ("solc", "solc", ""),
        "vhdl" => ("vhdl_ls", "vhdl-ls", "cargo install vhdl_ls"),
        "verilog" => ("verible", "verible", ""),
        "lean" => ("lean", "lean4", ""),
        "jsonnet" => ("jsonnet-language-server", "jsonnet-language-server", ""),
        "nickel" => ("nls", "nls", ""),
        "dhall" => ("dhall-lsp-server", "haskellPackages.dhall-lsp-server", ""),
        "prisma" => ("prisma-language-server", "prisma-language-server", ""),
        "groovy" => ("groovy-language-server", "groovy-language-server", ""),
        "fortran" => ("fortls", "fortls", "pip install --user fortls"),
        "racket" => ("racket-langserver", "racket", "raco pkg install racket-langserver"),
        "just" => ("just-lsp", "just-lsp", "cargo install just-lsp"),
        "awk" => ("awk-language-server", "awk-language-server", ""),
        "xml" => ("lemminx", "lemminx", ""),
        "proto" | "protobuf" => ("protols", "protols", "cargo install protols"),
        "rego" => ("regal", "regal", ""),
        "meson" => ("mesonlsp", "mesonlsp", ""),
        "hyprlang" => ("hyprls", "hyprls", ""),
        "nasm" | "gas" | "asm" => ("asm-lsp", "asm-lsp", "cargo install asm-lsp"),
        "beancount" => ("beancount-language-server", "beancount-language-server", ""),
        "slint" => ("slint-lsp", "slint-lsp", ""),
        "templ" => ("templ", "templ", ""),
        "starlark" | "bzl" => ("starpls", "starpls", ""),
        "helm" => ("helm_ls", "helm-ls", ""),
        "vim" => ("vim-language-server", "vim-language-server", ""),
        "make" | "autoconf" => ("autotools-language-server", "autotools-language-server", ""),
        _ => return None,
    })
}

/// The LSP language id for one of Turbine's language names.
pub fn language_id(lang: &str) -> &str {
    match lang {
        "bash" => "shellscript",
        "tsx" => "typescriptreact",
        "c-sharp" => "csharp",
        "hcl" => "terraform",
        "make" => "makefile",
        "protobuf" => "proto",
        l => l,
    }
}

/// The project folder a file belongs to: the nearest folder up from it with
/// a version-control or build marker, else the file's own folder.
pub fn project_root(file: &Path) -> PathBuf {
    // (Asked often — each editor, each tick — and it walks up the disk:
    // kept a few seconds, so a new marker file is still noticed.)
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    static MEMO: OnceLock<Mutex<HashMap<PathBuf, (PathBuf, Instant)>>> = OnceLock::new();
    let memo = MEMO.get_or_init(Default::default);
    if let Some((r, t)) = memo.lock().ok().and_then(|m| m.get(file).cloned()) {
        if t.elapsed() < Duration::from_secs(10) {
            return r;
        }
    }
    let r = project_root_uncached(file);
    if let Ok(mut m) = memo.lock() {
        if m.len() > 4096 {
            m.clear();
        }
        m.insert(file.to_path_buf(), (r.clone(), Instant::now()));
    }
    r
}

fn project_root_uncached(file: &Path) -> PathBuf {
    // (On another host: its workspace folder holding the file, or the
    // file's own; the host isn't asked, this is called on the UI thread.)
    if !turbine_host::fs::local() {
        let start = file.parent().unwrap_or(Path::new("/"));
        return turbine_host::workspace().into_iter().filter(|r| file.starts_with(r)).max_by_key(|r| r.as_os_str().len()).unwrap_or_else(|| start.to_path_buf());
    }
    const MARKERS: &[&str] = &[
        ".git", "Cargo.toml", "package.json", "go.mod", "pyproject.toml", "setup.py", "flake.nix", "CMakeLists.txt",
        "Makefile", "build.gradle", "pom.xml", "Gemfile", "mix.exs", "deno.json", ".hg",
    ];
    let start = file.parent().unwrap_or(Path::new("."));
    let mut dir = Some(start);
    // The outermost Cargo workspace wins over a member crate.
    let mut found: Option<PathBuf> = None;
    while let Some(d) = dir {
        // (Above the first project, only a Cargo workspace holding it counts:
        // a stray Makefile in /tmp isn't the project.)
        let counts = match &found {
            None => MARKERS.iter().any(|m| d.join(m).exists()),
            Some(_) => d.join("Cargo.toml").exists() && std::fs::read_to_string(d.join("Cargo.toml")).is_ok_and(|t| t.contains("[workspace]")),
        };
        if counts {
            let is_git = d.join(".git").exists();
            found = Some(d.to_path_buf());
            if is_git {
                break;
            }
        } else if found.is_some() && d.join(".git").exists() {
            break;
        }
        dir = d.parent();
    }
    found.unwrap_or_else(|| start.to_path_buf())
}

/// An edit for incremental sync: the range it replaced, (line, UTF-16
/// column), in the text before it; its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextChange {
    pub start: (u32, u32),
    pub end: (u32, u32),
    pub text: String,
}

pub fn path_to_uri(p: &Path) -> String {
    let abs = if turbine_host::fs::local() { std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()) } else { p.to_path_buf() };
    let s = abs.to_string_lossy().replace('\\', "/");
    let mut out = String::from("file://");
    if !s.starts_with('/') {
        out.push('/');
    }
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' | b':' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let s = String::from_utf8_lossy(&out).into_owned();
    // file:///C:/x: on Windows C:/x; a Windows host's here, /C:/x (its
    // drive in capitals, as some servers write it small).
    if cfg!(windows) && s.len() > 2 && s.as_bytes()[2] == b':' {
        return Some(PathBuf::from(&s[1..]));
    }
    Some(turbine_host::host_path(&s))
}

/// UTF-16 column of a byte offset in a line (what LSP counts).
pub fn utf16_col(line: &str, byte: usize) -> u32 {
    line[..byte.min(line.len())].encode_utf16().count() as u32
}

/// Byte offset in a line of a UTF-16 column.
pub fn byte_of_utf16(line: &str, col: u32) -> usize {
    let mut n = 0u32;
    for (i, c) in line.char_indices() {
        if n >= col {
            return i;
        }
        n += c.len_utf16() as u32;
    }
    line.len()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub line: u32,
    /// UTF-16 units.
    pub character: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub start: Pos,
    pub end: Pos,
    /// 1 error, 2 warning, 3 information, 4 hint.
    pub severity: u8,
    pub message: String,
    pub source: String,
    /// As the server sent it (code actions get it back as context).
    pub raw: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompletionItem {
    pub label: String,
    /// Text to insert (replacing the word before the cursor).
    pub insert: String,
    pub detail: String,
    pub kind: u8,
    /// Where the server says the insert goes from (its textEdit's start),
    /// when it says: a shell's `--col` or `src/fo` is more than a word.
    pub start: Option<Pos>,
    /// What to match what's typed against (filterText), when not the label.
    pub filter: Option<String>,
    /// `insert` is snippet syntax ($1, ${2:name}): Tab goes through it.
    pub snippet: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub path: PathBuf,
    pub start: Pos,
}

/// Edits to one file: (start, end, new text).
pub type TextEdits = Vec<(Pos, Pos, String)>;
/// Edits to several files.
pub type WorkspaceEdit = Vec<(PathBuf, TextEdits)>;

/// A quick fix or refactoring the server offers.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeAction {
    pub title: String,
    pub kind: String,
    pub preferred: bool,
    pub edit: Option<WorkspaceEdit>,
    /// A command to run on the server (after the edit, if any).
    pub command: Option<Value>,
    /// The action as sent (to resolve it when it came without its edit).
    pub raw: Value,
}

/// Signature help: the call's signature, and the active parameter's byte
/// range in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Signature {
    pub label: String,
    pub active: Option<(usize, usize)>,
    pub doc: String,
}

/// A symbol anywhere in the project.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceSymbol {
    pub name: String,
    pub kind: u8,
    pub container: String,
    pub path: PathBuf,
    pub start: Pos,
}

#[derive(Debug)]
pub enum LspEvent {
    Ready,
    Diagnostics { path: PathBuf, items: Vec<Diagnostic> },
    Completion { id: i64, items: Vec<CompletionItem> },
    Hover { id: i64, text: String },
    Definition { id: i64, locations: Vec<Location> },
    References { id: i64, locations: Vec<Location> },
    /// A rename's edits: per file, (start, end, new text), in the order given.
    Rename { id: i64, edits: Vec<(PathBuf, Vec<(Pos, Pos, String)>)> },
    Formatting { id: i64, edits: TextEdits },
    CodeActions { id: i64, actions: Vec<CodeAction> },
    CodeActionResolved { id: i64, action: CodeAction },
    Signature { id: i64, sig: Option<Signature> },
    /// Inlay hints: (where, text, padding before, padding after).
    InlayHints { id: i64, hints: Vec<(Pos, String, bool, bool)> },
    /// Call hierarchy: the items at a place (prepare), and the calls into
    /// or out of one: (the other item, where the calls are).
    CallItems { id: i64, items: Vec<CallItem> },
    Calls { id: i64, calls: Vec<(CallItem, Vec<Pos>)> },
    /// Code lenses (a line's "3 references", "▶ Run | Debug").
    CodeLenses { id: i64, lenses: Vec<CodeLens> },
    CodeLensResolved { id: i64, lens: CodeLens },
    /// Semantic tokens: (line, start, length in UTF-16 units, token type).
    SemanticTokens { id: i64, tokens: Vec<(u32, u32, u32, String)> },
    WorkspaceSymbols { id: i64, symbols: Vec<WorkspaceSymbol> },
    /// The server asks to apply edits (after a command it ran).
    ApplyEdit { edits: WorkspaceEdit },
    /// The server asks for its hints and colours to be fetched again.
    Refresh,
    /// A request failed (or got an error back).
    Failed { id: i64, message: String },
    Log(String),
    Exited(String),
}

/// A function (or method...) in a call hierarchy: its name, detail, kind
/// (LSP's SymbolKind), where its name is, and the item as the server sent
/// it (to ask for its calls).
#[derive(Clone, Debug, PartialEq)]
pub struct CallItem {
    pub name: String,
    pub detail: String,
    pub kind: u32,
    pub path: PathBuf,
    pub at: Pos,
    pub raw: Value,
}

fn call_item(v: &Value) -> Option<CallItem> {
    let range = if v["selectionRange"].is_object() { &v["selectionRange"] } else { &v["range"] };
    Some(CallItem {
        name: v["name"].as_str()?.to_string(),
        detail: v["detail"].as_str().unwrap_or("").to_string(),
        kind: v["kind"].as_u64().unwrap_or(12) as u32,
        path: uri_to_path(v["uri"].as_str()?)?,
        at: pos(&range["start"]),
        raw: v.clone(),
    })
}

/// A code lens: its line, its title and command (once resolved), and the
/// lens as the server sent it (to resolve).
#[derive(Clone, Debug, PartialEq)]
pub struct CodeLens {
    pub line: u32,
    pub title: Option<String>,
    pub command: Option<Value>,
    pub raw: Value,
}

fn code_lens(v: &Value) -> CodeLens {
    let command = v.get("command").filter(|c| c.is_object()).cloned();
    CodeLens { line: v["range"]["start"]["line"].as_u64().unwrap_or(0) as u32, title: command.as_ref().and_then(|c| c["title"].as_str()).map(String::from), command, raw: v.clone() }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Initialize,
    Completion,
    Hover,
    Definition,
    References,
    Rename,
    Formatting,
    CodeAction,
    CodeActionResolve,
    SignatureHelp,
    InlayHint,
    CallPrepare,
    Calls,
    CodeLens,
    CodeLensResolve,
    SemanticTokens,
    WorkspaceSymbol,
    Other,
}

pub struct LspClient {
    rpc: RpcProcess,
    pub root: PathBuf,
    pub lang: String,
    next_id: i64,
    pending: HashMap<i64, Kind>,
    ready: bool,
    /// Notifications waiting for `initialized`.
    queued: Vec<Value>,
    open: HashMap<String, i64>,
    /// Which document each open file's text came from (its uid).
    sent_uid: HashMap<String, u64>,
    dead: Option<String>,
    /// The semantic token types the server uses (from its capabilities).
    legend: Vec<String>,
    /// What the server said it can do.
    pub capabilities: Value,
    /// Its settings (lsp_settings): sent once it's up, and asked for by section.
    settings: Value,
}

impl LspClient {
    pub fn start(argv: &[String], root: &Path, lang: &str) -> std::io::Result<LspClient> {
        let argv = crate::lsp_settings::fill_data(argv, root);
        let (init, settings) = crate::lsp_settings::for_server(&crate::lsp_settings::program(&argv), root);
        Ok(Self::with_rpc_settings(RpcProcess::spawn(&argv, Some(root))?, root, lang, init, settings))
    }

    /// Started in the project's environment (direnv's variables).
    pub fn start_env(argv: &[String], root: &Path, lang: &str, env: &HashMap<String, String>) -> std::io::Result<LspClient> {
        let argv = crate::lsp_settings::fill_data(argv, root);
        let (init, settings) = crate::lsp_settings::for_server(&crate::lsp_settings::program(&argv), root);
        Ok(Self::with_rpc_settings(RpcProcess::spawn_env(&argv, Some(root), env)?, root, lang, init, settings))
    }

    /// A client over an already connected server.
    pub fn with_rpc(rpc: RpcProcess, root: &Path, lang: &str) -> LspClient {
        Self::with_rpc_settings(rpc, root, lang, Value::Null, Value::Null)
    }

    /// The same, with the server's initializationOptions and settings.
    pub fn with_rpc_settings(rpc: RpcProcess, root: &Path, lang: &str, init: Value, settings: Value) -> LspClient {
        let mut c = LspClient {
            rpc,
            root: root.to_path_buf(),
            lang: lang.into(),
            next_id: 1,
            pending: HashMap::new(),
            ready: false,
            queued: Vec::new(),
            sent_uid: HashMap::new(),
            open: HashMap::new(),
            dead: None,
            legend: Vec::new(),
            capabilities: Value::Null,
            settings,
        };
        let root_uri = path_to_uri(root);
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        c.request_kind(
            Kind::Initialize,
            "initialize",
            json!({
                "processId": std::process::id(),
                "clientInfo": {"name": "Turbine", "version": env!("CARGO_PKG_VERSION")},
                "rootUri": root_uri,
                "workspaceFolders": [{"uri": root_uri, "name": name}],
                "initializationOptions": init,
                "capabilities": {
                    "general": {"positionEncodings": ["utf-16"]},
                    "textDocument": {
                        "synchronization": {"didSave": true, "dynamicRegistration": false},
                        "publishDiagnostics": {"relatedInformation": false},
                        "completion": {"completionItem": {"snippetSupport": true, "documentationFormat": ["markdown", "plaintext"]}},
                        // (Markdown first: servers then send code in fenced,
                        // language-tagged blocks the tooltips colour.)
                        "hover": {"contentFormat": ["markdown", "plaintext"]},
                        "definition": {"linkSupport": false},
                        "declaration": {"linkSupport": false},
                        "typeDefinition": {"linkSupport": false},
                        "implementation": {"linkSupport": false},
                        "references": {},
                        "rename": {"prepareSupport": false},
                        "formatting": {},
                        "codeAction": {
                            "codeActionLiteralSupport": {"codeActionKind": {"valueSet": ["", "quickfix", "refactor", "refactor.extract", "refactor.inline", "refactor.rewrite", "source", "source.organizeImports"]}},
                            "resolveSupport": {"properties": ["edit"]},
                            "dataSupport": true,
                            "isPreferredSupport": true
                        },
                        "signatureHelp": {"signatureInformation": {"documentationFormat": ["markdown", "plaintext"], "parameterInformation": {"labelOffsetSupport": true}}},
                        "inlayHint": {},
                        "codeLens": {},
                        "callHierarchy": {},
                        "semanticTokens": {
                            "requests": {"full": true},
                            "tokenTypes": ["namespace", "type", "class", "enum", "interface", "struct", "typeParameter", "parameter", "variable", "property", "enumMember", "event", "function", "method", "macro", "keyword", "modifier", "comment", "string", "number", "regexp", "operator", "decorator"],
                            "tokenModifiers": [],
                            "formats": ["relative"]
                        }
                    },
                    "workspace": {"workspaceFolders": true, "configuration": true, "didChangeConfiguration": {"dynamicRegistration": false}, "applyEdit": true, "symbol": {}, "workspaceEdit": {"documentChanges": true}, "inlayHint": {"refreshSupport": true}, "semanticTokens": {"refreshSupport": true}, "codeLens": {"refreshSupport": true}},
                    // (rust-analyzer sends only the lenses whose commands
                    // the client says it runs: these Turbine does.)
                    "experimental": {"commands": {"commands": ["rust-analyzer.runSingle", "rust-analyzer.debugSingle", "rust-analyzer.showReferences", "rust-analyzer.gotoLocation"]}}
                }
            }),
        );
        c
    }

    pub fn name(&self) -> &str {
        &self.rpc.name
    }

    /// Its process id (None: in-process, or over TCP elsewhere).
    pub fn pid(&self) -> Option<u32> {
        self.rpc.pid()
    }

    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn dead(&self) -> Option<&str> {
        self.dead.as_deref()
    }

    pub fn is_open(&self, path: &Path) -> bool {
        self.open.contains_key(&path_to_uri(path))
    }

    fn request_kind(&mut self, kind: Kind, method: &str, params: Value) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        self.pending.insert(id, kind);
        self.rpc.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        id
    }

    fn notify(&mut self, method: &str, params: Value) {
        let msg = json!({"jsonrpc": "2.0", "method": method, "params": params});
        if self.ready {
            self.rpc.send(msg);
        } else {
            self.queued.push(msg);
        }
    }

    pub fn did_open(&mut self, path: &Path, version: i64, text: &str) {
        let uri = path_to_uri(path);
        self.open.insert(uri.clone(), version);
        let lang = language_id(&self.lang).to_string();
        self.notify("textDocument/didOpen", json!({"textDocument": {"uri": uri, "languageId": lang, "version": version, "text": text}}));
    }

    /// How the server takes changes: 2 the edits (incremental), else the
    /// whole text.
    fn sync_kind(&self) -> u64 {
        let s = &self.capabilities["textDocumentSync"];
        s.as_u64().or_else(|| s["change"].as_u64()).unwrap_or(1)
    }

    /// A document's changes to the server: just its edits since the last
    /// version sent when the server takes them and `edits` knows them all
    /// (the same document, `uid`, as sent before), else its whole text.
    pub fn sync(&mut self, path: &Path, version: i64, uid: u64, edits: impl FnOnce(i64) -> Option<Vec<TextChange>>, full: impl FnOnce() -> String) {
        let uri = path_to_uri(path);
        let last = self.open.get(&uri).copied();
        let same = self.sent_uid.get(&uri) == Some(&uid);
        if last == Some(version) && same {
            return;
        }
        let changes = match last.filter(|_| same && self.sync_kind() == 2).and_then(edits) {
            Some(cs) if cs.is_empty() => return,
            Some(cs) => cs
                .into_iter()
                .map(|c| json!({"range": {"start": {"line": c.start.0, "character": c.start.1}, "end": {"line": c.end.0, "character": c.end.1}}, "text": c.text}))
                .collect(),
            None => vec![json!({"text": full()})],
        };
        self.open.insert(uri.clone(), version);
        self.sent_uid.insert(uri.clone(), uid);
        self.notify("textDocument/didChange", json!({"textDocument": {"uri": uri, "version": version}, "contentChanges": changes}));
    }

    /// Which document (its uid) was opened at a path, for `sync`.
    pub fn opened_as(&mut self, path: &Path, uid: u64) {
        self.sent_uid.insert(path_to_uri(path), uid);
    }

    pub fn did_change(&mut self, path: &Path, version: i64, text: &str) {
        let uri = path_to_uri(path);
        if self.open.get(&uri) == Some(&version) {
            return;
        }
        self.open.insert(uri.clone(), version);
        self.notify(
            "textDocument/didChange",
            json!({"textDocument": {"uri": uri, "version": version}, "contentChanges": [{"text": text}]}),
        );
    }

    pub fn did_save(&mut self, path: &Path) {
        self.notify("textDocument/didSave", json!({"textDocument": {"uri": path_to_uri(path)}}));
    }

    pub fn did_close(&mut self, path: &Path) {
        let uri = path_to_uri(path);
        if self.open.remove(&uri).is_some() {
            self.notify("textDocument/didClose", json!({"textDocument": {"uri": uri}}));
        }
    }

    fn at(path: &Path, pos: Pos) -> Value {
        json!({"textDocument": {"uri": path_to_uri(path)}, "position": {"line": pos.line, "character": pos.character}})
    }

    pub fn completion(&mut self, path: &Path, pos: Pos) -> i64 {
        self.request_kind(Kind::Completion, "textDocument/completion", Self::at(path, pos))
    }

    pub fn hover(&mut self, path: &Path, pos: Pos) -> i64 {
        self.request_kind(Kind::Hover, "textDocument/hover", Self::at(path, pos))
    }

    pub fn definition(&mut self, path: &Path, pos: Pos) -> i64 {
        self.request_kind(Kind::Definition, "textDocument/definition", Self::at(path, pos))
    }

    /// Declaration, type definition or implementations ("declaration",
    /// "typeDefinition", "implementation"): places, as Definition's.
    pub fn locations(&mut self, method: &str, path: &Path, pos: Pos) -> i64 {
        self.request_kind(Kind::Definition, &format!("textDocument/{method}"), Self::at(path, pos))
    }

    /// Requests sent and not answered yet.
    pub fn references(&mut self, path: &Path, pos: Pos) -> i64 {
        let mut p = Self::at(path, pos);
        p["context"] = json!({"includeDeclaration": true});
        self.request_kind(Kind::References, "textDocument/references", p)
    }

    pub fn rename(&mut self, path: &Path, pos: Pos, new_name: &str) -> i64 {
        let mut p = Self::at(path, pos);
        p["newName"] = json!(new_name);
        self.request_kind(Kind::Rename, "textDocument/rename", p)
    }

    pub fn formatting(&mut self, path: &Path, tab_size: u32, spaces: bool) -> i64 {
        let p = json!({"textDocument": {"uri": path_to_uri(path)}, "options": {"tabSize": tab_size, "insertSpaces": spaces}});
        self.request_kind(Kind::Formatting, "textDocument/formatting", p)
    }

    /// Actions for a range, with the diagnostics there as context.
    pub fn code_actions(&mut self, path: &Path, start: Pos, end: Pos, diagnostics: Vec<Value>) -> i64 {
        let p = json!({
            "textDocument": {"uri": path_to_uri(path)},
            "range": {"start": {"line": start.line, "character": start.character}, "end": {"line": end.line, "character": end.character}},
            "context": {"diagnostics": diagnostics}
        });
        self.request_kind(Kind::CodeAction, "textDocument/codeAction", p)
    }

    pub fn resolve_code_action(&mut self, raw: &Value) -> i64 {
        self.request_kind(Kind::CodeActionResolve, "codeAction/resolve", raw.clone())
    }

    /// Run a command on the server (it may answer with workspace/applyEdit).
    pub fn execute_command(&mut self, command: &Value) {
        let p = json!({"command": command["command"], "arguments": command.get("arguments").cloned().unwrap_or(json!([]))});
        self.request_kind(Kind::Other, "workspace/executeCommand", p);
    }

    pub fn signature_help(&mut self, path: &Path, pos: Pos) -> i64 {
        self.request_kind(Kind::SignatureHelp, "textDocument/signatureHelp", Self::at(path, pos))
    }

    /// Inlay hints from the start of `from_line` to `to_col` (UTF-16, at
    /// most the line's length: gopls refuses a column past its end) on
    /// `to_line`.
    pub fn inlay_hints(&mut self, path: &Path, from_line: u32, to_line: u32, to_col: u32) -> i64 {
        let p = json!({"textDocument": {"uri": path_to_uri(path)}, "range": {"start": {"line": from_line, "character": 0}, "end": {"line": to_line, "character": to_col}}});
        self.request_kind(Kind::InlayHint, "textDocument/inlayHint", p)
    }

    /// The call hierarchy items at a place, when the server has them.
    pub fn prepare_call_hierarchy(&mut self, path: &Path, pos: Pos) -> Option<i64> {
        if self.capabilities["callHierarchyProvider"].is_null() || self.capabilities["callHierarchyProvider"] == false {
            return None;
        }
        Some(self.request_kind(Kind::CallPrepare, "textDocument/prepareCallHierarchy", Self::at(path, pos)))
    }

    /// The calls into an item (incoming), or the ones it makes.
    pub fn calls(&mut self, item: &Value, incoming: bool) -> i64 {
        let method = if incoming { "callHierarchy/incomingCalls" } else { "callHierarchy/outgoingCalls" };
        self.request_kind(Kind::Calls, method, json!({"item": item}))
    }

    /// The file's code lenses, when the server has them.
    pub fn code_lens(&mut self, path: &Path) -> Option<i64> {
        if self.capabilities["codeLensProvider"].is_null() {
            return None;
        }
        Some(self.request_kind(Kind::CodeLens, "textDocument/codeLens", json!({"textDocument": {"uri": path_to_uri(path)}})))
    }

    /// A lens's command, filled in (servers that send them bare at first).
    pub fn resolve_code_lens(&mut self, raw: &Value) -> Option<i64> {
        if self.capabilities["codeLensProvider"]["resolveProvider"].as_bool() != Some(true) {
            return None;
        }
        Some(self.request_kind(Kind::CodeLensResolve, "codeLens/resolve", raw.clone()))
    }

    /// Whether the server runs a command itself (workspace/executeCommand).
    pub fn runs_command(&self, name: &str) -> bool {
        self.capabilities["executeCommandProvider"]["commands"].as_array().is_some_and(|a| a.iter().any(|c| c.as_str() == Some(name)))
    }

    /// Semantic tokens, when the server has them.
    pub fn semantic_tokens(&mut self, path: &Path) -> Option<i64> {
        if self.legend.is_empty() {
            return None;
        }
        Some(self.request_kind(Kind::SemanticTokens, "textDocument/semanticTokens/full", json!({"textDocument": {"uri": path_to_uri(path)}})))
    }

    pub fn workspace_symbols(&mut self, query: &str) -> i64 {
        self.request_kind(Kind::WorkspaceSymbol, "workspace/symbol", json!({"query": query}))
    }

    pub fn waiting(&self) -> usize {
        self.pending.len()
    }

    pub fn shutdown(&mut self) {
        self.request_kind(Kind::Other, "shutdown", Value::Null);
        self.rpc.send(json!({"jsonrpc": "2.0", "method": "exit"}));
    }

    pub fn poll(&mut self) -> Vec<LspEvent> {
        let mut evs = Vec::new();
        for inc in self.rpc.incoming() {
            match inc {
                Incoming::Log(l) => evs.push(LspEvent::Log(l)),
                Incoming::Exited(why) => {
                    self.dead = Some(why.clone());
                    for (id, _) in self.pending.drain() {
                        evs.push(LspEvent::Failed { id, message: format!("{} exited", self.rpc.name) });
                    }
                    evs.push(LspEvent::Exited(why));
                }
                Incoming::Message(m) => self.message(m, &mut evs),
            }
        }
        evs
    }

    fn message(&mut self, m: Value, evs: &mut Vec<LspEvent>) {
        // A request from the server: answer the ones that matter, refuse the rest.
        if let (Some(method), Some(id)) = (m.get("method").and_then(Value::as_str), m.get("id")) {
            let result = match method {
                // (Its settings, by the sections it asks for.)
                "workspace/configuration" => {
                    let items = m["params"]["items"].as_array().cloned().unwrap_or_default();
                    Value::Array(items.iter().map(|it| crate::lsp_settings::section(&self.settings, it["section"].as_str())).collect())
                }
                "window/workDoneProgress/create" | "client/registerCapability" | "client/unregisterCapability" => Value::Null,
                // (The server knows more now, its indexing done: ask again.)
                "workspace/inlayHint/refresh" | "workspace/semanticTokens/refresh" | "workspace/codeLens/refresh" | "workspace/diagnostic/refresh" => {
                    evs.push(LspEvent::Refresh);
                    Value::Null
                }
                "workspace/applyEdit" => {
                    evs.push(LspEvent::ApplyEdit { edits: workspace_edit(&m["params"]["edit"]) });
                    json!({"applied": true})
                }
                "workspace/workspaceFolders" => {
                    json!([{"uri": path_to_uri(&self.root), "name": self.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()}])
                }
                _ => {
                    self.rpc.send(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "not supported"}}));
                    return;
                }
            };
            self.rpc.send(json!({"jsonrpc": "2.0", "id": id, "result": result}));
            return;
        }
        if let Some(method) = m.get("method").and_then(Value::as_str) {
            match method {
                "textDocument/publishDiagnostics" => {
                    let p = &m["params"];
                    let Some(path) = p["uri"].as_str().and_then(uri_to_path) else { return };
                    let items = p["diagnostics"].as_array().map(|a| a.iter().map(diagnostic).collect()).unwrap_or_default();
                    evs.push(LspEvent::Diagnostics { path, items });
                }
                "window/logMessage" | "window/showMessage" => {
                    if let Some(t) = m["params"]["message"].as_str() {
                        evs.push(LspEvent::Log(t.to_string()));
                    }
                }
                _ => {}
            }
            return;
        }
        let Some(id) = m.get("id").and_then(Value::as_i64) else { return };
        let Some(kind) = self.pending.remove(&id) else { return };
        if let Some(e) = m.get("error") {
            if kind == Kind::Initialize {
                self.dead = Some(format!("initialize failed: {e}"));
            }
            evs.push(LspEvent::Failed { id, message: e["message"].as_str().unwrap_or("error").to_string() });
            return;
        }
        let r = &m["result"];
        match kind {
            Kind::Initialize => {
                self.ready = true;
                self.capabilities = r["capabilities"].clone();
                self.legend = r["capabilities"]["semanticTokensProvider"]["legend"]["tokenTypes"]
                    .as_array()
                    .map(|a| a.iter().map(|t| t.as_str().unwrap_or("").to_string()).collect())
                    .unwrap_or_default();
                self.rpc.send(json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}));
                // (Its settings, for servers that wait for them rather than ask.)
                if !self.settings.is_null() {
                    self.rpc.send(json!({"jsonrpc": "2.0", "method": "workspace/didChangeConfiguration", "params": {"settings": self.settings}}));
                }
                for q in std::mem::take(&mut self.queued) {
                    self.rpc.send(q);
                }
                evs.push(LspEvent::Ready);
            }
            Kind::Completion => {
                let list = r.get("items").unwrap_or(r);
                let mut items: Vec<(String, CompletionItem)> = list
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|it| {
                                let label = it["label"].as_str().unwrap_or("").to_string();
                                let insert = it["textEdit"]["newText"]
                                    .as_str()
                                    .or_else(|| it["insertText"].as_str())
                                    .unwrap_or(&label)
                                    .to_string();
                                let sort = it["sortText"].as_str().unwrap_or(&label).to_string();
                                let item = CompletionItem {
                                    label: label.clone(),
                                    insert,
                                    detail: it["detail"].as_str().unwrap_or("").to_string(),
                                    kind: it["kind"].as_u64().unwrap_or(0) as u8,
                                    start: it["textEdit"].get("range").or_else(|| it["textEdit"].get("insert")).map(|r| pos(&r["start"])),
                                    filter: it["filterText"].as_str().map(str::to_string),
                                    snippet: it["insertTextFormat"].as_u64() == Some(2),
                                };
                                (sort, item)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                items.sort_by(|a, b| a.0.cmp(&b.0));
                evs.push(LspEvent::Completion { id, items: items.into_iter().map(|(_, i)| i).collect() });
            }
            Kind::Hover => evs.push(LspEvent::Hover { id, text: hover_text(&r["contents"]) }),
            Kind::Definition => {
                let arr = if r.is_array() { r.as_array().cloned().unwrap_or_default() } else if r.is_null() { vec![] } else { vec![r.clone()] };
                let locations = arr
                    .iter()
                    .filter_map(|l| {
                        let uri = l["uri"].as_str().or_else(|| l["targetUri"].as_str())?;
                        let range = if l.get("range").is_some() { &l["range"] } else { &l["targetSelectionRange"] };
                        Some(Location { path: uri_to_path(uri)?, start: pos(&range["start"]) })
                    })
                    .collect();
                evs.push(LspEvent::Definition { id, locations });
            }
            Kind::References => {
                let locations = r
                    .as_array()
                    .map(|a| a.iter().filter_map(|l| Some(Location { path: uri_to_path(l["uri"].as_str()?)?, start: pos(&l["range"]["start"]) })).collect())
                    .unwrap_or_default();
                evs.push(LspEvent::References { id, locations });
            }
            Kind::Rename => evs.push(LspEvent::Rename { id, edits: workspace_edit(r) }),
            Kind::Formatting => evs.push(LspEvent::Formatting { id, edits: text_edits(r) }),
            Kind::CodeAction => {
                let actions = r.as_array().map(|a| a.iter().map(code_action).collect()).unwrap_or_default();
                evs.push(LspEvent::CodeActions { id, actions });
            }
            Kind::CodeActionResolve => evs.push(LspEvent::CodeActionResolved { id, action: code_action(r) }),
            Kind::SignatureHelp => evs.push(LspEvent::Signature { id, sig: signature(r) }),
            Kind::InlayHint => {
                let hints = r
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|h| {
                                let label = match &h["label"] {
                                    Value::String(s) => s.clone(),
                                    Value::Array(parts) => parts.iter().filter_map(|p| p["value"].as_str()).collect(),
                                    _ => String::new(),
                                };
                                (pos(&h["position"]), label, h["paddingLeft"].as_bool().unwrap_or(false), h["paddingRight"].as_bool().unwrap_or(false))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                evs.push(LspEvent::InlayHints { id, hints });
            }
            Kind::CallPrepare => {
                let items = r.as_array().map(|a| a.iter().filter_map(call_item).collect()).unwrap_or_default();
                evs.push(LspEvent::CallItems { id, items });
            }
            Kind::Calls => {
                // (Incoming: "from" and where in it; outgoing: "to" and
                // where in the item asked about.)
                let calls = r
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|c| {
                                let item = call_item(if c["from"].is_object() { &c["from"] } else { &c["to"] })?;
                                let at = c["fromRanges"].as_array().map(|rs| rs.iter().map(|r| pos(&r["start"])).collect()).unwrap_or_default();
                                Some((item, at))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                evs.push(LspEvent::Calls { id, calls });
            }
            Kind::CodeLens => {
                let lenses = r.as_array().map(|a| a.iter().map(code_lens).collect()).unwrap_or_default();
                evs.push(LspEvent::CodeLenses { id, lenses });
            }
            Kind::CodeLensResolve => evs.push(LspEvent::CodeLensResolved { id, lens: code_lens(r) }),
            Kind::SemanticTokens => {
                // Relative: (delta line, delta start, length, type, modifiers) ...
                let data: Vec<u64> = r["data"].as_array().map(|a| a.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
                let (mut line, mut start) = (0u32, 0u32);
                let mut tokens = Vec::new();
                for t in data.chunks_exact(5) {
                    if t[0] > 0 {
                        line += t[0] as u32;
                        start = t[1] as u32;
                    } else {
                        start += t[1] as u32;
                    }
                    if let Some(ty) = self.legend.get(t[3] as usize) {
                        tokens.push((line, start, t[2] as u32, ty.clone()));
                    }
                }
                evs.push(LspEvent::SemanticTokens { id, tokens });
            }
            Kind::WorkspaceSymbol => {
                let symbols = r
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| {
                                let loc = &s["location"];
                                Some(WorkspaceSymbol {
                                    name: s["name"].as_str()?.to_string(),
                                    kind: s["kind"].as_u64().unwrap_or(0) as u8,
                                    container: s["containerName"].as_str().unwrap_or("").to_string(),
                                    path: uri_to_path(loc["uri"].as_str()?)?,
                                    start: pos(&loc["range"]["start"]),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                evs.push(LspEvent::WorkspaceSymbols { id, symbols });
            }
            Kind::Other => {}
        }
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        if self.dead.is_none() {
            self.shutdown();
        }
    }
}

fn text_edits(a: &Value) -> TextEdits {
    a.as_array()
        .map(|v| v.iter().map(|e| (pos(&e["range"]["start"]), pos(&e["range"]["end"]), e["newText"].as_str().unwrap_or("").to_string())).collect())
        .unwrap_or_default()
}

/// A WorkspaceEdit: `changes` {uri: [TextEdit]}, or `documentChanges`.
fn workspace_edit(r: &Value) -> WorkspaceEdit {
    let mut edits = Vec::new();
    if let Some(ch) = r["changes"].as_object() {
        for (uri, a) in ch {
            if let Some(p) = uri_to_path(uri) {
                edits.push((p, text_edits(a)));
            }
        }
    }
    if let Some(dc) = r["documentChanges"].as_array() {
        for d in dc {
            if let Some(p) = d["textDocument"]["uri"].as_str().and_then(uri_to_path) {
                edits.push((p, text_edits(&d["edits"])));
            }
        }
    }
    edits
}

fn code_action(a: &Value) -> CodeAction {
    // (A bare Command is an action too.)
    let is_command = a["command"].is_string();
    CodeAction {
        title: a["title"].as_str().unwrap_or("").to_string(),
        kind: a["kind"].as_str().unwrap_or("").to_string(),
        preferred: a["isPreferred"].as_bool().unwrap_or(false),
        edit: a.get("edit").filter(|e| !e.is_null()).map(workspace_edit),
        command: if is_command { Some(a.clone()) } else { a.get("command").filter(|c| !c.is_null()).cloned() },
        raw: a.clone(),
    }
}

fn signature(r: &Value) -> Option<Signature> {
    let sigs = r["signatures"].as_array()?;
    let i = r["activeSignature"].as_u64().unwrap_or(0) as usize;
    let s = sigs.get(i).or(sigs.first())?;
    let label = s["label"].as_str()?.to_string();
    let ap = s["activeParameter"].as_u64().or(r["activeParameter"].as_u64()).unwrap_or(0) as usize;
    let active = s["parameters"].as_array().and_then(|ps| ps.get(ap)).and_then(|p| match &p["label"] {
        // [start, end] in UTF-16 units of the label, or the parameter's text.
        Value::Array(o) if o.len() == 2 => {
            let (a, b) = (o[0].as_u64()? as u32, o[1].as_u64()? as u32);
            Some((byte_of_utf16(&label, a), byte_of_utf16(&label, b)))
        }
        Value::String(t) => label.find(t.as_str()).map(|i| (i, i + t.len())),
        _ => None,
    });
    let doc = match &s["documentation"] {
        Value::String(d) => d.clone(),
        Value::Object(o) => o.get("value").and_then(Value::as_str).unwrap_or("").to_string(),
        _ => String::new(),
    };
    Some(Signature { label, active, doc })
}

fn pos(v: &Value) -> Pos {
    Pos { line: v["line"].as_u64().unwrap_or(0) as u32, character: v["character"].as_u64().unwrap_or(0) as u32 }
}

fn diagnostic(d: &Value) -> Diagnostic {
    Diagnostic {
        start: pos(&d["range"]["start"]),
        end: pos(&d["range"]["end"]),
        severity: d["severity"].as_u64().unwrap_or(1) as u8,
        message: d["message"].as_str().unwrap_or("").to_string(),
        source: d["source"].as_str().unwrap_or("").to_string(),
        raw: d.clone(),
    }
}

fn hover_text(c: &Value) -> String {
    match c {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(hover_text).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n"),
        Value::Object(o) => {
            let v = o.get("value").and_then(Value::as_str).unwrap_or("");
            match o.get("language").and_then(Value::as_str) {
                Some(lang) => format!("```{lang}\n{v}\n```"),
                None => v.to_string(),
            }
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris_round_trip() {
        let p = std::env::temp_dir().join("a b%é.rs");
        let u = path_to_uri(&p);
        assert!(u.starts_with("file:///") && u.contains("a%20b%25%C3%A9.rs"), "{u}");
        assert_eq!(uri_to_path(&u).unwrap().file_name(), p.file_name());
    }

    #[test]
    fn utf16_columns() {
        let l = "a😀b";
        assert_eq!(utf16_col(l, 5), 3);
        assert_eq!(byte_of_utf16(l, 3), 5);
        assert_eq!(byte_of_utf16(l, 99), l.len());
    }

    /// tessh's own server (`tessh --lsp`), when the tessh installed has it
    /// (TURBINE_TEST_TESSH: another tessh): a problem and a hover.
    #[test]
    fn tessh_server_diagnostics_and_hover() {
        let tessh = std::env::var("TURBINE_TEST_TESSH").unwrap_or_else(|_| "tessh".into());
        let has_lsp = std::process::Command::new(&tessh).arg("--help").output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("--lsp"));
        if !has_lsp {
            eprintln!("skipped: no tessh with --lsp");
            return;
        }
        assert_eq!(server_for("tessh").map(|a| a[1..].to_vec()), on_path("tessh").then(|| vec!["--lsp".to_string()]));
        let dir = std::env::temp_dir().join(format!("turbine-tessh-lsp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("demo.tsh");
        let text = "# Say hello.\ndef greet who\n  \"hi $who\"\nprint (greet (1 + )\n";
        std::fs::write(&f, text).unwrap();
        let mut c = LspClient::start(&[tessh, "--lsp".into()], &dir, "tessh").unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut opened = false;
        let mut hover = None;
        let mut diags = None;
        while hover.is_none() || diags.is_none() {
            assert!(std::time::Instant::now() < deadline, "tessh --lsp: diagnostics {diags:?}, hover {hover:?}, dead {:?}", c.dead());
            if c.is_ready() && !opened {
                c.did_open(&f, 1, text);
                c.hover(&f, Pos { line: 3, character: 8 });
                opened = true;
            }
            for e in c.poll() {
                match e {
                    LspEvent::Diagnostics { items, .. } => diags = Some(items),
                    LspEvent::Hover { text, .. } => hover = Some(text),
                    _ => {}
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let diags = diags.unwrap();
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].start.line, 3);
        let hover = hover.unwrap();
        assert!(hover.contains("def greet who") && hover.contains("Say hello."), "{hover}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hover_markup() {
        assert_eq!(hover_text(&json!({"kind": "markdown", "value": "**x**"})), "**x**");
        assert_eq!(hover_text(&json!([{"language": "rust", "value": "fn f()"}, "doc"])), "```rust\nfn f()\n```\n\ndoc");
    }
}

/// Real servers on real files, a language at a time (they download
/// through nix): `cargo test -p turbine-services lsp::live -- --ignored
/// --test-threads=1`.
#[cfg(test)]
mod live {
    use super::*;
    use std::time::{Duration, Instant};

    /// Open `files[0]` (the rest beside it, a project's) in `lang`'s
    /// server: a hover at `at` (0-based line, column) says `want`; with
    /// `inlays`, inlay hints come back for the file too.
    fn check(lang: &str, files: &[(&str, &str)], at: (u32, u32), want: &str, inlays: bool) {
        check_in(lang, files, at, want, inlays, |a, _| a)
    }

    /// As `check`, the server's command changed by `wrap` (a DOS project's
    /// clangd) once the files are written.
    fn check_in(lang: &str, files: &[(&str, &str)], at: (u32, u32), want: &str, inlays: bool, wrap: impl Fn(Vec<String>, &Path) -> Vec<String>) {
        let dir = std::env::temp_dir().join(format!("turbine-lsp-{lang}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in files {
            let p = dir.join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let file = dir.join(files[0].0);
        let (argv, nix) = server_in(lang, &HashMap::new()).unwrap_or_else(|| panic!("no server for {lang}"));
        let argv = wrap(argv, &dir);
        eprintln!("{lang}: {argv:?} (nix: {nix})");
        let mut c = LspClient::start(&argv, &dir, lang).unwrap();
        c.did_open(&file, 1, files[0].1);
        let start = Instant::now();
        let mut log: Vec<String> = Vec::new();
        let mut hover: Option<String> = None;
        let mut asked: Option<(i64, Instant)> = None;
        let mut inlay: Option<i64> = None;
        let mut got_inlays = !inlays;
        while start.elapsed() < Duration::from_secs(900) && !(hover.is_some() && got_inlays) {
            // (Ask again every few seconds: a server answers empty while indexing.)
            if c.is_ready() && hover.is_none() && asked.is_none_or(|(_, t)| t.elapsed() > Duration::from_secs(3)) {
                asked = Some((c.hover(&file, Pos { line: at.0, character: at.1 }), Instant::now()));
            }
            // (The file's own lines: a range past its end is refused.)
            // (A server without them — pyright's — isn't asked, as in the editor.)
            if c.is_ready() && !got_inlays && c.capabilities["inlayHintProvider"].is_null() {
                eprintln!("{lang}: the server has no inlay hints");
                got_inlays = true;
            }
            if c.is_ready() && hover.is_some() && !got_inlays && inlay.is_none() {
                let lines: Vec<&str> = files[0].1.lines().collect();
                let last = lines.len().saturating_sub(1);
                inlay = Some(c.inlay_hints(&file, 0, last as u32, lines.get(last).map_or(0, |l| l.encode_utf16().count()) as u32));
            }
            for e in c.poll() {
                match &e {
                    LspEvent::Hover { id, text } if asked.is_some_and(|(a, _)| a == *id) && text.contains(want) => hover = Some(text.clone()),
                    LspEvent::InlayHints { id, hints } if inlay == Some(*id) => {
                        if hints.is_empty() {
                            inlay = None;
                        } else {
                            got_inlays = true;
                        }
                    }
                    LspEvent::Failed { id, .. } if inlay == Some(*id) => inlay = None,
                    LspEvent::Exited(w) => panic!("{lang}: server exited: {w}\n{}", log.join("\n")),
                    _ => {}
                }
                if log.len() < 400 {
                    log.push(format!("{e:?}").chars().take(300).collect());
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(hover.is_some(), "{lang}: no hover with {want:?}\n{}", log.join("\n"));
        assert!(got_inlays, "{lang}: no inlay hints\n{}", log.join("\n"));
        c.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore]
    fn live_rust() {
        check("rust", &[("src/main.rs", "fn twice(n: i32) -> i32 {\n    n * 2\n}\n\nfn main() {\n    let x = twice(4);\n    println!(\"{x}\");\n}\n"), ("Cargo.toml", "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2021\"\n")], (5, 13), "fn twice", true);
    }

    #[test]
    #[ignore]
    fn live_go() {
        check("go", &[("main.go", "package main\n\nimport \"fmt\"\n\nfunc twice(n int) int { return n * 2 }\n\nfunc main() {\n\tx := twice(4)\n\tfmt.Println(x)\n}\n"), ("go.mod", "module p\n\ngo 1.21\n")], (7, 7), "func twice", true);
    }

    /// clangd on a DJGPP program: DJGPP's own headers (dpmi.h) known.
    #[test]
    #[ignore]
    fn live_dos_djgpp() {
        let src = "#include <dpmi.h>\n#include <stdio.h>\nint main(void) {\n    __dpmi_regs r;\n    r.x.ax = 0x13;\n    __dpmi_int(0x10, &r);\n    return 0;\n}\n";
        check_in("c", &[("game.c", src)], (5, 6), "__dpmi_int", false, |a, root| crate::dos::clangd(root, &a).expect("a DOS project"));
    }

    /// clangd on a Turbo C++ program (your copy: TURBINE_TURBO_DIR):
    /// graphics.h known, its far keywords taken.
    #[test]
    #[ignore]
    fn live_dos_turbo() {
        let tc = std::env::var("TURBINE_TURBO_DIR").expect("TURBINE_TURBO_DIR: a Turbo C++ folder");
        let src = "#include <graphics.h>\nint main(void) {\n    int gd = DETECT, gm;\n    initgraph(&gd, &gm, \"\");\n    closegraph();\n    return 0;\n}\n";
        let cfg = serde_json::json!({"toolchain": "turbo", "turbo_dir": tc}).to_string();
        check_in("c", &[("game.c", src), (".turbine/dos.json", &cfg)], (3, 6), "initgraph", false, |a, root| crate::dos::clangd(root, &a).expect("a DOS project"));
    }

    #[test]
    #[ignore]
    fn live_python() {
        check("python", &[("p.py", "def twice(n: int) -> int:\n    return n * 2\n\nx = twice(4)\nprint(x)\n")], (3, 5), "twice", true);
    }

    #[test]
    #[ignore]
    fn live_typescript() {
        check("typescript", &[("p.ts", "function twice(n: number) {\n  return n * 2;\n}\nconst x = twice(4);\nconsole.log(x);\n")], (3, 11), "twice", true);
    }

    #[test]
    #[ignore]
    fn live_c() {
        check("c", &[("p.c", "#include <stdio.h>\nstatic int twice(int n) { return n * 2; }\nint main(void) {\n    int x = twice(4);\n    printf(\"%d\\n\", x);\n    return 0;\n}\n")], (3, 13), "twice", true);
    }

    #[test]
    #[ignore]
    fn live_lua() {
        check("lua", &[("p.lua", "local function twice(n)\n  return n * 2\nend\nlocal x = twice(4)\nprint(x)\n")], (3, 11), "twice", false);
    }

    #[test]
    #[ignore]
    fn live_nix() {
        // (nixd 2.9 gives no hover text without evaluated options: Go to
        // Definition finds a let's name instead.)
        let dir = std::env::temp_dir().join(format!("turbine-lsp-nix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("p.nix");
        let text = "let\n  twice = n: n * 2;\nin\nbuiltins.toString (twice 4)\n";
        std::fs::write(&file, text).unwrap();
        let (argv, _) = server_in("nix", &HashMap::new()).expect("a Nix server");
        let mut c = LspClient::start(&argv, &dir, "nix").unwrap();
        c.did_open(&file, 1, text);
        let start = Instant::now();
        let mut asked: Option<(i64, Instant)> = None;
        let mut found = None;
        while start.elapsed() < Duration::from_secs(600) && found.is_none() {
            if c.is_ready() && asked.is_none_or(|(_, t)| t.elapsed() > Duration::from_secs(3)) {
                asked = Some((c.definition(&file, Pos { line: 3, character: 19 }), Instant::now()));
            }
            for e in c.poll() {
                if let LspEvent::Definition { id, locations } = e {
                    if asked.is_some_and(|(a, _)| a == id) && !locations.is_empty() {
                        found = Some(locations[0].start.line);
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(found, Some(1), "nix: Go to Definition of `twice`");
        c.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore]
    fn live_yaml() {
        check("yaml", &[(".github/workflows/ci.yml", "name: ci\non: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n")], (4, 6), "machine to run the job", false);
    }

    #[test]
    #[ignore]
    fn live_zig() {
        check("zig", &[("p.zig", "fn twice(n: u32) u32 {\n    return n * 2;\n}\npub fn main() void {\n    const x = twice(4);\n    _ = x;\n}\n")], (4, 15), "twice", true);
    }

    #[test]
    #[ignore]
    fn live_bash() {
        check("bash", &[("p.sh", "#!/bin/bash\ntwice() {\n  echo $(($1 * 2))\n}\ntwice 4\n")], (4, 1), "twice", false);
    }

    #[test]
    #[ignore]
    fn live_haskell() {
        check("haskell", &[("Main.hs", "module Main where\n\ntwice :: Int -> Int\ntwice n = n * 2\n\nmain :: IO ()\nmain = print (twice 4)\n")], (6, 15), "twice", false);
    }

    #[test]
    #[ignore]
    fn live_java() {
        check("java", &[("Main.java", "public class Main {\n    static int twice(int n) { return n * 2; }\n    public static void main(String[] a) {\n        System.out.println(twice(4));\n    }\n}\n")], (3, 29), "twice", false);
    }
}
