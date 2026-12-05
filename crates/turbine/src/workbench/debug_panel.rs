//! The Run and Debug view as VS Code has it: a toolbar (continue, pause,
//! step over / into / out, restart, stop, and up / down the stack), call
//! stack frames to click (their variables show), and variables that open
//! to show their fields and elements.

use super::*;
use turbine_services::dap::Variable;
use turbine_ui::list::Row;

/// What a row of the Run and Debug view is.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum DbgRow {
    Other,
    Watch(usize),
    Breakpoint(PathBuf, u32),
    Watchpoint(usize),
    Frame(usize),
    /// A variable: its path (to stay open across stops) and reference
    /// (non-zero: it opens).
    Var(String, i64),
}

/// The toolbar's buttons: (plain glyph, icon-font glyph, command, tip).
const BAR: [(&str, &str, &str, &str); 9] = [
    ("▶", "\u{eacf}", "run.run", "Continue (F5) - or start debugging"),
    ("‖", "\u{ead1}", "run.pause", "Pause"),
    ("↷", "\u{ead6}", "run.step_over", "Step Over (F10)"),
    ("↓", "\u{ead4}", "run.step_into", "Step Into (F11)"),
    ("↑", "\u{ead5}", "run.step_out", "Step Out (Shift+F11)"),
    ("↻", "\u{ead2}", "run.restart", "Restart"),
    ("■", "\u{ead7}", "run.reset", "Stop"),
    ("▲", "\u{eaa1}", "run.frame_up", "Up the stack: the caller's frame"),
    ("▼", "\u{ea9a}", "run.frame_down", "Down the stack: back toward where it stopped"),
];

impl Workbench {
    /// The toolbar's buttons in the bar's row: (place, index into BAR).
    fn debug_bar_buttons(&self) -> Vec<(Rect, usize)> {
        let r = self.dbx.bar;
        (0..BAR.len()).map(|i| (Rect::new(r.x + 3 * i as i32 + i32::from(i >= 7), r.y, 3, 1), i)).filter(|(b, _)| b.right() <= r.right()).collect()
    }

    /// Whether a button does anything now.
    fn debug_bar_on(&self, i: usize) -> bool {
        let paused = self.debug.as_ref().is_some_and(|d| !d.client.running);
        let running = self.debug.as_ref().is_some_and(|d| d.client.running);
        match BAR[i].2 {
            "run.run" => self.debug.is_none() || paused,
            "run.pause" => running,
            "run.step_over" | "run.step_into" => self.debug.is_none() || paused,
            "run.step_out" => paused,
            "run.restart" | "run.reset" => self.debug.is_some(),
            "run.frame_up" => paused && self.debug.as_ref().is_some_and(|d| self.dbx.frame + 1 < d.frames.len()),
            "run.frame_down" => paused && self.dbx.frame > 0,
            _ => false,
        }
    }

    pub(super) fn draw_debug_bar(&mut self, c: &mut Canvas, r: Rect, theme: &Theme) {
        self.dbx.bar = r;
        let s = &theme.scheme;
        c.fill(r, " ", s.panel);
        for (b, i) in self.debug_bar_buttons() {
            let (plain, icon, cmd, _) = BAR[i];
            let on = self.debug_bar_on(i);
            let fg = if !on {
                vga::DARK_GRAY
            } else {
                match cmd {
                    "run.run" => vga::LIGHT_GREEN,
                    "run.reset" => vga::LIGHT_RED,
                    "run.restart" => vga::LIGHT_GREEN,
                    "run.pause" => vga::YELLOW,
                    _ => vga::LIGHT_CYAN,
                }
            };
            let g = if theme.style.icons { icon } else { plain };
            c.print(b.x + 1, b.y, g, Style::new(fg, s.panel.bg));
        }
    }

    /// A click on the toolbar's row. True when it was on a button.
    pub(super) fn debug_bar_click(&mut self, p: Point) -> bool {
        let Some((_, i)) = self.debug_bar_buttons().into_iter().find(|(b, _)| b.contains(p)) else { return false };
        if self.debug_bar_on(i) {
            self.run_command(BAR[i].2);
        }
        true
    }

    /// The toolbar button's tip under the mouse.
    pub(super) fn debug_bar_tip(&self, p: Point) -> Option<(Rect, String)> {
        if self.dbx.bar.w == 0 {
            return None;
        }
        self.debug_bar_buttons().into_iter().find(|(b, _)| b.contains(p)).map(|(b, i)| (b, BAR[i].3.to_string()))
    }

    /// Up (toward main) or down the stack.
    pub(super) fn frame_step(&mut self, up: bool) {
        let n = self.debug.as_ref().map_or(0, |d| d.frames.len());
        let k = if up { self.dbx.frame + 1 } else { self.dbx.frame.wrapping_sub(1) };
        if k < n {
            self.select_frame(k);
        }
    }

    /// Look at a frame: its place in the editor, its variables in the view.
    pub(super) fn select_frame(&mut self, k: usize) {
        let Some(d) = &mut self.debug else { return };
        let Some(f) = d.frames.get(k).cloned() else { return };
        self.dbx.frame = k;
        d.client.select_frame(f.id);
        self.eval_watches();
        if let Some(p) = &f.path {
            self.goto_file(p, Some((f.line as usize).saturating_sub(1)), 0);
        }
        self.update_debug_view();
    }

    /// A row clicked (or Enter on it).
    pub(super) fn debug_row_activate(&mut self, i: usize) {
        // (While the AI works, looking only: another frame would change
        // where its evaluations happen, and the editor in front.)
        let ai_busy = self.ai_working() && !self.driver.paused;
        match self.dbx.rows.get(i).cloned() {
            Some(DbgRow::Frame(_)) if ai_busy => {
                self.lock_flash = Some(Instant::now());
                self.say("The AI is working: pause it (the lock) to look at another frame");
            }
            Some(DbgRow::Frame(k)) => self.select_frame(k),
            Some(DbgRow::Breakpoint(..)) if ai_busy => self.lock_flash = Some(Instant::now()),
            Some(DbgRow::Breakpoint(p, l)) => self.goto_file(&p, Some(l as usize - 1), 0),
            Some(DbgRow::Var(key, r)) if r != 0 => {
                if !self.dbx.expanded.remove(&key) {
                    self.dbx.expanded.insert(key);
                }
                self.update_debug_view();
            }
            _ => {}
        }
    }

    /// A variable's children came.
    pub(super) fn debug_children(&mut self, id: i64, vars: Vec<Variable>) {
        if let Some(r) = self.dbx.child_wait.remove(&id) {
            self.dbx.children.insert(r, vars);
            self.update_debug_view();
        }
    }

    /// A stop: what was fetched for the last one is stale.
    pub(super) fn debug_stopped_reset(&mut self) {
        self.dbx.frame = 0;
        self.dbx.children.clear();
        self.dbx.child_wait.clear();
    }
}

/// Rows for variables (and, for each opened one, its children), and the
/// references whose children are still to fetch.
pub(super) fn var_rows(vars: &[Variable], parent: &str, depth: u16, dbx: &debug_more::DebugExtra, rows: &mut Vec<(Row, DbgRow)>, need: &mut Vec<i64>) {
    for v in vars {
        let key = format!("{parent}/{}", v.name);
        let value = if v.value.trim().is_empty() { "{…}" } else { v.value.as_str() };
        let t = format!("{} = {value}", v.name);
        let mut row = Row::new(t).indent(depth).detail(v.kind.clone()).syntax(super::shell::named_value(&v.name, " = ", value));
        let open = v.reference != 0 && dbx.expanded.contains(&key);
        if v.reference != 0 {
            row = row.icon(if open { "▾" } else { "▸" });
        }
        rows.push((row, DbgRow::Var(key.clone(), v.reference)));
        if open {
            match dbx.children.get(&v.reference) {
                Some(kids) => var_rows(kids, &key, depth + 1, dbx, rows, need),
                None => {
                    rows.push((Row::new("…").indent(depth + 1).fg(vga::LIGHT_GRAY), DbgRow::Other));
                    if !dbx.child_wait.values().any(|r| *r == v.reference) {
                        need.push(v.reference);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn var(name: &str, value: &str, reference: i64) -> Variable {
        Variable { name: name.into(), value: value.into(), kind: String::new(), reference }
    }

    #[test]
    fn variables_open_to_show_their_fields() {
        let mut dbx = debug_more::DebugExtra::default();
        let vars = vec![var("game", "", 7), var("k", "0", 0)];
        let (mut rows, mut need) = (Vec::new(), Vec::new());
        var_rows(&vars, "Locals", 1, &dbx, &mut rows, &mut need);
        assert_eq!(rows[0].0.text, "game = {…}");
        assert_eq!((rows[0].0.icon.as_str(), rows[1].0.icon.as_str()), ("▸", ""));
        assert!(need.is_empty(), "shut: nothing fetched");
        // Opened: its children asked for, "…" until they come.
        dbx.expanded.insert("Locals/game".into());
        let (mut rows, mut need) = (Vec::new(), Vec::new());
        var_rows(&vars, "Locals", 1, &dbx, &mut rows, &mut need);
        assert_eq!((need, rows[1].0.text.as_str(), rows[0].0.icon.as_str()), (vec![7], "…", "▾"));
        // They came: shown under it, a level in.
        dbx.children.insert(7, vec![var("frame", "60", 0), var("lives", "3", 0)]);
        let (mut rows, mut need) = (Vec::new(), Vec::new());
        var_rows(&vars, "Locals", 1, &dbx, &mut rows, &mut need);
        let t: Vec<&str> = rows.iter().map(|r| r.0.text.as_str()).collect();
        assert_eq!(t, ["game = {…}", "frame = 60", "lives = 3", "k = 0"]);
        assert_eq!(rows[1].0.indent, 2);
        assert_eq!(rows[1].1, DbgRow::Var("Locals/game/frame".into(), 0));
    }
}
