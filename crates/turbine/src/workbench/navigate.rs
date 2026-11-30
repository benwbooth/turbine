//! More of VS Code's Go menu: Next and Previous Change (the gutter's
//! changed blocks since the last commit) and Last Edit Location.

use super::*;

impl Workbench {
    /// The front editor's place, when its text changed since the last
    /// look: Last Edit Location goes back to it.
    pub(super) fn note_edit(&mut self) {
        let Some(i) = self.editor_index() else { return };
        let w = &self.windows[i];
        let Some(p) = w.ed.doc.path.clone() else { return };
        let v = (w.win.id, w.ed.doc.version);
        // (Auto save On Editor Change: the one left behind, saved.)
        if let Some((prev, _)) = self.edit_seen.filter(|(prev, _)| *prev != v.0) {
            if self.prefs.auto_save == "On Editor Change" {
                self.save_window(prev);
            }
        }
        let w = &self.windows[i];
        match self.edit_seen {
            Some((id, ver)) if id == v.0 && ver != v.1 => self.edit_place = Some((p, w.ed.cursor)),
            _ => {}
        }
        self.edit_seen = Some(v);
    }

    /// Go commands of this file's (true: it was one).
    pub(super) fn go_command(&mut self, cmd: &str) -> bool {
        match cmd {
            "go.next_change" | "go.prev_change" => {
                let Some(i) = self.editor_index() else { return true };
                let ed = &mut self.windows[i].ed;
                let marks = &ed.git_marks;
                // (Each changed block's first line.)
                let starts: Vec<usize> = (0..marks.len()).filter(|&l| marks[l] != 0 && (l == 0 || marks[l - 1] != marks[l])).collect();
                if starts.is_empty() {
                    self.say("No changes in this file");
                    return true;
                }
                let line = ed.cursor_line_col().0;
                let to = if cmd == "go.next_change" {
                    starts.iter().copied().find(|&l| l > line).unwrap_or(starts[0])
                } else {
                    starts.iter().rev().copied().find(|&l| l < line).unwrap_or(*starts.last().unwrap())
                };
                let to = to.min(ed.doc.len_lines().saturating_sub(1));
                ed.cursor = ed.doc.rope.line_to_char(to);
                ed.anchor = None;
            }
            "go.last_edit" => {
                let Some((p, at)) = self.edit_place.clone() else {
                    self.say("No edit yet");
                    return true;
                };
                self.nav_push();
                self.goto_file(&p, None, 0);
                if let Some(i) = self.editor_index() {
                    let ed = &mut self.windows[i].ed;
                    ed.cursor = at.min(ed.doc.rope.len_chars());
                    ed.anchor = None;
                }
            }
            _ => return false,
        }
        true
    }
}
