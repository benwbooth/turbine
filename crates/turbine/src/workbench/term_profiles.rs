//! Terminal profiles (VS Code's): the shells found on this machine (from
//! /etc/shells and PATH) and your own (a name, a command, a folder), kept
//! with the settings (look.json). New Terminal starts the default profile
//! (your login shell until you pick one); the panel's ▾ and Terminal >
//! New Terminal With Profile start any; Select Default Profile picks the
//! default; Create Terminal Profile adds one; Delete Terminal Profile
//! takes one away.
//!
//! A shell you open closes when it exits (`exit`, Ctrl+D) without an
//! error, as VS Code's does; a task's, a build's or a program's terminal
//! stays, so its output can be read (Enter starts it again).

use super::*;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Profile {
    pub name: String,
    /// The program, and its arguments.
    pub path: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    /// The folder it starts in (empty: the project's).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cwd: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env: Vec<(String, String)>,
}

impl Profile {
    /// A shell started as one (no arguments but a login flag): Turbine's
    /// shell integration (command marks) applies.
    fn is_plain_shell(&self) -> bool {
        self.args.iter().all(|a| a == "-l" || a == "--login" || a == "-i")
    }
}

#[derive(Default)]
pub(super) struct TermProfiles {
    pub user: Vec<Profile>,
    /// The default's name (None: the login shell).
    pub default: Option<String>,
    /// Shells found here, looked for in the background.
    found: Arc<OnceLock<Vec<Profile>>>,
    looking: bool,
    /// Terminals that close when their program exits without an error.
    pub close_on_exit: HashMap<u32, Instant>,
}

/// Shells worth offering, looked for on PATH as well as in /etc/shells.
const SHELLS: &[&str] = &["bash", "zsh", "fish", "nu", "bensh", "tessh", "pwsh", "xonsh", "elvish", "ksh", "dash", "sh"];

/// The shells on this machine, one per name, in SHELLS' order.
fn detect() -> Vec<Profile> {
    let mut paths: Vec<PathBuf> = std::fs::read_to_string("/etc/shells")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with('/'))
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect();
    if let Some(path) = std::env::var_os("PATH") {
        for name in SHELLS {
            if let Some(p) = std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file()) {
                paths.push(p);
            }
        }
    }
    let mut out: Vec<Profile> = Vec::new();
    for name in SHELLS {
        if let Some(p) = paths.iter().find(|p| p.file_name().is_some_and(|n| n == *name)) {
            out.push(Profile { name: name.to_string(), path: p.display().to_string(), ..Default::default() });
        }
    }
    out
}

/// A command line split into words (quotes and backslashes as sh has them).
pub(super) fn split_words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut any = false;
    let mut q: Option<char> = None;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match (q, c) {
            (Some(x), c) if c == x => q = None,
            (Some('"'), '\\') | (None, '\\') => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
                any = true;
            }
            (Some(_), c) => cur.push(c),
            (None, '\'' | '"') => {
                q = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if any || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            (None, c) => cur.push(c),
        }
    }
    if any || !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl Workbench {
    /// Look for the shells here (once, off the UI thread).
    pub(super) fn term_profiles_look(&mut self) {
        if self.term_profiles.looking {
            return;
        }
        self.term_profiles.looking = true;
        let found = self.term_profiles.found.clone();
        std::thread::spawn(move || {
            let _ = found.set(detect());
        });
    }

    /// Every profile: your own first, then the shells found (on another
    /// host only your own: its shells are its own).
    pub(super) fn term_profile_list(&self) -> Vec<Profile> {
        let mut v = self.term_profiles.user.clone();
        if turbine_host::current().is_local() {
            for p in self.term_profiles.found.get().into_iter().flatten() {
                if !v.iter().any(|u| u.name == p.name) {
                    v.push(p.clone());
                }
            }
        }
        v
    }

    fn term_profile(&self, name: &str) -> Option<Profile> {
        self.term_profile_list().into_iter().find(|p| p.name == name)
    }

    /// New Terminal: the default profile, else the login shell.
    pub(super) fn new_shell_terminal(&mut self) {
        let p = self.term_profiles.default.clone().and_then(|n| self.term_profile(&n));
        match p {
            Some(p) => self.new_profile_terminal(&p),
            None => {
                self.new_terminal(Vec::new());
                self.shell_terminal_shown();
            }
        }
    }

    /// A terminal running a profile, shown in the panel.
    pub(super) fn new_profile_terminal(&mut self, p: &Profile) {
        let mut argv = vec![p.path.clone()];
        argv.extend(p.args.iter().cloned());
        let cwd = (!p.cwd.is_empty()).then(|| PathBuf::from(&p.cwd));
        self.new_terminal_with(argv, p.env.clone(), cwd, p.is_plain_shell());
        if let Some(w) = self.windows.last_mut() {
            w.win.title = p.name.clone();
        }
        self.shell_terminal_shown();
    }

    /// The terminal just made: closes when its shell exits, shown in the panel.
    fn shell_terminal_shown(&mut self) {
        if let Some(id) = self.windows.last().filter(|w| w.term.is_some()).map(|w| w.win.id) {
            self.term_profiles.close_on_exit.entry(id).or_insert_with(Instant::now);
            self.layout_dock();
            self.shell.dock.show(crate::dock::Tab::Pane(id));
        }
    }

    /// Shells that exited without an error: their terminals close.
    pub(super) fn close_exited_shells(&mut self) {
        let done: Vec<u32> = self
            .windows
            .iter()
            .filter(|w| {
                // A shell that exits closes, as Kill Terminal: cleanly, or
                // with an error code once it was used (`exit` after a
                // failed command); one that fails as it starts stays, its
                // error there to read.
                let Some(started) = self.term_profiles.close_on_exit.get(&w.win.id) else { return false };
                match w.term.as_ref().and_then(|t| t.exited()) {
                    Some("exited") => true,
                    Some(e) => e.starts_with("exited with code") && started.elapsed() >= Duration::from_secs(2),
                    None => false,
                }
            })
            .map(|w| w.win.id)
            .collect();
        if done.is_empty() {
            return;
        }
        for id in &done {
            self.term_profiles.close_on_exit.remove(id);
        }
        self.windows.retain(|w| !done.contains(&w.win.id));
        self.renumber();
        self.layout_dock();
    }

    /// A list of the profiles to pick from, at `at`: each's action is
    /// `prefix` and its name (the default marked).
    fn term_profile_picker(&mut self, at: Point, prefix: &str, with_new: bool) {
        self.term_profiles_look();
        let list = self.term_profile_list();
        let default = self.term_profiles.default.clone();
        let mut items: Vec<(String, String)> = Vec::new();
        let mut acts: Vec<String> = Vec::new();
        if prefix == "tprof:default:" {
            items.push(("Login shell".into(), if default.is_none() { "default".into() } else { "your account's".into() }));
            acts.push("tprof:default:".into());
        }
        for p in &list {
            let note = if default.as_deref() == Some(&p.name) { "default".to_string() } else { p.path.clone() };
            items.push((p.name.clone(), note));
            acts.push(format!("{prefix}{}", p.name));
        }
        if with_new {
            items.push(("Create Terminal Profile...".into(), String::new()));
            acts.push("tprof:create".into());
        }
        if items.is_empty() {
            self.say("No terminal profiles of your own yet: Terminal > Create Terminal Profile");
            return;
        }
        let mut popup = ListPopup::new(items);
        popup.max_rows = 16;
        popup.place(at, self.screen());
        self.status_menu = Some((popup, at, acts));
    }

    /// Where a picker opened from the menu or the palette goes.
    fn picker_point(&self) -> Point {
        self.panel_buttons().into_iter().find(|b| b.1 == "profiles").map(|b| Point::new(b.0.x, b.0.y + 1)).unwrap_or_else(|| {
            let s = self.screen();
            Point::new(s.w / 3, s.h / 4)
        })
    }

    /// The panel's ▾: profiles to start.
    pub(super) fn term_profiles_menu(&mut self, at: Point) {
        self.term_profile_picker(at, "tprof:new:", true);
    }

    pub(super) fn term_profile_command(&mut self, cmd: &str) -> bool {
        match cmd {
            "terminal.new_with_profile" => {
                let p = self.picker_point();
                self.term_profile_picker(p, "tprof:new:", true);
            }
            "terminal.select_default_profile" => {
                let p = self.picker_point();
                self.term_profile_picker(p, "tprof:default:", false);
            }
            "terminal.delete_profile" => {
                if self.term_profiles.user.is_empty() {
                    self.say("No terminal profiles of your own to delete");
                    return true;
                }
                let items: Vec<(String, String)> = self.term_profiles.user.iter().map(|p| (p.name.clone(), p.path.clone())).collect();
                let acts = self.term_profiles.user.iter().map(|p| format!("tprof:delete:{}", p.name)).collect();
                let at = self.picker_point();
                let mut popup = ListPopup::new(items);
                popup.place(at, self.screen());
                self.status_menu = Some((popup, at, acts));
            }
            "terminal.create_profile" => self.term_profile_dialog(),
            _ => return false,
        }
        true
    }

    fn term_profile_dialog(&mut self) {
        let d = Dialog::new("tprof_create", "Create Terminal Profile")
            .body(ui::col(vec![
                ui::input("name", "~N~ame:", "").chars(50),
                ui::input("command", "~C~ommand:", "").chars(50),
                ui::input("cwd", "~F~older:", "").chars(50),
                ui::label(&super::cli_run::wrap("The command with its arguments, as a shell would split them (\"zsh -l\", \"ssh build-box\", \"python3 -q\"). Folder: empty for the project's.", 56)),
            ]))
            .buttons(vec![ui::button("ok", "C~r~eate", true), ui::button("cancel", "Cancel", false)]);
        self.dialog = Some(d);
    }

    /// The Create dialog's answer. True when it was its.
    pub(super) fn term_profile_dialog_answer(&mut self, d: &Dialog, b: &str) -> bool {
        if d.kind != "tprof_create" {
            return false;
        }
        if b != "ok" {
            return true;
        }
        let name = d.value("name").unwrap_or_default().trim().to_string();
        let words = split_words(&d.value("command").unwrap_or_default());
        let cwd = d.value("cwd").unwrap_or_default().trim().to_string();
        let (Some(path), false) = (words.first().cloned(), name.is_empty()) else {
            self.say("A profile needs a name and a command");
            return true;
        };
        let p = Profile { name: name.clone(), path, args: words[1..].to_vec(), cwd, env: Vec::new() };
        self.term_profiles.user.retain(|u| u.name != name);
        self.term_profiles.user.push(p);
        self.save_look();
        self.say(format!("Terminal profile {name} made: start it from the panel's ▾ or Terminal > New Terminal With Profile"));
        true
    }

    /// A profile picker's choice. True when it was one.
    pub(super) fn term_profile_choice(&mut self, a: &str) -> bool {
        if let Some(name) = a.strip_prefix("tprof:new:") {
            match self.term_profile(name) {
                Some(p) => self.new_profile_terminal(&p),
                None => self.say(format!("No terminal profile {name}")),
            }
        } else if let Some(name) = a.strip_prefix("tprof:default:") {
            self.term_profiles.default = (!name.is_empty()).then(|| name.to_string());
            self.save_look();
            self.say(format!("New terminals start {}", if name.is_empty() { "your login shell" } else { name }));
        } else if let Some(name) = a.strip_prefix("tprof:delete:") {
            self.term_profiles.user.retain(|p| p.name != name);
            if self.term_profiles.default.as_deref() == Some(name) {
                self.term_profiles.default = None;
            }
            self.save_look();
            self.say(format!("Terminal profile {name} deleted"));
        } else if a == "tprof:create" {
            self.term_profile_dialog();
        } else {
            return false;
        }
        true
    }

    pub(super) fn term_profiles_json(&self) -> (Value, Value) {
        (serde_json::to_value(&self.term_profiles.user).unwrap_or(Value::Null), json!(self.term_profiles.default))
    }

    pub(super) fn apply_term_profiles_json(&mut self, v: &Value) {
        if let Ok(list) = serde_json::from_value::<Vec<Profile>>(v["terminal_profiles"].clone()) {
            self.term_profiles.user = list;
        }
        if let Some(d) = v.get("terminal_default") {
            self.term_profiles.default = d.as_str().map(str::to_string);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_lines_split_as_sh_does() {
        assert_eq!(split_words("zsh -l"), ["zsh", "-l"]);
        assert_eq!(split_words(r#"ssh "build box" 'a b' c\ d """#), ["ssh", "build box", "a b", "c d", ""]);
        assert!(split_words("   ").is_empty());
    }
}
