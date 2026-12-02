//! The agent run by a coding-agent CLI (Claude Code, Codex, Gemini CLI),
//! for when hearth's AI hub isn't there: the CLI gets Turbine's tools over
//! MCP (`turbine mcp` on this Turbine's automation socket) and nothing of
//! its own, so every step it takes is acted out on screen by the paced
//! driver; its words and steps go to the AI Chat log. Commands it types into
//! a terminal wait for the person's Allow, as with any agent on the socket.
//!
//! Also: AI > Model Servers (your own OpenAI-compatible servers).

use super::*;
use turbine_services::cli_agent::{AgentSetup, CliEvent, CliRun, Spec};

pub(super) struct CliAgentRun {
    run: CliRun,
    /// Its words are being written to the log (a step ends the paragraph).
    talking: bool,
}

/// A tool call as the log shows it (`▶ menu "File/New"`).
pub(super) fn shown_call(name: &str, args: &Value) -> String {
    let shown = match name {
        "look" | "read" => String::new(),
        _ => args.as_object().map(|o| o.values().map(|v| v.as_str().map(|s| format!("{s:?}")).unwrap_or_else(|| v.to_string())).collect::<Vec<_>>().join(" ")).unwrap_or_default(),
    };
    format!("▶ {name} {shown}\n")
}

/// Words folded into lines of at most `width` columns (dialog labels draw
/// one line per \n).
pub(super) fn wrap(text: &str, width: usize) -> String {
    let mut out = String::new();
    let mut line = String::new();
    for w in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + w.chars().count() > width {
            out.push_str(&line);
            out.push('\n');
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(w);
    }
    out + &line
}

impl Workbench {
    /// Start a CLI agent on the task. False when it can't (said why).
    pub(super) fn start_cli_agent(&mut self, model: &ai::Model, task: &str) -> bool {
        let Some(kind) = model.cli() else { return false };
        let Some(sock) = self.socket_path.clone() else {
            self.append_chat(&format!("\n*({} needs Turbine's automation socket, which is off (--no-automation))*\n", kind.label()));
            return true;
        };
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "turbine".into());
        let cwd = self.project_root();
        let scratch = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(format!("turbine-agent-{}", std::process::id()));
        let spec = Spec {
            kind,
            bin: PathBuf::from(&model.base),
            model: model.cli_model(),
            prompt: task.to_string(),
            agent: Some(AgentSetup { system: AGENT_PROMPT.to_string(), mcp: vec![exe, "mcp".into(), "--socket".into(), sock.display().to_string()] }),
            cwd,
            scratch,
        };
        self.append_chat(&format!("\n## Agent task\n\n{task}\n\n*({} is working; AI > Stop Agent, or Esc while it moves, stops it)*\n\n", model.label));
        self.driver.agent_name = format!("Agent ({})", kind.label());
        self.cli_agent = Some(CliAgentRun { run: CliRun::start(spec), talking: false });
        true
    }

    /// Stop the CLI agent (its process ends). True when one ran.
    pub(super) fn stop_cli_agent(&mut self, why: &str) -> bool {
        let Some(r) = self.cli_agent.take() else { return false };
        r.run.stop();
        self.driver.agent_name = "Agent".into();
        self.append_chat(&format!("\n*(Agent stopped: {why})*\n"));
        true
    }

    /// Each tick: what the CLI agent said and did, to the log.
    pub(super) fn cli_agent_tick(&mut self) {
        let Some(r) = &self.cli_agent else { return };
        let events = r.run.poll();
        for e in events {
            let Some(r) = &mut self.cli_agent else { return };
            match e {
                CliEvent::Text(t) => {
                    r.talking = true;
                    self.append_chat(&t);
                }
                CliEvent::Thinking(_) => {}
                CliEvent::Tool { name, args } => {
                    let gap = if std::mem::take(&mut r.talking) { "\n\n" } else { "" };
                    self.append_chat(&format!("{gap}{}", shown_call(&name, &args)));
                }
                CliEvent::ToolDone { ok, text } => {
                    let short = if ok { "ok".to_string() } else { text.lines().next().unwrap_or("failed").chars().take(200).collect() };
                    self.append_chat(&format!("   → {short}\n"));
                }
                CliEvent::Finished { error } => {
                    self.cli_agent = None;
                    self.driver.agent_name = "Agent".into();
                    self.append_chat(&match error {
                        None => "\n\n*(Agent finished)*\n".to_string(),
                        Some(e) => format!("\n\n*(Agent stopped: {e})*\n"),
                    });
                    return;
                }
            }
        }
    }

    /// An agent on the automation socket (`agent` names it) about to run a
    /// command in a terminal: hold it for the person's Allow. True when held.
    pub(super) fn hold_socket_command(&mut self, name: &str, cmd: &Value, reply: &Sender<Value>) -> bool {
        let Some(who) = cmd["agent"].as_str() else { return false };
        if std::mem::take(&mut self.socket_allow_once) || self.socket_terminal_ok.contains(who) {
            return false;
        }
        let in_terminal = self.windows.last().is_some_and(|w| w.term.is_some());
        let runs = match name {
            "type" => cmd["text"].as_str().is_some_and(|t| t.contains('\n')),
            "key" => cmd["key"].as_str().is_some_and(|k| k.eq_ignore_ascii_case("enter")),
            _ => false,
        };
        if !in_terminal || !runs {
            return false;
        }
        // (One question at a time: an older one is a no.)
        if let Some((_, _, old)) = self.socket_approving.take() {
            let _ = old.send(json!({"ok": false, "error": "The person said no: don't run that."}));
        }
        let what = cmd["text"].as_str().unwrap_or("Enter").trim().to_string();
        self.socket_approving = Some((who.to_string(), cmd.clone(), reply.clone()));
        let d = Dialog::new("sock_approve", "Agent wants to run a command")
            .body(ui::col(vec![ui::label(&format!("{who}, in the terminal:")), ui::label(&format!("  {what}"))]))
            .buttons(vec![ui::button("allow", "~A~llow", true), ui::button("always", "Allow A~l~ways", false), ui::button("deny", "~D~eny", false)]);
        self.dialog = Some(d);
        true
    }

    /// The Allow question's answer. True when it was its.
    pub(super) fn socket_approve_answer(&mut self, kind: &str, b: &str) -> bool {
        if kind != "sock_approve" {
            return false;
        }
        let Some((who, cmd, reply)) = self.socket_approving.take() else { return true };
        match b {
            "allow" | "always" => {
                if b == "always" {
                    self.socket_terminal_ok.insert(who);
                }
                self.socket_allow_once = true;
                self.request(cmd, reply);
            }
            _ => {
                let _ = reply.send(json!({"ok": false, "error": "The person said no: don't run that."}));
                self.append_chat("   → denied\n");
            }
        }
        true
    }

    // ---- AI > Model Servers ----

    pub(super) fn ai_servers_dialog(&mut self) {
        let mut items: Vec<String> = self.ai_servers.iter().map(|s| format!("{}  {}{}", if s.name.is_empty() { &s.url } else { &s.name }, s.url, if s.model.is_empty() { String::new() } else { format!("  ({})", s.model) })).collect();
        if items.is_empty() {
            items.push("(none yet: Add one)".into());
        }
        let d = Dialog::new("ai_servers", "AI Model Servers")
            .body(ui::col(vec![
                ui::label(&wrap("Your own OpenAI-compatible servers (Ollama or LM Studio on another computer, vLLM, llama.cpp, a cloud API). Their models join AI > Models, with or without hearth's AI hub.", 60)),
                ui::list("servers", items, 0),
            ]))
            .buttons(vec![ui::button("add", "~A~dd...", true), ui::button("remove", "~R~emove", false), ui::button("cancel", "Close", false)]);
        self.dialog = Some(d);
    }

    fn ai_server_add_dialog(&mut self) {
        let d = Dialog::new("ai_server_add", "Add a Model Server")
            .body(ui::col(vec![
                ui::input("name", "~N~ame:", "").chars(50),
                ui::input("url", "~A~ddress:", "http://").chars(50),
                ui::input("key", "API ~k~ey:", "").chars(50),
                ui::input("model", "~M~odel:", "").chars(50),
                ui::label(&wrap("Address: where its API is (http://gpu-box:11434 for Ollama, …:1234 for LM Studio; /v1 is added). Key: only if it wants one. Model: empty for every model it lists.", 56)),
            ]))
            .buttons(vec![ui::button("ok", "A~d~d", true), ui::button("cancel", "Cancel", false)]);
        self.dialog = Some(d);
    }

    /// The Model Servers dialogs' answers. True when it was theirs.
    pub(super) fn ai_servers_answer(&mut self, d: &Dialog, b: &str) -> bool {
        match (d.kind.as_str(), b) {
            ("ai_servers", "add") => self.ai_server_add_dialog(),
            ("ai_servers", "remove") => {
                if let Some(i) = d.selected_index("servers").filter(|i| *i < self.ai_servers.len()) {
                    let s = self.ai_servers.remove(i);
                    self.ai_servers_changed();
                    self.say(format!("Model server {} removed", if s.name.is_empty() { s.url } else { s.name }));
                }
                self.ai_servers_dialog();
            }
            ("ai_servers", _) => {}
            ("ai_server_add", "ok") => {
                let v = json!({"name": d.value("name"), "url": d.value("url"), "key": d.value("key"), "model": d.value("model")});
                match ai::Server::from_json(&v).filter(|s| s.url != "http://" && s.url.contains("://")) {
                    Some(s) => {
                        let shown = if s.name.is_empty() { s.url.clone() } else { s.name.clone() };
                        self.ai_servers.retain(|o| o.url != s.url || o.model != s.model);
                        self.ai_servers.push(s);
                        self.ai_servers_changed();
                        self.say(format!("Model server {shown} added: its models are in AI > Models once it answers"));
                    }
                    None => self.say("A model server needs an address (http://host:port)"),
                }
                self.ai_servers_dialog();
            }
            ("ai_server_add", _) => self.ai_servers_dialog(),
            _ => return false,
        }
        true
    }

    fn ai_servers_changed(&mut self) {
        self.save_look();
        if let Some(a) = &mut self.ai {
            a.servers = self.ai_servers.clone();
            a.refresh();
        }
    }

    pub(super) fn ai_servers_json(&self) -> Value {
        Value::Array(self.ai_servers.iter().map(ai::Server::to_json).collect())
    }

    pub(super) fn apply_ai_servers_json(&mut self, v: &Value) {
        if let Some(a) = v["ai_servers"].as_array() {
            self.ai_servers = a.iter().filter_map(ai::Server::from_json).collect();
        }
    }
}
