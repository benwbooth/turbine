//! The workbench's Cursor-style shell: the docked parts (side bars and the
//! panel) and their views, the editor tabs, and the keys, clicks and
//! commands for them. See `crate::dock` for the geometry.

use super::*;
use super::sections;
use super::docview;
use crate::dock::{Dock, Layout, Tab};
use crate::palette::{self, Palette, Pick};
use std::collections::HashMap;
use turbine_ui::list::{ListOut, Row};

/// Where typing goes, besides dialogs and menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Focus {
    /// The active window (an editor, or a docked terminal or log).
    Editors,
    /// A side bar or panel view.
    View(Tab),
    /// The AI chat's question field.
    Chat,
    /// The editor's find box.
    Find,
    /// Ctrl+K's prompt box.
    Inline,
}

/// The views' state.
pub(super) struct Shell {
    pub dock: Dock,
    pub focus: Focus,
    pub explorer: Explorer,
    pub outline: Outline,
    pub timeline: sections::Timeline,
    /// A section header being dragged: (section, from row, its size then).
    pub section_drag: Option<(usize, i32, i32)>,
    pub search: Search,
    pub scm: Scm,
    pub problems: ListView,
    /// The Problems view's filter field and toggles.
    pub pfilter: super::panels::ProblemsFilter,
    /// Open Editors (a section under the Explorer): its rows' windows.
    pub open_editors: ListView,
    pub open_editor_ids: Vec<Option<u32>>,
    /// Where each Problems row goes (None for a file's heading).
    pub problem_at: Vec<Option<(PathBuf, usize, usize)>>,
    pub problem_count: (usize, usize),
    pub debug_view: ListView,
    pub extensions: Extensions,
    /// The AI box (chat_box.rs).
    pub chat_box: crate::chat_box::ChatBox,
    /// The editor whose file the Explorer last showed.
    pub revealed: Option<(u32, Option<PathBuf>)>,
    /// Places of the editor tabs from the last layout: (window id, tab, ×).
    pub editor_tab_rects: Vec<(u32, Rect, Rect)>,
    /// The command palette / quick open, while it's up.
    pub palette: Option<Palette>,
    /// The project came from the command line (else the last one returns).
    pub explicit_project: bool,
    /// The chat sends to the agent (which works the UI) instead of asking.
    pub chat_agent: bool,
    /// Long lines wrap (new editors too).
    pub word_wrap: bool,
    pub word_wrap_column: usize,
    /// The preview tab (VS Code's): a file clicked once in the Explorer
    /// opens here and the next one replaces it, until it's kept (edited,
    /// double-clicked, or its tab double-clicked).
    pub preview_tab: Option<u32>,
    /// The last click on an editor tab (a double click keeps a preview).
    pub tab_click: Option<(u32, Instant)>,
    /// The tabs that didn't fit: "▼ n" (its place, how many), and its list.
    pub tab_more: Vec<(Rect, usize, u32)>,
    /// The tab row scrolled by the wheel: the first tab shown, while the
    /// front editor stays the one it was then.
    pub tab_scroll: Option<(usize, Option<u32>)>,
    /// The breadcrumbs scrolled by the wheel: cells from their start, for
    /// that window.
    pub crumb_scroll: Option<(i32, u32)>,
    /// How far the breadcrumbs can scroll (cells), as last laid out.
    pub crumb_max: i32,
    pub tab_menu: Option<(turbine_ui::popup::ListPopup, Vec<u32>, Point)>,
    /// The cursor: "Block", "Underline" or "Bar", and whether it blinks.
    pub cursor_style: String,
    pub cursor_blink: bool,
    /// Spaces, tabs and line ends shown faintly.
    pub show_whitespace: bool,
    /// Brackets coloured by depth, and the cursor's pair marked (Settings).
    pub rainbow_brackets: bool,
    pub indent_guides: bool,
    pub match_brackets: bool,
    /// The app draws its own title bar (the menu bar row: title, buttons).
    pub own_title_bar: bool,
    /// With Turbine's own title bar: a row of its own for the title above
    /// the menus (the whole row moves the window).
    pub title_row: bool,
    /// The status line shows (View > Appearance > Status Bar).
    pub status_bar: bool,
    /// Zen mode's saved layout (the side bar, panel, secondary side bar,
    /// status bar and whether full screen was on before it), while it's on.
    pub zen: Option<(bool, bool, bool, bool, bool)>,
    /// Full screen (the desktop app's window).
    pub full_screen: bool,
    /// The last Esc, for Zen mode's Esc Esc.
    pub last_esc: Option<Instant>,
    /// Each mirror group's document as last synced: (version, dirty, path).
    pub mirrored: HashMap<u32, (u64, bool, Option<PathBuf>)>,
    /// The breadcrumbs from the last layout: their places, labels and where
    /// each goes.
    pub crumbs: Vec<(Rect, String, Crumb)>,
    /// Editors show a minimap (None: as the control style says).
    pub minimap: Option<bool>,
    /// Editors keep the first lines of the blocks they're scrolled into at
    /// the top (VS Code's Sticky Scroll).
    pub sticky_scroll: bool,
    /// Editors number their lines (None: as the control style says).
    pub line_numbers: Option<bool>,
}

/// Where a breadcrumb goes.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Crumb {
    Folder(PathBuf),
    File,
    Symbol(usize),
}

impl Shell {
    pub fn new(root: PathBuf, explicit_project: bool) -> Shell {
        Shell {
            dock: Dock::default(),
            focus: Focus::Editors,
            explorer: Explorer::new(root),
            outline: Outline::default(),
            timeline: sections::Timeline::default(),
            section_drag: None,
            search: Search::default(),
            scm: Scm::default(),
            problems: ListView::new(),
            pfilter: Default::default(),
            open_editors: ListView::new(),
            open_editor_ids: Vec::new(),
            problem_at: Vec::new(),
            problem_count: (0, 0),
            debug_view: ListView::new(),
            extensions: Extensions::default(),
            chat_box: Default::default(),
            revealed: None,
            editor_tab_rects: Vec::new(),
            palette: None,
            explicit_project,
            chat_agent: false,
            word_wrap: false,
            word_wrap_column: 90,
            preview_tab: None,
            tab_click: None,
            tab_more: Vec::new(),
            tab_menu: None,
            tab_scroll: None,
            crumb_scroll: None,
            crumb_max: 0,
            cursor_style: "Block".into(),
            cursor_blink: true,
            show_whitespace: false,
            rainbow_brackets: true,
            indent_guides: true,
            match_brackets: true,
            own_title_bar: false,
            title_row: true,
            status_bar: true,
            zen: None,
            full_screen: false,
            last_esc: None,
            mirrored: HashMap::new(),
            crumbs: Vec::new(),
            minimap: None,
            sticky_scroll: true,
            line_numbers: None,
        }
    }
}

/// A file's icon by its type (editor tabs, breadcrumbs): a Nerd Font
/// glyph, one cell, in the text's own colour.
pub(super) fn file_icon(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "rs" => "\u{e7a8}",
        "py" | "pyi" => "\u{e73c}",
        "md" | "markdown" => "\u{e73e}",
        "js" | "mjs" | "ts" | "tsx" | "jsx" => "\u{e74e}",
        "json" => "\u{eb0f}",
        "toml" => "\u{e6b2}",
        "nix" => "\u{f313}",
        "yaml" | "yml" | "ini" | "cfg" | "conf" | "lock" => "\u{e615}",
        "c" | "h" => "\u{e61e}",
        "cc" | "cpp" | "hpp" | "cxx" => "\u{e61d}",
        "go" => "\u{e626}",
        "java" => "\u{e738}",
        "lua" => "\u{e620}",
        "sh" | "bash" | "zsh" | "fish" => "\u{f489}",
        "html" | "htm" => "\u{e736}",
        "css" => "\u{e749}",
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "bmp" => "\u{eaea}",
        _ => "\u{ea7b}",
    }
}

/// An editor tab's text: the file's icon and name, * when changed.
fn editor_tab_name(w: &EdWin, icons: bool) -> String {
    let name = w.ed.doc.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| w.win.title.clone());
    let icon = if icons { format!("{} ", file_icon(&name)) } else { String::new() };
    format!(" {icon}{name}{} ", if w.ed.doc.dirty { "*" } else { "" })
}

/// The project a file belongs to (its repository or build root), else the
/// current folder.
pub(super) fn project_of(files: &[PathBuf]) -> PathBuf {
    files
        .first()
        .and_then(|f| std::fs::canonicalize(f).ok())
        // (A workspace file: its folder, until its own folders are read.)
        .map(|f| if f.is_dir() { f } else if super::workspace::is_workspace_file(&f) { f.parent().map(Path::to_path_buf).unwrap_or(f) } else { turbine_services::lsp::project_root(&f) })
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("/"))
}

impl Workbench {
    /// The parts and the editors' area on this screen.
    pub(super) fn layout(&self) -> Layout {
        let mut dock = self.shell.dock.clone();
        // (A front editor with no file: no breadcrumbs, its name is the tab.)
        dock.crumbs_hidden = self.editor_index().is_some_and(|i| self.windows[i].ed.doc.path.is_none() && self.windows[i].special.is_none());
        dock.layout(Rect::new(0, 1, self.size.0, (self.size.1 - 1 - self.status_rows()).max(1)))
    }

    /// The window being edited: the front window that isn't docked.
    pub(super) fn editor_index(&self) -> Option<usize> {
        // (A tooltip's popup isn't the editor: the one under it is - the
        // Outline, breadcrumbs and commands stay with it.)
        self.windows.iter().rposition(|w| w.dock.is_none() && !self.is_tip_window(w.win.id))
    }


    /// The panel's buttons at the right of its top edge, as VS Code has
    /// them: New Terminal (on a terminal), Maximize (or Restore), Close.
    pub(super) fn panel_buttons(&self) -> Vec<(Rect, &'static str, &'static str, String)> {
        let Some(r) = self.layout().bottom else { return Vec::new() };
        let icons = self.theme.style.icons;
        let on_term = matches!(self.shell.dock.bottom.current(), Some(Tab::Pane(id)) if self.windows.iter().any(|w| w.win.id == id && w.term.is_some()));
        let max = self.shell.dock.maximized;
        let mut items: Vec<(&'static str, &'static str, &str)> = Vec::new();
        if on_term {
            items.push(("new_terminal", "New Terminal", if icons { "\u{ea60}" } else { "+" }));
            items.push(("profiles", "New Terminal With Profile", "▾"));
            items.push(("kill", "Kill Terminal", if icons { "\u{ea81}" } else { "×" }));
        }
        items.push(if max { ("maximize", "Restore Panel Size", "↓") } else { ("maximize", "Maximize Panel Size", "↑") });
        items.push(("close", "Close Panel", if icons { "\u{ea76}" } else { "■" }));
        // (Right to left from the corner, a space apart, as [■] sits in a
        // DOS window's frame.)
        let mut x = r.right() - 2;
        let mut out = Vec::new();
        for (action, name, glyph) in items.into_iter().rev() {
            let w = str_width(glyph) as i32 + 2;
            x -= w;
            if x <= r.x + 2 {
                break;
            }
            out.push((Rect::new(x, r.y, w, 1), action, name, format!("[{glyph}]")));
        }
        out
    }

    pub(super) fn panel_button(&mut self, action: &str) {
        match action {
            "new_terminal" => self.run_command("terminal.new"),
            "kill" => self.run_command("terminal.kill"),
            "profiles" => {
                let at = self.panel_buttons().into_iter().find(|b| b.1 == "profiles").map(|b| Point::new(b.0.x, b.0.y + 1)).unwrap_or_default();
                self.term_profiles_menu(at);
            }
            "maximize" => self.shell.dock.maximized = !self.shell.dock.maximized,
            _ => {
                self.shell.dock.bottom.visible = false;
                self.shell.focus = Focus::Editors;
            }
        }
        self.layout_dock();
    }

    /// The panel's tabs in VS Code's order: Problems, Output, Debug
    /// Console, Terminal (each its window once open, terminals after one
    /// another), then whatever else is docked there.
    fn panel_order(&mut self) {
        let in_panel = |w: &&EdWin| w.dock == Some(Side::Bottom);
        let pane_of = |kind: &str| self.windows.iter().filter(in_panel).find(|w| w.special == Some(if kind == "output" { "output" } else { "immediate" })).map(|w| Tab::Pane(w.win.id));
        let output = pane_of("output").unwrap_or(Tab::Output);
        let console = pane_of("immediate").unwrap_or(Tab::DebugConsole);
        let mut terms: Vec<u32> = self.windows.iter().filter(in_panel).filter(|w| w.term.is_some() && !self.term_split.contains_key(&w.win.id)).map(|w| w.win.id).collect();
        terms.sort();
        let p = &mut self.shell.dock.bottom;
        // (Only parts that hold the panel's tabs: one moved elsewhere stays.)
        let mut want = vec![Tab::Problems, output, console];
        if terms.is_empty() {
            want.push(Tab::Terminal);
        } else {
            want.extend(terms.iter().map(|&id| Tab::Pane(id)));
        }
        let rest: Vec<Tab> = p.tabs.iter().copied().filter(|t| !want.contains(t) && !matches!(t, Tab::Output | Tab::DebugConsole | Tab::Terminal)).collect();
        want.extend(rest);
        if want != p.tabs {
            let cur = p.current();
            p.tabs = want;
            p.active = cur.and_then(|c| p.tabs.iter().position(|x| *x == c)).unwrap_or(0);
        }
    }

    pub(super) fn layout_dock(&mut self) {
        // Tabs for new docked windows; none for closed ones.
        let ids: HashSet<u32> = self.windows.iter().map(|w| w.win.id).collect();
        self.tidy_term_splits(&ids);
        for side in [Side::Left, Side::Bottom, Side::Right] {
            // (And a split terminal's: it shares its group's.)
            let gone: Vec<Tab> = self.shell.dock.part(side).tabs.iter().copied().filter(|t| matches!(t, Tab::Pane(id) if !ids.contains(id) || self.term_split.contains_key(id))).collect();
            for t in gone {
                self.shell.dock.remove(t);
            }
        }
        for w in &self.windows {
            if let Some(side) = w.dock {
                // (A split terminal shares its group's tab.)
                if self.term_split.contains_key(&w.win.id) {
                    continue;
                }
                let t = Tab::Pane(w.win.id);
                if self.shell.dock.side_of(t).is_none() {
                    self.shell.dock.add(side, t);
                }
            }
        }
        self.panel_order();
        if let Focus::View(t) = self.shell.focus {
            let section = self.shell.dock.sections.iter().any(|(x, ..)| *x == t);
            if (section && !self.section_shown(t)) || self.shell.dock.side_of(t).is_none_or(|s| !self.shell.dock.part(s).visible) {
                self.shell.focus = Focus::Editors;
            }
        }
        self.shell.dock.icons = self.theme.style.icons;
        // (Minimaps in every editor, as set or as the style has it.)
        let mm = self.shell.minimap.unwrap_or(self.theme.style.icons);
        for w in self.windows.iter_mut().filter(|w| w.dock.is_none() && w.term.is_none()) {
            w.ed.minimap = mm && w.special.is_none();
            w.ed.sticky_scroll = self.shell.sticky_scroll && w.special.is_none();
        }
        let l = self.layout();
        self.layout_editor_tabs(&l);
        self.layout_crumbs(&l);
        // (The views' lists learn their places here too, so keys and agents
        // know them before anything is drawn.)
        for side in [Side::Left, Side::Bottom, Side::Right] {
            let (Some(r), Some(t)) = (l.part(side), self.shell.dock.part(side).current()) else { continue };
            let inner = Dock::content(r);
            let below_field = Rect::new(inner.x, inner.y + 2, inner.w, (inner.h - 2).max(0));
            let area = if matches!(t, Tab::Search | Tab::Scm) {
                below_field
            } else if matches!(t, Tab::Problems | Tab::Testing | Tab::Debug) {
                Rect::new(inner.x, inner.y + 1, inner.w, (inner.h - 1).max(0))
            } else {
                inner
            };
            // (The Explorer above its sections.)
            if let Some((main, secs)) = self.shell.dock.sections_in(side, r) {
                self.shell.explorer.list.area = main;
                for (st, _, body) in secs {
                    if let (Some(b), Some(list)) = (body, self.view_list(st)) {
                        list.area = b;
                    }
                }
                continue;
            }
            if let Some(list) = self.view_list(t) {
                list.area = area;
            }
        }
        // Editor groups: each its place, its windows in it.
        let _ = &ids;
        self.layout_groups(l.editors);
        let grouped = self.group_count() > 1;
        let splits = self.term_split_places();
        // (The AI box's rows beyond one: the chat's log that much shorter.)
        let chat_extra = self.chat_part_rect().map_or(0, |r| self.chat_extra_rows(r));
        for w in &mut self.windows {
            if w.dock.is_none() && grouped {
                continue;
            }
            match w.dock {
                Some(side) => {
                    // (A terminal group's: side by side in its tab's place.)
                    let (lead, k, n) = splits.get(&w.win.id).copied().unwrap_or((w.win.id, 0, 1));
                    let shown = self.shell.dock.part(side).visible && self.shell.dock.part(side).current() == Some(Tab::Pane(lead));
                    w.win.zoomed = false;
                    w.win.rect = match (shown, l.part(side)) {
                        // (The chat keeps two rows at the bottom for its question.)
                        (true, Some(r)) if w.special == Some("chat") => Rect::new(r.x, r.y, r.w, (r.h - 2 - chat_extra).max(3)),
                        (true, Some(r)) if n > 1 => {
                            let each = r.w / n as i32;
                            let x = r.x + each * k as i32;
                            Rect::new(x, r.y, if k + 1 == n { r.right() - x } else { each + 1 }, r.h)
                        }
                        (true, Some(r)) => r,
                        _ => Rect::default(),
                    };
                }
                None => w.win.fit(l.editors),
            }
        }
        // (Merging: the file's window under the merge editor's panes.)
        self.merge_layout(l.editors);
    }

    /// Each group's tab row: in its window's top edge (the one row across
    /// the editors when there's one group).
    pub(super) fn tab_rows(&self, l: &Layout) -> Vec<(u32, Rect)> {
        let Some(tr) = l.editor_tabs else { return Vec::new() };
        if self.group_count() < 2 {
            return vec![(self.groups.active, tr)];
        }
        self.groups.rects.iter().filter(|(_, r)| r.w > 16).map(|(g, r)| (*g, Rect::new(r.x + 2, r.y, r.w - 9, 1))).collect()
    }

    /// Where the editor tabs go: one per window in each group, in the
    /// order they were opened, as many as fit.
    fn layout_editor_tabs(&mut self, l: &Layout) {
        self.shell.editor_tab_rects.clear();
        self.shell.tab_more.clear();
        for (g, tr) in self.tab_rows(l) {
            let ids = self.group_windows(g);
            let eds: Vec<&EdWin> = ids.iter().filter_map(|id| self.windows.iter().find(|w| w.win.id == *id)).collect();
            let icons = self.theme.style.icons;
            let width = |w: &EdWin| str_width(&editor_tab_name(w, icons)) as i32 + 2;
            let total: i32 = eds.iter().map(|w| width(w)).sum();
            // Too many: the front tab stays in view, the rest that fit with
            // it, and "▼ n" opens a list of the others.
            let more_w = 6;
            let front_now = self.group_front(g);
            // (Scrolled by the wheel: from that tab, until another editor
            // comes to the front.)
            let scrolled = self.shell.tab_scroll.filter(|(_, f)| *f == front_now).map(|(s, _)| s);
            let (shown, overflow) = if total <= tr.w {
                (eds.clone(), 0)
            } else if let Some(start) = scrolled {
                let start = start.min(eds.len().saturating_sub(1));
                let mut x = 0;
                let mut v = Vec::new();
                for w in &eds[start..] {
                    if x + width(w) > tr.w - more_w {
                        break;
                    }
                    x += width(w);
                    v.push(*w);
                }
                let n = eds.len() - v.len();
                (v, n)
            } else {
                let mut start = 0;
                loop {
                    let mut x = 0;
                    let mut v = Vec::new();
                    for w in &eds[start..] {
                        if x + width(w) > tr.w - more_w {
                            break;
                        }
                        x += width(w);
                        v.push(*w);
                    }
                    if front_now.is_none_or(|f| v.iter().any(|w| w.win.id == f)) || start + 1 >= eds.len() {
                        let n = eds.len() - v.len();
                        break (v, n);
                    }
                    start += 1;
                }
            };
            let mut x = tr.x;
            let mut rects = Vec::new();
            for w in shown {
                let wdt = width(w);
                rects.push((w.win.id, Rect::new(x, tr.y, wdt - 1, 1), Rect::new(x + wdt - 2, tr.y, 1, 1)));
                x += wdt;
            }
            self.shell.editor_tab_rects.extend(rects);
            if overflow > 0 {
                self.shell.tab_more.push((Rect::new(tr.right() - more_w + 1, tr.y, more_w - 1, 1), overflow, g));
            }
        }
    }

    /// "▼ n": every editor, to pick one.
    pub(super) fn open_tab_menu(&mut self, at: Point) {
        let Some(&(r, _, g)) = self.shell.tab_more.iter().find(|m| m.0.contains(at)).or(self.shell.tab_more.first()) else { return };
        // (Only the group's tabs that didn't fit: the shown ones are a click away.)
        let shown: HashSet<u32> = self.shell.editor_tab_rects.iter().map(|t| t.0).collect();
        let mine: HashSet<u32> = self.group_windows(g).into_iter().collect();
        let mut eds: Vec<(u32, String)> = self.windows.iter().filter(|w| mine.contains(&w.win.id) && !shown.contains(&w.win.id)).map(|w| (w.win.id, editor_tab_name(w, self.theme.style.icons).trim().to_string())).collect();
        eds.sort_by_key(|e| e.0);
        let items = eds.iter().map(|(_, n)| (n.clone(), String::new())).collect();
        let mut popup = turbine_ui::popup::ListPopup::new(items);
        // (Right under the ▼ button, their right edges in line.)
        popup.place(Point::new(r.x, r.y), self.screen());
        let w = popup.rect().w;
        let at = Point::new((r.right() - w + 1).max(0), r.y);
        popup.place(at, self.screen());
        self.shell.tab_menu = Some((popup, eds.into_iter().map(|e| e.0).collect(), at));
    }

    /// The breadcrumbs: the file's folders from the project down, the file,
    /// and the definitions the cursor is in. A long path loses its start.
    fn layout_crumbs(&mut self, l: &Layout) {
        self.shell.crumbs.clear();
        let Some(r) = l.breadcrumbs else { return };
        let Some(i) = self.editor_index() else { return };
        let w = &self.windows[i];
        let mut items: Vec<(String, Crumb)> = Vec::new();
        let icons = self.theme.style.icons;
        match &w.ed.doc.path {
            Some(p) => {
                let root = &self.shell.explorer.root;
                let p = Workbench::canon(&p);
                let rel = p.strip_prefix(root).ok();
                let mut dir = if rel.is_some() { root.clone() } else { PathBuf::from("/") };
                if rel.is_some() {
                    items.push((root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "/".into()), Crumb::Folder(root.clone())));
                }
                let parts: Vec<String> = rel.unwrap_or(&p).iter().map(|c| c.to_string_lossy().into_owned()).filter(|c| c != "/").collect();
                for (k, part) in parts.iter().enumerate() {
                    dir.push(part);
                    if k + 1 == parts.len() {
                        let icon = if icons { format!("{} ", file_icon(part)) } else { String::new() };
                        items.push((format!("{icon}{part}"), Crumb::File));
                    } else {
                        items.push((part.clone(), Crumb::Folder(dir.clone())));
                    }
                }
            }
            // (A page with no file: its window's title, HELP: Turbine.)
            None if w.special.is_some() => items.push((w.win.title.clone(), Crumb::File)),
            None => items.push((w.name(), Crumb::File)),
        }
        let line = w.ed.cursor_line_col().0;
        if self.shell.outline.shows(w.win.id) {
            for (icon, name, l) in self.shell.outline.chain(line) {
                items.push((format!("{icon} {name}"), Crumb::Symbol(l)));
            }
        }
        // Too long: the end in view (the file and symbols), the start cut;
        // the wheel scrolls it sideways (until another editor's in front).
        let sep = 3;
        let total: i32 = items.iter().map(|(t, _)| str_width(t) as i32 + sep).sum::<i32>() - sep + 2;
        let max = (total - r.w).max(0);
        let off = match self.shell.crumb_scroll {
            Some((o, win)) if win == w.win.id => o.clamp(0, max),
            _ => max,
        };
        self.shell.crumb_max = max;
        let mut x = r.x + 1 - off;
        for (t, c) in items {
            let wdt = str_width(&t) as i32;
            if x + wdt > r.x && x < r.right() {
                self.shell.crumbs.push((Rect::new(x, r.y, wdt, 1), t, c));
            }
            x += wdt + sep;
        }
    }

    /// The part that has focus, for its frame.
    fn focused_side(&self) -> Option<Side> {
        if self.dialog.is_some() || self.menubar.is_open() {
            return None;
        }
        match self.shell.focus {
            Focus::View(t) => self.shell.dock.side_of(t),
            Focus::Chat => Some(Side::Right),
            Focus::Find | Focus::Inline => None,
            Focus::Editors => self.windows.last().and_then(|w| w.dock),
        }
    }

    /// A tab's title (the counts on Problems, a docked window's title).
    fn tab_title(&self, t: Tab) -> String {
        let name = match t {
            // (The panel's own windows go by their tab's name, as in VS Code;
            // a second terminal is "Terminal 2".)
            Tab::Pane(id) => match self.windows.iter().find(|w| w.win.id == id) {
                Some(w) if w.dock == Some(Side::Bottom) && w.special == Some("output") => "Output".into(),
                Some(w) if w.dock == Some(Side::Bottom) && w.special == Some("immediate") => "Debug Console".into(),
                // (The chat: which one, ▾ lists them.)
                Some(w) if w.special == Some("chat") => {
                    // (Room left for the [+] and delete at the edge's end.)
                    let room = self.chat_part_rect().map_or(24, |r| (r.w - 30).max(8) as usize);
                    let t = self.chat_title();
                    let t = if t.chars().count() > room { t.chars().take(room.saturating_sub(1)).collect::<String>() + "…" } else { t };
                    let _ = w;
                    format!("{t} ▾")
                }
                Some(w) if w.dock == Some(Side::Bottom) && w.term.is_some() => {
                    let n = self.windows.iter().filter(|x| x.term.is_some() && x.dock == Some(Side::Bottom) && x.win.id <= id).count();
                    if n <= 1 { "Terminal".into() } else { format!("Terminal {n}") }
                }
                Some(w) => w.win.title.clone(),
                None => String::new(),
            },
            Tab::Problems if self.shell.problem_count != (0, 0) => {
                format!("Problems {}", self.shell.problem_count.0 + self.shell.problem_count.1)
            }
            t => t.name().to_string(),
        };
        if !self.theme.style.icons {
            return name;
        }
        let icon = match t {
            Tab::Explorer => "\u{eaf0}",
            Tab::Outline => "\u{eb86}",
            Tab::Search => "\u{ea6d}",
            Tab::Scm => "\u{ea68}",
            Tab::Debug => "\u{eb91}",
            Tab::Extensions => "\u{eae6}",
            Tab::Testing => "\u{ea79}",
            Tab::Problems => "\u{ea6c}",
            Tab::Timeline => "\u{ea82}",
            Tab::OpenEditors => "\u{eaf0}",
            Tab::Output => "\u{eb9d}",
            Tab::DebugConsole => "\u{eb8e}",
            Tab::Terminal => "\u{ea85}",
            Tab::Pane(id) => match self.windows.iter().find(|w| w.win.id == id) {
                Some(w) if w.term.is_some() => "\u{ea85}",
                Some(w) if w.special == Some("immediate") => "\u{eb8e}",
                Some(w) if w.special == Some("chat") => "\u{eac7}",
                Some(w) if w.special == Some("debug") => "\u{eaaf}",
                _ => "\u{eb9d}",
            },
        };
        format!("{icon} {name}")
    }

    // ---- keeping the views current ----------------------------------------------------

    pub(super) fn update_views(&mut self) {
        self.timeline_tick();
        let shown = |wb: &Workbench, t: Tab| wb.section_shown(t) || wb.shell.dock.side_of(t).is_some_and(|s| wb.shell.dock.part(s).visible && wb.shell.dock.part(s).current() == Some(t));
        let explorer_shown = shown(self, Tab::Explorer);
        self.shell.explorer.poll(explorer_shown);
        // (Files open but not on disk yet, for the tree: looked at now and then.)
        if self.unsaved_checked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.unsaved_checked = Some(Instant::now());
            let mut un: Vec<PathBuf> = self
                .windows
                .iter()
                .filter(|w| w.term.is_none() && w.special.is_none() && w.ed.doc.dirty)
                .filter_map(|w| w.ed.doc.path.clone())
                .filter(|p| p.is_absolute() && !turbine_host::fs::exists(p))
                .collect();
            un.sort();
            un.dedup();
            self.shell.explorer.set_unsaved(un);
        }
        let roots = self.shell.explorer.roots();
        self.shell.search.poll(&roots);
        let ext_shown = shown(self, Tab::Extensions);
        let installed = self.extension_list();
        self.shell.extensions.set_installed(installed.iter().map(|i| (i.name.clone(), i.description.clone(), i.error.clone(), i.loaded)).collect());
        self.shell.extensions.poll(ext_shown);
        let scm_shown = shown(self, Tab::Scm);
        // (Every workspace folder's repository, stacked.)
        let folders = self.shell.explorer.roots();
        self.shell.scm.set_folders(&folders);
        self.shell.scm.poll(scm_shown);
        if let Some(d) = self.shell.scm.done.take() {
            self.say(format!("git: {d}"));
        }
        // The Explorer follows the editor in front.
        if let Some(i) = self.editor_index() {
            let w = &self.windows[i];
            let key = (w.win.id, w.ed.doc.path.clone());
            if self.shell.revealed.as_ref() != Some(&key) {
                if let Some(p) = &key.1 {
                    let p = Workbench::canon(&p);
                    self.shell.explorer.reveal(&p);
                }
                self.shell.revealed = Some(key);
            }
        }
        // The Outline (and Go to Symbol): the editor in front, when one shows.
        if self.shell.outline.poll() {
            self.palette_symbols();
        }
        let symbols_wanted = self.shell.palette.as_ref().is_some_and(|p| p.input.text.starts_with('@')) || self.shell.dock.breadcrumbs;
        if shown(self, Tab::Outline) || symbols_wanted {
            match self.editor_index() {
                Some(i) if self.windows[i].special.is_none() => {
                    let w = &self.windows[i];
                    let (id, v, lang) = (w.win.id, w.ed.doc.version, w.lang.clone());
                    let line = w.ed.cursor_line_col().0;
                    let rope = w.ed.doc.rope.clone();
                    self.shell.outline.update(id, v, lang.as_deref(), || rope.to_string());
                    if self.shell.focus != Focus::View(Tab::Outline) {
                        self.shell.outline.follow(line);
                    }
                }
                _ => self.shell.outline.clear(),
            }
        }
        self.update_problems();
        self.update_open_editors();
        self.update_debug_view();
        if let Some(p) = &mut self.shell.palette {
            p.poll();
        }
    }

    // ---- the command palette and quick open -------------------------------------------

    /// Every menu command, as "Menu: Item".
    pub(super) fn palette_commands(&self) -> Vec<palette::Item> {
        let mut out = Vec::new();
        for m in &self.menubar.menus {
            let menu = m.plain_title();
            let menu = if menu == "≡" { "Turbine".to_string() } else { menu };
            // (A submenu's items under the menu's name, as VS Code's "View:
            // Toggle Panel".)
            for it in m.all_items().into_iter().filter(|it| !it.has_submenu()) {
                if it.is_separator() || !it.enabled {
                    continue;
                }
                // (On/off items read as toggles, as in VS Code.)
                let toggle = if it.checked.is_some() { "Toggle " } else { "" };
                out.push(palette::Item {
                    label: format!("{menu}: {toggle}{}", it.plain_label().trim_end_matches("...")),
                    detail: it.shortcut.clone(),
                    pick: Pick::Command(it.command.clone()),
                });
            }
        }
        // (And the commands no menu has, as VS Code's palette has every one.)
        for (label, keys, cmd) in PALETTE_ONLY {
            if !out.iter().any(|i| matches!(&i.pick, Pick::Command(c) if c == cmd)) {
                out.push(palette::Item { label: label.to_string(), detail: keys.to_string(), pick: Pick::Command(cmd.to_string()) });
            }
        }
        out
    }

    /// The Outline's symbols into an open palette.
    fn palette_symbols(&mut self) {
        let syms: Vec<palette::Item> = self
            .shell
            .outline
            .list
            .rows
            .iter()
            .zip(&self.shell.outline.lines)
            .map(|(r, l)| palette::Item { label: format!("{} {}", r.icon, r.text), detail: format!("{}", l + 1), pick: Pick::Line(*l) })
            .collect();
        if let Some(p) = &mut self.shell.palette {
            p.set_symbols(syms);
        }
    }

    pub(super) fn open_palette(&mut self, start: &str) {
        let roots = self.shell.explorer.roots();
        let mut p = Palette::new(start, self.palette_commands(), Vec::new(), &roots);
        p.set_recent(self.recent_commands.clone(), self.extras.recent.clone());
        self.shell.palette = Some(p);
        self.palette_symbols();
    }

    fn palette_pick(&mut self, i: usize) {
        let Some(p) = self.shell.palette.take() else { return };
        match p.pick(i) {
            // (`?`'s list: that mode, the palette still open.)
            Some(Pick::Mode(m)) => {
                let mut p = p;
                p.input.set(&m);
                p.refilter();
                self.shell.palette = Some(p);
            }
            Some(Pick::Command(c)) => {
                // (Remembered: it leads the list next time, as VS Code's.)
                self.recent_commands.retain(|x| *x != c);
                self.recent_commands.insert(0, c.clone());
                self.recent_commands.truncate(30);
                self.run_command(&c);
            }
            Some(Pick::Open(f)) => self.goto_file(&f, None, 0),
            Some(Pick::Place(f, line, col16)) => {
                self.goto_file(&f, Some(line), 0);
                if let Some(w) = self.windows.last_mut() {
                    let line = line.min(w.ed.doc.len_lines().saturating_sub(1));
                    let b = lsp::byte_of_utf16(&w.ed.doc.line(line), col16 as u32);
                    w.ed.cursor = w.ed.doc.line_byte_to_char(line, b);
                }
            }
            Some(Pick::Line(l)) => {
                if let Some(ei) = self.editor_index() {
                    let id = self.windows[ei].win.id;
                    self.activate_pane(id);
                    let w = self.windows.last_mut().unwrap();
                    let l = l.min(w.ed.doc.len_lines().saturating_sub(1));
                    w.ed.cursor = w.ed.doc.rope.line_to_char(l);
                    w.ed.anchor = None;
                }
            }
            None => self.shell.palette = Some(p),
        }
    }

    /// Where the palette goes: a box at the top of the editors.
    fn palette_rect(&self) -> Rect {
        let l = self.layout();
        let area = Rect::new(0, 1, self.size.0, (self.size.1 - 1 - self.status_rows()).max(1));
        let w = 72.min(area.w - 4).max(20);
        let rows = self.shell.palette.as_ref().map_or(1, |p| p.list.rows.len() as i32);
        let h = (rows + 3).clamp(5, 18).min(area.h);
        // (Dropping from the command center, as VS Code's; else over the editors.)
        let cx = self.top_items().iter().find(|t| t.action == "center").map_or(l.editors.x + l.editors.w / 2, |c| c.rect.x + c.rect.w / 2);
        let x = (cx - w / 2).clamp(area.x, (area.right() - w).max(area.x));
        Rect::new(x, area.y, w, h)
    }

    fn palette_key(&mut self, k: &KeyEvent) {
        let Some(p) = &mut self.shell.palette else { return };
        match k.key {
            Key::Esc => self.shell.palette = None,
            Key::Enter => {
                let i = p.list.selected;
                self.palette_pick(i);
            }
            Key::Up | Key::Down | Key::PageUp | Key::PageDown => {
                p.list.key(k);
            }
            _ => {
                if p.input.key(k) {
                    p.refilter();
                }
            }
        }
    }

    fn update_problems(&mut self) {
        let mut rows = Vec::new();
        let mut at = Vec::new();
        let (mut errors, mut warnings) = (0, 0);
        let icon = |sev: u8| match sev {
            1 => ("■", vga::LIGHT_RED),
            2 => ("▲", vga::YELLOW),
            _ => ("i", vga::LIGHT_CYAN),
        };
        // (Each file's problems, as the filter keeps them: (severity,
        // message, line, column).)
        let mut files: Vec<(String, PathBuf, Vec<(u8, String, usize, usize)>)> = Vec::new();
        for w in &self.windows {
            if w.ed.diagnostics.is_empty() || w.term.is_some() {
                continue;
            }
            let path = w.ed.doc.path.clone().unwrap_or_default();
            let mut diags: Vec<_> = w.ed.diagnostics.iter().map(|d| (d.severity, d.message.lines().next().unwrap_or("").to_string(), d.line, d.start)).collect();
            diags.sort_by_key(|d| (d.0, d.2));
            files.push((w.ed.doc.title(), path, diags));
        }
        // (Files a build reported on that aren't open.)
        for (path, probs) in self.closed_file_problems() {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let probs = probs.iter().map(|p| (p.severity, p.message.lines().next().unwrap_or("").to_string(), p.line, p.col)).collect();
            files.push((name, path, probs));
        }
        let filter = &self.shell.pfilter;
        let mut hidden = 0;
        for (name, path, probs) in files {
            errors += probs.iter().filter(|p| p.0 == 1).count();
            warnings += probs.iter().filter(|p| p.0 == 2).count();
            let file = path.display().to_string();
            let kept: Vec<_> = probs.iter().filter(|p| filter.keeps(p.0, &p.1, &file)).collect();
            hidden += probs.len() - kept.len();
            if kept.is_empty() {
                continue;
            }
            rows.push(Row::new(name).heading().detail(format!("{}", kept.len())));
            at.push(None);
            for (sev, msg, line, col) in kept {
                let (ic, fg) = icon(*sev);
                rows.push(Row::new(msg.clone()).indent(1).icon(ic).fg(fg).detail(format!("{}:{}", line + 1, col + 1)));
                at.push(Some((path.clone(), *line, *col)));
            }
        }
        if rows.is_empty() {
            rows.push(Row::new(if hidden > 0 { format!("No problems match the filter ({hidden} hidden).") } else { "No problems have been detected.".to_string() }));
            at.push(None);
        }
        if self.shell.problem_at != at || self.shell.problems.rows.len() != rows.len() {
            self.shell.problems.set_rows(rows);
            self.shell.problem_at = at;
        }
        self.shell.problem_count = (errors, warnings);
    }

    pub(super) fn update_debug_view(&mut self) {
        use super::debug_panel::{DbgRow, var_rows};
        let mut rows: Vec<(Row, DbgRow)> = Vec::new();
        // Watches first (Delete removes one), then the stack and variables.
        if !self.dbx.watches.is_empty() {
            rows.push((Row::new("Watch").heading(), DbgRow::Other));
            for (i, l) in self.watch_lines().into_iter().enumerate() {
                let l = l.trim().to_string();
                let syn = l.split_once(": ").map_or(Vec::new(), |(n, v)| named_value(n, ": ", v));
                rows.push((Row::new(l).indent(1).syntax(syn), DbgRow::Watch(i)));
            }
        }
        let bps: Vec<(PathBuf, u32)> = self.breakpoints.iter().flat_map(|(p, ls)| ls.iter().map(move |l| (p.clone(), *l))).collect();
        if !bps.is_empty() || !self.dbx.watchpoints.is_empty() {
            rows.push((Row::new("Breakpoints").heading(), DbgRow::Other));
            // (Data watchpoints: a cyan dot; Delete removes one.)
            for (i, w) in self.dbx.watchpoints.iter().enumerate() {
                let syn = named_value(w, "", "");
                rows.push((Row::new(w.clone()).indent(1).icon_in("●", vga::LIGHT_CYAN).detail("when it changes").syntax(syn), DbgRow::Watchpoint(i)));
            }
            for (p, l) in bps {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let o = self.dbx.bp_opts.get(&p).and_then(|m| m.get(&l));
                let (how, dot, fg) = match o {
                    Some(o) if !o.log_message.is_empty() => (format!("log: {}", o.log_message), "◆", vga::LIGHT_RED),
                    Some(o) if !o.condition.is_empty() => (format!("when {}", o.condition), "●", vga::YELLOW),
                    Some(o) if !o.hit_condition.is_empty() => (format!("hit {}", o.hit_condition), "●", vga::YELLOW),
                    _ => (String::new(), "●", vga::LIGHT_RED),
                };
                let t = format!("{name}:{l}");
                let syn = vec![(0, name.len() as u32, syn_kind("string")), (name.len() as u32 + 1, t.len() as u32, syn_kind("number"))];
                rows.push((Row::new(t).indent(1).icon_in(dot, fg).detail(how).syntax(syn), DbgRow::Breakpoint(p, l)));
            }
        }
        let mut need = Vec::new();
        match &self.debug {
            None => {
                rows.push((Row::new("Not debugging."), DbgRow::Other));
                rows.push((Row::new("Run > Start Debugging (or F7)").fg(vga::LIGHT_GRAY), DbgRow::Other));
            }
            Some(d) if d.client.running && d.frames.is_empty() => {
                rows.push((Row::new("Running…").fg(vga::LIGHT_GREEN), DbgRow::Other));
                rows.push((Row::new("Pause (‖) stops it where it is").fg(vga::LIGHT_GRAY), DbgRow::Other));
            }
            Some(d) => {
                rows.push((Row::new("Call Stack").heading(), DbgRow::Other));
                for (i, f) in d.frames.iter().enumerate() {
                    let place = f.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    // (The function bright, its namespaces dim; where it
                    // stopped marked, the frame looked at bold.)
                    let cut = scope_prefix(&f.name);
                    let syn = vec![(0, cut as u32, syn_kind("comment")), (cut as u32, f.name.len() as u32, syn_kind("function"))];
                    let mut row = Row::new(f.name.clone()).indent(1).detail(format!("{place}:{}", f.line)).syntax(syn);
                    if i == 0 {
                        row = row.icon("→");
                    } else if i == self.dbx.frame {
                        row = row.icon("▸");
                    }
                    if i == self.dbx.frame {
                        row = row.bold();
                    }
                    rows.push((row, DbgRow::Frame(i)));
                }
                for (scope, vars) in &d.scopes {
                    rows.push((Row::new(scope.clone()).heading(), DbgRow::Other));
                    var_rows(vars, scope, 1, &self.dbx, &mut rows, &mut need);
                }
            }
        }
        if let Some(d) = &mut self.debug {
            for r in need {
                let id = d.client.children(r);
                self.dbx.child_wait.insert(id, r);
            }
        }
        let (rows, kinds): (Vec<Row>, Vec<DbgRow>) = rows.into_iter().unzip();
        self.dbx.rows = kinds;
        if self.shell.debug_view.rows != rows {
            self.shell.debug_view.set_rows(rows);
        }
    }

    // ---- going places ---------------------------------------------------------------------

    /// Open a file (or bring its window to the front) and put the cursor at
    /// a line and column; the editor gets focus.
    pub(super) fn goto_file(&mut self, p: &Path, line: Option<usize>, col: usize) {
        self.nav_push();
        let want = Self::canon(p);
        match self.windows.iter().position(|w| w.dock.is_none() && w.ed.doc.path.as_ref().is_some_and(|q| Self::canon(q) == want)) {
            Some(i) => {
                let w = self.windows.remove(i);
                self.windows.push(w);
                self.renumber();
            }
            None => self.open_path(p),
        }
        // (A big file still loading: the line when it's in.)
        if let Some(w) = self.windows.last().filter(|w| w.special == Some("loading")) {
            if let Some(slot) = self.loading.get_mut(&w.win.id) {
                *slot = line;
            }
            self.shell.focus = Focus::Editors;
            return;
        }
        if let (Some(line), Some(w)) = (line, self.windows.last_mut()) {
            let line = line.min(w.ed.doc.len_lines().saturating_sub(1));
            let start = w.ed.doc.rope.line_to_char(line);
            let len = w.ed.doc.rope.line(line).len_chars();
            w.ed.cursor = start + col.min(len.saturating_sub(1));
            w.ed.anchor = None;
        }
        self.shell.focus = Focus::Editors;
    }

    /// Make a folder the project: the Explorer shows it, the Search and
    /// Source Control views work in it, and it's remembered.
    pub(super) fn open_folder(&mut self, p: &Path) {
        let p = Workbench::canon(&p);
        self.shell.explorer.set_root(p.clone());
        self.shell.revealed = None;
        self.shell.scm = Scm::default();
        self.shell.search = Search::default();
        self.show_tab(Tab::Explorer);
        self.say(format!("Opened folder {}", p.display()));
        // (The project to come back to next time.)
        if !Workbench::not_a_project(&p) {
            self.look_project.0 = json!(p.display().to_string());
        }
        self.save_look();
    }

    /// Bring a docked window to the front (it gets the keys).
    pub(super) fn activate_pane(&mut self, id: u32) {
        if let Some(i) = self.windows.iter().position(|w| w.win.id == id) {
            let w = self.windows.remove(i);
            self.windows.push(w);
            self.renumber();
        }
        self.shell.focus = Focus::Editors;
    }

    /// Back to the editor in front (from a view or a docked window).
    pub(super) fn focus_editor(&mut self) {
        self.shell.focus = Focus::Editors;
        if let Some(i) = self.editor_index() {
            if i + 1 != self.windows.len() {
                let w = self.windows.remove(i);
                self.windows.push(w);
                self.renumber();
            }
        }
    }

    /// Show a tab and give it focus.
    pub(super) fn show_tab(&mut self, t: Tab) {
        // The panel's own tabs open their windows (which take their place).
        match t {
            Tab::Output => return self.run_command("view.output"),
            Tab::DebugConsole => return self.open_immediate(),
            Tab::Terminal => {
                self.new_terminal(Vec::new());
                self.layout_dock();
                if let Some(id) = self.windows.last().map(|w| w.win.id) {
                    self.shell.dock.show(Tab::Pane(id));
                    self.activate_pane(id);
                }
                return;
            }
            _ => {}
        }
        self.shell.dock.show(t);
        match t {
            Tab::Pane(id) => self.activate_pane(id),
            Tab::Search => {
                self.shell.search.in_field = true;
                self.shell.focus = Focus::View(t);
            }
            _ => self.shell.focus = Focus::View(t),
        }
    }

    /// The AI chat in the right side bar, its question field focused.
    pub(super) fn show_chat(&mut self) {
        if !self.windows.iter().any(|w| w.special == Some("chat")) {
            self.append_chat("");
        }
        self.layout_dock();
        if let Some(id) = self.windows.iter().find(|w| w.special == Some("chat")).map(|w| w.win.id) {
            self.shell.dock.show(Tab::Pane(id));
        }
        self.shell.dock.right.visible = true;
        self.shell.focus = Focus::Chat;
    }

    /// Another window on window `i`'s document (beside it in a group): an
    /// edit in either shows in both. Its id; it's in front.
    pub(super) fn mirror_window(&mut self, i: usize) -> u32 {
        let src = &self.windows[i];
        let only = src.win.id;
        let group = src.mirror.unwrap_or(only);
        let mut ed = EditorView::new(src.ed.doc.clone());
        ed.line_numbers = src.ed.line_numbers;
        ed.cursor = src.ed.cursor;
        ed.scroll_y = src.ed.scroll_y;
        ed.highlights = src.ed.highlights.clone();
        ed.wrap = src.ed.wrap;
        ed.show_whitespace = src.ed.show_whitespace;
        let lang = src.lang.clone();
        let special = src.special;
        let mut win = Window::new(self.next_id, &src.win.title, src.win.rect);
        win.toggle_zoom(self.layout().editors);
        self.next_id += 1;
        let id = win.id;
        self.windows[i].mirror = Some(group);
        let vim = (self.keymap == Keymap::Vim).then(Session::new);
        self.windows.push(EdWin {
            win,
            ed,
            vim,
            term: None,
            term_text: String::new(),
            lang,
            lang_for: None,
            lang_fixed: None,
            hl_sent: None,
            lsp_key: None,
            lsp_sent: None,
            was_dirty: false,
            special,
            dock: None,
            mirror: Some(group),
        });
        self.renumber();
        id
    }

    /// Windows showing one document: copy the one that changed (an edit,
    /// an undo, a save, Save As) to the others, undo history and all.
    pub(super) fn sync_mirrors(&mut self) {
        let groups: HashSet<u32> = self.windows.iter().filter_map(|w| w.mirror).collect();
        for g in groups {
            let members: Vec<usize> = (0..self.windows.len()).filter(|&i| self.windows[i].mirror == Some(g)).collect();
            if members.len() < 2 {
                // (Alone again: no longer a mirror.)
                for i in members {
                    self.windows[i].mirror = None;
                }
                self.shell.mirrored.remove(&g);
                continue;
            }
            let state = |w: &EdWin| (w.ed.doc.version, w.ed.doc.dirty, w.ed.doc.path.clone());
            let last = self.shell.mirrored.get(&g).cloned();
            let changed = members.iter().copied().find(|&i| Some(state(&self.windows[i])) != last);
            if let Some(src) = changed {
                let doc = self.windows[src].ed.doc.clone();
                let title = self.windows[src].win.title.clone();
                for &i in &members {
                    if i != src {
                        let w = &mut self.windows[i];
                        w.ed.doc = doc.clone();
                        w.win.title = title.clone();
                        let n = w.ed.doc.rope.len_chars();
                        w.ed.cursor = w.ed.cursor.min(n);
                        w.ed.anchor = w.ed.anchor.map(|a| a.min(n));
                    }
                }
                self.shell.mirrored.insert(g, state(&self.windows[src]));
            }
        }
    }

    /// Toggle a part; showing one focuses its view.
    fn toggle_part(&mut self, side: Side) {
        // (The secondary side bar is the AI chat's, as Cursor's: shown
        // before any chat, it opens one rather than showing nothing.)
        if side == Side::Right && !self.shell.dock.right.visible && self.shell.dock.right.tabs.is_empty() {
            self.show_chat();
            return;
        }
        let p = self.shell.dock.part_mut(side);
        p.visible = !p.visible && !p.tabs.is_empty();
        if p.visible {
            if let Some(t) = p.current() {
                self.show_tab(t);
            }
        } else if self.focused_side() == Some(side) {
            self.focus_editor();
        }
    }

    /// The chat's mode pill and its field's hint.
    // ---- remembering the layout --------------------------------------------------------

    pub(super) fn layout_json(&self) -> Value {
        let d = &self.shell.dock;
        let part = |p: &crate::dock::Part| json!({"visible": p.visible, "size": p.size, "active": p.current().filter(|t| !matches!(t, Tab::Pane(_))).map(|t| t.key())});
        let sections: Vec<Value> = d.sections.iter().map(|(t, open, size)| json!({"view": t.key(), "open": open, "size": size})).collect();
        json!({"left": part(&d.left), "bottom": part(&d.bottom), "right": part(&d.right), "editor_tabs": d.editor_tabs, "breadcrumbs": d.breadcrumbs, "minimap": self.shell.minimap, "sticky_scroll": self.shell.sticky_scroll, "sections": sections})
    }

    pub(super) fn apply_layout_json(&mut self, v: &Value) {
        if !v.is_object() {
            return;
        }
        for (side, key) in [(Side::Left, "left"), (Side::Bottom, "bottom"), (Side::Right, "right")] {
            let pv = &v[key];
            let p = self.shell.dock.part_mut(side);
            if let Some(b) = pv["visible"].as_bool() {
                p.visible = b;
            }
            if let Some(n) = pv["size"].as_i64() {
                p.size = (n as i32).clamp(4, 400);
            }
            if let Some(a) = pv["active"].as_str() {
                if let Some(i) = p.tabs.iter().position(|t| t.key() == a) {
                    p.active = i;
                }
            }
        }
        if let Some(b) = v["editor_tabs"].as_bool() {
            self.shell.dock.editor_tabs = b;
        }
        for sv in v["sections"].as_array().into_iter().flatten() {
            if let Some(s) = self.shell.dock.sections.iter_mut().find(|(t, ..)| Some(t.key().as_str()) == sv["view"].as_str()) {
                s.1 = sv["open"].as_bool().unwrap_or(s.1);
                s.2 = sv["size"].as_i64().map_or(s.2, |n| (n as i32).clamp(2, 200));
            }
        }
        // (Outline was a tab of its own before: it's a section now.)
        let cur = self.shell.dock.left.current();
        self.shell.dock.left.tabs.retain(|t| *t != Tab::Outline);
        self.shell.dock.left.active = cur.and_then(|c| self.shell.dock.left.tabs.iter().position(|x| *x == c)).unwrap_or(0);
        if let Some(b) = v["breadcrumbs"].as_bool() {
            self.shell.dock.breadcrumbs = b;
        }
        self.shell.minimap = v["minimap"].as_bool();
        self.shell.sticky_scroll = v["sticky_scroll"].as_bool().unwrap_or(true);
    }

    // ---- commands -------------------------------------------------------------------------

    /// The shell's commands; false when it's not one of them.
    pub(super) fn shell_command(&mut self, cmd: &str) -> bool {
        match cmd {
            "view.files" => self.show_tab(Tab::Explorer),
            "view.outline" => self.show_section(Tab::Outline),
            "view.open_editors" => self.show_section(Tab::OpenEditors),
            "problems.filter" => {
                self.run_command("view.problems");
                self.shell.pfilter.in_field = true;
            }
            "view.timeline" => self.show_section(Tab::Timeline),
            "view.search" | "search.files" => self.show_tab(Tab::Search),
            "view.scm" => self.show_tab(Tab::Scm),
            "view.debug" => self.show_tab(Tab::Debug),
            "view.extensions" => {
                self.shell.extensions.load();
                self.show_tab(Tab::Extensions);
            }
            "view.problems" => {
                self.shell.dock.add(Side::Bottom, Tab::Problems);
                self.show_tab(Tab::Problems);
            }
            "view.output" => {
                let i = self.special_window("output");
                let id = self.windows[i].win.id;
                self.layout_dock();
                self.show_tab(Tab::Pane(id));
            }
            "view.terminal" => {
                // The terminal in the panel: show it, or start one; again
                // from the terminal goes back to the editor.
                let term = self.windows.iter().rev().find(|w| w.term.is_some() && w.dock.is_some()).map(|w| w.win.id);
                match term {
                    Some(id) if self.windows.last().is_some_and(|w| w.win.id == id) && self.shell.dock.bottom.visible => self.focus_editor(),
                    Some(id) => {
                        self.shell.dock.show(Tab::Pane(self.term_lead(id)));
                        self.activate_pane(id);
                    }
                    None => {
                        self.new_terminal(Vec::new());
                        self.layout_dock();
                        if let Some(id) = self.windows.last().map(|w| w.win.id) {
                            self.shell.dock.show(Tab::Pane(id));
                        }
                    }
                }
            }
            "view.sidebar" => self.toggle_part(Side::Left),
            "view.panel" => self.toggle_part(Side::Bottom),
            "view.secondary" => self.toggle_part(Side::Right),
            "view.editor_tabs" => self.shell.dock.editor_tabs = !self.shell.dock.editor_tabs,
            "view.breadcrumbs" => self.shell.dock.breadcrumbs = !self.shell.dock.breadcrumbs,
            "view.minimap" => self.shell.minimap = Some(!self.shell.minimap.unwrap_or(self.theme.style.icons)),
            "view.sticky_scroll" => self.shell.sticky_scroll = !self.shell.sticky_scroll,
            "ai.chat" => self.show_chat(),
            "view.focus_editor" => self.focus_editor(),
            "view.split" | "view.split_right" => self.split_editor(true, false),
            "view.split_down" => self.split_editor(false, false),
            "view.split_left" => self.split_editor(true, true),
            "view.split_up" => self.split_editor(false, true),
            "view.single_group" => self.single_group(),
            "view.two_columns" => self.group_layout("two_columns"),
            "view.three_columns" => self.group_layout("three_columns"),
            "view.two_rows" => self.group_layout("two_rows"),
            "view.grid" => self.group_layout("grid"),
            "view.next_group_editor" => self.move_editor_to_group(1),
            "view.prev_group_editor" => self.move_editor_to_group(-1),
            "view.close_group" => self.close_group(),
            c if c.starts_with("view.focus_group_") => {
                if let Ok(n) = c["view.focus_group_".len()..].parse::<usize>() {
                    self.focus_group(n.saturating_sub(1));
                }
            }
            "view.reset_layout" => {
                let tabs = (self.shell.dock.bottom.tabs.clone(), self.shell.dock.right.tabs.clone());
                self.shell.dock = Dock::default();
                self.shell.dock.bottom.tabs = tabs.0;
                self.shell.dock.right.tabs = tabs.1;
            }
            "view.palette" => self.open_palette(">"),
            "ai.inline" => {
                self.focus_editor();
                self.inline_start();
            }
            "ai.chat_mode" => self.shell.chat_agent = !self.shell.chat_agent,
            "search.find" => {
                self.focus_editor();
                self.open_find(false);
            }
            "search.replace" => {
                self.focus_editor();
                self.open_find(true);
            }
            "search.again" => self.find_step(true),
            "search.prev" => self.find_step(false),
            "go.file" => self.open_palette(""),
            "go.symbol" => self.open_palette("@"),
            _ => return false,
        }
        self.layout_dock();
        if cmd.starts_with("view.") && !matches!(cmd, "view.palette" | "view.focus_editor") {
            self.save_look();
        }
        true
    }

    // ---- keys -----------------------------------------------------------------------------

    /// Layout keys (wherever focus is) and keys for a focused view. True
    /// when used.
    pub(super) fn shell_key(&mut self, k: &KeyEvent) -> bool {
        let ch = |c: char| matches!(k.key, Key::Char(x) if x.eq_ignore_ascii_case(&c));
        let cs = k.mods.ctrl && k.mods.shift && !k.mods.alt;
        // (Vim keeps Ctrl+B and Ctrl+J in its editors: they're its keys.)
        let vim_editor = self.shell.focus == Focus::Editors && self.keymap == Keymap::Vim && self.windows.last().is_some_and(|w| w.dock.is_none() && !w.is_terminal());
        // (Ctrl+F in Problems: its filter, as VS Code's.)
        if self.shell.palette.is_none() && self.shell.focus == Focus::View(Tab::Problems) && k.is_ctrl('f') && !k.mods.shift {
            self.shell.pfilter.in_field = true;
            return true;
        }
        // (Esc in its filter: cleared first, then back to the list.)
        if self.shell.palette.is_none() && self.shell.focus == Focus::View(Tab::Problems) && self.shell.pfilter.in_field && k.is(Key::Esc, Mods::NONE) {
            self.problems_key(k);
            return true;
        }
        if self.shell.palette.is_some() {
            self.palette_key(k);
            return true;
        }
        // Zen mode: Esc twice in a row leaves it.
        if self.shell.zen.is_some() && k.key == Key::Esc && k.mods == Mods::NONE {
            if self.shell.last_esc.is_some_and(|t| t.elapsed() < Duration::from_millis(600)) {
                self.shell.last_esc = None;
                self.run_command("view.zen");
                return true;
            }
            self.shell.last_esc = Some(Instant::now());
        }
        if self.ex_key(k) {
            return true;
        }
        // Extensions' key bindings.
        if let Some(cmd) = self.ext_key(k) {
            self.run_command(&cmd);
            return true;
        }
        let cmd = if k.mods.ctrl && !k.mods.alt && matches!(k.key, Key::Char(',')) {
            Some("options.settings")
        } else if k.is_ctrl('k') && !k.mods.shift && !vim_editor && self.shell.focus == Focus::Editors && self.windows.last().is_some_and(|w| w.dock.is_none()) {
            Some("ai.inline")
        } else if k.is_ctrl('f') && !k.mods.shift && !vim_editor && !self.windows.last().is_some_and(|w| w.is_terminal() && self.shell.focus == Focus::Editors) {
            Some("search.find")
        } else if k.is_ctrl('h') && !k.mods.shift && !vim_editor && self.shell.focus == Focus::Editors && self.windows.last().is_some_and(|w| w.dock.is_none()) {
            Some("search.replace")
        } else if cs && ch('p') {
            Some("view.palette")
        } else if cs && ch('w') {
            Some("window.close")
        } else if cs && ch('t') && !vim_editor {
            Some("editor.reopen")
        } else if cs && ch('l') && self.shell.focus == Focus::Editors && !self.windows.last().is_some_and(|w| w.is_terminal()) {
            Some("selection.all_matches")
        } else if k.mods.ctrl && !k.mods.alt && matches!(k.key, Key::Tab | Key::BackTab) {
            Some("editor.recent")
        } else if k.mods.ctrl && !k.mods.alt && !k.mods.shift && matches!(k.key, Key::PageDown) {
            Some("editor.next")
        } else if k.mods.ctrl && !k.mods.alt && !k.mods.shift && matches!(k.key, Key::PageUp) {
            Some("editor.prev")
        } else if k.is_ctrl('p') && !vim_editor {
            Some("go.file")
        } else if cs && ch('o') {
            Some("go.symbol")
        } else if k.is_ctrl('t') && !vim_editor && !self.windows.last().is_some_and(|w| w.is_terminal() && self.shell.focus == Focus::Editors) {
            Some("go.workspace_symbol")
        } else if cs && ch('e') {
            Some("view.files")
        } else if cs && ch('f') {
            Some("view.search")
        } else if cs && ch('h') {
            Some("search.replace_files")
        } else if cs && ch('g') {
            Some("view.scm")
        } else if cs && ch('d') {
            Some("view.debug")
        } else if cs && ch('x') {
            Some("view.extensions")
        } else if cs && ch('m') {
            Some("view.problems")
        } else if cs && ch('u') {
            Some("view.output")
        } else if k.mods.ctrl && k.mods.alt && ch('b') {
            Some("view.secondary")
        } else if cs && ch('b') {
            Some("terminal.build")
        } else if k.is_ctrl('b') && !vim_editor {
            Some("view.sidebar")
        } else if k.is_ctrl('j') && !vim_editor {
            Some("view.panel")
        } else if k.mods.ctrl && !k.mods.alt && matches!(k.key, Key::Char('\\')) {
            Some("view.split")
        } else if k.mods.ctrl && k.mods.alt && !k.mods.shift && matches!(k.key, Key::Right) {
            Some("view.next_group_editor")
        } else if k.mods.ctrl && k.mods.alt && !k.mods.shift && matches!(k.key, Key::Left) {
            Some("view.prev_group_editor")
        } else if k.mods.ctrl && !k.mods.alt && !k.mods.shift && matches!(k.key, Key::Char('1'..='8')) && !vim_editor {
            // (Ctrl+1…8: that editor group, as VS Code's.)
            let Key::Char(c) = k.key else { unreachable!() };
            let n = c as usize - '0' as usize;
            self.run_command(&format!("view.focus_group_{n}"));
            return true;
        } else if k.is_ctrl('l') && !self.windows.last().is_some_and(|w| w.is_terminal() && self.shell.focus == Focus::Editors) {
            Some("ai.chat")
        } else {
            None
        };
        if let Some(c) = cmd {
            self.run_command(c);
            return true;
        }
        match self.shell.focus {
            Focus::Editors => false,
            Focus::Find => {
                self.find_key(k);
                true
            }
            Focus::Inline => {
                self.inline_key(k);
                true
            }
            Focus::Chat => {
                self.chat_key(k);
                true
            }
            Focus::View(t) => {
                if k.key == Key::Esc {
                    self.focus_editor();
                } else {
                    self.view_key(t, k);
                }
                true
            }
        }
    }

    fn chat_key(&mut self, k: &KeyEvent) {
        self.chat_box_key(k);
    }

    fn view_key(&mut self, t: Tab, k: &KeyEvent) {
        let roots = self.shell.explorer.roots();
        match t {
            Tab::Explorer => match {
                let out = self.shell.explorer.list.key(k);
                if out != ListOut::Ignored {
                    self.shell.explorer.user_selected();
                }
                out
            } {
                ListOut::Activated(i) if self.shell.explorer.is_up(i) => self.ex_command("up", i),
                ListOut::Activated(i) => {
                    if let Some(p) = self.shell.explorer.activate(i) {
                        self.goto_file(&p, None, 0);
                        self.keep_preview();
                    }
                }
                ListOut::Selected(i) => {
                    if let Some(p) = self.shell.explorer.file_at(i) {
                        self.preview_file(&p);
                    }
                }
                ListOut::Collapse(i) => self.shell.explorer.collapse(i),
                ListOut::Expand(i) => self.shell.explorer.expand(i),
                _ => {}
            },
            Tab::Outline => match self.shell.outline.list.key(k) {
                ListOut::Selected(i) => self.outline_goto(i, false),
                ListOut::Activated(i) => self.outline_goto(i, true),
                _ => {}
            },
            Tab::Search => {
                let s = &mut self.shell.search;
                if s.in_field {
                    match k.key {
                        // (Enter in Replace: replace them all, asked first.)
                        Key::Enter if s.field == 1 && k.mods == Mods::NONE => {
                            self.search_replace_ask();
                            return;
                        }
                        Key::Enter => s.run(&roots),
                        // Down to the results; Tab and Shift+Tab (and Up) go
                        // through the fields.
                        Key::Down if !s.list.rows.is_empty() => s.in_field = false,
                        Key::Tab if s.field < 3 => s.field += 1,
                        Key::Tab if !s.list.rows.is_empty() => s.in_field = false,
                        Key::BackTab | Key::Up if s.field > 0 => s.field -= 1,
                        _ => {
                            s.field_mut().key(k);
                        }
                    }
                } else {
                    match k.key {
                        Key::Up if s.list.selected == 0 => {
                            s.in_field = true;
                            s.field = 3;
                        }
                        Key::Tab | Key::BackTab => {
                            s.in_field = true;
                            s.field = 0;
                        }
                        _ => {
                            if let ListOut::Activated(i) = s.list.key(k) {
                                if let Some(Some((p, line))) = s.hits.get(i).cloned() {
                                    self.goto_file(&p, Some(line), 0);
                                }
                            }
                        }
                    }
                }
            }
            Tab::Scm => {
                let root = self.scm_root();
                let s = &mut self.shell.scm;
                if k.key == Key::Enter && k.mods.ctrl {
                    if let Err(e) = s.commit() {
                        self.say(e);
                    }
                    return;
                }
                if s.in_field {
                    match k.key {
                        Key::Enter => {
                            if let Err(e) = s.commit() {
                                self.say(e);
                            }
                        }
                        Key::Down | Key::Tab => s.in_field = false,
                        _ => {
                            s.message.key(k);
                        }
                    }
                } else {
                    match k.key {
                        Key::Up if s.list.selected == 0 => s.in_field = true,
                        Key::Tab => s.in_field = true,
                        Key::Char(' ') => {
                            let i = s.list.selected;
                            s.toggle_stage(i);
                        }
                        // o: the file itself (Enter shows its changes).
                        Key::Char('o') => {
                            if let Some(Some((_, p))) = s.entries.get(s.list.selected).cloned() {
                                self.goto_file(&root.join(p), None, 0);
                            }
                        }
                        _ => {
                            if let ListOut::Activated(i) = s.list.key(k) {
                                if let Some(Some((staged, p))) = s.entries.get(i).cloned() {
                                    self.scm_diff(staged, &p);
                                }
                            }
                        }
                    }
                }
            }
            Tab::Problems => self.problems_key(k),
            Tab::Testing => self.testing_key(k),
            Tab::OpenEditors => self.open_editors_key(k),
            Tab::Debug => {
                // Delete on a watch, a watchpoint or a breakpoint removes it.
                let sel = self.shell.debug_view.selected;
                if k.key == Key::Delete {
                    match self.dbx.rows.get(sel).cloned() {
                        Some(super::debug_panel::DbgRow::Watch(i)) => self.remove_watch(i),
                        Some(super::debug_panel::DbgRow::Watchpoint(i)) => self.remove_watchpoint(i),
                        Some(super::debug_panel::DbgRow::Breakpoint(p, l)) => self.toggle_breakpoint(p, l),
                        _ => {}
                    }
                    return;
                }
                // Enter: a frame looked at, a variable opened or shut, a
                // breakpoint's place; → / ← open and shut a variable.
                let sel = self.shell.debug_view.selected;
                let var_open = |wb: &Self| match wb.dbx.rows.get(sel) {
                    Some(super::debug_panel::DbgRow::Var(key, r)) if *r != 0 => Some(wb.dbx.expanded.contains(key)),
                    _ => None,
                };
                match k.key {
                    Key::Enter => self.debug_row_activate(sel),
                    Key::Right if var_open(self) == Some(false) => self.debug_row_activate(sel),
                    Key::Left if var_open(self) == Some(true) => self.debug_row_activate(sel),
                    _ => {
                        self.shell.debug_view.key(k);
                    }
                }
            }
            Tab::Extensions => match self.shell.extensions.list.key(k) {
                ListOut::Selected(i) | ListOut::Activated(i) => {
                    if let Some(d) = self.shell.extensions.describe(i) {
                        self.say(d);
                    }
                }
                _ => {}
            },
            Tab::Timeline => self.timeline_key(k),
            Tab::Pane(_) | Tab::Output | Tab::DebugConsole | Tab::Terminal => {}
        }
    }

    /// An Outline row's tooltip: its whole name, then its first lines.
    pub(super) fn outline_tip(&self, i: usize) -> Option<String> {
        let name = self.shell.outline.list.rows.get(i)?.text.clone();
        let &line = self.shell.outline.lines.get(i)?;
        let ei = self.editor_index()?;
        let doc = &self.windows[ei].ed.doc;
        let mut out = vec![format!("{name}  (line {})", line + 1)];
        for l in line..(line + 6).min(doc.len_lines()) {
            let t = doc.line(l).replace('\t', "    ");
            out.push(format!("  {}", t.chars().take(68).collect::<String>()));
        }
        Some(out.join("\n"))
    }

    pub(super) fn outline_goto_pub(&mut self, i: usize, focus: bool) {
        self.outline_goto(i, focus);
    }

    fn outline_goto(&mut self, i: usize, focus: bool) {
        let Some(&line) = self.shell.outline.lines.get(i) else { return };
        if let Some(ei) = self.editor_index() {
            // (A Markdown file shown as its Preview: the page goes to the heading.)
            let id = self.windows[ei].win.id;
            if self.doc_mode(id) == docview::Mode::Preview {
                let heading = self.windows[ei].ed.doc.line(line).trim().trim_start_matches('#').trim().to_string();
                self.preview_to_heading(id, &heading);
            }
            let name = self.shell.outline.list.rows.get(i).map(|r| r.text.clone()).unwrap_or_default();
            let w = &mut self.windows[ei];
            let line = line.min(w.ed.doc.len_lines().saturating_sub(1));
            // (On the symbol's name, where the line has it.)
            let text = w.ed.doc.line(line);
            let byte = text.find(name.as_str()).filter(|_| !name.is_empty()).unwrap_or(0);
            w.ed.cursor = w.ed.doc.line_byte_to_char(line, byte);
            w.ed.anchor = None;
            // (The view goes there too, a few lines of context above it,
            // though the Outline keeps the keys.)
            w.ed.scroll_y = line.saturating_sub(3);
            if focus {
                self.focus_editor();
            }
        }
    }

    pub(super) fn problem_goto(&mut self, i: usize) {
        if let Some(Some((p, line, col))) = self.shell.problem_at.get(i).cloned() {
            if p.as_os_str().is_empty() {
                return;
            }
            self.goto_file(&p, Some(line), col);
        }
    }

    // ---- the mouse ------------------------------------------------------------------------

    /// Clicks on the parts' edges and tabs, the views and the editor tabs.
    /// True when used. (Clicks inside a docked window go on to the window.)
    pub(super) fn shell_mouse(&mut self, m: &MouseEvent) -> bool {
        // The palette: a click picks; one outside closes it.
        if self.shell.palette.is_some() {
            let pr = self.palette_rect();
            if let MouseKind::Down(_) = m.kind {
                if !pr.contains(m.pos) {
                    self.shell.palette = None;
                    return true;
                }
            }
            let p = self.shell.palette.as_mut().unwrap();
            match p.list.mouse(m) {
                ListOut::Activated(i) | ListOut::Selected(i) if matches!(m.kind, MouseKind::Down(_)) => self.palette_pick(i),
                _ => {}
            }
            return true;
        }
        if self.ex_mouse(m) {
            return true;
        }
        let l = self.layout();
        // An edge between editor groups being dragged; a tab being dragged.
        if self.groups.drag.is_some() {
            match m.kind {
                MouseKind::Drag(_) => self.group_sash_drag(m.pos, l.editors),
                _ => self.groups.drag = None,
            }
            return true;
        }
        if let Some((id, from)) = self.groups.tab_drag {
            match m.kind {
                MouseKind::Drag(_) => {
                    // (A little way first: a click isn't a drag.)
                    let moved = (m.pos.x - from.x).abs() + (m.pos.y - from.y).abs() >= 2;
                    self.groups.drop = if moved && self.group_count() > 0 { self.tab_drop_at(m.pos) } else { None };
                    return true;
                }
                MouseKind::Up(_) => {
                    let dropped = self.groups.drop.take().is_some();
                    self.groups.tab_drag = None;
                    if dropped {
                        self.tab_drop(id, m.pos);
                    }
                    return true;
                }
                _ => {
                    self.groups.tab_drag = None;
                    self.groups.drop = None;
                }
            }
        }
        if matches!(m.kind, MouseKind::Down(Button::Left)) && self.group_sash_press(m.pos, l.editors) {
            return true;
        }
        if self.shell.dock.dragging() {
            match m.kind {
                MouseKind::Drag(_) => self.shell.dock.drag_to(m.pos),
                _ => {
                    self.shell.dock.end_drag();
                    self.save_look();
                }
            }
            self.layout_dock();
            return true;
        }
        // A section's header being dragged (before any list sees the drag).
        if self.shell.section_drag.is_some() && self.section_mouse(m) {
            return true;
        }
        // A view's list holding its scroll bar thumb gets the drag.
        if matches!(m.kind, MouseKind::Drag(_) | MouseKind::Up(_)) {
            if let Focus::View(t) = self.shell.focus {
                if let Some(list) = self.view_list(t) {
                    if list.mouse(m) == ListOut::Consumed {
                        return true;
                    }
                }
            }
        }
        // The Explorer's sections: their headers and lists.
        if self.section_mouse(m) {
            return true;
        }
        let press = matches!(m.kind, MouseKind::Down(Button::Left));
        // (The panel's top edge drags it taller, but not on a tab or button.)
        let on_panel_control = l.bottom.is_some_and(|r| m.pos.y == r.y && r.contains(m.pos)) && {
            let r = l.bottom.unwrap();
            let titles: Vec<(Tab, String)> = self.shell.dock.bottom.tabs.iter().map(|t| (*t, self.tab_title(*t))).collect();
            let title = |t: Tab| titles.iter().find(|(x, _)| *x == t).map(|(_, s)| s.clone()).unwrap_or_default();
            self.shell.dock.tab_rects(Side::Bottom, r, &title).iter().any(|(_, tr, _)| tr.contains(m.pos)) || self.panel_buttons().iter().any(|b| b.0.contains(m.pos))
        };
        if press && !on_panel_control && self.shell.dock.begin_drag(&l, m.pos) {
            self.shell.dock.maximized = false;
            return true;
        }
        // Breadcrumbs: a folder shows in the Explorer, the file or a symbol
        // opens Go to Symbol.
        // The wheel on the breadcrumbs or the tab row scrolls them sideways.
        let wheel = match m.kind {
            MouseKind::ScrollUp | MouseKind::ScrollLeft => Some(-1),
            MouseKind::ScrollDown | MouseKind::ScrollRight => Some(1),
            _ => None,
        };
        if let (Some(dir), Some(br)) = (wheel, l.breadcrumbs) {
            if br.contains(m.pos) {
                if let Some(id) = self.editor_index().map(|i| self.windows[i].win.id) {
                    let cur = match self.shell.crumb_scroll {
                        Some((o, w)) if w == id => o,
                        _ => self.shell.crumb_max,
                    };
                    self.shell.crumb_scroll = Some(((cur + dir * 4).clamp(0, self.shell.crumb_max), id));
                    self.layout_dock();
                }
                return true;
            }
        }
        let rows = self.tab_rows(&l);
        if let (Some(dir), Some(&(g, _))) = (wheel, rows.iter().find(|(_, r)| r.contains(m.pos))) {
            if self.shell.tab_more.iter().any(|t| t.2 == g) {
                let front = self.group_front(g);
                let eds = self.group_windows(g);
                let mine: Vec<u32> = self.shell.editor_tab_rects.iter().map(|t| t.0).filter(|id| eds.contains(id)).collect();
                let first = mine.first().and_then(|f| eds.iter().position(|id| id == f)).unwrap_or(0);
                let last_shown = mine.last().and_then(|f| eds.iter().position(|id| id == f)).unwrap_or(0);
                let start = if dir > 0 && last_shown + 1 < eds.len() { first + 1 } else if dir < 0 { first.saturating_sub(1) } else { first };
                self.shell.tab_scroll = Some((start, front));
                self.layout_dock();
                return true;
            }
        }
        if let Some(br) = l.breadcrumbs {
            if br.contains(m.pos) {
                if press {
                    let hit = self.shell.crumbs.iter().find(|(r, ..)| r.contains(m.pos)).map(|(_, _, c)| c.clone());
                    match hit {
                        Some(Crumb::Folder(d)) => {
                            self.shell.explorer.expand_path(&d);
                            self.show_tab(Tab::Explorer);
                        }
                        Some(Crumb::File) | Some(Crumb::Symbol(_)) => self.open_palette("@"),
                        None => {}
                    }
                }
                return true;
            }
        }
        // Editor tabs (each group's row).
        if press && self.shell.tab_more.iter().any(|t| t.0.contains(m.pos)) {
            self.open_tab_menu(m.pos);
            return true;
        }
        if let Some(&(g, _)) = rows.iter().find(|(_, r)| r.contains(m.pos)) {
            // A right-click: the tab's menu; a middle-click closes it.
            let hit = self.shell.editor_tab_rects.iter().find(|(_, r, _)| r.contains(m.pos)).map(|t| t.0);
            if let (Some(id), MouseKind::Down(Button::Right)) = (hit, m.kind) {
                self.tab_context_open(id, m.pos);
                return true;
            }
            if let (Some(id), MouseKind::Down(Button::Middle)) = (hit, m.kind) {
                self.tab_target = Some(id);
                self.run_command("tab.close");
                return true;
            }
            if press {
                let hit = self.shell.editor_tab_rects.iter().find(|(_, r, _)| r.contains(m.pos)).copied();
                match hit {
                    Some((id, _, x)) => {
                        // (A second click on the preview tab keeps it.)
                        let again = self.shell.tab_click.is_some_and(|(i, t)| i == id && t.elapsed() < Duration::from_millis(500));
                        self.shell.tab_click = Some((id, Instant::now()));
                        self.activate_pane(id);
                        if x.contains(m.pos) && self.pinned.contains(&id) {
                            self.run_command("tab.pin");
                        } else if x.contains(m.pos) {
                            self.run_command("window.close");
                        } else if again {
                            self.keep_preview();
                        } else {
                            // (Held: it may be dragged to another group.)
                            self.groups.tab_drag = Some((id, m.pos));
                        }
                    }
                    None => self.groups.active = g,
                }
            }
            return true;
        }
        // An empty group: a click makes it the one files open in.
        if press && self.group_count() > 1 {
            if let Some(&(g, _)) = self.groups.rects.iter().find(|(g, r)| r.contains(m.pos) && self.group_windows(*g).is_empty()) {
                self.groups.active = g;
                self.shell.focus = Focus::Editors;
                return true;
            }
        }
        for side in [Side::Left, Side::Bottom, Side::Right] {
            let Some(r) = l.part(side) else { continue };
            if !r.contains(m.pos) {
                continue;
            }
            // The top edge: tabs (and the panel's buttons).
            if m.pos.y == r.y {
                if side == Side::Bottom {
                    if let Some(a) = self.panel_buttons().into_iter().find(|b| b.0.contains(m.pos)).map(|b| b.1) {
                        if press {
                            self.panel_button(a);
                        }
                        return true;
                    }
                }
                // (The chat's [+] and delete, at the edge's right.)
                let chat_id = self.windows.iter().find(|w| w.special == Some("chat")).map(|w| w.win.id);
                let chat_here = chat_id.is_some_and(|id| self.shell.dock.part(side).current() == Some(Tab::Pane(id)));
                if chat_here {
                    if let Some((_, what)) = self.chat_border_buttons(r).into_iter().find(|(b, _)| b.contains(m.pos)) {
                        if press {
                            self.run_command(what);
                        }
                        return true;
                    }
                }
                if press {
                    let titles: Vec<(Tab, String)> = self.shell.dock.part(side).tabs.iter().map(|t| (*t, self.tab_title(*t))).collect();
                    let title = |t: Tab| titles.iter().find(|(x, _)| *x == t).map(|(_, s)| s.clone()).unwrap_or_default();
                    if let Some((t, tr, _)) = self.shell.dock.tab_rects(side, r, &title).into_iter().find(|(_, tr, _)| tr.contains(m.pos)) {
                        // (The chat's tab, shown: its ▾ lists the chats.)
                        if chat_here && Some(t) == chat_id.map(Tab::Pane) {
                            self.chat_list_popup(Point::new(tr.x, tr.y + 1));
                        } else {
                            self.show_tab(t);
                            self.layout_dock();
                        }
                    }
                }
                return true;
            }
            let cur = self.shell.dock.part(side).current();
            match cur {
                // A docked window: the chat's question field, else the window.
                Some(Tab::Pane(id)) => {
                    let is_chat = self.windows.iter().any(|w| w.win.id == id && w.special == Some("chat"));
                    let divider = if is_chat { self.chat_layout(r).divider } else { 0 };
                    if is_chat && m.pos.y >= divider {
                        if press && m.pos.y == divider {
                            self.chat_picker_click(r, m.pos);
                            return true;
                        }
                        if press {
                            self.chat_box_click(r, m.pos);
                        }
                        return true;
                    }
                    if press {
                        self.shell.focus = Focus::Editors;
                    }
                    return false;
                }
                Some(t) => {
                    if press || matches!(m.kind, MouseKind::ScrollUp | MouseKind::ScrollDown) {
                        if press {
                            self.shell.focus = Focus::View(t);
                        }
                        self.view_mouse(t, m, Dock::content(r));
                    }
                    return true;
                }
                None => return true,
            }
        }
        // A click on the editors takes focus back from the views.
        if press && l.editors.contains(m.pos) {
            self.shell.focus = Focus::Editors;
        }
        false
    }

    fn view_list(&mut self, t: Tab) -> Option<&mut ListView> {
        Some(match t {
            Tab::Explorer => &mut self.shell.explorer.list,
            Tab::Outline => &mut self.shell.outline.list,
            Tab::Search => &mut self.shell.search.list,
            Tab::Scm => &mut self.shell.scm.list,
            Tab::Problems => &mut self.shell.problems,
            Tab::Debug => &mut self.shell.debug_view,
            Tab::Extensions => &mut self.shell.extensions.list,
            Tab::Testing => &mut self.testing.list,
            Tab::Timeline => &mut self.shell.timeline.list,
            Tab::OpenEditors => &mut self.shell.open_editors,
            Tab::Pane(_) | Tab::Output | Tab::DebugConsole | Tab::Terminal => return None,
        })
    }

    fn view_mouse(&mut self, t: Tab, m: &MouseEvent, content: Rect) {
        // The Search view's fields and toggles, its first rows.
        if t == Tab::Search && m.pos.y - content.y < SEARCH_LIST_TOP {
            if matches!(m.kind, MouseKind::Down(Button::Left)) {
                if let Some(b) = search_buttons(content).into_iter().find(|b| b.0.contains(m.pos)) {
                    self.search_button(b.1);
                } else if m.pos.y - content.y < 4 {
                    self.shell.search.in_field = true;
                    self.shell.search.field = (m.pos.y - content.y) as u8;
                }
            }
            return;
        }
        // The Run and Debug toolbar, its first row.
        if t == Tab::Debug && m.pos.y == content.y {
            if matches!(m.kind, MouseKind::Down(Button::Left)) {
                self.debug_bar_click(m.pos);
            }
            return;
        }
        // The Problems filter, its first row.
        if t == Tab::Problems && m.pos.y == content.y {
            self.problems_filter_click(m, Rect::new(content.x, content.y, content.w, 1));
            return;
        }
        if t == Tab::OpenEditors {
            self.open_editors_mouse(m);
            return;
        }
        if t == Tab::Testing {
            self.testing_mouse(m, content);
            return;
        }
        // The Source Control message, its first row.
        if t == Tab::Scm && m.pos.y == content.y {
            if matches!(m.kind, MouseKind::Down(_)) {
                self.shell.scm.in_field = true;
            }
            return;
        }
        if t == Tab::Scm && (1..scm::SCM_LIST_TOP).contains(&(m.pos.y - content.y)) {
            if matches!(m.kind, MouseKind::Down(Button::Left)) {
                self.shell.scm.in_field = false;
                self.scm_click(m.pos, content);
            }
            return;
        }
        if matches!(m.kind, MouseKind::Down(_)) {
            match t {
                Tab::Search => self.shell.search.in_field = false,
                Tab::Scm => self.shell.scm.in_field = false,
                Tab::Problems => self.shell.pfilter.in_field = false,
                _ => {}
            }
        }
        if t == Tab::Scm && matches!(m.kind, MouseKind::Down(Button::Right)) {
            let l = &mut self.shell.scm.list;
            let row = l.scroll + (m.pos.y - l.area.y).max(0) as usize;
            if l.area.contains(m.pos) && self.shell.scm.entry(row).is_some() {
                self.shell.scm.list.select(row);
                self.scm_menu_open("file", m.pos);
            }
            return;
        }
        let Some(list) = self.view_list(t) else { return };
        let out = list.mouse(m);
        if t == Tab::Explorer && matches!(out, ListOut::Selected(_) | ListOut::Activated(_)) {
            self.shell.explorer.user_selected();
        }
        match (t, out) {
            (Tab::Explorer, ListOut::Activated(i)) if self.shell.explorer.is_up(i) => self.ex_command("up", i),
            (Tab::Explorer, ListOut::Activated(i)) => {
                if let Some(p) = self.shell.explorer.activate(i) {
                    self.goto_file(&p, None, 0);
                    self.keep_preview();
                }
            }
            // One click on a file: a look at it, in the preview tab.
            (Tab::Explorer, ListOut::Selected(i)) if matches!(m.kind, MouseKind::Down(Button::Left)) => {
                if let Some(p) = self.shell.explorer.file_at(i) {
                    self.preview_file(&p);
                }
            }
            (Tab::Extensions, ListOut::Selected(i) | ListOut::Activated(i)) => {
                if let Some(d) = self.shell.extensions.describe(i) {
                    self.say(d);
                }
            }
            (Tab::Debug, ListOut::Selected(i) | ListOut::Activated(i)) if matches!(m.kind, MouseKind::Down(Button::Left)) => self.debug_row_activate(i),
            (Tab::Outline, ListOut::Selected(i)) => self.outline_goto(i, false),
            (Tab::Outline, ListOut::Activated(i)) => self.outline_goto(i, true),
            (Tab::Search, ListOut::Activated(i)) => {
                if let Some(Some((p, line))) = self.shell.search.hits.get(i).cloned() {
                    self.goto_file(&p, Some(line), 0);
                }
            }
            (Tab::Scm, ListOut::Activated(i)) => {
                let root = self.scm_root();
                if let Some(Some((_, p))) = self.shell.scm.entries.get(i).cloned() {
                    self.goto_file(&root.join(p), None, 0);
                }
            }
            (Tab::Problems, ListOut::Activated(i) | ListOut::Selected(i)) => {
                if out == ListOut::Activated(i) {
                    self.problem_goto(i);
                }
            }
            _ => {}
        }
    }

    // ---- drawing --------------------------------------------------------------------------

    /// The palette, over everything but menus and dialogs.
    pub(super) fn draw_palette(&mut self, c: &mut Canvas, theme: &Theme) {
        if self.shell.palette.is_none() {
            return;
        }
        let r = self.palette_rect();
        let s = &theme.scheme;
        let p = self.shell.palette.as_mut().unwrap();
        c.fill(r, " ", s.menu);
        turbine_ui::frame::draw_frame(c, r, theme.style.menu_frame, s.menu);
        turbine_ui::frame::draw_title_in(c, r, p.title(), s.menu, 2);
        if theme.style.shadows {
            c.shadow(r, s.shadow);
        }
        p.input.draw(c, Rect::new(r.x + 1, r.y + 1, r.w - 2, 1), theme, true, "");
        // (The list shows its pick lit; the field keeps the cursor.)
        p.list.draw(c, Rect::new(r.x + 1, r.y + 2, r.w - 2, r.h - 3), theme, true);
        let before = str_width(&p.input.text[..p.input.cursor]) as i32;
        c.set_cursor(Point::new(r.x + 2 + before, r.y + 1), turbine_ui::CursorShape::Bar);
    }

    /// The editor tabs, the parts and their views (after the windows).
    pub(super) fn draw_shell(&mut self, c: &mut Canvas, theme: &Theme) {
        let l = self.layout();
        let s = &theme.scheme;
        // Editor tabs: each group's row, its front one lit; the group in
        // use with the active frame, the others plain.
        let grouped = self.group_count() > 1;
        for (g, tr) in self.tab_rows(&l) {
            let in_use = !grouped || g == self.groups.active;
            // (On the front window's top border: its line under the tabs.)
            let gfront = self.group_front(g);
            let fw = gfront.and_then(|id| self.windows.iter().find(|w| w.win.id == id));
            let editors_focused = self.shell.focus == Focus::Editors && self.dialog.is_none() && in_use;
            let line_style = if fw.is_some_and(|w| w.ed.help_look) {
                Style::new(s.help.fg, s.help.bg)
            } else if theme.style.title_bar {
                // (VB-DOS: the tabs on the window's title bar, magenta while
                // it has the keys.)
                if editors_focused { s.title_active } else { s.title_inactive }
            } else if in_use {
                s.frame_active
            } else {
                s.frame
            };
            let h = if theme.style.title_bar { " " } else if in_use { theme.style.active_frame.h } else { theme.style.inactive_frame.h };
            // (The group's own right end: the editors', or its place's.)
            let right = self.groups.rects.iter().find(|(x, _)| *x == g && grouped).map_or(l.editors.right(), |(_, r)| r.right());
            if theme.style.title_bar {
                // The whole bar, from the control box to the ▼▲ boxes.
                let bar = Rect::new(tr.x - 1, tr.y, right - 5 - (tr.x - 1), 1);
                c.fill(bar, " ", line_style);
                // (Its first column is the side bar's border, shared.)
                c.print(tr.x - 1, tr.y, "■", s.frame_icons);
                c.print(tr.right(), tr.y, " ", line_style);
            }
            // (An empty group's row: its frame says so; no tabs to draw.)
            if fw.is_none() {
                continue;
            }
            c.fill(tr, h, line_style);
            let mut tc = c.sub(tr);
            let icons = theme.style.icons;
            // The front tab as the originals title a window: a grey box
            // (QBasic's reverse title, the grey of the others' menus); the
            // rest plain on the border line.
            let active = if theme.style.title_reverse { s.frame_icons } else { s.menu };
            let mine = self.group_windows(g);
            let row_tabs: Vec<&(u32, Rect, Rect)> = self.shell.editor_tab_rects.iter().filter(|t| mine.contains(&t.0)).collect();
            let gaps: Vec<(i32, i32)> = row_tabs.iter().take(row_tabs.len().saturating_sub(1)).map(|t| (t.1.right(), t.1.y)).collect();
            for (id, r, x) in row_tabs.into_iter() {
                let Some(w) = self.windows.iter().find(|w| w.win.id == *id) else { continue };
                let on = Some(*id) == gfront;
                let stl = if on { active } else { line_style };
                // (The preview tab in italics, as VS Code shows it.)
                let stl = if self.shell.preview_tab == Some(*id) { Style { attrs: turbine_ui::theme::Attrs { italic: true, ..stl.attrs }, ..stl } } else { stl };
                tc.print(r.x, r.y, &editor_tab_name(w, icons), stl);
                // (A pinned tab: a pin where its × would be.)
                let close = if self.pinned.contains(id) { if icons { "\u{f435}" } else { "¤" } } else { "×" };
                tc.print(x.x, x.y, close, stl);
                tc.print(x.x + 1, x.y, " ", stl);
            }
            // (A thin line between neighbouring tabs, in the gap after each.)
            for (gx, gy) in gaps {
                tc.print(gx, gy, "│", line_style);
            }
            for (mr, n, _) in self.shell.tab_more.iter().filter(|t| t.2 == g) {
                tc.print(mr.x, mr.y, &format!("▼ {n}"), active);
            }
        }
        // Breadcrumbs.
        if let Some(br) = l.breadcrumbs {
            let row = s.crumbs;
            c.fill(br, " ", row);
            let mut bc = c.sub(br);
            // Powerline style: each part a segment, the file's in the
            // separators' colour; a solid arrow where the colour changes, a
            // thin one between parts of one colour. (Without Nerd Font
            // glyphs, CP437's ► and ›.)
            let n = self.shell.crumbs.len();
            let file_seg = Style { fg: s.crumbs_last.fg, bg: s.crumbs_sep.fg, ..row };
            let seg = |c: &Crumb| if matches!(c, Crumb::File) { file_seg } else { row };
            let (solid, thin) = if theme.style.icons { ("\u{e0b0}", "\u{e0b1}") } else { ("►", "›") };
            for (k, (r, t, c)) in self.shell.crumbs.iter().enumerate() {
                let st = seg(c);
                // (The last part in the current item's colour.)
                let text_st = if k + 1 == n && !matches!(c, Crumb::File) { Style { fg: s.crumbs_last.fg, ..st } } else { st };
                bc.print(r.x - 1, r.y, " ", st);
                bc.print(r.x, r.y, t, text_st);
                bc.print(r.right(), r.y, " ", st);
                let next = self.shell.crumbs.get(k + 1).map(|(_, _, c)| seg(c));
                match next {
                    Some(ns) if ns.bg == st.bg => bc.print(r.right() + 1, r.y, thin, Style { fg: s.crumbs_sep.fg, ..st }),
                    Some(ns) => bc.print(r.right() + 1, r.y, solid, Style { fg: st.bg, bg: ns.bg, ..st }),
                    // (After the last: into the row, when it stood out.)
                    None if st.bg != row.bg => bc.print(r.right() + 1, r.y, solid, Style { fg: st.bg, bg: row.bg, ..st }),
                    None => 0,
                };
            }
            // (Cut off at either end: … there; the wheel scrolls.)
            if self.shell.crumbs.first().is_some_and(|(r, ..)| r.x < br.x + 1) {
                bc.print(br.x, br.y, "…", row);
            }
            if self.shell.crumbs.last().is_some_and(|(r, ..)| r.right() > br.right()) {
                bc.print(br.right() - 1, br.y, "…", row);
            }
        }
        let focused_side = self.focused_side();
        let modal = self.dialog.is_some() || self.menubar.is_open();
        for side in [Side::Left, Side::Bottom, Side::Right] {
            let Some(r) = l.part(side) else { continue };
            let focused = focused_side == Some(side);
            let titles: Vec<(Tab, String)> = self.shell.dock.part(side).tabs.iter().map(|t| (*t, self.tab_title(*t))).collect();
            let title = |t: Tab| titles.iter().find(|(x, _)| *x == t).map(|(_, s)| s.clone()).unwrap_or_default();
            self.shell.dock.draw_frame(c, theme, side, r, focused, &title);
            // (The chat's [+] and delete on its edge.)
            let chat_id = self.windows.iter().find(|w| w.special == Some("chat")).map(|w| w.win.id);
            if chat_id.is_some_and(|id| self.shell.dock.part(side).current() == Some(Tab::Pane(id))) {
                self.draw_chat_border(c, r, theme, focused);
            }
            if side == Side::Bottom {
                let fs = if focused && !theme.style.title_bar { Style { fg: s.frame_active.fg, ..s.panel_frame } } else { s.panel_frame };
                for (br, _, _, label) in self.panel_buttons() {
                    c.print(br.x, br.y, &label, fs);
                }
            }
            let inner = Dock::content(r);
            let view_focus = |t: Tab| focused && !modal && self.shell.focus == Focus::View(t);
            match self.shell.dock.part(side).current() {
                Some(Tab::Pane(id)) => {
                    let front = self.windows.last().is_some_and(|w| w.win.id == id) && self.shell.focus == Focus::Editors && !modal;
                    let chat_focus = self.shell.focus == Focus::Chat && !modal;
                    let Some(w) = self.windows.iter_mut().find(|w| w.win.id == id) else { continue };
                    let wi = w.win.inner();
                    let wr = w.win.rect;
                    if let Some(t) = &mut w.term {
                        t.draw(c, wi, theme, front);
                        if let Some((total, offset, len)) = t.terminal().and_then(|t| t.scrollbar()) {
                            if total > len {
                                let max = total - len;
                                turbine_ui::frame::draw_vscroll(c, wr.right() - 1, r.y + 1, r.h - 2, offset.min(max), len, total, s.scrollbar, theme.style.scroll);
                            }
                        }
                    } else {
                        // (The AI chat follows its end only as chat_log_edit
                        // says: scrolled up to read, it stays put.)
                        w.ed.draw(c, wi, theme, front, front && w.special != Some("chat"));
                        if front {
                            w.ed.draw_scrollbars(c, w.win.rect, theme);
                        }
                    }
                    if w.special == Some("chat") {
                        // The question field under the log.
                        let y = self.chat_layout(r).divider;
                        let fc = if focused { theme.style.active_frame } else { theme.style.inactive_frame };
                        let fs = if focused { s.frame_active } else { s.frame };
                        c.print(r.x, y, if fc.v == "║" { "╟" } else { "├" }, fs);
                        c.hline(r.x + 1, y, r.w - 2, "─", fs);
                        c.print(r.right() - 1, y, if fc.v == "║" { "╢" } else { "┤" }, fs);
                        // (The model and how hard it thinks, on that line.)
                        self.draw_chat_pickers(c, r, theme, focused);
                        // The mode (Ctrl+. or a click switches it), then the box.
                        self.draw_chat_box(c, r, theme, chat_focus);
                    }
                    // (A terminal group: the others beside it, a line between
                    // each, the one with the keys' brighter.)
                    for mid in self.term_members(id) {
                        let front = self.windows.last().is_some_and(|w| w.win.id == mid) && self.shell.focus == Focus::Editors && !modal;
                        let Some(w) = self.windows.iter_mut().find(|w| w.win.id == mid) else { continue };
                        let (wi, wr) = (w.win.inner(), w.win.rect);
                        let Some(t) = &mut w.term else { continue };
                        let fs = if front { s.frame_active } else { s.frame };
                        let v = if front { theme.style.active_frame.v } else { theme.style.inactive_frame.v };
                        c.vline(wr.x, wr.y + 1, (wr.h - 2).max(0), v, fs);
                        t.draw(c, wi, theme, front);
                        if let Some((total, offset, len)) = t.terminal().and_then(|t| t.scrollbar()) {
                            if total > len {
                                turbine_ui::frame::draw_vscroll(c, wr.right() - 1, wr.y + 1, wr.h - 2, offset.min(total - len), len, total, s.scrollbar, theme.style.scroll);
                            }
                        }
                    }
                }
                Some(Tab::Search) => {
                    let f = view_focus(Tab::Search);
                    let buttons = search_buttons(inner);
                    let sr = &mut self.shell.search;
                    let fw = (inner.w - SEARCH_BUTTONS_W).max(4);
                    let fields = [(&sr.query, "Search (Enter)"), (&sr.replace, "Replace (Enter: all)"), (&sr.include, "files to include"), (&sr.exclude, "files to exclude")];
                    for (k, (field, hint)) in fields.into_iter().enumerate() {
                        field.draw(c, Rect::new(inner.x, inner.y + k as i32, fw, 1), theme, f && sr.in_field && sr.field as usize == k, hint);
                    }
                    // (The toggles lit when on, as VS Code's in its field.)
                    for (r, id, label) in &buttons {
                        let on = match *id {
                            "search.case" => sr.case,
                            "search.word" => sr.word,
                            "search.regex" => sr.regex,
                            _ => false,
                        };
                        let st = if on { s.menu_selected } else { Style::new(s.panel_frame.fg, s.panel.bg) };
                        c.sub(inner).print(r.x, r.y, label, st);
                    }
                    let status = if sr.busy() { "Searching…".to_string() } else { sr.status.clone() };
                    c.sub(inner).print(inner.x + 1, inner.y + 4, &status, Style::new(s.panel_frame.fg, s.panel.bg));
                    let top = SEARCH_LIST_TOP;
                    sr.list.draw(c, Rect::new(inner.x, inner.y + top, inner.w, (inner.h - top).max(0)), theme, f && !sr.in_field);
                }
                Some(Tab::Debug) => {
                    let f = view_focus(Tab::Debug);
                    self.draw_debug_bar(c, Rect::new(inner.x, inner.y, inner.w, 1), theme);
                    self.shell.debug_view.draw(c, Rect::new(inner.x, inner.y + 1, inner.w, (inner.h - 1).max(0)), theme, f);
                }
                Some(Tab::Problems) => {
                    let f = view_focus(Tab::Problems);
                    self.draw_problems_filter(c, Rect::new(inner.x, inner.y, inner.w, 1), theme, f);
                    let in_field = self.shell.pfilter.in_field;
                    self.shell.problems.draw(c, Rect::new(inner.x, inner.y + 1, inner.w, (inner.h - 1).max(0)), theme, f && !in_field);
                }
                Some(Tab::Testing) => {
                    let f = view_focus(Tab::Testing);
                    self.draw_testing(c, inner, theme, f);
                }
                Some(Tab::Scm) => {
                    let f = view_focus(Tab::Scm);
                    let sc = &mut self.shell.scm;
                    sc.message.draw(c, Rect::new(inner.x, inner.y, inner.w, 1), theme, f && sc.in_field, "Message (Enter commits)");
                    let top = scm::SCM_LIST_TOP;
                    let list_r = Rect::new(inner.x, inner.y + top, inner.w, (inner.h - top).max(0));
                    sc.list.draw(c, list_r, theme, f && !sc.in_field);
                    self.draw_scm_buttons(c, inner, theme);
                }
                Some(t) => {
                    let f = view_focus(t);
                    // (The Explorer with its sections below it.)
                    let area = self.shell.dock.sections_in(side, r).map_or(inner, |(main, _)| main);
                    if let Some(list) = self.view_list(t) {
                        list.draw(c, area, theme, f);
                    }
                    self.draw_sections(c, theme, side, r, focused);
                }
                None => {}
            }
        }
    }

    // ---- automation -----------------------------------------------------------------------

    /// The parts, tabs and views as automation nodes.
    pub(super) fn shell_nodes(&self, mut root: Node) -> Node {
        let l = self.layout();
        if let Some(p) = &self.shell.palette {
            let r = self.palette_rect();
            let mut pn = Node::new("palette", "dialog", p.title(), r).focused(true);
            pn = pn.child(Node::new("palette.input", "input", p.title(), Rect::new(r.x + 1, r.y + 1, r.w - 2, 1)).focused(true).value(p.input.text.clone()));
            pn = pn.child(p.list.node("palette.list", "Results", false));
            root = root.child(pn);
        }
        if let Some(br) = l.breadcrumbs {
            let mut n = Node::new("breadcrumbs", "toolbar", "Breadcrumbs", br);
            for (k, (r, t, _)) in self.shell.crumbs.iter().enumerate() {
                n = n.child(Node::new(format!("breadcrumbs.{k}"), "button", t.clone(), *r));
            }
            root = root.child(n);
        }
        if l.editor_tabs.is_some() {
            let mut tabs = Node::new("editor_tabs", "tablist", "Open Editors", l.editor_tabs.unwrap());
            for (id, r, x) in &self.shell.editor_tab_rects {
                let w = self.windows.iter().find(|w| w.win.id == *id);
                let name = w.map(|w| w.name()).unwrap_or_default();
                let mut tab = Node::new(format!("editor_tab.{id}"), "tab", name.clone(), *r).focused(self.editor_index().map(|i| self.windows[i].win.id) == Some(*id));
                // (Hovering shows where the file is, as VS Code's tabs do.)
                if let Some(p) = w.and_then(|w| w.ed.doc.path.as_ref()) {
                    let shown = p.strip_prefix(&self.shell.explorer.root).map(|r| r.display().to_string()).unwrap_or_else(|_| p.display().to_string());
                    let dirty = w.is_some_and(|w| w.ed.doc.dirty);
                    tab = tab.tip(if dirty { format!("{shown} • unsaved") } else { shown });
                }
                tabs = tabs.child(tab);
                tabs = tabs.child(Node::new(format!("editor_tab.{id}.close"), "button", format!("Close {name}"), *x));
            }
            root = root.child(tabs);
        }
        for (side, name) in [(Side::Left, "Primary Side Bar"), (Side::Bottom, "Panel"), (Side::Right, "Secondary Side Bar")] {
            let Some(r) = l.part(side) else { continue };
            let key = format!("{side:?}").to_lowercase();
            let mut pn = Node::new(format!("part.{key}"), "pane", name, r).focused(self.focused_side() == Some(side));
            let titles: Vec<(Tab, String)> = self.shell.dock.part(side).tabs.iter().map(|t| (*t, self.tab_title(*t))).collect();
            let title = |t: Tab| titles.iter().find(|(x, _)| *x == t).map(|(_, s)| s.clone()).unwrap_or_default();
            for (t, tr, _) in self.shell.dock.tab_rects(side, r, &title) {
                pn = pn.child(Node::new(format!("tab.{}", t.key()), "tab", title(t), tr).focused(self.shell.dock.part(side).current() == Some(t)));
            }
            if side == Side::Bottom {
                for (br, action, name, _) in self.panel_buttons() {
                    pn = pn.child(Node::new(format!("panel.{action}"), "button", name, br));
                }
            }
            let inner = Dock::content(r);
            match self.shell.dock.part(side).current() {
                Some(Tab::Pane(id)) => {
                    if self.windows.iter().any(|w| w.win.id == id && w.special == Some("chat")) {
                        let cl = self.chat_layout(r);
                        for (b, what) in self.chat_border_buttons(r) {
                            let name = match what {
                                "chat.new" => "New Chat",
                                "chat.thinking" if self.chat_show_thinking => "Hide Thinking and Steps",
                                "chat.thinking" => "Show Thinking and Steps",
                                _ => "Delete This Chat",
                            };
                            pn = pn.child(Node::new(what, "button", name, b).tip(name));
                        }
                        pn = pn.child(
                            Node::new("chat.input", "input", "Ask AI", cl.field).focused(self.shell.focus == Focus::Chat).value(self.shell.chat_box.text.clone()),
                        );
                        let clip = self.shell.chat_box.clip_rect.get();
                        if clip.w > 0 {
                            pn = pn.child(Node::new("chat.attach", "button", "Attach files, folders or context (@)", clip));
                        }
                        let root = self.shell.explorer.root.clone();
                        for (i, (cr, x)) in self.shell.chat_box.chip_rects.borrow().iter().enumerate() {
                            if let Some(a) = self.shell.chat_box.attached.get(i) {
                                let name = a.label(&root);
                                pn = pn.child(Node::new(&format!("chat.attached.{i}"), "label", &name, *cr));
                                pn = pn.child(Node::new(&format!("chat.attached.{i}.remove"), "button", &format!("Remove {name}"), *x));
                            }
                        }
                    }
                }
                Some(t @ (Tab::Search | Tab::Scm)) => {
                    let focus = self.shell.focus == Focus::View(t);
                    if t == Tab::Search {
                        let sr = &self.shell.search;
                        let fw = (inner.w - SEARCH_BUTTONS_W).max(4);
                        let fields = [("search.query", "Search", &sr.query.text), ("search.replace", "Replace", &sr.replace.text), ("search.include", "Files to include", &sr.include.text), ("search.exclude", "Files to exclude", &sr.exclude.text)];
                        for (k, (id, label, text)) in fields.into_iter().enumerate() {
                            pn = pn.child(Node::new(id, "input", label, Rect::new(inner.x, inner.y + k as i32, fw, 1)).focused(focus && sr.in_field && sr.field as usize == k).value(text.clone()));
                        }
                        for (r, id, _) in search_buttons(inner) {
                            let (name, on) = match id {
                                "search.case" => ("Match Case", Some(sr.case)),
                                "search.word" => ("Match Whole Word", Some(sr.word)),
                                "search.regex" => ("Use Regular Expression", Some(sr.regex)),
                                _ => ("Replace All", None),
                            };
                            let mut n = Node::new(id, "button", name, r);
                            if let Some(on) = on {
                                n = n.value(if on { "on" } else { "off" }.to_string());
                            }
                            pn = pn.child(n);
                        }
                    } else {
                        pn = pn.child(Node::new("scm.message", "input", "Commit message", Rect::new(inner.x, inner.y, inner.w, 1)).focused(focus && self.shell.scm.in_field).value(self.shell.scm.message.text.clone()));
                    }
                    let list = if t == Tab::Search { &self.shell.search.list } else { &self.shell.scm.list };
                    let in_field = if t == Tab::Search { self.shell.search.in_field } else { self.shell.scm.in_field };
                    pn = pn.child(list.node(&format!("view.{}", t.key()), t.name(), focus && !in_field));
                    if t == Tab::Scm {
                        pn = self.scm_nodes(inner, pn);
                    }
                }
                Some(t) => {
                    let list = match t {
                        Tab::Explorer => &self.shell.explorer.list,
                        Tab::Outline => &self.shell.outline.list,
                        Tab::Problems => &self.shell.problems,
                        Tab::Extensions => &self.shell.extensions.list,
                        Tab::Testing => &self.testing.list,
                        _ => &self.shell.debug_view,
                    };
                    let mut ln = list.node(&format!("view.{}", t.key()), t.name(), self.shell.focus == Focus::View(t));
                    // (The Testing view's toolbar.)
                    if t == Tab::Testing {
                        for (r, cmd, label) in self.testing_buttons(Rect::new(ln.rect.x, ln.rect.y.saturating_sub(1), ln.rect.w, 1)) {
                            pn = pn.child(Node::new(cmd, "button", label.trim_start_matches(['▶', '■', ' ']).to_string(), r).tip(match cmd {
                                "testing.run_all" => "Run all the tests",
                                "testing.run_failed" => "Run the tests that failed again",
                                "testing.refresh" => "Look for tests again",
                                _ => "Stop the tests",
                            }));
                        }
                    }
                    // (The Explorer's rows: where each is, its size, dates, permissions and git.)
                    if t == Tab::Outline {
                        for it in &mut ln.children {
                            if let Some(i) = it.id.rsplit('.').next().and_then(|k| k.parse::<usize>().ok()) {
                                it.tip = self.outline_tip(i);
                            }
                        }
                    }
                    if t == Tab::Explorer {
                        for it in &mut ln.children {
                            if let Some(i) = it.id.rsplit('.').next().and_then(|k| k.parse::<usize>().ok()) {
                                it.tip = self.shell.explorer.describe(i);
                            }
                        }
                    }
                    pn = pn.child(ln);
                }
                None => {}
            }
            // The Explorer's sections (Outline, Timeline): their headers and lists.
            if let Some((_, secs)) = self.shell.dock.sections_in(side, r) {
                for (st, hdr, body) in secs {
                    pn = pn.child(Node::new(format!("section.{}", st.key()), "button", st.name(), hdr).tip(format!("{}: click to fold or open, drag to resize", st.name())));
                    let Some(b) = body else { continue };
                    let list = match st {
                        Tab::Timeline => &self.shell.timeline.list,
                        Tab::OpenEditors => &self.shell.open_editors,
                        _ => &self.shell.outline.list,
                    };
                    let mut ln = list.node(&format!("view.{}", st.key()), st.name(), self.shell.focus == Focus::View(st));
                    ln.rect = b;
                    if st == Tab::Outline {
                        for it in &mut ln.children {
                            if let Some(i) = it.id.rsplit('.').next().and_then(|k| k.parse::<usize>().ok()) {
                                it.tip = self.outline_tip(i);
                            }
                        }
                    }
                    pn = pn.child(ln);
                }
            }
            root = root.child(pn);
        }
        root
    }
}

/// A box character's arms (up, right, down, left) and weight (1 single,
/// 2 double); None for anything else.
fn arms(c: &str) -> Option<([bool; 4], u8)> {
    Some(match c {
        "─" => ([false, true, false, true], 1),
        "│" => ([true, false, true, false], 1),
        "┌" => ([false, true, true, false], 1),
        "┐" => ([false, false, true, true], 1),
        "└" => ([true, true, false, false], 1),
        "┘" => ([true, false, false, true], 1),
        "├" => ([true, true, true, false], 1),
        "┤" => ([true, false, true, true], 1),
        "┬" => ([false, true, true, true], 1),
        "┴" => ([true, true, false, true], 1),
        "┼" => ([true, true, true, true], 1),
        "═" => ([false, true, false, true], 2),
        "║" => ([true, false, true, false], 2),
        "╔" => ([false, true, true, false], 2),
        "╗" => ([false, false, true, true], 2),
        "╚" => ([true, true, false, false], 2),
        "╝" => ([true, false, false, true], 2),
        "╠" => ([true, true, true, false], 2),
        "╣" => ([true, false, true, true], 2),
        "╦" => ([false, true, true, true], 2),
        "╩" => ([true, true, false, true], 2),
        "╬" => ([true, true, true, true], 2),
        _ => return None,
    })
}

fn box_char(a: [bool; 4], w: u8) -> Option<&'static str> {
    let single = ["─", "│", "┌", "┐", "└", "┘", "├", "┤", "┬", "┴", "┼"];
    let double = ["═", "║", "╔", "╗", "╚", "╝", "╠", "╣", "╦", "╩", "╬"];
    let set = if w == 2 { double } else { single };
    set.into_iter().find(|c| arms(c).is_some_and(|(b, _)| b == a))
}

/// Where frames meet along the side bars' and panel's edges, their lines
/// join (┐ beside ─ becomes ┬; │ beside ─ becomes ├), so a part and the
/// editor window share one border.
pub(super) fn join_borders(surf: &mut turbine_ui::Surface, parts: &[Rect]) {
    let at = |surf: &turbine_ui::Surface, x: i32, y: i32| surf.get(x, y).and_then(|c| arms(&c.text));
    let mut changes = Vec::new();
    for r in parts {
        let mut cells = Vec::new();
        for x in r.x..r.right() {
            cells.push((x, r.y));
            cells.push((x, r.bottom() - 1));
        }
        for y in r.y..r.bottom() {
            cells.push((r.x, y));
            cells.push((r.right() - 1, y));
        }
        for (x, y) in cells {
            let Some((mut a, w)) = at(surf, x, y) else { continue };
            let before = a;
            // A neighbour of the same weight reaching toward this cell.
            let near = [(0, -1, 2usize, 0usize), (1, 0, 3, 1), (0, 1, 0, 2), (-1, 0, 1, 3)];
            for (dx, dy, back, mine) in near {
                if let Some((n, nw)) = at(surf, x + dx, y + dy) {
                    if nw == w && n[back] {
                        a[mine] = true;
                    }
                }
            }
            if a != before {
                if let Some(c) = box_char(a, w) {
                    changes.push((x, y, c));
                }
            }
        }
    }
    for (x, y, c) in changes {
        if let Some(cell) = surf.get_mut(x, y) {
            cell.text = c.into();
        }
    }
}

/// Commands the palette offers that no menu does: (label, keys, command).
pub(super) const PALETTE_ONLY: &[(&str, &str, &str)] = &[
    ("View: Timeline", "", "view.timeline"),
    ("Preferences: Open Keyboard Shortcuts", "", "options.keyboard_shortcuts"),
    ("Merge: Open in Merge Editor", "", "merge.open"),
    ("Notebook: Run Cell", "Ctrl+Enter", "notebook.run"),
    ("Notebook: Run All", "", "notebook.run_all"),
    ("Notebook: Run Cells Above", "", "notebook.run_above"),
    ("Notebook: Interrupt Kernel", "", "notebook.interrupt"),
    ("Notebook: Restart Kernel", "", "notebook.restart"),
    ("Notebook: Clear All Outputs", "", "notebook.clear_outputs"),
    ("Notebook: Add Code Cell", "", "notebook.add_code"),
    ("Notebook: Add Markdown Cell", "", "notebook.add_markdown"),
    ("Notebook: Show as JSON", "", "notebook.json"),
    ("Merge: Go to Next Conflict", "", "merge.next"),
    ("Merge: Go to Previous Conflict", "", "merge.prev"),
    ("Merge: Accept All Current", "", "merge.accept_all_current"),
    ("Merge: Accept All Incoming", "", "merge.accept_all_incoming"),
    ("Merge: Complete Merge", "", "merge.complete"),
    ("Help: Keyboard Shortcuts Reference", "", "help.keys"),
    ("Notifications: Show Notifications", "", "notifications.show"),
    ("Notifications: Clear All Notifications", "", "notifications.clear"),
    ("Notifications: Toggle Do Not Disturb Mode", "", "notifications.dnd"),
    ("View: Open Editors", "", "view.open_editors"),
    ("Problems: Focus Filter", "", "problems.filter"),
    ("View: Reopen Closed Editor", "Ctrl+Shift+T", "editor.reopen"),
    ("View: Pin Editor", "", "tab.pin"),
    ("View: Close Other Editors in Group", "", "tab.close_others"),
    ("View: Close Editors to the Right in Group", "", "tab.close_right"),
    ("View: Close Saved Editors in Group", "", "tab.close_saved"),
    ("View: Close All Editors in Group", "", "tab.close_all"),
    ("File: Copy Path of Active File", "", "tab.copy_path"),
    ("File: Copy Relative Path of Active File", "", "tab.copy_relative"),
    ("File: Open Externally", "", "tab.open_external"),
    ("File: Open With...", "", "tab.open_with"),
    ("File: Reveal Active File in Explorer View", "", "tab.reveal"),
    ("Editor: Show Hover", "Ctrl+K Ctrl+I", "lsp.hover"),
    ("File: Change End of Line Sequence", "", "file.line_ending"),
    ("Terminal: Kill the Active Terminal", "", "terminal.kill"),
    ("Terminal: Create New Terminal (With Profile)", "", "terminal.new_with_profile"),
    ("Terminal: Select Default Profile", "", "terminal.select_default_profile"),
    ("Terminal: Create Terminal Profile", "", "terminal.create_profile"),
    ("Terminal: Delete Terminal Profile", "", "terminal.delete_profile"),
    ("Terminal: Clear", "", "terminal.clear"),
    ("Terminal: Split Terminal", "", "terminal.split"),
    ("Terminal: Focus Next Terminal in Terminal Group", "", "terminal.focus_next"),
    ("Terminal: Focus Previous Terminal in Terminal Group", "", "terminal.focus_prev"),
    ("Terminal: Copy Selection", "", "terminal.copy"),
    ("View: Focus Active Editor", "", "view.focus_editor"),
    ("AI: Switch Chat Mode", "", "ai.chat_mode"),
    ("Help: Back", "", "help.back"),
    ("View: Split Editor", "Ctrl+\\", "view.split"),
];

/// The Search view: its results start below the four fields and the status.
pub(super) const SEARCH_LIST_TOP: i32 = 5;
/// Room right of the fields for the toggles.
pub(super) const SEARCH_BUTTONS_W: i32 = 10;

/// The Search view's buttons: Aa, ab and .* after the query; Replace All
/// after Replace. (rect, command, label)
pub(super) fn search_buttons(inner: Rect) -> Vec<(Rect, &'static str, &'static str)> {
    let x = inner.right() - SEARCH_BUTTONS_W + 1;
    vec![
        (Rect::new(x, inner.y, 3, 1), "search.case", "Aa "),
        (Rect::new(x + 3, inner.y, 3, 1), "search.word", "ab "),
        (Rect::new(x + 6, inner.y, 3, 1), "search.regex", ".* "),
        (Rect::new(x, inner.y + 1, 9, 1), "search.replace_all", "Replace…"),
    ]
}

/// A syntax colour's index, by its kind's name.
fn syn_kind(k: &str) -> u8 {
    turbine_ui::theme::SYNTAX_KINDS.iter().position(|x| *x == k).unwrap_or(0) as u8
}

/// Where a qualified name's own part starts: after its last `::` outside
/// brackets ("(anonymous namespace)::f" -> 23).
fn scope_prefix(name: &str) -> usize {
    let mut depth = 0i32;
    let mut cut = 0;
    let b = name.as_bytes();
    for i in 0..b.len() {
        match b[i] {
            b'(' | b'<' => depth += 1,
            b')' | b'>' => depth -= 1,
            b':' if depth == 0 && b.get(i + 1) == Some(&b':') => cut = i + 2,
            _ => {}
        }
    }
    cut.min(name.len())
}

/// Colours for "name<sep>value", as VS Code's variables: the name's scope
/// dim and the name bright, the value by kind (numbers, strings, true/false).
pub(super) fn named_value(name: &str, sep: &str, value: &str) -> Vec<(u32, u32, u8)> {
    let cut = scope_prefix(name);
    let mut out = vec![(0, cut as u32, syn_kind("comment")), (cut as u32, name.len() as u32, syn_kind("property"))];
    let at = name.len() + sep.len();
    if value == "{…}" {
        out.push((at as u32, (at + value.len()) as u32, syn_kind("comment")));
        return out;
    }
    let b = value.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let start = i;
        if c == b'"' || c == b'\'' {
            i += 1;
            while i < b.len() && b[i] != c {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i = (i + 1).min(b.len());
            out.push(((at + start) as u32, (at + i) as u32, syn_kind("string")));
            continue;
        }
        if c.is_ascii_alphanumeric() || c == b'_' {
            let prev_ok = start == 0 || !(b[start - 1].is_ascii_alphanumeric() || b[start - 1] == b'_');
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.') {
                i += 1;
            }
            let word = &value[start..i];
            let neg = start > 0 && b[start - 1] == b'-' && (start == 1 || !b[start - 2].is_ascii_alphanumeric());
            let kind = if c.is_ascii_digit() && prev_ok {
                Some("number")
            } else if matches!(word, "true" | "false" | "nullptr" | "NULL" | "nil" | "None" | "null") {
                Some("constant")
            } else {
                None
            };
            if let Some(k) = kind {
                let s0 = if neg { start - 1 } else { start };
                out.push(((at + s0) as u32, (at + i) as u32, syn_kind(k)));
            }
            continue;
        }
        i += value[i..].chars().next().map_or(1, char::len_utf8);
    }
    out
}

#[cfg(test)]
mod debug_colour_tests {
    use super::*;

    #[test]
    fn variables_coloured_by_kind() {
        assert_eq!(scope_prefix("(anonymous namespace)::title_screen"), 23);
        assert_eq!(scope_prefix("std::vector<a::b>::size"), 19);
        assert_eq!(scope_prefix("main"), 0);
        let s = named_value("k", " = ", "60");
        assert!(s.contains(&(4, 6, syn_kind("number"))), "{s:?}");
        let s = named_value("(anonymous namespace)::keys", " = ", "'\\000' <repeats 128 times>");
        assert!(s.contains(&(0, 23, syn_kind("comment"))) && s.contains(&(23, 27, syn_kind("property"))));
        assert!(s.contains(&(30, 36, syn_kind("string"))), "{s:?}");
        assert!(s.contains(&(46, 49, syn_kind("number"))), "the count: {s:?}");
        let s = named_value("p", " = ", "{x = -1, ok = true}");
        assert!(s.contains(&(9, 11, syn_kind("number"))) && s.contains(&(18, 22, syn_kind("constant"))), "{s:?}");
    }
}
