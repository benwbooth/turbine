//! Multi-root workspaces (VS Code's .code-workspace files): several project
//! folders in one window, each its own tree in the Explorer, searched,
//! listed in Quick Open and tested together; language servers and git go
//! by each folder's own project.
//!
//! Opening a .code-workspace file (File > Open Workspace from File, or as
//! an argument) opens its folders (paths relative to the file, each with
//! an optional name). File > Save Workspace As writes one; while one is
//! open, adding or removing a folder writes it again (its other keys, its
//! settings, kept). The workspace has its own session.
//!
//! Its settings (VS Code's names: editor.tabSize, files.trimTrailingWhitespace,
//! ...) are used while it's open, over yours; yours are kept as they were
//! (look.json never gets the workspace's) and come back when it closes.

use super::*;
use std::sync::mpsc::channel;

#[derive(Default)]
pub(super) struct Workspace {
    /// The open workspace's file.
    pub file: Option<PathBuf>,
    /// A workspace file being read: its folders and their names, and its settings.
    loading: Option<Receiver<(PathBuf, Result<(Vec<(PathBuf, Option<String>)>, Value), String>)>>,
    /// Its settings in use (Turbine's keys), and yours they're over.
    pub overrides: Value,
    pub user: Value,
    /// The folders as last written to the file.
    written: Vec<PathBuf>,
    /// A write under way (one at a time).
    writing: Option<Receiver<Result<(), String>>>,
}

impl Workspace {
    pub fn busy(&self) -> bool {
        self.loading.is_some() || self.writing.is_some()
    }
    /// Its name: the file's, without .code-workspace.
    pub fn name(&self) -> Option<String> {
        let f = self.file.as_ref()?;
        let n = f.file_name()?.to_string_lossy().into_owned();
        Some(n.strip_suffix(".code-workspace").unwrap_or(&n).to_string())
    }
}

pub(super) fn is_workspace_file(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "code-workspace")
}

/// A path with `.` and `..` taken out (without asking the disk).
fn normal(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// A workspace file's folders: (folder, name), relative paths from the
/// file's own folder.
pub(super) fn parse(file: &Path, text: &str) -> Result<Vec<(PathBuf, Option<String>)>, String> {
    let v: Value = serde_json::from_str(&turbine_services::dap::strip_jsonc(text)).map_err(|e| format!("not a workspace file: {e}"))?;
    let base = file.parent().unwrap_or(Path::new("/"));
    let folders: Vec<(PathBuf, Option<String>)> = v["folders"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let p = f["path"].as_str().or(f["uri"].as_str().and_then(|u| u.strip_prefix("file://")))?;
            let p = Path::new(p);
            let full = if p.is_absolute() { p.to_path_buf() } else { base.join(p) };
            Some((normal(&full), f["name"].as_str().map(String::from)))
        })
        .collect();
    if folders.is_empty() {
        return Err("it has no folders".into());
    }
    Ok(folders)
}

/// A workspace file's settings, as Turbine's own keys: VS Code's names
/// for what Turbine has (and "turbine.<key>" for Turbine's own).
pub(super) fn settings_of(text: &str) -> Value {
    let v: Value = serde_json::from_str(&turbine_services::dap::strip_jsonc(text)).unwrap_or(Value::Null);
    let mut out = serde_json::Map::new();
    let Some(s) = v["settings"].as_object() else { return Value::Object(out) };
    let on = |x: &Value| match x {
        Value::Bool(b) => Some(*b),
        Value::String(s) => Some(!matches!(s.as_str(), "off" | "none" | "never" | "false")),
        _ => None,
    };
    for (k, x) in s {
        let (key, val) = match k.as_str() {
            "editor.tabSize" => ("tab_size", x.as_u64().map(Value::from)),
            "editor.insertSpaces" => ("insert_spaces", x.as_bool().map(Value::from)),
            "editor.detectIndentation" => ("detect_indent", x.as_bool().map(Value::from)),
            "editor.autoClosingBrackets" => ("auto_close", on(x).map(Value::from)),
            "editor.formatOnSave" => ("format_on_save", x.as_bool().map(Value::from)),
            "files.trimTrailingWhitespace" => ("trim_on_save", x.as_bool().map(Value::from)),
            "files.insertFinalNewline" => ("final_newline", x.as_bool().map(Value::from)),
            "files.autoSave" => (
                "auto_save",
                x.as_str().map(|a| Value::from(match a {
                    "afterDelay" => "After Delay",
                    "onFocusChange" | "onWindowChange" => "On Editor Change",
                    _ => "Off",
                })),
            ),
            "editor.renderWhitespace" => ("show_whitespace", on(x).map(Value::from)),
            "editor.wordWrap" => ("word_wrap", on(x).map(Value::from)),
            "editor.wordWrapColumn" => ("word_wrap_column", x.as_u64().map(Value::from)),
            "editor.lineNumbers" => ("line_numbers", on(x).map(Value::from)),
            "editor.bracketPairColorization.enabled" => ("rainbow_brackets", x.as_bool().map(Value::from)),
            "editor.guides.indentation" => ("indent_guides", x.as_bool().map(Value::from)),
            "editor.matchBrackets" => ("match_brackets", on(x).map(Value::from)),
            "editor.inlayHints.enabled" => ("inlay_hints", on(x).map(Value::from)),
            "editor.codeLens" => ("code_lens", x.as_bool().map(Value::from)),
            "editor.semanticHighlighting.enabled" => ("semantic", on(x).map(Value::from)),
            "files.exclude" | "search.exclude" => continue,
            k => match k.strip_prefix("turbine.") {
                Some(own) => {
                    out.insert(own.to_string(), x.clone());
                    continue;
                }
                None => continue,
            },
        };
        if let Some(val) = val {
            out.insert(key.to_string(), val);
        }
    }
    Value::Object(out)
}

/// A path as a workspace file keeps it: relative to the file's folder when
/// it's under it or near it, else whole.
fn relative(file: &Path, p: &Path) -> String {
    let base = file.parent().unwrap_or(Path::new("/"));
    if let Ok(r) = p.strip_prefix(base) {
        let s = r.to_string_lossy().into_owned();
        return if s.is_empty() { ".".into() } else { s };
    }
    // (A sibling, or one up: "../x", as VS Code writes.)
    for (n, a) in base.ancestors().enumerate().skip(1).take(2) {
        if let Ok(r) = p.strip_prefix(a) {
            return format!("{}{}", "../".repeat(n), r.to_string_lossy());
        }
    }
    p.display().to_string()
}

/// The workspace file's text with these folders (its other keys kept).
pub(super) fn with_folders(file: &Path, old: Option<&str>, folders: &[(PathBuf, Option<String>)]) -> String {
    let mut v: Value = old.and_then(|t| serde_json::from_str(&turbine_services::dap::strip_jsonc(t)).ok()).filter(Value::is_object).unwrap_or_else(|| json!({"settings": {}}));
    v["folders"] = Value::Array(
        folders
            .iter()
            .map(|(p, name)| {
                let mut f = json!({"path": relative(file, p)});
                if let Some(n) = name {
                    f["name"] = json!(n);
                }
                f
            })
            .collect(),
    );
    let mut s = serde_json::to_string_pretty(&v).unwrap_or_default();
    s.push('\n');
    s
}

impl Workbench {
    /// Open a workspace file: its folders come in on a tick.
    pub(super) fn open_workspace(&mut self, file: &Path) {
        let (tx, rx) = channel();
        let f = file.to_path_buf();
        std::thread::spawn(move || {
            let r = turbine_host::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| parse(&f, &t).map(|folders| (folders, settings_of(&t))));
            let _ = tx.send((f, r));
        });
        self.workspace.loading = Some(rx);
    }

    pub(super) fn workspace_tick(&mut self) {
        if let Some(Ok((file, r))) = self.workspace.loading.as_ref().map(|rx| rx.try_recv()) {
            self.workspace.loading = None;
            match r {
                Ok((folders, settings)) => self.use_workspace(file, folders, settings),
                Err(e) => self.say(format!("Can't open {}: {e}", file.display())),
            }
        }
        if let Some(Ok(r)) = self.workspace.writing.as_ref().map(|rx| rx.try_recv()) {
            self.workspace.writing = None;
            if let Err(e) = r {
                self.say(format!("Can't write the workspace file: {e}"));
            }
        }
        // (Folders added or taken away: the file says so too.)
        let roots = self.shell.explorer.roots();
        if self.workspace.file.is_some() && self.workspace.writing.is_none() && self.workspace.loading.is_none() && roots != self.workspace.written {
            self.write_workspace(None);
        }
        // (A host's workspace folders, for finding a file's project there.)
        if !turbine_host::fs::local() && turbine_host::current().is_connected() && turbine_host::workspace() != roots {
            turbine_host::set_workspace(roots);
        }
    }

    /// The window becomes the workspace: its folders in the Explorer, its
    /// session.
    fn use_workspace(&mut self, file: PathBuf, folders: Vec<(PathBuf, Option<String>)>, settings: Value) {
        self.workspace_settings(settings);
        let hidden = self.shell.explorer.show_hidden;
        self.shell.explorer = crate::views::Explorer::new(folders[0].0.clone());
        self.shell.explorer.show_hidden = hidden;
        for (p, _) in &folders[1..] {
            self.shell.explorer.add_root(p.clone());
        }
        self.shell.explorer.names = folders.iter().filter_map(|(p, n)| n.clone().map(|n| (p.clone(), n))).collect();
        self.shell.explorer.rebuild_now();
        self.shell.explicit_project = true;
        self.shell.revealed = None;
        self.workspace.written = folders.iter().map(|f| f.0.clone()).collect();
        self.workspace.file = Some(file.clone());
        self.note_recent(&file);
        let n = folders.len();
        self.say(format!("Opened the workspace {} ({n} folder{})", self.workspace.name().unwrap_or_default(), if n == 1 { "" } else { "s" }));
        // (Its own session.)
        self.session.restored = false;
        self.restore_session();
        self.save_look();
    }

    /// Write the workspace file (to `to`, else the open one), off the UI thread.
    fn write_workspace(&mut self, to: Option<PathBuf>) {
        let Some(file) = to.or_else(|| self.workspace.file.clone()) else { return };
        let roots = self.shell.explorer.roots();
        let folders: Vec<(PathBuf, Option<String>)> = roots.iter().map(|r| (r.clone(), self.shell.explorer.names.get(r).cloned())).collect();
        self.workspace.written = roots;
        self.workspace.file = Some(file.clone());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let old = turbine_host::fs::read_to_string(&file).ok();
            let _ = tx.send(turbine_host::fs::write(&file, with_folders(&file, old.as_deref(), &folders)).map_err(|e| e.to_string()));
        });
        self.workspace.writing = Some(rx);
    }

    /// A workspace's settings put in place (Null: none, yours back).
    pub(super) fn workspace_settings(&mut self, overrides: Value) {
        // (The last workspace's taken away first: yours as they were.)
        let user = std::mem::replace(&mut self.workspace.user, Value::Null);
        if user.is_object() {
            self.apply_settings_json(&user);
        }
        self.workspace.overrides = Value::Null;
        let Some(o) = overrides.as_object().filter(|o| !o.is_empty()) else { return };
        let now = self.settings_json();
        self.workspace.user = Value::Object(o.keys().filter(|k| !now[k.as_str()].is_null()).map(|k| (k.clone(), now[k.as_str()].clone())).collect());
        self.apply_settings_json(&overrides);
        self.workspace.overrides = overrides;
    }

    /// Settings as kept in look.json: yours, not the workspace's over them.
    pub(super) fn user_settings_json(&self) -> Value {
        let mut v = self.settings_json();
        if let (Some(o), Some(u)) = (v.as_object_mut(), self.workspace.user.as_object()) {
            for (k, x) in u {
                o.insert(k.clone(), x.clone());
            }
        }
        v
    }

    /// The project's name as shown: the workspace's, else the folder's.
    pub(super) fn project_name(&self) -> String {
        match self.workspace.name() {
            Some(n) => format!("{n} (Workspace)"),
            None => self.shell.explorer.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }

    pub(super) fn workspace_command(&mut self, cmd: &str) -> bool {
        match cmd {
            "file.open_workspace" => {
                let root = self.shell.explorer.root.clone();
                let start = root.parent().map(Path::to_path_buf).unwrap_or(root.clone());
                let (f, mut d) = FileDialog::new(false, start, "", Some(root), &self.recent_dirs, None, LineEnding::Lf);
                d.title = "Open Workspace from File".into();
                self.file_dlg = Some(f);
                self.dialog = Some(d);
            }
            "file.save_workspace_as" => {
                let root = self.shell.explorer.root.clone();
                let suggested = self.workspace.file.clone().unwrap_or_else(|| {
                    let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "workspace".into());
                    root.join(format!("{name}.code-workspace"))
                });
                let d = Dialog::new("workspace_save", "Save Workspace As")
                    .body(ui::col(vec![
                        ui::input("path", "~F~ile:", &suggested.display().to_string()).chars(60),
                        ui::label("A .code-workspace file, as VS Code's: the folders, relative to it.").chars(60),
                    ]))
                    .buttons(vec![ui::button("ok", "~S~ave", true), ui::button("cancel", "Cancel", false)]);
                self.dialog = Some(d);
            }
            "file.close_workspace" => {
                if self.workspace.file.take().is_none() && self.shell.explorer.extra.is_empty() {
                    self.say("No workspace is open");
                    return true;
                }
                self.workspace_settings(Value::Null);
                let first = self.shell.explorer.root.clone();
                let hidden = self.shell.explorer.show_hidden;
                self.shell.explorer = crate::views::Explorer::new(first.clone());
                self.shell.explorer.show_hidden = hidden;
                self.workspace.written.clear();
                self.session.restored = false;
                self.restore_session();
                self.save_look();
                self.say(format!("Closed the workspace: {} alone", first.display()));
            }
            _ => return false,
        }
        true
    }

    /// Save Workspace As's OK. True when it was its dialog.
    pub(super) fn workspace_dialog(&mut self, d: &Dialog, b: &str) -> bool {
        if d.kind != "workspace_save" {
            return false;
        }
        if b != "ok" {
            return true;
        }
        let mut p = PathBuf::from(d.value("path").unwrap_or_default().trim());
        if p.as_os_str().is_empty() {
            return true;
        }
        if !is_workspace_file(&p) {
            p.set_extension("code-workspace");
        }
        if p.is_relative() {
            p = self.shell.explorer.root.join(p);
        }
        self.write_workspace(Some(p.clone()));
        self.note_recent(&p);
        self.save_look();
        self.say(format!("Saved the workspace as {}", p.display()));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_files_read_and_written() {
        let f = Path::new("/home/me/work/all.code-workspace");
        let text = r#"{
            // comments, as VS Code allows
            "folders": [
                {"path": "api"},
                {"path": "../shared", "name": "Shared code"},
                {"path": "/opt/tools"},
                {"path": "."},
            ],
            "settings": {"editor.tabSize": 2}
        }"#;
        let folders = parse(f, text).unwrap();
        assert_eq!(
            folders,
            [
                (PathBuf::from("/home/me/work/api"), None),
                (PathBuf::from("/home/me/shared"), Some("Shared code".into())),
                (PathBuf::from("/opt/tools"), None),
                (PathBuf::from("/home/me/work"), None),
            ]
        );
        // Written back: relative again, the settings kept.
        let out = with_folders(f, Some(text), &folders);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["folders"][0]["path"], "api");
        assert_eq!(v["folders"][1]["path"], "../shared");
        assert_eq!(v["folders"][1]["name"], "Shared code");
        assert_eq!(v["folders"][2]["path"], "/opt/tools");
        assert_eq!(v["folders"][3]["path"], ".");
        assert_eq!(v["settings"]["editor.tabSize"], 2);
        assert!(parse(f, r#"{"folders": []}"#).is_err());
        let s = settings_of(r#"{"folders": [], "settings": {"editor.tabSize": 2, "files.trimTrailingWhitespace": true, "editor.renderWhitespace": "all", "files.autoSave": "afterDelay", "editor.lineNumbers": "off", "turbine.minimap": false, "python.analysis.x": 1}}"#);
        assert_eq!(s, json!({"tab_size": 2, "trim_on_save": true, "show_whitespace": true, "auto_save": "After Delay", "line_numbers": false, "minimap": false}));
    }
}
