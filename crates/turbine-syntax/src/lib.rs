//! Syntax highlighting with tree-sitter.
//!
//! Seventeen grammars are built in; any other language Helix has (~250) is
//! loaded from Helix's runtime, or fetched once from Helix's release and
//! unpacked when first needed (`grammars`, from Tessera). Parsing runs on a
//! worker thread: the editor asks with [`Highlighter::request`] and picks up
//! results on its ticks, so a big file never stalls typing.

pub mod asm;
pub mod basic;
pub mod grammars;
pub mod helix_langs;
pub mod magika;
pub mod plain;

use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use streaming_iterator::StreamingIterator;
use tree_sitter::{Language, Parser, Query, QueryCursor};

/// Highlight kinds, in the order their indexes are used everywhere.
pub const KINDS: &[&str] = &[
    "keyword", "string", "comment", "number", "constant", "function", "operator", "property", "variable", "embedded",
    "type", "constructor", "punctuation", "escape", "attribute", "tag", "label", "namespace", "special", "url",
];

/// A language's line comment, if it has one.
pub fn line_comment(lang: &str) -> Option<&'static str> {
    Some(match lang {
        "rust" | "c" | "cpp" | "java" | "javascript" | "typescript" | "tsx" | "go" | "c-sharp" | "kotlin" | "swift" | "dart" | "zig" | "php" | "qml" | "scala"
        | "jsonc" | "glsl" | "wgsl" | "proto" => "//",
        "python" | "bash" | "ruby" | "yaml" | "toml" | "nix" | "make" | "cmake" | "perl" | "r" | "elixir" | "julia" | "dockerfile" | "fish" | "bensh" | "tessh"
        | "nim" | "powershell" | "gdscript" => "#",
        "lua" | "haskell" | "sql" | "elm" | "ada" => "--",
        "lisp" | "scheme" | "clojure" | "commonlisp" | "racket" | "fennel" | "ini" | "asm" | "nasm" => ";",
        "erlang" | "latex" | "matlab" => "%",
        "vim" => "\"",
        "basic" => "'",
        "ocaml" | "html" | "css" | "markdown" | "json" | "xml" => return None,
        // (Every other language: as Helix knows it.)
        other => return helix_langs::comment(other),
    })
}

/// A language's block comment, if it has one.
pub fn block_comment(lang: &str) -> Option<(&'static str, &'static str)> {
    Some(match lang {
        "rust" | "c" | "cpp" | "java" | "javascript" | "typescript" | "tsx" | "go" | "c-sharp" | "kotlin" | "swift" | "dart" | "zig" | "php" | "qml"
        | "scala" | "jsonc" | "glsl" | "wgsl" | "proto" | "css" | "scss" | "less" | "sql" | "d" | "groovy" | "objc" | "verilog" | "hcl" | "solidity" => ("/*", "*/"),
        "html" | "xml" | "markdown" | "svelte" | "vue" => ("<!--", "-->"),
        "lua" => ("--[[", "]]"),
        "haskell" | "elm" | "purescript" => ("{-", "-}"),
        "ocaml" | "fsharp" | "pascal" | "mathematica" => ("(*", "*)"),
        "nix" => ("/*", "*/"),
        "python" => ("\"\"\"", "\"\"\""),
        "julia" => ("#=", "=#"),
        "nim" => ("#[", "]#"),
        "basic" => ("/'", "'/"),
        "lisp" | "scheme" | "racket" | "commonlisp" => ("#|", "|#"),
        "powershell" => ("<#", "#>"),
        "ruby" => ("=begin", "=end"),
        "perl" => ("=pod", "=cut"),
        "bensh" | "tessh" => return None,
        other => return helix_langs::block_comment(other),
    })
}

/// The brackets and quotes that close themselves in a language: Rust's
/// and OCaml's ' starts lifetimes and type variables; Lisps quote with
/// it; prose leaves quotes alone.
pub fn auto_pairs(lang: &str) -> &'static [(char, char)] {
    const ALL: &[(char, char)] = &[('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\''), ('`', '`')];
    const NO_SINGLE: &[(char, char)] = &[('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('`', '`')];
    const BRACKETS: &[(char, char)] = &[('(', ')'), ('[', ']'), ('{', '}')];
    match lang {
        "rust" | "ocaml" | "fsharp" | "lisp" | "scheme" | "clojure" | "racket" | "commonlisp" | "fennel" | "haskell" | "elm" | "basic" | "vim" => NO_SINGLE,
        "markdown" | "text" | "" | "latex" | "plain" => BRACKETS,
        "c" | "cpp" | "python" | "javascript" | "typescript" | "tsx" | "go" | "java" | "json" => ALL,
        // (Every other language: Helix's pairs for it, when it says.)
        other => helix_langs::pairs(other).unwrap_or(ALL),
    }
}

pub fn kind_index(name: &str) -> Option<u8> {
    KINDS.iter().position(|k| *k == name).map(|i| i as u8)
}

/// Built-in languages: (name, label).
pub const BUILTIN: &[(&str, &str)] = &[
    ("bash", "Shell"),
    ("c", "C"),
    ("cpp", "C++"),
    ("css", "CSS"),
    ("go", "Go"),
    ("html", "HTML"),
    ("java", "Java"),
    ("javascript", "JavaScript"),
    ("json", "JSON"),
    ("lua", "Lua"),
    ("markdown", "Markdown"),
    ("python", "Python"),
    ("ruby", "Ruby"),
    ("rust", "Rust"),
    ("sql", "SQL"),
    ("bensh", "bensh"),
    ("tessh", "bensh"),
    ("toml", "TOML"),
    ("typescript", "TypeScript"),
    ("tsx", "TSX"),
    ("yaml", "YAML"),
];

/// A language's name for people: Rust, Shell, TOML (Helix's name,
/// capitalized, when it's not one of the built-in ones).
pub fn label(lang: &str) -> String {
    if let Some((_, l)) = BUILTIN.iter().find(|(n, _)| *n == lang) {
        return l.to_string();
    }
    match lang {
        "nix" => "Nix".into(),
        "make" => "Makefile".into(),
        "dockerfile" => "Dockerfile".into(),
        "c-sharp" => "C#".into(),
        "xml" => "XML".into(),
        "ini" => "INI".into(),
        "diff" => "Diff".into(),
        "latex" => "LaTeX".into(),
        "php" => "PHP".into(),
        "sql" => "SQL".into(),
        _ => {
            let mut c = lang.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
        }
    }
}

/// The language of a file, from its name, extension or first line (the
/// names Tessera and Helix use).
pub fn detect(path: Option<&Path>, first_line: &str) -> Option<String> {
    if let Some(p) = path {
        let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let by_name = match name.as_str() {
            "makefile" | "gnumakefile" => Some("make"),
            "dockerfile" | "containerfile" => Some("dockerfile"),
            "cmakelists.txt" => Some("cmake"),
            "cargo.lock" => Some("toml"),
            "flake.lock" | "package-lock.json" => Some("json"),
            ".bashrc" | ".bash_profile" | ".profile" | ".zshrc" | ".zprofile" | ".zshenv" | "pkgbuild" | ".envrc" => Some("bash"),
            "login.ben" | "rc.ben" | "logout.ben" | "login.tsh" | "rc.tsh" | "logout.tsh" => Some("bensh"),
            "justfile" | ".justfile" => Some("just"),
            "meson.build" => Some("meson"),
            "go.mod" => Some("gomod"),
            "go.work" => Some("gowork"),
            ".gitignore" | ".dockerignore" => Some("gitignore"),
            ".gitattributes" => Some("gitattributes"),
            ".gitconfig" => Some("git-config"),
            "commit_editmsg" => Some("gitcommit"),
            "git-rebase-todo" => Some("git-rebase"),
            "nginx.conf" => Some("nginx"),
            "caddyfile" => Some("caddyfile"),
            "build.zig.zon" => Some("zig"),
            _ if name.starts_with("makefile.") || name.starts_with("gnumakefile.") => Some("make"),
            _ if name.starts_with("dockerfile.") => Some("dockerfile"),
            _ if name.ends_with(".env") || name == ".env" => Some("bash"),
            _ => None,
        };
        if let Some(l) = by_name {
            return Some(l.into());
        }
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let by_ext = match ext.as_str() {
            "rs" => "rust",
            "py" | "pyw" | "pyi" | "xsh" => "python",
            "js" | "mjs" | "cjs" | "jsx" => "javascript",
            "ts" | "mts" | "cts" => "typescript",
            "tsx" => "tsx",
            "c" | "h" => "c",
            "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" | "ipp" | "c++" | "h++" | "ino" => "cpp",
            "go" => "go",
            "java" => "java",
            "rb" | "rake" | "gemspec" => "ruby",
            "lua" => "lua",
            "json" | "jsonc" | "json5" => "json",
            "yaml" | "yml" => "yaml",
            "toml" => "toml",
            "html" | "htm" | "xhtml" => "html",
            "css" => "css",
            "scss" => "scss",
            "md" | "markdown" | "mdx" => "markdown",
            "sh" | "bash" | "zsh" | "ksh" | "dash" => "bash",
            "fish" => "fish",
            "ben" | "bensh" | "tsh" | "tessh" => "bensh",
            "nu" => "nu",
            "ps1" | "psm1" | "psd1" => "powershell",
            "nix" => "nix",
            "zig" => "zig",
            "hs" | "lhs" => "haskell",
            "ml" => "ocaml",
            "mli" => "ocaml_interface",
            "ex" | "exs" => "elixir",
            "heex" => "heex",
            "eex" => "eex",
            "erl" | "hrl" => "erlang",
            "kt" | "kts" => "kotlin",
            "swift" => "swift",
            "cs" => "c-sharp",
            "fs" | "fsx" | "fsi" => "fsharp",
            "php" => "php",
            "pl" | "pm" | "t" => "perl",
            "r" | "rmd" => "r",
            "scala" | "sc" | "sbt" => "scala",
            "sql" => "sql",
            "el" => "elisp",
            "clj" | "cljs" | "cljc" | "edn" => "clojure",
            "scm" | "ss" | "rkt" => "scheme",
            "fnl" => "fennel",
            "janet" => "janet-simple",
            "dart" => "dart",
            "jl" => "julia",
            "qml" => "qmljs",
            "xml" | "svg" | "xaml" | "xsd" | "xsl" | "xslt" | "plist" | "csproj" | "vbproj" | "fsproj" | "vcxproj" | "props" | "targets" | "resx"
            | "nuspec" | "wsdl" | "rss" | "atom" | "kml" | "gpx" | "ui" | "qrc" => "xml",
            "proto" => "proto",
            "pas" | "pp" | "inc" | "dpr" => "pascal",
            "asm" | "s" | "nasm" | "s65" | "a65" | "6502" | "z80" | "m68k" | "68k" | "avr" => "nasm",
            "f" | "f90" | "f95" | "f03" | "for" => "fortran",
            "ini" | "cfg" | "conf" | "desktop" | "service" | "timer" | "socket" | "mount" | "target" => "ini",
            "properties" => "properties",
            "make" | "mk" | "mak" => "make",
            "cmake" => "cmake",
            "dockerfile" => "dockerfile",
            "tex" | "sty" | "cls" | "ltx" => "latex",
            "bib" => "bibtex",
            "typ" => "typst",
            "rst" => "rst",
            "org" => "org",
            "csv" | "tsv" => "csv",
            "diff" | "patch" => "diff",
            "graphql" | "gql" => "graphql",
            "svelte" => "svelte",
            "vue" => "vue",
            "astro" => "astro",
            "gleam" => "gleam",
            "odin" => "odin",
            "v" | "vv" => "v",
            "nim" | "nims" | "nimble" => "nim",
            "d" | "di" => "d",
            "cr" => "crystal",
            "elm" => "elm",
            "purs" => "purescript",
            "hcl" | "tf" | "tfvars" => "hcl",
            "glsl" | "vert" | "frag" | "geom" | "comp" => "glsl",
            "wgsl" => "wgsl",
            "hlsl" => "hlsl",
            "sol" => "solidity",
            "vhd" | "vhdl" => "vhdl",
            "sv" | "svh" | "vh" => "verilog",
            "tcl" => "tcl",
            "awk" => "awk",
            "jq" => "jq",
            "jsonnet" | "libsonnet" => "jsonnet",
            "kdl" => "kdl",
            "ron" => "ron",
            "dhall" => "dhall",
            "cue" => "cue",
            "prisma" => "prisma",
            "wat" => "wat",
            "wast" => "wast",
            "wit" => "wit",
            "ll" => "llvm",
            "lean" => "lean",
            "agda" => "agda",
            "sml" => "sml",
            "ada" | "adb" | "ads" => "ada",
            "groovy" | "gradle" => "groovy",
            "vala" => "vala",
            "hare" => "hare",
            "mojo" => "mojo",
            "slint" => "slint",
            "templ" => "templ",
            "twig" => "twig",
            "jinja" | "jinja2" | "j2" => "jinja2",
            "tera" => "tera",
            "pug" => "pug",
            "mermaid" | "mmd" => "mermaid",
            "dot" | "gv" => "dot",
            "log" => "log",
            "po" | "pot" => "po",
            "gd" => "gdscript",
            "tscn" | "tres" => "godot_resource",
            "pest" => "pest",
            "ungram" => "ungrammar",
            "thrift" => "thrift",
            "capnp" => "capnp",
            "smali" => "smali",
            "robot" => "robot",
            "feature" => "gherkin",
            "hurl" => "hurl",
            "just" => "just",
            "bas" | "bi" | "bm" => "basic",
            "cob" | "cbl" => "cobol",
            "bat" | "cmd" => "batch",
            "vim" => "vim",
            _ => "",
        };
        if !by_ext.is_empty() {
            return Some(by_ext.into());
        }
    }
    let l = first_line.trim_start_matches('\u{feff}').trim();
    if let Some(shebang) = l.strip_prefix("#!") {
        let mut words = shebang.split_whitespace().map(|w| w.rsplit('/').next().unwrap_or(w));
        let mut prog = words.next()?;
        if prog == "env" {
            prog = words.find(|w| !w.starts_with('-'))?;
        }
        let prog = prog.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
        let lang = match prog {
            "python" | "pypy" => "python",
            "sh" | "bash" | "zsh" | "dash" | "ksh" => "bash",
            "fish" => "fish",
            "bensh" | "bensh-static" | "tessh" | "tessh-static" => "bensh",
            "nu" => "nu",
            "node" | "bun" => "javascript",
            "deno" | "ts-node" | "tsx" => "typescript",
            "ruby" => "ruby",
            "lua" | "luajit" => "lua",
            "perl" => "perl",
            "php" => "php",
            "pwsh" => "powershell",
            "Rscript" => "r",
            "julia" => "julia",
            "elixir" => "elixir",
            "escript" => "erlang",
            "runghc" | "runhaskell" => "haskell",
            "awk" | "gawk" => "awk",
            "make" => "make",
            "nix-shell" => "bash",
            _ => return None,
        };
        return Some(lang.into());
    }
    if l.starts_with("<?xml") {
        return Some("xml".into());
    }
    if l.to_ascii_lowercase().starts_with("<!doctype html") || l.starts_with("<html") {
        return Some("html".into());
    }
    // (Untitled: one line is too little for the MIME magic - "def f(x):"
    // reads as Ruby - so guess() weighs all of the text instead.)
    path?;
    // Then the desktop's MIME database (shared-mime-info, as grove and
    // the file managers use): its globs for the name, its magic for the
    // first line, and each type's parents in turn.
    by_mime(path, first_line)
}

fn mime_db() -> &'static std::sync::Mutex<xdg_mime::SharedMimeInfo> {
    static DB: std::sync::OnceLock<std::sync::Mutex<xdg_mime::SharedMimeInfo>> = std::sync::OnceLock::new();
    DB.get_or_init(|| std::sync::Mutex::new(xdg_mime::SharedMimeInfo::new()))
}

/// Load the MIME database ahead (off the UI thread) so the first look is quick.
pub fn warm_mime_db() {
    std::thread::spawn(|| {
        let _ = mime_db();
    });
}

/// A language for a MIME type: the names that differ, else the type's
/// own name when a grammar goes by it (text/x-toml: toml).
fn lang_for_mime(m: &str) -> Option<String> {
    let named = match m {
        "application/x-shellscript" | "text/x-shellscript" | "application/x-sh" => "bash",
        "text/x-python" | "text/x-python3" | "application/x-python" => "python",
        "text/x-csrc" | "text/x-chdr" => "c",
        "text/x-c++src" | "text/x-c++hdr" => "cpp",
        "text/x-csharp" => "c-sharp",
        "application/json" | "application/x-ipynb+json" | "application/geo+json" | "application/ld+json" => "json",
        "application/xml" | "text/xml" | "image/svg+xml" | "application/x-desktop" => {
            if m == "application/x-desktop" { "ini" } else { "xml" }
        }
        "application/javascript" | "text/javascript" | "application/x-javascript" => "javascript",
        "application/x-ruby" | "text/x-ruby" => "ruby",
        "text/x-makefile" => "make",
        "application/yaml" | "application/x-yaml" | "text/x-yaml" => "yaml",
        "application/toml" | "text/x-toml" => "toml",
        "text/markdown" | "text/x-markdown" => "markdown",
        "text/x-tex" | "text/x-latex" => "latex",
        "text/x-patch" | "text/x-diff" => "diff",
        "application/sql" | "text/x-sql" => "sql",
        "text/x-dsrc" => "d",
        "text/x-objcsrc" => "objc",
        "text/x-gettext-translation" | "text/x-gettext-translation-template" => "po",
        "application/x-php" => "php",
        "application/x-perl" | "text/x-perl" => "perl",
        "text/x-systemd-unit" | "text/x-ini" | "text/x-ini-file" => "ini",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.into());
    }
    let sub = m.split_once('/')?.1;
    let name = sub.trim_start_matches("x-").trim_end_matches("src").to_ascii_lowercase();
    let known = BUILTIN.iter().any(|(n, _)| *n == name) || grammars::known().iter().any(|n| *n == name);
    known.then_some(name)
}

fn by_mime(path: Option<&Path>, first_line: &str) -> Option<String> {
    let db = mime_db().lock().ok()?;
    let mut g = db.guess_mime_type();
    if let Some(name) = path.and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()) {
        g.file_name(&name);
    }
    if !first_line.is_empty() {
        g.data(first_line.as_bytes());
    }
    let guess = g.guess();
    let mut todo = vec![guess.mime_type().clone()];
    let mut seen = 0;
    while let Some(m) = todo.pop() {
        let s = m.essence_str().to_string();
        if s == "text/plain" || s == "application/octet-stream" {
            continue;
        }
        if let Some(l) = lang_for_mime(&s) {
            return Some(l);
        }
        seen += 1;
        if seen > 12 {
            break;
        }
        if let Some(ps) = db.get_parents(&m) {
            todo.extend(ps);
        }
    }
    None
}

fn says_plain(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|e| matches!(e.as_str(), "txt" | "text" | "asc" | "nfo" | "diz"))
}

fn lang_for_magika(g: &magika::Guess) -> Option<String> {
    if !g.is_text || matches!(g.label, "txt" | "unknown" | "empty" | "undefined" | "randomtxt") {
        return None;
    }
    let mapped = match g.label {
        "makefile" => "make",
        "shell" => "bash",
        "cs" => "c-sharp",
        "asm" => "nasm",
        "bib" => "bibtex",
        "jinja" => "jinja2",
        "objectivec" => "objc",
        "csproj" | "vcxproj" | "appleplist" | "rdf" | "svg" | "mum" => "xml",
        "ipynb" | "jsonl" => "json",
        "gemfile" | "gemspec" | "erb" => "ruby",
        "gradle" => "groovy",
        "ignorefile" => "gitignore",
        "gitmodules" | "winregistry" => "ini",
        "bazel" => "python",
        "tsv" => "csv",
        "vba" => "basic",
        _ => "",
    };
    if !mapped.is_empty() {
        return Some(mapped.into());
    }
    if BUILTIN.iter().any(|(n, _)| *n == g.label) || grammars::known().iter().any(|n| *n == g.label) {
        return Some(g.label.into());
    }
    if let Some(ext) = g.extensions.first() {
        let probe = format!("x.{ext}");
        if let Some(l) = detect(Some(Path::new(&probe)), "") {
            return Some(l);
        }
    }
    lang_for_mime(g.mime)
}

/// Content-based language detection via Magika (run off the UI thread when
/// name, extension, shebang, and MIME didn't identify the file).
pub fn detect_content(path: Option<&Path>, text: &str) -> Option<String> {
    if path.is_some_and(says_plain) || text.trim().is_empty() {
        return None;
    }
    let g = magika::identify_bytes(text.as_bytes())?;
    lang_for_magika(&g)
}

/// What an untitled text is written in, when it says so clearly (a
/// shebang, JSON, a doctype, or lines with unmistakable marks): Tessera's
/// input's guess, a few more languages added.
pub fn guess(text: &str) -> Option<&'static str> {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    if let Some(l) = t.lines().next().filter(|l| l.starts_with("#!")) {
        return detect(None, l).and_then(|l| BUILTIN.iter().map(|b| b.0).chain(["fish", "nu", "perl", "php", "powershell", "r", "julia", "elixir", "erlang", "haskell", "awk", "make"]).find(|b| *b == l));
    }
    if (t.starts_with('{') || t.starts_with('[')) && serde_json::from_str::<serde_json::Value>(t.trim()).is_ok() {
        return Some("json");
    }
    let low = t.get(..t.len().min(64)).unwrap_or("").to_ascii_lowercase();
    if low.starts_with("<!doctype html") || low.starts_with("<html") {
        return Some("html");
    }
    if low.starts_with("<?xml") {
        return Some("xml");
    }
    let lines: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).take(200).collect();
    if lines.len() < 2 {
        let l = t.trim();
        for (marks, lang) in [
            (&["print(", "import ", "from ", "def ", "lambda "][..], "python"),
            (&["console.log(", "const ", "function "][..], "javascript"),
            (&["println!(", "let mut ", "fn main", "use std::"][..], "rust"),
            (&["fmt.Print", "package main"][..], "go"),
            (&["System.out.print", "public class "][..], "java"),
            (&["printf(\""][..], "c"),
            (&["std::cout", "#include", "using namespace std", "auto main("][..], "cpp"),
            (&["SELECT ", "select ", "CREATE TABLE ", "INSERT INTO "][..], "sql"),
        ] {
            if marks.iter().any(|m| l.starts_with(m)) {
                return Some(lang);
            }
        }
        return None;
    }
    let has = |pats: &[&str]| lines.iter().filter(|l| pats.iter().any(|p| l.trim_start().starts_with(p))).count();
    let score = [
        ("python", has(&["def ", "import ", "from ", "class ", "elif ", "print(", "if __name__"]) * 2 + lines.iter().filter(|l| l.trim_end().ends_with(':')).count()),
        ("rust", has(&["fn ", "let mut ", "use ", "impl ", "pub fn ", "struct ", "#[derive", "mod ", "pub struct "]) * 2),
        ("go", has(&["func ", "package ", "import (", "type "]) * 2 + lines.iter().filter(|l| l.contains(" := ")).count()),
        ("javascript", has(&["const ", "function ", "console.log", "export ", "import {", "let "]) * 2 + lines.iter().filter(|l| l.contains("=> ")).count()),
        ("typescript", has(&["interface ", "type ", "export interface ", "export type "]) * 2 + lines.iter().filter(|l| l.contains(": string") || l.contains(": number")).count() * 2),
        ("sql", lines.iter().filter(|l| { let u = l.trim_start().to_uppercase(); ["SELECT ", "INSERT ", "UPDATE ", "DELETE ", "CREATE ", "FROM ", "WHERE ", "JOIN ", "ALTER "].iter().any(|k| u.starts_with(k)) }).count() * 2),
        ("c", has(&["#include <stdio", "#include <stdlib", "int main", "printf(", "#define ", "typedef "]) * 2),
        ("cpp", has(&["#include <iostream", "#include <vector", "std::", "namespace ", "template<", "template <", "class "]) * 2),
        ("java", has(&["public class ", "import java.", "public static void", "private ", "package "]) * 2),
        ("html", has(&["<!doctype", "<html", "<div", "<p>", "<body", "<head"]) * 2),
        ("css", lines.iter().filter(|l| { let x = l.trim(); x.ends_with('{') && !x.contains('(') || (x.contains(": ") && x.ends_with(';') && !x.contains('(')) }).count()),
        ("markdown", has(&["# ", "## ", "### ", "- [ ] ", "```"]) * 2 + lines.iter().filter(|l| l.trim_start().starts_with("* ") || l.contains("](")).count()),
        ("bash", has(&["echo ", "if [", "fi", "then", "done", "export ", "for ", "while "]) + lines.iter().filter(|l| l.contains("$(") || l.contains("${")).count()),
        ("yaml", lines.iter().filter(|l| { let x = l.trim_start(); (x.starts_with("- ") || x.contains(": ")) && !x.contains('=') && !x.contains('|') && !x.ends_with(';') && !x.ends_with('{') }).count()),
        ("toml", lines.iter().filter(|l| { let x = l.trim(); (x.starts_with('[') && x.ends_with(']')) || x.contains(" = \"") }).count()),
        ("lua", has(&["local ", "function ", "end", "require("]) + lines.iter().filter(|l| l.contains(" then")).count()),
        ("ruby", has(&["def ", "end", "require '", "puts ", "class "]) + has(&["end"])),
    ];
    let best = score.iter().max_by_key(|(_, s)| *s).unwrap();
    // Clear marks on at least half the lines.
    if best.1 >= 3 && best.1 * 2 >= lines.len() { Some(best.0) } else { None }
}

struct Lang {
    language: Language,
    query: Query,
}

fn make_with(name: &str, fetch: bool) -> Option<Lang> {
    let (language, query) = language_of(name, fetch)?;
    let query = salvaged_query(&language, &query).or_else(|| Query::new(&language, "").ok())?;
    Some(Lang { language, query })
}

/// A language's grammar and its highlights query's text; `fetch`: from
/// Helix's archive when it isn't here yet (never on the UI thread).
fn language_of(name: &str, fetch: bool) -> Option<(Language, String)> {
    // (Plain text has no grammar to look for: plain.rs colours it.)
    if name == "text" {
        return None;
    }
    Some(match name {
        "bash" => (tree_sitter_bash::LANGUAGE.into(), tree_sitter_bash::HIGHLIGHT_QUERY.into()),
        "python" => (tree_sitter_python::LANGUAGE.into(), tree_sitter_python::HIGHLIGHTS_QUERY.into()),
        "javascript" => (tree_sitter_javascript::LANGUAGE.into(), tree_sitter_javascript::HIGHLIGHT_QUERY.into()),
        "typescript" => (
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            format!("{}\n{}", tree_sitter_javascript::HIGHLIGHT_QUERY, tree_sitter_typescript::HIGHLIGHTS_QUERY),
        ),
        "tsx" => (
            tree_sitter_typescript::LANGUAGE_TSX.into(),
            format!("{}\n{}", tree_sitter_javascript::HIGHLIGHT_QUERY, tree_sitter_typescript::HIGHLIGHTS_QUERY),
        ),
        "rust" => (tree_sitter_rust::LANGUAGE.into(), tree_sitter_rust::HIGHLIGHTS_QUERY.into()),
        "go" => (tree_sitter_go::LANGUAGE.into(), tree_sitter_go::HIGHLIGHTS_QUERY.into()),
        "c" => (tree_sitter_c::LANGUAGE.into(), tree_sitter_c::HIGHLIGHT_QUERY.into()),
        "cpp" => (tree_sitter_cpp::LANGUAGE.into(), format!("{}\n{}", tree_sitter_c::HIGHLIGHT_QUERY, tree_sitter_cpp::HIGHLIGHT_QUERY)),
        "java" => (tree_sitter_java::LANGUAGE.into(), tree_sitter_java::HIGHLIGHTS_QUERY.into()),
        "ruby" => (tree_sitter_ruby::LANGUAGE.into(), tree_sitter_ruby::HIGHLIGHTS_QUERY.into()),
        "lua" => (tree_sitter_lua::LANGUAGE.into(), tree_sitter_lua::HIGHLIGHTS_QUERY.into()),
        "json" => (tree_sitter_json::LANGUAGE.into(), tree_sitter_json::HIGHLIGHTS_QUERY.into()),
        "yaml" => (tree_sitter_yaml::LANGUAGE.into(), tree_sitter_yaml::HIGHLIGHTS_QUERY.into()),
        "toml" => (tree_sitter_toml_ng::LANGUAGE.into(), tree_sitter_toml_ng::HIGHLIGHTS_QUERY.into()),
        "html" => (tree_sitter_html::LANGUAGE.into(), tree_sitter_html::HIGHLIGHTS_QUERY.into()),
        "css" => (tree_sitter_css::LANGUAGE.into(), tree_sitter_css::HIGHLIGHTS_QUERY.into()),
        "markdown" => (tree_sitter_md::LANGUAGE.into(), tree_sitter_md::HIGHLIGHT_QUERY_BLOCK.into()),
        "sql" => (tree_sitter_sequel::LANGUAGE.into(), tree_sitter_sequel::HIGHLIGHTS_QUERY.into()),
        "bensh" | "tessh" => (tree_sitter_bensh::LANGUAGE.into(), tree_sitter_bensh::HIGHLIGHTS_QUERY.into()),
        // Anything else: Helix's grammar for it, if there is one.
        other => {
            if fetch {
                grammars::ensure(other).ok()?;
            } else if !grammars::is_here(other) {
                return None;
            }
            (grammars::load(other)?, grammars::highlights(other))
        }
    })
}

// ---- indentation (Helix's indent queries) ---------------------------------------------

/// Turbine's copies of Helix's indent queries for its built-in grammars.
fn own_indents(name: &str) -> Option<&'static str> {
    Some(match name {
        "bash" => include_str!("../queries/bash/indents.scm"),
        "c" => include_str!("../queries/c/indents.scm"),
        "cpp" => include_str!("../queries/cpp/indents.scm"),
        "css" => include_str!("../queries/css/indents.scm"),
        "ecma" => include_str!("../queries/ecma/indents.scm"),
        "go" => include_str!("../queries/go/indents.scm"),
        "java" => include_str!("../queries/java/indents.scm"),
        "javascript" => include_str!("../queries/javascript/indents.scm"),
        "json" => include_str!("../queries/json/indents.scm"),
        "lua" => include_str!("../queries/lua/indents.scm"),
        "python" => include_str!("../queries/python/indents.scm"),
        "ruby" => include_str!("../queries/ruby/indents.scm"),
        "rust" => include_str!("../queries/rust/indents.scm"),
        "tsx" => include_str!("../queries/tsx/indents.scm"),
        "_typescript" => include_str!("../queries/_typescript/indents.scm"),
        "typescript" => include_str!("../queries/typescript/indents.scm"),
        "yaml" => include_str!("../queries/yaml/indents.scm"),
        _ => return None,
    })
}

/// A language's indent query's text (with what it inherits).
fn indents_text(name: &str) -> String {
    grammars::query(name, "indents.scm", &own_indents)
}

thread_local! {
    static INDENTS: std::cell::RefCell<HashMap<String, Option<std::rc::Rc<(Language, Query)>>>> = Default::default();
}

/// A language's grammar and indent query, when it has both here.
fn indent_query(lang: &str) -> Option<std::rc::Rc<(Language, Query)>> {
    INDENTS.with(|c| {
        if let Some(q) = c.borrow().get(lang) {
            return q.clone();
        }
        let q = (|| {
            let src = indents_text(lang);
            if src.trim().is_empty() {
                return None;
            }
            let (language, _) = language_of(lang, false)?;
            let q = salvaged_query(&language, &src)?;
            Some(std::rc::Rc::new((language, q)))
        })();
        c.borrow_mut().insert(lang.to_string(), q.clone());
        q
    })
}

/// Whether the language's indent query has a block opening on `line` that
/// goes on past it (so a new line after it is indented): an `@indent`
/// node starting on the line and ending after it. None: the language has
/// no indent query here, or the parse ran out of time.
pub fn opens_indent(lang: &str, text: &str, line: usize, deadline: Duration) -> Option<bool> {
    if matches!(lang, "nasm" | "gas" | "asm") {
        return Some(asm::opens_indent(text, line));
    }
    let end = Instant::now() + deadline;
    if opens_indent_in(lang, text, line, end)? {
        return Some(true);
    }
    // (A block just begun has no body or closer yet, so the parser sees no
    // block: again with a pretend body and closer after the line — the
    // language's own (end, fi, done) or an indented line.)
    let line_end = text.split('\n').take(line + 1).map(|l| l.len() + 1).sum::<usize>().saturating_sub(1).min(text.len());
    // (Closing the blocks around it too, which the file hasn't closed yet
    // either while it's being written: one closer, then two, then three.)
    let words = outdent_words(lang);
    // (The pretend body a level deeper than the line: Python goes by it.)
    let own: String = text.split('\n').nth(line).unwrap_or("").chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let mut tails: Vec<String> = Vec::new();
    for k in 1..=3 {
        for w in words.iter().take(4) {
            tails.push(format!("\n{own}    x{}", format!("\n{w}").repeat(k)));
        }
    }
    tails.push(format!("\n{own}    pass"));
    for tail in tails {
        if Instant::now() > end {
            break;
        }
        let t = format!("{}{tail}{}", &text[..line_end], &text[line_end..]);
        if opens_indent_in(lang, &t, line, end) == Some(true) {
            return Some(true);
        }
    }
    Some(false)
}

fn opens_indent_in(lang: &str, text: &str, line: usize, end: Instant) -> Option<bool> {
    let iq = indent_query(lang)?;
    let (language, query) = &*iq;
    let mut p = Parser::new();
    p.set_language(language).ok()?;
    let mut over = |_: &tree_sitter::ParseState| if Instant::now() > end { std::ops::ControlFlow::Break(()) } else { std::ops::ControlFlow::Continue(()) };
    let bytes = text.as_bytes();
    let mut read = |i: usize, _: tree_sitter::Point| -> &[u8] { if i < bytes.len() { &bytes[i..] } else { b"" } };
    let tree = p.parse_with_options(&mut read, None, Some(tree_sitter::ParseOptions::new().progress_callback(&mut over)))?;
    let names = query.capture_names();
    let mut cursor = QueryCursor::new();
    // (Only the nodes that touch the line.)
    let line_start = text.split('\n').take(line).map(|l| l.len() + 1).sum::<usize>();
    let line_end = line_start + text.split('\n').nth(line).map_or(0, str::len);
    cursor.set_byte_range(line_start..line_end.max(line_start + 1).min(bytes.len().max(1)));
    let mut caps = cursor.captures(query, tree.root_node(), bytes);
    while let Some((m, i)) = caps.next() {
        let c = m.captures()[*i];
        let name = names[c.index as usize];
        if name != "indent" && name != "indent.always" {
            continue;
        }
        let (a, b) = (c.node.start_position(), c.node.end_position());
        // (Ends past the line: a block it opens. One ending at the very
        // start of a later line — its end just the newline — doesn't.)
        if a.row == line && (b.row > line + 1 || (b.row == line + 1 && b.column > 0)) {
            return Some(true);
        }
    }
    Some(false)
}

/// Each line's indent level for reindenting (Vim's `=`, Reindent Lines):
/// from the language's indent query (as Helix reads it: a line inside an
/// `@indent` node that starts on an earlier line is a level in, once per
/// line such nodes start on; a line starting with an `@outdent` node is a
/// level out), else from brackets. None for a line to leave as it is
/// (inside a string or comment that began earlier). Lines `l1..=l2`.
pub fn reindent_levels(lang: &str, text: &str, l1: usize, l2: usize, deadline: Duration) -> Vec<Option<usize>> {
    reindent_levels_if(lang, text, l1, l2, deadline, false).unwrap_or_default()
}

/// The same, only when the text is whole (it parses without errors; for
/// brackets, they balance): None while code is still being written, which
/// can't be placed yet (a line finished with Enter is left then).
pub fn reindent_levels_whole(lang: &str, text: &str, l1: usize, l2: usize, deadline: Duration) -> Option<Vec<Option<usize>>> {
    reindent_levels_if(lang, text, l1, l2, deadline, true)
}

fn reindent_levels_if(lang: &str, text: &str, l1: usize, l2: usize, deadline: Duration, whole: bool) -> Option<Vec<Option<usize>>> {
    let end = Instant::now() + deadline;
    let n = text.split('\n').count();
    let (l1, l2) = (l1.min(n.saturating_sub(1)), l2.min(n.saturating_sub(1)));
    let levels = match query_levels(lang, text, end, whole) {
        Some(Some(l)) => l,
        // (Parsed with errors and whole text asked for.)
        Some(None) => return None,
        None => {
            if whole && !brackets_balance(text) {
                return None;
            }
            bracket_levels(text)
        }
    };
    Some((l1..=l2).map(|l| levels.get(l).copied().flatten()).collect())
}

fn brackets_balance(text: &str) -> bool {
    let mut d: i64 = 0;
    for c in text.chars() {
        match c {
            '(' | '[' | '{' => d += 1,
            ')' | ']' | '}' => d -= 1,
            _ => {}
        }
    }
    d == 0
}

/// None: no indent query here; Some(None): it parsed with errors and
/// `whole` was asked for.
fn query_levels(lang: &str, text: &str, end: Instant, whole: bool) -> Option<Option<Vec<Option<usize>>>> {
    let iq = indent_query(lang)?;
    let (language, query) = &*iq;
    let mut p = Parser::new();
    p.set_language(language).ok()?;
    let mut over = |_: &tree_sitter::ParseState| if Instant::now() > end { std::ops::ControlFlow::Break(()) } else { std::ops::ControlFlow::Continue(()) };
    let bytes = text.as_bytes();
    let mut read = |i: usize, _: tree_sitter::Point| -> &[u8] { if i < bytes.len() { &bytes[i..] } else { b"" } };
    let tree = p.parse_with_options(&mut read, None, Some(tree_sitter::ParseOptions::new().progress_callback(&mut over)))?;
    if whole && tree.root_node().has_error() {
        return Some(None);
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let n = lines.len();
    let starts: Vec<usize> = lines.iter().scan(0usize, |acc, l| {
        let s = *acc;
        *acc += l.len() + 1;
        Some(s)
    }).collect();
    let first_col = |l: usize| lines[l].len() - lines[l].trim_start().len();
    // (For each row blocks start on: the furthest row one goes to.)
    let mut furthest: HashMap<usize, usize> = HashMap::new();
    let mut out = vec![false; n];
    let mut whole_lines: Vec<(usize, usize)> = Vec::new();
    let names = query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut caps = cursor.captures(query, tree.root_node(), bytes);
    while let Some((m, i)) = caps.next() {
        let c = m.captures()[*i];
        let name = names[c.index as usize];
        let (a, b) = (c.node.start_position(), c.node.end_position());
        match name {
            "indent" | "indent.always" => {
                // (A node ending at a line's very start doesn't take that line.)
                let last = if b.column == 0 { b.row.saturating_sub(1) } else { b.row };
                // (Helix's predicates: not this kind of node.)
                if query.general_predicates(m.pattern_index).iter().any(|p| {
                    p.operator.as_ref() == "not-kind-eq?" && p.args.iter().any(|a| matches!(a, tree_sitter::QueryPredicateArg::String(k) if k.as_ref() == c.node.kind()))
                }) {
                    continue;
                }
                // (Scope "all": the node's own lines, when it starts a line
                // of its own after its parent's - a body without braces.)
                let all = query.property_settings(m.pattern_index).iter().any(|p| p.key.as_ref() == "scope" && p.value.as_deref() == Some("all"));
                if all {
                    if a.row < n && a.column == first_col(a.row) && c.node.parent().is_some_and(|pa| pa.start_position().row < a.row) {
                        whole_lines.push((a.row, last.min(n - 1)));
                    }
                    continue;
                }
                if last > a.row {
                    let e = furthest.entry(a.row).or_insert(last);
                    *e = (*e).max(last);
                }
            }
            "outdent" | "outdent.always" => {
                if a.row < n && a.column == first_col(a.row) {
                    out[a.row] = true;
                }
            }
            _ => {}
        }
    }
    let mut diff = vec![0i64; n + 1];
    // (A body without braces on lines of its own - `scope all` - its own
    // lines in a level: the `if`/`for` line stays, the body steps in.)
    for (s, e) in whole_lines {
        diff[s] += 1;
        diff[(e + 1).min(n)] -= 1;
    }
    for (s, e) in furthest {
        if s + 1 <= e.min(n - 1) {
            diff[s + 1] += 1;
            diff[e.min(n - 1) + 1] -= 1;
        }
    }
    let mut level = 0i64;
    let mut res = Vec::with_capacity(n);
    for l in 0..n {
        level += diff[l];
        let blank = lines[l].trim().is_empty();
        // (Inside a string or comment that began on an earlier line: left.)
        let at = starts[l] + first_col(l);
        let mut node = tree.root_node().descendant_for_byte_range(at, at);
        let mut inside = false;
        while let Some(nd) = node {
            let k = nd.kind();
            if (k.contains("string") || k.contains("comment") || k.contains("heredoc")) && nd.start_position().row < l && !blank {
                inside = true;
                break;
            }
            node = nd.parent();
        }
        res.push(if inside { None } else if blank { Some(0) } else { Some((level - i64::from(out[l])).max(0) as usize) });
    }
    Some(Some(res))
}

/// Levels by brackets: ( [ { open, ) ] } close; strings and comments
/// (// # /* */ and quotes) skipped. A line starting with a closer is a
/// level out.
fn bracket_levels(text: &str) -> Vec<Option<usize>> {
    let mut res = Vec::new();
    let mut depth: i64 = 0;
    let mut in_block = false;
    for line in text.split('\n') {
        let t = line.trim_start();
        if in_block {
            res.push(None);
        } else if t.is_empty() {
            res.push(Some(0));
        } else {
            let closer = t.starts_with([')', ']', '}']);
            res.push(Some((depth - i64::from(closer)).max(0) as usize));
        }
        let mut chars = line.chars().peekable();
        let mut quote: Option<char> = None;
        while let Some(c) = chars.next() {
            if in_block {
                if c == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    in_block = false;
                }
                continue;
            }
            if let Some(q) = quote {
                if c == '\\' {
                    chars.next();
                } else if c == q {
                    quote = None;
                }
                continue;
            }
            match c {
                '"' | '\'' | '`' => quote = Some(c),
                '/' if chars.peek() == Some(&'/') => break,
                '/' if chars.peek() == Some(&'*') => {
                    chars.next();
                    in_block = true;
                }
                '#' => break,
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = (depth - 1).max(0),
                _ => {}
            }
        }
    }
    res
}

/// Words that close a block (an indent query's `"end" @outdent` and the
/// like): typed alone on a line, the line steps back a level.
pub fn outdent_words(lang: &str) -> Vec<String> {
    if matches!(lang, "nasm" | "gas" | "asm") {
        return asm::outdent_words();
    }
    let src = indents_text(lang);
    let mut out: Vec<String> = Vec::new();
    // (Strings in the [ … ] or alone just before an @outdent capture.)
    let mut i = 0;
    while let Some(at) = src[i..].find("@outdent") {
        let at = i + at;
        let before = src[..at].trim_end();
        let group = if before.ends_with(']') {
            before.rfind('[').map(|s| &before[s..])
        } else {
            before.rfind(char::is_whitespace).map(|s| &before[s..]).or(Some(before))
        };
        if let Some(g) = group {
            for w in g.split('"').skip(1).step_by(2) {
                if w.chars().all(|c| c.is_alphanumeric() || c == '_') && !w.is_empty() && !out.iter().any(|x| x == w) {
                    out.push(w.to_string());
                }
            }
        }
        i = at + 8;
    }
    out
}

/// A highlights query, less the rules this tree-sitter can't read (Helix's
/// are written for its own tree-sitter version).
fn salvaged_query(language: &Language, src: &str) -> Option<Query> {
    let mut src = src.to_string();
    for _ in 0..40 {
        match Query::new(language, &src) {
            Ok(q) => return Some(q),
            Err(e) => {
                let (start, end) = top_level_form(&src, e.offset)?;
                src.replace_range(start..end, "");
            }
        }
    }
    None
}

fn top_level_form(src: &str, at: usize) -> Option<(usize, usize)> {
    let b = src.as_bytes();
    let (mut depth, mut start, mut i, mut in_str) = (0i32, None::<usize>, 0usize, false);
    let mut forms: Vec<(usize, usize)> = vec![];
    while i < b.len() {
        let c = b[i];
        if in_str {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                in_str = false;
            }
        } else if c == b';' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'"' {
            in_str = true;
        } else if c == b'(' || c == b'[' {
            if depth == 0 && start.is_none() {
                start = Some(i);
            }
            depth += 1;
        } else if c == b')' || c == b']' {
            depth -= 1;
            if depth == 0 {
                let mut j = i + 1;
                while j < b.len() && b[j] != b'(' && b[j] != b'[' && b[j] != b';' && b[j] != b'\n' {
                    j += 1;
                }
                if let Some(s) = start.take() {
                    forms.push((s, j));
                }
            }
        }
        i += 1;
    }
    forms
        .iter()
        .copied()
        .find(|&(s, e)| s <= at && at < e.max(s + 1))
        .or_else(|| forms.iter().copied().filter(|&(s, _)| s <= at).last())
        .or(forms.first().copied())
}

/// A capture's kind: its first part ("keyword.control" is a keyword), with
/// prose markup read as the code kind it looks like.
fn kind_of(name: &str) -> &str {
    match name {
        "text.title" | "markup.heading" => "keyword",
        "text.literal" | "markup.raw" | "markup.raw.block" => "string",
        "text.uri" | "markup.link.url" => "url",
        "text.reference" | "markup.link" | "markup.link.label" => "function",
        "text.emphasis" | "text.strong" | "markup.italic" | "markup.bold" => "attribute",
        "markup.list" | "markup.quote" => "punctuation",
        _ => name.split('.').next().unwrap_or(""),
    }
}

/// Spans for one line: (start byte, end byte, kind index), later over earlier.
pub type LineSpans = Vec<(u32, u32, u8)>;

/// Highlight a whole text: spans per line. None when there's no grammar.
/// A language's grammar and query, made once per thread.
fn cached(lang: &str) -> Option<std::rc::Rc<Lang>> {
    cached_with(lang, true)
}

fn cached_with(lang: &str, fetch: bool) -> Option<std::rc::Rc<Lang>> {
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<String, Option<std::rc::Rc<Lang>>>> = Default::default();
    }
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(l) = c.get(lang) {
            if fetch || l.is_some() {
                return l.clone();
            }
        }
        let l = make_with(lang, fetch).map(std::rc::Rc::new);
        if fetch || l.is_some() {
            c.insert(lang.to_string(), l.clone());
        }
        l
    })
}

/// A text's shape, from its syntax tree: what folds, what selections grow
/// through, and where definitions start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Structure {
    /// Foldable regions: (first line, last line hidden), by first line.
    pub folds: Vec<(usize, usize)>,
    /// Named nodes' byte ranges (selection grows through them), sorted by
    /// start, the outer one first.
    pub nodes: Vec<(u32, u32)>,
    /// Lines where definitions (functions, types, ...) start.
    pub defs: Vec<usize>,
    /// Syntax errors the parse found: (line, start byte, end byte in the
    /// line, message).
    pub errors: Vec<(usize, usize, usize, String)>,
}

pub fn highlight(lang: &str, text: &str, deadline: Duration) -> Option<Vec<LineSpans>> {
    analyze(lang, text, deadline).map(|(h, _)| h)
}

/// The structure of a parsed tree.
fn structure(tree: &tree_sitter::Tree, text: &str, end: Instant) -> Structure {
    let bytes = text.as_bytes();
    let mut st = Structure::default();
    let mut folds: HashMap<usize, usize> = HashMap::new();
    let mut cursor = tree.walk();
    let root = tree.root_node().id();
    'walk: loop {
        let node = cursor.node();
        // (Syntax errors: what's unexpected, or what's missing.)
        if (node.is_error() || node.is_missing()) && st.errors.len() < 100 {
            let (a, b) = (node.start_position(), node.end_position());
            let end = if b.row == a.row { b.column.max(a.column + 1) } else { a.column + 1 };
            let msg = if node.is_missing() {
                format!("missing {}", if node.kind().chars().all(|c| c.is_alphanumeric() || c == '_') { node.kind().to_string() } else { format!("`{}`", node.kind()) })
            } else {
                let t = text.get(node.start_byte()..node.end_byte()).unwrap_or("").trim();
                if !t.is_empty() && t.len() <= 24 && !t.contains('\n') { format!("syntax error: unexpected `{t}`") } else { "syntax error".into() }
            };
            st.errors.push((a.row, a.column, end, msg));
        }
        if node.is_named() && node.id() != root {
            if st.nodes.len() < 200_000 {
                st.nodes.push((node.start_byte() as u32, node.end_byte() as u32));
            }
            let (a, b) = (node.start_position(), node.end_position());
            // (A body that starts below its header folds with the header.)
            let body_below = (node.kind() == "block" || node.kind().contains("body")) && node.parent().is_some_and(|p| p.start_position().row < a.row);
            if b.row > a.row && !body_below {
                // A closing bracket's line stays shown (`fn main() {⋯` then `}`).
                let line_start = bytes[..node.end_byte().min(bytes.len())].iter().rposition(|&c| c == b'\n').map(|i| i + 1).unwrap_or(0);
                let before = &text[line_start..node.end_byte().min(text.len())];
                let last = if !before.trim().is_empty() && before.trim().chars().all(|c| matches!(c, '}' | ')' | ']' | ';' | ',')) || before.trim().starts_with("end") && before.trim().len() <= 4 {
                    b.row - 1
                } else if before.trim().is_empty() {
                    // (Ends at the start of the next line.)
                    b.row - 1
                } else {
                    b.row
                };
                if last > a.row {
                    let e = folds.entry(a.row).or_insert(last);
                    *e = (*e).max(last);
                }
            }
            if symbol_kind(node.kind()).is_some() && st.defs.last() != Some(&a.row) {
                st.defs.push(a.row);
            }
        }
        if cursor.goto_first_child() {
            continue;
        }
        if Instant::now() > end {
            break;
        }
        loop {
            if cursor.goto_next_sibling() {
                continue 'walk;
            }
            if !cursor.goto_parent() {
                break 'walk;
            }
        }
    }
    st.folds = folds.into_iter().collect();
    st.folds.sort();
    st.nodes.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    st.nodes.dedup();
    st.defs.sort();
    st.defs.dedup();
    st
}

/// Blocks by indentation (a header line, then lines indented under it):
/// folds, and tessh's definitions (def, class, defmacro, defop).
fn indent_blocks(text: &str) -> (Vec<(usize, usize)>, Vec<Symbol>) {
    let lines: Vec<&str> = text.lines().collect();
    let indent = |l: &str| l.len() - l.trim_start().len();
    let mut folds = Vec::new();
    let mut defs = Vec::new();
    let mut open: Vec<(usize, usize)> = Vec::new(); // (line, indent) of headers
    for (i, l) in lines.iter().enumerate() {
        if l.trim().is_empty() || l.trim_start().starts_with('#') {
            continue;
        }
        let ind = indent(l);
        while let Some(&(h, hi)) = open.last() {
            if ind > hi {
                break;
            }
            open.pop();
            // The block ends at its last non-blank line.
            let mut last = i - 1;
            while last > h && lines[last].trim().is_empty() {
                last -= 1;
            }
            if last > h {
                folds.push((h, last));
            }
        }
        let depth = open.len();
        let mut w = l.split_whitespace();
        let kind = match w.next() {
            Some("def") => Some("function"),
            Some("class") => Some("class"),
            Some("defmacro") | Some("defop") => Some("function"),
            Some("async") if l.split_whitespace().nth(1) == Some("def") => {
                w.next();
                Some("function")
            }
            _ => None,
        };
        if let (Some(kind), Some(name)) = (kind, w.next()) {
            let name: String = name.chars().take_while(|c| !matches!(c, '(' | ':' | ' ')).collect();
            defs.push(Symbol { name, kind, line: i, depth });
        }
        if lines.get(i + 1..).and_then(|r| r.iter().find(|x| !x.trim().is_empty())).is_some_and(|n| indent(n) > ind) {
            open.push((i, ind));
        }
    }
    let n = lines.len();
    while let Some((h, _)) = open.pop() {
        let mut last = n.saturating_sub(1);
        while last > h && lines[last].trim().is_empty() {
            last -= 1;
        }
        if last > h {
            folds.push((h, last));
        }
    }
    folds.sort();
    (folds, defs)
}

/// Highlight spans per line, and the text's structure. None when there's
/// no grammar.
pub fn analyze(lang: &str, text: &str, deadline: Duration) -> Option<(Vec<LineSpans>, Structure)> {
    analyze_impl(lang, text, deadline, true)
}

/// Like [`analyze`], but never downloads or unpacks missing grammars: safe
/// to call on the UI thread with a short deadline so freshly opened files
/// render highlighted on their very first frame.
pub fn analyze_local(lang: &str, text: &str, deadline: Duration) -> Option<(Vec<LineSpans>, Structure)> {
    analyze_impl(lang, text, deadline, false)
}

fn analyze_impl(lang: &str, text: &str, deadline: Duration, fetch: bool) -> Option<(Vec<LineSpans>, Structure)> {
    if lang == "basic" {
        return Some(basic::analyze(text));
    }
    if matches!(lang, "nasm" | "gas" | "asm") {
        return Some(asm::analyze(text));
    }
    let l = cached_with(lang, fetch)?;
    let end = Instant::now() + deadline;
    let mut p = Parser::new();
    p.set_language(&l.language).ok()?;
    let mut over = |_: &tree_sitter::ParseState| {
        if Instant::now() > end { std::ops::ControlFlow::Break(()) } else { std::ops::ControlFlow::Continue(()) }
    };
    let bytes = text.as_bytes();
    let mut read = |i: usize, _: tree_sitter::Point| -> &[u8] { if i < bytes.len() { &bytes[i..] } else { b"" } };
    let tree = p.parse_with_options(&mut read, None, Some(tree_sitter::ParseOptions::new().progress_callback(&mut over)))?;

    let line_starts: Vec<usize> =
        std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let mut lines: Vec<LineSpans> = vec![Vec::new(); line_starts.len()];
    let names = l.query.capture_names();
    let mut cursor = QueryCursor::new();
    let mut caps = cursor.captures(&l.query, tree.root_node(), bytes);
    let mut n = 0usize;
    while let Some((m, i)) = caps.next() {
        n += 1;
        if n % 4096 == 0 && Instant::now() > end {
            break;
        }
        let c = m.captures()[*i];
        let Some(kind) = kind_index(kind_of(names[c.index as usize])) else { continue };
        let (s, e) = (c.node.start_byte(), c.node.end_byte().min(text.len()));
        if e <= s {
            continue;
        }
        // Split across lines.
        let mut li = line_starts.partition_point(|&x| x <= s).saturating_sub(1);
        while li < line_starts.len() && line_starts[li] < e {
            let ls = line_starts[li];
            let le = line_starts.get(li + 1).map(|x| x - 1).unwrap_or(text.len());
            let a = s.max(ls) - ls;
            let b = e.min(le).saturating_sub(ls);
            if b > a {
                lines[li].push((a as u32, b as u32, kind));
            }
            li += 1;
        }
    }
    let mut st = structure(&tree, text, end + Duration::from_millis(500));
    if lang == "bensh" || lang == "tessh" {
        // (bensh's grammar is a line at a time: its strings' $x and $(…)
        // come from its own splitter, its blocks from indentation.)
        lines = vec![Vec::new(); line_starts.len()];
        // (Its query's first match wins; here later spans win: reversed.)
        for (s0, e0, k) in tree_sitter_bensh::highlight::spans(text).into_iter().rev() {
            let Some(kind) = kind_index(kind_of(k)) else { continue };
            let mut li = line_starts.partition_point(|&x| x <= s0).saturating_sub(1);
            while li < line_starts.len() && line_starts[li] < e0 {
                let ls = line_starts[li];
                let le = line_starts.get(li + 1).map(|x| x - 1).unwrap_or(text.len());
                let (a, b) = (s0.max(ls) - ls, e0.min(le).saturating_sub(ls));
                if b > a {
                    lines[li].push((a as u32, b as u32, kind));
                }
                li += 1;
            }
        }
        let (folds, defs) = indent_blocks(text);
        st.folds = folds;
        st.defs = defs.into_iter().map(|d| d.line).collect();
    }
    Some((lines, st))
}

/// A named definition in a file (the Outline): functions, types, classes,
/// modules, ... `depth` is how many other symbols it sits inside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    /// "function", "method", "class", "struct", "enum", "trait", "interface",
    /// "impl", "module", "type", "constant", "heading".
    pub kind: &'static str,
    /// 0-based line of the definition.
    pub line: usize,
    pub depth: usize,
}

/// What kind of symbol a tree-sitter node is, from its node type (grammars
/// name their definitions alike: function_item, function_definition,
/// class_declaration, ...).
fn symbol_kind(node_kind: &str) -> Option<&'static str> {
    let k = node_kind;
    if k.ends_with("_call") || k.contains("call_expression") || k.ends_with("_reference") || k.ends_with("_identifier") {
        return None;
    }
    let def = k.ends_with("_item") || k.ends_with("_definition") || k.ends_with("_declaration") || k.ends_with("_specifier") || k.ends_with("_statement");
    if !def && !matches!(k, "atx_heading" | "setext_heading" | "section") {
        return None;
    }
    Some(match () {
        _ if k.starts_with("function") || k.starts_with("func_") || k == "function_signature_item" => "function",
        _ if k.starts_with("method") => "method",
        _ if k.starts_with("class") => "class",
        _ if k.starts_with("struct") => "struct",
        _ if k.starts_with("enum") => "enum",
        _ if k.starts_with("trait") => "trait",
        _ if k.starts_with("interface") || k.starts_with("protocol") => "interface",
        _ if k.starts_with("impl") => "impl",
        _ if k.starts_with("mod") || k.starts_with("namespace") || k.starts_with("module") => "module",
        _ if k.starts_with("type") || k.starts_with("union") => "type",
        _ if k.starts_with("const") || k.starts_with("static") => "constant",
        _ if k.contains("heading") || k == "section" => "heading",
        _ => return None,
    })
}

/// The definitions in a text, in order (the editor's Outline). None when
/// there's no grammar for the language.
pub fn symbols(lang: &str, text: &str, deadline: Duration) -> Option<Vec<Symbol>> {
    if lang == "bensh" || lang == "tessh" {
        return Some(indent_blocks(text).1);
    }
    if lang == "basic" {
        return Some(basic::symbols(text));
    }
    if matches!(lang, "nasm" | "gas" | "asm") {
        return Some(asm::symbols(text));
    }
    let l = cached(lang)?;
    let end = Instant::now() + deadline;
    let mut p = Parser::new();
    p.set_language(&l.language).ok()?;
    let mut over = |_: &tree_sitter::ParseState| {
        if Instant::now() > end { std::ops::ControlFlow::Break(()) } else { std::ops::ControlFlow::Continue(()) }
    };
    let bytes = text.as_bytes();
    let mut read = |i: usize, _: tree_sitter::Point| -> &[u8] { if i < bytes.len() { &bytes[i..] } else { b"" } };
    let tree = p.parse_with_options(&mut read, None, Some(tree_sitter::ParseOptions::new().progress_callback(&mut over)))?;
    let mut out = Vec::new();
    let mut cursor = tree.walk();
    // Depth-first, counting the symbols we're inside.
    let mut stack: Vec<bool> = Vec::new();
    let mut depth = 0usize;
    'walk: loop {
        let node = cursor.node();
        let mut is_sym = false;
        if let Some(kind) = symbol_kind(node.kind()) {
            // (C's and C++'s names are in the declarator, followed down
            // through pointers and parameter lists to the name itself; the
            // `type` field there is the return type. Rust's impl blocks go by
            // their type.)
            let declared = node.child_by_field_name("declarator").map(|mut d| {
                while let Some(inner) = d.child_by_field_name("declarator") {
                    d = inner;
                }
                d
            });
            let name = node
                .child_by_field_name("name")
                .or(declared)
                .or_else(|| node.child_by_field_name("type"))
                .and_then(|n| n.utf8_text(bytes).ok())
                .map(|s| s.lines().next().unwrap_or("").trim().to_string())
                .or_else(|| {
                    // (Markdown headings: their text.)
                    (kind == "heading").then(|| node.utf8_text(bytes).ok()).flatten().map(|s| s.lines().next().unwrap_or("").trim_start_matches('#').trim().to_string())
                });
            if let Some(name) = name.filter(|n| !n.is_empty()) {
                out.push(Symbol { name, kind, line: node.start_position().row, depth });
                is_sym = true;
            }
        }
        if cursor.goto_first_child() {
            stack.push(is_sym);
            if is_sym {
                depth += 1;
            }
            continue;
        }
        if Instant::now() > end {
            break;
        }
        loop {
            if cursor.goto_next_sibling() {
                continue 'walk;
            }
            if !cursor.goto_parent() {
                break 'walk;
            }
            if stack.pop() == Some(true) {
                depth -= 1;
            }
        }
    }
    Some(out)
}

/// The result for one request.
#[derive(Debug)]
pub struct Highlights {
    pub id: u64,
    pub version: u64,
    /// None: no grammar for that language here.
    pub lines: Option<Vec<LineSpans>>,
    pub structure: Option<Structure>,
    /// Set when the worker thread identified the language from content (Magika).
    pub detected_lang: Option<String>,
}

struct Job {
    id: u64,
    version: u64,
    lang: String,
    path: Option<std::path::PathBuf>,
    detect: bool,
    text: String,
}

/// A worker thread that highlights; only the newest request per document
/// is done.
pub struct Highlighter {
    tx: Sender<Job>,
    rx: Receiver<Highlights>,
}

impl Default for Highlighter {
    fn default() -> Self {
        Self::new()
    }
}

impl Highlighter {
    pub fn new() -> Self {
        let (tx, jobs) = mpsc::channel::<Job>();
        let (done, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("turbine-syntax".into())
            .spawn(move || {
                let mut waited: std::collections::HashSet<String> = std::collections::HashSet::new();
                while let Ok(first) = jobs.recv() {
                    let mut latest: HashMap<u64, Job> = HashMap::new();
                    latest.insert(first.id, first);
                    for j in jobs.try_iter() {
                        latest.insert(j.id, j);
                    }
                    for (_, j) in latest {
                        let mut lang = j.lang;
                        let mut detected_lang = None;
                        if j.detect {
                            if let Some(l) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                detect_content(j.path.as_deref(), &j.text)
                            }))
                            .ok()
                            .flatten()
                            {
                                detected_lang = Some(l.clone());
                                lang = l;
                            }
                        }
                        // (A grammar or query that panics on some text costs
                        // that text its colours, never the thread: else no
                        // file would be coloured again.)
                        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| analyze(&lang, &j.text, Duration::from_secs(2)))).ok().flatten();
                        // (A grammar not tried or unpacked yet: plain for now,
                        // and the real colours once it's ready, once per language.)
                        if got.is_none() && lang != "text" && grammars::is_known(&lang) && waited.insert(lang.clone()) {
                            let done = done.clone();
                            let (id, version, lang, text) = (j.id, j.version, lang.clone(), j.text.clone());
                            std::thread::spawn(move || {
                                if grammars::ensure(&lang).is_ok() {
                                    if let Some((l, s)) = analyze(&lang, &text, Duration::from_secs(2)) {
                                        let _ = done.send(Highlights { id, version, lines: Some(l), structure: Some(s), detected_lang: None });
                                    }
                                }
                            });
                        }
                        let (lines, structure) = match got {
                            Some((l, s)) => (Some(l), Some(s)),
                            // No grammar (or plain text): what all text
                            // shares, and indentation's folds.
                            None => {
                                let plain = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                    let folds = if j.text.len() < 4 << 20 { indent_blocks(&j.text).0 } else { Vec::new() };
                                    (plain::spans(&j.text), folds)
                                }));
                                match plain {
                                    Ok((spans, folds)) => (Some(spans), Some(Structure { folds, ..Structure::default() })),
                                    Err(_) => (None, None),
                                }
                            }
                        };
                        if done.send(Highlights { id: j.id, version: j.version, lines, structure, detected_lang }).is_err() {
                            return;
                        }
                    }
                }
            })
            .expect("syntax thread");
        Highlighter { tx, rx }
    }

    pub fn request(&self, id: u64, version: u64, lang: &str, text: String) {
        let _ = self.tx.send(Job { id, version, lang: lang.into(), path: None, detect: false, text });
    }

    /// Highlight, asking the worker thread to identify the language from
    /// content via Magika first (so inference never blocks the UI thread).
    pub fn request_detect(&self, id: u64, version: u64, path: Option<std::path::PathBuf>, text: String) {
        let _ = self.tx.send(Job { id, version, lang: "text".into(), path, detect: true, text });
    }

    pub fn results(&self) -> Vec<Highlights> {
        self.rx.try_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_parse_finds_syntax_errors() {
        use std::time::Duration;
        let (_, st) = super::analyze("json", "{\n  \"a\": 1,\n  \"b\": \n}\n", Duration::from_secs(2)).unwrap();
        assert!(!st.errors.is_empty(), "{:?}", st.errors);
        let (_, st) = super::analyze("rust", "fn main() {\n    let x = 1 +;\n}\n", Duration::from_secs(2)).unwrap();
        assert!(st.errors.iter().any(|e| e.0 == 1), "{:?}", st.errors);
        let (_, st) = super::analyze("rust", "fn main() {\n    let x = 1;\n}\n", Duration::from_secs(2)).unwrap();
        assert!(st.errors.is_empty(), "{:?}", st.errors);
    }

    #[test]
    fn indent_queries_find_the_lines_that_open_blocks() {
        use std::time::Duration;
        let d = Duration::from_millis(200);
        let cases: &[(&str, &str, usize, bool)] = &[
            ("lua", "function f()\n", 0, true),
            ("lua", "if x then\nend\n", 0, true),
            ("lua", "local y = 1\n", 0, false),
            ("python", "def f():\n", 0, true),
            ("python", "x = 1\n", 0, false),
            ("ruby", "def foo\n", 0, true),
            ("ruby", "def foo\nend\n", 0, true),
            ("bash", "if true; then\nfi\n", 0, true),
            ("rust", "fn main() {\n}\n", 0, true),
            ("rust", "let x = 1;\n", 0, false),
            ("go", "func main() {\n}\n", 0, true),
            ("c", "int main(void) {\n}\n", 0, true),
            ("yaml", "key:\n  a: 1\n", 0, true),
            ("ruby", "class A\n  def foo\n", 1, true),
            ("bash", "f() {\n  for x in a b; do\n", 1, true),
            ("bash", "while true; do\n", 0, true),
            ("python", "class A:\n    def f(self):\n", 1, true),
            ("lua", "function f()\n    while x do\n", 1, true),
        ];
        let mut wrong = Vec::new();
        for (lang, text, line, want) in cases {
            let got = super::opens_indent(lang, text, *line, d);
            if got != Some(*want) {
                wrong.push(format!("{lang} {text:?}: {got:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert!(super::outdent_words("lua").contains(&"end".to_string()), "{:?}", super::outdent_words("lua"));
        assert!(super::outdent_words("ruby").contains(&"end".to_string()));
    }

    #[test]
    fn guesses_untitled_text() {
        use super::guess;
        assert_eq!(guess("#!/usr/bin/env python3\nx = 1\n"), Some("python"));
        assert_eq!(guess("{\"a\": [1, 2]}"), Some("json"));
        assert_eq!(guess("def f(x):\n    return x\n\nimport os\n"), Some("python"));
        assert_eq!(guess("fn main() {\n    let mut x = 1;\n}\nuse std::fmt;\n"), Some("rust"));
        assert_eq!(guess("SELECT a\nFROM t\nWHERE b = 1\n"), Some("sql"));
        assert_eq!(guess("# Title\n\nSome text with a [link](x).\n## More\n"), Some("markdown"));
        assert_eq!(guess("hello there\nhow are you\n"), None);
        assert_eq!(guess("#!/usr/bin/env bensh\nls\n"), Some("bensh"));
        assert_eq!(guess("#!/usr/bin/env tessh\nls\n"), Some("bensh"));
    }

    #[test]
    fn c_functions_go_by_their_names() {
        let src = "static const char *name_of(int x) { return 0; }\nbool ready(void) { return 1; }\nstruct point { int x; };\n";
        let syms = super::symbols("c", src, std::time::Duration::from_secs(1)).unwrap();
        let names: Vec<&str> = syms.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"name_of") && names.contains(&"ready") && names.contains(&"point"), "{names:?}");
        assert!(!names.contains(&"bool") && !names.contains(&"char"), "{names:?}");
        // (Rust's impl blocks still go by their type.)
        let r = super::symbols("rust", "struct S;\nimpl S { fn f() {} }\n", std::time::Duration::from_secs(1)).unwrap();
        assert!(r.iter().any(|s| s.name == "S" && s.kind == "impl"), "{r:?}");
    }

    #[test]
    fn bensh_highlights_folds_outline() {
        let src = "# tools\ndef greet name\n    print \"hi $name\"\n    if name\n        echo yes\n\nclass Box\n    def size self\n        return 1\nls -la | grep x\n";
        assert_eq!(super::detect(Some(std::path::Path::new("a.ben")), ""), Some("bensh".into()));
        assert_eq!(super::detect(Some(std::path::Path::new("a.tsh")), ""), Some("bensh".into()));
        assert_eq!(super::detect(None, "#!/usr/bin/env bensh"), Some("bensh".into()));
        let (lines, st) = super::analyze("bensh", src, std::time::Duration::from_secs(2)).unwrap();
        let kind = |line: usize, word: &str| {
            let l = src.lines().nth(line).unwrap();
            let b = l.find(word).unwrap() as u32;
            lines[line].iter().rev().find(|(s, e, _)| *s <= b && b < *e).map(|x| super::KINDS[x.2 as usize])
        };
        assert_eq!(kind(1, "def"), Some("keyword"));
        assert_eq!(kind(2, "$name"), Some("variable"));
        assert_eq!(kind(0, "tools"), Some("comment"));
        assert_eq!(kind(9, "-la"), Some("attribute"));
        assert_eq!(st.folds, vec![(1, 4), (3, 4), (6, 8), (7, 8)]);
        assert_eq!(st.defs, vec![1, 6, 7]);
        let syms = super::symbols("bensh", src, std::time::Duration::from_secs(1)).unwrap();
        let got: Vec<_> = syms.iter().map(|s| (s.name.as_str(), s.kind, s.depth)).collect();
        assert_eq!(got, vec![("greet", "function", 0), ("Box", "class", 0), ("size", "function", 1)]);

        // Newer tessh syntax: glued $vars in paths, typed params, -> None,
        // spaced assignments, paren calls, kwargs, \cmd, rec/inherit.
        let src2 = "def write_exec [path:str body:str] -> None\n  real_bin = $raw/bin/x86_64-$src\n  if (os.path.exists $real_bin)\n    os.makedirs $out/bin/$dst exist_ok=True\n    \\make -j4\ndef recipe [{fetch}] = rec\n  inherit build\n";
        let (lines2, _) = super::analyze("bensh", src2, std::time::Duration::from_secs(2)).unwrap();
        let kind2 = |line: usize, word: &str| {
            let l = src2.lines().nth(line).unwrap();
            let b = l.find(word).unwrap() as u32;
            lines2[line].iter().rev().find(|(s, e, _)| *s <= b && b < *e).map(|x| super::KINDS[x.2 as usize])
        };
        assert_eq!(kind2(0, "write_exec"), Some("function"));
        assert_eq!(kind2(0, "path"), Some("variable"));
        assert_eq!(kind2(0, "str"), Some("type"));
        assert_eq!(kind2(0, "None"), Some("constant"));
        assert_eq!(kind2(1, "real_bin"), Some("variable"));
        assert_eq!(kind2(1, "$raw"), Some("variable"));
        assert_eq!(kind2(1, "$src"), Some("variable"));
        assert_eq!(kind2(2, "os.path.exists"), Some("function"));
        assert_eq!(kind2(3, "$dst"), Some("variable"));
        assert_eq!(kind2(3, "exist_ok"), Some("property"));
        assert_eq!(kind2(3, "True"), Some("constant"));
        assert_eq!(kind2(4, "\\make"), Some("function"));
        assert_eq!(kind2(5, "= rec"), Some("operator"));
        let rec_b = src2.lines().nth(5).unwrap().rfind("rec").unwrap() as u32;
        assert_eq!(lines2[5].iter().rev().find(|(s, e, _)| *s <= rec_b && rec_b < *e).map(|x| super::KINDS[x.2 as usize]), Some("keyword"));
        assert_eq!(kind2(6, "inherit"), Some("keyword"));

        // ${var} and ${obj.attr} inside unquoted bareword URLs/paths.
        let src3 = "src = fetch https://example.org/$version/$name-${version}-${arch.musl}.tar.bz2\n";
        let (lines3, _) = super::analyze("bensh", src3, std::time::Duration::from_secs(2)).unwrap();
        let kind3 = |needle: &str| {
            let b = src3.find(needle).unwrap() as u32;
            lines3[0].iter().rev().find(|(s, e, _)| *s <= b && b < *e).map(|x| super::KINDS[x.2 as usize])
        };
        assert_eq!(kind3("$version"), Some("variable"));
        assert_eq!(kind3("$name"), Some("variable"));
        assert_eq!(kind3("version}"), Some("variable"));
        assert_eq!(kind3("arch.musl"), Some("variable"));
    }

    #[test]
    fn structure_folds_nodes_defs() {
        let src = "fn main() {\n    let x = 1;\n    if x > 0 {\n        go();\n    }\n}\n\nfn go() {}\n";
        let (_, st) = super::analyze("rust", src, std::time::Duration::from_secs(2)).unwrap();
        // `fn main() {` folds to before its `}`; the if too.
        assert!(st.folds.contains(&(0, 4)), "{:?}", st.folds);
        assert!(st.folds.contains(&(2, 3)), "{:?}", st.folds);
        assert_eq!(st.defs, vec![0, 7]);
        // `1` sits inside `let x = 1;` inside the block inside main.
        let one = src.find('1').unwrap() as u32;
        let around: Vec<_> = st.nodes.iter().filter(|(a, b)| *a <= one && *b > one).collect();
        assert!(around.len() >= 4, "{around:?}");
        let py = "def f(a):\n    if a:\n        return 1\n    return 2\n";
        let (_, st) = super::analyze("python", py, std::time::Duration::from_secs(2)).unwrap();
        assert!(st.folds.contains(&(0, 3)) && st.folds.contains(&(1, 2)), "{:?}", st.folds);
    }

    #[test]
    fn rust_symbols_nest() {
        let src = "mod m {\n    pub struct S;\n    impl S {\n        fn go(&self) {}\n    }\n}\nfn main() {}\nconst N: u8 = 1;\n";
        let syms = super::symbols("rust", src, std::time::Duration::from_secs(1)).unwrap();
        let got: Vec<(String, &str, usize, usize)> = syms.into_iter().map(|s| (s.name, s.kind, s.line, s.depth)).collect();
        assert_eq!(
            got,
            vec![
                ("m".into(), "module", 0, 0),
                ("S".into(), "struct", 1, 1),
                ("S".into(), "impl", 2, 1),
                ("go".into(), "function", 3, 2),
                ("main".into(), "function", 6, 0),
                ("N".into(), "constant", 7, 0),
            ]
        );
    }

    #[test]
    fn python_symbols() {
        let src = "class A:\n    def f(self):\n        pass\n\ndef g():\n    pass\n";
        let syms = super::symbols("python", src, std::time::Duration::from_secs(1)).unwrap();
        let got: Vec<(String, &str, usize)> = syms.into_iter().map(|s| (s.name, s.kind, s.depth)).collect();
        assert_eq!(got, vec![("A".into(), "class", 0), ("f".into(), "function", 1), ("g".into(), "function", 0)]);
    }

    use super::*;

    #[test]
    fn rust_keywords_strings_comments() {
        let text = "fn main() {\n    // hi\n    let s = \"x\";\n}\n";
        let lines = highlight("rust", text, Duration::from_secs(2)).unwrap();
        let kinds = |li: usize| -> Vec<&str> { lines[li].iter().map(|s| KINDS[s.2 as usize]).collect() };
        assert!(kinds(0).contains(&"keyword"), "{:?}", lines[0]);
        assert!(kinds(1).contains(&"comment"));
        assert!(kinds(2).contains(&"string"));
    }

    #[test]
    fn detects_languages() {
        // (Untitled, no #!: left to guess(), which reads all of it.)
        assert_eq!(detect(None, "def f(x):"), None);
        assert_eq!(guess("def f(x):\n    return x\nimport os\n"), Some("python"));
        assert_eq!(detect(Some(Path::new("a/b.rs")), "").as_deref(), Some("rust"));
        assert_eq!(detect(None, "#!/usr/bin/env python3").as_deref(), Some("python"));
        assert_eq!(detect(Some(Path::new("Makefile")), "").as_deref(), Some("make"));
        assert_eq!(detect(Some(Path::new("Makefile.nes")), "").as_deref(), Some("make"));
        assert_eq!(detect(Some(Path::new("GNUmakefile.linux")), "").as_deref(), Some("make"));
        assert_eq!(detect(Some(Path::new("rules.mak")), "").as_deref(), Some("make"));
        assert_eq!(detect(None, "hello"), None);
    }

    #[test]
    fn magika_detects_makefile_content() {
        let mk = "\
# Separate NES build
CL65 = cl65
CA65 = ca65
LD65 = ld65

.PHONY: all clean run
all: dragonfall.nes

dmain_nes.o: dmain_nes.c
\t$(CL65) -t nes -Oirs -g -c $< -o $@

clean:
\trm -f dmain_nes.o dragonfall.nes
";
        assert_eq!(detect_content(Some(Path::new("build.nes")), mk).as_deref(), Some("make"));
        // Explicit plain-text extensions are left alone.
        assert_eq!(detect_content(Some(Path::new("notes.txt")), mk), None);
    }

    #[test]
    fn worker_answers() {
        let h = Highlighter::new();
        h.request(7, 1, "json", "{\"a\": 1}".into());
        let start = Instant::now();
        loop {
            let r = h.results();
            if let Some(r) = r.into_iter().next() {
                assert_eq!((r.id, r.version), (7, 1));
                assert!(r.lines.is_some());
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(test)]
mod reindent_tests {
    use super::*;

    fn re(lang: &str, text: &str) -> String {
        let n = text.split('\n').count();
        let lv = reindent_levels(lang, text, 0, n - 1, Duration::from_secs(5));
        text.split('\n').zip(lv).map(|(l, v)| match v { Some(v) if !l.trim().is_empty() => format!("{}{}", "    ".repeat(v), l.trim_start()), Some(_) => String::new(), None => l.to_string() }).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn c_reindents_by_its_blocks() {
        let messy = "int main(void) {\nint x = 1;\n        if (x) {\nx++;\n  }\nreturn 0;\n}\n";
        assert_eq!(re("c", messy), "int main(void) {\n    int x = 1;\n    if (x) {\n        x++;\n    }\n    return 0;\n}\n");
    }

    #[test]
    fn bodies_without_braces_step_in() {
        let flat = "void f(void) {\nfor (int r = 0; r < 8; ++r)\nfor (int c = 0; c < 8; ++c)\nif (g[r] & c)\nput(r, c);\nif (x) return;\nwhile (y)\ny--;\n}\n";
        assert_eq!(re("c", flat), "void f(void) {\n    for (int r = 0; r < 8; ++r)\n        for (int c = 0; c < 8; ++c)\n            if (g[r] & c)\n                put(r, c);\n    if (x) return;\n    while (y)\n        y--;\n}\n");
        // (C++'s range for too; a body in braces as before.)
        let cpp = "void f() {\nfor (char ch : s)\ndraw(ch);\nfor (auto& p : ps) {\np.go();\n}\n}\n";
        assert_eq!(re("cpp", cpp), "void f() {\n    for (char ch : s)\n        draw(ch);\n    for (auto& p : ps) {\n        p.go();\n    }\n}\n");
    }

    #[test]
    fn rust_python_and_brackets() {
        assert_eq!(re("rust", "fn f() {\nlet v = vec![\n1,\n];\n}"), "fn f() {\n    let v = vec![\n        1,\n    ];\n}");
        assert_eq!(re("python", "def f():\n  if x:\n        y()\n  return 1"), "def f():\n    if x:\n        y()\n    return 1");
        // (No indent rules: brackets.)
        assert_eq!(bracket_levels("a {\nb(\nc)\n}"), vec![Some(0), Some(1), Some(2), Some(0)]);
    }
}
