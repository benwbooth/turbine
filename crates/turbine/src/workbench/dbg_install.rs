//! A debugger missing: Turbine offers to install it (where from and how
//! big, said first; a thread of its own does it, its progress in Output),
//! or shows how to set it up by hand.

use super::*;
use turbine_services::debuggers;

impl Workbench {
    /// No debugger for a language: the offer, or the guide when there's
    /// nothing Turbine can install.
    pub(super) fn offer_debugger(&mut self, lang: &str) {
        let label = turbine_syntax::label(lang);
        let Some(r) = debuggers::recipe(lang) else {
            self.show_help(&format!("Debugging {label}"), &debuggers::guide(lang));
            return;
        };
        let missing = debuggers::missing_needs(r);
        let mut text = format!(
            "No debugger for {label} is installed.\n\nTurbine can install {}: from {}\n({}), into {}.",
            r.name,
            r.source,
            r.size,
            debuggers::root().join(r.key).display()
        );
        if !missing.is_empty() {
            text.push_str(&format!("\n\nIt needs {} first (see the guide).", missing.join(", ")));
        }
        let mut buttons = Vec::new();
        if missing.is_empty() {
            buttons.push(ui::button("install", "~I~nstall", true));
        }
        buttons.push(ui::button("guide", "Setup ~G~uide", missing.is_empty().then_some(false).unwrap_or(true)));
        buttons.push(ui::button("cancel", "Cancel", false));
        let d = Dialog::new(&format!("install_debugger:{lang}"), "Install a Debugger").body(ui::label(&text)).buttons(buttons);
        self.dialog = Some(d);
    }

    /// The offer's answer.
    pub(super) fn debugger_dialog_done(&mut self, kind: &str, button: &str) -> bool {
        let Some(lang) = kind.strip_prefix("install_debugger:") else { return false };
        let lang = lang.to_string();
        match button {
            "install" => self.install_debugger(&lang),
            "guide" => {
                let label = turbine_syntax::label(&lang);
                self.show_help(&format!("Debugging {label}"), &debuggers::guide(&lang));
            }
            _ => {}
        }
        true
    }

    /// Install off the UI thread; then debug, as was asked.
    pub(super) fn install_debugger(&mut self, lang: &str) {
        if self.dbg_install.is_some() {
            self.say("A debugger is being installed already");
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let l = lang.to_string();
        std::thread::spawn(move || {
            let r = debuggers::install(&l, &tx);
            let _ = done_tx.send(r);
        });
        self.special_window("output");
        self.append_output(&format!("Installing the {} debugger…\n", turbine_syntax::label(lang)));
        self.dbg_install = Some((lang.to_string(), rx, done_rx));
    }

    /// Each tick: an installation's progress, and its end.
    pub(super) fn dbg_install_tick(&mut self) {
        let Some((lang, rx, done)) = &self.dbg_install else { return };
        let lines: Vec<String> = rx.try_iter().collect();
        let finished = done.try_recv().ok();
        let lang = lang.clone();
        for l in lines {
            self.append_output(&format!("{l}\n"));
        }
        let Some(r) = finished else { return };
        self.dbg_install = None;
        match r {
            Ok(()) => {
                self.say(format!("Debugger for {} installed: debugging", turbine_syntax::label(&lang)));
                self.start_debugging(false);
            }
            Err(e) => {
                self.append_output(&format!("Failed: {e}\n"));
                self.say(format!("Couldn't install the debugger: {e} (Run > Debugger Setup Guide)"));
            }
        }
    }
}
