//! Emmet in the editors (crate::emmet does the expanding): Tab after an
//! abbreviation in HTML, JSX/TSX, Vue, Svelte, CSS, SCSS and Less expands
//! it; Edit > Emmet: Expand Abbreviation does so for any word. Tab still
//! indents, takes an AI suggestion and moves through a selection as before.

use super::*;
use crate::emmet;

enum Mode {
    Html { jsx: bool },
    Css,
}

impl Workbench {
    /// Expand the abbreviation before the cursor. `force`: any word (the
    /// command), not only what looks like Emmet (Tab). True when it did.
    pub(super) fn emmet_expand(&mut self, force: bool) -> bool {
        let Some(i) = self.editor_index() else { return false };
        let w = &mut self.windows[i];
        if w.special.is_some() || w.term.is_some() || w.ed.selection().is_some() || w.ed.ghost.is_some() || !w.ed.cursors.is_empty() {
            return false;
        }
        let ext = w.ed.doc.path.as_ref().and_then(|p| p.extension()).map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mode = match w.lang.as_deref() {
            Some("html" | "vue" | "svelte") => Mode::Html { jsx: false },
            Some("tsx" | "jsx") => Mode::Html { jsx: true },
            Some("javascript" | "typescript") if matches!(ext.as_str(), "jsx" | "tsx") => Mode::Html { jsx: true },
            Some("css" | "scss" | "less" | "sass") => Mode::Css,
            _ => return false,
        };
        let ed = &mut w.ed;
        let line = ed.doc.rope.char_to_line(ed.cursor);
        let start_of_line = ed.doc.rope.line_to_char(line);
        let col = ed.cursor - start_of_line;
        let text = ed.doc.line(line);
        // (At a word's end only: not in the middle of one.)
        if text.chars().nth(col).is_some_and(|c| c.is_alphanumeric() || c == '_') {
            return false;
        }
        let base: String = text.chars().take_while(|c| c.is_whitespace()).collect();
        let (width, spaces, _) = turbine_ui::editor::indentation();
        let unit = if spaces { " ".repeat(width) } else { "\t".to_string() };
        let (start, out) = match mode {
            Mode::Html { jsx } => {
                let Some(start) = emmet::html_abbr_start(&text, col) else { return false };
                let abbr: String = text.chars().skip(start).take(col - start).collect();
                if !force && !emmet::html_worthy(&abbr) {
                    return false;
                }
                let Some(out) = emmet::expand_html(&abbr, &unit, &base, jsx) else { return false };
                (start, out)
            }
            Mode::Css => {
                // (Only inside a rule's braces: a selector typed stays.)
                let before = ed.doc.rope.slice(..ed.cursor).to_string();
                if !force && before.matches('{').count() <= before.matches('}').count() {
                    return false;
                }
                let Some(start) = emmet::css_abbr_start(&text, col) else { return false };
                let abbr: String = text.chars().skip(start).take(col - start).collect();
                let Some(out) = emmet::expand_css(&abbr, &base) else { return false };
                (start, out)
            }
        };
        let at = out.find('|').unwrap_or(out.len());
        let caret = out[..at].chars().count();
        let ins = out.replacen('|', "", 1);
        let from = start_of_line + start;
        let cur = ed.cursor;
        ed.doc.break_undo_group();
        ed.doc.replace(from, cur, &ins, cur);
        ed.doc.break_undo_group();
        ed.cursor = from + caret;
        ed.anchor = None;
        true
    }
}
