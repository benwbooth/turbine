//! The text editor view.

use crate::event::{Button, Key, KeyEvent, KeyKind, MouseEvent, MouseKind};
use crate::frame::{draw_hscroll, draw_vscroll};
use crate::geom::{Point, Rect};
use crate::surface::{Canvas, CursorShape};
use crate::theme::{Style, Theme};
use turbine_text::Document;
use turbine_text::unicode::{grapheme_boundaries, grapheme_width, visual_line};

/// The default tab size (Settings > Tab size changes it for every editor).
pub const TAB_WIDTH: usize = 4;

static TAB_SIZE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(TAB_WIDTH);
static INSERT_SPACES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static DETECT_INDENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Columns a tab spans (VS Code's editor.tabSize).
pub fn tab_width() -> usize {
    TAB_SIZE.load(std::sync::atomic::Ordering::Relaxed).clamp(1, 16)
}

/// VS Code's tab size, insert spaces and detect indentation, for every
/// editor.
pub fn set_indentation(tab_size: usize, insert_spaces: bool, detect: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    TAB_SIZE.store(tab_size.clamp(1, 16), Relaxed);
    INSERT_SPACES.store(insert_spaces, Relaxed);
    DETECT_INDENT.store(detect, Relaxed);
}

/// (tab size, insert spaces, detect indentation).
pub fn indentation() -> (usize, bool, bool) {
    use std::sync::atomic::Ordering::Relaxed;
    (tab_width(), INSERT_SPACES.load(Relaxed), DETECT_INDENT.load(Relaxed))
}

/// One grapheme of a laid-out line, in visual order.
#[derive(Clone, Debug)]
struct Placed {
    offset: usize,
    len: usize,
    col: usize,
    width: usize,
    /// Char offset of the grapheme in the line.
    char_off: usize,
}

fn layout(line: &str, base_rtl: Option<bool>) -> (Vec<Placed>, usize) {
    // Code reads left to right unless the window is set to RTL, so the
    // paragraph direction is never guessed from the first strong letter.
    let vis = visual_line(line, Some(base_rtl.unwrap_or(false)));
    // char offset for each byte boundary we need
    let mut char_at = std::collections::HashMap::with_capacity(vis.len());
    let mut n = 0;
    for (i, _) in line.char_indices() {
        char_at.insert(i, n);
        n += 1;
    }
    let mut col = 0;
    let mut out = Vec::with_capacity(vis.len());
    for g in vis {
        let s = &line[g.offset..g.offset + g.len];
        let width = if s == "\t" { tab_width() - col % tab_width() } else { grapheme_width(s) };
        out.push(Placed { offset: g.offset, len: g.len, col, width, char_off: char_at[&g.offset] });
        col += width;
    }
    (out, col)
}

/// A problem a language server found, placed in the document.
#[derive(Clone, Debug, PartialEq)]
pub struct DiagMark {
    pub line: usize,
    /// Byte range in the line (end may equal start: then one cell is marked).
    pub start: usize,
    pub end: usize,
    /// 1 error, 2 warning, 3 info, 4 hint.
    pub severity: u8,
    pub message: String,
}

/// The minimap's width in cells (eight chars of text each, as braille
/// dots), and the lines in each of its rows.
mod brackets;
mod guides;
mod multi;
mod pairs;
pub mod snippet;
pub use pairs::DEFAULT_PAIRS;
mod wrap;
mod structure;
mod sticky;
pub use structure::Structure;

pub const MINIMAP_W: i32 = 10;
const MINIMAP_LINES: usize = 4;

/// Lines a scroll step moves, times this (the Scroll speed setting): a
/// trackpad's step moves this many, a wheel's notch three times this.
pub static SCROLL_SPEED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

fn scroll_speed() -> isize {
    SCROLL_SPEED.load(std::sync::atomic::Ordering::Relaxed).clamp(1, 10) as isize
}

/// How long an AI's read or changed line stays marked.
pub const AGENT_MARK_FOR: std::time::Duration = std::time::Duration::from_secs(4);

#[derive(Debug)]
pub struct EditorView {
    pub doc: Document,
    /// Cursor as a char offset into the document.
    pub cursor: usize,
    /// Selection anchor (char offset); selection is anchor..cursor.
    pub anchor: Option<usize>,
    pub scroll_y: usize,
    pub scroll_x: usize,
    pref_col: Option<usize>,
    pub line_numbers: bool,
    pub overwrite: bool,
    /// Right-to-left paragraphs (None/false = left to right).
    pub base_rtl: Option<bool>,
    /// AI completion shown as ghost text after the cursor; a tap of Left
    /// Shift takes it (the workbench's Key::Tap).
    pub ghost: Option<String>,
    /// Overrides the cursor shape (vim's normal mode: a block).
    pub cursor_shape: Option<CursorShape>,
    /// The cursor when inserting (a setting: block by default); typing
    /// over (Insert) shows the other one.
    pub insert_shape: CursorShape,
    /// Syntax highlighting per line: (start byte, end byte, kind index),
    /// later spans over earlier. May lag an edit by a moment.
    pub highlights: Vec<Vec<(u32, u32, u8)>>,
    /// Problems from the language server.
    pub diagnostics: Vec<DiagMark>,
    /// Lines (0-based) with breakpoints, and where the debugger stopped.
    pub breakpoints: Vec<usize>,
    /// Breakpoints that aren't plain: 1 with a condition (or hit count),
    /// 2 a logpoint (logs, doesn't stop).
    pub bp_kinds: std::collections::HashMap<usize, u8>,
    /// The margin's dot column clicked: the line, for the workbench to
    /// toggle its breakpoint.
    pub breakpoint_click: Option<usize>,
    pub exec_line: Option<usize>,
    /// Lines with a background of their own (a diff's): 1 added, 2
    /// removed, 3 a hunk's header; and per line the byte ranges changed.
    pub line_bg: Vec<u8>,
    pub words: Vec<Vec<(u32, u32)>>,
    /// The other cursors (and their selections' anchors), when there are
    /// several; column selection mode (Shift+Up/Down add cursors).
    pub cursors: Vec<(usize, Option<usize>)>,
    /// Lines an AI read or changed just now (when): marked at the left edge
    /// for a few seconds, so what it does shows.
    pub agent_marks: std::collections::HashMap<usize, std::time::Instant>,
    /// An AI works here (the person typing elsewhere): its cursor shows,
    /// in the AI's colour, though this editor hasn't the keys.
    pub agent_cursor: Option<Style>,
    /// Scrolling stops with the last line at the bottom (a log, the AI
    /// chat), not past it into empty rows.
    pub no_scroll_past_end: bool,
    /// With no_scroll_past_end: kept at its end as it grows (a log), until
    /// the person scrolls up; scrolled back down to the end, it sticks again.
    pub stick_to_end: bool,
    /// Where it was scrolled when last drawn (a change since is the person's).
    drawn_scroll: usize,
    pub column_mode: bool,
    /// Long lines wrap at the window's edge (View > Word Wrap).
    pub wrap: bool,
    /// Column to wrap at when `wrap` is on (0: window's edge; >0: bounded by window's edge).
    pub wrap_column: usize,
    /// Spaces, tabs and line ends drawn faintly (· → ↵).
    pub show_whitespace: bool,
    /// The up-down bar inside the window's last column, not on its edge
    /// (the edge being the right side bar's, which drags to resize it).
    pub vbar_inside: bool,
    /// The sideways bar is over the last text row (the panel under the
    /// window): the up-down bar stops a row above it, an empty corner between.
    pub hbar_over_last_row: bool,
    /// Faint lines at each indent level (VS Code's indent guides).
    pub indent_guides: bool,
    /// (version, columns) of the file's indent step.
    guide_step: (u64, usize),
    /// Brackets coloured by depth (VS Code's bracket pair colourization).
    pub rainbow_brackets: bool,
    /// The bracket at the cursor and its partner marked.
    pub match_brackets: bool,
    brackets: brackets::BracketCache,
    /// Each line's change since the last commit, in the gutter: 1 added,
    /// 2 changed, 3 lines deleted after it.
    pub git_marks: Vec<u8>,
    /// Who last changed a line, when and why: drawn after it in grey.
    pub blame: Option<(usize, String)>,
    /// A help page: the scheme's help colours (QBasic's black, Borland's
    /// cyan), headings, links and their marks by highlight kind.
    pub help_look: bool,
    /// A tooltip made a window: the tooltip's colours, its syntax colours
    /// as the tooltip draws them (headings bright).
    pub tip_look: bool,
    /// Extra selected char ranges (vim's visual block).
    pub block: Vec<(usize, usize)>,
    /// Inlay hints from the language server, per line: (byte, text), shown
    /// before that byte; for the document version they were made for.
    pub inlays: std::collections::BTreeMap<usize, Vec<(usize, String)>>,
    pub inlays_version: u64,
    /// Semantic highlighting (like `highlights`, from the language server),
    /// over the tree-sitter colours; for the version it was made for.
    pub semantic: Vec<Vec<(u32, u32, u8)>>,
    /// Bytes of each line drawn as nothing (a Markdown page's markup: its
    /// `**`, backticks, fences) - the text keeps them, the eye doesn't see them.
    pub conceal: Vec<Vec<(u32, u32)>>,
    /// Indent with tabs whatever the settings say (a Makefile's recipes).
    pub hard_tabs: bool,
    /// The wheel's momentum: lines a second (+ down), the last turn, the
    /// part of a line moved so far, when it last moved.
    momentum: f64,
    wheel_at: Option<std::time::Instant>,
    wheel_turns: u32,
    glide_carry: f64,
    glide_at: Option<std::time::Instant>,
    /// Fingers on the trackpad: scrolling follows them a line a step, and
    /// their last moves (when, lines) give the glide's speed when they lift.
    pub touch_held: bool,
    touch_moves: std::collections::VecDeque<(std::time::Instant, isize)>,
    pub semantic_version: u64,
    /// The text's shape from its syntax tree (folds, nodes, definitions),
    /// for the version it was made for.
    pub structure: Structure,
    pub structure_version: u64,
    /// Folded regions: first line → last hidden line.
    pub folds: std::collections::BTreeMap<usize, usize>,
    /// (version, line count, cursor line) when the folds last followed an
    /// edit.
    fold_sync: (u64, usize, usize, bool),
    /// Selections Expand Selection grew from (Shrink goes back).
    expand_stack: Vec<(usize, usize)>,
    /// The language's line comment ("//", "#"), and whether a line ending
    /// in ':' opens a block (Python, YAML).
    pub line_comment: Option<String>,
    pub colon_indents: bool,
    /// The language's block comment ("/*", "*/"), if it has one.
    pub block_comment: Option<(String, String)>,
    /// Brackets and quotes close themselves (VS Code's auto closing), and
    /// which pairs (the language's).
    pub auto_close: bool,
    pub pairs: Vec<(char, char)>,
    /// A snippet being filled in (Tab to its next stop).
    pub snippet: Option<snippet::SnippetSession>,
    /// The language has its own idea of indentation (its indent query):
    /// after Enter at a line the quick rules didn't indent after, its line
    /// is left here for the language to be asked about (in the background;
    /// the new line is indented when it answers). And the words that close
    /// a block (typed alone on a line, it steps back).
    pub indent_queries: bool,
    pub asked_indent: Option<usize>,
    pub outdent_words: Vec<String>,
    /// Find's matches (char ranges, in order) and the current one.
    pub found: Vec<(usize, usize)>,
    pub found_current: Option<usize>,
    /// Text area from the last draw, for mouse hit testing.
    area: Rect,
    dragging: bool,
    /// Clicks in a row at one place: (where, when, how many) — two select
    /// a word, three the line, four the paragraph.
    clicks: Option<(usize, std::time::Instant, u8)>,
    /// Dragging after a multi-click: the unit (2 word, 3 line, 4 paragraph)
    /// and the first one's range, so the selection grows by whole units.
    unit_drag: Option<(u8, usize, usize)>,
    /// The widest line, measured at a version of the text.
    longest: std::cell::Cell<Option<(u64, usize)>>,
    /// A minimap at the right (Cursor's), when there's room; where it was
    /// drawn, and a drag on it.
    pub minimap: bool,
    /// Sticky Scroll: the first lines of the blocks the view's top is in,
    /// kept at the top (and those drawn there now).
    pub sticky_scroll: bool,
    sticky: Vec<usize>,
    /// Code lenses' titles by line ("3 references", "▶ Run"), shown dimmed
    /// after the line; where each was drawn, and the one clicked (line,
    /// which) for the workbench to run.
    pub lenses: std::collections::BTreeMap<usize, Vec<String>>,
    pub lenses_version: u64,
    lens_rects: Vec<(Rect, usize, usize)>,
    pub lens_click: Option<(usize, usize)>,
    minimap_rect: Option<Rect>,
    minimap_drag: bool,
    /// The cursor and text the view last followed: it scrolls to the
    /// cursor only when one of them changes (so the wheel can scroll away).
    followed: (usize, u64),
}

impl EditorView {
    pub fn new(doc: Document) -> Self {
        EditorView {
            doc,
            cursor: 0,
            anchor: None,
            scroll_y: 0,
            scroll_x: 0,
            pref_col: None,
            line_numbers: true,
            overwrite: false,
            base_rtl: None,
            ghost: None,
            cursor_shape: None,
            insert_shape: CursorShape::Block,
            highlights: Vec::new(),
            diagnostics: Vec::new(),
            breakpoints: Vec::new(),
            bp_kinds: std::collections::HashMap::new(),
            breakpoint_click: None,
            exec_line: None,
            line_bg: Vec::new(),
            words: Vec::new(),
            block: Vec::new(),
            cursors: Vec::new(),
            agent_marks: std::collections::HashMap::new(),
            agent_cursor: None,
            no_scroll_past_end: false,
            stick_to_end: true,
            drawn_scroll: usize::MAX,
            column_mode: false,
            vbar_inside: false,
            hbar_over_last_row: false,
            indent_guides: true,
            guide_step: (u64::MAX, 0),
            rainbow_brackets: true,
            match_brackets: true,
            brackets: Default::default(),
            wrap: false,
            wrap_column: 0,
            help_look: false,
            tip_look: false,
            found: Vec::new(),
            found_current: None,
            structure: Structure::default(),
            structure_version: u64::MAX,
            folds: Default::default(),
            fold_sync: (u64::MAX, 0, 0, false),
            expand_stack: Vec::new(),
            line_comment: None,
            colon_indents: false,
            block_comment: None,
            auto_close: true,
            pairs: DEFAULT_PAIRS.to_vec(),
            snippet: None,
            indent_queries: false,
            asked_indent: None,
            outdent_words: Vec::new(),
            inlays: std::collections::BTreeMap::new(),
            inlays_version: u64::MAX,
            semantic: Vec::new(),
            conceal: Vec::new(),
            hard_tabs: false,
            momentum: 0.0,
            wheel_at: None,
            wheel_turns: 0,
            glide_carry: 0.0,
            glide_at: None,
            touch_held: false,
            touch_moves: std::collections::VecDeque::new(),
            semantic_version: u64::MAX,
            area: Rect::default(),
            dragging: false,
            clicks: None,
            show_whitespace: false,
            git_marks: Vec::new(),
            blame: None,
            unit_drag: None,
            longest: std::cell::Cell::new(None),
            minimap: false,
            sticky_scroll: false,
            sticky: Vec::new(),
            lenses: Default::default(),
            lenses_version: u64::MAX,
            lens_rects: Vec::new(),
            lens_click: None,
            minimap_rect: None,
            minimap_drag: false,
            followed: (usize::MAX, u64::MAX),
        }
    }

    /// (line, column) of the cursor, both from 0.
    pub fn cursor_line_col(&self) -> (usize, usize) {
        let (line, byte) = self.doc.char_to_line_byte(self.cursor);
        (line, self.col_of(line, byte))
    }

    /// The inlay hints on a line, when they're for this text.
    fn line_inlays(&self, line: usize) -> &[(usize, String)] {
        if self.inlays_version != self.doc.version || self.base_rtl == Some(true) {
            return &[];
        }
        self.inlays.get(&line).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Columns the line's inlay hints take before `byte` (`inclusive`: the
    /// ones at it too: a char sits after the hints at its place, the cursor
    /// before them).
    fn inlay_shift(&self, line: usize, byte: usize, inclusive: bool) -> usize {
        self.line_inlays(line).iter().filter(|(b, _)| if inclusive { *b <= byte } else { *b < byte }).map(|(_, t)| turbine_text::unicode::str_width(t)).sum()
    }

    /// Columns the line's hidden bytes before `byte` would have taken
    /// (the markup is ASCII: a column a byte).
    fn conceal_shift(&self, line: usize, byte: usize) -> usize {
        self.conceal.get(line).map_or(0, |r| r.iter().filter(|(a, _)| (*a as usize) < byte).map(|(a, b)| (*b as usize).min(byte) - *a as usize).sum())
    }

    /// A byte drawn as nothing.
    fn concealed(&self, line: usize, byte: usize) -> bool {
        self.conceal.get(line).is_some_and(|r| r.iter().any(|(a, b)| (*a as usize) <= byte && byte < *b as usize))
    }

    /// The line's layout with inlay hints making room, hidden markup taking none.
    fn layout_line(&self, line: usize, text: &str) -> (Vec<Placed>, usize) {
        let (mut placed, mut total) = layout(text, self.base_rtl);
        if !self.line_inlays(line).is_empty() {
            for p in &mut placed {
                p.col += self.inlay_shift(line, p.offset, true);
            }
            total += self.inlay_shift(line, usize::MAX, true);
        }
        if self.conceal.get(line).is_some_and(|r| !r.is_empty()) {
            for p in &mut placed {
                p.col -= self.conceal_shift(line, p.offset);
                if self.concealed(line, p.offset) {
                    p.width = 0;
                }
            }
            total -= self.conceal_shift(line, usize::MAX);
        }
        (placed, total)
    }

    fn col_of(&self, line: usize, byte: usize) -> usize {
        let text = self.doc.line(line);
        let (placed, total) = layout(&text, self.base_rtl);
        let base = placed.iter().find(|p| p.offset == byte).map(|p| p.col).unwrap_or(total);
        (base + self.inlay_shift(line, byte, false)).saturating_sub(self.conceal_shift(line, byte))
    }

    fn byte_at_col(&self, line: usize, col: usize) -> usize {
        let text = self.doc.line(line);
        let (placed, _) = self.layout_line(line, &text);
        let mut best: Option<&Placed> = None;
        for p in &placed {
            if p.col <= col && col < p.col + p.width {
                return if col - p.col > p.width / 2 && p.width > 1 { p.offset + p.len } else { p.offset };
            }
            if p.col <= col {
                best = Some(p);
            }
        }
        match best {
            Some(_) if col >= placed.iter().map(|p| p.col + p.width).max().unwrap_or(0) => text.len(),
            Some(p) => p.offset,
            None => 0,
        }
    }

    /// Where the cursor is on screen (from the last draw), if visible.
    pub fn cursor_screen_pos(&self) -> Option<Point> {
        let (line, col) = self.cursor_line_col();
        if self.hidden(line) {
            return None;
        }
        let (row, x) = self.screen_place(line, col);
        let p = Point::new(self.area.x + self.gutter_width() + x as i32, self.area.y + row);
        self.area.contains(p).then_some(p)
    }

    /// The most severe problem at the cursor's line, if any.
    pub fn diagnostic_at_cursor(&self) -> Option<&DiagMark> {
        let (line, byte) = self.doc.char_to_line_byte(self.cursor);
        let on_line = self.diagnostics.iter().filter(|d| d.line == line);
        let mut best: Option<&DiagMark> = None;
        for d in on_line {
            let here = byte >= d.start && byte <= d.end.max(d.start + 1);
            let better = match best {
                None => true,
                Some(b) => (here, std::cmp::Reverse(d.severity)) > (byte >= b.start && byte <= b.end.max(b.start + 1), std::cmp::Reverse(b.severity)),
            };
            if better {
                best = Some(d);
            }
        }
        best
    }

    /// Move to the next (or previous) problem after the cursor, wrapping.
    pub fn goto_diagnostic(&mut self, forward: bool) -> Option<String> {
        if self.diagnostics.is_empty() {
            return None;
        }
        let mut marks: Vec<(usize, usize)> = self.diagnostics.iter().map(|d| (d.line, d.start)).collect();
        marks.sort();
        marks.dedup();
        let here = self.doc.char_to_line_byte(self.cursor);
        let target = if forward {
            marks.iter().find(|m| **m > here).or(marks.first())
        } else {
            marks.iter().rev().find(|m| **m < here).or(marks.last())
        }
        .copied()?;
        self.cursor = self.doc.line_byte_to_char(target.0, target.1);
        self.anchor = None;
        self.diagnostic_at_cursor().map(|d| d.message.clone())
    }

    pub fn selection(&self) -> Option<(usize, usize)> {
        let a = self.anchor?;
        if a == self.cursor {
            return None;
        }
        Some((a.min(self.cursor), a.max(self.cursor)))
    }

    pub fn selected_text(&self) -> Option<String> {
        self.selection().map(|(a, b)| self.doc.rope.slice(a..b).to_string())
    }

    pub fn delete_selection(&mut self) -> bool {
        if let Some((a, b)) = self.selection() {
            self.doc.remove(a, b, self.cursor);
            self.cursor = a;
            self.anchor = None;
            true
        } else {
            self.anchor = None;
            false
        }
    }

    pub fn insert_text(&mut self, text: &str) {
        self.delete_selection();
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if self.overwrite && !text.contains('\n') {
            let (line, byte) = self.doc.char_to_line_byte(self.cursor);
            let lt = self.doc.line(line);
            if byte < lt.len() {
                let b = grapheme_boundaries(&lt);
                let next = b.iter().find(|&&x| x > byte).copied().unwrap_or(lt.len());
                let end = self.doc.line_byte_to_char(line, next);
                self.doc.remove(self.cursor, end, self.cursor);
            }
        }
        self.doc.insert(self.cursor, &text, self.cursor);
        self.cursor += text.chars().count();
        self.pref_col = None;
        self.ghost = None;
    }

    fn move_to(&mut self, ch: usize, select: bool) {
        if select {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
        } else {
            self.anchor = None;
        }
        self.cursor = ch.min(self.doc.rope.len_chars());
        self.doc.break_undo_group();
        self.ghost = None;
    }

    fn grapheme_step(&self, forward: bool) -> usize {
        let (line, byte) = self.doc.char_to_line_byte(self.cursor);
        let text = self.doc.line(line);
        let b = grapheme_boundaries(&text);
        if forward {
            match b.iter().find(|&&x| x > byte) {
                Some(&x) => self.doc.line_byte_to_char(line, x),
                None if line + 1 < self.doc.len_lines() => self.doc.rope.line_to_char(line + 1),
                None => self.cursor,
            }
        } else {
            match b.iter().rev().find(|&&x| x < byte) {
                Some(&x) => self.doc.line_byte_to_char(line, x),
                None if line > 0 => self.doc.line_byte_to_char(line - 1, usize::MAX),
                None => 0,
            }
        }
    }

    fn word_step(&self, forward: bool) -> usize {
        let rope = &self.doc.rope;
        let n = rope.len_chars();
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut i = self.cursor;
        if forward {
            while i < n && is_word(rope.char(i)) {
                i += 1;
            }
            while i < n && !is_word(rope.char(i)) {
                i += 1;
            }
        } else {
            while i > 0 && !is_word(rope.char(i - 1)) {
                i -= 1;
            }
            while i > 0 && is_word(rope.char(i - 1)) {
                i -= 1;
            }
        }
        i
    }

    fn vertical(&mut self, delta: isize, select: bool) {
        let (line, col) = self.cursor_line_col();
        let col = *self.pref_col.get_or_insert(col);
        if let Some(ch) = self.wrapped_vertical(delta, col) {
            let pref = self.pref_col;
            self.move_to(ch, select);
            self.pref_col = pref;
            return;
        }
        // (Folded lines are stepped over.)
        let target = self.step_visible(line, delta);
        let byte = self.byte_at_col(target, col);
        let ch = self.doc.line_byte_to_char(target, byte);
        let pref = self.pref_col;
        self.move_to(ch, select);
        self.pref_col = pref;
    }

    /// Handle a key. Returns true if the editor used it.
    fn handle_key_one(&mut self, ev: &KeyEvent, clipboard: &mut String) -> bool {
        if ev.kind == KeyKind::Release {
            return false;
        }
        let m = ev.mods;
        let sel = m.shift;
        let page = self.area.h.max(1) as isize;
        self.sync_folds();
        if !matches!(ev.key, Key::Right | Key::Left) || !(m.shift && m.alt) {
            self.expand_stack.clear();
        }
        if self.structure_key(ev) {
            self.pref_col = None;
            return true;
        }
        match ev.key {
            Key::Char(c) if !m.ctrl && !m.alt && !m.meta => {
                if !self.typed_pair(c) {
                    self.insert_text(&c.to_string());
                }
                self.outdent_typed_word();
                return true;
            }
            _ => {}
        }
        if ev.is_ctrl('z') {
            if let Some(c) = self.doc.undo() {
                self.cursor = c.min(self.doc.rope.len_chars());
                self.anchor = None;
            }
        } else if ev.is_ctrl('y') {
            if let Some(c) = self.doc.redo() {
                self.cursor = c.min(self.doc.rope.len_chars());
                self.anchor = None;
            }
        } else if ev.is_ctrl('a') {
            self.anchor = Some(0);
            self.cursor = self.doc.rope.len_chars();
        } else if ev.is_ctrl('c') || (ev.key == Key::Insert && m.ctrl) {
            if let Some(t) = self.selected_text() {
                *clipboard = t;
            }
        } else if ev.is_ctrl('x') || (ev.key == Key::Delete && m.shift) {
            if let Some(t) = self.selected_text() {
                *clipboard = t;
                self.delete_selection();
            }
        } else if ev.is_ctrl('v') || (ev.key == Key::Insert && m.shift) {
            let t = clipboard.clone();
            self.insert_text(&t);
        } else {
            match ev.key {
                Key::Left if m.ctrl => self.move_to(self.word_step(false), sel),
                Key::Right if m.ctrl => self.move_to(self.word_step(true), sel),
                Key::Left => {
                    let t = if !sel && let Some((a, _)) = self.selection() { a } else { self.grapheme_step(false) };
                    self.move_to(t, sel)
                }
                Key::Right => {
                    let t = if !sel && let Some((_, b)) = self.selection() { b } else { self.grapheme_step(true) };
                    self.move_to(t, sel)
                }
                Key::Up => self.vertical(-1, sel),
                Key::Down => self.vertical(1, sel),
                Key::PageUp => {
                    self.scroll_y = self.step_visible(self.scroll_y, -page);
                    self.vertical(-page, sel)
                }
                Key::PageDown => {
                    self.scroll_y = self.step_visible(self.scroll_y, page);
                    self.vertical(page, sel)
                }
                Key::Home if m.ctrl => self.move_to(0, sel),
                Key::End if m.ctrl => self.move_to(self.doc.rope.len_chars(), sel),
                Key::Home => {
                    let (line, _) = self.doc.char_to_line_byte(self.cursor);
                    let text = self.doc.line(line);
                    let indent = text.len() - text.trim_start().len();
                    let (_, byte) = self.doc.char_to_line_byte(self.cursor);
                    let target = if byte == indent { 0 } else { indent };
                    self.move_to(self.doc.line_byte_to_char(line, target), sel)
                }
                Key::End => {
                    let (line, _) = self.doc.char_to_line_byte(self.cursor);
                    self.move_to(self.doc.line_byte_to_char(line, usize::MAX), sel)
                }
                // Shift+Enter: a bare newline (agents type literal text this way).
                Key::Enter if m.shift && !m.ctrl && !m.alt => self.insert_text("\n"),
                Key::Enter if !m.ctrl && !m.alt => self.smart_newline(),
                Key::Tab if !m.ctrl && !m.alt && m.shift => self.indent_lines(false),
                Key::Tab if !m.ctrl && !m.alt && self.selection().is_some_and(|(a, b)| self.doc.rope.char_to_line(a) != self.doc.rope.char_to_line(b)) => self.indent_lines(true),
                // (Tab indents, or takes the language server's completion
                // (the workbench's); a tap of Left Shift takes the grey AI
                // suggestion.)
                Key::Tab if !m.ctrl && !m.alt => {
                    // (The file's own indent: a tab where it uses tabs,
                    // else spaces to the next tab stop.)
                    let (_, col) = self.cursor_line_col();
                    if self.indent_unit() == "\t" {
                        self.insert_text("\t");
                    } else {
                        self.insert_text(&" ".repeat(tab_width() - col % tab_width()));
                    }
                }
                Key::Backspace if self.delete_pair() => {}
                Key::Backspace => {
                    if !self.delete_selection() {
                        let from = self.grapheme_step(false);
                        if from < self.cursor {
                            self.doc.remove(from, self.cursor, self.cursor);
                            self.cursor = from;
                        }
                    }
                    self.ghost = None;
                }
                Key::Delete if !m.shift => {
                    if !self.delete_selection() {
                        let to = self.grapheme_step(true);
                        if to > self.cursor {
                            self.doc.remove(self.cursor, to, self.cursor);
                        }
                    }
                    self.ghost = None;
                }
                Key::Insert if m == Default::default() => self.overwrite = !self.overwrite,
                Key::Esc if self.ghost.is_some() => self.ghost = None,
                _ => return false,
            }
        }
        if !matches!(ev.key, Key::Up | Key::Down | Key::PageUp | Key::PageDown) {
            self.pref_col = None;
        }
        true
    }

    /// What `n` clicks at a char select: 2 its word, 3 its line (with the
    /// line's end), 4 its paragraph (the non-blank lines around it).
    fn click_unit(&self, ch: usize, n: u8) -> (usize, usize) {
        let r = &self.doc.rope;
        let len = r.len_chars();
        match n {
            2 => {
                let is_w = |c: char| c.is_alphanumeric() || c == '_';
                let at = ch.min(len.saturating_sub(1));
                let kind = |c: char| if is_w(c) { 0 } else if c.is_whitespace() { 1 } else { 2 };
                if len == 0 || r.char(at) == '\n' {
                    return (ch, ch);
                }
                let k = kind(r.char(at));
                let (mut a, mut b) = (at, at + 1);
                while a > 0 && r.char(a - 1) != '\n' && kind(r.char(a - 1)) == k {
                    a -= 1;
                }
                while b < len && r.char(b) != '\n' && kind(r.char(b)) == k {
                    b += 1;
                }
                (a, b)
            }
            3 => {
                let l = r.char_to_line(ch);
                let b = if l + 1 < r.len_lines() { r.line_to_char(l + 1) } else { len };
                (r.line_to_char(l), b)
            }
            _ => {
                let lines = r.len_lines();
                let blank = |l: usize| self.doc.line(l).trim().is_empty();
                let l = r.char_to_line(ch);
                let (mut a, mut b) = (l, l);
                while a > 0 && !blank(a - 1) {
                    a -= 1;
                }
                while b + 1 < lines && !blank(b + 1) {
                    b += 1;
                }
                let end = if b + 1 < lines { r.line_to_char(b + 1) } else { len };
                (r.line_to_char(a), end)
            }
        }
    }

    /// The char under a cell of the text (None off the text or on the
    /// line numbers).
    pub fn char_at(&self, p: Point) -> Option<usize> {
        if !self.area.contains(p) || (self.line_numbers && p.x < self.area.x + self.gutter_width()) {
            return None;
        }
        Some(self.pos_to_char(p))
    }

    /// The error or warning under a cell of the text (for its tooltip).
    pub fn diagnostic_at(&self, p: Point) -> Option<&DiagMark> {
        if !self.area.contains(p) || (self.line_numbers && p.x < self.area.x + self.gutter_width()) {
            return None;
        }
        let ch = self.pos_to_char(p);
        let (line, byte) = self.doc.char_to_line_byte(ch);
        self.diagnostics.iter().filter(|d| d.line == line).find(|d| byte >= d.start && (byte < d.end || (d.end <= d.start && byte == d.start)))
    }

    fn pos_to_char(&self, p: Point) -> usize {
        if let Some(ch) = self.wrapped_pos(p.y - self.area.y, p.x - self.area.x - self.gutter_width()) {
            return ch;
        }
        let line = self.step_visible(self.scroll_y, (p.y - self.area.y).max(0) as isize);
        let col = (self.scroll_x as i32 + p.x - self.area.x - self.gutter_width()).max(0) as usize;
        let byte = self.byte_at_col(line, col);
        self.doc.line_byte_to_char(line, byte)
    }

    /// The first line the minimap shows (it scrolls with the text when the
    /// file is longer than it can show at two lines a row).
    fn minimap_top(&self, h: i32) -> usize {
        let total = self.doc.len_lines();
        let cap = (h.max(1) as usize) * MINIMAP_LINES;
        if total <= cap {
            return 0;
        }
        let room = total.saturating_sub(self.area.h.max(1) as usize).max(1);
        (self.scroll_y.min(room) * (total - cap)) / room
    }

    /// Scroll so the line under the minimap's row `y` is in the middle.
    fn minimap_scroll_to(&mut self, y: i32) {
        let Some(mr) = self.minimap_rect else { return };
        let line = self.minimap_top(mr.h) + (y - mr.y).clamp(0, mr.h - 1) as usize * MINIMAP_LINES;
        let h = self.area.h.max(1) as usize;
        let max = self.doc.len_lines().saturating_sub(h);
        self.scroll_y = line.saturating_sub(h / 2).min(max);
    }

    fn draw_minimap(&self, c: &mut Canvas, theme: &Theme) {
        let Some(mr) = self.minimap_rect else { return };
        let s = &theme.scheme;
        let top = self.minimap_top(mr.h);
        let (vis_a, vis_b) = (self.scroll_y, self.scroll_y + self.area.h.max(1) as usize);
        // Braille: each cell is 2 dots across by 4 down; a dot is 4 chars of
        // a line, lit when any of them isn't blank, in the code's colour.
        const BITS: [[u32; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];
        let total = self.doc.len_lines();
        for row in 0..mr.h {
            let first = top + row as usize * MINIMAP_LINES;
            // The lines in this row: their text, and a colour per dot column.
            let lines: Vec<Option<(Vec<char>, usize)>> = (0..MINIMAP_LINES)
                .map(|d| {
                    let li = first + d;
                    (li < total).then(|| (self.doc.line(li).chars().collect(), li))
                })
                .collect();
            let in_view = (first..first + MINIMAP_LINES).any(|l| l >= vis_a && l < vis_b && l < total.max(1));
            // (The view's rows in their colours, the rest dimmed: no band
            // over the text.)
            let bg = s.editor.bg;
            for k in 0..mr.w as usize {
                let mut bits = 0u32;
                let mut colour = None;
                for (dy, line) in lines.iter().enumerate() {
                    let Some((chars, li)) = line else { continue };
                    for dx in 0..2 {
                        let from = (k * 2 + dx) * 4;
                        let Some(off) = (from..from + 4).find(|&i| chars.get(i).is_some_and(|c| !c.is_whitespace())) else { continue };
                        bits |= BITS[dx][dy];
                        if colour.is_none() {
                            let byte: usize = chars[..off].iter().map(|c| c.len_utf8()).sum();
                            let kind = self
                                .highlights
                                .get(*li)
                                .and_then(|spans| spans.iter().rev().find(|(a, b, _)| (*a as usize) <= byte && byte < *b as usize))
                                .map(|&(_, _, k)| k as usize);
                            colour = Some(kind.and_then(|k| s.syntax.get(k).copied().flatten()).unwrap_or(s.editor.fg));
                        }
                    }
                }
                let glyph = char::from_u32(0x2800 + bits).unwrap_or(' ').to_string();
                let fg = if in_view { colour.unwrap_or(s.editor.fg) } else { s.editor_ghost.fg };
                c.print(mr.x + k as i32, mr.y + row, &glyph, crate::theme::Style::new(fg, bg));
            }
        }
    }

    pub fn handle_mouse(&mut self, ev: &MouseEvent) -> bool {
        if matches!(ev.kind, MouseKind::Down(_)) {
            self.stop_glide();
        }
        // The minimap: a click or drag scrolls there.
        if let Some(mr) = self.minimap_rect {
            match ev.kind {
                MouseKind::Down(Button::Left) if mr.contains(ev.pos) => {
                    self.minimap_drag = true;
                    self.minimap_scroll_to(ev.pos.y);
                    return true;
                }
                MouseKind::Drag(Button::Left) if self.minimap_drag => {
                    self.minimap_scroll_to(ev.pos.y);
                    return true;
                }
                MouseKind::Up(_) if self.minimap_drag => {
                    self.minimap_drag = false;
                    return true;
                }
                MouseKind::ScrollUp | MouseKind::ScrollDown if mr.contains(ev.pos) => {
                    let up = ev.kind == MouseKind::ScrollUp;
                    let max = self.doc.len_lines().saturating_sub(1);
                    self.scroll_y = if up { self.scroll_y.saturating_sub(6) } else { (self.scroll_y + 6).min(max) };
                    return true;
                }
                _ => {}
            }
        }
        // A code lens: for the workbench to run.
        if let MouseKind::Down(Button::Left) = ev.kind {
            let covered = self.area.y + self.sticky.len() as i32;
            if let Some(&(_, line, k)) = self.lens_rects.iter().find(|(r, ..)| r.contains(ev.pos) && r.y >= covered) {
                self.lens_click = Some((line, k));
                return true;
            }
        }
        // A stuck line: there, shown in its place (under the others).
        if let MouseKind::Down(Button::Left) = ev.kind {
            if self.area.contains(ev.pos) {
                if let Some(line) = self.sticky_at(ev.pos.y - self.area.y) {
                    let t = self.doc.line(line);
                    let indent = t.chars().take_while(|c| *c == ' ' || *c == '\t').count();
                    self.scroll_y = line;
                    self.anchor = None;
                    self.move_to(self.doc.rope.line_to_char(line) + indent, false);
                    return true;
                }
            }
        }
        match ev.kind {
            // The margin's dot column: a breakpoint on or off there.
            MouseKind::Down(Button::Left) if self.area.contains(ev.pos) && self.line_numbers && ev.pos.x == self.area.x => {
                let line = self.step_visible(self.scroll_y, (ev.pos.y - self.area.y) as isize);
                self.breakpoint_click = Some(line);
                true
            }
            // The gutter's fold marker.
            MouseKind::Down(Button::Left) if self.area.contains(ev.pos) && self.line_numbers && ev.pos.x == self.area.x + self.gutter_width() - 1 => {
                let line = self.step_visible(self.scroll_y, (ev.pos.y - self.area.y) as isize);
                if !self.toggle_fold_at(line) {
                    let ch = self.doc.rope.line_to_char(line);
                    self.move_to(ch, false);
                }
                true
            }
            MouseKind::Down(Button::Left) if self.area.contains(ev.pos) => {
                let ch = self.pos_to_char(ev.pos);
                let n = match self.clicks {
                    Some((at, t, n)) if at == ch && t.elapsed() < std::time::Duration::from_millis(400) && !ev.mods.shift => n % 4 + 1,
                    _ => 1,
                };
                self.clicks = Some((ch, std::time::Instant::now(), n));
                if n > 1 {
                    let (a, b) = self.click_unit(ch, n);
                    self.anchor = Some(a);
                    self.cursor = b;
                    self.dragging = true;
                    self.unit_drag = Some((n, a, b));
                    return true;
                }
                self.unit_drag = None;
                self.move_to(ch, ev.mods.shift);
                if !ev.mods.shift {
                    self.anchor = Some(ch);
                }
                self.dragging = true;
                true
            }
            MouseKind::Drag(Button::Left) if self.dragging && self.unit_drag.is_some() => {
                // (By whole words, lines or paragraphs from the first.)
                let (n, a0, b0) = self.unit_drag.unwrap();
                let ch = self.pos_to_char(ev.pos);
                let (a1, b1) = self.click_unit(ch, n);
                if a1 < a0 {
                    self.anchor = Some(b0);
                    self.cursor = a1;
                } else {
                    self.anchor = Some(a0);
                    self.cursor = b1.max(b0);
                }
                true
            }
            MouseKind::Drag(Button::Left) if self.dragging => {
                let ch = self.pos_to_char(ev.pos);
                self.cursor = ch;
                true
            }
            MouseKind::Up(Button::Left) if self.dragging => {
                self.dragging = false;
                true
            }
            // (Shift+wheel scrolls sideways, as in VS Code.)
            MouseKind::ScrollUp | MouseKind::ScrollDown if self.area.contains(ev.pos) && ev.mods.shift => {
                self.hscroll(if ev.kind == MouseKind::ScrollUp { -6 } else { 6 });
                true
            }
            MouseKind::ScrollLeft | MouseKind::ScrollRight if self.area.contains(ev.pos) => {
                self.hscroll(if ev.kind == MouseKind::ScrollLeft { -3 } else { 3 });
                true
            }
            // (Fingers on a trackpad: a line a step, following them.)
            MouseKind::ScrollUp | MouseKind::ScrollDown if self.area.contains(ev.pos) && self.touch_held => {
                let n = if ev.kind == MouseKind::ScrollUp { -scroll_speed() } else { scroll_speed() };
                self.scroll_y = self.step_visible(self.scroll_y, n);
                self.stop_glide();
                let now = std::time::Instant::now();
                self.touch_moves.push_back((now, n));
                while self.touch_moves.len() > 32 {
                    self.touch_moves.pop_front();
                }
                true
            }
            MouseKind::ScrollUp if self.area.contains(ev.pos) => {
                self.scroll_y = self.step_visible(self.scroll_y, -3 * scroll_speed());
                self.wheel_turned(-1.0);
                true
            }
            MouseKind::ScrollDown if self.area.contains(ev.pos) => {
                self.scroll_y = self.step_visible(self.scroll_y, 3 * scroll_speed());
                self.wheel_turned(1.0);
                true
            }
            _ => false,
        }
    }

    /// The top line that shows the last line at the bottom (wrapped rows
    /// and folds counted).
    pub fn last_top(&self, h: usize) -> usize {
        let wrap_w = self.wrap_width();
        let mut rows = 0;
        let mut l = self.doc.len_lines();
        while l > 0 {
            let prev = l - 1;
            if !self.hidden(prev) {
                let r = if wrap_w > 0 { self.wrap_rows(prev, wrap_w).len() } else { 1 };
                if rows + r > h {
                    break;
                }
                rows += r;
            }
            l = prev;
        }
        // (Not a line inside a fold: the top steps back to its fold's head,
        // which would push the end out of view.)
        while l + 1 < self.doc.len_lines() && self.hidden(l) {
            l += 1;
        }
        l
    }

    /// A wheel turn: turns in quick succession build momentum - more the
    /// longer the text - that glides on once the wheel stops.
    fn wheel_turned(&mut self, dir: f64) {
        let now = std::time::Instant::now();
        let quick = self.wheel_at.is_some_and(|t| now.duration_since(t) < std::time::Duration::from_millis(180)) && self.momentum * dir >= 0.0;
        self.wheel_at = Some(now);
        if !quick {
            self.wheel_turns = 1;
            self.momentum = 0.0;
            return;
        }
        self.wheel_turns += 1;
        let lines = self.doc.len_lines() as f64;
        // (Each quick turn adds speed: a little in a short file, a lot in
        // a long one; at most the whole text in a couple of seconds.)
        let per_turn = 6.0 + lines / 60.0;
        let cap = (lines / 2.0).max(40.0);
        self.momentum = (self.momentum.abs() * 1.25 + per_turn).min(cap) * dir;
        self.glide_at = None;
    }

    /// Fingers down on the trackpad: any glide stops, the scroll is theirs.
    pub fn touch_down(&mut self) {
        self.touch_held = true;
        self.touch_moves.clear();
        self.stop_glide();
    }

    /// Fingers lifted: the glide starts at the speed they were moving (the
    /// last tenth of a second's), more in a longer text.
    pub fn touch_up(&mut self, now: std::time::Instant) {
        self.touch_held = false;
        let recent: Vec<(std::time::Instant, isize)> = self.touch_moves.drain(..).filter(|(t, _)| now.saturating_duration_since(*t) < std::time::Duration::from_millis(120)).collect();
        let lines: isize = recent.iter().map(|(_, n)| n).sum();
        let (Some(first), Some(last)) = (recent.first(), recent.last()) else { return };
        let span = last.0.saturating_duration_since(first.0).as_secs_f64().max(0.03);
        if lines.unsigned_abs() < 2 {
            return;
        }
        let speed = lines as f64 / span;
        let len = self.doc.len_lines() as f64;
        let boost = 1.0 + len / 4000.0;
        let cap = (len / 2.0).max(40.0);
        self.momentum = (speed * boost).clamp(-cap, cap);
        self.wheel_at = None;
        self.glide_at = Some(now);
    }

    /// The wheel's glide: moved on as time passes. True while it glides
    /// (draw again soon).
    pub fn glide(&mut self, now: std::time::Instant) -> bool {
        if self.momentum == 0.0 || self.touch_held {
            return false;
        }
        // (Not while the wheel's still turning: it moves the text itself.)
        if self.wheel_at.is_some_and(|t| now.duration_since(t) < std::time::Duration::from_millis(60)) {
            return true;
        }
        let last = self.glide_at.unwrap_or_else(|| self.wheel_at.unwrap_or(now) + std::time::Duration::from_millis(60));
        let dt = now.saturating_duration_since(last).as_secs_f64().min(0.1);
        self.glide_at = Some(now);
        self.glide_carry += self.momentum * dt;
        let whole = self.glide_carry.trunc();
        if whole != 0.0 {
            let before = self.scroll_y;
            self.scroll_y = self.step_visible(self.scroll_y, whole as isize);
            self.glide_carry -= whole;
            // (At the top or the end: it stops there.)
            if self.scroll_y == before {
                self.stop_glide();
                return false;
            }
        }
        // (Friction: it slows, about a quarter of its speed gone each tenth of a second.)
        self.momentum *= (-dt / 0.3).exp();
        if self.momentum.abs() < 3.0 {
            self.stop_glide();
            return false;
        }
        true
    }

    /// A key or click: the glide stops.
    pub fn stop_glide(&mut self) {
        self.momentum = 0.0;
        self.glide_carry = 0.0;
        self.glide_at = None;
    }

    /// Gliding now.
    pub fn gliding(&self) -> bool {
        self.momentum != 0.0
    }

    /// The minimap's place (for clicks routed here).
    pub fn minimap_rect(&self) -> Option<Rect> {
        self.minimap_rect
    }

    /// Where the text was drawn last (scroll bars and clicks use it).
    pub fn area(&self) -> Rect {
        self.area
    }

    /// The file's widest line (tabs as four), for the sideways bar: the
    /// whole file's, so scrolling up and down doesn't change the thumb.
    /// (Measured once per change of the text.)
    pub fn longest_in_view(&self) -> usize {
        if let Some((v, n)) = self.longest.get() {
            if v == self.doc.version {
                return n;
            }
        }
        let n = (0..self.doc.len_lines()).map(|l| turbine_text::unicode::str_width(&self.doc.line(l).replace('\t', "    "))).max().unwrap_or(0);
        self.longest.set(Some((self.doc.version, n)));
        n
    }

    /// The text's width in columns (without the line numbers).
    pub fn text_width(&self) -> usize {
        (self.area.w - self.gutter_width()).max(1) as usize
    }

    /// Whether the sideways bar shows over the last row (lines wider than
    /// the window, or scrolled sideways; no wrapping).
    pub fn hbar_inside_shown(&self) -> bool {
        self.wrap_width() == 0 && (self.longest_in_view() > self.text_width() || self.scroll_x > 0)
    }

    pub fn gutter_width(&self) -> i32 {
        // (The breakpoints' dot column and git change-mark column are always
        // reserved so opening a file or loading git diff never shifts text.)
        if self.line_numbers { 2 + self.doc.len_lines().to_string().len().max(3) as i32 + 1 } else { 0 }
    }

    /// Scroll sideways by some columns, no further than the longest line
    /// in view (not at all when lines wrap).
    pub fn hscroll(&mut self, by: isize) {
        if self.wrap_width() > 0 {
            return;
        }
        let w = (self.area.w - self.gutter_width()).max(1) as usize;
        let lines = self.doc.len_lines();
        let longest = (self.scroll_y..(self.scroll_y + self.area.h.max(1) as usize).min(lines)).map(|l| turbine_text::unicode::str_width(&self.doc.line(l).replace('\t', "    "))).max().unwrap_or(0);
        let max = longest.saturating_sub(w / 2);
        self.scroll_x = if by > 0 { (self.scroll_x + by as usize).min(max.max(self.scroll_x)) } else { self.scroll_x.saturating_sub(by.unsigned_abs()) };
    }

    /// The view a page up or down (wrapped rows counted), the cursor left
    /// where it is: reading back through a log.
    pub fn scroll_page(&mut self, down: bool) {
        let page = (self.area.h - 1).max(1);
        let ww = self.wrap_width();
        let mut moved = 0;
        while moved < page {
            let next = self.step_visible(self.scroll_y, if down { 1 } else { -1 });
            if next == self.scroll_y {
                break;
            }
            let line = if down { self.scroll_y } else { next };
            moved += if ww > 0 { self.line_rows(line, ww) as i32 } else { 1 };
            self.scroll_y = next;
        }
        // (Not past the end: its last page shows full.)
        if down {
            let last = self.doc.len_lines().saturating_sub(1);
            while self.scroll_y > 0 && self.rows_between(self.scroll_y, last) + 1 < self.area.h {
                let prev = self.step_visible(self.scroll_y, -1);
                if prev == self.scroll_y || self.rows_between(prev, last) + 1 > self.area.h {
                    break;
                }
                self.scroll_y = prev;
            }
        }
    }

    /// The view at the document's top or end.
    pub fn scroll_to(&mut self, end: bool) {
        if end {
            self.scroll_y = self.doc.len_lines().saturating_sub(1);
            self.scroll_page(true);
            let last = self.doc.len_lines().saturating_sub(1);
            while self.scroll_y > 0 {
                let prev = self.step_visible(self.scroll_y, -1);
                if prev == self.scroll_y || self.rows_between(prev, last) + 1 > self.area.h {
                    break;
                }
                self.scroll_y = prev;
            }
        } else {
            self.scroll_y = 0;
        }
    }

    /// The document's end is in view (a log that grows follows only then).
    pub fn shows_end(&self) -> bool {
        if self.area.h <= 0 {
            return true;
        }
        // (The last line shown: one folded away counts as its fold's.)
        let mut last = self.doc.len_lines().saturating_sub(1);
        while last > 0 && self.hidden(last) {
            last -= 1;
        }
        if last < self.scroll_y {
            return false;
        }
        let row = self.screen_place(last, 0).0;
        (0..self.area.h).contains(&row)
    }

    /// Scrolled to the end: its last line at the bottom (folds kept shut).
    pub fn scroll_to_end(&mut self) {
        self.sync_folds();
        self.scroll_y = self.last_top(self.area.h.max(1) as usize);
    }

    pub fn ensure_cursor_visible(&mut self) {
        self.sync_folds();
        let (line, col) = self.cursor_line_col();
        // (A cursor put inside a fold opens it.)
        self.unfold_around(line);
        // (A sideways bar over the last row hides that row: not in view.)
        let h = (self.area.h - i32::from(self.hbar_over_last_row && self.hbar_inside_shown())).max(1);
        let w = (self.area.w - self.gutter_width()).max(1) as usize;
        let ww = self.wrap_width();
        if ww > 0 {
            // (Wrapped: the cursor's row in view; no sideways scrolling.)
            self.scroll_x = 0;
            if line < self.scroll_y {
                self.scroll_y = line;
            }
            while self.scroll_y < line && self.screen_place(line, col).0 >= h {
                let next = self.step_visible(self.scroll_y, 1);
                if next == self.scroll_y {
                    break;
                }
                self.scroll_y = next;
            }
            return;
        }
        if line < self.scroll_y {
            self.scroll_y = line;
        } else if self.rows_between(self.scroll_y, line) >= h {
            self.scroll_y = self.step_visible(line, -(h as isize - 1));
        }
        if col < self.scroll_x {
            self.scroll_x = col;
        } else if col >= self.scroll_x + w {
            self.scroll_x = col + 1 - w;
        }
    }

    /// Draw into `area` (the inside of the window frame). Scroll bars go on
    /// the frame: right edge and bottom edge, given by `vbar`/`hbar`.
    pub fn draw(&mut self, c: &mut Canvas, area: Rect, theme: &Theme, focused: bool, follow_cursor: bool) {
        let s = &theme.scheme;
        let base = if self.tip_look { s.tooltip } else if self.help_look { s.help } else { s.editor };
        // The minimap takes the right columns when the editor is wide enough.
        let full = area;
        self.minimap_rect = (self.minimap && area.w >= 50).then(|| Rect::new(area.right() - MINIMAP_W, area.y, MINIMAP_W, area.h));
        let area = if self.minimap_rect.is_some() { Rect::new(area.x, area.y, area.w - MINIMAP_W - 1, area.h) } else { area };
        self.area = area;
        let now = (self.cursor, self.doc.version);
        let moved = follow_cursor && now != self.followed;
        if follow_cursor && now != self.followed {
            self.ensure_cursor_visible();
        }
        self.followed = now;
        if let Some(mr) = self.minimap_rect {
            c.fill(Rect::new(mr.x - 1, full.y, 1, full.h), " ", base);
            self.draw_minimap(c, theme);
        }
        let gw = self.gutter_width();
        let text_x = area.x + gw;
        c.fill(area, " ", base);
        let sel = self.selection();
        let (cur_line, cur_col) = self.cursor_line_col();
        let mut c = c.sub(area);
        self.sync_folds();
        if self.hidden(self.scroll_y) {
            self.scroll_y = self.step_visible(self.scroll_y, 0);
        }
        if self.no_scroll_past_end {
            let last = self.last_top(area.h.max(1) as usize);
            // (Scrolled since it was drawn - the wheel, the bar, a page key:
            // at the end it sticks there, else it stays where it was put.)
            if self.scroll_y != self.drawn_scroll && self.drawn_scroll != usize::MAX {
                self.stick_to_end = self.scroll_y >= last;
            }
            self.scroll_y = if self.stick_to_end { last } else { self.scroll_y.min(last) };
            self.drawn_scroll = self.scroll_y;
        }
        self.place_sticky(area.h, moved);
        self.lens_rects.clear();
        let shown = self.visible_lines(self.scroll_y, area.h.max(0) as usize);
        let wrap_w = self.wrap_width();
        let mut row: i32 = 0;
        // (The pair at the cursor, marked; it's not for a help page.)
        let pair = if (self.help_look || self.tip_look) { None } else { self.bracket_pair() };
        let light_page = (base.bg.0 as u32 * 3 + base.bg.1 as u32 * 6 + base.bg.2 as u32) / 10 > 110;
        let pair_bg = if light_page { crate::theme::vga::LIGHT_GRAY } else { crate::theme::vga::DARK_GRAY };
        // (Indent guides: faint, the cursor's block's brighter.)
        let active_guide = if (self.help_look || self.tip_look) { None } else { self.active_guide() };
        let guide = Style { fg: if light_page { crate::theme::vga::LIGHT_GRAY } else { crate::theme::vga::DARK_GRAY }, ..base };
        let guide_on = Style { fg: if light_page { crate::theme::vga::DARK_GRAY } else { crate::theme::vga::LIGHT_GRAY }, ..base };
        if self.wrap && self.wrap_column > 0 && !(self.help_look || self.tip_look) {
            let gx = text_x + self.wrap_column.max(10) as i32;
            if gx < area.x + area.w {
                for y in area.y..area.y + area.h {
                    c.print(gx, y, "│", guide);
                }
            }
        }
        let mut marked_rows: Vec<i32> = Vec::new();
        for &li in shown.iter() {
            let wrows = if wrap_w > 0 { self.wrap_rows(li, wrap_w) } else { vec![(0, 0)] };
            let nrows = wrows.len();
            for sub in 0..nrows {
                if row >= area.h {
                    break;
                }
                let y = area.y + row;
                row += 1;
                if self.agent_marks.get(&li).is_some_and(|t| t.elapsed() < AGENT_MARK_FOR) {
                    marked_rows.push(y);
                }
                // (Wrapped: each row shows its own stretch of the line, its
                // later rows indented; `ox`: the column at the text's left.)
                let sx = if wrap_w > 0 { wrows[sub].0 } else { self.scroll_x };
                let ex = if wrap_w > 0 { wrows.get(sub + 1).map_or(usize::MAX, |r| r.0) } else { usize::MAX };
                let ox = sx as i32 - if wrap_w > 0 { wrows[sub].1 as i32 } else { 0 };
                if gw > 0 && sub == 0 {
                    let n = format!(" {:>w$} ", li + 1, w = (gw - 2) as usize);
                    c.print(area.x, y, &n, s.editor_gutter);
                    // A breakpoint: a red dot in the margin (a condition's
                    // orange-yellow, a logpoint's a diamond), as VS Code.
                    if self.breakpoints.contains(&li) {
                        let (dot, fg) = match self.bp_kinds.get(&li) {
                            Some(1) => ("●", crate::theme::vga::YELLOW),
                            Some(2) => ("◆", crate::theme::vga::LIGHT_RED),
                            _ => ("●", crate::theme::vga::LIGHT_RED),
                        };
                        c.print(area.x, y, dot, s.editor_gutter.fg(fg));
                    }
                    // Git's mark: a bar for added (green) or changed (cyan)
                    // lines, a red ▼ where lines were deleted.
                    let gx = area.x + 1;
                    match self.git_marks.get(li).copied().unwrap_or(0) {
                        1 => c.print(gx, y, "▌", s.editor_gutter.fg(crate::theme::vga::LIGHT_GREEN)),
                        2 => c.print(gx, y, "▌", s.editor_gutter.fg(crate::theme::vga::LIGHT_CYAN)),
                        3 => c.print(gx, y, "▼", s.editor_gutter.fg(crate::theme::vga::LIGHT_RED)),
                        _ => gx,
                    };
                    if let Some(sev) = self.diagnostics.iter().filter(|d| d.line == li).map(|d| d.severity).min() {
                        let color = if sev == 1 { s.diag_error } else if sev == 2 { s.diag_warning } else { s.editor_gutter.fg };
                        c.print(area.x + gw - 1, y, "■", s.editor_gutter.fg(color));
                    } else if self.folds.contains_key(&li) {
                        c.print(area.x + gw - 1, y, "▸", s.editor_gutter);
                    } else if self.foldable(li).is_some() {
                        c.print(area.x + gw - 1, y, "▾", s.editor_gutter);
                    }
                }
                let text = self.doc.line(li);
                let line_start = self.doc.rope.line_to_char(li);
                let (placed, total) = self.layout_line(li, &text);
                let line_brackets = if (self.help_look || self.tip_look) || self.line_bg.get(li).is_some_and(|b| *b != 0) { Vec::new() } else { self.line_brackets(li, &text) };
                // The execution line's bar (breakpoints are dots in the margin).
                let bar = if self.exec_line == Some(li) {
                    Some(s.exec_bar)
                } else {
                    match self.line_bg.get(li) {
                        Some(1) => Some(s.diff_add),
                        Some(2) => Some(s.diff_del),
                        Some(3) => Some(s.diff_hunk),
                        // (A chat's own words: a bubble apart from the answers.)
                        Some(4) => Some(chat_bubble(s)),
                        // (5: dim text, no bar: the model's thinking.)
                        _ => None,
                    }
                };
                let diff_line = bar.is_some() && self.exec_line != Some(li);
                if let Some(b) = bar {
                    c.fill(Rect::new(text_x, y, area.w - gw, 1), " ", b);
                }
                let mut tc = c.sub(Rect::new(text_x, y, area.w - gw, 1));
                for p in &placed {
                    if wrap_w > 0 && (p.col < sx || p.col >= ex) {
                        continue;
                    }
                    // (Hidden markup: not drawn.)
                    if p.width == 0 && self.concealed(li, p.offset) {
                        continue;
                    }
                    let x = text_x + p.col as i32 - ox;
                    if x + p.width as i32 <= text_x || x >= area.right() {
                        continue;
                    }
                    let ch = line_start + p.char_off;
                    let selected = sel.is_some_and(|(a, b)| ch >= a && ch < b)
                        || self.block.iter().any(|&(a, b)| ch >= a && ch < b)
                        || (!self.cursors.is_empty() && self.in_extra_selection(ch));
                    // (Find's matches: the current one, then the others.)
                    let found = if self.found.is_empty() {
                        None
                    } else {
                        let k = self.found.partition_point(|&(_, e)| e <= ch);
                        self.found.get(k).filter(|&&(a, _)| a <= ch).map(|_| self.found_current == Some(k))
                    };
                    // (Selected text: its own colours inverted, below.)
                    let st = if let Some(cur) = found.filter(|_| !selected) {
                        if cur { s.find_current } else { s.find_match }
                    } else if self.line_bg.get(li) == Some(&5) {
                        Style { fg: s.editor_ghost.fg, ..s.editor }
                    } else if let Some(b) = bar.filter(|_| !diff_line) {
                        b
                    } else if diff_line && self.words.get(li).is_some_and(|w| w.iter().any(|(a, b)| (*a as usize) <= p.offset && p.offset < *b as usize)) {
                        // (A diff's changed words stand out.)
                        if self.line_bg.get(li) == Some(&2) { s.diff_del_word } else { s.diff_add_word }
                    } else {
                        // (The language server's meaning first, then tree-sitter's.)
                        let find = |spans: Option<&Vec<(u32, u32, u8)>>| {
                            spans.and_then(|spans| spans.iter().rev().find(|(a, b, _)| (*a as usize) <= p.offset && p.offset < *b as usize)).map(|&(_, _, k)| k as usize)
                        };
                        let semantic = if self.semantic_version == self.doc.version { find(self.semantic.get(li)) } else { None };
                        let kind = semantic.or_else(|| find(self.highlights.get(li)));
                        match kind {
                            Some(k) if self.help_look && matches!(crate::theme::SYNTAX_KINDS.get(k).copied(), Some("keyword" | "type" | "function" | "label" | "punctuation" | "comment" | "attribute" | "constant" | "string" | "escape")) => {
                                match crate::theme::SYNTAX_KINDS[k] {
                                    "keyword" | "type" | "constant" => s.help_heading,
                                    "function" => s.help_link,
                                    "label" => s.help_mark,
                                    "string" => s.help_code,
                                    "escape" => s.help_key,
                                    "attribute" => Style { attrs: crate::theme::Attrs { bold: true, ..s.help.attrs }, ..s.help_heading },
                                    _ => s.help,
                                }
                            }
                            // (A tooltip's page: a heading bright and bold, keys as caps.)
                            Some(k) if self.tip_look && matches!(crate::theme::SYNTAX_KINDS.get(k).copied(), Some("keyword" | "type")) && self.highlights.get(li).is_some_and(|sp| sp.iter().any(|x| x.0 == 0 && x.1 as usize >= text.len())) => {
                                Style { fg: crate::theme::vga::WHITE, attrs: crate::theme::Attrs { bold: true, ..base.attrs }, ..base }
                            }
                            Some(k) if self.tip_look && crate::theme::SYNTAX_KINDS.get(k).copied() == Some("escape") => Style::new(crate::theme::vga::BLACK, crate::theme::vga::LIGHT_GRAY),
                            Some(k) => {
                                let mut st = base;
                                if let Some(Some(c)) = s.syntax.get(k) {
                                    // (On a light page, light colours darkened to read.)
                                    st.fg = crate::list::readable(*c, st.bg);
                                }
                                if k == 0 && s.bold_keywords {
                                    st.attrs.bold = true;
                                }
                                if crate::theme::SYNTAX_KINDS.get(k).copied() == Some("url") {
                                    st.attrs.underline = true;
                                }
                                st
                            }
                            None => base,
                        }
                    };
                    // (A diff's line: its colour behind the syntax colours.)
                    let st = match bar {
                        Some(b) if diff_line && !selected && found.is_none() && st.bg == base.bg => Style { bg: b.bg, fg: if st.fg == base.fg { b.fg } else { st.fg }, ..st },
                        _ => st,
                    };
                    // (Brackets by depth; the cursor's pair marked.)
                    let st = match line_brackets.iter().find(|(b, _)| *b == p.offset) {
                        Some((_, col)) if !selected && found.is_none() && bar.is_none() => {
                            Style { fg: crate::list::readable(col.unwrap_or(crate::theme::vga::LIGHT_RED), st.bg), ..st }
                        }
                        _ => st,
                    };
                    let st = if !selected && pair.is_some_and(|(a, b)| ch == a || ch == b) {
                        Style { bg: pair_bg, attrs: crate::theme::Attrs { bold: true, ..st.attrs }, ..st }
                    } else {
                        st
                    };
                    let st = match self.diagnostics.iter().filter(|d| d.line == li).find(|d| {
                        p.offset >= d.start && (p.offset < d.end || (d.end <= d.start && p.offset == d.start))
                    }) {
                        Some(d) if !selected => {
                            let mut st = st;
                            st.attrs.underline = true;
                            match d.severity {
                                1 => st.fg = s.diag_error,
                                2 => st.fg = s.diag_warning,
                                _ => {}
                            }
                            st
                        }
                        _ => st,
                    };
                    // Selected: the colours swapped, each character's own.
                    let st = if selected { Style { fg: st.bg, bg: st.fg, ..st } } else { st };
                    let g = &text[p.offset..p.offset + p.len];
                    // (Whitespace shown: faint marks in the text's own background.)
                    let ws = Style { fg: s.editor_ghost.fg, ..st };
                    if g == "\t" {
                        tc.fill(Rect::new(x, y, p.width as i32, 1), " ", st);
                        if self.show_whitespace {
                            tc.print(x, y, "→", ws);
                        }
                    } else if g == " " && self.show_whitespace && !selected {
                        tc.print(x, y, "·", ws);
                    } else {
                        tc.print(x, y, g, st);
                    }
                }
                // Inlay hints (types, parameter names) in their places, dimmed.
                for (b, t) in self.line_inlays(li) {
                    let x = text_x + self.col_of(li, *b) as i32 - ox;
                    tc.print(x, y, t, s.editor_ghost);
                }
                // A folded line ends in ⋯ (what's hidden).
                if self.folds.contains_key(&li) {
                    let x = text_x + total as i32 - ox;
                    tc.print(x + 1, y, "⋯", s.editor_ghost);
                }
                // Its code lenses after its text, dimmed: each a link.
                let mut lens_w = 0;
                if sub + 1 == nrows && !(self.help_look || self.tip_look) {
                    if let Some(titles) = self.lenses.get(&li).filter(|t| !t.is_empty()) {
                        let mut x = text_x + total as i32 - ox + 3;
                        let start = x;
                        for (k, t) in titles.iter().enumerate() {
                            if k > 0 {
                                tc.print(x, y, " | ", s.editor_ghost);
                                x += 3;
                            }
                            let w = turbine_text::unicode::str_width(t) as i32;
                            tc.print(x, y, t, s.editor_ghost);
                            self.lens_rects.push((Rect::new(x, y, w, 1), li, k));
                            x += w;
                        }
                        lens_w = x - start + 3;
                    }
                }
                // The cursor line's blame, after its text in grey.
                if sub + 1 == nrows {
                    if let Some((bl, text)) = &self.blame {
                        if *bl == li && !text.is_empty() && focused {
                            let x = text_x + total as i32 - ox + 4 + lens_w;
                            tc.print(x, y, text, s.editor_ghost);
                        }
                    }
                }
                // Indent guides in the leading whitespace (a row's first only).
                if sub == 0 && !(self.help_look || self.tip_look) && self.line_bg.get(li).is_none_or(|b| *b == 0) {
                    for gc in self.guide_cols(li) {
                        if gc < sx || (wrap_w > 0 && gc >= wrap_w) {
                            continue;
                        }
                        let p = placed.iter().find(|p| p.col == gc);
                        let ch = p.map(|p| line_start + p.char_off);
                        if ch.is_some_and(|ch| sel.is_some_and(|(a, b)| ch >= a && ch < b)) {
                            continue;
                        }
                        let on = active_guide.is_some_and(|(c, a, b)| c == gc && li >= a && li <= b);
                        tc.print(text_x + gc as i32 - ox, y, "│", if on { guide_on } else { guide });
                    }
                }
                // A wrapped row's end: ↩ in the column kept for it.
                if wrap_w > 0 && sub + 1 < nrows {
                    tc.print(text_x + wrap_w as i32, y, "↩", s.editor_ghost);
                }
                // The line's end, when whitespace shows (↵; ←↵ for CR LF files).
                if self.show_whitespace && sub + 1 == nrows && li + 1 < self.doc.len_lines() {
                    let x = text_x + total as i32 - ox;
                    let mark = if self.doc.line_ending == turbine_text::encoding::LineEnding::CrLf { "←↵" } else { "↵" };
                    tc.print(x, y, mark, s.editor_ghost);
                }
                // Selected newline shows as one highlighted cell.
                let eol = line_start + text.chars().count();
                if sel.is_some_and(|(a, b)| eol >= a && eol < b) {
                    let x = text_x + total as i32 - ox;
                    tc.print(x, y, " ", Style { fg: base.bg, bg: base.fg, ..base });
                }
                if li == cur_line {
                    if let Some(g) = &self.ghost {
                        let first = g.lines().next().unwrap_or("");
                        let x = text_x + cur_col as i32 - ox;
                        tc.print(x, y, first, s.editor_ghost);
                    }
                }
            }
        }
        self.draw_sticky(&mut c, area, theme);
        // The other cursors: a cell each, reversed.
        for &(cur, _) in &self.cursors {
            let (l, b) = self.doc.char_to_line_byte(cur.min(self.doc.rope.len_chars()));
            if self.hidden(l) || l < self.scroll_y {
                continue;
            }
            let (row, cx) = self.screen_place(l, self.col_of(l, b));
            if row >= area.h || row < self.sticky.len() as i32 {
                continue;
            }
            let x = text_x + cx as i32;
            if x >= text_x && x < area.right() {
                let st = Style { fg: base.bg, bg: base.fg, ..base };
                let t = self.doc.line(l);
                let g = t[b.min(t.len())..].chars().next().filter(|c| *c != '\n').map(|c| c.to_string()).unwrap_or_else(|| " ".into());
                c.print(x, area.y + row, &g, st);
            }
        }
        // (The AI's lines: a bar in its colour at the left edge.)
        if let Some(st) = self.agent_cursor.or(if marked_rows.is_empty() { None } else { Some(theme.scheme.agent_pointer) }) {
            for y in &marked_rows {
                c.print(area.x, *y, "▌", Style { fg: st.bg, bg: base.bg, ..base });
            }
        }
        // (The AI's cursor, where it types, the keys being the person's.)
        if let (false, Some(st)) = (focused, self.agent_cursor) {
            let (crow, cx) = self.screen_place(cur_line, cur_col);
            let x = text_x + cx as i32;
            if !self.hidden(cur_line) && crow >= self.sticky.len() as i32 && crow < area.h && x >= text_x && x < area.right() {
                let at = self.cursor.min(self.doc.rope.len_chars());
                let g = (at < self.doc.rope.len_chars()).then(|| self.doc.rope.char(at)).filter(|c| *c != '\n').map(|c| c.to_string()).unwrap_or_else(|| " ".into());
                c.print(x, area.y + crow, &g, st);
            }
        }
        if focused {
            let (crow, cx) = self.screen_place(cur_line, cur_col);
            let x = text_x + cx as i32;
            // (Under a stuck line: not shown.)
            let y = area.y + if self.hidden(cur_line) || crow < self.sticky.len() as i32 { -1 } else { crow };
            let other = if self.insert_shape == CursorShape::Block { CursorShape::Underline } else { CursorShape::Block };
            let shape = self.cursor_shape.unwrap_or(if self.overwrite { other } else { self.insert_shape });
            c.set_cursor(Point::new(x, y), shape);
        }
    }

    /// The sideways bar over the text's last row (when the window's bottom
    /// edge is shared, as with the panel under it): only while lines are
    /// wider than the window or it's scrolled sideways.
    pub fn draw_hscroll_inside(&self, c: &mut Canvas, frame: Rect, theme: &Theme) {
        if self.wrap_width() > 0 {
            return;
        }
        let w = (self.area.w - self.gutter_width()).max(1) as usize;
        let longest = self.longest_in_view();
        if longest <= w && self.scroll_x == 0 {
            return;
        }
        // (Across the whole window, the minimap's columns too.)
        let x = self.area.x + self.gutter_width();
        let end = frame.right() - 1 - i32::from(self.vbar_inside);
        crate::frame::with_bar_view(frame, || draw_hscroll(c, x, self.area.bottom() - 1, end - x, self.scroll_x, w, longest.max(self.scroll_x + w), theme.scheme.scrollbar, theme.style.scroll));
    }

    pub fn draw_scrollbars(&self, c: &mut Canvas, frame: Rect, theme: &Theme) {
        crate::frame::with_bar_view(frame, || self.draw_scrollbars_in(c, frame, theme));
    }

    fn draw_scrollbars_in(&self, c: &mut Canvas, frame: Rect, theme: &Theme) {
        let ch = theme.style.scroll;
        // (Thumbs as long as the share in view, where the view is.)
        let rows = self.area.h.max(1) as usize;
        let vx = if self.vbar_inside { frame.right() - 2 } else { frame.right() - 1 };
        let corner = self.hbar_over_last_row && self.hbar_inside_shown();
        let vh = frame.h - 2 - i32::from(corner);
        if corner {
            c.print(vx, frame.bottom() - 2, " ", theme.scheme.editor);
        }
        // (No scrolling past the end: the bar's bottom is the last line at
        // the bottom of the view.)
        let total = if self.no_scroll_past_end { self.last_top(rows) + rows } else { self.doc.len_lines().max(self.scroll_y + rows) };
        draw_vscroll(c, vx, frame.y + 1, vh, self.scroll_y.min(total.saturating_sub(rows)), rows, total, theme.scheme.scrollbar, ch);
        let w = (self.area.w - self.gutter_width()).max(1) as usize;
        let longest = self.longest_in_view().max(self.scroll_x + w);
        // (Borland's windows show line:column in the bottom edge's first
        // cells: the bar starts after them.)
        let skip = if theme.style.window_numbers && frame.w > 20 { 13 } else { 2 };
        draw_hscroll(c, frame.x + skip, frame.bottom() - 1, frame.w - skip - 2, self.scroll_x, w, longest, theme.scheme.scrollbar, ch);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn clicks_select_word_line_paragraph() {
        use super::*;
        let mut ed = EditorView::new(Document::from_str("one two.three\nnext line\n\nsecond para\n"));
        let sel = |ed: &EditorView| ed.selected_text().unwrap_or_default();
        assert_eq!(ed.click_unit(5, 2), (4, 7));
        ed.anchor = Some(4);
        ed.cursor = 7;
        assert_eq!(sel(&ed), "two");
        let (a, b) = ed.click_unit(5, 3);
        assert_eq!(ed.doc.rope.slice(a..b).to_string(), "one two.three\n");
        let (a, b) = ed.click_unit(5, 4);
        assert_eq!(ed.doc.rope.slice(a..b).to_string(), "one two.three\nnext line\n");
    }

    #[test]
    fn inlay_hints_make_room_and_the_cursor_stays_true() {
        let mut ed = EditorView::new(Document::from_str("let x = 1;"));
        ed.inlays.insert(0, vec![(5, ": i32".into())]);
        ed.inlays_version = ed.doc.version;
        // "let x: i32 = 1;": '=' at byte 6 moves right by the hint's width.
        let (placed, _) = ed.layout_line(0, "let x = 1;");
        assert_eq!(placed.iter().find(|p| p.offset == 6).unwrap().col, 6 + 5);
        // The cursor at the hint's place sits before it; after it, past it.
        assert_eq!(ed.col_of(0, 5), 5);
        assert_eq!(ed.col_of(0, 6), 11);
        assert_eq!(ed.byte_at_col(0, 11), 6);
        // A change: the hint's stale, and goes.
        ed.doc.insert(0, "x", 0);
        assert_eq!(ed.col_of(0, 6), 6);
    }

    use super::*;
    use crate::event::Mods;

    fn key(ed: &mut EditorView, k: Key, m: Mods) {
        let mut clip = String::new();
        ed.handle_key(&KeyEvent::new(k, m), &mut clip);
    }

    #[test]
    fn typing_moving_and_graphemes() {
        let mut ed = EditorView::new(Document::new());
        for c in "ae\u{301}x".chars() {
            ed.insert_text(&c.to_string());
        }
        key(&mut ed, Key::Left, Mods::NONE);
        key(&mut ed, Key::Left, Mods::NONE);
        assert_eq!(ed.cursor, 1, "left skips the whole é");
        key(&mut ed, Key::Delete, Mods::NONE);
        assert_eq!(ed.doc.rope.to_string(), "ax");
        key(&mut ed, Key::Enter, Mods::NONE);
        assert_eq!(ed.doc.rope.to_string(), "a\nx");
        key(&mut ed, Key::Up, Mods::NONE);
        key(&mut ed, Key::End, Mods::NONE);
        assert_eq!(ed.cursor_line_col(), (0, 1));
    }

    #[test]
    fn select_cut_paste() {
        let mut ed = EditorView::new(Document::from_str("hello world"));
        let mut clip = String::new();
        ed.handle_key(&KeyEvent::new(Key::Right, Mods::CTRL.with_shift()), &mut clip);
        ed.handle_key(&KeyEvent::new(Key::Char('x'), Mods::CTRL), &mut clip);
        assert_eq!(clip, "hello ");
        assert_eq!(ed.doc.rope.to_string(), "world");
        ed.handle_key(&KeyEvent::new(Key::End, Mods::NONE), &mut clip);
        ed.handle_key(&KeyEvent::new(Key::Char('v'), Mods::CTRL), &mut clip);
        assert_eq!(ed.doc.rope.to_string(), "worldhello ");
    }
}

/// The colours of the user's lines in a chat: darker than a dark page,
/// greyer than a light one.
fn chat_bubble(s: &crate::theme::Scheme) -> Style {
    use crate::theme::vga;
    let bg = s.editor.bg;
    let light = (bg.0 as u32 * 3 + bg.1 as u32 * 6 + bg.2 as u32) / 10 > 110;
    if light { Style::new(vga::BLACK, vga::LIGHT_GRAY) } else { Style::new(vga::WHITE, vga::BLACK) }
}
