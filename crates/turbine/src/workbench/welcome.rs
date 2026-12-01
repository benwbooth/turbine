//! VS Code's Welcome page, as a help page: start (new file, open a file
//! or folder, clone…), the files and projects used lately, and things to
//! try. Its links run commands (command:…) and open folders (folder:…).

use super::*;

impl Workbench {
    /// Help > Welcome: the page made off the UI thread (its recent folders
    /// are looked up on disk), shown when it's ready.
    pub(super) fn open_welcome(&mut self) {
        let recent = self.extras.recent.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(welcome_md(&recent));
        });
        self.welcome_job = Some(rx);
    }

    /// Each tick: the Welcome page, once made.
    pub(super) fn welcome_tick(&mut self) {
        let Some(rx) = &self.welcome_job else { return };
        let Ok(md) = rx.try_recv() else { return };
        self.welcome_job = None;
        self.show_help("Welcome", &md);
    }
}

/// The Welcome page's text (it looks at the disk: off the UI thread).
pub(super) fn welcome_md(recent: &[PathBuf]) -> String {
    {
        let mut md = String::from("# Welcome to Turbine\n\nA retro, AI-first IDE: VS Code's features in a DOS IDE's clothes.\n\n");
        md.push_str("## Start\n\n");
        for (label, cmd) in [
            ("New Project...", "file.new_project"),
            ("New Text File", "file.new"),
            ("Open File...", "file.open"),
            ("Open Folder...", "file.open_folder"),
            ("New Terminal", "view.terminal"),
            ("Ask the AI", "ai.chat"),
        ] {
            md.push_str(&format!("- [{label}](command:{cmd})\n"));
        }
        // (Projects first: the folders of the files used lately.)
        let mut folders: Vec<PathBuf> = Vec::new();
        for f in recent {
            let p = super::shell::project_of(std::slice::from_ref(f));
            if p.is_dir() && !folders.contains(&p) {
                folders.push(p);
            }
        }
        if !folders.is_empty() {
            md.push_str("\n## Recent Folders\n\n");
            for p in folders.iter().take(6) {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
                md.push_str(&format!("- [{name}](folder:{}) — {}\n", p.display(), p.parent().map(|d| d.display().to_string()).unwrap_or_default()));
            }
        }
        let files: Vec<&PathBuf> = recent.iter().filter(|p| p.is_file()).take(8).collect();
        if !files.is_empty() {
            md.push_str("\n## Recent Files\n\n");
            for p in files {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                md.push_str(&format!("- [{name}]({}) — {}\n", p.display(), p.parent().map(|d| d.display().to_string()).unwrap_or_default()));
            }
        }
        md.push_str("\n## Try\n\n");
        for (label, cmd, why) in [
            ("Command Palette", "view.palette", "every command, by name (Ctrl+Shift+P)"),
            ("Go to File", "go.file", "open any file by typing part of its name (Ctrl+P)"),
            ("Theme", "options.theme", "Turbo Vision, QBasic, VB-DOS, VS Code Dark and Light…"),
            ("Settings", "options.settings", "tab size, auto save, format on save… (Ctrl+,)"),
            ("Keyboard", "help.keys", "the keys, by what they do"),
            ("Language Guides", "help.guides", "learn a language, offline"),
            ("Agent Demo", "agent.demo", "watch the AI work the IDE as you would"),
        ] {
            md.push_str(&format!("- [{label}](command:{cmd}) — {why}\n"));
        }
        md.push_str("\n## Help\n\n- [Contents](help:contents) and [Index](help:index)\n- [Report an Issue](command:help.report_issue)\n");
        md
    }
}
