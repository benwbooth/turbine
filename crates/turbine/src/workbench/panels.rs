//! Two of VS Code's views: the Problems view's filter (a text field and
//! the errors / warnings / infos toggles on its first row), and Open
//! Editors (a section under the Explorer listing every open editor, by
//! group, unsaved ones marked; a click brings one to the front, Delete or
//! its × closes it).

use super::*;
use crate::dock::Tab;
use shell::Focus;
use turbine_ui::list::{ListOut, Row};

/// The Problems view's filter.
pub(super) struct ProblemsFilter {
    pub input: LineInput,
    pub in_field: bool,
    /// Errors, warnings, the rest (infos and hints) shown.
    pub show: [bool; 3],
}

impl Default for ProblemsFilter {
    fn default() -> Self {
        ProblemsFilter { input: LineInput::default(), in_field: false, show: [true; 3] }
    }
}

impl ProblemsFilter {
    /// Whether a problem shows: its severity's toggle on, and the text's
    /// words all in its message or file (a word starting with ! must not
    /// be), ignoring case.
    pub fn keeps(&self, severity: u8, message: &str, file: &str) -> bool {
        let k = match severity {
            1 => 0,
            2 => 1,
            _ => 2,
        };
        if !self.show[k] {
            return false;
        }
        let hay = format!("{} {}", message.to_lowercase(), file.to_lowercase());
        self.input.text.split_whitespace().all(|w| match w.strip_prefix('!') {
            Some(not) if !not.is_empty() => !hay.contains(&not.to_lowercase()),
            _ => hay.contains(&w.to_lowercase()),
        })
    }
}

/// The toggles on the filter's row: (place, which, label).
fn toggles(row: Rect, counts: [usize; 3]) -> Vec<(Rect, usize, String)> {
    let labels = [format!("■ {}", counts[0]), format!("▲ {}", counts[1]), format!("i {}", counts[2])];
    let mut x = row.right();
    let mut out = Vec::new();
    for (k, l) in labels.into_iter().enumerate().rev() {
        let w = str_width(&l) as i32 + 2;
        x -= w + 1;
        out.push((Rect::new(x, row.y, w, 1), k, l));
    }
    out.reverse();
    out
}

impl Workbench {
    /// Every problem's severity count, filtered or not.
    fn problem_counts(&self) -> [usize; 3] {
        let mut n = [0; 3];
        let mut add = |s: u8| n[match s {
            1 => 0,
            2 => 1,
            _ => 2,
        }] += 1;
        for w in self.windows.iter().filter(|w| w.term.is_none()) {
            for d in &w.ed.diagnostics {
                add(d.severity);
            }
        }
        for (_, probs) in self.closed_file_problems() {
            for p in probs {
                add(p.severity);
            }
        }
        n
    }

    /// The filter's row: the field, then the toggles at the right.
    pub(super) fn draw_problems_filter(&mut self, c: &mut Canvas, row: Rect, theme: &Theme, focused: bool) {
        let s = &theme.scheme;
        let counts = self.problem_counts();
        let tg = toggles(row, counts);
        let field_w = tg.first().map_or(row.w, |t| t.0.x - row.x - 1).max(8);
        let f = &self.shell.pfilter;
        f.input.draw(c, Rect::new(row.x, row.y, field_w, 1), theme, focused && f.in_field, "Filter (text, !exclude)");
        for (r, k, l) in tg {
            let colour = [vga::LIGHT_RED, vga::YELLOW, vga::LIGHT_CYAN][k];
            let st = if f.show[k] { Style { fg: colour, ..s.input } } else { Style { fg: s.menu_disabled.fg, ..s.panel } };
            c.print(r.x, r.y, &format!(" {l} "), st);
        }
    }

    /// A click on the filter's row: a toggle, else the field.
    pub(super) fn problems_filter_click(&mut self, m: &MouseEvent, row: Rect) {
        if !matches!(m.kind, MouseKind::Down(Button::Left)) {
            return;
        }
        let counts = self.problem_counts();
        if let Some((_, k, _)) = toggles(row, counts).into_iter().find(|t| t.0.contains(m.pos)) {
            self.shell.pfilter.show[k] = !self.shell.pfilter.show[k];
        } else {
            self.shell.pfilter.in_field = true;
        }
        self.shell.focus = Focus::View(Tab::Problems);
    }

    /// Keys for the Problems view: its field's while it has them (Esc
    /// clears it, Down or Enter goes to the list); Ctrl+F to the field.
    pub(super) fn problems_key(&mut self, k: &KeyEvent) {
        let f = &mut self.shell.pfilter;
        if f.in_field {
            if k.is(Key::Esc, Mods::NONE) {
                if f.input.text.is_empty() {
                    f.in_field = false;
                } else {
                    f.input.set("");
                }
            } else if k.is(Key::Down, Mods::NONE) || k.is(Key::Enter, Mods::NONE) || k.is(Key::Tab, Mods::NONE) {
                f.in_field = false;
            } else {
                f.input.key(k);
            }
            return;
        }
        if k.is_ctrl('f') {
            f.in_field = true;
            return;
        }
        // (Up from the first row: the field.)
        if k.is(Key::Up, Mods::NONE) && self.shell.problems.selected == 0 {
            self.shell.pfilter.in_field = true;
            return;
        }
        if let ListOut::Activated(i) = self.shell.problems.key(k) {
            self.problem_goto(i);
        }
    }

    // ---- Open Editors -------------------------------------------------------------------

    /// The open editors, by group (a heading each when there are several).
    pub(super) fn update_open_editors(&mut self) {
        let mut rows = Vec::new();
        let mut ids = Vec::new();
        let mut groups = Vec::new();
        self.groups.tree.leaves(&mut groups);
        let several = groups.len() > 1;
        let front = self.editor_index().map(|i| self.windows[i].win.id);
        let mut sel = None;
        for (n, g) in groups.iter().enumerate() {
            if several {
                rows.push(Row::new(format!("Group {}", n + 1)).heading());
                ids.push(None);
            }
            for id in self.group_windows(*g) {
                let Some(w) = self.windows.iter().find(|w| w.win.id == id && w.dock.is_none() && w.term.is_none()) else { continue };
                let dir = w.ed.doc.path.as_ref().and_then(|p| p.parent()).map(|d| d.strip_prefix(&self.shell.explorer.root).unwrap_or(d).display().to_string()).unwrap_or_default();
                let mark = if w.ed.doc.dirty { "●" } else { "×" };
                let mut row = Row::new(w.name()).icon(mark).detail(dir);
                if several {
                    row = row.indent(1);
                }
                if Some(id) == front {
                    sel = Some(rows.len());
                    row = row.bold();
                }
                rows.push(row);
                ids.push(Some(id));
            }
        }
        if rows.is_empty() {
            rows.push(Row::new("No open editors"));
            ids.push(None);
        }
        // (As tall as its list, up to ten rows, as VS Code's.)
        if let Some(s) = self.shell.dock.sections.iter_mut().find(|s| s.0 == Tab::OpenEditors) {
            s.2 = rows.len().clamp(1, 10) as i32;
        }
        let changed = ids != self.shell.open_editor_ids || rows.len() != self.shell.open_editors.rows.len() || rows.iter().zip(&self.shell.open_editors.rows).any(|(a, b)| a.text != b.text || a.icon != b.icon || a.bold != b.bold);
        if changed {
            self.shell.open_editors.set_rows(rows);
            self.shell.open_editor_ids = ids;
        }
        // (The front editor's row chosen, unless the list has the keys.)
        if let Some(s) = sel {
            if self.shell.focus != Focus::View(Tab::OpenEditors) && self.shell.open_editors.selected != s {
                self.shell.open_editors.select(s);
            }
        }
    }

    /// Bring an Open Editors row's editor to the front.
    fn open_editor_show(&mut self, i: usize, focus: bool) {
        let Some(Some(id)) = self.shell.open_editor_ids.get(i).copied() else { return };
        self.activate_pane(id);
        if !focus {
            self.shell.focus = Focus::View(Tab::OpenEditors);
        }
    }

    fn open_editor_close(&mut self, i: usize) {
        let Some(Some(id)) = self.shell.open_editor_ids.get(i).copied() else { return };
        self.tab_target = Some(id);
        self.run_command("tab.close");
    }

    pub(super) fn open_editors_key(&mut self, k: &KeyEvent) {
        if k.is(Key::Delete, Mods::NONE) {
            let i = self.shell.open_editors.selected;
            self.open_editor_close(i);
            return;
        }
        match self.shell.open_editors.key(k) {
            ListOut::Selected(i) => self.open_editor_show(i, false),
            ListOut::Activated(i) => self.open_editor_show(i, true),
            _ => {}
        }
    }

    /// A click in Open Editors: its × (or ●) closes, elsewhere shows.
    pub(super) fn open_editors_mouse(&mut self, m: &MouseEvent) {
        let l = &self.shell.open_editors;
        let row = l.scroll + (m.pos.y - l.area.y).max(0) as usize;
        let indent = l.rows.get(row).map_or(0, |r| r.indent as i32 * 2);
        let on_mark = matches!(m.kind, MouseKind::Down(Button::Left)) && m.pos.x <= l.area.x + 2 + indent && self.shell.open_editor_ids.get(row).is_some_and(|i| i.is_some());
        if on_mark {
            self.open_editor_close(row);
            return;
        }
        match self.shell.open_editors.mouse(m) {
            ListOut::Selected(i) => self.open_editor_show(i, false),
            ListOut::Activated(i) => self.open_editor_show(i, true),
            _ => {}
        }
    }
}

// ---- split terminals ------------------------------------------------------------------

impl Workbench {
    /// The terminal whose tab `id` shares (itself when it has its own).
    pub(super) fn term_lead(&self, id: u32) -> u32 {
        self.term_split.get(&id).copied().unwrap_or(id)
    }

    /// The splits beside a tab's terminal, in the order they were made.
    pub(super) fn term_members(&self, lead: u32) -> Vec<u32> {
        let mut v: Vec<u32> = self.term_split.iter().filter(|(_, l)| **l == lead).map(|(m, _)| *m).collect();
        v.sort();
        v
    }

    /// Each split terminal's (tab's terminal, place, how many share it),
    /// the tab's own terminal included.
    pub(super) fn term_split_places(&self) -> HashMap<u32, (u32, usize, usize)> {
        let mut out = HashMap::new();
        let leads: HashSet<u32> = self.term_split.values().copied().collect();
        for lead in leads {
            let ms = self.term_members(lead);
            let n = ms.len() + 1;
            out.insert(lead, (lead, 0, n));
            for (k, m) in ms.into_iter().enumerate() {
                out.insert(m, (lead, k + 1, n));
            }
        }
        out
    }

    /// Closed terminals leave their groups; a group whose tab's terminal
    /// closed is led by its next one (which takes the tab).
    pub(super) fn tidy_term_splits(&mut self, alive: &HashSet<u32>) {
        self.term_split.retain(|m, _| alive.contains(m));
        let gone: BTreeSet<u32> = self.term_split.values().copied().filter(|l| !alive.contains(l)).collect();
        for lead in gone {
            let mut ms = self.term_members(lead);
            let new = ms.remove(0);
            self.term_split.remove(&new);
            for m in ms {
                self.term_split.insert(m, new);
            }
            if self.shell.dock.bottom.current() == Some(Tab::Pane(lead)) || self.shell.dock.bottom.current().is_none() {
                self.shell.dock.add(Side::Bottom, Tab::Pane(new));
            }
        }
    }

    /// Terminal > Split Terminal: another terminal beside the one in the
    /// panel (sharing its tab); a new one when there's none there.
    pub(super) fn split_terminal(&mut self) {
        let lead = match self.shell.dock.bottom.current() {
            Some(Tab::Pane(id)) if self.windows.iter().any(|w| w.win.id == id && w.term.is_some()) => Some(self.term_lead(id)),
            _ => self.windows.iter().rev().find(|w| w.term.is_some() && w.dock == Some(Side::Bottom)).map(|w| self.term_lead(w.win.id)),
        };
        self.new_terminal(Vec::new());
        let Some(id) = self.windows.last().map(|w| w.win.id) else { return };
        if let Some(lead) = lead {
            self.term_split.insert(id, lead);
        }
        self.layout_dock();
        self.shell.dock.show(Tab::Pane(lead.unwrap_or(id)));
        self.activate_pane(id);
        self.layout_dock();
    }

    /// The keys to the next (or previous) terminal in the group shown.
    pub(super) fn focus_term_split(&mut self, by: isize) {
        let Some(Tab::Pane(lead)) = self.shell.dock.bottom.current() else { return };
        let mut all = vec![lead];
        all.extend(self.term_members(lead));
        let now = self.windows.last().map(|w| w.win.id);
        let at = all.iter().position(|id| Some(*id) == now).unwrap_or(0) as isize;
        let to = (at + by).rem_euclid(all.len() as isize) as usize;
        self.activate_pane(all[to]);
    }
}
