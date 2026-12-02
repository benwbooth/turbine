//! Debuggers Turbine installs itself, the same on any Linux: no package
//! manager, no root. Each comes from somewhere that works everywhere — a
//! release's own archive (Microsoft's JavaScript debugger, netcoredbg,
//! PowerShell), a VS Code extension from Open VSX (a zip with the adapter
//! in it: CodeLLDB brings a whole LLDB), or the language's own installer
//! (pip into a venv, go install, gem) — into
//! ~/.local/share/turbine/debuggers/<name>. Node.js, which several
//! adapters run on, comes as nodejs.org's standalone build when it isn't
//! installed. With Nix there, nixpkgs is used instead (see dap.rs).
//!
//! What can't be installed this way (Java's needs its language server,
//! Julia's and R's are their packages) has a setup guide instead.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

/// Where Turbine's debuggers live.
pub fn root() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir)
        .join("turbine/debuggers")
}

/// A step of an installation.
#[derive(Clone, Debug)]
enum Step {
    /// A VS Code extension from Open VSX (namespace, name; for this
    /// machine's platform or universal), unpacked into the folder.
    OpenVsx(&'static str, &'static str, bool),
    /// A GitHub release's asset (repository; the asset's name has all of
    /// these, `{arch}` this machine's as the project names it), unpacked.
    Github(&'static str, &'static [&'static str]),
    /// A shell command (`{dir}`: the debugger's folder).
    Shell(&'static str),
}

/// How a debugger is had and run.
pub struct Recipe {
    /// Its folder's name, and what it's called.
    pub key: &'static str,
    pub name: &'static str,
    /// Where it comes from (said before anything is downloaded), and
    /// about how much.
    pub source: &'static str,
    pub size: &'static str,
    /// Programs it needs that it doesn't bring (node is fetched if missing;
    /// the rest are named in the question).
    pub needs: &'static [&'static str],
    steps: &'static [Step],
    /// Its command, relative to its folder (`{dir}`, `{node}`, `{port}`).
    argv: &'static [&'static str],
    pub tcp: bool,
    pub request: &'static str,
}

const NATIVE: &[&str] = &["rust", "c", "cpp", "zig", "swift", "objc", "d", "odin", "nim", "crystal", "v", "hare", "fortran", "pascal", "ada", "cobol", "vala", "nasm", "gas", "basic", "freebasic"];

const RECIPES: &[(&[&str], Recipe)] = &[
    (NATIVE, Recipe {
        key: "codelldb",
        name: "CodeLLDB (LLDB)",
        source: "github.com/vadimcn/codelldb's latest release (LLDB included)",
        size: "about 70 MB",
        needs: &[],
        steps: &[Step::Github("vadimcn/codelldb", &["codelldb-", "linux-{arch}", ".vsix"])],
        argv: &["{dir}/extension/adapter/codelldb", "--port", "{port}"],
        tcp: true,
        request: "launch",
    }),
    (&["javascript", "typescript", "tsx"], Recipe {
        key: "js-debug",
        name: "VS Code's JavaScript debugger",
        source: "github.com/microsoft/vscode-js-debug's latest release",
        size: "about 10 MB (and Node.js, if it isn't installed)",
        needs: &["node"],
        steps: &[Step::Github("microsoft/vscode-js-debug", &["js-debug-dap", ".tar.gz"])],
        argv: &["{node}", "{dir}/js-debug/src/dapDebugServer.js", "{port}", "127.0.0.1"],
        tcp: true,
        request: "launch",
    }),
    (&["c-sharp", "fsharp"], Recipe {
        key: "netcoredbg",
        name: "netcoredbg",
        source: "github.com/Samsung/netcoredbg's latest release",
        size: "about 25 MB",
        needs: &["dotnet"],
        steps: &[Step::Github("Samsung/netcoredbg", &["linux-{arch}", ".tar.gz"])],
        argv: &["{dir}/netcoredbg/netcoredbg", "--interpreter=vscode"],
        tcp: false,
        request: "launch",
    }),
    (&["python"], Recipe {
        key: "debugpy",
        name: "debugpy",
        source: "PyPI (pip, into a virtual environment of its own)",
        size: "about 20 MB",
        needs: &["python3"],
        steps: &[Step::Shell("python3 -m venv '{dir}/venv' && '{dir}/venv/bin/python' -m pip install --quiet --upgrade debugpy")],
        argv: &["{dir}/venv/bin/python", "-m", "debugpy.adapter"],
        tcp: false,
        request: "launch",
    }),
    (&["go"], Recipe {
        key: "delve",
        name: "Delve",
        source: "github.com/go-delve/delve, built with go install",
        size: "about 30 MB",
        needs: &["go"],
        steps: &[Step::Shell("GOBIN='{dir}/bin' go install github.com/go-delve/delve/cmd/dlv@latest")],
        argv: &["{dir}/bin/dlv", "dap", "--listen=127.0.0.1:{port}"],
        tcp: true,
        request: "launch",
    }),
    (&["ruby"], Recipe {
        key: "rdbg",
        name: "Ruby's debug gem (rdbg)",
        source: "rubygems.org (gem install, into a folder of its own)",
        size: "about 2 MB",
        needs: &["ruby", "gem"],
        steps: &[Step::Shell("gem install --no-document --install-dir '{dir}/gems' debug && printf '#!/bin/sh\\nGEM_PATH=\"{dir}/gems:$GEM_PATH\" exec \"{dir}/gems/bin/rdbg\" \"$@\"\\n' > '{dir}/rdbg' && chmod +x '{dir}/rdbg'")],
        argv: &["{dir}/rdbg", "--open", "--host=127.0.0.1", "--port={port}", "{program}"],
        tcp: true,
        request: "attach",
    }),
    (&["lua"], Recipe {
        key: "local-lua-debugger",
        name: "Local Lua Debugger",
        source: "the tomblind.local-lua-debugger-vscode extension on open-vsx.org",
        size: "about 1 MB (and Node.js, if it isn't installed)",
        needs: &["node", "lua"],
        steps: &[Step::OpenVsx("tomblind", "local-lua-debugger-vscode", false)],
        argv: &["{node}", "{dir}/extension/extension/debugAdapter.js"],
        tcp: false,
        request: "launch",
    }),
    (&["bash"], Recipe {
        key: "bash-debug",
        name: "Bash Debug (bashdb)",
        source: "the rogalmic.bash-debug extension on open-vsx.org",
        size: "about 2 MB (and Node.js, if it isn't installed)",
        needs: &["node", "bash"],
        steps: &[Step::OpenVsx("rogalmic", "bash-debug", false)],
        argv: &["{node}", "{dir}/extension/out/bashDebug.js"],
        tcp: false,
        request: "launch",
    }),
    (&["php"], Recipe {
        key: "php-debug",
        name: "PHP Debug (Xdebug)",
        source: "the xdebug.php-debug extension on open-vsx.org",
        size: "about 3 MB (and Node.js, if it isn't installed)",
        needs: &["node", "php"],
        steps: &[Step::OpenVsx("xdebug", "php-debug", false)],
        argv: &["{node}", "{dir}/extension/out/phpDebug.js"],
        tcp: false,
        request: "launch",
    }),
    (&["powershell"], Recipe {
        key: "powershell",
        name: "PowerShell and its Editor Services",
        source: "github.com/PowerShell's latest releases (pwsh and PowerShellEditorServices)",
        size: "about 80 MB",
        needs: &[],
        steps: &[
            Step::Github("PowerShell/PowerShell", &["linux-{arch}.tar.gz"]),
            Step::Github("PowerShell/PowerShellEditorServices", &["PowerShellEditorServices.zip"]),
            Step::Shell("chmod +x '{dir}/pwsh'"),
        ],
        argv: &[
            "{dir}/pwsh",
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Import-Module '{dir}/PowerShellEditorServices/PowerShellEditorServices.psd1'; Start-EditorServices -BundledModulesPath '{dir}' -LogPath '{dir}/pses.log' -SessionDetailsPath '{dir}/session.json' -FeatureFlags @() -AdditionalModules @() -HostName Turbine -HostProfileId Turbine -HostVersion 1.0.0 -Stdio -DebugServiceOnly",
        ],
        tcp: false,
        request: "launch",
    }),
    (&["kotlin"], Recipe {
        key: "kotlin-debug-adapter",
        name: "Kotlin Debug Adapter",
        source: "github.com/fwcd/kotlin-debug-adapter's latest release",
        size: "about 50 MB",
        needs: &["java"],
        steps: &[Step::Github("fwcd/kotlin-debug-adapter", &["adapter.zip"])],
        argv: &["{dir}/adapter/bin/kotlin-debug-adapter"],
        tcp: false,
        request: "launch",
    }),
    (&["elixir"], Recipe {
        key: "elixir-ls",
        name: "ElixirLS's debug adapter",
        source: "the JakeBecker.elixir-ls extension on open-vsx.org",
        size: "about 15 MB",
        needs: &["elixir"],
        steps: &[Step::OpenVsx("JakeBecker", "elixir-ls", false)],
        argv: &["{dir}/extension/elixir-ls-release/debug_adapter.sh"],
        tcp: false,
        request: "launch",
    }),
];

/// A language's recipe, when Turbine can install its debugger.
pub fn recipe(lang: &str) -> Option<&'static Recipe> {
    RECIPES.iter().find(|(langs, _)| langs.contains(&lang)).map(|(_, r)| r)
}

/// The debugger installed for a language, when it is: its command (with
/// `{port}`, `{program}` left for the caller), TCP, request.
pub fn installed(lang: &str) -> Option<(Vec<String>, bool, &'static str)> {
    // (Turbine's own copies are on this machine: not for another host.)
    if !turbine_host::current().is_local() {
        return None;
    }
    let r = recipe(lang)?;
    let dir = root().join(r.key);
    if !dir.join(".installed").exists() {
        return None;
    }
    let node = node_path().unwrap_or_else(|| "node".into());
    let argv = r.argv.iter().map(|a| a.replace("{dir}", &dir.display().to_string()).replace("{node}", &node)).collect();
    Some((argv, r.tcp, r.request))
}

/// Node.js: installed, else Turbine's own copy.
fn node_path() -> Option<String> {
    if crate::rpc::on_path("node") {
        return Some("node".into());
    }
    let own = root().join("node/bin/node");
    own.exists().then(|| own.display().to_string())
}

/// The programs a recipe needs that aren't here (node isn't listed: it's
/// fetched).
pub fn missing_needs(r: &Recipe) -> Vec<&'static str> {
    r.needs.iter().copied().filter(|n| *n != "node" && !crate::rpc::on_path(n)).collect()
}

fn arch(style: &str) -> &'static str {
    let arm = cfg!(target_arch = "aarch64");
    match (style, arm) {
        ("vsx", false) => "linux-x64",
        ("vsx", true) => "linux-arm64",
        (_, false) => "x64",
        (_, true) => "arm64",
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(900))).build().into()
}

fn get_json(url: &str) -> Result<serde_json::Value, String> {
    agent().get(url).header("User-Agent", "turbine").call().map_err(|e| format!("{url}: {e}"))?.body_mut().read_json().map_err(|e| e.to_string())
}

fn download(url: &str, say: &Sender<String>) -> Result<Vec<u8>, String> {
    let _ = say.send(format!("Downloading {url}"));
    let mut bytes = Vec::new();
    agent()
        .get(url)
        .header("User-Agent", "turbine")
        .call()
        .map_err(|e| format!("{url}: {e}"))?
        .body_mut()
        .with_config()
        .limit(1 << 30)
        .reader()
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let _ = say.send(format!("  {} MB", bytes.len() / (1 << 20)));
    Ok(bytes)
}

/// Unpack a .zip (a .vsix too) or .tar.gz into a folder.
fn unpack(bytes: &[u8], name: &str, into: &Path) -> Result<(), String> {
    std::fs::create_dir_all(into).map_err(|e| e.to_string())?;
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        let gz = flate2::read::GzDecoder::new(bytes);
        let mut t = tar::Archive::new(gz);
        t.set_preserve_permissions(true);
        t.unpack(into).map_err(|e| format!("{name}: {e}"))
    } else {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("{name}: {e}"))?;
        z.extract(into).map_err(|e| format!("{name}: {e}"))?;
        // (Zips keep Unix permissions only sometimes: programs runnable.)
        mark_runnable(into);
        Ok(())
    }
}

fn mark_runnable(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let runnable = p.extension().is_none_or(|x| x == "sh") && std::fs::read(&p).ok().is_some_and(|b| b.starts_with(b"#!") || b.starts_with(b"\x7fELF"));
            if runnable {
                let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
            }
        }
    }
}

/// Node.js's standalone build (the newest LTS) into Turbine's folder.
fn install_node(say: &Sender<String>) -> Result<(), String> {
    if node_path().is_some() {
        return Ok(());
    }
    let index = get_json("https://nodejs.org/dist/index.json")?;
    let v = index.as_array().and_then(|a| a.iter().find(|r| !r["lts"].is_boolean()).and_then(|r| r["version"].as_str())).ok_or("no Node.js LTS release found")?;
    let name = format!("node-{v}-linux-{}.tar.gz", arch("node"));
    let bytes = download(&format!("https://nodejs.org/dist/{v}/{name}"), say)?;
    let tmp = root().join("node.tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    unpack(&bytes, &name, &tmp)?;
    let inner = tmp.join(name.trim_end_matches(".tar.gz"));
    let dest = root().join("node");
    let _ = std::fs::remove_dir_all(&dest);
    std::fs::rename(&inner, &dest).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(())
}

/// Install a language's debugger (blocking: run it on a thread of its
/// own), telling how it goes line by line.
pub fn install(lang: &str, say: &Sender<String>) -> Result<(), String> {
    let r = recipe(lang).ok_or_else(|| format!("Turbine can't install a debugger for {lang}"))?;
    let missing = missing_needs(r);
    if !missing.is_empty() {
        return Err(format!("{} needs {} first", r.name, missing.join(", ")));
    }
    if r.needs.contains(&"node") {
        install_node(say)?;
    }
    let dir = root().join(r.key);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for step in r.steps {
        match step {
            Step::OpenVsx(ns, name, platform) => {
                let url = if *platform { format!("https://open-vsx.org/api/{ns}/{name}/{}", arch("vsx")) } else { format!("https://open-vsx.org/api/{ns}/{name}") };
                let meta = get_json(&url)?;
                let dl = meta["files"]["download"].as_str().ok_or_else(|| format!("{ns}.{name}: no download on open-vsx.org"))?;
                let bytes = download(dl, say)?;
                unpack(&bytes, "x.vsix", &dir)?;
            }
            Step::Github(repo, parts) => {
                let rel = get_json(&format!("https://api.github.com/repos/{repo}/releases/latest"))?;
                let parts: Vec<String> = parts.iter().map(|p| p.replace("{arch}", if *repo == "Samsung/netcoredbg" { if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" } } else { arch("gh") })).collect();
                let asset = rel["assets"]
                    .as_array()
                    .and_then(|a| a.iter().find(|x| x["name"].as_str().is_some_and(|n| parts.iter().all(|p| n.contains(p.as_str())))))
                    .ok_or_else(|| format!("{repo}: no release asset with {}", parts.join(" and ")))?;
                let (name, url) = (asset["name"].as_str().unwrap_or("x.zip"), asset["browser_download_url"].as_str().unwrap_or(""));
                let bytes = download(url, say)?;
                unpack(&bytes, name, &dir)?;
            }
            Step::Shell(cmd) => {
                let cmd = cmd.replace("{dir}", &dir.display().to_string());
                let _ = say.send(format!("$ {cmd}"));
                let out = std::process::Command::new("sh").arg("-c").arg(&cmd).stdin(std::process::Stdio::null()).output().map_err(|e| e.to_string())?;
                for l in String::from_utf8_lossy(&out.stdout).lines().chain(String::from_utf8_lossy(&out.stderr).lines()) {
                    let _ = say.send(format!("  {l}"));
                }
                if !out.status.success() {
                    return Err(format!("{} failed", cmd.split_whitespace().next().unwrap_or("it")));
                }
            }
        }
    }
    let _ = std::fs::write(dir.join(".installed"), r.name);
    let _ = say.send(format!("{} installed in {}", r.name, dir.display()));
    Ok(())
}

/// How to set a language's debugger up by hand, when Turbine can't (or
/// as well as it can): Markdown.
pub fn guide(lang: &str) -> String {
    let label = turbine_syntax::label(lang);
    let body = match lang {
        "java" => "Java is debugged through its language server, Eclipse JDT LS, with Microsoft's java-debug plugin loaded into it.\n\n1. Have a JDK (17 or newer): your distribution's `openjdk` package, or Adoptium's from https://adoptium.net.\n2. Turbine starts JDT LS by itself (from nixpkgs, or install `jdtls`). The java-debug plugin's jar comes in the `vscjava.vscode-java-debug` extension on https://open-vsx.org — unzip it and put `extension/server/com.microsoft.java.debug.plugin-*.jar` in `~/.local/share/turbine/debuggers/java-debug/`.\n3. Open the project's folder (with its `pom.xml` or `build.gradle`) and press F5 on a class with `main`.",
        "scala" => "Scala is debugged through Metals, its language server, which starts the debugger itself.\n\n1. Install Coursier (https://get-coursier.io: one static binary), then `cs install metals`.\n2. Open the project's folder (with its `build.sbt`); Metals imports the build the first time (it takes a while).\n3. Press F5 on an object with `main`.",
        "julia" => "Julia's debugger is a Julia package.\n\n1. Install Julia from https://julialang.org/downloads (juliaup: `curl -fsSL https://install.julialang.org | sh`).\n2. In Julia: `using Pkg; Pkg.add([\"DebugAdapter\", \"JSONRPC\"])`.\n3. Press F5 in a `.jl` file.",
        "r" => "R's debugger is an R package.\n\n1. Install R (your distribution's `r-base` or `R` package, or https://cran.r-project.org).\n2. In R: `install.packages(\"remotes\"); remotes::install_github(\"ManuelHentschel/vscDebugger\")`.\n3. Press F5 in a `.R` file.",
        "haskell" => "Haskell's debugger runs GHCi underneath.\n\n1. Install GHC and Cabal with GHCup (https://www.haskell.org/ghcup: `curl --proto '=https' --tlsv1.2 -sSf https://get-ghcup.haskell.org | sh`).\n2. `cabal install haskell-debug-adapter ghci-dap`.\n3. Press F5 in the file with `main`.",
        "ocaml" => "OCaml's debugger is earlybird.\n\n1. Install opam (https://opam.ocaml.org/doc/Install.html), then `opam install earlybird`.\n2. Press F5 in the file to debug (Turbine builds its bytecode).",
        "dart" => "Dart's debugger comes with the Dart SDK (`dart debug_adapter`).\n\n1. Install the SDK from https://dart.dev/get-dart (or Flutter's, which includes it).\n2. Press F5 in a file with `main`.",
        "perl" => "Perl is debugged by Perl::LanguageServer.\n\n1. `cpanm Perl::LanguageServer` (cpanminus: your distribution's `cpanminus` package, or `curl -L https://cpanmin.us | perl - App::cpanminus`).\n2. Press F5 in a `.pl` file.",
        "php" => "PHP Debug talks to Xdebug, which has to be loaded into PHP.\n\n1. Install Xdebug (your distribution's `php-xdebug` package, or `pecl install xdebug`).\n2. Turn on step debugging in php.ini: `zend_extension=xdebug` and `xdebug.mode=debug`, `xdebug.start_with_request=yes`.\n3. Press F5: Turbine listens for Xdebug (port 9003) and runs the script.",
        "lua" => "The Local Lua Debugger runs your script with `lua` (5.1 to 5.4, or LuaJIT): install it from your distribution (`lua5.4`, `lua`, `luajit`).",
        "c-sharp" | "fsharp" => "netcoredbg debugs .NET programs: the .NET SDK has to be installed (https://dot.net, or `dotnet-sdk` from your distribution).",
        "elixir" => "ElixirLS's debugger needs Elixir and Erlang/OTP installed (https://elixir-lang.org/install.html).",
        "kotlin" => "The Kotlin debug adapter needs a Java runtime (17 or newer) and a Gradle or Maven project.",
        _ => "",
    };
    let mut md = format!("# Debugging {label}\n\n");
    if let Some(r) = recipe(lang) {
        md.push_str(&format!("Turbine can install **{}** for you: it comes from {} ({}), into `{}`. Use **Run > Install Debugger**, or say yes when you start debugging.\n\n", r.name, r.source, r.size, root().join(r.key).display()));
        let missing = missing_needs(r);
        if !missing.is_empty() {
            md.push_str(&format!("It needs **{}**, which isn't installed yet.\n\n", missing.join(", ")));
        }
    }
    if !body.is_empty() {
        md.push_str(body);
        md.push('\n');
    } else if recipe(lang).is_none() {
        md.push_str(&format!("Turbine doesn't know a debugger for {label} yet. A debug adapter (VS Code's kind) named in `.vscode/launch.json` works: Run > Debug Configurations.\n"));
    }
    md
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_recipe_has_a_way_and_a_guide_reads() {
        for (langs, r) in super::RECIPES {
            assert!(!langs.is_empty() && !r.steps.is_empty() && !r.argv.is_empty(), "{}", r.key);
            assert!(super::guide(langs[0]).contains(r.name));
        }
        assert!(super::guide("java").contains("java-debug"));
        assert!(super::recipe("rust").is_some_and(|r| r.key == "codelldb"));
    }

    /// Installs a real debugger (network): cargo test -- --ignored
    /// install_debugpy --nocapture, in a scratch XDG_DATA_HOME.
    #[test]
    #[ignore]
    fn install_live() {
        let lang = std::env::var("TURBINE_INSTALL_LANG").unwrap_or_else(|_| "python".into());
        let (tx, rx) = std::sync::mpsc::channel();
        let r = super::install(&lang, &tx);
        drop(tx);
        for l in rx.iter() {
            eprintln!("{l}");
        }
        r.unwrap();
        let (argv, _, _) = super::installed(&lang).expect("installed");
        assert!(std::path::Path::new(&argv[0]).exists() || argv[0] == "node", "{argv:?}");
    }
}
