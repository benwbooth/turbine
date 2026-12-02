//! Dev Containers (VS Code's): a project with .devcontainer/devcontainer.json
//! reopened in its container (File > Reopen in Container, or
//! `devcontainer:///path/to/project`). Files stay this machine's (the
//! folder is mounted at the same path); programs, terminals, language
//! servers, tests and builds run in the container. Starting it (pulling,
//! building) goes on in the background, docker's words in Output.

use super::*;
use std::sync::mpsc::channel;
use turbine_host::container::DevContainer;

/// The project's devcontainer.json, if it has one.
pub(super) fn config_file(root: &Path) -> Option<PathBuf> {
    [root.join(".devcontainer/devcontainer.json"), root.join(".devcontainer.json")].into_iter().find(|p| p.is_file())
}

/// devcontainer.json read (JSON with comments): what Turbine follows of it,
/// and what it leaves out (said, not failed on).
pub(super) fn read_config(file: &Path, text: &str) -> Result<(DevContainer, Vec<String>), String> {
    let v: Value = serde_json::from_str(&turbine_services::dap::strip_jsonc(text)).map_err(|e| format!("{}: {e}", file.display()))?;
    let dir = file.parent().unwrap_or(Path::new("/"));
    let s = |k: &str| v[k].as_str().map(String::from);
    let strs = |x: &Value| -> Vec<String> { x.as_array().into_iter().flatten().filter_map(|a| a.as_str().map(String::from)).collect() };
    let pairs = |x: &Value| -> Vec<(String, String)> { x.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.as_str().map(String::from).unwrap_or_else(|| v.to_string()))).collect() };
    // (A command: a string for sh, or a list of words.)
    let command = |x: &Value| -> Option<String> {
        match x {
            Value::String(c) => Some(c.clone()),
            Value::Array(a) => Some(a.iter().filter_map(|w| w.as_str()).map(turbine_host::quote).collect::<Vec<_>>().join(" ")),
            Value::Object(o) => Some(o.values().filter_map(|c| c.as_str()).collect::<Vec<_>>().join(" && ")),
            _ => None,
        }
    };
    let build = &v["build"];
    let dockerfile = build["dockerfile"].as_str().or(v["dockerFile"].as_str()).map(|d| dir.join(d));
    let context = build["context"].as_str().or(v["context"].as_str()).map(|c| dir.join(c)).or_else(|| dockerfile.as_ref().map(|_| dir.to_path_buf()));
    let mounts = v["mounts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| match m {
            Value::String(s) => Some(s.clone()),
            Value::Object(o) => Some(o.iter().map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or(""))).collect::<Vec<_>>().join(",")),
            _ => None,
        })
        .collect();
    let mut env = pairs(&v["containerEnv"]);
    env.extend(pairs(&v["remoteEnv"]));
    let cfg = DevContainer {
        name: s("name").unwrap_or_default(),
        image: s("image"),
        dockerfile,
        context,
        build_args: pairs(&build["args"]),
        run_args: strs(&v["runArgs"]),
        env,
        mounts,
        user: s("remoteUser").or_else(|| s("containerUser")),
        post_create: command(&v["postCreateCommand"]).or_else(|| command(&v["onCreateCommand"])),
        post_start: command(&v["postStartCommand"]),
    };
    if cfg.image.is_none() && cfg.dockerfile.is_none() {
        return Err(if v["dockerComposeFile"].is_null() { "it gives no image or Dockerfile".into() } else { "Docker Compose dev containers aren't supported yet".into() });
    }
    let mut left_out = Vec::new();
    if v["features"].as_object().is_some_and(|f| !f.is_empty()) {
        left_out.push("features".to_string());
    }
    if !v["forwardPorts"].is_null() {
        left_out.push("forwardPorts (the container shares this machine's network)".to_string());
    }
    Ok((cfg, left_out))
}

/// A project's dev container, as Turbine reads it.
pub fn read_devcontainer(root: &Path) -> Result<DevContainer, String> {
    let file = config_file(root).ok_or_else(|| format!("{} has no .devcontainer/devcontainer.json", root.display()))?;
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    read_config(&file, &text).map(|(c, _)| c)
}

/// A starting point for a project without one.
const TEMPLATE: &str = r#"// The project's dev container (VS Code's format): Turbine's File > Reopen
// in Container opens the project in it. https://containers.dev
{
    "name": "{name}",
    "image": "mcr.microsoft.com/devcontainers/base:debian",
    // Or build your own: "build": { "dockerfile": "Dockerfile" },
    // "postCreateCommand": "sudo apt-get update && sudo apt-get install -y ripgrep",
    "remoteUser": "vscode"
}
"#;

impl Workbench {
    /// Start a dev container for a project (a window's argument), in the
    /// background; the window waits on it as on a host.
    pub(super) fn container_connect(&mut self, root: PathBuf, rebuild: bool, files: Vec<PathBuf>) {
        let label = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        turbine_host::set_current(turbine_host::Host::container_offline(&root, &label));
        let (tx, rx) = channel();
        let (ptx, prx) = channel();
        let r = root.clone();
        std::thread::spawn(move || {
            let res = (|| {
                let file = config_file(&r).ok_or_else(|| std::io::Error::other(format!("{} has no .devcontainer/devcontainer.json", r.display())))?;
                let text = std::fs::read_to_string(&file)?;
                let (cfg, left_out) = read_config(&file, &text).map_err(std::io::Error::other)?;
                if !left_out.is_empty() {
                    let _ = ptx.send(format!("(Not followed yet: {}.)", left_out.join(", ")));
                }
                let p = ptx.clone();
                turbine_host::Host::start_container(&r, &cfg, rebuild, &move |l| {
                    let _ = p.send(l.to_string());
                })
            })();
            let _ = tx.send(res);
        });
        self.remote.start_container(label.clone(), root, files, rx, prx);
        // (Its files are here already: the Explorer shows them now.)
        self.say(format!("Starting the dev container for {label}…"));
    }

    /// Docker's words while the container starts: in Output, the last in
    /// the status bar.
    pub(super) fn container_progress(&mut self, lines: Vec<String>) {
        if lines.is_empty() {
            return;
        }
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        self.append_output(&text);
        if let Some(l) = lines.last() {
            self.message = Some((format!("Dev container: {}", l.chars().take(100).collect::<String>()), Instant::now()));
        }
    }

    pub(super) fn devcontainer_command(&mut self, cmd: &str) -> bool {
        match cmd {
            "remote.reopen_in_container" => {
                let root = self.shell.explorer.root.clone();
                if !turbine_host::current().is_local() {
                    self.say("This window isn't on this machine: Reopen Locally first");
                } else if config_file(&root).is_some() {
                    self.open_window_with(vec![format!("devcontainer://{}", root.display())]);
                } else {
                    let d = Dialog::new("remote_devcontainer_add", "Reopen in Container")
                        .body(ui::label(&format!("{} has no dev container yet. Add .devcontainer/devcontainer.json (a Debian image to start from; change it to suit)?", root.display())).chars(60))
                        .buttons(vec![ui::button("add", "~A~dd and Open It", true), ui::button("cancel", "Cancel", false)]);
                    self.dialog = Some(d);
                }
            }
            "remote.rebuild_container" => match (&turbine_host::current(), self.remote.container_root()) {
                (turbine_host::Host::Container(_), Some(root)) => {
                    // (The servers there go with it; they start again in the new one.)
                    self.lsp.clear();
                    for w in &mut self.windows {
                        w.lsp_key = None;
                        w.lsp_sent = None;
                    }
                    self.container_connect(root, true, Vec::new());
                }
                _ => self.say("This window isn't in a dev container"),
            },
            "remote.reopen_locally" => {
                let root = self.shell.explorer.root.clone();
                self.open_window_with(vec![root.display().to_string()]);
            }
            _ => return false,
        }
        true
    }

    /// Add a dev container to the project and open it to edit.
    pub(super) fn devcontainer_add(&mut self) {
        let root = self.shell.explorer.root.clone();
        let f = root.join(".devcontainer/devcontainer.json");
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let r = std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, TEMPLATE.replace("{name}", &name)));
        match r {
            Ok(()) => {
                self.open_path(&f);
                self.say("Added .devcontainer/devcontainer.json: edit it, then File > Reopen in Container");
            }
            Err(e) => self.say(format!("Can't add it: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devcontainer_json_read() {
        let f = Path::new("/p/.devcontainer/devcontainer.json");
        let text = r#"{
            // a comment
            "name": "Dev",
            "build": {"dockerfile": "Dockerfile", "context": "..", "args": {"V": "1"}},
            "runArgs": ["--cap-add=SYS_PTRACE"],
            "containerEnv": {"A": "1"},
            "mounts": ["source=x,target=/x,type=volume", {"source": "y", "target": "/y", "type": "bind"}],
            "remoteUser": "dev",
            "postCreateCommand": ["make", "deps"],
            "features": {"ghcr.io/devcontainers/features/go:1": {}}
        }"#;
        let (c, left) = read_config(f, text).unwrap();
        assert_eq!(c.name, "Dev");
        assert_eq!(c.dockerfile, Some(PathBuf::from("/p/.devcontainer/Dockerfile")));
        assert_eq!(c.context, Some(PathBuf::from("/p/.devcontainer/..")));
        assert_eq!(c.build_args, [("V".to_string(), "1".to_string())]);
        assert_eq!(c.env, [("A".to_string(), "1".to_string())]);
        assert_eq!(c.mounts.len(), 2);
        assert!(c.mounts[1].contains("target=/y"));
        assert_eq!(c.user.as_deref(), Some("dev"));
        assert_eq!(c.post_create.as_deref(), Some("make deps"));
        assert_eq!(left, ["features"]);
        assert!(read_config(f, r#"{"name": "x"}"#).is_err());
        let (c, _) = read_config(f, r#"{"image": "debian:stable-slim"}"#).unwrap();
        assert_eq!(c.image.as_deref(), Some("debian:stable-slim"));
    }
}
