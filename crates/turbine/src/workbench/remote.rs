//! A window on another machine, over SSH (VS Code's Remote - SSH): started
//! with `ssh://host/path` (or File > Connect to Host, which opens one). The
//! editor runs here; the project's files and programs are the host's (see
//! turbine_host). Connecting goes on in the background: until it's done the
//! Explorer waits, and the status bar says so.

use super::*;
use std::sync::mpsc::channel;

/// Programs looked for on a host as soon as it's connected (so asking
/// about them never waits): tools, and the common languages' servers.
const TOOLS: &[&str] = &["git", "direnv", "nix", "rg", "cargo", "rustc", "go", "dlv", "python3", "python", "node", "npx", "make", "cmake", "gcc", "clang", "lldb-dap", "gdb", "jq", "sh", "bash"];
const LANGS: &[&str] = &["rust", "python", "go", "javascript", "typescript", "c", "cpp", "bash", "nix", "json", "yaml", "toml", "markdown", "lua", "java", "ruby", "zig", "html", "css"];

#[derive(Default)]
pub(super) struct Remote {
    /// Connecting: to which host, the folder asked for (None: home), and
    /// the answer to come.
    pending: Option<(String, Option<PathBuf>, Receiver<std::io::Result<turbine_host::Host>>)>,
    /// Connected to (or tried to connect to, and failed: why).
    pub host: Option<String>,
    pub failed: Option<String>,
    /// Files asked for on the host, opened once it's connected.
    files: Vec<PathBuf>,
    /// A dev container's project (the window is in its container, not on
    /// an SSH host), and what docker says while it starts.
    container: Option<PathBuf>,
    progress: Option<Receiver<String>>,
}

impl Remote {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn connecting(&self) -> bool {
        self.pending.is_some()
    }
    /// A file to open once connected.
    pub fn queue(&mut self, p: &Path) {
        self.files.push(p.to_path_buf());
    }
    /// A dev container being started for the window.
    pub fn start_container(&mut self, label: String, root: PathBuf, files: Vec<PathBuf>, rx: Receiver<std::io::Result<turbine_host::Host>>, progress: Receiver<String>) {
        self.host = Some(label.clone());
        self.failed = None;
        self.container = Some(root.clone());
        self.files = files;
        self.pending = Some((label, Some(root), rx));
        self.progress = Some(progress);
    }
    /// The dev container's project, when the window is in one.
    pub fn container_root(&self) -> Option<PathBuf> {
        self.container.clone()
    }
    /// What the window is on, as its title and status bar say it.
    pub fn kind(&self) -> &'static str {
        if self.container.is_some() { "Dev Container" } else { "SSH" }
    }
}

/// `ssh://host/path` as its host and path ("ssh://host" alone: None, its home).
pub fn parse(arg: &Path) -> Option<(String, Option<PathBuf>)> {
    let s = arg.to_str()?;
    let rest = s.strip_prefix("ssh://")?;
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], Some(PathBuf::from(&rest[i..]))),
        None => (rest, None),
    };
    // ("~/x": from home.)
    let path = path.filter(|p| p != Path::new("/"));
    (!host.is_empty()).then(|| (host.to_string(), path))
}

/// `devcontainer:///path/to/project`: the project to open in its container.
pub fn parse_container(arg: &Path) -> Option<PathBuf> {
    let p = arg.to_str()?.strip_prefix("devcontainer://")?;
    p.starts_with('/').then(|| PathBuf::from(p))
}

/// The arguments with a remote one taken out: (host, path, the rest).
pub fn split_args(files: &[PathBuf]) -> (Option<(String, Option<PathBuf>)>, Vec<PathBuf>) {
    let mut remote = None;
    let mut rest = Vec::new();
    for f in files {
        match parse(f) {
            Some(r) if remote.is_none() => remote = Some(r),
            // (More on the same host: files to open there.)
            Some((h, Some(p))) if remote.as_ref().is_some_and(|r: &(String, Option<PathBuf>)| r.0 == h) => rest.push(p),
            _ => rest.push(f.clone()),
        }
    }
    (remote, rest)
}

impl Workbench {
    /// Start connecting to a host (from the window's arguments).
    pub(super) fn remote_connect(&mut self, host: String, path: Option<PathBuf>, files: Vec<PathBuf>) {
        // (Meanwhile, and if it fails: offline, never this machine's files.)
        turbine_host::set_current(turbine_host::Host::offline(&host));
        let (tx, rx) = channel();
        let h = host.clone();
        std::thread::spawn(move || {
            let _ = tx.send(turbine_host::Host::connect(&h));
        });
        self.remote.host = Some(host.clone());
        self.remote.files = files;
        self.remote.pending = Some((host.clone(), path, rx));
        self.say(format!("Connecting to {host}…"));
    }

    pub(super) fn remote_tick(&mut self) {
        let lines: Vec<String> = self.remote.progress.as_ref().map(|p| p.try_iter().collect()).unwrap_or_default();
        self.container_progress(lines);
        let Some((_, _, rx)) = &self.remote.pending else { return };
        let Ok(r) = rx.try_recv() else { return };
        let (host, path, _) = self.remote.pending.take().unwrap();
        match r {
            Ok(h) => {
                // (A Windows host's folder as typed, C:\x, is /C:/x.)
                let root = path.map(|p| turbine_host::host_path(&p.to_string_lossy())).unwrap_or_else(|| h.home());
                let system = match &h {
                    turbine_host::Host::Ssh(s) => s.system.clone(),
                    _ => String::new(),
                };
                turbine_host::set_current(h.clone());
                turbine_host::set_workspace(vec![root.clone()]);
                // (A container's own name, from its devcontainer.json.)
                if let turbine_host::Host::Container(c) = &h {
                    self.remote.host = Some(c.label.clone());
                }
                // (The programs Turbine looks for, looked for there at once.)
                std::thread::spawn(move || {
                    let mut names: Vec<String> = TOOLS.iter().map(|s| s.to_string()).collect();
                    for l in LANGS {
                        names.extend(turbine_services::lsp::server_names(l).into_iter().map(String::from));
                    }
                    names.sort();
                    names.dedup();
                    h.prefetch_programs(&names, None);
                });
                // The Explorer on the host's folder (a file: its project).
                let hidden = self.shell.explorer.show_hidden;
                self.shell.explorer = crate::views::Explorer::new(root.clone());
                self.shell.explorer.show_hidden = hidden;
                self.shell.explicit_project = true;
                self.shell.revealed = None;
                for f in std::mem::take(&mut self.remote.files) {
                    self.open_path(&f);
                }
                if self.remote.container.is_some() {
                    self.remote.progress = None;
                    self.say(format!("The dev container for {host} is up"));
                } else {
                    self.say(format!("Connected to {host} ({system})"));
                }
                self.sync_menu_checks();
                // (Its own session, now that it's known where.)
                self.session.restored = false;
                self.restore_session();
            }
            Err(e) => {
                self.remote.failed = Some(e.to_string());
                self.remote.progress = None;
                let what = if self.remote.container.is_some() { format!("Couldn't start the dev container for {host}:\n{e}") } else { format!("Couldn't connect to {host}:\n{e}") };
                let d = Dialog::new("remote_failed", if self.remote.container.is_some() { "Reopen in Container" } else { "Connect to Host" })
                    .body(ui::label(&what).chars(60))
                    .buttons(vec![ui::button("retry", "~R~etry", true), ui::button("cancel", "Close", false)]);
                self.dialog = Some(d);
            }
        }
    }

    /// The status bar's remote item (VS Code's at its far left): where
    /// the window is, and a menu for it.
    pub(super) fn remote_item(&self) -> Option<(String, String, String)> {
        let host = self.remote.host.as_ref()?;
        let icon = if self.theme.style.icons { "\u{eb39}" } else { "⇄" };
        let kind = self.remote.kind();
        Some(if self.remote.connecting() && self.remote.container.is_some() {
            (format!("{icon} Starting dev container…"), "view.output".into(), format!("Starting {host}'s dev container: Output has what docker says"))
        } else if self.remote.connecting() {
            (format!("{icon} Connecting to {host}…"), String::new(), format!("Connecting to {host} over SSH"))
        } else if self.remote.failed.is_some() {
            (format!("{icon} {host}: not connected"), "remote.retry".into(), "Not connected: click to try again".into())
        } else if self.remote.container.is_some() {
            (format!("{icon} {kind}: {host}"), "remote.menu".into(), format!("This window's programs run in {host}'s dev container: click for its menu"))
        } else {
            (format!("{icon} {kind}: {host}"), "remote.menu".into(), format!("This window's files and programs are on {host}: click for its menu"))
        })
    }

    pub(super) fn remote_command(&mut self, cmd: &str) -> bool {
        match cmd {
            "remote.connect" => {
                let hosts = turbine_host::config_hosts();
                let d = Dialog::new("remote_connect", "Connect to Host")
                    .body(ui::col(vec![
                        ui::input("host", "~H~ost:", hosts.first().map(String::as_str).unwrap_or("")).chars(50),
                        ui::input("folder", "~F~older:", "").chars(50),
                        ui::label(&format!(
                            "user@host, or a host from ~/.ssh/config{}. Folder: empty for home. A new window opens on the host.",
                            if hosts.is_empty() { String::new() } else { format!(" ({})", hosts.iter().take(6).cloned().collect::<Vec<_>>().join(", ")) }
                        ))
                        .chars(50),
                    ]))
                    .buttons(vec![ui::button("ok", "~C~onnect", true), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
            }
            "remote.menu" if self.remote.container.is_some() => {
                let host = self.remote.host.clone().unwrap_or_default();
                let d = Dialog::new("remote_menu", &format!("Dev Container: {host}"))
                    .body(ui::label(&format!("{host}'s programs run in its dev container (its terminals, language servers, debugger, tests and builds); its files are this machine's, mounted there.")).chars(56))
                    .buttons(vec![ui::button("rebuild", "~R~ebuild Container", true), ui::button("locally", "Reopen ~L~ocally", false), ui::button("cancel", "Close", false)]);
                self.dialog = Some(d);
            }
            "remote.menu" => {
                let host = self.remote.host.clone().unwrap_or_default();
                let d = Dialog::new("remote_menu", &format!("SSH: {host}"))
                    .body(ui::label(&format!("This window's project is on {host}: its files, terminals, language servers, debugger, tests and git run there. Settings stay on this machine.")).chars(56))
                    .buttons(vec![ui::button("other", "~C~onnect to Another Host...", true), ui::button("local", "~L~ocal Window", false), ui::button("cancel", "Close", false)]);
                self.dialog = Some(d);
            }
            "remote.retry" if self.remote.container.is_some() => {
                let root = self.remote.container.clone().unwrap();
                self.container_connect(root, false, Vec::new());
            }
            "remote.retry" => {
                if let Some(host) = self.remote.host.clone() {
                    self.remote.failed = None;
                    let root = Some(self.shell.explorer.root.clone()).filter(|p| p.as_os_str().len() > 1);
                    self.remote_connect(host, root, Vec::new());
                }
            }
            "remote.local_window" => self.open_window_with(Vec::new()),
            _ => return false,
        }
        true
    }

    /// The remote dialogs' buttons. True when it was one.
    pub(super) fn remote_dialog(&mut self, d: Dialog, b: &str) -> bool {
        match (d.kind.as_str(), b) {
            ("remote_connect", "ok") => {
                let host = d.value("host").unwrap_or_default().trim().to_string();
                let folder = d.value("folder").unwrap_or_default().trim().to_string();
                if host.is_empty() {
                    self.say("No host given");
                    return true;
                }
                let folder = if folder == "~" { String::new() } else { folder };
                let arg = if folder.is_empty() { format!("ssh://{host}") } else if folder.starts_with('/') { format!("ssh://{host}{folder}") } else { format!("ssh://{host}/{folder}") };
                self.open_window_with(vec![arg]);
            }
            ("remote_failed", "retry") => self.run_command("remote.retry"),
            ("remote_menu", "other") => self.run_command("remote.connect"),
            ("remote_menu", "local") => self.run_command("remote.local_window"),
            ("remote_menu", "rebuild") => self.run_command("remote.rebuild_container"),
            ("remote_menu", "locally") => self.run_command("remote.reopen_locally"),
            ("remote_devcontainer_add", "add") => self.devcontainer_add(),
            ("remote_connect" | "remote_failed" | "remote_menu" | "remote_devcontainer_add", _) => {}
            _ => return false,
        }
        true
    }

    /// A new window (a new Turbine), with these arguments.
    pub(super) fn open_window_with(&mut self, args: Vec<String>) {
        let me = std::env::current_exe();
        let what = args.first().cloned().unwrap_or_else(|| "a new window".into());
        match me.and_then(|exe| std::process::Command::new(exe).args(&args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn()) {
            Ok(_) => self.say(format!("Opening {what}…")),
            Err(e) => self.say(format!("Can't open {what}: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_arguments() {
        assert_eq!(parse(Path::new("ssh://box/home/me/p")), Some(("box".into(), Some(PathBuf::from("/home/me/p")))));
        assert_eq!(parse(Path::new("ssh://me@box")), Some(("me@box".into(), None)));
        assert_eq!(parse(Path::new("/local/x")), None);
        let (r, rest) = split_args(&[PathBuf::from("ssh://box/p"), PathBuf::from("ssh://box/p/a.rs"), PathBuf::from("ssh://other/x")]);
        assert_eq!(r, Some(("box".into(), Some(PathBuf::from("/p")))));
        assert_eq!(rest, [PathBuf::from("/p/a.rs"), PathBuf::from("ssh://other/x")]);
    }
}
