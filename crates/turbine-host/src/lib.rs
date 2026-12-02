//! Where a Turbine window's project lives: this machine, or another one
//! over SSH (VS Code's Remote - SSH). The editor itself always runs here;
//! the project's files and the programs that work on them (language
//! servers, debuggers, terminals, tests, git, builds) are the host's.
//!
//! Over SSH there's one shared connection per host (OpenSSH's connection
//! sharing: a password or key asked for once). Files go by SFTP, which
//! every SSH server has, so nothing is installed there. A program runs as
//! a local `ssh` with its input and output piped through: whatever reads
//! a local program's pipes reads a remote one's the same way.
//!
//! Every call here may wait on the network: call it off the UI thread.

mod sftp;
pub mod fs;
pub mod container;
pub mod win;

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

pub use sftp::Attrs;
pub use win::host_path;

/// What a file is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    pub is_dir: bool,
    pub is_file: bool,
    pub is_symlink: bool,
    pub len: u64,
    pub modified: Option<SystemTime>,
    /// Unix permission bits (and the file type's), when known.
    pub mode: Option<u32>,
}

impl Meta {
    /// How long ago it changed, as std's would say.
    pub fn modified(&self) -> io::Result<SystemTime> {
        self.modified.ok_or_else(|| io::Error::other("no modification time"))
    }
    fn of_std(m: &std::fs::Metadata) -> Meta {
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            Some(m.permissions().mode())
        };
        #[cfg(not(unix))]
        let mode = None;
        Meta { is_dir: m.is_dir(), is_file: m.is_file(), is_symlink: m.file_type().is_symlink(), len: m.len(), modified: m.modified().ok(), mode }
    }
    fn of_attrs(a: &Attrs) -> Meta {
        Meta { is_dir: a.is_dir(), is_file: a.is_file(), is_symlink: a.is_symlink(), len: a.size.unwrap_or(0), modified: a.modified(), mode: a.perm }
    }
}

/// An entry in a folder: its name and path, and what it is (a link
/// that leads to a folder counts as a folder, `meta.is_symlink` says it's
/// a link).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub meta: Meta,
}

/// This machine, or another over SSH.
#[derive(Clone, Default)]
pub enum Host {
    #[default]
    Local,
    Ssh(Arc<Ssh>),
    /// A dev container: this machine's files, programs run in it.
    Container(Arc<container::Container>),
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Host::Local => write!(f, "Local"),
            Host::Ssh(s) => write!(f, "Ssh({})", s.host),
            Host::Container(c) => write!(f, "Container({})", c.id),
        }
    }
}

impl PartialEq for Host {
    fn eq(&self, o: &Host) -> bool {
        match (self, o) {
            (Host::Local, Host::Local) => true,
            (Host::Ssh(a), Host::Ssh(b)) => a.host == b.host,
            (Host::Container(a), Host::Container(b)) => a.id == b.id,
            _ => false,
        }
    }
}

impl Host {
    /// Connect to `host` (an alias from ~/.ssh/config, `user@box`, or
    /// "-p 2222 box"): the shared connection, then SFTP. Takes as long as
    /// SSH takes (asking for a password through SSH_ASKPASS, if any).
    pub fn connect(host: &str) -> io::Result<Host> {
        Ok(Host::Ssh(Arc::new(Ssh::connect(host)?)))
    }

    /// A host not connected (yet, or any more): everything asked of it
    /// fails, and nothing falls back to this machine's files.
    pub fn offline(host: &str) -> Host {
        Host::Ssh(Arc::new(Ssh {
            host: host.to_string(),
            args: split_host(host),
            ctl: ctl_path(host),
            sftp: Mutex::new(None),
            home: PathBuf::from("/"),
            path: String::new(),
            system: String::new(),
            which: Mutex::default(),
            offline: true,
            win: None,
        }))
    }

    /// Connected (this machine always is).
    pub fn is_connected(&self) -> bool {
        match self {
            Host::Local => true,
            Host::Ssh(s) => !s.offline,
            Host::Container(c) => !c.offline,
        }
    }

    /// Whether its files are this machine's (here, or a dev container's).
    pub fn files_local(&self) -> bool {
        !matches!(self, Host::Ssh(_))
    }

    /// A dev container for a project folder, started (or made), what
    /// docker says told to `progress`.
    pub fn start_container(workspace: &Path, cfg: &container::DevContainer, rebuild: bool, progress: &dyn Fn(&str)) -> io::Result<Host> {
        Ok(Host::Container(Arc::new(container::Container::start(workspace, cfg, rebuild, progress)?)))
    }

    /// A dev container being started: its files are here, nothing runs.
    pub fn container_offline(workspace: &Path, label: &str) -> Host {
        Host::Container(Arc::new(container::Container::offline(workspace, label)))
    }

    pub fn is_local(&self) -> bool {
        matches!(self, Host::Local)
    }

    /// A Windows host (its paths `/C:/...`, its shell PowerShell).
    pub fn is_windows(&self) -> bool {
        matches!(self, Host::Ssh(s) if s.win.is_some())
    }

    /// Move a file or folder on a Windows host to its Recycle Bin.
    pub fn recycle(&self, p: &Path) -> io::Result<()> {
        let w = win::ps_quote(&win::win_path_of(p));
        let line = format!("Add-Type -AssemblyName Microsoft.VisualBasic; if (Test-Path -LiteralPath {w} -PathType Container) {{ [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory({w}, 'OnlyErrorDialogs', 'SendToRecycleBin') }} else {{ [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile({w}, 'OnlyErrorDialogs', 'SendToRecycleBin') }}");
        let o = self.shell(&line).output()?;
        if o.status.success() { Ok(()) } else { Err(io::Error::other(String::from_utf8_lossy(&o.stderr).trim().to_string())) }
    }

    /// The host's name ("box"), None for this machine.
    pub fn name(&self) -> Option<&str> {
        match self {
            Host::Local => None,
            Host::Ssh(s) => Some(&s.host),
            Host::Container(c) => Some(&c.label),
        }
    }

    /// The user's home folder there.
    pub fn home(&self) -> PathBuf {
        match self {
            Host::Local => std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/")),
            Host::Ssh(s) => s.home.clone(),
            Host::Container(c) => c.home.clone(),
        }
    }

    // ---- files ------------------------------------------------------------------------

    pub fn read(&self, p: &Path) -> io::Result<Vec<u8>> {
        match self {
            Host::Local => std::fs::read(p),
            Host::Ssh(s) => s.sftp()?.read(p),
            // (Outside the project: the container's own, a library's source.)
            Host::Container(c) if c.owns(p) => c.read_inside(p),
            Host::Container(_) => std::fs::read(p),
        }
    }

    /// A file's first bytes (up to `n`, at most 32 KB), for telling what it is.
    pub fn read_head(&self, p: &Path, n: usize) -> io::Result<Vec<u8>> {
        match self {
            Host::Container(c) if c.owns(p) => c.read_inside(p).map(|mut b| {
                b.truncate(n);
                b
            }),
            Host::Local | Host::Container(_) => {
                use std::io::Read;
                let mut buf = Vec::with_capacity(n);
                std::fs::File::open(p)?.take(n as u64).read_to_end(&mut buf)?;
                Ok(buf)
            }
            Host::Ssh(s) => s.sftp()?.read_head(p, n),
        }
    }

    pub fn read_to_string(&self, p: &Path) -> io::Result<String> {
        String::from_utf8(self.read(p)?).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// Write a whole file. Over SSH it's written beside it first and then
    /// put in its place, so a dropped connection never leaves half a file;
    /// it keeps its permissions.
    pub fn write(&self, p: &Path, data: &[u8]) -> io::Result<()> {
        match self {
            Host::Local | Host::Container(_) => std::fs::write(p, data),
            Host::Ssh(s) => {
                let sf = s.sftp()?;
                let old = sf.lstat(p).ok();
                // (A link: written through, where it leads.)
                if old.as_ref().is_some_and(|a| a.is_symlink()) {
                    return sf.write(p, data, None, false);
                }
                let perm = old.and_then(|a| a.perm).map(|m| m & 0o7777);
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let tmp = p.with_file_name(format!(".{name}.turbine-{}", std::process::id()));
                match sf.write(&tmp, data, Some(perm.unwrap_or(0o644)), false).and_then(|_| sf.rename(&tmp, p)) {
                    Ok(()) => Ok(()),
                    Err(_) => {
                        // (A folder that can't take a new file: in place.)
                        let _ = sf.remove(&tmp);
                        sf.write(p, data, None, false)
                    }
                }
            }
        }
    }

    /// Write a file that mustn't be there yet.
    pub fn create_new(&self, p: &Path, data: &[u8]) -> io::Result<()> {
        match self {
            Host::Local | Host::Container(_) => {
                use std::io::Write;
                std::fs::OpenOptions::new().write(true).create_new(true).open(p)?.write_all(data)
            }
            Host::Ssh(s) => s.sftp()?.write(p, data, Some(0o644), true),
        }
    }

    /// A folder's entries, sorted by name.
    pub fn read_dir(&self, p: &Path) -> io::Result<Vec<Entry>> {
        let mut out = match self {
            Host::Local | Host::Container(_) => {
                let mut v = Vec::new();
                for e in std::fs::read_dir(p)? {
                    let e = e?;
                    let path = e.path();
                    let Ok(lm) = std::fs::symlink_metadata(&path) else { continue };
                    let mut meta = Meta::of_std(&lm);
                    if meta.is_symlink {
                        if let Ok(m) = std::fs::metadata(&path) {
                            meta = Meta { is_symlink: true, ..Meta::of_std(&m) };
                        }
                    }
                    v.push(Entry { name: e.file_name().to_string_lossy().into_owned(), path, meta });
                }
                v
            }
            Host::Ssh(s) => {
                let sf = s.sftp()?;
                sf.read_dir(p)?
                    .into_iter()
                    .map(|(name, a)| {
                        let path = p.join(&name);
                        let mut meta = Meta::of_attrs(&a);
                        if meta.is_symlink {
                            if let Ok(t) = sf.stat(&path) {
                                meta = Meta { is_symlink: true, ..Meta::of_attrs(&t) };
                            }
                        }
                        Entry { name, path, meta }
                    })
                    .collect()
            }
        };
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    /// What a file is (through links).
    pub fn metadata(&self, p: &Path) -> io::Result<Meta> {
        match self {
            Host::Container(c) if c.owns(p) => c.meta_inside(p, true),
            Host::Local | Host::Container(_) => std::fs::metadata(p).map(|m| Meta::of_std(&m)),
            Host::Ssh(s) => s.sftp()?.stat(p).map(|a| Meta::of_attrs(&a)),
        }
    }

    /// What a file is (a link as itself).
    pub fn symlink_metadata(&self, p: &Path) -> io::Result<Meta> {
        match self {
            Host::Container(c) if c.owns(p) => c.meta_inside(p, false),
            Host::Local | Host::Container(_) => std::fs::symlink_metadata(p).map(|m| Meta::of_std(&m)),
            Host::Ssh(s) => s.sftp()?.lstat(p).map(|a| Meta::of_attrs(&a)),
        }
    }

    pub fn exists(&self, p: &Path) -> bool {
        self.metadata(p).is_ok()
    }

    pub fn is_dir(&self, p: &Path) -> bool {
        self.metadata(p).is_ok_and(|m| m.is_dir)
    }

    pub fn is_file(&self, p: &Path) -> bool {
        self.metadata(p).is_ok_and(|m| m.is_file)
    }

    pub fn create_dir(&self, p: &Path) -> io::Result<()> {
        match self {
            Host::Local | Host::Container(_) => std::fs::create_dir(p),
            Host::Ssh(s) => s.sftp()?.mkdir(p),
        }
    }

    pub fn create_dir_all(&self, p: &Path) -> io::Result<()> {
        match self {
            Host::Local | Host::Container(_) => std::fs::create_dir_all(p),
            Host::Ssh(s) => {
                let sf = s.sftp()?;
                let mut missing = Vec::new();
                for a in p.ancestors() {
                    if a.as_os_str().is_empty() || sf.stat(a).is_ok_and(|m| m.is_dir()) {
                        break;
                    }
                    missing.push(a.to_path_buf());
                }
                for d in missing.iter().rev() {
                    if let Err(e) = sf.mkdir(d) {
                        if !sf.stat(d).is_ok_and(|m| m.is_dir()) {
                            return Err(e);
                        }
                    }
                }
                Ok(())
            }
        }
    }

    pub fn remove_file(&self, p: &Path) -> io::Result<()> {
        match self {
            Host::Local | Host::Container(_) => std::fs::remove_file(p),
            Host::Ssh(s) => s.sftp()?.remove(p),
        }
    }

    pub fn remove_dir_all(&self, p: &Path) -> io::Result<()> {
        match self {
            Host::Local | Host::Container(_) => std::fs::remove_dir_all(p),
            Host::Ssh(s) => {
                let sf = s.sftp()?;
                fn rm(sf: &sftp::Sftp, p: &Path) -> io::Result<()> {
                    for (name, a) in sf.read_dir(p)? {
                        let c = p.join(name);
                        if a.is_dir() { rm(sf, &c)? } else { sf.remove(&c)? }
                    }
                    sf.rmdir(p)
                }
                rm(&sf, p)
            }
        }
    }

    /// Rename (or move), replacing what's at `to`.
    pub fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        match self {
            Host::Local | Host::Container(_) => std::fs::rename(from, to),
            Host::Ssh(s) => s.sftp()?.rename(from, to),
        }
    }

    /// Copy a file, or a folder with all that's in it.
    pub fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        let m = self.metadata(from)?;
        if m.is_dir {
            self.create_dir_all(to)?;
            for e in self.read_dir(from)? {
                self.copy(&e.path, &to.join(&e.name))?;
            }
            return Ok(());
        }
        match self {
            Host::Local | Host::Container(_) => std::fs::copy(from, to).map(|_| ()),
            Host::Ssh(s) => s.sftp()?.write(to, &s.sftp()?.read(from)?, m.mode.map(|x| x & 0o7777), false),
        }
    }

    pub fn canonicalize(&self, p: &Path) -> io::Result<PathBuf> {
        match self {
            Host::Local | Host::Container(_) => std::fs::canonicalize(p),
            Host::Ssh(s) => s.sftp()?.realpath(p),
        }
    }

    // ---- programs ---------------------------------------------------------------------

    /// Where a program is on the host: on `path` (a PATH, the project's),
    /// else the host's own. Over SSH the answer is remembered; one not
    /// known yet is asked for (a round trip) unless `wait` is false, when
    /// it's asked for in the background and None is said meanwhile.
    pub fn which(&self, name: &str, path: Option<&str>, wait: bool) -> Option<PathBuf> {
        match self {
            Host::Local => {
                if Path::new(name).is_absolute() {
                    return Path::new(name).is_file().then(|| PathBuf::from(name));
                }
                let p = path.map(std::ffi::OsString::from).or_else(|| std::env::var_os("PATH"))?;
                std::env::split_paths(&p).flat_map(|d| [d.join(name), d.join(format!("{name}.exe"))]).find(|p| p.is_file())
            }
            _ => {
                let cache = self.which_cache().filter(|_| self.is_connected())?;
                let key = (name.to_string(), path.map(str::to_string));
                if let Some(v) = cache.lock().unwrap().get(&key) {
                    return v.clone();
                }
                if !wait {
                    let (h, names, p) = (self.clone(), vec![name.to_string()], path.map(str::to_string));
                    std::thread::spawn(move || h.prefetch_programs(&names, p.as_deref()));
                    return None;
                }
                self.prefetch_programs(&[name.to_string()], path);
                cache.lock().unwrap().get(&key).cloned().flatten()
            }
        }
    }

    /// Where programs found there are remembered (not this machine's).
    fn which_cache(&self) -> Option<&Mutex<std::collections::HashMap<(String, Option<String>), Option<PathBuf>>>> {
        match self {
            Host::Local => None,
            Host::Ssh(s) => Some(&s.which),
            Host::Container(c) => Some(&c.which),
        }
    }

    /// Look for these programs on the host at once (one round trip), so
    /// asking `which` about them later doesn't wait.
    pub fn prefetch_programs(&self, names: &[String], path: Option<&str>) {
        let Some(cache) = self.which_cache() else { return };
        if names.is_empty() || !self.is_connected() {
            return;
        }
        let mut text = String::new();
        if self.is_windows() {
            // (Windows' PATH is its own: a project's Unix one means nothing there.
            // In batches: a command line has room for so much.)
            for chunk in names.chunks(40) {
                let list = chunk.iter().map(|n| win::ps_quote(n)).collect::<Vec<_>>().join(",");
                let line = format!("foreach ($n in @({list})) {{ $c = Get-Command -CommandType Application -Name $n -ErrorAction SilentlyContinue | Select-Object -First 1; [Console]::Out.WriteLine($n + \"`t\" + $c.Source) }}");
                if let Ok(out) = self.shell(&line).output() {
                    text.push_str(&String::from_utf8_lossy(&out.stdout));
                }
            }
        } else {
            let script = names.iter().map(|n| format!("printf '%s\\t%s\\n' {} \"$(command -v {} 2>/dev/null)\"", quote(n), quote(n))).collect::<Vec<_>>().join("; ");
            let mut c = self.shell(&script);
            if let Some(p) = path {
                c = c.env("PATH", p);
            }
            let Ok(out) = c.output() else { return };
            text = String::from_utf8_lossy(&out.stdout).into_owned();
        }
        let mut w = cache.lock().unwrap();
        for line in text.lines() {
            let (n, p) = line.split_once('\t').unwrap_or((line, ""));
            let p = host_path(p.trim());
            w.insert((n.to_string(), path.map(str::to_string)), p.is_absolute().then_some(p));
        }
        for n in names {
            w.entry((n.clone(), path.map(str::to_string))).or_insert(None);
        }
    }

    /// Make a port on the host (where a debugger listens) reachable on the
    /// same port here. Nothing to do on this machine.
    pub fn forward_port(&self, port: u16) -> io::Result<()> {
        let Host::Ssh(s) = self else { return Ok(()) };
        let out = Command::new("ssh")
            .arg("-S")
            .arg(&s.ctl)
            .args(["-O", "forward", "-L", &format!("127.0.0.1:{port}:127.0.0.1:{port}")])
            .args(&s.args)
            .stdin(Stdio::null())
            .output()?;
        if out.status.success() { Ok(()) } else { Err(io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_string())) }
    }

    /// A program to run there.
    pub fn command(&self, program: impl Into<String>) -> Cmd {
        Cmd { host: self.clone(), program: program.into(), args: Vec::new(), cwd: None, env: Vec::new(), line: None }
    }

    /// A line for the host's shell to run: sh's, or on Windows PowerShell's.
    pub fn shell(&self, line: &str) -> Cmd {
        if self.is_windows() {
            return Cmd { line: Some(line.to_string()), ..self.command("powershell") };
        }
        self.command("sh").arg("-c").arg(line)
    }

    /// The program and arguments for a terminal there, in `cwd`: `argv`, or
    /// the user's own shell when it's empty. (Over SSH: ssh with a terminal
    /// of its own, run in a local terminal.)
    pub fn terminal_argv(&self, cwd: &Path, argv: &[String]) -> Vec<String> {
        match self {
            Host::Local => argv.to_vec(),
            Host::Ssh(s) if s.offline => vec!["sh".into(), "-c".into(), format!("echo {}; read _", quote(&format!("Not connected to {}.", s.host)))],
            Host::Container(c) if c.offline => vec!["sh".into(), "-c".into(), format!("echo {}; read _", quote(&format!("The dev container {} isn't up yet.", c.label)))],
            Host::Container(c) => c.terminal_argv(cwd, argv),
            Host::Ssh(s) if s.win.is_some() => {
                // (PowerShell's own, interactive; or the program, in a terminal.)
                let run = if argv.is_empty() { "& powershell.exe -NoLogo".to_string() } else { format!("& {}", argv.iter().map(|a| win::ps_quote(&win::win_arg(a))).collect::<Vec<_>>().join(" ")) };
                let script = format!("{}{run}\nexit $LASTEXITCODE\n", win::setup(Some(cwd), &[]));
                let mut v = vec!["ssh".to_string(), "-S".into(), s.ctl.to_string_lossy().into_owned(), "-o".into(), "ControlMaster=no".into(), "-t".into()];
                v.extend(s.args.iter().cloned());
                v.push("--".into());
                v.push(win::remote_command(s.win.unwrap(), &script));
                v
            }
            Host::Ssh(s) => {
                let run = if argv.is_empty() { r#"exec "${SHELL:-sh}" -l"#.to_string() } else { format!("exec {}", argv.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ")) };
                let inner = format!("cd {} 2>/dev/null; {run}", quote(&cwd.to_string_lossy()));
                let mut v = vec!["ssh".to_string(), "-S".into(), s.ctl.to_string_lossy().into_owned(), "-o".into(), "ControlMaster=no".into(), "-t".into()];
                v.extend(s.args.iter().cloned());
                v.push("--".into());
                v.push(format!("exec sh -c {}", quote(&inner)));
                v
            }
        }
    }
}

/// The window's host: a Turbine window is one process with one host, set
/// once it's connected. (Its files and programs go there; its settings
/// and caches stay on this machine.)
static CURRENT: std::sync::RwLock<Option<Host>> = std::sync::RwLock::new(None);

/// The window's host (this machine until one is set).
pub fn current() -> Host {
    CURRENT.read().ok().and_then(|h| h.clone()).unwrap_or_default()
}

/// Make `h` the window's host.
pub fn set_current(h: Host) {
    if let Ok(mut c) = CURRENT.write() {
        *c = Some(h);
    }
}

/// The window's workspace folders (on its host): the project roots a
/// file's project is found in without asking the host.
static WORKSPACE: std::sync::RwLock<Vec<PathBuf>> = std::sync::RwLock::new(Vec::new());

pub fn set_workspace(roots: Vec<PathBuf>) {
    if let Ok(mut w) = WORKSPACE.write() {
        *w = roots;
    }
}

pub fn workspace() -> Vec<PathBuf> {
    WORKSPACE.read().map(|w| w.clone()).unwrap_or_default()
}

/// A program to run on the window's host.
pub fn command(program: impl Into<String>) -> Cmd {
    current().command(program)
}

/// A program to run on a host: its arguments, folder and variables; made
/// into a `std::process::Command` (over SSH, an `ssh` that runs it there).
#[derive(Clone, Debug)]
pub struct Cmd {
    host: Host,
    program: String,
    args: Vec<String>,
    cwd: Option<PathBuf>,
    env: Vec<(String, String)>,
    /// A line for the host's shell instead of a program (Windows).
    line: Option<String>,
}

impl Cmd {
    pub fn arg(mut self, a: impl Into<String>) -> Cmd {
        self.args.push(a.into());
        self
    }
    pub fn args<I: IntoIterator<Item = S>, S: Into<String>>(mut self, a: I) -> Cmd {
        self.args.extend(a.into_iter().map(Into::into));
        self
    }
    pub fn current_dir(mut self, d: impl Into<PathBuf>) -> Cmd {
        self.cwd = Some(d.into());
        self
    }
    pub fn env(mut self, k: impl Into<String>, v: impl Into<String>) -> Cmd {
        self.env.push((k.into(), v.into()));
        self
    }

    /// The command line as the host's sh would run it.
    pub fn script(&self) -> String {
        let mut s = String::new();
        if let Some(d) = &self.cwd {
            s.push_str(&format!("cd {} || exit 127; ", quote(&d.to_string_lossy())));
        }
        s.push_str("exec");
        if !self.env.is_empty() {
            s.push_str(" env");
            for (k, v) in &self.env {
                s.push(' ');
                s.push_str(&quote(&format!("{k}={v}")));
            }
        }
        for a in std::iter::once(&self.program).chain(&self.args) {
            s.push(' ');
            s.push_str(&quote(a));
        }
        s
    }

    /// A command that runs it (stdin null until set otherwise).
    pub fn build(&self) -> Command {
        match &self.host {
            Host::Local => {
                let mut c = Command::new(&self.program);
                c.args(&self.args);
                if let Some(d) = &self.cwd {
                    c.current_dir(d);
                }
                c.envs(self.env.iter().map(|(k, v)| (k, v)));
                c.stdin(Stdio::null());
                c
            }
            Host::Container(c) if c.offline => {
                let mut c2 = Command::new("sh");
                c2.arg("-c").arg(format!("echo {} >&2; exit 255", quote(&format!("The dev container {} isn't up yet", c.label))));
                c2.stdin(Stdio::null());
                c2
            }
            // (In the container: the script, its folder and variables, run there.)
            Host::Container(c) => c.exec_cmd(None, &self.script(), false),
            Host::Ssh(s) if s.offline => {
                let mut c = Command::new("sh");
                c.arg("-c").arg(format!("echo {} >&2; exit 255", quote(&format!("Not connected to {}", s.host))));
                c.stdin(Stdio::null());
                c
            }
            Host::Ssh(s) if s.win.is_some() => {
                let body = match &self.line {
                    Some(l) => win::run_line(l),
                    None => win::run_program(&self.program, &self.args),
                };
                let script = format!("{}{body}", win::setup(self.cwd.as_deref(), &self.env));
                let mut c = s.ssh(&win::remote_command(s.win.unwrap(), &script));
                c.stdin(Stdio::null());
                c
            }
            Host::Ssh(s) => {
                let mut c = Command::new("ssh");
                c.arg("-S").arg(&s.ctl).args(["-o", "ControlMaster=no", "-T"]).args(&s.args).arg("--");
                // (The host's login PATH: the tools in ~/.profile's or Nix's.)
                let path = if s.path.is_empty() { String::new() } else { format!("PATH={}; export PATH; ", quote(&s.path)) };
                c.arg(format!("exec sh -c {}", quote(&format!("{path}{}", self.script()))));
                c.stdin(Stdio::null());
                c
            }
        }
    }

    /// Run it to the end: its output (stdout, stderr) and whether it worked.
    pub fn output(&self) -> io::Result<std::process::Output> {
        self.build().stdin(Stdio::null()).output()
    }
}

/// Quoted for sh (and for the login shells that read sh's single quotes).
pub fn quote(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=+@,%".contains(c)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

// ---- the SSH side ----------------------------------------------------------------------

/// One host: its shared connection, SFTP session, home and PATH.
pub struct Ssh {
    pub host: String,
    args: Vec<String>,
    ctl: PathBuf,
    sftp: Mutex<Option<Arc<sftp::Sftp>>>,
    home: PathBuf,
    path: String,
    /// Programs looked for: (name, PATH) -> where.
    which: Mutex<std::collections::HashMap<(String, Option<String>), Option<PathBuf>>>,
    /// Not connected: nothing is asked of it.
    offline: bool,
    /// "Linux x86_64", "Darwin arm64", "Windows AMD64".
    pub system: String,
    /// A Windows host: the shell sshd runs commands with.
    pub win: Option<win::WinShell>,
}

impl Ssh {
    fn connect(host: &str) -> io::Result<Ssh> {
        let args = split_host(host);
        if args.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "no host given"));
        }
        let ctl = ctl_path(host);
        master(&ctl, &args, host)?;
        let mut s = Ssh { host: host.to_string(), args, ctl, sftp: Mutex::new(None), home: PathBuf::from("/"), path: String::new(), system: String::new(), which: Mutex::default(), offline: false, win: None };
        // What the host is, where home is, and its login PATH.
        let probe = r#"uname -sm 2>/dev/null || echo unknown; printf '%s\n' "$HOME"; p=$("${SHELL:-sh}" -lc 'printf "%s" "$PATH"' 2>/dev/null </dev/null); case "$p" in /*) printf '%s\n' "$p";; *) printf '%s\n' "$PATH";; esac"#;
        let mut c = Command::new("ssh");
        c.arg("-S").arg(&s.ctl).args(["-o", "ControlMaster=no", "-T"]).args(&s.args).arg("--").arg(format!("exec sh -c {}", quote(probe)));
        let out = c.stdin(Stdio::null()).output()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let mut lines = text.lines();
        s.system = lines.next().unwrap_or("").trim().to_string();
        if !out.status.success() || s.system.is_empty() || s.system == "unknown" || s.system.starts_with("exec ") {
            // Windows: PowerShell is its shell, or cmd (which starts it).
            let probe = format!("{}[Console]::Out.WriteLine('Windows ' + $env:PROCESSOR_ARCHITECTURE); [Console]::Out.WriteLine($HOME); [Console]::Out.WriteLine($env:PATH)\n", win::PRELUDE);
            for shell in [win::WinShell::PowerShell, win::WinShell::Cmd] {
                let Ok(o) = s.ssh(&win::remote_command(shell, &probe)).stdin(Stdio::null()).output() else { continue };
                let text = String::from_utf8_lossy(&o.stdout);
                let mut lines = text.lines();
                let Some(sys) = lines.next().filter(|l| l.starts_with("Windows ")) else { continue };
                s.system = sys.trim().to_string();
                s.home = host_path(lines.next().unwrap_or("C:\\"));
                s.path = lines.next().unwrap_or("").trim().to_string();
                s.win = Some(shell);
                s.sftp()?;
                return Ok(s);
            }
            return Err(io::Error::other(format!("{host} doesn't run commands the way Turbine needs (a Unix shell, or Windows' PowerShell): {}", String::from_utf8_lossy(&out.stderr).trim())));
        }
        if let Some(h) = lines.next().filter(|h| h.starts_with('/')) {
            s.home = PathBuf::from(h.trim());
        }
        s.path = lines.next().unwrap_or("").trim().to_string();
        s.sftp()?;
        Ok(s)
    }

    /// ssh running a command line there (through the shared connection).
    fn ssh(&self, remote: &str) -> Command {
        let mut c = Command::new("ssh");
        c.arg("-S").arg(&self.ctl).args(["-o", "ControlMaster=no", "-T"]).args(&self.args).arg("--").arg(remote);
        c
    }

    /// The SFTP session, started again when it's gone (the connection
    /// dropped and came back).
    fn sftp(&self) -> io::Result<Arc<sftp::Sftp>> {
        if self.offline {
            return Err(io::Error::new(io::ErrorKind::NotConnected, format!("not connected to {}", self.host)));
        }
        let mut g = self.sftp.lock().unwrap();
        if let Some(s) = g.as_ref().filter(|s| s.alive()) {
            return Ok(s.clone());
        }
        master(&self.ctl, &self.args, &self.host)?;
        let mut c = Command::new("ssh");
        c.arg("-S").arg(&self.ctl).args(["-o", "ControlMaster=no", "-s"]).args(&self.args).arg("sftp");
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let s = Arc::new(sftp::Sftp::start(c.spawn()?)?);
        *g = Some(s.clone());
        Ok(s)
    }
}

/// ssh's arguments for a host as typed ("-p 2222 me@box": split on spaces,
/// quotes kept together).
fn split_host(host: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut q: Option<char> = None;
    let mut any = false;
    for c in host.chars() {
        match (q, c) {
            (Some(x), c) if c == x => q = None,
            (Some(_), c) => cur.push(c),
            (None, '\'' | '"') => {
                q = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() || any {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() || any {
        out.push(cur);
    }
    out
}

/// The shared connection's socket: short (a socket's path is limited to
/// about 100 bytes), private.
fn ctl_path(host: &str) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    host.hash(&mut h);
    let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("turbine-ssh");
    let _ = std::fs::create_dir_all(&base);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&base, std::fs::Permissions::from_mode(0o700));
    }
    let name = format!("{:012x}.ctl", h.finish() & 0xffff_ffff_ffff);
    // (A socket's path has room for about 100 bytes, and ssh adds a
    // 17-byte suffix while making it: a long runtime folder won't do.)
    let p = base.join(&name);
    if p.as_os_str().len() <= 80 {
        return p;
    }
    let uid = unsafe { libc::getuid() };
    let short = PathBuf::from(format!("/tmp/turbine-ssh-{uid}"));
    let _ = std::fs::create_dir_all(&short);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&short, std::fs::Permissions::from_mode(0o700));
    }
    short.join(name)
}

fn master_up(ctl: &Path, args: &[String]) -> bool {
    let mut c = Command::new("ssh");
    c.arg("-S").arg(ctl).args(["-O", "check"]).args(args);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c.status().is_ok_and(|s| s.success())
}

/// The shared connection, started when it isn't up. (A password, if one's
/// needed, is asked for through SSH_ASKPASS: there's no terminal here.)
fn master(ctl: &Path, args: &[String], host: &str) -> io::Result<()> {
    if master_up(ctl, args) {
        return Ok(());
    }
    let _ = std::fs::remove_file(ctl);
    let mut c = Command::new("ssh");
    c.args(["-M", "-N", "-o", "ControlPersist=no", "-o", "ServerAliveInterval=30", "-o", "ServerAliveCountMax=4"]);
    c.arg("-S").arg(ctl).args(args);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    // (Its own session: not ended with the window's terminal or group.)
    #[cfg(unix)]
    unsafe {
        use std::os::unix::process::CommandExt;
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = c.spawn().map_err(|e| io::Error::other(format!("Couldn't run ssh: {e}")))?;
    let start = Instant::now();
    loop {
        if master_up(ctl, args) {
            break;
        }
        if let Ok(Some(st)) = child.try_wait() {
            let mut err = String::new();
            if let Some(mut e) = child.stderr.take() {
                use std::io::Read;
                let _ = e.read_to_string(&mut err);
            }
            return Err(io::Error::other(format!("ssh {host} failed ({st}): {}", err.trim())));
        }
        if start.elapsed() > Duration::from_secs(90) {
            let _ = child.kill();
            return Err(io::Error::new(io::ErrorKind::TimedOut, format!("ssh {host}: no connection after 90 seconds")));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(child.stderr.take());
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// The hosts in ~/.ssh/config (not patterns), for picking one.
pub fn config_hosts() -> Vec<String> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let mut out = Vec::new();
    fn read(p: &Path, home: &Path, out: &mut Vec<String>, depth: u32) {
        let Ok(t) = std::fs::read_to_string(p) else { return };
        for l in t.lines() {
            let l = l.trim();
            let mut it = l.splitn(2, char::is_whitespace);
            let key = it.next().unwrap_or("").to_ascii_lowercase();
            let rest = it.next().unwrap_or("").trim();
            if key == "host" {
                for h in rest.split_whitespace() {
                    if !h.contains(['*', '?', '!']) && !out.iter().any(|x| x == h) {
                        out.push(h.to_string());
                    }
                }
            } else if key == "include" && depth < 4 {
                for pat in rest.split_whitespace() {
                    let pat = if let Some(r) = pat.strip_prefix("~/") { home.join(r) } else if pat.starts_with('/') { PathBuf::from(pat) } else { home.join(".ssh").join(pat) };
                    // (A simple "dir/*" pattern: every file in it.)
                    if pat.file_name().is_some_and(|n| n == "*") {
                        if let Ok(rd) = std::fs::read_dir(pat.parent().unwrap_or(Path::new("/"))) {
                            let mut fs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
                            fs.sort();
                            for f in fs {
                                read(&f, home, out, depth + 1);
                            }
                        }
                    } else {
                        read(&pat, home, out, depth + 1);
                    }
                }
            }
        }
    }
    read(&home.join(".ssh/config"), &home, &mut out, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_and_hosts() {
        assert_eq!(quote("a/b.rs"), "a/b.rs");
        assert_eq!(quote("it's"), "'it'\\''s'");
        assert_eq!(quote(""), "''");
        assert_eq!(split_host("-p 2222 'me@box'"), ["-p", "2222", "me@box"]);
        let c = Host::Local.command("cargo").arg("test").arg("a b").current_dir("/x y").env("K", "1 2");
        assert_eq!(c.script(), "cd '/x y' || exit 127; exec env 'K=1 2' cargo test 'a b'");
    }

    #[test]
    fn local_files() {
        let d = std::env::temp_dir().join(format!("turbine-host-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let h = Host::Local;
        h.create_dir_all(&d.join("a/b")).unwrap();
        h.write(&d.join("a/f.txt"), b"hi").unwrap();
        assert!(h.create_new(&d.join("a/f.txt"), b"no").is_err());
        let names: Vec<String> = h.read_dir(&d.join("a")).unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["b", "f.txt"]);
        h.copy(&d.join("a"), &d.join("c")).unwrap();
        assert_eq!(h.read(&d.join("c/f.txt")).unwrap(), b"hi");
        h.remove_dir_all(&d).unwrap();
    }

    /// Over `ssh localhost` (needs a key it can use without asking):
    /// `cargo test -p turbine-host -- --ignored`.
    #[test]
    #[ignore]
    fn over_ssh_localhost() {
        let h = Host::connect("localhost").unwrap();
        let d = std::env::temp_dir().join(format!("turbine-host-ssh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        h.create_dir_all(&d.join("a/b")).unwrap();
        assert!(std::fs::metadata(d.join("a/b")).unwrap().is_dir());
        // A big file: read and written in many chunks at once.
        let big: Vec<u8> = (0..300_000u32).flat_map(|i| i.to_le_bytes()).collect();
        h.write(&d.join("a/big.bin"), &big).unwrap();
        assert_eq!(std::fs::read(d.join("a/big.bin")).unwrap(), big);
        assert_eq!(h.read(&d.join("a/big.bin")).unwrap(), big);
        // Written again: still its mode.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(d.join("a/big.bin"), std::fs::Permissions::from_mode(0o755)).unwrap();
            h.write(&d.join("a/big.bin"), b"small").unwrap();
            assert_eq!(std::fs::metadata(d.join("a/big.bin")).unwrap().permissions().mode() & 0o777, 0o755);
        }
        h.write(&d.join("a/empty"), b"").unwrap();
        assert_eq!(h.read(&d.join("a/empty")).unwrap(), b"");
        let es = h.read_dir(&d.join("a")).unwrap();
        assert_eq!(es.iter().map(|e| (e.name.as_str(), e.meta.is_dir)).collect::<Vec<_>>(), [("b", true), ("big.bin", false), ("empty", false)]);
        assert_eq!(h.metadata(&d.join("a/big.bin")).unwrap().len, 5);
        assert!(h.read(&d.join("nope")).unwrap_err().kind() == io::ErrorKind::NotFound);
        h.rename(&d.join("a/empty"), &d.join("a/big.bin")).unwrap();
        assert_eq!(h.read(&d.join("a/big.bin")).unwrap(), b"");
        h.copy(&d.join("a"), &d.join("c")).unwrap();
        assert!(d.join("c/b").is_dir());
        assert_eq!(h.canonicalize(&d.join("a/../c")).unwrap(), std::fs::canonicalize(d.join("c")).unwrap());
        // Programs: run there, in a folder, with variables, pipes through.
        let out = h.command("sh").arg("-c").arg("pwd; echo \"$K\"; cat").current_dir(&d).env("K", "it's").build().stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().and_then(|mut c| {
            use std::io::Write;
            c.stdin.take().unwrap().write_all(b"piped")?;
            c.wait_with_output()
        });
        let out = out.unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), format!("{}\nit's\npiped", std::fs::canonicalize(&d).unwrap().display()));
        h.remove_dir_all(&d).unwrap();
        assert!(!d.exists());
    }

    /// Over SSH to a Windows host (`TURBINE_TEST_WINDOWS_HOST=me@box`,
    /// a key it can use without asking): `cargo test -p turbine-host -- --ignored windows`.
    /// It works in a folder of its own in the host's temp folder.
    #[test]
    #[ignore]
    fn over_ssh_windows() {
        let Some(host) = std::env::var("TURBINE_TEST_WINDOWS_HOST").ok() else { return };
        let h = Host::connect(&host).unwrap();
        assert!(h.is_windows(), "{:?}", h);
        let home = h.home();
        assert!(home.to_string_lossy().starts_with("/C:/"), "{}", home.display());
        let d = home.join(format!("AppData/Local/Temp/turbine-test-{}", std::process::id()));
        h.create_dir_all(&d.join("a b/c")).unwrap();
        assert!(h.is_dir(&d.join("a b/c")));
        // Files: written beside and put in place (over one that's there).
        h.write(&d.join("a b/f.txt"), b"one\r\n").unwrap();
        h.write(&d.join("a b/f.txt"), b"two\r\n").unwrap();
        assert_eq!(h.read(&d.join("a b/f.txt")).unwrap(), b"two\r\n");
        let names: Vec<String> = h.read_dir(&d.join("a b")).unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["c", "f.txt"]);
        // A program: exact arguments, its folder, variables, input, exit code.
        h.write(&d.join("args.ps1"), b"foreach ($a in $args) { [Console]::Out.WriteLine('[' + $a + ']') }\n[Console]::Out.WriteLine((Get-Location).Path)\n[Console]::Out.WriteLine($env:K)\n[Console]::Out.WriteLine([Console]::In.ReadToEnd())\nexit 7\n").unwrap();
        let out = h
            .command("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(d.join("args.ps1").to_string_lossy())
            .args(["a b", "it's", "", "x\\"])
            .arg(d.join("a b").to_string_lossy())
            .current_dir(d.join("a b"))
            .env("K", "v w")
            .build()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .and_then(|mut c| {
                use std::io::Write;
                c.stdin.take().unwrap().write_all(b"piped in")?;
                c.wait_with_output()
            })
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
        let dir = win::win_path_of(&d.join("a b"));
        assert_eq!(text.trim_end(), format!("[a b]\n[it's]\n[]\n[x\\]\n[{dir}]\n{dir}\nv w\npiped in"), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(out.status.code(), Some(7));
        // A shell line (PowerShell's) and its exit code.
        let o = h.shell("Write-Output ('x' * 3); cmd /c exit 4").current_dir(&d).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), "xxx");
        assert_eq!(o.status.code(), Some(4));
        // Not there: 127.
        assert_eq!(h.command("no-such-program").output().unwrap().status.code(), Some(127));
        // Found on its PATH, as Turbine writes paths.
        let cmd = h.which("cmd", None, true).unwrap();
        assert!(cmd.to_string_lossy().to_lowercase().ends_with("/system32/cmd.exe"), "{}", cmd.display());
        assert_eq!(h.which("no-such-program", None, true), None);
        // A .cmd script runs (through cmd), arguments and all.
        h.write(&d.join("hi.cmd"), b"@echo hi %1\r\n").unwrap();
        let o = h.command(d.join("hi.cmd").to_string_lossy()).arg("there").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), "hi there");
        // To the Recycle Bin.
        h.recycle(&d.join("a b/f.txt")).unwrap();
        assert!(!h.exists(&d.join("a b/f.txt")));
        h.remove_dir_all(&d).unwrap();
        assert!(!h.exists(&d));
    }
}
