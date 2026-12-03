//! Vim's keys for what the editor around the text does (the vim engine,
//! turbine-vi, edits the text): scrolling (Ctrl-D/U/F/B/E/Y, zz zt zb,
//! H M L), folds (za zc zo zR zM), the language server (gd gD gy gr gi K
//! Ctrl-]), problems and changes ([d ]d [c ]c [m ]m), editors (gt gT), the
//! jump list (Ctrl-O, Ctrl-I / Tab), comments (gcc; gc on a selection), and
//! what's under the cursor (gx a link, gf a file). Only in Normal mode (gc
//! in Visual too) with no operator waiting, so dd, gg, gu… stay vim's.

use super::*;

/// A key as vim names it ("d", "<C-d>").
fn vim_name(k: &KeyEvent) -> Option<String> {
    match k.key {
        Key::Char(c) if k.mods.ctrl && !k.mods.alt => Some(format!("<C-{}>", c.to_ascii_lowercase())),
        Key::Char(c) if !k.mods.alt => Some(c.to_string()),
        Key::Tab if k.mods == Mods::NONE => Some("<Tab>".into()),
        _ => None,
    }
}

/// The keys this layer takes (with what's pending before them), as the
/// commands they run ("" for the ones done here).
const KEYS: &[(&str, &str)] = &[
    ("<C-d>", ""), ("<C-u>", ""), ("<C-f>", ""), ("<C-b>", ""), ("<C-e>", ""), ("<C-y>", ""),
    ("H", ""), ("M", ""), ("L", ""), ("zz", ""), ("zt", ""), ("zb", ""),
    ("za", ""), ("zc", "view.fold"), ("zo", "view.unfold"), ("zR", "view.unfold_all"), ("zM", "view.fold_all"),
    ("gd", "go.definition"), ("gD", "go.definition"), ("<C-]>", "go.definition"), ("gy", "go.type_definition"),
    ("gr", "go.references"), ("gI", "go.implementation"), ("K", "lsp.hover"),
    ("[d", "go.prev_problem"), ("]d", "go.next_problem"), ("[c", "go.prev_change"), ("]c", "go.next_change"),
    ("[m", "go.prev_def"), ("]m", "go.next_def"),
    ("gt", "editor.next"), ("gT", "editor.prev"),
    ("<C-o>", "go.back"), ("<C-i>", "go.forward"), ("<Tab>", "go.forward"),
    ("gcc", "edit.comment"), ("gx", ""), ("gf", ""),
];

impl Workbench {
    /// One of those keys, for the front editor's vim: done. True when taken.
    pub(super) fn vim_host_key(&mut self, k: &KeyEvent) -> bool {
        let Some(name) = vim_name(k) else { return false };
        let Some(w) = self.windows.last() else { return false };
        let Some(s) = &w.vim else { return false };
        let mode = s.vi.mode_name();
        let pending = s.vi.pending.clone();
        // (Prefixes vim itself has no use for, held here: z [ ] gc.)
        let held = std::mem::take(&mut self.vim_hold);
        let seq = format!("{held}{pending}{name}");
        // (gc on a selection: the lines commented.)
        if matches!(mode, "VISUAL" | "V-LINE") && seq == "gc" {
            self.vim_clear_pending();
            self.run_command("edit.comment");
            self.vim_escape();
            return true;
        }
        if mode != "NORMAL" {
            return false;
        }
        if ["z", "[", "]", "gc"].contains(&seq.as_str()) {
            self.vim_clear_pending();
            self.vim_hold = seq;
            return true;
        }
        // (A prefix of one of them vim knows (g): vim keeps it pending.)
        let Some(&(_, cmd)) = KEYS.iter().find(|(s, _)| *s == seq) else { return false };
        self.vim_clear_pending();
        if !cmd.is_empty() {
            self.run_command(cmd);
            return true;
        }
        let Some(w) = self.windows.last_mut() else { return true };
        let ed = &mut w.ed;
        let h = ed.area().h.max(1);
        let (line, _) = ed.cursor_line_col();
        let first_non_blank = |ed: &EditorView, l: usize| {
            let start = ed.doc.rope.line_to_char(l);
            start + ed.doc.line(l).chars().take_while(|c| c.is_whitespace()).count()
        };
        let last = ed.doc.len_lines().saturating_sub(1);
        match seq.as_str() {
            // (Half a page / a page: the view and the cursor together.)
            "<C-d>" | "<C-u>" | "<C-f>" | "<C-b>" => {
                let n = if seq == "<C-d>" || seq == "<C-u>" { (h / 2).max(1) } else { (h - 2).max(1) } as usize;
                let down = seq == "<C-d>" || seq == "<C-f>";
                let to = if down { (line + n).min(last) } else { line.saturating_sub(n) };
                ed.scroll_y = if down { (ed.scroll_y + n).min(last) } else { ed.scroll_y.saturating_sub(n) };
                ed.cursor = first_non_blank(ed, to);
                ed.anchor = None;
                ed.ensure_cursor_visible();
            }
            // (A line of the view; the cursor stays unless it'd leave it.)
            "<C-e>" | "<C-y>" => {
                ed.scroll_y = if seq == "<C-e>" { (ed.scroll_y + 1).min(last) } else { ed.scroll_y.saturating_sub(1) };
                let top = ed.scroll_y;
                let bottom = (ed.scroll_y + h as usize).saturating_sub(1).min(last);
                if line < top {
                    ed.cursor = first_non_blank(ed, top);
                } else if line > bottom {
                    ed.cursor = first_non_blank(ed, bottom);
                }
            }
            "H" | "M" | "L" => {
                let top = ed.scroll_y;
                let bottom = (ed.scroll_y + h as usize).saturating_sub(1).min(last);
                let to = match seq.as_str() {
                    "H" => top,
                    "M" => (top + bottom) / 2,
                    _ => bottom,
                };
                ed.cursor = first_non_blank(ed, to);
            }
            "zz" => ed.scroll_y = line.saturating_sub(h as usize / 2),
            "zt" => ed.scroll_y = line,
            "zb" => ed.scroll_y = line.saturating_sub(h as usize - 1),
            "za" => {
                let folded = ed.folds.keys().any(|&a| a == line) || ed.folds.iter().any(|(&a, &b)| line > a && line <= b);
                self.run_command(if folded { "view.unfold" } else { "view.fold" });
            }
            "gx" | "gf" => {
                let word = Self::word_under_cursor(ed);
                if seq == "gx" || word.starts_with("http://") || word.starts_with("https://") {
                    if word.contains("://") {
                        self.open_in_browser(&word);
                    } else {
                        self.say("No link under the cursor");
                    }
                } else {
                    let base = w.ed.doc.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| self.shell.explorer.root.clone());
                    let p = if Path::new(&word).is_absolute() { PathBuf::from(&word) } else { base.join(&word) };
                    if p.is_file() {
                        self.open_path(&p);
                    } else {
                        self.say(format!("No file {word}"));
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// The non-blank run under the cursor (a path, a link), its brackets
    /// and quotes left off.
    fn word_under_cursor(ed: &EditorView) -> String {
        let (line, _) = ed.cursor_line_col();
        let text = ed.doc.line(line);
        let start = ed.doc.rope.line_to_char(line);
        let at = ed.cursor.saturating_sub(start);
        let chars: Vec<char> = text.chars().collect();
        let stop = |c: char| c.is_whitespace() || "\"'<>()[]{},;`".contains(c);
        let mut a = at.min(chars.len());
        while a > 0 && !stop(chars[a - 1]) {
            a -= 1;
        }
        let mut b = at.min(chars.len());
        while b < chars.len() && !stop(chars[b]) {
            b += 1;
        }
        chars[a..b].iter().collect::<String>().trim_end_matches(['.', ':']).to_string()
    }

    /// What vim had pending goes (this layer took the keys).
    fn vim_clear_pending(&mut self) {
        if let Some(s) = self.windows.last_mut().and_then(|w| w.vim.as_mut()) {
            s.vi.pending.clear();
            s.vi.clear_keys();
        }
    }

    /// Back to Normal mode (after gc on a selection).
    fn vim_escape(&mut self) {
        let Some(w) = self.windows.last_mut() else { return };
        let Some(s) = w.vim.as_mut() else { return };
        let _ = vim::key(&mut w.ed, s, &KeyEvent::plain(Key::Esc));
    }
}
