//! Colour schemes and control styles.
//!
//! A colour scheme says which colours each role gets; a control style says
//! how controls are drawn (frame characters, shadows, button brackets).
//! They are independent, so any scheme works with any style.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Color(pub u8, pub u8, pub u8);

/// The 16 VGA text-mode colours, in attribute order.
pub mod vga {
    use super::Color;
    pub const BLACK: Color = Color(0x00, 0x00, 0x00);
    pub const BLUE: Color = Color(0x00, 0x00, 0xAA);
    pub const GREEN: Color = Color(0x00, 0xAA, 0x00);
    pub const CYAN: Color = Color(0x00, 0xAA, 0xAA);
    pub const RED: Color = Color(0xAA, 0x00, 0x00);
    pub const MAGENTA: Color = Color(0xAA, 0x00, 0xAA);
    pub const BROWN: Color = Color(0xAA, 0x55, 0x00);
    pub const LIGHT_GRAY: Color = Color(0xAA, 0xAA, 0xAA);
    pub const DARK_GRAY: Color = Color(0x55, 0x55, 0x55);
    pub const LIGHT_BLUE: Color = Color(0x55, 0x55, 0xFF);
    pub const LIGHT_GREEN: Color = Color(0x55, 0xFF, 0x55);
    pub const LIGHT_CYAN: Color = Color(0x55, 0xFF, 0xFF);
    pub const LIGHT_RED: Color = Color(0xFF, 0x55, 0x55);
    pub const LIGHT_MAGENTA: Color = Color(0xFF, 0x55, 0xFF);
    pub const YELLOW: Color = Color(0xFF, 0xFF, 0x55);
    pub const WHITE: Color = Color(0xFF, 0xFF, 0xFF);
    pub const ALL: [Color; 16] = [
        BLACK, BLUE, GREEN, CYAN, RED, MAGENTA, BROWN, LIGHT_GRAY, DARK_GRAY, LIGHT_BLUE, LIGHT_GREEN,
        LIGHT_CYAN, LIGHT_RED, LIGHT_MAGENTA, YELLOW, WHITE,
    ];

    /// A colour as QBasic's mouse cursor shows it: its palette number
    /// XOR 7 (blue → brown, white → dark gray), so on QBasic's blue the
    /// cursor is an orange block; a colour not in the palette, its opposite.
    pub fn invert(c: Color) -> Color {
        match ALL.iter().position(|x| *x == c) {
            Some(i) => ALL[i ^ 7],
            None => Color(255 - c.0, 255 - c.1, 255 - c.2),
        }
    }

    #[cfg(test)]
    #[test]
    fn inverts_as_qbasic() {
        assert_eq!(invert(BLUE), BROWN, "QBasic's blue: an orange block");
        assert_eq!(invert(WHITE), DARK_GRAY);
        assert_eq!(invert(YELLOW), LIGHT_BLUE);
        assert_eq!(invert(Color(0x1E, 0x1E, 0x1E)), Color(0xE1, 0xE1, 0xE1));
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Attrs {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub reverse: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Style {
    pub fg: Color,
    pub bg: Color,
    pub attrs: Attrs,
}

impl Style {
    pub const fn new(fg: Color, bg: Color) -> Self {
        Style { fg, bg, attrs: Attrs { bold: false, italic: false, underline: false, reverse: false } }
    }
    pub fn fg(mut self, c: Color) -> Self {
        self.fg = c;
        self
    }
    pub fn bg(mut self, c: Color) -> Self {
        self.bg = c;
        self
    }
}

/// Every colour role the UI uses.
#[derive(Clone, Debug)]
pub struct Scheme {
    pub name: &'static str,
    pub desktop: Style,
    pub desktop_char: &'static str,
    pub menu: Style,
    pub menu_hotkey: Style,
    pub menu_selected: Style,
    pub menu_selected_hotkey: Style,
    pub menu_disabled: Style,
    pub frame: Style,
    pub frame_active: Style,
    pub frame_icons: Style,
    pub editor: Style,
    pub editor_selection: Style,
    pub editor_gutter: Style,
    pub editor_ghost: Style,
    pub scrollbar: Style,
    pub dialog: Style,
    pub dialog_frame: Style,
    pub button: Style,
    pub button_focused: Style,
    pub button_hotkey: Style,
    pub input: Style,
    pub status: Style,
    pub status_key: Style,
    pub shadow: Style,
    pub agent_pointer: Style,
    /// The built-in terminal's default colours.
    pub terminal: Style,
    /// Text colour per highlight kind, indexed like `SYNTAX_KINDS`
    /// (None: the editor's own colour).
    pub syntax: [Option<Color>; SYNTAX_KINDS.len()],
    /// Draw keywords bold (for monochrome schemes).
    pub bold_keywords: bool,
    /// Text colour of errors and warnings (also underlined).
    pub diag_error: Color,
    pub diag_warning: Color,
    /// A line with a breakpoint, and the line the debugger stopped at.
    pub breakpoint: Style,
    pub exec_bar: Style,
    /// A diff's lines: added, removed, the words changed in them, and a
    /// hunk's header.
    pub diff_add: Style,
    pub diff_del: Style,
    pub diff_add_word: Style,
    pub diff_del_word: Style,
    pub diff_hunk: Style,
    /// Help pages (Borland's cyan, QBasic's black): text, headings, a
    /// link's text and its ◄ ► marks.
    pub help: Style,
    pub help_heading: Style,
    pub help_link: Style,
    pub help_mark: Style,
    /// The guide's inline code, and key combinations (drawn like key caps).
    pub help_code: Style,
    pub help_key: Style,
    /// A tooltip's box.
    pub tooltip: Style,
    /// The editor tabs' row, the front tab and the others; the
    /// breadcrumbs' row, its separators and its last (current) item.
    pub tab_bar: Style,
    pub tab_active: Style,
    pub tab_inactive: Style,
    pub crumbs: Style,
    pub crumbs_sep: Style,
    pub crumbs_last: Style,
    /// Filled title bars (VB-DOS): the active window's, others', dialogs'.
    pub title_active: Style,
    pub title_inactive: Style,
    pub dialog_title: Style,
    /// Dialog lists, and their selected item with and without focus.
    pub list: Style,
    pub list_selected: Style,
    pub list_selected_unfocused: Style,
    /// A label's hotkey letter, and a label whose control has focus.
    pub label_hotkey: Style,
    pub label_focused: Style,
    /// The default button's text (Turbo Vision: light cyan).
    pub button_default: Style,
    /// Find's matches in the editor, and the current one.
    pub find_match: Style,
    pub find_current: Style,
    /// Side bars and the panel: like the style's own tool windows (QBasic's
    /// Immediate window, VB-DOS's grey Project window). Their body, frame,
    /// and a selected row without focus.
    pub panel: Style,
    pub panel_frame: Style,
    pub panel_selected: Style,
}

/// Highlight kinds, in index order (the same list as turbine-syntax's).
pub const SYNTAX_KINDS: [&str; 20] = [
    "keyword", "string", "comment", "number", "constant", "function", "operator", "property", "variable", "embedded",
    "type", "constructor", "punctuation", "escape", "attribute", "tag", "label", "namespace", "special", "url",
];

/// Build a syntax colour table from (kind, colour) pairs.
pub fn syntax_table(pairs: &[(&str, Color)]) -> [Option<Color>; 20] {
    let mut t = [None; 20];
    for (k, c) in pairs {
        if let Some(i) = SYNTAX_KINDS.iter().position(|x| x == k) {
            t[i] = Some(*c);
        }
    }
    t
}

/// Borland C++'s editor colours on blue.
fn borland_blue_syntax() -> [Option<Color>; 20] {
    use vga::*;
    syntax_table(&[
        ("keyword", WHITE),
        ("comment", LIGHT_GRAY),
        ("string", LIGHT_CYAN),
        ("number", LIGHT_GREEN),
        ("constant", LIGHT_GREEN),
        ("attribute", LIGHT_GREEN),
        ("label", LIGHT_GREEN),
        ("type", LIGHT_MAGENTA),
        ("constructor", LIGHT_MAGENTA),
        ("namespace", LIGHT_MAGENTA),
        ("escape", LIGHT_RED),
        ("special", LIGHT_RED),
        ("tag", WHITE),
        ("url", LIGHT_BLUE),
    ])
}

/// Code on QBasic's blue, its text light grey: comments cyan (not the
/// text's grey), keywords white, functions yellow (Turbo Pascal's
/// identifiers), strings light cyan, numbers light green, types magenta.
fn qbasic_syntax() -> [Option<Color>; 20] {
    use vga::*;
    // (No light grey: the controls and frames are light grey already. Few
    // yellows: keywords only.)
    syntax_table(&[
        ("keyword", YELLOW),
        ("variable", WHITE),
        ("property", WHITE),
        ("operator", WHITE),
        ("punctuation", WHITE),
        ("comment", CYAN),
        ("string", LIGHT_GREEN),
        ("escape", LIGHT_RED),
        ("number", LIGHT_MAGENTA),
        ("constant", LIGHT_MAGENTA),
        ("function", LIGHT_CYAN),
        ("attribute", LIGHT_GREEN),
        ("label", LIGHT_GREEN),
        ("type", LIGHT_RED),
        ("constructor", LIGHT_RED),
        ("namespace", LIGHT_CYAN),
        ("special", LIGHT_RED),
        ("embedded", LIGHT_RED),
        ("tag", YELLOW),
        ("url", LIGHT_BLUE),
    ])
}

macro_rules! s {
    ($fg:ident on $bg:ident) => {
        Style::new(vga::$fg, vga::$bg)
    };
}

impl Scheme {
    /// Turbo Vision / Borland blue.
    pub fn turbo() -> Scheme {
        Scheme {
            name: "Turbo",
            desktop: s!(BLUE on LIGHT_GRAY),
            desktop_char: "░",
            menu: s!(BLACK on LIGHT_GRAY),
            menu_hotkey: s!(RED on LIGHT_GRAY),
            menu_selected: s!(BLACK on GREEN),
            menu_selected_hotkey: s!(RED on GREEN),
            menu_disabled: s!(DARK_GRAY on LIGHT_GRAY),
            frame: s!(LIGHT_GRAY on BLUE),
            frame_active: s!(WHITE on BLUE),
            frame_icons: s!(LIGHT_GREEN on BLUE),
            editor: s!(YELLOW on BLUE),
            editor_selection: s!(BLUE on LIGHT_GRAY),
            editor_gutter: s!(LIGHT_CYAN on BLUE),
            editor_ghost: s!(LIGHT_BLUE on BLUE),
            scrollbar: s!(BLUE on CYAN),
            dialog: s!(BLACK on LIGHT_GRAY),
            dialog_frame: s!(WHITE on LIGHT_GRAY),
            button: s!(BLACK on GREEN),
            button_focused: s!(WHITE on GREEN),
            button_hotkey: s!(YELLOW on GREEN),
            input: s!(WHITE on BLUE),
            status: s!(BLACK on LIGHT_GRAY),
            status_key: s!(RED on LIGHT_GRAY),
            shadow: s!(DARK_GRAY on BLACK),
            agent_pointer: s!(BLACK on YELLOW),
            terminal: s!(LIGHT_GRAY on BLACK),
            syntax: borland_blue_syntax(),
            bold_keywords: false,
            diag_error: vga::LIGHT_RED,
            diag_warning: vga::LIGHT_MAGENTA,
            breakpoint: s!(WHITE on RED),
            exec_bar: s!(BLACK on CYAN),
            diff_add: s!(WHITE on GREEN),
            diff_del: s!(WHITE on RED),
            diff_add_word: s!(BLACK on LIGHT_GREEN),
            diff_del_word: s!(BLACK on LIGHT_RED),
            diff_hunk: s!(BLACK on CYAN),
            help: s!(BLACK on CYAN),
            help_heading: s!(WHITE on CYAN),
            help_link: s!(YELLOW on CYAN),
            help_mark: s!(YELLOW on CYAN),
            help_code: s!(BLUE on CYAN),
            help_key: s!(WHITE on BLUE),
            tooltip: s!(WHITE on BLACK),
            tab_bar: s!(LIGHT_GRAY on BLUE),
            tab_active: s!(BLACK on GREEN),
            tab_inactive: s!(LIGHT_GRAY on BLUE),
            crumbs: s!(BLACK on CYAN),
            crumbs_sep: s!(BLUE on CYAN),
            crumbs_last: s!(WHITE on CYAN),
            title_active: s!(WHITE on BLUE),
            title_inactive: s!(LIGHT_GRAY on BLUE),
            dialog_title: s!(WHITE on LIGHT_GRAY),
            list: s!(BLACK on CYAN),
            list_selected: s!(WHITE on GREEN),
            list_selected_unfocused: s!(YELLOW on CYAN),
            label_hotkey: s!(YELLOW on LIGHT_GRAY),
            label_focused: s!(WHITE on LIGHT_GRAY),
            button_default: s!(LIGHT_CYAN on GREEN),
            find_match: s!(BLACK on YELLOW),
            find_current: s!(BLACK on LIGHT_GREEN),
            // (Borland's other windows: Help, Watches, Messages are cyan.)
            panel: s!(BLACK on CYAN),
            panel_frame: s!(WHITE on CYAN),
            panel_selected: s!(YELLOW on CYAN),
        }
    }

    /// QBasic / MS-DOS Edit: grey text on blue, plain desktop.
    pub fn qbasic() -> Scheme {
        Scheme {
            name: "QBasic",
            desktop: s!(LIGHT_GRAY on BLUE),
            desktop_char: " ",
            menu: s!(BLACK on LIGHT_GRAY),
            menu_hotkey: s!(WHITE on LIGHT_GRAY),
            menu_selected: s!(LIGHT_GRAY on BLACK),
            menu_selected_hotkey: s!(WHITE on BLACK),
            menu_disabled: s!(DARK_GRAY on LIGHT_GRAY),
            frame: s!(LIGHT_GRAY on BLUE),
            frame_active: s!(LIGHT_GRAY on BLUE),
            // The title and the ↑ box: reverse video.
            frame_icons: s!(BLUE on LIGHT_GRAY),
            editor: s!(LIGHT_GRAY on BLUE),
            editor_selection: s!(BLUE on LIGHT_GRAY),
            editor_gutter: s!(DARK_GRAY on BLUE),
            editor_ghost: s!(DARK_GRAY on BLUE),
            scrollbar: s!(BLACK on LIGHT_GRAY),
            dialog: s!(BLACK on LIGHT_GRAY),
            dialog_frame: s!(BLACK on LIGHT_GRAY),
            button: s!(BLACK on LIGHT_GRAY),
            // The focused button's < > brackets are bright.
            button_focused: s!(WHITE on LIGHT_GRAY),
            button_hotkey: s!(WHITE on LIGHT_GRAY),
            input: s!(BLACK on LIGHT_GRAY),
            status: s!(WHITE on CYAN),
            status_key: s!(WHITE on CYAN),
            shadow: s!(DARK_GRAY on BLACK),
            agent_pointer: s!(BLACK on YELLOW),
            terminal: s!(LIGHT_GRAY on BLACK),
            // (QBasic and Edit never coloured code; Turbine does, in EGA's
            // bright colours on the blue, as Borland's editors did, with
            // comments apart from the grey text.)
            syntax: qbasic_syntax(),
            bold_keywords: false,
            diag_error: vga::LIGHT_RED,
            diag_warning: vga::LIGHT_MAGENTA,
            breakpoint: s!(WHITE on RED),
            exec_bar: s!(BLACK on CYAN),
            diff_add: s!(WHITE on GREEN),
            diff_del: s!(WHITE on RED),
            diff_add_word: s!(BLACK on LIGHT_GREEN),
            diff_del_word: s!(BLACK on LIGHT_RED),
            diff_hunk: s!(BLACK on CYAN),
            help: s!(LIGHT_GRAY on BLACK),
            help_heading: s!(WHITE on BLACK),
            help_link: s!(WHITE on BLACK),
            help_mark: s!(LIGHT_GREEN on BLACK),
            help_code: s!(LIGHT_CYAN on BLACK),
            help_key: s!(BLACK on LIGHT_GRAY),
            tooltip: s!(WHITE on BLACK),
            tab_bar: s!(LIGHT_GRAY on BLACK),
            tab_active: s!(WHITE on BLUE),
            tab_inactive: s!(LIGHT_GRAY on BLACK),
            crumbs: s!(BLACK on CYAN),
            crumbs_sep: s!(BLUE on CYAN),
            crumbs_last: s!(WHITE on CYAN),
            title_active: s!(WHITE on BLUE),
            title_inactive: s!(LIGHT_GRAY on BLUE),
            dialog_title: s!(WHITE on LIGHT_GRAY),
            list: s!(BLACK on LIGHT_GRAY),
            list_selected: s!(LIGHT_GRAY on BLACK),
            list_selected_unfocused: s!(LIGHT_GRAY on BLACK),
            label_hotkey: s!(WHITE on LIGHT_GRAY),
            label_focused: s!(BLACK on LIGHT_GRAY),
            button_default: s!(BLACK on LIGHT_GRAY),
            find_match: s!(BLACK on YELLOW),
            find_current: s!(BLUE on LIGHT_GRAY),
            panel: s!(LIGHT_GRAY on BLUE),
            panel_frame: s!(LIGHT_GRAY on BLUE),
            panel_selected: s!(BLUE on LIGHT_GRAY),
        }
    }

    /// Visual Basic for MS-DOS: QBasic's sibling in text-mode Windows 2
    /// clothes: a dark grey dithered desktop, magenta title bars, blue code
    /// windows, grey menus and dialogs, a cyan status line.
    pub fn vbdos() -> Scheme {
        let mut s = Scheme::qbasic();
        s.name = "VB-DOS";
        s.desktop = s!(LIGHT_GRAY on BLACK);
        s.desktop_char = "▒";
        s.menu_hotkey = s!(WHITE on LIGHT_GRAY);
        s.menu_selected = s!(WHITE on BLACK);
        s.menu_selected_hotkey = s!(WHITE on BLACK);
        // (No border lines: a window's edge cells are its own colour, so the
        // blue runs right to the edge as in VB-DOS, not a black stripe.)
        s.frame = s!(LIGHT_GRAY on BLUE);
        s.frame_active = s!(WHITE on BLUE);
        s.frame_icons = s!(BLACK on LIGHT_GRAY);
        s.editor = s!(WHITE on BLUE);
        s.editor_selection = s!(BLUE on LIGHT_GRAY);
        s.scrollbar = s!(BLACK on LIGHT_GRAY);
        s.dialog_frame = s!(BLACK on LIGHT_GRAY);
        s.button_focused = s!(WHITE on LIGHT_GRAY);
        s.input = s!(BLACK on LIGHT_GRAY);
        s.status = s!(BLACK on CYAN);
        s.status_key = s!(BLACK on CYAN);
        s.shadow = s!(BLACK on BLACK);
        s.title_active = s!(WHITE on MAGENTA);
        s.title_inactive = s!(BLACK on LIGHT_GRAY);
        s.dialog_title = s!(WHITE on MAGENTA);
        // Tool windows: the Project window's grey frame, dark inside (the
        // files' colours stay bright), the selected row a grey bar.
        s.panel = s!(WHITE on BLACK);
        s.panel_frame = s!(BLACK on LIGHT_GRAY);
        s.panel_selected = s!(BLACK on LIGHT_GRAY);
        // (The front tab: VB-DOS's magenta title bar.)
        s.tab_active = s!(WHITE on MAGENTA);
        s
    }

    /// Borland C++ 3.1 style: cyan editor.
    pub fn borland_cyan() -> Scheme {
        let mut s = Scheme::turbo();
        s.name = "Borland Cyan";
        s.frame = s!(BLUE on CYAN);
        s.frame_active = s!(WHITE on CYAN);
        s.frame_icons = s!(LIGHT_GREEN on CYAN);
        s.editor = s!(BLACK on CYAN);
        s.editor_selection = s!(WHITE on BLUE);
        s.editor_gutter = s!(BLUE on CYAN);
        s.editor_ghost = s!(DARK_GRAY on CYAN);
        s.syntax = {
            use vga::*;
            syntax_table(&[
                ("keyword", WHITE),
                ("comment", BLUE),
                ("string", RED),
                ("number", MAGENTA),
                ("constant", MAGENTA),
                ("attribute", GREEN),
                ("type", BLUE),
                ("escape", LIGHT_RED),
                ("url", BLUE),
            ])
        };
        s.diag_error = vga::RED;
        s.diag_warning = vga::MAGENTA;
        s.exec_bar = s!(WHITE on BLUE);
        s
    }

    /// Amber monochrome monitor.
    pub fn amber() -> Scheme {
        let a = Color(0xFF, 0xB0, 0x00);
        let dim = Color(0x80, 0x58, 0x00);
        let k = vga::BLACK;
        let n = Style::new(a, k);
        let r = Style::new(k, a);
        Scheme {
            name: "Amber",
            desktop: Style::new(dim, k),
            desktop_char: "░",
            menu: r,
            menu_hotkey: r,
            menu_selected: n,
            menu_selected_hotkey: n,
            menu_disabled: Style::new(dim, a),
            frame: Style::new(dim, k),
            frame_active: n,
            frame_icons: n,
            editor: n,
            editor_selection: r,
            editor_gutter: Style::new(dim, k),
            editor_ghost: Style::new(dim, k),
            scrollbar: Style::new(dim, k),
            dialog: r,
            dialog_frame: r,
            button: n,
            button_focused: n,
            button_hotkey: n,
            input: n,
            status: r,
            status_key: r,
            shadow: Style::new(dim, k),
            agent_pointer: r,
            terminal: n,
            syntax: syntax_table(&[("comment", dim)]),
            bold_keywords: true,
            diag_error: a,
            diag_warning: a,
            breakpoint: r,
            exec_bar: Style { attrs: Attrs { bold: true, ..Attrs::default() }, ..r },
            diff_add: Style::new(a, Color(0x40, 0x2c, 0x00)),
            diff_del: Style::new(dim, k),
            diff_add_word: r,
            diff_del_word: Style { attrs: Attrs { underline: true, ..Attrs::default() }, ..Style::new(a, k) },
            diff_hunk: r,
            help: n,
            help_heading: Style { attrs: Attrs { bold: true, ..Attrs::default() }, ..n },
            help_link: Style { attrs: Attrs { underline: true, ..Attrs::default() }, ..n },
            help_mark: n,
            help_code: Style { attrs: Attrs { bold: true, ..Attrs::default() }, ..n },
            help_key: r,
            tooltip: r,
            tab_bar: n,
            tab_active: r,
            tab_inactive: Style::new(dim, k),
            crumbs: Style::new(dim, k),
            crumbs_sep: Style::new(dim, k),
            crumbs_last: n,
            title_active: r,
            title_inactive: n,
            dialog_title: r,
            list: n,
            list_selected: r,
            list_selected_unfocused: r,
            label_hotkey: Style { attrs: Attrs { bold: true, ..Attrs::default() }, ..r },
            label_focused: r,
            button_default: n,
            find_match: Style { attrs: Attrs { underline: true, ..Attrs::default() }, ..n },
            find_current: r,
            panel: n,
            panel_frame: n,
            panel_selected: r,
        }
    }

    /// QuickBASIC 2.0 and 3.0 on EGA: a cyan menu bar, black menus in
    /// green double lines, green window frames, grey dialogs with red
    /// frames and labels. Its editor took View > Options' colours; black
    /// here, as it was set on the family PC this look remembers.
    pub fn quickbasic3() -> Scheme {
        let mut s = Scheme::qbasic();
        s.name = "QuickBASIC 3";
        s.desktop = s!(GREEN on BLACK);
        s.desktop_char = " ";
        s.menu = s!(BLACK on CYAN);
        s.menu_hotkey = s!(BLACK on CYAN);
        s.menu_selected = s!(CYAN on BLACK);
        s.menu_selected_hotkey = s!(CYAN on BLACK);
        s.menu_disabled = s!(DARK_GRAY on BLACK);
        s.frame = s!(GREEN on BLACK);
        s.frame_active = s!(LIGHT_GREEN on BLACK);
        s.frame_icons = s!(BLACK on GREEN);
        s.editor = s!(LIGHT_GRAY on BLACK);
        s.editor_selection = s!(BLACK on LIGHT_GRAY);
        s.editor_gutter = s!(GREEN on BLACK);
        s.editor_ghost = s!(DARK_GRAY on BLACK);
        s.scrollbar = s!(GREEN on BLACK);
        s.dialog = s!(RED on LIGHT_GRAY);
        s.dialog_frame = s!(RED on LIGHT_GRAY);
        s.dialog_title = s!(RED on LIGHT_GRAY);
        s.label_hotkey = s!(WHITE on LIGHT_GRAY);
        s.label_focused = s!(RED on LIGHT_GRAY);
        s.input = s!(BLUE on LIGHT_GRAY);
        s.button = s!(RED on LIGHT_GRAY);
        s.button_focused = s!(BLUE on LIGHT_GRAY);
        s.button_default = s!(BLUE on LIGHT_GRAY);
        s.button_hotkey = s!(WHITE on LIGHT_GRAY);
        s.list = s!(BLUE on LIGHT_GRAY);
        s.list_selected = s!(LIGHT_GRAY on BLUE);
        s.status = s!(BLACK on CYAN);
        s.status_key = s!(BLACK on CYAN);
        s.shadow = s!(DARK_GRAY on BLACK);
        s.title_active = s!(BLACK on GREEN);
        s.title_inactive = s!(BLACK on GREEN);
        s.panel = s!(LIGHT_GRAY on BLACK);
        s.panel_frame = s!(GREEN on BLACK);
        s.panel_selected = s!(BLACK on GREEN);
        s.tab_bar = s!(GREEN on BLACK);
        s.tab_active = s!(BLACK on GREEN);
        s.tab_inactive = s!(GREEN on BLACK);
        s.crumbs = s!(BLACK on CYAN);
        s.crumbs_sep = s!(BLUE on CYAN);
        s.crumbs_last = s!(WHITE on CYAN);
        s.find_match = s!(BLACK on GREEN);
        s.find_current = s!(BLACK on LIGHT_GREEN);
        s
    }

    /// QuickBASIC 4.0: a black editor, cyan menus with red hotkeys, the
    /// chosen item white on red.
    pub fn quickbasic4() -> Scheme {
        let mut s = Scheme::qbasic();
        s.name = "QuickBASIC 4";
        s.menu = s!(BLACK on CYAN);
        s.menu_hotkey = s!(RED on CYAN);
        s.menu_selected = s!(WHITE on RED);
        s.menu_selected_hotkey = s!(WHITE on RED);
        s.menu_disabled = s!(DARK_GRAY on CYAN);
        s.frame = s!(LIGHT_GRAY on BLACK);
        s.frame_active = s!(WHITE on BLACK);
        s.frame_icons = s!(BLACK on LIGHT_GRAY);
        s.editor = s!(LIGHT_GRAY on BLACK);
        s.editor_selection = s!(BLACK on LIGHT_GRAY);
        s.editor_ghost = s!(DARK_GRAY on BLACK);
        s.scrollbar = s!(LIGHT_GRAY on BLACK);
        s.dialog = s!(BLACK on CYAN);
        s.dialog_frame = s!(WHITE on CYAN);
        s.dialog_title = s!(BLACK on CYAN);
        s.label_hotkey = s!(RED on CYAN);
        s.label_focused = s!(WHITE on CYAN);
        s.input = s!(BLACK on CYAN);
        s.button = s!(BLACK on CYAN);
        s.button_focused = s!(WHITE on CYAN);
        s.button_default = s!(WHITE on CYAN);
        s.button_hotkey = s!(RED on CYAN);
        s.list = s!(BLACK on CYAN);
        s.list_selected = s!(WHITE on RED);
        s.status = s!(BLACK on CYAN);
        s.status_key = s!(BLACK on CYAN);
        s.panel = s!(BLACK on CYAN);
        s.panel_frame = s!(WHITE on CYAN);
        s.panel_selected = s!(WHITE on RED);
        s.tab_active = s!(WHITE on RED);
        s
    }

    /// VS Code's Dark Modern and Light Modern, with Dark+ and Light+ code
    /// colours: the editor, side bars and status bar as VS Code has them,
    /// its blue for selections, buttons and focus.
    pub fn vscode(dark: bool) -> Scheme {
        let c = |h: u32| Color((h >> 16) as u8, (h >> 8) as u8, h as u8);
        let st = |fg: u32, bg: u32| Style::new(c(fg), c(bg));
        // (Dark Modern's and Light Modern's colours, but the borders: VS
        // Code's #2B2B2B / #E5E5E5 vanish as thin box-drawing lines.)
        let (ed_bg, ed_fg, side, border, dim, faint, sel, input, slider, accent, accent_fg, hover) = if dark {
            (0x1F1F1F, 0xCCCCCC, 0x181818, 0x4A4A4A, 0x9D9D9D, 0x6E7681, 0x264F78, 0x313131, 0x424242, 0x0078D4, 0xFFFFFF, 0x2A2D2E)
        } else {
            (0xFFFFFF, 0x3B3B3B, 0xF8F8F8, 0xACACAC, 0x868686, 0x6E7681, 0xADD6FF, 0xFFFFFF, 0xC1C1C1, 0x005FB8, 0xFFFFFF, 0xE8E8E8)
        };
        let syntax = if dark {
            syntax_table(&[
                ("keyword", c(0x569CD6)),
                ("special", c(0xC586C0)),
                ("string", c(0xCE9178)),
                ("comment", c(0x6A9955)),
                ("number", c(0xB5CEA8)),
                ("constant", c(0x4FC1FF)),
                ("function", c(0xDCDCAA)),
                ("operator", c(0xD4D4D4)),
                ("punctuation", c(0xD4D4D4)),
                ("property", c(0x9CDCFE)),
                ("variable", c(0x9CDCFE)),
                ("attribute", c(0xD7BA7D)),
                ("type", c(0x4EC9B0)),
                ("constructor", c(0x4EC9B0)),
                ("namespace", c(0x4EC9B0)),
                ("escape", c(0xD7BA7D)),
                ("tag", c(0x569CD6)),
                ("label", c(0xC8C8C8)),
                ("embedded", c(0xD4D4D4)),
                ("url", c(0x4DA6FF)),
            ])
        } else {
            syntax_table(&[
                ("keyword", c(0x0000FF)),
                ("special", c(0xAF00DB)),
                ("string", c(0xA31515)),
                ("comment", c(0x008000)),
                ("number", c(0x098658)),
                ("constant", c(0x0070C1)),
                ("function", c(0x795E26)),
                ("operator", c(0x000000)),
                ("punctuation", c(0x000000)),
                ("property", c(0x001080)),
                ("variable", c(0x001080)),
                ("attribute", c(0xE50000)),
                ("type", c(0x267F99)),
                ("constructor", c(0x267F99)),
                ("namespace", c(0x267F99)),
                ("escape", c(0xEE0000)),
                ("tag", c(0x800000)),
                ("label", c(0x000000)),
                ("embedded", c(0x000000)),
                ("url", c(0x005FB8)),
            ])
        };
        let editor = st(ed_fg, ed_bg);
        let sidebar = st(ed_fg, side);
        let accent_st = st(accent_fg, accent);
        let (err, warn) = if dark { (0xF14C4C, 0xCCA700) } else { (0xE51400, 0xBF8803) };
        Scheme {
            name: if dark { "VS Code Dark" } else { "VS Code Light" },
            desktop: editor,
            desktop_char: " ",
            menu: sidebar,
            menu_hotkey: sidebar,
            menu_selected: accent_st,
            menu_selected_hotkey: accent_st,
            menu_disabled: st(faint, side),
            frame: st(border, ed_bg),
            frame_active: st(if dark { 0x6E6E6E } else { 0x9A9A9A }, ed_bg),
            frame_icons: st(dim, ed_bg),
            editor,
            editor_selection: st(if dark { 0xFFFFFF } else { 0x000000 }, sel),
            editor_gutter: st(faint, ed_bg),
            editor_ghost: st(if dark { 0x7F7F7F } else { 0x9E9E9E }, ed_bg),
            // (The overlay scroll bars' slider over the text.)
            scrollbar: st(slider, ed_bg),
            dialog: sidebar,
            dialog_frame: st(border, side),
            button: accent_st,
            button_focused: accent_st,
            button_hotkey: accent_st,
            input: st(ed_fg, input),
            status: st(ed_fg, side),
            status_key: st(ed_fg, side),
            shadow: st(0x000000, if dark { 0x0E0E0E } else { 0xC8C8C8 }),
            agent_pointer: st(0x000000, 0xFFCC00),
            terminal: st(ed_fg, if dark { 0x181818 } else { 0xFFFFFF }),
            syntax,
            bold_keywords: false,
            diag_error: c(err),
            diag_warning: c(warn),
            breakpoint: st(ed_fg, if dark { 0x5A1D1D } else { 0xFFDCDC }),
            exec_bar: st(ed_fg, if dark { 0x4B4B18 } else { 0xFFFF99 }),
            diff_add: st(ed_fg, if dark { 0x1E3A1E } else { 0xDDFBE6 }),
            diff_del: st(ed_fg, if dark { 0x4B1818 } else { 0xFFE5E5 }),
            diff_add_word: st(ed_fg, if dark { 0x2F5F2F } else { 0xA6F0B9 }),
            diff_del_word: st(ed_fg, if dark { 0x7A2828 } else { 0xFFB3B3 }),
            diff_hunk: st(dim, side),
            help: editor,
            help_heading: st(if dark { 0xFFFFFF } else { 0x000000 }, ed_bg),
            help_link: st(if dark { 0x4DAAFC } else { 0x005FB8 }, ed_bg),
            help_mark: st(if dark { 0x4DAAFC } else { 0x005FB8 }, ed_bg),
            help_code: st(if dark { 0xCE9178 } else { 0xA31515 }, if dark { 0x2B2B2B } else { 0xF0F0F0 }),
            help_key: st(ed_fg, if dark { 0x3C3C3C } else { 0xE0E0E0 }),
            tooltip: st(ed_fg, if dark { 0x202020 } else { 0xF8F8F8 }),
            tab_bar: st(dim, side),
            tab_active: st(if dark { 0xFFFFFF } else { 0x3B3B3B }, ed_bg),
            tab_inactive: st(dim, side),
            crumbs: st(dim, ed_bg),
            crumbs_sep: st(if dark { 0x6E6E6E } else { 0xA8A8A8 }, ed_bg),
            crumbs_last: st(ed_fg, ed_bg),
            title_active: st(ed_fg, side),
            title_inactive: st(dim, side),
            dialog_title: st(ed_fg, side),
            list: sidebar,
            list_selected: st(accent_fg, if dark { 0x04395E } else { 0x0060C0 }),
            list_selected_unfocused: st(ed_fg, hover),
            label_hotkey: st(ed_fg, side),
            label_focused: st(if dark { 0xFFFFFF } else { 0x000000 }, side),
            button_default: accent_st,
            find_match: st(0x000000, 0xFFD700),
            find_current: st(if dark { 0xFFFFFF } else { 0x000000 }, if dark { 0x9E6A03 } else { 0xA8AC94 }),
            panel: sidebar,
            panel_frame: st(dim, side),
            panel_selected: st(ed_fg, hover),
        }
    }

    /// VS Code Dark on true black, for OLED screens: every background
    /// black (pixels off), borders and selections kept faint.
    pub fn vscode_oled() -> Scheme {
        let mut s = Scheme::vscode(true);
        s.name = "VS Code OLED";
        let black = Color(0, 0, 0);
        let c = |h: u32| Color((h >> 16) as u8, (h >> 8) as u8, h as u8);
        for st in [
            &mut s.desktop, &mut s.menu, &mut s.menu_hotkey, &mut s.menu_disabled, &mut s.frame, &mut s.frame_active, &mut s.frame_icons, &mut s.editor,
            &mut s.editor_gutter, &mut s.editor_ghost, &mut s.scrollbar, &mut s.dialog, &mut s.dialog_frame, &mut s.status, &mut s.status_key,
            &mut s.terminal, &mut s.help, &mut s.help_heading, &mut s.help_link, &mut s.help_mark, &mut s.tab_bar, &mut s.tab_active,
            &mut s.tab_inactive, &mut s.crumbs, &mut s.crumbs_sep, &mut s.crumbs_last, &mut s.title_active, &mut s.title_inactive,
            &mut s.dialog_title, &mut s.list, &mut s.label_hotkey, &mut s.label_focused, &mut s.panel, &mut s.panel_frame, &mut s.tooltip,
        ] {
            st.bg = black;
        }
        // (Lines and the slider dim on black; the input a step up so it shows.)
        s.frame.fg = c(0x3A3A3A);
        s.frame_active.fg = c(0x5A5A5A);
        s.dialog_frame.fg = c(0x4A4A4A);
        s.scrollbar.fg = c(0x333333);
        // (Fields and the command center a dark grey, so they show on the
        // black bars; the breadcrumbs' file the same.)
        s.input = Style::new(c(0xD4D4D4), c(0x262626));
        s.crumbs_sep.fg = c(0x4A4A4A);
        s.crumbs_last.fg = c(0xFFFFFF);
        s.list_selected_unfocused.bg = c(0x161616);
        s.panel_selected.bg = c(0x161616);
        s.help_code.bg = c(0x141414);
        s.help_key.bg = c(0x1E1E1E);
        s.shadow = Style::new(black, black);
        s
    }

    pub fn all() -> Vec<Scheme> {
        vec![
            Scheme::turbo(),
            Scheme::qbasic(),
            Scheme::vbdos(),
            Scheme::borland_cyan(),
            Scheme::quickbasic3(),
            Scheme::quickbasic4(),
            Scheme::amber(),
            Scheme::vscode(true),
            Scheme::vscode(false),
            Scheme::vscode_oled(),
        ]
    }
}

/// Box-drawing set for one frame weight.
#[derive(Clone, Copy, Debug)]
pub struct FrameChars {
    pub tl: &'static str,
    pub tr: &'static str,
    pub bl: &'static str,
    pub br: &'static str,
    pub h: &'static str,
    pub v: &'static str,
}

pub const SINGLE: FrameChars = FrameChars { tl: "┌", tr: "┐", bl: "└", br: "┘", h: "─", v: "│" };
pub const DOUBLE: FrameChars = FrameChars { tl: "╔", tr: "╗", bl: "╚", br: "╝", h: "═", v: "║" };
/// No lines: the border is plain cells in the frame's colours (VB-DOS).
pub const BLANK: FrameChars = FrameChars { tl: " ", tr: " ", bl: " ", br: " ", h: " ", v: " " };
pub const ASCII: FrameChars = FrameChars { tl: "+", tr: "+", bl: "+", br: "+", h: "-", v: "|" };

/// How a dialog's buttons look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonLook {
    /// The label between brackets: `< OK >` (QBasic), `[ OK ]`.
    Brackets(&'static str, &'static str),
    /// A bar of the button colour at least `min_w` wide, the label centred,
    /// a half-block shadow right and below (Turbo Vision).
    Bar { min_w: i32 },
    /// A 3-D box lit from the top left, in double lines when it's the
    /// default or has focus (VB-DOS).
    Box3d,
}

/// How text fields, drop-downs and lists look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldLook {
    /// A bar of the field colour, the label on the row above (Turbo Vision).
    Bar,
    /// In a box of the frame's colour, the label beside it (QBasic).
    Box,
    /// In a sunken 3-D box (dark top and left, white bottom and right), the
    /// label beside it (VB-DOS).
    Sunken,
}

/// Where a dialog's buttons go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonPlace {
    /// Spread along the bottom edge under a line across the dialog (QBasic).
    BottomRule,
    /// In a column at the right beside a list, else a row centred at the
    /// bottom (Turbo Vision, VB-DOS).
    Beside,
}

/// How dialogs and their controls are drawn and spaced. Each control style
/// describes its own, so the layout and drawing code has no styles in it.
#[derive(Clone, Copy, Debug)]
pub struct ControlLook {
    pub button: ButtonLook,
    pub field: FieldLook,
    pub buttons: ButtonPlace,
    /// Blank rows between controls in a column; blank columns between
    /// controls in a row.
    pub row_gap: i32,
    pub col_gap: i32,
    /// The same between buttons in a column, and in a row.
    pub button_row_gap: i32,
    pub button_col_gap: i32,
    /// A drop-down's arrow: a history button beside the field (Turbo
    /// Vision's ▐↓▌), else a ↓ at the end of the field.
    pub combo_arrow_beside: bool,
    /// Blank space inside the dialog's frame: columns at each side, rows at
    /// the top and at the bottom.
    pub pad_x: i32,
    pub pad_top: i32,
    pub pad_bottom: i32,
}

impl ControlLook {
    /// Fields, drop-downs and lists in boxes, labels beside fields.
    pub fn boxed(&self) -> bool {
        self.field != FieldLook::Bar
    }
}

/// How controls are drawn.
#[derive(Clone, Debug)]
pub struct ControlStyle {
    pub name: &'static str,
    pub active_frame: FrameChars,
    pub inactive_frame: FrameChars,
    pub menu_frame: FrameChars,
    pub shadows: bool,
    pub close_icon: &'static str,
    pub zoom_icon: &'static str,
    pub resize_grip: &'static str,
    /// The window title in reverse video (QBasic: " Untitled " black on grey).
    pub title_reverse: bool,
    /// Window numbers in the top border (Turbo Vision's Alt+n).
    pub window_numbers: bool,
    /// Scroll bar characters: up, down, left, right, track, thumb.
    pub scroll: [&'static str; 6],
    /// Help's menu sits alone at the right end of the bar (QBasic, Edit).
    pub help_right: bool,
    /// No ≡ system menu in the bar.
    pub hide_system_menu: bool,
    /// Menu hotkey letters light up only while the bar is active (Alt/F10).
    pub hotkeys_when_active: bool,
    /// Status line key hints as `<F1=Help>` and the position as `00001:001`.
    pub dos_status: bool,
    /// Dialogs' frame.
    pub dialog_frame: FrameChars,
    /// Dialogs' controls.
    pub controls: ControlLook,
    /// Editors show line numbers (QBasic and Edit never did).
    pub line_numbers: bool,
    /// The whole look comes with this colour scheme (by name).
    pub scheme: Option<&'static str>,
    /// Windows and dialogs get a filled title bar row (VB-DOS) instead of a
    /// title in the top border; ▼▲ buttons at its right.
    pub title_bar: bool,
    /// Status line hints as `F1=Help │ …` (VB-DOS).
    pub status_rules: bool,
    /// Text mode dots per character: 9 (VGA's usual) or 8 (VB-DOS
    /// switches to 8-dot characters for its redefined glyphs). The desktop
    /// app draws the VGA font at this width.
    pub dots: u8,
    /// Icons on tabs and files (monochrome Nerd Font glyphs, one cell, in
    /// the text's colour) and rounded tab ends.
    pub icons: bool,
    /// Scroll bars as VS Code's and macOS's: no arrows or track, a thin
    /// rounded slider over the text, shown while the view has focus or
    /// has just scrolled.
    pub overlay_scroll: bool,
}

impl ControlStyle {
    pub fn turbo_vision() -> ControlStyle {
        ControlStyle {
            name: "Turbo Vision",
            active_frame: DOUBLE,
            inactive_frame: SINGLE,
            menu_frame: SINGLE,
            shadows: true,
            close_icon: "[■]",
            zoom_icon: "[↑]",
            resize_grip: "┘",
            title_reverse: false,
            window_numbers: true,
            scroll: ["▲", "▼", "◄", "►", "▒", "■"],
            help_right: false,
            hide_system_menu: false,
            hotkeys_when_active: false,
            dos_status: false,
            dialog_frame: DOUBLE,
            controls: ControlLook {
                button: ButtonLook::Bar { min_w: 10 },
                field: FieldLook::Bar,
                buttons: ButtonPlace::Beside,
                row_gap: 1,
                col_gap: 2,
                button_row_gap: 1,
                button_col_gap: 2,
                combo_arrow_beside: true,
                pad_x: 1,
                pad_top: 1,
                pad_bottom: 1,
            },
            line_numbers: true,
            scheme: None,
            title_bar: false,
            dots: 9,
            icons: true,
            status_rules: false,
            overlay_scroll: false,
        }
    }
    /// QBasic 1.1 and MS-DOS Edit, as they looked: single frames, the title
    /// in reverse video, a ┤↑├ maximize box, arrow scroll bars, Help at the
    /// right of the menu bar, `<F1=Help>` on a cyan status line, no line
    /// numbers, the QBasic colours.
    pub fn qbasic() -> ControlStyle {
        ControlStyle {
            name: "QBasic / MS-DOS Edit",
            active_frame: SINGLE,
            inactive_frame: SINGLE,
            menu_frame: SINGLE,
            shadows: true,
            close_icon: "",
            zoom_icon: "┤↑├",
            resize_grip: "",
            title_reverse: true,
            window_numbers: false,
            scroll: ["↑", "↓", "←", "→", "▒", "■"],
            help_right: true,
            hide_system_menu: true,
            hotkeys_when_active: true,
            dos_status: true,
            dialog_frame: SINGLE,
            controls: ControlLook {
                button: ButtonLook::Brackets("< ", " >"),
                field: FieldLook::Box,
                buttons: ButtonPlace::BottomRule,
                row_gap: 0,
                col_gap: 2,
                button_row_gap: 0,
                button_col_gap: 2,
                combo_arrow_beside: false,
                pad_x: 1,
                pad_top: 0,
                pad_bottom: 0,
            },
            line_numbers: false,
            scheme: Some("QBasic"),
            title_bar: false,
            dots: 9,
            icons: true,
            status_rules: false,
            overlay_scroll: false,
        }
    }
    /// Visual Basic for MS-DOS: filled title bars with ▼▲, no frame lines
    /// around code, dithered scroll bars, `F1=Help │` on a cyan line.
    pub fn vbdos() -> ControlStyle {
        ControlStyle {
            name: "VB-DOS",
            active_frame: BLANK,
            inactive_frame: BLANK,
            scroll: ["↑", "↓", "←", "→", "░", "█"],
            zoom_icon: "▼▲",
            title_reverse: false,
            title_bar: true,
            dots: 8,
            icons: true,
            status_rules: false,
            scheme: Some("VB-DOS"),
            dialog_frame: BLANK,
            controls: ControlLook {
                button: ButtonLook::Box3d,
                field: FieldLook::Sunken,
                buttons: ButtonPlace::Beside,
                row_gap: 0,
                col_gap: 2,
                button_row_gap: 0,
                button_col_gap: 2,
                combo_arrow_beside: false,
                pad_x: 1,
                pad_top: 1,
                pad_bottom: 1,
            },
            ..ControlStyle::qbasic()
        }
    }
    pub fn ascii() -> ControlStyle {
        ControlStyle {
            name: "ASCII",
            active_frame: ASCII,
            inactive_frame: ASCII,
            menu_frame: ASCII,
            shadows: false,
            close_icon: "[x]",
            zoom_icon: "[^]",
            resize_grip: "+",
            title_reverse: false,
            window_numbers: true,
            scroll: ["^", "v", "<", ">", ":", "#"],
            help_right: false,
            hide_system_menu: false,
            hotkeys_when_active: false,
            dos_status: false,
            dialog_frame: ASCII,
            controls: ControlLook {
                button: ButtonLook::Brackets("[ ", " ]"),
                field: FieldLook::Bar,
                buttons: ButtonPlace::Beside,
                row_gap: 1,
                col_gap: 2,
                button_row_gap: 1,
                button_col_gap: 2,
                combo_arrow_beside: false,
                pad_x: 1,
                pad_top: 1,
                pad_bottom: 1,
            },
            line_numbers: true,
            scheme: None,
            title_bar: false,
            dots: 9,
            icons: false,
            status_rules: false,
            overlay_scroll: false,
        }
    }
    /// QuickBASIC 2.0 and 3.0: double green lines, ≡ at the left of the bar,
    /// no status line hints, dialogs in red double lines with boxed
    /// buttons.
    pub fn quickbasic3() -> ControlStyle {
        let mut st = ControlStyle::qbasic();
        st.name = "QuickBASIC 3";
        st.active_frame = DOUBLE;
        st.inactive_frame = DOUBLE;
        st.menu_frame = DOUBLE;
        st.dialog_frame = DOUBLE;
        st.shadows = false;
        st.help_right = false;
        st.hide_system_menu = false;
        st.hotkeys_when_active = true;
        st.scroll = ["↑", "↓", "←", "→", "░", "█"];
        st.controls.button = ButtonLook::Box3d;
        st.scheme = Some("QuickBASIC 3");
        st
    }

    /// QuickBASIC 4.0: QBasic's windows (it is QBasic's parent) with its
    /// own colours.
    pub fn quickbasic4() -> ControlStyle {
        let mut st = ControlStyle::qbasic();
        st.name = "QuickBASIC 4";
        st.scheme = Some("QuickBASIC 4");
        st
    }

    /// VS Code's: thin single lines, no shadows or window numbers, flat
    /// buttons, overlay scroll bars, icons; VS Code Dark's colours (Light
    /// kept when it's chosen).
    pub fn vscode() -> ControlStyle {
        ControlStyle {
            name: "VS Code",
            active_frame: SINGLE,
            inactive_frame: SINGLE,
            menu_frame: SINGLE,
            shadows: false,
            close_icon: " × ",
            zoom_icon: " □ ",
            resize_grip: "",
            title_reverse: false,
            window_numbers: false,
            scroll: ["", "", "", "", "", ""],
            help_right: false,
            hide_system_menu: true,
            hotkeys_when_active: true,
            dos_status: false,
            dialog_frame: SINGLE,
            controls: ControlLook {
                button: ButtonLook::Brackets(" ", " "),
                field: FieldLook::Bar,
                buttons: ButtonPlace::Beside,
                row_gap: 1,
                col_gap: 2,
                button_row_gap: 1,
                button_col_gap: 2,
                combo_arrow_beside: false,
                pad_x: 2,
                pad_top: 1,
                pad_bottom: 1,
            },
            line_numbers: true,
            scheme: Some("VS Code Dark"),
            title_bar: false,
            dots: 9,
            icons: true,
            status_rules: false,
            overlay_scroll: true,
        }
    }

    pub fn all() -> Vec<ControlStyle> {
        vec![
            ControlStyle::turbo_vision(),
            ControlStyle::qbasic(),
            ControlStyle::vbdos(),
            ControlStyle::quickbasic3(),
            ControlStyle::quickbasic4(),
            ControlStyle::ascii(),
            ControlStyle::vscode(),
        ]
    }
}

/// The scheme and style in use.
#[derive(Clone, Debug)]
pub struct Theme {
    pub scheme: Scheme,
    pub style: ControlStyle,
}

impl Theme {
    /// Every theme, by name: how controls are drawn and their colours,
    /// chosen together.
    pub fn all() -> Vec<(&'static str, Theme)> {
        let t = |style: ControlStyle, scheme: Scheme| Theme { scheme, style };
        vec![
            ("Turbo Vision", t(ControlStyle::turbo_vision(), Scheme::turbo())),
            ("Borland Cyan", t(ControlStyle::turbo_vision(), Scheme::borland_cyan())),
            ("QBasic / MS-DOS Edit", t(ControlStyle::qbasic(), Scheme::qbasic())),
            ("QuickBASIC 4", t(ControlStyle::quickbasic4(), Scheme::quickbasic4())),
            ("QuickBASIC 3", t(ControlStyle::quickbasic3(), Scheme::quickbasic3())),
            ("VB-DOS", t(ControlStyle::vbdos(), Scheme::vbdos())),
            ("Amber Monitor", t(ControlStyle::turbo_vision(), Scheme::amber())),
            ("ASCII", t(ControlStyle::ascii(), Scheme::turbo())),
            ("VS Code Dark", t(ControlStyle::vscode(), Scheme::vscode(true))),
            ("VS Code Light", t(ControlStyle::vscode(), Scheme::vscode(false))),
            ("VS Code OLED", t(ControlStyle::vscode(), Scheme::vscode_oled())),
        ]
    }

    /// A theme by its name.
    pub fn named(name: &str) -> Option<Theme> {
        Theme::all().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t)
    }

    /// This theme's name (its style's and scheme's, from before themes,
    /// when they're no theme's pair).
    pub fn name(&self) -> String {
        Theme::all()
            .into_iter()
            .find(|(_, t)| t.style.name == self.style.name && t.scheme.name == self.scheme.name)
            .map(|(n, _)| n.to_string())
            .unwrap_or_else(|| format!("{} ({})", self.style.name, self.scheme.name))
    }
}

impl Default for Theme {
    fn default() -> Self {
        Theme { scheme: Scheme::turbo(), style: ControlStyle::turbo_vision() }
    }
}

#[cfg(test)]
mod frame_contrast_tests {
    use super::*;

    fn lum(c: Color) -> f64 {
        let ch = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.0) + 0.7152 * ch(c.1) + 0.0722 * ch(c.2)
    }

    fn ratio(a: Color, b: Color) -> f64 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// Window and dialog outlines must show (thin box-drawing lines need
    /// more contrast than a filled border).
    #[test]
    fn every_scheme_frame_shows() {
        let mut faint = Vec::new();
        for s in Scheme::all() {
            for (what, st) in [("frame", s.frame), ("frame_active", s.frame_active), ("dialog_frame", s.dialog_frame), ("panel_frame", s.panel_frame)] {
                let r = ratio(st.fg, st.bg);
                if r < 1.8 {
                    faint.push(format!("{} {what} {r:.2}", s.name));
                }
            }
        }
        assert!(faint.is_empty(), "faint outlines: {faint:#?}");
    }
}
