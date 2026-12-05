//! DOS programs in C and C++: DJGPP (32-bit, DPMI), Open Watcom (16-bit
//! real mode, or 32-bit with DOS/4GW) and Turbo C++ (16-bit), built with
//! debug information, checked by their own compilers, run in DOSBox-X, a
//! language server (clangd) that knows each one's headers and keywords, and
//! — DJGPP — a debugger: a GDB stub linked into the program talks GDB's
//! remote protocol over COM1, which DOSBox-X carries over TCP to GDB, which
//! Turbine drives through its DAP.
//!
//! The toolchains come from Nix when they aren't installed: DJGPP from
//! Turbine's own expression (nixpkgs' doesn't build), Open Watcom from
//! nixpkgs (unfree: allowed for it alone), DOSBox-X from nixpkgs. Turbo C++
//! isn't free: Turbine uses your copy (`turbo_dir` in `.turbine/dos.json`).
//!
//! A project is a DOS one by `.turbine/dos.json` (`{"toolchain": "djgpp" |
//! "watcom" | "watcom16" | "turbo", "turbo_dir": "…"}`), else by its sources:
//! DOS headers (<dos.h>, <conio.h>, <dpmi.h>, <i86.h>, <graphics.h>…).

use std::path::{Path, PathBuf};

use crate::build::sh_quote;

/// Which DOS compiler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toolchain {
    /// DJGPP: GCC, 32-bit protected mode (CWSDPMI).
    Djgpp,
    /// Open Watcom, 32-bit with DOS/4GW.
    Watcom32,
    /// Open Watcom, 16-bit real mode (large model).
    Watcom16,
    /// Borland Turbo C++ 3.0 (16-bit, your copy), compiled in DOSBox-X.
    Turbo,
}

impl Toolchain {
    pub fn name(self) -> &'static str {
        match self {
            Toolchain::Djgpp => "DJGPP",
            Toolchain::Watcom32 => "Open Watcom (DOS/4GW)",
            Toolchain::Watcom16 => "Open Watcom (16-bit)",
            Toolchain::Turbo => "Turbo C++",
        }
    }
}

const DJGPP_NIX: &str = include_str!("../nix/djgpp.nix");
const GDBSTUB_H: &str = include_str!("../nix/dos/gdbstub.h");
const GDBSTUB_LICENSE: &str = include_str!("../nix/dos/LICENSE.gdbstub");

/// The GDB stub's start, linked into a DJGPP debug build: before main, it
/// waits for GDB on COM1 (no change to the program's own source).
const TURBDBG_C: &str = r#"/* Turbine: the GDB stub (gdbstub.h, BSD-2-Clause, Mario Zechner), started
   before main so a debug build waits for GDB on COM1. */
#include <stdio.h>
#define GDB_IMPLEMENTATION
#include "gdbstub.h"
__attribute__((constructor)) static void turbine_debug_start(void) { gdb_start(); }
"#;

/// Turbine's DOS folder in the cache: the DJGPP expression, the stub.
pub fn cache() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache"));
    let d = base.join("turbine").join("dos");
    let _ = std::fs::create_dir_all(&d);
    for (name, text) in [("djgpp.nix", DJGPP_NIX), ("gdbstub.h", GDBSTUB_H), ("LICENSE.gdbstub", GDBSTUB_LICENSE), ("turbdbg.c", TURBDBG_C)] {
        let p = d.join(name);
        if std::fs::read_to_string(&p).ok().as_deref() != Some(text) {
            let _ = std::fs::write(&p, text);
        }
    }
    d
}

/// The project's settings (`.turbine/dos.json`).
fn settings(root: &Path) -> serde_json::Value {
    std::fs::read_to_string(root.join(".turbine/dos.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(serde_json::Value::Null)
}

/// Borland's command-line compiler in your copy: Turbo C++'s TCC.EXE, or
/// Borland C++'s BCC.EXE (3.1, 4.52, 5.02) - its file named in any case.
pub fn borland_compiler(tc_dir: &Path) -> &'static str {
    let bin = std::fs::read_dir(tc_dir.join("BIN")).or_else(|_| std::fs::read_dir(tc_dir.join("bin")));
    let names: Vec<String> = bin.map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().to_uppercase()).collect()).unwrap_or_default();
    if !names.iter().any(|n| n == "TCC.EXE") && names.iter().any(|n| n == "BCC.EXE") {
        "BCC.EXE"
    } else {
        "TCC.EXE"
    }
}

/// Your Turbo C++ or Borland C++ folder (the one with BIN\TCC.EXE or
/// BIN\BCC.EXE), from the settings.
pub fn turbo_dir(root: &Path) -> Option<PathBuf> {
    settings(root)["turbo_dir"].as_str().map(PathBuf::from).filter(|d| d.join("BIN").exists() || d.join("bin").exists())
}

/// Which toolchain a source's text points to, when it's a DOS program.
pub fn detect(text: &str) -> Option<Toolchain> {
    let has = |h: &str| text.contains(&format!("#include <{h}>")) || text.contains(&format!("#include<{h}>"));
    if ["dpmi.h", "go32.h", "pc.h", "sys/nearptr.h", "sys/farptr.h", "sys/movedata.h", "crt0.h"].iter().any(|h| has(h)) || text.contains("__DJGPP__") {
        return Some(Toolchain::Djgpp);
    }
    if ["i86.h", "graph.h"].iter().any(|h| has(h)) || text.contains("__WATCOMC__") || text.contains("_dos_setvect") {
        let real = text.contains(" far ") || text.contains("__far") || text.contains("MK_FP");
        return Some(if real { Toolchain::Watcom16 } else { Toolchain::Watcom32 });
    }
    if ["graphics.h", "alloc.h"].iter().any(|h| has(h)) || text.contains("__TURBOC__") {
        return Some(Toolchain::Turbo);
    }
    if ["dos.h", "conio.h", "bios.h", "mem.h"].iter().any(|h| has(h)) {
        return Some(Toolchain::Djgpp);
    }
    None
}

/// A file's DOS toolchain: the project's setting, else its own source's
/// (None: not a DOS program).
pub fn toolchain(file: &Path, root: &Path) -> Option<Toolchain> {
    match settings(root)["toolchain"].as_str() {
        Some("djgpp") => return Some(Toolchain::Djgpp),
        Some("watcom" | "watcom32") => return Some(Toolchain::Watcom32),
        Some("watcom16") => return Some(Toolchain::Watcom16),
        Some("turbo" | "turboc" | "tc") => return Some(Toolchain::Turbo),
        Some("none" | "") => return None,
        _ => {}
    }
    std::fs::read_to_string(file).ok().and_then(|t| detect(&t))
}

/// A project's toolchain (for its language server): the setting, else the
/// first of its C and C++ files that's a DOS program's.
pub fn project_toolchain(root: &Path) -> Option<Toolchain> {
    if settings(root)["toolchain"].is_string() {
        return toolchain(&root.join("."), root);
    }
    sources(root).iter().take(200).find_map(|f| std::fs::read_to_string(f).ok().and_then(|t| detect(&t)))
}

/// The project's program: the C or C++ file with `main` (a DOS one's).
pub fn main_source(root: &Path) -> Option<PathBuf> {
    let mut all = sources(root);
    all.sort();
    all.into_iter().take(200).find(|f| std::fs::read_to_string(f).is_ok_and(|t| t.contains("main(") || t.contains("main (")))
}

/// The project's C and C++ files (not too deep, not build output).
fn sources(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_lowercase();
            if p.is_dir() {
                if depth < 4 && !name.starts_with('.') && !matches!(name.as_str(), "target" | "build" | "node_modules") {
                    stack.push((p, depth + 1));
                }
            } else if [".c", ".cpp", ".cc", ".cxx", ".h", ".hpp"].iter().any(|x| name.ends_with(x)) {
                out.push(p);
            }
        }
    }
    out
}

const NIX: &str = "nix --extra-experimental-features 'nix-command flakes'";

/// Shell: `$D` set to DJGPP's folder (built from Turbine's expression once).
fn djgpp_root() -> String {
    format!("D=$({NIX} build --impure --no-link --print-out-paths --file {}) &&", sh_quote(&cache().join("djgpp.nix").display().to_string()))
}

/// Shell: Open Watcom's tools on the PATH and `WATCOM` set (nixpkgs', unfree
/// allowed for it alone, when it isn't installed).
fn watcom_env() -> String {
    if crate::rpc::on_path("wcl386") {
        return String::new();
    }
    let expr = "with import (builtins.getFlake \"nixpkgs\") { system = builtins.currentSystem; config.allowUnfree = true; }; open-watcom-v2";
    format!("W=$({NIX} build --impure --no-link --print-out-paths --expr {}) && export WATCOM=\"$W\" PATH=\"$W/binl64:$W/binl:$W/bin:$PATH\" INCLUDE=\"$W/h\" &&", sh_quote(expr))
}

/// The program a DOS build makes: the source's name, .EXE, beside it (or
/// .exe, as a Makefile may have made it).
pub fn exe(file: &Path) -> PathBuf {
    let upper = file.with_extension("EXE");
    let lower = file.with_extension("exe");
    if !upper.exists() && lower.exists() { lower } else { upper }
}

/// The project's Makefile for a DOS source: beside it, else at the root.
pub fn makefile_dir(file: &Path, root: &Path) -> Option<PathBuf> {
    let has = |d: &Path| ["Makefile", "makefile", "GNUmakefile", "MAKEFILE"].iter().any(|m| d.join(m).is_file());
    file.parent().filter(|d| has(d)).map(Path::to_path_buf).or_else(|| has(root).then(|| root.to_path_buf()))
}

/// Shell: build `file` with debug information (`stub`: DJGPP's GDB stub
/// linked in, for debugging), the program's runtime pieces beside it.
pub fn build_command(tc: Toolchain, file: &Path, root: &Path, stub: bool) -> String {
    let f = sh_quote(&file.display().to_string());
    let out = sh_quote(&exe(file).display().to_string());
    let dir = sh_quote(&file.parent().unwrap_or(root).display().to_string());
    let cpp = file.extension().is_some_and(|e| e != "c" && e != "C");
    // (A Makefile: make builds it - its own flags and files - with the
    // compiler on the PATH; not for the debugger's build, which links its stub.)
    if let (Some(mk), false) = (makefile_dir(file, root), stub) {
        let mk = sh_quote(&mk.display().to_string());
        match tc {
            Toolchain::Djgpp => return format!("{} cd {mk} && PATH=\"$D/bin:$PATH\" make && cp -f \"$D/cwsdpmi/CWSDPMI.EXE\" {dir}/", djgpp_root()),
            Toolchain::Watcom32 => return format!("{} cd {mk} && make && cp -f \"$WATCOM/binw/dos4gw.exe\" {dir}/DOS4GW.EXE", watcom_env()),
            Toolchain::Watcom16 => return format!("{} cd {mk} && make", watcom_env()),
            Toolchain::Turbo => {}
        }
    }
    // (Turbo C++ with a makefile: Borland's MAKE, in DOSBox-X, as TCC is.)
    if let (Toolchain::Turbo, Some(mk), false) = (tc, makefile_dir(file, root), stub) {
        let Some(tc_dir) = turbo_dir(root) else {
            return "echo 'Turbo C++ needs your copy: set \"turbo_dir\" (the folder with BIN\\TCC.EXE, or Borland C++'s BIN\\BCC.EXE) in .turbine/dos.json' >&2; false".into();
        };
        let mkfile = ["MAKEFILE", "Makefile", "makefile"].iter().find(|m| mk.join(m).is_file()).copied().unwrap_or("MAKEFILE");
        let conf = dosbox_conf(
            &mk,
            &[format!("mount t \"{}\"", tc_dir.display()), "set PATH=T:\\BIN;%PATH%".into(), format!("T:\\BIN\\MAKE.EXE -f{mkfile} > BUILD.LOG"), "exit".into()],
            None,
            true,
        );
        let mkq = sh_quote(&mk.display().to_string());
        let upper = sh_quote(&file.with_file_name(exe(file).file_name().unwrap_or_default().to_string_lossy().to_uppercase()).display().to_string());
        return format!(
            "{} -silent -exit -conf {} >/dev/null 2>&1; cat {mkq}/BUILD.LOG; grep -qiE '^(Error|Fatal)|\\*\\* error' {mkq}/BUILD.LOG && exit 1; {{ [ -f {out} ] || [ -f {upper} ]; }}",
            dosbox(),
            sh_quote(&conf.display().to_string())
        );
    }
    match tc {
        Toolchain::Djgpp => {
            // (C++ as the compiler's newest, with DJGPP's DOS functions: gnu++23.)
            let (cc, std) = if cpp { ("i586-pc-msdosdjgpp-g++", " -std=gnu++23") } else { ("i586-pc-msdosdjgpp-gcc", "") };
            // (The debugger's stub is C: compiled by the C compiler on its
            // own, then linked in - a C++ build would reject what C allows.)
            let (pre, extra, inc) = if stub {
                let c = cache();
                let src = sh_quote(&c.join("turbdbg.c").display().to_string());
                let obj = sh_quote(&c.join("turbdbg.o").display().to_string());
                let i = sh_quote(&c.display().to_string());
                (format!(" \"$D/bin/i586-pc-msdosdjgpp-gcc\" -g -O0 -I{i} -c {src} -o {obj} &&"), format!(" {obj}"), format!(" -I{i}"))
            } else {
                (String::new(), String::new(), String::new())
            };
            format!("{}{pre} \"$D/bin/{cc}\"{std} -g -O0 -Wall{inc} -o {out} {f}{extra} && cp -f \"$D/cwsdpmi/CWSDPMI.EXE\" {dir}/", djgpp_root())
        }
        Toolchain::Watcom32 => {
            let cc = if cpp { "wcl386 -xs" } else { "wcl386" };
            format!("{} cd {dir} && {cc} -q -bt=dos -l=dos4g -d2 -fe={out} {f} && cp -f \"$WATCOM/binw/dos4gw.exe\" {dir}/DOS4GW.EXE", watcom_env())
        }
        Toolchain::Watcom16 => {
            let cc = if cpp { "wcl -xs" } else { "wcl" };
            format!("{} cd {dir} && {cc} -q -bt=dos -ml -d2 -fe={out} {f}", watcom_env())
        }
        Toolchain::Turbo => {
            // (Inside DOSBox-X, the compiler's messages to a file, shown after.)
            let Some(tc_dir) = turbo_dir(root) else {
                return "echo 'Turbo C++ needs your copy: set \"turbo_dir\" (the folder with BIN\\TCC.EXE, or Borland C++'s BIN\\BCC.EXE) in .turbine/dos.json' >&2; false".into();
            };
            let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let conf = dosbox_conf(
                file.parent().unwrap_or(root),
                &[
                    format!("mount t \"{}\"", tc_dir.display()),
                    // (TCC runs TLINK from the PATH.)
                    "set PATH=T:\\BIN;%PATH%".into(),
                    format!("T:\\BIN\\{} -v -IT:\\INCLUDE -LT:\\LIB {name} > BUILD.LOG", borland_compiler(&tc_dir)),
                    "exit".into(),
                ],
                None,
                true,
            );
            // (DOS names it in capitals: HELLO.EXE for hello.c.)
            let upper = sh_quote(&file.with_file_name(exe(file).file_name().unwrap_or_default().to_string_lossy().to_uppercase()).display().to_string());
            format!(
                "rm -f {out} {upper}; {} -silent -exit -conf {} >/dev/null 2>&1; cat {dir}/BUILD.LOG; grep -qiE '^(Error|Fatal)' {dir}/BUILD.LOG && exit 1; {{ [ -f {out} ] || mv -f {upper} {out}; }} && test -f {out}",
                dosbox(),
                sh_quote(&conf.display().to_string())
            )
        }
    }
}

/// Shell: check a file for errors with its own compiler, nothing written.
pub fn check_command(tc: Toolchain, file: &Path) -> Option<String> {
    let f = sh_quote(&file.display().to_string());
    match tc {
        Toolchain::Djgpp => Some(format!("{} \"$D/bin/i586-pc-msdosdjgpp-gcc\" -fsyntax-only -Wall {f}", djgpp_root())),
        Toolchain::Watcom32 => Some(format!("{} wcc386 -q -bt=dos -zs {f}", watcom_env())),
        Toolchain::Watcom16 => Some(format!("{} wcc -q -bt=dos -ml -zs {f}", watcom_env())),
        Toolchain::Turbo => None,
    }
}

/// Shell: DOSBox-X (installed, else nixpkgs').
pub fn dosbox() -> String {
    if crate::rpc::on_path("dosbox-x") { "dosbox-x".into() } else { format!("{NIX} shell nixpkgs#dosbox-x -c dosbox-x") }
}

/// A DOSBox-X configuration in the cache: C: the program's folder, the
/// commands, COM1 on a TCP port (debugging), and whether to exit at the end.
pub fn dosbox_conf(dir: &Path, commands: &[String], com1_port: Option<u16>, exit: bool) -> PathBuf {
    let mut c = String::from("[sdl]\nautolock = false\n[dosbox]\nquit warning = false\n[cpu]\ncycles = auto\n");
    if let Some(p) = com1_port {
        // (Debugging: the CPU core that checks segment limits - the debugger
        // stub's Pause and watchpoints stop the program by making its data
        // segment too short, as DJGPP's Ctrl-C does, which the faster
        // dynamic core never notices.)
        c.push_str("core = normal\n");
        c.push_str(&format!("[serial]\nserial1 = nullmodem port:{p} transparent:1\n"));
    }
    c.push_str(&format!("[autoexec]\nmount c \"{}\"\nc:\n", dir.display()));
    for cmd in commands {
        c.push_str(cmd);
        c.push('\n');
    }
    if exit {
        c.push_str("exit\n");
    }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (dir, commands, com1_port).hash(&mut h);
    let p = cache().join(format!("dosbox-{:016x}.conf", h.finish()));
    let _ = std::fs::write(&p, c);
    p
}

/// A DOSBox-X configuration for Turbo C++'s own tools (its IDE, Turbo
/// Debugger): your copy at C:\TC — where they look for INCLUDE and LIB
/// without an installer's TCCONFIG.TC — through a link in the cache; the
/// program's folder as D:, current; then `command`.
pub fn turbo_conf(dir: &Path, root: &Path, command: &str) -> Option<PathBuf> {
    let tc = turbo_dir(root)?;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    tc.hash(&mut h);
    let c = cache().join(format!("tcroot-{:016x}", h.finish()));
    let _ = std::fs::create_dir_all(&c);
    let link = c.join("TC");
    if std::fs::read_link(&link).ok().as_deref() != Some(tc.as_path()) {
        let _ = std::fs::remove_file(&link);
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(&tc, &link);
    }
    let mut t = String::from("[sdl]\nautolock = false\n[dosbox]\nquit warning = false\n[cpu]\ncycles = auto\n");
    t.push_str(&format!("[autoexec]\nmount c \"{}\"\nmount d \"{}\"\nd:\nset PATH=C:\\TC\\BIN;%PATH%\n{command}\nexit\n", c.display(), dir.display()));
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (dir, command).hash(&mut h);
    let p = cache().join(format!("dosbox-tc-{:016x}.conf", h.finish()));
    std::fs::write(&p, t).ok()?;
    Some(p)
}

/// Shell: build, then run the program in a DOSBox-X window (it closes when
/// the program ends).
pub fn run_command(tc: Toolchain, file: &Path, root: &Path) -> String {
    let dir = file.parent().unwrap_or(root);
    let name = exe(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let conf = dosbox_conf(dir, &[name], None, true);
    format!("{} && {} -fastlaunch -conf {}", build_command(tc, file, root, false), dosbox(), sh_quote(&conf.display().to_string()))
}

/// Debugging a DJGPP program: the build (the stub linked in) that also
/// starts DOSBox-X running it, COM1 on `port`, in the background; GDB then
/// attaches through `localhost:port`.
/// DOSBox-X windows left from debug sessions whose debugger is gone (a
/// Turbine that quit or restarted): their program sits in the stub waiting
/// for GDB, frozen (a note held, as the sound chip was). Those with a
/// Turbine debug configuration (COM1 on a TCP port) and nothing connected
/// to that port: their process ids, to close. (Linux: /proc.)
pub fn orphan_debuggers() -> Vec<i32> {
    let cache = cache();
    let connected = established_ports();
    let mut out = Vec::new();
    let Ok(procs) = std::fs::read_dir("/proc") else { return out };
    for e in procs.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue };
        let Ok(cmd) = std::fs::read(e.path().join("cmdline")) else { continue };
        let args: Vec<String> = cmd.split(|b| *b == 0).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
        if !args.first().is_some_and(|a| a.ends_with("dosbox-x")) {
            continue;
        }
        let Some(conf) = args.iter().skip_while(|a| *a != "-conf").nth(1).map(PathBuf::from) else { continue };
        if !conf.starts_with(&cache) {
            continue;
        }
        let Some(port) = std::fs::read_to_string(&conf).ok().and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("serial1 = nullmodem port:")?.split_whitespace().next()?.parse::<u16>().ok())) else { continue };
        if !connected.contains(&port) {
            out.push(pid);
        }
    }
    out
}

/// Local TCP ports with a connection up (from /proc/net/tcp and tcp6).
fn established_ports() -> std::collections::HashSet<u16> {
    let mut out = std::collections::HashSet::new();
    for f in ["/proc/net/tcp", "/proc/net/tcp6"] {
        for line in std::fs::read_to_string(f).unwrap_or_default().lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            // (local address "ADDR:PORT" in hex; state 01: established.)
            if let (Some(local), Some("01")) = (cols.get(1), cols.get(3).copied()) {
                if let Some(p) = local.rsplit(':').next().and_then(|p| u16::from_str_radix(p, 16).ok()) {
                    out.insert(p);
                }
            }
        }
    }
    out
}

pub fn debug_build(file: &Path, root: &Path, port: u16) -> String {
    let dir = file.parent().unwrap_or(root);
    let name = exe(file).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let conf = dosbox_conf(dir, &[name], Some(port), true);
    format!(
        "{} && (setsid {} -fastlaunch -conf {} >/dev/null 2>&1 &) && sleep 4",
        build_command(Toolchain::Djgpp, file, root, true),
        dosbox(),
        sh_quote(&conf.display().to_string())
    )
}

/// The C++ standard a Makefile asks for (its first -std=…), if any.
fn makefile_std(dir: &Path) -> Option<String> {
    let text = ["Makefile", "makefile", "GNUmakefile"].iter().find_map(|m| std::fs::read_to_string(dir.join(m)).ok())?;
    let at = text.find("-std=")? + 5;
    let std: String = text[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '+').collect();
    (!std.is_empty() && std.contains("++")).then_some(std)
}

/// clangd for a DOS project: a compile database in the cache with the
/// toolchain's headers and macros (its keywords defined away, so clangd's
/// parser takes them), filled in by a small script as clangd starts (the
/// toolchain's Nix path isn't known before). `base`: clangd's command.
pub fn clangd(root: &Path, base: &[String]) -> Option<Vec<String>> {
    let tc = project_toolchain(root)?;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    root.hash(&mut h);
    let db = cache().join(format!("clangd-{:016x}", h.finish()));
    let _ = std::fs::create_dir_all(&db);
    let keywords: &[&str] = &[
        "-Dfar=", "-Dnear=", "-Dhuge=", "-D_far=", "-D_near=", "-D_huge=", "-D__far=", "-D__near=", "-D__huge=", "-Dinterrupt=", "-D_interrupt=",
        "-D__interrupt=", "-Dcdecl=", "-D_cdecl=", "-D__cdecl=", "-D_Cdecl=", "-Dpascal=", "-D_pascal=", "-D__pascal=", "-D__watcall=", "-D__loadds=",
        "-D__saveregs=", "-D__export=", "-D_FAR=", "-D_NEAR=", "-D_FARFUNC=", "-D_CLASSTYPE=", "-D__based(x)=", "-D__segment=unsigned short",
    ];
    let (inc, defs, mode): (Vec<String>, Vec<&str>, &str) = match tc {
        Toolchain::Djgpp => (
            vec!["@DJGPP@/lib/gcc/i586-pc-msdosdjgpp/12.2.0/include".into(), "@DJGPP@/lib/gcc/i586-pc-msdosdjgpp/12.2.0/include-fixed".into(), "@DJGPP@/i586-pc-msdosdjgpp/sys-include".into()],
            vec!["-D__DJGPP__=2", "-D__DJGPP=2", "-D__MSDOS__", "-D__MSDOS", "-DMSDOS", "-D__GO32__", "-D__GO32", "-DGO32"],
            "-m32",
        ),
        Toolchain::Watcom32 => (vec!["@WATCOM@/h".into()], vec!["-D__WATCOMC__=1300", "-D__DOS__", "-D_DOS", "-D__386__", "-DM_I386", "-D_M_IX86=500"], "-m32"),
        Toolchain::Watcom16 => (vec!["@WATCOM@/h".into()], vec!["-D__WATCOMC__=1300", "-D__DOS__", "-D_DOS", "-D__I86__", "-DM_I86", "-D_M_I86", "-D__LARGE__", "-D_M_IX86=0"], "-m16"),
        Toolchain::Turbo => (
            turbo_dir(root).map(|d| vec![d.join("INCLUDE").display().to_string()]).unwrap_or_default(),
            vec!["-D__TURBOC__=0x0300", "-D__MSDOS__", "-D__SMALL__", "-D__CDECL__=1"],
            "-m16",
        ),
    };
    // (DJGPP's GCC headers use __float128, which clang allows only on a
    // Linux-like i386 target: that one, its Linux macros taken away.)
    let target = if tc == Toolchain::Djgpp { "--target=i386-pc-linux-gnu" } else { "--target=i386-unknown-unknown" };
    let mut flags: Vec<String> = vec!["clang".into(), target.into(), mode.into(), "-nostdinc".into(), "-fms-extensions".into(), "-Wno-everything".into(), "-Wall".into()];
    if tc == Toolchain::Djgpp {
        flags.extend(["-U__linux__", "-U__linux", "-Ulinux", "-U__gnu_linux__", "-U__unix__", "-U__unix", "-Uunix", "-U__ELF__"].iter().map(|d| d.to_string()));
    }
    for i in &inc {
        flags.push("-isystem".into());
        flags.push(i.clone());
    }
    flags.extend(defs.iter().map(|d| d.to_string()));
    if tc != Toolchain::Djgpp {
        flags.extend(keywords.iter().map(|d| d.to_string()));
    }
    // (C++: its library's headers first, and its standard - the Makefile's
    // -std, else the build's gnu++23 - so C++20/23 isn't marked wrong.)
    let cxx_inc: Vec<String> = match tc {
        Toolchain::Djgpp => ["", "/i586-pc-msdosdjgpp", "/backward"].iter().map(|s| format!("@DJGPP@/lib/gcc/i586-pc-msdosdjgpp/12.2.0/include/c++{s}")).collect(),
        _ => Vec::new(),
    };
    let entries: Vec<serde_json::Value> = sources(root)
        .iter()
        .take(2000)
        .map(|f| {
            let cpp = f.extension().is_some_and(|e| matches!(e.to_str(), Some("cpp" | "cc" | "cxx" | "c++" | "C" | "hpp" | "hh" | "hxx")));
            let mut a = flags.clone();
            if cpp {
                a[0] = "clang++".into();
                let std = makefile_dir(f, root).and_then(|d| makefile_std(&d)).unwrap_or_else(|| if tc == Toolchain::Djgpp { "gnu++23".into() } else { "c++98".into() });
                a.insert(1, format!("-std={std}"));
                let at = a.iter().position(|x| x == "-isystem").unwrap_or(a.len());
                for (k, i) in cxx_inc.iter().enumerate() {
                    a.insert(at + 2 * k, "-isystem".into());
                    a.insert(at + 2 * k + 1, i.clone());
                }
            }
            a.push("-c".into());
            a.push(f.display().to_string());
            serde_json::json!({"directory": root, "file": f, "arguments": a})
        })
        .collect();
    let _ = std::fs::write(db.join("compile_commands.in.json"), serde_json::to_string_pretty(&entries).unwrap_or_default());
    // (The toolchain's path filled in, then clangd on the database.)
    let fill = match tc {
        Toolchain::Djgpp => format!("{} sed \"s|@DJGPP@|$D|g\"", djgpp_root()),
        Toolchain::Watcom32 | Toolchain::Watcom16 => format!("{} sed \"s|@WATCOM@|$WATCOM|g\"", watcom_env()),
        Toolchain::Turbo => "cat".into(),
    };
    let dbq = sh_quote(&db.display().to_string());
    let clangd: Vec<String> = base.iter().map(|a| sh_quote(a)).collect();
    let script = format!("{fill} {dbq}/compile_commands.in.json > {dbq}/compile_commands.json && exec {} --compile-commands-dir={dbq}", clangd.join(" "));
    Some(vec!["sh".into(), "-c".into(), script])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clangd_reads_cpp_as_its_build_does() {
        let dir = std::env::temp_dir().join(format!("turbine-dosclangd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("dmain.cpp"), "#include <dpmi.h>\nint main(){}").unwrap();
        std::fs::write(dir.join("old.c"), "#include <dpmi.h>\nint main(){}").unwrap();
        std::fs::write(dir.join("Makefile"), "CXXFLAGS = -std=gnu++20 -Wall\nall:\n\tg++ $(CXXFLAGS)\n").unwrap();
        clangd(&dir, &["clangd".into()]).unwrap();
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        dir.hash(&mut h);
        let db: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(cache().join(format!("clangd-{:016x}", h.finish())).join("compile_commands.in.json")).unwrap()).unwrap();
        let args = |name: &str| db.as_array().unwrap().iter().find(|e| e["file"].as_str().unwrap().ends_with(name)).unwrap()["arguments"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect::<Vec<_>>();
        let cpp = args("dmain.cpp");
        assert!(cpp.contains(&"-std=gnu++20".to_string()) && cpp.iter().any(|a| a.ends_with("include/c++")), "{cpp:?}");
        assert!(!args("old.c").iter().any(|a| a.starts_with("-std=")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn turbo_cpp_makes_with_borlands_make() {
        let dir = std::env::temp_dir().join(format!("turbine-turbomake-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".turbine")).unwrap();
        std::fs::create_dir_all(dir.join("tc/BIN")).unwrap();
        std::fs::write(dir.join(".turbine/dos.json"), serde_json::json!({"toolchain": "turbo", "turbo_dir": dir.join("tc")}).to_string()).unwrap();
        let file = dir.join("game.cpp");
        std::fs::write(&file, "int main(){return 0;}").unwrap();
        let conf_of = |b: &str| std::fs::read_to_string(b.split("-conf ").nth(1).unwrap().split(' ').next().unwrap().trim_matches('\'')).unwrap();
        let b = build_command(Toolchain::Turbo, &file, &dir, false);
        assert!(conf_of(&b).contains("TCC.EXE") && !conf_of(&b).contains("MAKE.EXE"), "no makefile: TCC");
        std::fs::write(dir.join("MAKEFILE"), "game.exe: game.cpp\n  tcc game.cpp\n").unwrap();
        let b = build_command(Toolchain::Turbo, &file, &dir, false);
        assert!(conf_of(&b).contains("T:\\BIN\\MAKE.EXE -fMAKEFILE > BUILD.LOG"), "{}", conf_of(&b));
        // (Borland C++'s copy: BCC.EXE, its name in any case.)
        std::fs::remove_file(dir.join("MAKEFILE")).unwrap();
        std::fs::write(dir.join("tc/BIN/bcc.exe"), "MZ").unwrap();
        let b = build_command(Toolchain::Turbo, &file, &dir, false);
        assert!(conf_of(&b).contains("T:\\BIN\\BCC.EXE -v"), "{}", conf_of(&b));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_makefile_is_made_and_cpp_is_gnu23() {
        let dir = std::env::temp_dir().join(format!("turbine-dosmake-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let file = dir.join("src/game.cpp");
        std::fs::write(&file, "int main(){}").unwrap();
        let b = build_command(Toolchain::Djgpp, &file, &dir, false);
        assert!(b.contains("-std=gnu++23") && !b.contains(" make"), "no Makefile: compiled itself, as C++23: {b}");
        std::fs::write(dir.join("src/Makefile"), "all:\n\ttrue\n").unwrap();
        let b = build_command(Toolchain::Djgpp, &file, &dir, false);
        assert!(b.contains("&& PATH=\"$D/bin:$PATH\" make") && b.contains("src") && b.contains("CWSDPMI.EXE"), "its Makefile made: {b}");
        // (The debugger's build links its stub, compiled as C on its own.)
        let d = build_command(Toolchain::Djgpp, &file, &dir, true);
        assert!(d.contains("msdosdjgpp-gcc\" -g -O0") && d.contains("-c ") && d.contains("turbdbg.o") && d.contains("msdosdjgpp-g++\" -std=gnu++23"), "{d}");
        // A Makefile's lower-case .exe is found.
        std::fs::write(dir.join("src/game.exe"), "MZ").unwrap();
        assert_eq!(exe(&file), dir.join("src/game.exe"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_dos_programs_and_their_compilers() {
        assert_eq!(detect("#include <dpmi.h>\nint main(){}"), Some(Toolchain::Djgpp));
        assert_eq!(detect("#include <conio.h>\nint main(){}"), Some(Toolchain::Djgpp));
        assert_eq!(detect("#include <i86.h>\nint main(){}"), Some(Toolchain::Watcom32));
        assert_eq!(detect("#include <i86.h>\nchar far *v = MK_FP(0xa000, 0);"), Some(Toolchain::Watcom16));
        assert_eq!(detect("#include <graphics.h>\nint main(){}"), Some(Toolchain::Turbo));
        assert_eq!(detect("#include <stdio.h>\nint main(){}"), None);
        let b = build_command(Toolchain::Djgpp, Path::new("/p/game.c"), Path::new("/p"), true);
        assert!(b.contains("i586-pc-msdosdjgpp-gcc") && b.contains("-g -O0") && b.contains("turbdbg.c") && b.contains("turbdbg.o") && b.contains("CWSDPMI.EXE"), "{b}");
        let c = dosbox_conf(Path::new("/p"), &["GAME.EXE".into()], Some(5123), true);
        let t = std::fs::read_to_string(c).unwrap();
        assert!(t.contains("core = normal\n[serial]") && t.contains("serial1 = nullmodem port:5123") && t.contains("mount c \"/p\"") && t.contains("GAME.EXE\nexit"), "{t}");
    }

    /// A shell command run with DOSBox-X on a private X display (never the
    /// desktop's), killed hard after.
    #[cfg(test)]
    fn on_private_display(cmd: &str, dir: &Path) -> std::process::Output {
        let mut x = std::process::Command::new("nix")
            .args(["shell", "nixpkgs#xorg.xvfb", "-c", "Xvfb", ":78", "-screen", "0", "1024x768x24"])
            .env_remove("WAYLAND_DISPLAY")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_secs(2));
        let out = std::process::Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .current_dir(dir)
            .env_remove("WAYLAND_DISPLAY")
            .env("DISPLAY", ":78")
            .env("SDL_AUDIODRIVER", "dummy")
            .output()
            .unwrap();
        let _ = x.kill();
        let _ = std::process::Command::new("pkill").args(["-9", "-f", "Xvfb :78"]).status();
        out
    }

    /// Open Watcom builds 32-bit (DOS/4GW) and 16-bit programs that run
    /// in DOSBox-X; an error fails the build in its own format.
    #[test]
    #[ignore]
    fn live_watcom() {
        let dir = std::env::temp_dir().join(format!("turbine-watcom-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = "#include <stdio.h>\n#include <i86.h>\nint main(void) {\n    int total = 0, i;\n    for (i = 0; i < 3; i++) total += i;\n    printf(\"total %d\\n\", total);\n    return 0;\n}\n";
        for (tc, name) in [(Toolchain::Watcom32, "w32.c"), (Toolchain::Watcom16, "w16.c")] {
            let file = dir.join(name);
            std::fs::write(&file, src).unwrap();
            let b = build_command(tc, &file, &dir, false);
            let out = std::process::Command::new("sh").arg("-c").arg(&b).current_dir(&dir).output().unwrap();
            let log = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            assert!(out.status.success() && exe(&file).exists(), "{tc:?} `{b}`: {log}");
            if tc == Toolchain::Watcom32 {
                assert!(dir.join("DOS4GW.EXE").exists(), "no DOS4GW.EXE beside it");
            }
            let prog = exe(&file).file_name().unwrap().to_string_lossy().to_uppercase();
            let conf = dosbox_conf(&dir, &[format!("{prog} > OUT.TXT")], None, true);
            let _ = std::fs::remove_file(dir.join("OUT.TXT"));
            on_private_display(&format!("{} -silent -exit -conf {}", dosbox(), sh_quote(&conf.display().to_string())), &dir);
            let said = std::fs::read_to_string(dir.join("OUT.TXT")).unwrap_or_default();
            assert!(said.contains("total 3"), "{tc:?} ran: {said:?}");
            // (Checking: nothing written, an error found.)
            std::fs::write(&file, "int main(void) { return x; }\n").unwrap();
            let c = check_command(tc, &file).unwrap();
            let out = std::process::Command::new("sh").arg("-c").arg(&c).current_dir(&dir).output().unwrap();
            let log = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            let mut p = crate::build::ProblemParser::new(&dir);
            let found: Vec<_> = log.lines().filter_map(|l| p.line(l)).collect();
            assert!(!out.status.success() && found.iter().any(|f| f.line == 0 && f.severity == 1), "{tc:?} check `{c}`: {log}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Turbo C++ (your copy: TURBINE_TURBO_DIR) builds a program in
    /// DOSBox-X, reports a compile error, and the program runs.
    #[test]
    #[ignore]
    fn live_turbo() {
        let tc = std::env::var("TURBINE_TURBO_DIR").expect("TURBINE_TURBO_DIR: a Turbo C++ folder");
        let dir = std::env::temp_dir().join(format!("turbine-turbo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".turbine")).unwrap();
        std::fs::write(dir.join(".turbine/dos.json"), serde_json::json!({"toolchain": "turbo", "turbo_dir": tc}).to_string()).unwrap();
        std::fs::write(dir.join("hello.c"), "#include <stdio.h>\nint main(void) {\n    int total = 0, i;\n    for (i = 0; i < 3; i++) total += i;\n    printf(\"total %d\\n\", total);\n    return 0;\n}\n").unwrap();
        let file = dir.join("hello.c");
        assert_eq!(toolchain(&file, &dir), Some(Toolchain::Turbo));
        let b = build_command(Toolchain::Turbo, &file, &dir, false);
        let out = on_private_display(&b, &dir);
        let log = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "build `{b}`: {log}");
        assert!(exe(&file).exists(), "no {}: {log}", exe(&file).display());
        // (Run, its output to a file.)
        let conf = dosbox_conf(&dir, &["HELLO.EXE > OUT.TXT".into()], None, true);
        on_private_display(&format!("{} -silent -exit -conf {}", dosbox(), sh_quote(&conf.display().to_string())), &dir);
        let said = std::fs::read_to_string(dir.join("OUT.TXT")).unwrap_or_default();
        assert!(said.contains("total 3"), "ran: {said:?}");
        // (An error fails the build, its message shown.)
        std::fs::write(&file, "int main(void) { return x; }\n").unwrap();
        let out = on_private_display(&b, &dir);
        let log = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(!out.status.success() && log.contains("Undefined symbol 'x'"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod orphan_tests {
    /// (Reads /proc only: what it would close, printed.)
    #[test]
    fn the_orphan_scan_reads_proc() {
        let found = super::orphan_debuggers();
        eprintln!("orphan debug DOSBox-X windows: {found:?}");
        assert!(super::established_ports().len() < 65536);
    }
}
