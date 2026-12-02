//! A dev container (VS Code's Dev Containers): the project's own
//! container, from its .devcontainer/devcontainer.json, with the project
//! folder mounted at the same path inside. Its files are this machine's;
//! its programs run in the container (`docker exec`), so language
//! servers, terminals, builds and tests use the container's tools.
//!
//! The container is named after the project folder and kept between
//! windows (as VS Code keeps it); Rebuild makes it afresh.

use crate::quote;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

/// What devcontainer.json says (the parts Turbine follows).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DevContainer {
    pub name: String,
    /// An image to run, or a Dockerfile (and its build folder) to build.
    pub image: Option<String>,
    pub dockerfile: Option<PathBuf>,
    pub context: Option<PathBuf>,
    pub build_args: Vec<(String, String)>,
    pub run_args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// `--mount` specs.
    pub mounts: Vec<String>,
    /// Who programs run as there (remoteUser).
    pub user: Option<String>,
    /// Run once, when the container is made.
    pub post_create: Option<String>,
    /// Run each time the window starts on it.
    pub post_start: Option<String>,
}

pub struct Container {
    /// The container's name (docker's), and the project's for showing.
    pub id: String,
    pub label: String,
    pub workspace: PathBuf,
    user: Option<String>,
    pub(crate) home: PathBuf,
    path: String,
    pub(crate) which: Mutex<HashMap<(String, Option<String>), Option<PathBuf>>>,
    /// Still being made: nothing runs there yet.
    pub(crate) offline: bool,
}

/// The container's name for a project folder.
pub fn container_name(workspace: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    workspace.hash(&mut h);
    let base: String = workspace.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(24).collect();
    format!("turbine-{base}-{:08x}", h.finish() as u32)
}

fn docker() -> Command {
    let mut c = Command::new("docker");
    c.stdin(Stdio::null());
    c
}

/// Run docker, its output lines told to `progress` as they come; an error
/// with its last words when it fails.
fn run_told(mut c: Command, progress: &dyn Fn(&str)) -> io::Result<()> {
    use std::io::BufRead;
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| io::Error::other(format!("docker: {e}")))?;
    let err = child.stderr.take();
    let tail: std::sync::Arc<Mutex<Vec<String>>> = Default::default();
    let t2 = tail.clone();
    let errs = std::thread::spawn(move || {
        if let Some(e) = err {
            for l in std::io::BufReader::new(e).lines().map_while(Result::ok) {
                let mut t = t2.lock().unwrap();
                t.push(l);
                if t.len() > 8 {
                    t.remove(0);
                }
            }
        }
    });
    if let Some(o) = child.stdout.take() {
        for l in std::io::BufReader::new(o).lines().map_while(Result::ok) {
            progress(&l);
        }
    }
    let _ = errs.join();
    let st = child.wait()?;
    let tail = tail.lock().unwrap();
    for l in tail.iter() {
        progress(l);
    }
    if st.success() { Ok(()) } else { Err(io::Error::other(tail.last().cloned().unwrap_or_else(|| format!("docker failed ({st})")))) }
}

fn inspect(id: &str, what: &str) -> Option<String> {
    let o = docker().args(["inspect", "-f", what, id]).output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

impl Container {
    /// A container not started yet (the window waits on it).
    pub fn offline(workspace: &Path, label: &str) -> Container {
        Container { id: container_name(workspace), label: label.to_string(), workspace: workspace.to_path_buf(), user: None, home: PathBuf::from("/"), path: String::new(), which: Mutex::default(), offline: true }
    }

    /// The project's container, up: found and started, else made from its
    /// image or Dockerfile (`rebuild`: made afresh). What docker says goes
    /// to `progress`.
    pub fn start(workspace: &Path, cfg: &DevContainer, rebuild: bool, progress: &dyn Fn(&str)) -> io::Result<Container> {
        let id = container_name(workspace);
        if docker().arg("version").stdout(Stdio::null()).stderr(Stdio::null()).status().map_or(true, |s| !s.success()) {
            return Err(io::Error::other("docker isn't running here (or you can't use it)"));
        }
        if rebuild {
            progress(&format!("Removing {id}…"));
            let _ = docker().args(["rm", "-f", &id]).output();
        }
        let mut made = false;
        match inspect(&id, "{{.State.Running}}").as_deref() {
            Some("true") => progress(&format!("{id} is running")),
            Some(_) => {
                progress(&format!("Starting {id}…"));
                run_told({
                    let mut c = docker();
                    c.args(["start", &id]);
                    c
                }, progress)?;
            }
            None => {
                let image = match (&cfg.image, &cfg.dockerfile) {
                    (_, Some(df)) => {
                        let tag = format!("{id}-image");
                        progress(&format!("Building {tag} from {}…", df.display()));
                        let mut c = docker();
                        c.args(["build", "-t", &tag, "-f"]).arg(df);
                        for (k, v) in &cfg.build_args {
                            c.arg("--build-arg").arg(format!("{k}={v}"));
                        }
                        c.arg(cfg.context.clone().unwrap_or_else(|| df.parent().unwrap_or(workspace).to_path_buf()));
                        run_told(c, progress)?;
                        tag
                    }
                    (Some(img), None) => {
                        if docker().args(["image", "inspect", img]).stdout(Stdio::null()).stderr(Stdio::null()).status().map_or(true, |s| !s.success()) {
                            progress(&format!("Pulling {img}…"));
                            run_told({
                                let mut c = docker();
                                c.args(["pull", img]);
                                c
                            }, progress)?;
                        }
                        img.clone()
                    }
                    (None, None) => return Err(io::Error::other("devcontainer.json gives no image or Dockerfile")),
                };
                progress(&format!("Making {id}…"));
                let ws = workspace.display().to_string();
                let mut c = docker();
                c.args(["run", "-d", "--name", &id, "--label", "turbine.workspace"]);
                c.arg("-v").arg(format!("{ws}:{ws}")).arg("-w").arg(&ws);
                // (The host's network: its ports are this machine's, as
                // forwarded ones would be; unless it says otherwise.)
                if !cfg.run_args.iter().any(|a| a.starts_with("--network") || a == "--net") {
                    c.args(["--network", "host"]);
                }
                for (k, v) in &cfg.env {
                    c.arg("-e").arg(format!("{k}={v}"));
                }
                for m in &cfg.mounts {
                    c.arg("--mount").arg(m);
                }
                c.args(&cfg.run_args);
                // (Kept running, whatever the image's own command is.)
                c.args(["--entrypoint", "sh", &image, "-c", "trap 'exit 0' TERM; while sleep 1000; do :; done"]);
                run_told(c, progress)?;
                made = true;
            }
        }
        let mut con = Container { id, label: if cfg.name.is_empty() { workspace.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { cfg.name.clone() }, workspace: workspace.to_path_buf(), user: cfg.user.clone(), home: PathBuf::from("/"), path: String::new(), which: Mutex::default(), offline: false };
        // Its home and login PATH.
        let probe = r#"printf '%s\n' "$HOME"; p=$("${SHELL:-sh}" -lc 'printf "%s" "$PATH"' 2>/dev/null </dev/null); case "$p" in /*) printf '%s\n' "$p";; *) printf '%s\n' "$PATH";; esac"#;
        let o = con.exec_cmd(None, &format!("exec sh -c {}", quote(probe)), false).output()?;
        let text = String::from_utf8_lossy(&o.stdout);
        let mut lines = text.lines();
        if let Some(h) = lines.next().filter(|h| h.starts_with('/')) {
            con.home = PathBuf::from(h.trim());
        }
        con.path = lines.next().unwrap_or("").trim().to_string();
        let hook = if made { cfg.post_create.clone() } else { None };
        for cmd in hook.into_iter().chain(cfg.post_start.clone()) {
            progress(&format!("Running {cmd}…"));
            run_told(con.exec_cmd(Some(workspace), &format!("exec sh -c {}", quote(&cmd)), false), progress)?;
        }
        Ok(con)
    }

    /// `docker exec` running `line` (for sh) there, in `cwd`.
    pub(crate) fn exec_cmd(&self, cwd: Option<&Path>, line: &str, tty: bool) -> Command {
        let mut c = Command::new("docker");
        c.arg("exec").arg(if tty { "-it" } else { "-i" });
        if let Some(u) = &self.user {
            c.args(["-u", u]);
        }
        if let Some(d) = cwd {
            c.arg("-w").arg(d);
        }
        c.arg(&self.id).args(["sh", "-c"]);
        let path = if self.path.is_empty() { String::new() } else { format!("PATH={}; export PATH; ", quote(&self.path)) };
        c.arg(format!("{path}{line}"));
        c.stdin(Stdio::null());
        c
    }

    /// A file only the container has (a library's source a server points
    /// to): read there.
    pub(crate) fn read_inside(&self, p: &Path) -> io::Result<Vec<u8>> {
        let o = self.exec_cmd(None, &format!("exec cat -- {}", quote(&p.to_string_lossy())), false).output()?;
        if o.status.success() { Ok(o.stdout) } else { Err(io::Error::new(io::ErrorKind::NotFound, format!("{}: not in the container either", p.display()))) }
    }

    /// Whether a path is the container's own (outside the project folder,
    /// which is this machine's, mounted).
    pub(crate) fn owns(&self, p: &Path) -> bool {
        !self.offline && !p.starts_with(&self.workspace)
    }

    /// What a path of the container's own is.
    pub(crate) fn meta_inside(&self, p: &Path, follow: bool) -> io::Result<crate::Meta> {
        let line = format!("exec stat {}-c '%F|%s|%Y|%f' -- {}", if follow { "-L " } else { "" }, quote(&p.to_string_lossy()));
        let o = self.exec_cmd(None, &line, false).output()?;
        if !o.status.success() {
            return Err(io::Error::new(io::ErrorKind::NotFound, format!("{}: not in the container", p.display())));
        }
        let t = String::from_utf8_lossy(&o.stdout);
        let f: Vec<&str> = t.trim().split('|').collect();
        let kind = f.first().copied().unwrap_or("");
        Ok(crate::Meta {
            is_dir: kind == "directory",
            is_file: kind.contains("regular"),
            is_symlink: kind == "symbolic link",
            len: f.get(1).and_then(|n| n.parse().ok()).unwrap_or(0),
            modified: f.get(2).and_then(|n| n.parse().ok()).map(|s| std::time::UNIX_EPOCH + std::time::Duration::from_secs(s)),
            mode: f.get(3).and_then(|n| u32::from_str_radix(n, 16).ok()),
        })
    }

    /// The argv for a terminal there.
    pub(crate) fn terminal_argv(&self, cwd: &Path, argv: &[String]) -> Vec<String> {
        let run = if argv.is_empty() { "if command -v bash >/dev/null 2>&1; then exec bash -l; else exec sh -l; fi".to_string() } else { format!("exec {}", argv.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ")) };
        let c = self.exec_cmd(Some(cwd), &run, true);
        std::iter::once(c.get_program()).chain(c.get_args()).map(|a| a.to_string_lossy().into_owned()).collect()
    }
}
