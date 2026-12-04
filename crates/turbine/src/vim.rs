//! Glue between an editor window and its vim session.

use crossterm::event::{KeyCode, KeyEvent as CtKey, KeyModifiers};
use turbine_ui::editor::EditorView;
use turbine_ui::event::{Key, KeyEvent};
use turbine_ui::CursorShape;
use turbine_vi::{Out, Session};

/// Which keys the editors use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keymap {
    /// DOS/CUA: Shift+arrows, Ctrl+X/C/V, Borland's F-keys.
    Cua,
    Vim,
    /// VS Code's keys (Cursor's: its AI keys too): F5 debugs, F2 renames,
    /// F9 a breakpoint, F10/F11 step...
    VsCode,
    /// Emacs's: C-f/C-b/C-n/C-p, the mark, C-k/C-w/C-y, C-x and M-g keys.
    Emacs,
}

impl Keymap {
    pub fn parse(s: &str) -> Option<Keymap> {
        match s.to_ascii_lowercase().as_str() {
            "cua" | "dos" | "default" => Some(Keymap::Cua),
            "vim" | "vi" => Some(Keymap::Vim),
            "vscode" | "vs code" | "code" | "cursor" => Some(Keymap::VsCode),
            "emacs" => Some(Keymap::Emacs),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Keymap::Cua => "CUA (DOS)",
            Keymap::Vim => "Vim",
            Keymap::VsCode => "VS Code",
            Keymap::Emacs => "Emacs",
        }
    }
    pub const ALL: [Keymap; 4] = [Keymap::Cua, Keymap::VsCode, Keymap::Emacs, Keymap::Vim];
}

pub fn to_crossterm(k: &KeyEvent) -> Option<CtKey> {
    let mut m = KeyModifiers::NONE;
    if k.mods.shift {
        m |= KeyModifiers::SHIFT;
    }
    if k.mods.ctrl {
        m |= KeyModifiers::CONTROL;
    }
    if k.mods.alt {
        m |= KeyModifiers::ALT;
    }
    let code = match k.key {
        Key::Char(c) => {
            // vim's keys are case-sensitive chars; Shift is already in them.
            if !k.mods.ctrl && !k.mods.alt {
                m.remove(KeyModifiers::SHIFT);
            }
            KeyCode::Char(if k.mods.ctrl { c.to_ascii_lowercase() } else { c })
        }
        Key::Enter => KeyCode::Enter,
        Key::Esc => KeyCode::Esc,
        Key::Backspace => KeyCode::Backspace,
        Key::Tab => KeyCode::Tab,
        Key::BackTab => KeyCode::BackTab,
        Key::Up => KeyCode::Up,
        Key::Down => KeyCode::Down,
        Key::Left => KeyCode::Left,
        Key::Right => KeyCode::Right,
        Key::Home => KeyCode::Home,
        Key::End => KeyCode::End,
        Key::PageUp => KeyCode::PageUp,
        Key::PageDown => KeyCode::PageDown,
        Key::Insert => KeyCode::Insert,
        Key::Delete => KeyCode::Delete,
        Key::F(n) => KeyCode::F(n),
        // (A modifier tapped alone means nothing to vim.)
        Key::Tap(_) => return None,
    };
    Some(CtKey::new(code, m))
}

/// Send a key to the editor's vim session and bring the result back into
/// the document and view.
pub fn key(ed: &mut EditorView, vim: &mut Session, k: &KeyEvent) -> Out {
    let Some(ck) = to_crossterm(k) else { return Out::NotMine };
    let cursor_byte = ed.doc.rope.char_to_byte(ed.cursor.min(ed.doc.rope.len_chars()));
    let version = ed.doc.version;
    let doc = &ed.doc;
    vim.sync_in(|| doc.rope.to_string(), version, cursor_byte);
    let out = vim.key(&ck);
    sync_out(ed, vim);
    out
}

/// Copy vim's text, cursor and selection into the view.
pub fn sync_out(ed: &mut EditorView, vim: &mut Session) {
    let before = ed.cursor;
    if ed.doc.replace_all_minimal(&vim.t.text, before) {
        vim.synced(ed.doc.version);
    }
    let rope = &ed.doc.rope;
    let to_char = |b: usize| rope.byte_to_char(b.min(rope.len_bytes()));
    ed.cursor = to_char(vim.t.cursor);
    ed.anchor = vim.t.anchor.map(to_char);
    ed.block = if vim.vi.visual == Some(turbine_vi::vi::BLOCK) {
        vim.vi.block_ranges(&vim.t).into_iter().map(|(a, b)| (to_char(a), to_char(b.max(a + 1)))).collect()
    } else {
        Vec::new()
    };
    // A visual selection includes the char under the cursor, as vim draws it.
    if let (Some(a), Some(v)) = (ed.anchor, vim.vi.visual) {
        if v == 'v' && ed.cursor >= a {
            ed.block = vec![(ed.cursor, (ed.cursor + 1).min(ed.doc.rope.len_chars()))];
        }
    }
    ed.cursor_shape = Some(if vim.is_normal() { CursorShape::Block } else { CursorShape::Bar });
    // The search's matches highlighted (/ ? * #), until :noh; worked out
    // again when the search, the highlight or the text changes. While "/"
    // or "?" is typed, what's typed so far is the search (incsearch): its
    // matches shown, the next one marked and scrolled into view.
    let typing = matches!(vim.cmd.kind, '/' | '?') && !vim.cmd.text.is_empty();
    if matches!(vim.cmd.kind, '/' | '?') {
        vim.inc_scroll.get_or_insert((ed.scroll_y, ed.scroll_x));
    } else if let Some((y, x)) = vim.inc_scroll.take() {
        // (Closed: the view as it was; Enter's match is followed anyway.)
        (ed.scroll_y, ed.scroll_x) = (y, x);
        ed.ensure_cursor_visible();
    }
    let (shown, pat) = if typing { (true, vim.cmd.text.clone()) } else { (vim.ex.hl, vim.ex.last_search.clone()) };
    let key = (shown, pat, ed.doc.version);
    if vim.hl_for.as_ref() != Some(&key) {
        let was_shown = vim.hl_for.as_ref().is_some_and(|k| k.0);
        let changed_pat = vim.hl_for.as_ref().is_none_or(|k| k.1 != key.1);
        vim.hl_for = Some(key.clone());
        if shown || was_shown {
            let rope = &ed.doc.rope;
            let ranges = if shown { vim.ex.ranges_of(&key.1, &vim.t.text) } else { Vec::new() };
            ed.found = ranges.into_iter().map(|(a, b)| (rope.byte_to_char(a), rope.byte_to_char(b))).collect();
        }
        if typing && changed_pat {
            // (The match the search would go to, in view.)
            let n = ed.found.len();
            let k = if vim.cmd.kind == '/' {
                ed.found.partition_point(|&(a, _)| a <= ed.cursor) % n.max(1)
            } else {
                (ed.found.partition_point(|&(a, _)| a < ed.cursor) + n.max(1) - 1) % n.max(1)
            };
            let (y, x) = vim.inc_scroll.unwrap_or((ed.scroll_y, ed.scroll_x));
            (ed.scroll_y, ed.scroll_x) = (y, x);
            if let Some(&(a, _)) = ed.found.get(k) {
                let cursor = ed.cursor;
                ed.cursor = a;
                ed.ensure_cursor_visible();
                ed.cursor = cursor;
            }
            ed.found_current = (n > 0).then_some(k);
        }
    }
    if !typing && vim.ex.hl {
        ed.found_current = ed.found.iter().position(|&(a, b)| a <= ed.cursor && ed.cursor < b);
    }
}

/// Start vim on an editor: load its text, show the block cursor.
pub fn attach(ed: &mut EditorView) -> Session {
    let mut s = Session::new();
    let cursor_byte = ed.doc.rope.char_to_byte(ed.cursor.min(ed.doc.rope.len_chars()));
    let doc = &ed.doc;
    s.sync_in(|| doc.rope.to_string(), doc.version, cursor_byte);
    sync_out(ed, &mut s);
    s
}

/// Leave vim: the view goes back to its own cursor style.
pub fn detach(ed: &mut EditorView) {
    ed.cursor_shape = None;
    ed.block.clear();
}
