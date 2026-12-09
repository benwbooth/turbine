//! Settings (Cursor's settings editor, as a DOS dialog): every setting by
//! category, a search field that filters them, the selected one's
//! description, Enter to change it. Changes apply at once and are kept with
//! the look (look.json).

use super::*;

/// The Scroll speed setting's choices (1x to 4x).
const SCROLL_SPEEDS: [&str; 4] = ["Normal", "Fast", "Faster", "Fastest"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Bool,
    /// One of a list (the list comes from `choices`).
    Choice,
    /// A number or text, typed.
    Text,
}

struct Def {
    key: &'static str,
    category: &'static str,
    label: &'static str,
    description: &'static str,
    kind: Kind,
}

const DEFS: &[Def] = &[
    Def { key: "theme", category: "Appearance", label: "Theme", description: "The whole look: how windows, dialogs and controls are drawn and their colours — Turbo Vision, QBasic / MS-DOS Edit, VB-DOS, QuickBASIC, ASCII, or VS Code Dark, Light and OLED (true black) — thin lines, scroll bars that show as you scroll.", kind: Kind::Choice },
    Def { key: "editor_tabs", category: "Appearance", label: "Editor tabs", description: "A row of tabs for the open files above the editors.", kind: Kind::Bool },
    Def { key: "breadcrumbs", category: "Appearance", label: "Breadcrumbs", description: "A row under the tabs showing the file's folders and the definitions the cursor is in.", kind: Kind::Bool },
    Def { key: "sticky_scroll", category: "Appearance", label: "Sticky Scroll", description: "Keep the first lines of the blocks you're scrolled into (the function, the class) at the editor's top; click one to go there.", kind: Kind::Bool },
    Def { key: "minimap", category: "Appearance", label: "Minimap", description: "A miniature of the file at the editor's right; click or drag it to scroll.", kind: Kind::Bool },
    Def { key: "line_numbers", category: "Editor", label: "Line numbers", description: "Number the lines in editors (QBasic and Edit never did).", kind: Kind::Bool },
    Def { key: "keymap", category: "Editor", label: "Keymap", description: "CUA keys (DOS and Windows style) or Vim.", kind: Kind::Choice },
    Def { key: "tab_complete", category: "Editor", label: "AI tab completion", description: "Grey suggestions from the AI model as you type; a tap of Left Shift takes one (Tab is the language server's completion).", kind: Kind::Bool },
    Def { key: "cursor_style", category: "Editor", label: "Cursor", description: "The text cursor: a block, as DOS's overwrite cursor; an underline, as DOS's insert cursor; or a bar. Typing over (Insert) shows the other of block and underline.", kind: Kind::Choice },
    Def { key: "cursor_blink", category: "Editor", label: "Cursor blinks", description: "Whether the cursor blinks.", kind: Kind::Bool },
    Def { key: "word_wrap", category: "Editor", label: "Word wrap", description: "Long lines wrap at the window's edge instead of running off it (Alt+Z).", kind: Kind::Bool },
    Def { key: "word_wrap_column", category: "Editor", label: "Word wrap column", description: "Column to wrap lines at when word wrap is on (0 wraps at the window's edge; default 90).", kind: Kind::Text },
    Def { key: "indent_guides", category: "Editor", label: "Indent guides", description: "Faint lines at each indent level; the one around the cursor brighter.", kind: Kind::Bool },
    Def { key: "rainbow_brackets", category: "Editor", label: "Bracket pair colours", description: "Brackets coloured by how deeply they nest (yellow, magenta, cyan), as VS Code's; one with no opener red.", kind: Kind::Bool },
    Def { key: "match_brackets", category: "Editor", label: "Match brackets", description: "The bracket at the cursor and its partner marked.", kind: Kind::Bool },
    Def { key: "tab_size", category: "Editor", label: "Tab size", description: "Columns a tab spans, and the spaces Tab inserts in a file indented with spaces (2 to 8; VS Code's tabSize).", kind: Kind::Text },
    Def { key: "insert_spaces", category: "Editor", label: "Insert spaces", description: "Tab and new indentation insert spaces (else tab characters) in a file whose own indentation can't be told.", kind: Kind::Bool },
    Def { key: "detect_indent", category: "Editor", label: "Detect indentation", description: "Indent as each file already does (its tabs or its number of spaces), as VS Code does.", kind: Kind::Bool },
    Def { key: "auto_close", category: "Editor", label: "Auto-close brackets and quotes", description: "Typing ( [ { \" ' or ` adds its partner; typing the closer steps over it; Backspace between an empty pair takes both; an opener around a selection surrounds it.", kind: Kind::Bool },
    Def { key: "chat_show_thinking", category: "AI", label: "Show the AI's thinking and steps", description: "The model's thinking (dim, under each \"Thought for\" line) and its steps (▶ look, → ok) in the chat; off, each run of them folds under its first line and only what the AI says to you shows (AI > Show Thinking and Steps, or the chat's [T] button).", kind: Kind::Bool },
    Def { key: "auto_reindent", category: "Editor", label: "Indent lines as you finish them", description: "Pressing Enter at a line's end indents that line as its language wants (a } typed too far in steps back). Reindent Lines (Ctrl+K Ctrl+F, Vim's =) does a selection or the whole file.", kind: Kind::Bool },
    Def { key: "format_on_save", category: "Files", label: "Format on save", description: "The language server formats the file each time it's saved (Shift+Alt+F does it by hand).", kind: Kind::Bool },
    Def { key: "trim_on_save", category: "Files", label: "Trim trailing whitespace", description: "Spaces and tabs at the ends of lines go when the file is saved.", kind: Kind::Bool },
    Def { key: "final_newline", category: "Files", label: "Insert final newline", description: "A saved file ends with a line break.", kind: Kind::Bool },
    Def { key: "auto_save", category: "Files", label: "Auto save", description: "Save changed files by themselves: Off; After Delay (a second after you stop typing); On Editor Change (when you go to another editor). Unsaved text is kept across restarts either way.", kind: Kind::Choice },
    Def { key: "show_whitespace", category: "Editor", label: "Render whitespace", description: "Show spaces (·), tabs (→) and line ends (↵; ←↵ for CR LF files) faintly.", kind: Kind::Bool },
    Def { key: "title_row", category: "Layout", label: "Separate title row", description: "With Turbine's own title bar: the title and the window's buttons on a row of their own above the menus, the whole row there to move the window by (double-click it to maximize). Off: they share the menus' row, as VS Code's.", kind: Kind::Bool },
    Def { key: "title_bar", category: "Layout", label: "Turbine's own title bar", description: "The desktop app without the desktop's window frame: the title and the minimize, maximize and close buttons in the menu bar's row; drag the free part of it to move the window.", kind: Kind::Bool },
    Def { key: "code_lens", category: "Editor", label: "Code lenses", description: "What the language server says about a line after it, dimmed — \"3 references\", \"▶ Run | Debug\" — each a link to click.", kind: Kind::Bool },
    Def { key: "inlay_hints", category: "Editor", label: "Inlay hints", description: "Grey types and parameter names the language server adds between the words (they aren't in the file).", kind: Kind::Bool },
    Def { key: "semantic", category: "Editor", label: "Semantic highlighting", description: "Colour words by what the language server knows they are (a type, a function), over the syntax colours.", kind: Kind::Bool },
    Def { key: "sidebar", category: "Layout", label: "Primary side bar", description: "The Explorer, Outline, Search, Source Control, Run and Debug and Extensions at the left (Ctrl+B).", kind: Kind::Bool },
    Def { key: "panel", category: "Layout", label: "Panel", description: "Problems, Output and terminals under the editors (Ctrl+J).", kind: Kind::Bool },
    Def { key: "secondary", category: "Layout", label: "Secondary side bar", description: "The AI chat at the right (Ctrl+Alt+B).", kind: Kind::Bool },
    Def { key: "hidden_files", category: "Files", label: "Show hidden files", description: "List files and folders whose names start with a dot in the Explorer.", kind: Kind::Bool },
    Def { key: "chat_model", category: "AI", label: "Chat model", description: "The model for the chat, Ctrl+K and the agent (from hearth's AI hub, or Ollama / llama.cpp).", kind: Kind::Choice },
    Def { key: "thinking", category: "AI", label: "Thinking", description: "How hard a reasoning model thinks before it answers: Default (the model's own way), Off, Low, Medium or High. More is slower; you watch it think in the chat.", kind: Kind::Choice },
    Def { key: "chat_agent", category: "AI", label: "Chat sends to the agent", description: "The chat field starts in Agent mode (Ctrl+. switches it).", kind: Kind::Bool },
    Def { key: "scroll_speed", category: "Editor", label: "Scroll speed", description: "How far the wheel and trackpad move the text: Normal (a trackpad's step a line, a wheel's notch three), Fast (twice that, the default), Faster (three times) or Fastest (four times).", kind: Kind::Choice },
    Def { key: "agent_speed", category: "Agent", label: "AI typing speed", description: "How fast the AI types as it works the IDE, so you can watch it: Slow (60 characters a second), Steady (120), Fast (240, the default), Very Fast (800) or Instant. Also AI > Typing Speed.", kind: Kind::Choice },
];

fn def(key: &str) -> Option<&'static Def> {
    DEFS.iter().find(|d| d.key == key)
}

impl Workbench {
    /// A setting's value as shown.
    pub(super) fn setting_value(&self, key: &str) -> String {
        let b = |v: bool| if v { "on" } else { "off" }.to_string();
        let mm = self.shell.minimap.unwrap_or(self.theme.style.icons);
        match key {
            "theme" => self.theme.name(),
            "tab_size" => turbine_ui::editor::tab_width().to_string(),
            "insert_spaces" => b(turbine_ui::editor::indentation().1),
            "detect_indent" => b(turbine_ui::editor::indentation().2),
            "auto_close" => b(self.prefs.auto_close),
            "format_on_save" => b(self.prefs.format_on_save),
            "auto_reindent" => b(self.auto_reindent),
            "chat_show_thinking" => b(self.chat_show_thinking),
            "trim_on_save" => b(self.prefs.trim_on_save),
            "final_newline" => b(self.prefs.final_newline),
            "auto_save" => self.prefs.auto_save.clone(),
            "editor_tabs" => b(self.shell.dock.editor_tabs),
            "breadcrumbs" => b(self.shell.dock.breadcrumbs),
            "minimap" => b(mm),
            "sticky_scroll" => b(self.shell.sticky_scroll),
            "line_numbers" => b(self.editor_index().map(|i| self.windows[i].ed.line_numbers).unwrap_or(self.theme.style.line_numbers)),
            "keymap" => self.keymap.name().to_string(),
            "tab_complete" => b(self.tab_complete),
            "inlay_hints" => b(!self.lspx.inlays_off),
            "code_lens" => b(!self.lens.off),
            "word_wrap" => b(self.shell.word_wrap),
            "word_wrap_column" => self.shell.word_wrap_column.to_string(),
            "show_whitespace" => b(self.shell.show_whitespace),
            "rainbow_brackets" => b(self.shell.rainbow_brackets),
            "indent_guides" => b(self.shell.indent_guides),
            "match_brackets" => b(self.shell.match_brackets),
            "title_bar" => b(self.shell.own_title_bar),
            "title_row" => b(self.shell.title_row),
            "cursor_style" => self.shell.cursor_style.clone(),
            "cursor_blink" => b(self.shell.cursor_blink),
            "semantic" => b(!self.lspx.semantic_off),
            "sidebar" => b(self.shell.dock.left.visible),
            "panel" => b(self.shell.dock.bottom.visible),
            "secondary" => b(self.shell.dock.right.visible),
            "hidden_files" => b(self.shell.explorer.show_hidden),
            "chat_model" => self.chat_model().map(|m| m.name).unwrap_or_else(|| "(none yet)".into()),
            "thinking" => self.chat_thinking.clone().map_or("Default".into(), |t| super::chat_pickers::THINKING.iter().find(|(k, _)| *k == t).map_or(t.clone(), |(_, l)| l.to_string())),
            "chat_agent" => b(self.shell.chat_agent),
            "agent_speed" => super::chat_pickers::speed_label(self.driver.cps),
            "scroll_speed" => SCROLL_SPEEDS.get(turbine_ui::editor::SCROLL_SPEED.load(std::sync::atomic::Ordering::Relaxed).saturating_sub(1)).unwrap_or(&"Fast").to_string(),
            _ => String::new(),
        }
    }

    /// The choices for a Choice setting.
    fn setting_choices(&self, key: &str) -> Vec<String> {
        match key {
            "theme" => Theme::all().iter().map(|(n, _)| n.to_string()).collect(),
            "auto_save" => AUTO_SAVE.iter().map(|s| s.to_string()).collect(),
            "keymap" => Keymap::ALL.iter().map(|k| k.name().to_string()).collect(),
            "cursor_style" => vec!["Block".into(), "Underline".into(), "Bar".into()],
            "chat_model" => self.ai.as_ref().map(|a| a.models.iter().filter(|m| m.chat).map(|m| m.name.clone()).collect()).unwrap_or_default(),
            "thinking" => super::chat_pickers::THINKING.iter().map(|(_, l)| l.to_string()).collect(),
            "agent_speed" => super::chat_pickers::SPEEDS.iter().map(|(_, n, _)| n.to_string()).collect(),
            "scroll_speed" => SCROLL_SPEEDS.iter().map(|s| s.to_string()).collect(),
            _ => Vec::new(),
        }
    }

    /// Set a setting (from the editor, or from saved settings).
    pub(super) fn setting_set(&mut self, key: &str, value: &str) {
        let on = matches!(value, "on" | "true");
        let toggle = |wb: &mut Workbench, cmd: &str, now: bool| {
            if now != on {
                wb.run_command(cmd);
            }
        };
        match key {
            "tab_size" | "insert_spaces" | "detect_indent" => {
                let (mut size, mut spaces, mut detect) = turbine_ui::editor::indentation();
                match key {
                    "tab_size" => {
                        if let Ok(n) = value.trim().parse::<usize>() {
                            size = n.clamp(1, 16);
                        }
                    }
                    "insert_spaces" => spaces = on,
                    _ => detect = on,
                }
                turbine_ui::editor::set_indentation(size, spaces, detect);
            }
            "auto_close" => {
                self.prefs.auto_close = on;
                for w in &mut self.windows {
                    w.ed.auto_close = on;
                }
            }
            "format_on_save" => self.prefs.format_on_save = on,
            "auto_reindent" => self.auto_reindent = on,
            "chat_show_thinking" => self.chat_show_thinking = on,
            "trim_on_save" => self.prefs.trim_on_save = on,
            "final_newline" => self.prefs.final_newline = on,
            "auto_save" => {
                if AUTO_SAVE.contains(&value) {
                    self.prefs.auto_save = value.to_string();
                }
            }
            "theme" => {
                if let Some(t) = Theme::named(value) {
                    self.apply_theme(t);
                }
            }
            "style" => {
                if let Some(st) = ControlStyle::all().into_iter().find(|s| s.name == value) {
                    self.apply_style(st);
                }
            }
            "scheme" => {
                if let Some(sc) = Scheme::all().into_iter().find(|s| s.name == value) {
                    self.theme.scheme = sc;
                }
            }
            "editor_tabs" => toggle(self, "view.editor_tabs", self.shell.dock.editor_tabs),
            "breadcrumbs" => toggle(self, "view.breadcrumbs", self.shell.dock.breadcrumbs),
            "minimap" => self.shell.minimap = Some(on),
            "sticky_scroll" => self.shell.sticky_scroll = on,
            "line_numbers" => {
                for w in self.windows.iter_mut().filter(|w| w.dock.is_none() && w.special.is_none()) {
                    w.ed.line_numbers = on;
                }
                self.shell.line_numbers = Some(on);
            }
            "keymap" => self.set_keymap(Keymap::ALL.into_iter().find(|k| k.name() == value).unwrap_or(Keymap::Cua)),
            "tab_complete" => self.tab_complete = on,
            "cursor_style" => {
                if ["Block", "Underline", "Bar"].contains(&value) {
                    self.shell.cursor_style = value.to_string();
                }
            }
            "cursor_blink" => self.shell.cursor_blink = on,
            "word_wrap" => {
                self.shell.word_wrap = on;
                for w in self.windows.iter_mut().filter(|w| w.term.is_none() && w.dock.is_none() && w.special.is_none()) {
                    w.ed.wrap = on;
                }
            }
            "word_wrap_column" => {
                if let Ok(n) = value.trim().parse::<usize>() {
                    let col = if n == 0 { 0 } else { n.clamp(10, 500) };
                    self.shell.word_wrap_column = col;
                    for w in self.windows.iter_mut().filter(|w| w.term.is_none() && w.dock.is_none() && w.special.is_none()) {
                        w.ed.wrap_column = col;
                    }
                }
            }
            "title_row" => {
                self.shell.title_row = on;
                let (w, h) = self.outer;
                <Self as turbine_ui::App>::event(self, Event::Resize(w, h));
            }
            "title_bar" => {
                // (The window's layout again: a title row, or none.)
                self.shell.own_title_bar = on;
                let (w, h) = self.outer;
                <Self as turbine_ui::App>::event(self, Event::Resize(w, h));
            }
            "indent_guides" => {
                self.shell.indent_guides = on;
                for w in &mut self.windows {
                    w.ed.indent_guides = on;
                }
            }
            "rainbow_brackets" => {
                self.shell.rainbow_brackets = on;
                for w in &mut self.windows {
                    w.ed.rainbow_brackets = on;
                }
            }
            "match_brackets" => {
                self.shell.match_brackets = on;
                for w in &mut self.windows {
                    w.ed.match_brackets = on;
                }
            }
            "show_whitespace" => {
                self.shell.show_whitespace = on;
                for w in self.windows.iter_mut().filter(|w| w.term.is_none() && w.special.is_none()) {
                    w.ed.show_whitespace = on;
                }
            }
            "code_lens" => self.set_lenses(on),
            "inlay_hints" => {
                self.lspx.inlays_off = !on;
                for w in &mut self.windows {
                    w.ed.inlays.clear();
                    w.ed.inlays_version = u64::MAX;
                }
                self.lspx.inlay_req.clear();
            }
            "semantic" => {
                self.lspx.semantic_off = !on;
                for w in &mut self.windows {
                    w.ed.semantic.clear();
                    w.ed.semantic_version = u64::MAX;
                }
                self.lspx.sem_req.clear();
            }
            "sidebar" => toggle(self, "view.sidebar", self.shell.dock.left.visible),
            "panel" => toggle(self, "view.panel", self.shell.dock.bottom.visible),
            "secondary" => toggle(self, "view.secondary", self.shell.dock.right.visible),
            "hidden_files" => self.shell.explorer.set_show_hidden(on),
            "chat_model" => self.chat_model = Some(value.to_string()),
            "thinking" => {
                // (By its key or its name: "high" or "High"; "" or Default: the model's own.)
                let key = super::chat_pickers::THINKING.iter().find(|(k, l)| k.eq_ignore_ascii_case(value) || l.eq_ignore_ascii_case(value)).map_or("", |(k, _)| *k);
                self.chat_thinking = (!key.is_empty()).then(|| key.to_string());
                if let Some(ai) = &mut self.ai {
                    ai.thinking = self.chat_thinking.clone();
                }
            }
            "chat_agent" => self.shell.chat_agent = on,
            "agent_speed" => {
                if let Some(n) = super::chat_pickers::speed_of(value) {
                    self.driver.cps = n;
                }
            }
            "scroll_speed" => {
                let n = SCROLL_SPEEDS.iter().position(|s| s.eq_ignore_ascii_case(value.trim())).map(|i| i + 1).or_else(|| value.trim().parse::<usize>().ok());
                if let Some(n) = n {
                    turbine_ui::editor::SCROLL_SPEED.store(n.clamp(1, 10), std::sync::atomic::Ordering::Relaxed);
                }
            }
            _ => {}
        }
        self.sync_menu_checks();
    }

    /// What's kept between runs (beyond the look and layout).
    pub(super) fn settings_json(&self) -> Value {
        json!({
            "keymap": self.keymap.name(),
            "tab_complete": self.tab_complete,
            "watches": self.dbx.watches,
            "recent_files": self.extras.recent,
            "word_wrap": self.shell.word_wrap,
            "word_wrap_column": self.shell.word_wrap_column,
            "show_whitespace": self.shell.show_whitespace,
            "rainbow_brackets": self.shell.rainbow_brackets,
            "indent_guides": self.shell.indent_guides,
            "match_brackets": self.shell.match_brackets,
            "title_bar": self.shell.own_title_bar,
            "title_row": self.shell.title_row,
            "cursor_style": self.shell.cursor_style,
            "cursor_blink": self.shell.cursor_blink,
            "inlay_hints": !self.lspx.inlays_off,
            "code_lens": !self.lens.off,
            "semantic": !self.lspx.semantic_off,
            // (Renamed: the old key saved the old default, showing them.)
            "show_hidden_files": self.shell.explorer.show_hidden,
            "chat_model": self.chat_model,
            "recent_commands": self.recent_commands,
            "thinking": self.chat_thinking,
            "chat_agent": self.shell.chat_agent,
            "agent_speed": self.driver.cps,
            "scroll_speed": turbine_ui::editor::SCROLL_SPEED.load(std::sync::atomic::Ordering::Relaxed),
            "line_numbers": self.shell.line_numbers,
            "tab_size": turbine_ui::editor::tab_width(),
            "insert_spaces": turbine_ui::editor::indentation().1,
            "detect_indent": turbine_ui::editor::indentation().2,
            "auto_close": self.prefs.auto_close,
            "format_on_save": self.prefs.format_on_save,
            "auto_reindent": self.auto_reindent,
            "chat_show_thinking": self.chat_show_thinking,
            "trim_on_save": self.prefs.trim_on_save,
            "final_newline": self.prefs.final_newline,
            "auto_save": self.prefs.auto_save,
            "terminal_profiles": self.term_profiles_json().0,
            "terminal_default": self.term_profiles_json().1,
            "ai_servers": self.ai_servers_json(),
        })
    }

    pub(super) fn apply_settings_json(&mut self, v: &Value) {
        if !v.is_object() {
            return;
        }
        if let Some(k) = v["keymap"].as_str() {
            self.setting_set("keymap", k);
        }
        if let Some(b) = v["tab_complete"].as_bool() {
            self.tab_complete = b;
        }
        if let Some(c) = v["cursor_style"].as_str() {
            self.setting_set("cursor_style", c);
        }
        if let Some(b) = v["cursor_blink"].as_bool() {
            self.shell.cursor_blink = b;
        }
        if let Some(b) = v["title_row"].as_bool() {
            self.shell.title_row = b;
        }
        if let Some(b) = v["title_bar"].as_bool() {
            self.setting_set("title_bar", if b { "on" } else { "off" });
        }
        for key in ["rainbow_brackets", "match_brackets", "indent_guides"] {
            if let Some(b) = v[key].as_bool() {
                self.setting_set(key, if b { "on" } else { "off" });
            }
        }
        if let Some(n) = v["tab_size"].as_u64() {
            self.setting_set("tab_size", &n.to_string());
        }
        for key in ["insert_spaces", "detect_indent", "auto_close", "format_on_save", "trim_on_save", "final_newline", "auto_reindent", "chat_show_thinking"] {
            if let Some(b) = v[key].as_bool() {
                self.setting_set(key, if b { "on" } else { "off" });
            }
        }
        if let Some(a) = v["auto_save"].as_str() {
            self.setting_set("auto_save", a);
        }
        if let Some(b) = v["show_whitespace"].as_bool() {
            self.setting_set("show_whitespace", if b { "on" } else { "off" });
        }
        if let Some(b) = v["word_wrap"].as_bool() {
            self.setting_set("word_wrap", if b { "on" } else { "off" });
        }
        if let Some(n) = v["word_wrap_column"].as_u64() {
            self.setting_set("word_wrap_column", &n.to_string());
        }
        if let Some(a) = v["recent_files"].as_array() {
            self.extras.recent = a.iter().filter_map(|x| x.as_str().map(PathBuf::from)).collect();
        }
        if let Some(a) = v["watches"].as_array() {
            self.dbx.watches = a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
            self.dbx.watch_vals = vec![None; self.dbx.watches.len()];
        }
        if let Some(b) = v["code_lens"].as_bool() {
            self.lens.off = !b;
        }
        if let Some(b) = v["inlay_hints"].as_bool() {
            self.lspx.inlays_off = !b;
        }
        if let Some(b) = v["semantic"].as_bool() {
            self.lspx.semantic_off = !b;
        }
        if let Some(b) = v["show_hidden_files"].as_bool() {
            self.shell.explorer.set_show_hidden(b);
        }
        if let Some(a) = v["recent_commands"].as_array() {
            self.recent_commands = a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
        }
        if let Some(t) = v["thinking"].as_str() {
            self.setting_set("thinking", t);
        }
        if let Some(m) = v["chat_model"].as_str() {
            self.chat_model = Some(m.to_string());
        }
        if let Some(b) = v["chat_agent"].as_bool() {
            self.shell.chat_agent = b;
        }
        if let Some(n) = v["scroll_speed"].as_u64() {
            turbine_ui::editor::SCROLL_SPEED.store((n as usize).clamp(1, 10), std::sync::atomic::Ordering::Relaxed);
        }
        if let Some(n) = v["agent_speed"].as_f64() {
            // (An old default, kept by an older Turbine: the new one.)
            self.driver.cps = if n == 25.0 || n == 120.0 { crate::agent::DEFAULT_CPS } else { n };
        }
        self.apply_term_profiles_json(v);
        self.apply_ai_servers_json(v);
        if let Some(b) = v["line_numbers"].as_bool() {
            self.setting_set("line_numbers", if b { "on" } else { "off" });
        }
    }

    /// The settings matching the search, as list rows (and their keys).
    fn settings_rows(&self, query: &str) -> (Vec<String>, Vec<&'static str>) {
        let q = query.trim().to_lowercase();
        let mut rows = Vec::new();
        let mut keys = Vec::new();
        for d in DEFS {
            let hay = format!("{} {} {} {}", d.category, d.label, d.description, d.key).to_lowercase();
            if !q.is_empty() && !q.split_whitespace().all(|w| hay.contains(w)) {
                continue;
            }
            rows.push(format!("{:<11}{:<26}{}", d.category, d.label, self.setting_value(d.key)));
            keys.push(d.key);
        }
        (rows, keys)
    }

    /// Settings, searched for a category (Options > Editor, Directories).
    pub(super) fn open_settings_at(&mut self, q: &str) {
        self.open_settings();
        let (rows, _) = self.settings_rows(q);
        if let Some(d) = &mut self.dialog {
            d.set_value("q", q);
            d.set_items("items", rows, 0);
        }
    }

    pub(super) fn open_settings(&mut self) {
        let (rows, _) = self.settings_rows("");
        let first = DEFS[0].description;
        let d = Dialog::new("settings", "Settings")
            .body(ui::col(vec![
                ui::input("q", "~S~earch settings:", "").chars(40),
                ui::list("items", rows, 0).header(&format!("{:<11}{:<26}{}", "Category", "Setting", "Value")).activates().chars(64).lines(15),
                ui::label(first).id("desc").chars(64),
            ]))
            .buttons(vec![ui::button("ok", "~C~lose", true)]);
        self.dialog = Some(d);
    }

    fn settings_refresh(&mut self) {
        let Some(d) = self.dialog.as_ref() else { return };
        let q = d.value("q").unwrap_or_default();
        let sel = d.selected_index("items").unwrap_or(0);
        let (rows, keys) = self.settings_rows(&q);
        let desc = keys.get(sel.min(keys.len().saturating_sub(1))).and_then(|k| def(k)).map(|d| d.description).unwrap_or("No setting matches.");
        let d = self.dialog.as_mut().unwrap();
        d.set_items("items", rows, sel);
        d.set_label("desc", desc);
    }

    /// The settings dialog's events. True when it was the settings dialog.
    pub(super) fn settings_event(&mut self, r: &DialogResult) -> bool {
        if !self.dialog.as_ref().is_some_and(|d| d.kind == "settings") {
            return false;
        }
        match r {
            DialogResult::Changed(id) if id == "q" || id == "items" => self.settings_refresh(),
            DialogResult::Activated(_) => {
                let d = self.dialog.as_ref().unwrap();
                let (_, keys) = self.settings_rows(&d.value("q").unwrap_or_default());
                let Some(key) = d.selected_index("items").and_then(|i| keys.get(i)).copied() else { return true };
                let Some(def) = def(key) else { return true };
                match def.kind {
                    Kind::Bool => {
                        let on = self.setting_value(key) == "on";
                        self.setting_set(key, if on { "off" } else { "on" });
                        self.save_look();
                    }
                    Kind::Choice | Kind::Text => {
                        // A small dialog over this one; its answer comes back here.
                        let cur = self.setting_value(key);
                        let q = if def.kind == Kind::Choice {
                            let choices = self.setting_choices(key);
                            if choices.is_empty() {
                                self.say("Nothing to choose from yet");
                                return true;
                            }
                            let sel = choices.iter().position(|c| *c == cur).unwrap_or(0);
                            Dialog::new(&format!("setting:{key}"), def.label)
                                .body(ui::list("value", choices, sel).activates())
                                .buttons(vec![ui::button("yes", "O~K~", true), ui::button("cancel", "Cancel", false)])
                        } else {
                            Dialog::new(&format!("setting:{key}"), def.label)
                                .body(ui::input("value", &format!("{}:", def.label), &cur).chars(20))
                                .buttons(vec![ui::button("yes", "O~K~", true), ui::button("cancel", "Cancel", false)])
                        };
                        self.overwrite_q = Some(q);
                    }
                }
                self.settings_refresh();
            }
            DialogResult::Button(_) | DialogResult::Cancel => self.dialog = None,
            _ => {}
        }
        true
    }

    /// The answer from a setting's own little dialog.
    pub(super) fn setting_answer(&mut self, q: &Dialog, ok: bool) {
        let Some(key) = q.kind.strip_prefix("setting:") else { return };
        if ok {
            if let Some(v) = q.value("value") {
                self.setting_set(key, &v);
                self.save_look();
            }
        }
        self.settings_refresh();
    }
}

/// Auto save's choices, as VS Code's files.autoSave.
pub(super) const AUTO_SAVE: [&str; 3] = ["Off", "After Delay", "On Editor Change"];

/// Editing and saving settings (VS Code's).
pub(super) struct Prefs {
    pub auto_close: bool,
    pub format_on_save: bool,
    pub trim_on_save: bool,
    pub final_newline: bool,
    pub auto_save: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { auto_close: true, format_on_save: false, trim_on_save: false, final_newline: false, auto_save: "Off".into() }
    }
}
