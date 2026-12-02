//! Coding-agent CLIs (Claude Code, Codex, Gemini CLI) as Turbine's AI when
//! hearth's AI hub isn't there: signed in with the person's own account, no
//! API key needed.
//!
//! Two uses:
//!
//! - **Agent**: the CLI runs the whole task itself, with Turbine's tools
//!   from `turbine mcp` (look, menu, click, type, key, read, wait...) and
//!   none of its own, so everything it does happens on screen through the
//!   same paced driver a person watches. Its words and tool calls come back
//!   as [`CliEvent`]s for the AI Chat log.
//! - **Chat**: one answer, no tools (`--tools ""`, a read-only sandbox, plan
//!   mode), the conversation folded into one prompt.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliKind {
    Claude,
    Codex,
    Gemini,
}

impl CliKind {
    pub const ALL: [CliKind; 3] = [CliKind::Claude, CliKind::Codex, CliKind::Gemini];

    pub fn bin(self) -> &'static str {
        match self {
            CliKind::Claude => "claude",
            CliKind::Codex => "codex",
            CliKind::Gemini => "gemini",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CliKind::Claude => "Claude Code",
            CliKind::Codex => "Codex",
            CliKind::Gemini => "Gemini CLI",
        }
    }

    /// The provider id models carry ("cli:claude").
    pub fn provider(self) -> String {
        format!("cli:{}", self.bin())
    }

    pub fn from_provider(p: &str) -> Option<CliKind> {
        let b = p.strip_prefix("cli:")?;
        CliKind::ALL.into_iter().find(|k| k.bin() == b)
    }

    /// The models worth offering ("" = the CLI's own default).
    pub fn models(self) -> &'static [&'static str] {
        match self {
            CliKind::Claude => &["", "opus", "sonnet", "haiku"],
            CliKind::Codex => &[""],
            CliKind::Gemini => &["", "gemini-2.5-pro", "gemini-2.5-flash"],
        }
    }
}

/// A program on PATH.
pub fn which(bin: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(bin)).find(|p| p.is_file())
}

/// What one run is.
#[derive(Clone, Debug)]
pub struct Spec {
    pub kind: CliKind,
    pub bin: PathBuf,
    /// "" for the CLI's default.
    pub model: String,
    /// The task (agent) or the whole conversation (chat).
    pub prompt: String,
    /// Agent: Turbine's own instructions, and the command that serves its
    /// tools over MCP (`turbine mcp --socket …`). None: a plain chat.
    pub agent: Option<AgentSetup>,
    pub cwd: PathBuf,
    /// Where a run may write its config (Gemini's settings file).
    pub scratch: PathBuf,
    /// The conversation to go on with (its session id, from an earlier
    /// run's CliEvent::Session): it remembers what was said and done.
    pub resume: Option<String>,
    /// How hard it thinks (the chat's Think picker: "low", "medium",
    /// "high"; "off" or None: its own default).
    pub effort: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AgentSetup {
    pub system: String,
    pub mcp: Vec<String>,
}

/// The command line and environment for a run (no process yet: tests read it).
pub fn command(spec: &Spec) -> (Vec<String>, Vec<(String, String)>) {
    let mut v = vec![spec.bin.display().to_string()];
    let mut env = Vec::new();
    let model = spec.model.trim();
    let mcp = spec.agent.as_ref().map(|a| json!({"command": a.mcp[0], "args": a.mcp[1..]}));
    match spec.kind {
        CliKind::Claude => {
            v.extend(["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--strict-mcp-config"].map(String::from));
            // (No tools of its own: no shell, no file edits; Turbine's only.)
            v.extend(["--tools".into(), String::new()]);
            if let (Some(a), Some(m)) = (&spec.agent, &mcp) {
                v.extend(["--mcp-config".into(), json!({"mcpServers": {"turbine": m}}).to_string()]);
                v.extend(["--allowedTools".into(), "mcp__turbine".into()]);
                v.extend(["--append-system-prompt".into(), a.system.clone()]);
            }
            if !model.is_empty() {
                v.extend(["--model".into(), model.into()]);
            }
            if let Some(id) = &spec.resume {
                v.extend(["--resume".into(), id.clone()]);
            }
            if let Some(e) = spec.effort.as_deref().filter(|e| *e != "off") {
                v.extend(["--effort".into(), e.into()]);
            }
            v.push(spec.prompt.clone());
        }
        CliKind::Codex => {
            v.extend(["exec", "--json", "--skip-git-repo-check", "--sandbox", "read-only"].map(String::from));
            // (Its own shell and helpers off: Turbine's tools only.)
            for f in ["shell_tool", "unified_exec", "multi_agent", "apps", "plugins", "browser_use", "computer_use"] {
                v.extend(["-c".into(), format!("features.{f}=false")]);
            }
            if let Some(a) = &spec.agent {
                v.extend(["-c".into(), format!("mcp_servers.turbine.command={}", toml_str(&a.mcp[0]))]);
                let args: Vec<String> = a.mcp[1..].iter().map(|s| toml_str(s)).collect();
                v.extend(["-c".into(), format!("mcp_servers.turbine.args=[{}]", args.join(","))]);
                v.extend(["-c".into(), "mcp_servers.turbine.default_tools_approval_mode=\"approve\"".into()]);
                v.extend(["-c".into(), "approval_policy=\"never\"".into()]);
            }
            if !model.is_empty() {
                v.extend(["-m".into(), model.into()]);
            }
            if let Some(e) = spec.effort.as_deref() {
                let e = if e == "off" { "minimal" } else { e };
                v.extend(["-c".into(), format!("model_reasoning_effort={}", toml_str(e))]);
            }
            // (Going on: its instructions were in the first message.)
            match &spec.resume {
                Some(id) => v.extend(["resume".into(), id.clone(), spec.prompt.clone()]),
                None => v.push(with_system(spec)),
            }
        }
        CliKind::Gemini => {
            v.extend(["-o", "stream-json"].map(String::from));
            if let Some(m) = &mcp {
                // Its MCP servers come from settings: a system settings file
                // of this run's own, the server trusted (no confirmations),
                // its own shell and file writing excluded.
                let file = spec.scratch.join("gemini-settings.json");
                let mut m = m.clone();
                m["trust"] = json!(true);
                let settings = json!({
                    "mcpServers": {"turbine": m},
                    "tools": {"exclude": ["run_shell_command", "write_file", "replace", "web_fetch", "google_web_search"]},
                });
                let _ = std::fs::create_dir_all(&spec.scratch);
                let _ = std::fs::write(&file, settings.to_string());
                env.push(("GEMINI_CLI_SYSTEM_SETTINGS_PATH".into(), file.display().to_string()));
                v.extend(["--allowed-mcp-server-names".into(), "turbine".into()]);
            } else {
                v.extend(["--approval-mode".into(), "plan".into()]);
            }
            if !model.is_empty() {
                v.extend(["-m".into(), model.into()]);
            }
            match &spec.resume {
                Some(_) => v.extend(["--resume".into(), "latest".into(), "-p".into(), spec.prompt.clone()]),
                None => v.extend(["-p".into(), with_system(spec)]),
            }
        }
    }
    (v, env)
}

/// The prompt with Turbine's instructions ahead of it (CLIs with no
/// system-prompt option).
fn with_system(spec: &Spec) -> String {
    match &spec.agent {
        Some(a) => format!("{}\n\nUse only the turbine tools (they work the editor the person is watching).\n\nTask: {}", a.system, spec.prompt),
        None => spec.prompt.clone(),
    }
}

fn toml_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// Variables that make Claude Code use something other than your account.
pub const CLAUDE_NOT_ACCOUNT: [&str; 6] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL", "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX", "CLAUDE_CODE_USE_FOUNDRY"];

#[derive(Debug, Clone, PartialEq)]
pub enum CliEvent {
    /// Words for the person (streamed: parts of one answer).
    Text(String),
    /// Its thinking, where it shows it.
    Thinking(String),
    /// It called one of Turbine's tools (the tool's own name, no prefix).
    Tool { name: String, args: Value },
    /// A tool's answer came back.
    ToolDone { ok: bool, text: String },
    /// The conversation's id, to go on with it next time (Spec::resume).
    Session(String),
    /// It finished (an error when it failed).
    Finished { error: Option<String> },
}

/// Turbine's name for a CLI's tool name (mcp__turbine__look, turbine.look,
/// mcp_turbine_look, look).
fn tool_name(n: &str) -> String {
    for p in ["mcp__turbine__", "turbine__", "mcp_turbine_", "turbine."] {
        if let Some(r) = n.strip_prefix(p) {
            return r.to_string();
        }
    }
    n.to_string()
}

/// What one line of the CLI's JSON output says. `streamed`: Claude's text
/// already arrived in parts (its whole message repeats it).
pub fn parse_line(kind: CliKind, line: &str, streamed: &mut bool) -> Vec<CliEvent> {
    let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return Vec::new() };
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let mut out = Vec::new();
    match kind {
        CliKind::Claude => match v["type"].as_str().unwrap_or("") {
            // (Signed in with your account: "none". Anything else is a key.)
            "system" if v["subtype"] == "init" => {
                if let Some(id) = v["session_id"].as_str() {
                    out.push(CliEvent::Session(id.to_string()));
                }
                // (Turbine's tools not there: say so, not leave it to guess.)
                for m in v["mcp_servers"].as_array().into_iter().flatten() {
                    if m["name"] == "turbine" && m["status"] != "connected" {
                        out.push(CliEvent::Text(format!("*(Turbine's IDE tools didn't start for it: {})*\n\n", m["status"].as_str().unwrap_or("failed"))));
                    }
                }
                if let Some(src) = v["apiKeySource"].as_str().filter(|s| *s != "none") {
                    out.push(CliEvent::Text(format!("*(Claude Code is using an API key from {src}, not your account: run `claude` and /login)*\n\n")));
                }
            }
            "stream_event" => {
                let d = &v["event"]["delta"];
                match d["type"].as_str() {
                    Some("text_delta") => {
                        *streamed = true;
                        out.push(CliEvent::Text(s(&d["text"])));
                    }
                    Some("thinking_delta") => out.push(CliEvent::Thinking(s(&d["thinking"]))),
                    _ => {}
                }
                if v["event"]["type"] == "message_start" {
                    *streamed = false;
                }
            }
            "assistant" => {
                for c in v["message"]["content"].as_array().into_iter().flatten() {
                    match c["type"].as_str() {
                        Some("text") if !*streamed => out.push(CliEvent::Text(s(&c["text"]))),
                        Some("tool_use") => out.push(CliEvent::Tool { name: tool_name(c["name"].as_str().unwrap_or("")), args: c["input"].clone() }),
                        _ => {}
                    }
                }
            }
            "user" => {
                for c in v["message"]["content"].as_array().into_iter().flatten() {
                    if c["type"] == "tool_result" {
                        let text = match &c["content"] {
                            Value::String(t) => t.clone(),
                            Value::Array(a) => a.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"),
                            _ => String::new(),
                        };
                        out.push(CliEvent::ToolDone { ok: c["is_error"] != true, text });
                    }
                }
            }
            "result" => {
                let err = v["is_error"] == true || v["subtype"].as_str().is_some_and(|t| t != "success");
                out.push(CliEvent::Finished { error: err.then(|| v["result"].as_str().or(v["subtype"].as_str()).unwrap_or("failed").to_string()) });
            }
            _ => {}
        },
        CliKind::Codex => {
            let item = &v["item"];
            match (v["type"].as_str().unwrap_or(""), item["type"].as_str().unwrap_or("")) {
                ("thread.started", _) => out.push(CliEvent::Session(s(&v["thread_id"]))),
                ("item.completed", "agent_message") => out.push(CliEvent::Text(format!("{}\n", s(&item["text"])))),
                ("item.completed", "reasoning") => out.push(CliEvent::Thinking(format!("{}\n", s(&item["text"])))),
                ("item.started", "mcp_tool_call") => out.push(CliEvent::Tool { name: tool_name(item["tool"].as_str().unwrap_or("")), args: item["arguments"].clone() }),
                ("item.completed", "mcp_tool_call") => {
                    let r = &item["result"];
                    let text = r["content"].as_array().map(|a| a.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n")).unwrap_or_else(|| s(&item["error"]["message"]));
                    out.push(CliEvent::ToolDone { ok: item["status"] != "failed" && item["error"].is_null(), text });
                }
                ("turn.completed", _) => out.push(CliEvent::Finished { error: None }),
                ("turn.failed", _) => out.push(CliEvent::Finished { error: Some(s(&v["error"]["message"])) }),
                ("error", _) => out.push(CliEvent::Finished { error: Some(s(&v["message"])) }),
                _ => {}
            }
        }
        CliKind::Gemini => match v["type"].as_str().unwrap_or("") {
            "init" => out.push(CliEvent::Session("latest".into())),
            "message" if v["role"] == "assistant" => out.push(CliEvent::Text(s(&v["content"]))),
            "tool_use" => out.push(CliEvent::Tool { name: tool_name(v["tool_name"].as_str().unwrap_or("")), args: v["parameters"].clone() }),
            "tool_result" => out.push(CliEvent::ToolDone { ok: v["status"] != "error", text: v["output"].as_str().map(str::to_string).unwrap_or_else(|| s(&v["error"]["message"])) }),
            "error" => out.push(CliEvent::Text(format!("\n{}\n", s(&v["message"])))),
            "result" => {
                let err = v["status"] == "error";
                out.push(CliEvent::Finished { error: err.then(|| s(&v["error"]["message"])) });
            }
            _ => {}
        },
    }
    out.retain(|e| !matches!(e, CliEvent::Text(t) | CliEvent::Thinking(t) if t.is_empty()));
    out
}

/// A running CLI. Dropping it (or [`CliRun::stop`]) ends the process.
pub struct CliRun {
    pub rx: Receiver<CliEvent>,
    child: Arc<Mutex<Option<Child>>>,
}

impl CliRun {
    /// Start it on a thread (starting a process may be slow): events follow.
    pub fn start(spec: Spec) -> CliRun {
        let (tx, rx) = mpsc::channel();
        let child = Arc::new(Mutex::new(None));
        let c = child.clone();
        std::thread::spawn(move || run(spec, tx, c));
        CliRun { rx, child }
    }

    pub fn poll(&self) -> Vec<CliEvent> {
        self.rx.try_iter().collect()
    }

    pub fn stop(&self) {
        if let Some(mut c) = self.child.lock().unwrap().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for CliRun {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(spec: Spec, tx: Sender<CliEvent>, slot: Arc<Mutex<Option<Child>>>) {
    let (argv, env) = command(&spec);
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]).envs(env).current_dir(existing(&spec.cwd)).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // (Your own account, as signed in with `claude`: not an API key or a
    // proxy a shell happened to set.)
    if spec.kind == CliKind::Claude {
        for v in CLAUDE_NOT_ACCOUNT {
            cmd.env_remove(v);
        }
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(CliEvent::Finished { error: Some(format!("can't start {}: {e}", spec.kind.label())) });
            return;
        }
    };
    let out = child.stdout.take().unwrap();
    let err = child.stderr.take().unwrap();
    *slot.lock().unwrap() = Some(child);
    // (Its complaints, for when it fails without saying why on stdout.)
    let errs = std::thread::spawn(move || {
        let mut s = String::new();
        for l in BufReader::new(err).lines().map_while(Result::ok) {
            if s.len() < 4000 {
                s.push_str(&l);
                s.push('\n');
            }
        }
        s
    });
    let mut finished = false;
    let mut streamed = false;
    for line in BufReader::new(out).lines().map_while(Result::ok) {
        for e in parse_line(spec.kind, &line, &mut streamed) {
            finished |= matches!(e, CliEvent::Finished { .. });
            if tx.send(e).is_err() {
                return;
            }
        }
    }
    let status = slot.lock().unwrap().take().map(|mut c| c.wait());
    let stderr = errs.join().unwrap_or_default();
    if !finished {
        let error = match status {
            // (Stopped: its process was taken and killed.)
            None => None,
            Some(Ok(s)) if s.success() => None,
            _ => Some(last_lines(&stderr).unwrap_or_else(|| format!("{} stopped", spec.kind.label()))),
        };
        let _ = tx.send(CliEvent::Finished { error });
    }
}

fn existing(p: &Path) -> PathBuf {
    if p.is_dir() { p.to_path_buf() } else { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into()) }
}

fn last_lines(s: &str) -> Option<String> {
    let lines: Vec<&str> = s.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    (!lines.is_empty()).then(|| lines[lines.len().saturating_sub(3)..].join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(kind: CliKind, agent: bool) -> Spec {
        Spec {
            kind,
            bin: PathBuf::from(format!("/bin/{}", kind.bin())),
            model: String::new(),
            prompt: "do it".into(),
            agent: agent.then(|| AgentSetup { system: "SYS".into(), mcp: vec!["/bin/turbine".into(), "mcp".into(), "--socket".into(), "/run/t.sock".into()] }),
            cwd: "/".into(),
            scratch: std::env::temp_dir().join("turbine-cli-agent-test"),
            resume: None,
            effort: None,
        }
    }

    #[test]
    fn command_lines() {
        let (c, _) = command(&spec(CliKind::Claude, true));
        assert!(c.windows(2).any(|w| w[0] == "--tools" && w[1].is_empty()));
        assert!(c.windows(2).any(|w| w[0] == "--allowedTools" && w[1] == "mcp__turbine"));
        let cfg = &c[c.iter().position(|a| a == "--mcp-config").unwrap() + 1];
        assert_eq!(serde_json::from_str::<Value>(cfg).unwrap()["mcpServers"]["turbine"]["args"][1], "--socket");
        assert_eq!(c.last().unwrap(), "do it");
        let (c, _) = command(&spec(CliKind::Claude, false));
        assert!(!c.iter().any(|a| a == "--mcp-config"));
        let (c, _) = command(&spec(CliKind::Codex, true));
        assert!(c.iter().any(|a| a == "mcp_servers.turbine.args=[\"mcp\",\"--socket\",\"/run/t.sock\"]"));
        assert!(c.iter().any(|a| a == "features.shell_tool=false"));
        assert!(c.last().unwrap().starts_with("SYS"));
        let (c, env) = command(&spec(CliKind::Gemini, true));
        assert_eq!(env[0].0, "GEMINI_CLI_SYSTEM_SETTINGS_PATH");
        let s: Value = serde_json::from_str(&std::fs::read_to_string(&env[0].1).unwrap()).unwrap();
        assert_eq!(s["mcpServers"]["turbine"]["trust"], true);
        assert!(c.iter().any(|a| a == "--allowed-mcp-server-names"));
    }

    #[test]
    fn claude_stream() {
        let mut st = false;
        let p = |l: &str, st: &mut bool| parse_line(CliKind::Claude, l, st);
        assert!(p(r#"{"type":"system","subtype":"init","apiKeySource":"none"}"#, &mut st).is_empty());
        assert!(matches!(&p(r#"{"type":"system","subtype":"init","apiKeySource":"ANTHROPIC_API_KEY"}"#, &mut st)[0], CliEvent::Text(t) if t.contains("not your account")));
        assert!(p(r#"{"type":"stream_event","event":{"type":"message_start"}}"#, &mut st).is_empty());
        assert_eq!(p(r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hi"}}}"#, &mut st), [CliEvent::Text("Hi".into())]);
        // (The whole message repeats the text: only its tool call counts.)
        let whole = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Hi"},{"type":"tool_use","name":"mcp__turbine__menu","input":{"path":"File/New"}}]}}"#;
        assert_eq!(p(whole, &mut st), [CliEvent::Tool { name: "menu".into(), args: json!({"path": "File/New"}) }]);
        let mut fresh = false;
        assert_eq!(p(whole, &mut fresh)[0], CliEvent::Text("Hi".into()));
        assert_eq!(
            p(r#"{"type":"user","message":{"content":[{"type":"tool_result","content":[{"type":"text","text":"ok"}]}]}}"#, &mut st),
            [CliEvent::ToolDone { ok: true, text: "ok".into() }]
        );
        assert_eq!(p(r#"{"type":"result","subtype":"success","is_error":false,"result":"Done"}"#, &mut st), [CliEvent::Finished { error: None }]);
    }

    #[test]
    fn codex_and_gemini_streams() {
        let mut st = false;
        let c = |l: &str| parse_line(CliKind::Codex, l, &mut false);
        assert_eq!(c(r#"{"type":"item.completed","item":{"type":"agent_message","text":"Hi"}}"#), [CliEvent::Text("Hi\n".into())]);
        assert_eq!(
            c(r#"{"type":"item.started","item":{"type":"mcp_tool_call","server":"turbine","tool":"look","arguments":{}}}"#),
            [CliEvent::Tool { name: "look".into(), args: json!({}) }]
        );
        assert_eq!(c(r#"{"type":"turn.completed","usage":{}}"#), [CliEvent::Finished { error: None }]);
        let g = |l: &str, st: &mut bool| parse_line(CliKind::Gemini, l, st);
        assert_eq!(g(r#"{"type":"message","role":"assistant","content":"Hi","delta":true}"#, &mut st), [CliEvent::Text("Hi".into())]);
        assert!(g(r#"{"type":"message","role":"user","content":"task"}"#, &mut st).is_empty());
        assert_eq!(
            g(r#"{"type":"tool_use","tool_name":"mcp_turbine_type","tool_id":"1","parameters":{"text":"x"}}"#, &mut st),
            [CliEvent::Tool { name: "type".into(), args: json!({"text": "x"}) }]
        );
        assert_eq!(g(r#"{"type":"result","status":"success"}"#, &mut st), [CliEvent::Finished { error: None }]);
    }
}
