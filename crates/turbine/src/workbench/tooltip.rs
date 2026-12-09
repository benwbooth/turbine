//! Tooltips: the mouse resting on a control for a moment shows what it is
//! in a hint box under it, as VS Code shows them: an icon's meaning, a cut
//! name in full, an editor tab's path, the error under the mouse. They
//! come from the controls' tree (the one agents read): a node's own tip,
//! else its name when what's drawn is shorter than that.

use super::*;

const DELAY: Duration = Duration::from_millis(600);

#[derive(Default)]
pub(super) struct TipState {
    /// Where the mouse rests, and since when.
    pub at: Option<(Point, Instant)>,
    /// The tip shown: the control's place (moving off it hides the tip)
    /// and the text.
    pub shown: Option<(Rect, String)>,
    /// Looked for at this resting place already (found nothing).
    pub(super) looked: bool,
    /// The language server asked what's under the mouse: its request, and
    /// the place the answer belongs to.
    pub hover: Option<((String, PathBuf), i64, Rect)>,
    /// The tip's lines already in colours (code: an Outline item's lines).
    pub rich: Option<Vec<Vec<(String, Style)>>>,
    /// Where the tip was drawn: the pointer may cross onto it (to scroll
    /// or copy) without it going.
    pub drawn: std::cell::Cell<Option<Rect>>,
    /// Lines scrolled past in a long tip.
    pub scroll: std::cell::Cell<usize>,
    /// Maximum valid scroll offset and total wrapped rows for the drawn tip.
    pub max_scroll: std::cell::Cell<usize>,
    pub total_rows: std::cell::Cell<usize>,
    /// Dragging the tooltip's vertical scrollbar thumb.
    pub scroll_drag: bool,
    /// The mouse left the tip's control at this time: it stays a moment
    /// (half a second), so the mouse can reach the tip.
    pub leaving: Option<Instant>,
    /// A hover's Markdown (for its window), its links per line (byte
    /// ranges and where they go), and where they were drawn.
    pub md: Option<String>,
    pub links: Vec<Vec<(usize, usize, String)>>,
    pub link_rects: std::cell::RefCell<Vec<(Rect, String)>>,
    /// Where the shown tip appeared (its control, the pointer then): it
    /// stays there while the pointer moves on, as VS Code's do.
    pub pinned: std::cell::Cell<Option<(Rect, Point)>>,
    /// A C/C++ library function's hover waiting for its man page summary
    /// (read off the UI thread): its place, the server's words, the language.
    pub man: Option<(Rect, String, Option<String>, std::sync::mpsc::Receiver<Option<String>>)>,
}

/// How long a tip stays after the mouse leaves its control.
const LINGER: Duration = Duration::from_millis(500);

impl Workbench {
    /// Every event: moving rests the mouse anew; keys and clicks hide it.
    pub(super) fn tip_event(&mut self, ev: &Event) {
        // (On the tip itself, or while dragging its scrollbar: it stays.)
        if let Event::Mouse(m) = ev {
            if self.tip.shown.is_some()
                && (self.tip.scroll_drag || self.tip.drawn.get().is_some_and(|r| r.contains(m.pos)))
            {
                self.tip.leaving = None;
                return;
            }
        }
        match ev {
            Event::Mouse(m) if matches!(m.kind, MouseKind::Moved) => {
                if m.pos.x < 0 || m.pos.y < 0 {
                    self.tip = TipState::default();
                    return;
                }
                if self.tip.at.is_some_and(|(p, _)| p == m.pos) {
                    return;
                }
                // (Off its control: it stays half a second, so the mouse
                // can slide onto it; back on, it stays.)
                if let Some((r, _)) = &self.tip.shown {
                    if r.contains(m.pos) {
                        self.tip.leaving = None;
                        return;
                    }
                    if self.tip.leaving.is_none() {
                        self.tip.leaving = Some(Instant::now());
                    }
                    // (Resting somewhere new meanwhile: its own tip comes
                    // when this one has gone.)
                }
                self.tip.at = Some((m.pos, Instant::now()));
                self.tip.looked = false;
            }
            Event::Mouse(_) | Event::Key(_) | Event::Paste(_) | Event::Resize(..) => {
                self.tip = TipState::default();
            }
            _ => {}
        }
    }

    /// Scroll the shown tooltip so the scrollbar thumb tracks screen row `y`.
    fn tip_scroll_to_y(&self, r: Rect, y: i32) {
        let max = self.tip.max_scroll.get();
        if max == 0 {
            return;
        }
        let track_top = r.y + 1;
        let track_h = (r.h - 2).max(1);
        let rel = (y - track_top).clamp(0, track_h - 1) as usize;
        let denom = (track_h - 1).max(1) as usize;
        let next = (rel * max + denom / 2) / denom;
        self.tip.scroll.set(next.min(max));
    }

    /// The mouse on a shown tip: the wheel and scrollbar scroll it smoothly in place;
    /// clicking a link follows it; clicking the body pops it out into a window.
    pub(super) fn tip_mouse(&mut self, m: &MouseEvent) -> bool {
        let Some(r) = self.tip.drawn.get().filter(|_| self.tip.shown.is_some()) else {
            self.tip.scroll_drag = false;
            return false;
        };
        if self.tip.scroll_drag {
            self.tip.leaving = None;
            match m.kind {
                MouseKind::Drag(Button::Left) | MouseKind::Moved => {
                    self.tip_scroll_to_y(r, m.pos.y);
                }
                MouseKind::Up(_) => {
                    self.tip_scroll_to_y(r, m.pos.y);
                    self.tip.scroll_drag = false;
                }
                _ => {}
            }
            return true;
        }
        if !r.contains(m.pos) {
            return false;
        }
        self.tip.leaving = None;
        let max_scroll = self.tip.max_scroll.get();
        let on_scrollbar = max_scroll > 0 && m.pos.x == r.right() - 1;
        match m.kind {
            MouseKind::Down(Button::Left) if on_scrollbar => {
                let cur = self.tip.scroll.get();
                if m.pos.y == r.y {
                    self.tip.scroll.set(cur.saturating_sub(1));
                } else if m.pos.y == r.bottom() - 1 {
                    self.tip.scroll.set((cur + 1).min(max_scroll));
                } else {
                    self.tip_scroll_to_y(r, m.pos.y);
                    self.tip.scroll_drag = true;
                }
            }
            MouseKind::Down(Button::Left) => {
                let link = self.tip.link_rects.borrow().iter().find(|(lr, _)| lr.contains(m.pos)).map(|(_, t)| t.clone());
                match link {
                    // (A web page from a hover: the hover's window, the page in it.)
                    Some(t) if self.tip.md.is_some() && (t.starts_with("http://") || t.starts_with("https://") || t.starts_with("cref:")) => {
                        self.tip_to_window(r);
                        if let Some(id) = self.windows.last().map(|w| w.win.id) {
                            self.doc_link(id, &t);
                        }
                    }
                    Some(t) => {
                        self.tip = TipState::default();
                        self.open_link_target(&t);
                    }
                    None => self.tip_to_window(r),
                }
            }
            MouseKind::ScrollDown => {
                let cur = self.tip.scroll.get();
                self.tip.scroll.set((cur + 1).min(max_scroll));
            }
            MouseKind::ScrollUp => {
                let cur = self.tip.scroll.get();
                self.tip.scroll.set(cur.saturating_sub(1));
            }
            _ => {}
        }
        true
    }

    /// The tip as a window where it was: a hover's page (links that work),
    /// else its text; the window's own frame, × and scroll bars.
    fn tip_to_window(&mut self, r: Rect) {
        let Some((_, text)) = self.tip.shown.clone() else { return };
        let md = self.tip.md.clone();
        self.tip = TipState::default();
        // (A hover's page: its own window, its links opening in it.)
        if let Some(md) = md {
            let title = super::docwin::hover_title(&md);
            return self.open_doc_window(&title, &md, r);
        }
        let title = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Tip").chars().take(40).collect::<String>();
        self.show_plain(&title, &text);
        if let Some(w) = self.windows.last_mut() {
            w.win.closable = true;
        }
        // (Where the tip was, a little bigger: room for its frame.)
        let d = self.desktop();
        if let Some(w) = self.windows.last_mut() {
            let (ww, hh) = ((r.w + 4).clamp(30, d.w), (r.h + 4).clamp(8, d.h));
            let x = (r.x - 1).clamp(d.x, (d.right() - ww).max(d.x));
            let y = (r.y - 1).clamp(d.y, (d.bottom() - hh).max(d.y));
            w.win.zoomed = false;
            w.win.rect = Rect::new(x, y, ww, hh);
        }
    }

    /// Where a hover's link goes: a web page, a file (at a line: file:…#L12).
    fn open_link_target(&mut self, t: &str) {
        if let Some(name) = t.strip_prefix("ai:explain:") {
            return self.ai_explain(name);
        }
        if let Some(rest) = t.strip_prefix("file://") {
            let (path, line) = match rest.split_once("#L") {
                Some((p, l)) => (p.to_string(), l.split(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse::<usize>().ok()).map(|n| n.saturating_sub(1))),
                None => (rest.to_string(), None),
            };
            let path = lsp::uri_to_path(&format!("file://{path}")).unwrap_or_else(|| PathBuf::from(path));
            self.goto_file(&path, line, 0);
        } else if t.contains("://") || t.starts_with("mailto:") {
            let r = std::process::Command::new("xdg-open").arg(t).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
            self.say(match r {
                Ok(_) => format!("Opening {t}"),
                Err(e) => format!("Can't open {t}: {e}"),
            });
        } else if Path::new(t).exists() {
            self.goto_file(Path::new(t), None, 0);
        } else {
            self.say(format!("Can't follow {t}"));
        }
    }

    /// When the mouse has rested long enough: the tip. Returns when to
    /// look again.
    pub(super) fn tip_tick(&mut self, now: Instant) -> Option<Instant> {
        if let Some(t) = self.man_tick() {
            return Some(t);
        }
        // (Left its control: gone after a moment, unless the mouse is on it.)
        if let Some(t) = self.tip.leaving {
            if now >= t + LINGER {
                self.tip.shown = None;
                self.tip.leaving = None;
                self.tip.md = None;
                self.tip.links.clear();
                self.tip.drawn.set(None);
            } else {
                return Some(t + LINGER);
            }
        }
        let (p, since) = self.tip.at?;
        if self.tip.shown.is_some() || self.tip.looked {
            return None;
        }
        if now < since + DELAY {
            return Some(since + DELAY);
        }
        self.tip.looked = true;
        if self.menubar.is_open() || self.driver.busy() {
            return None;
        }
        self.tip.shown = self.tip_at(p);
        self.tip.rich = self.tip.shown.as_ref().and_then(|_| self.outline_rich_at(p));
        // (Code under the mouse, nothing else to say: ask its server, as
        // VS Code's hover does.)
        if self.tip.shown.is_none() {
            self.hover_ask(p);
        }
        None
    }

    fn hover_ask(&mut self, p: Point) {
        if self.dialog.is_some() {
            return;
        }
        let Some(w) = self.windows.last_mut().filter(|w| w.term.is_none() && w.dock.is_none() && w.special.is_none()) else { return };
        let Some(ch) = w.ed.char_at(p) else { return };
        let (line, byte) = w.ed.doc.char_to_line_byte(ch);
        let text = w.ed.doc.line(line);
        // (Nothing under the mouse but space: nothing to ask.)
        if text.get(byte..).and_then(|t| t.chars().next()).is_none_or(char::is_whitespace) {
            return;
        }
        // Built-in assembly tooltips (autodetects machine type; registers,
        // opcodes & params, labels, variables, constants, macros, directives,
        // and numeric literals) — works without an external language server.
        if turbine_services::asm::is_asm(w.lang.as_deref(), w.ed.doc.path.as_deref()) {
            let source = w.ed.doc.rope.to_string();
            let path = w.ed.doc.path.clone();
            let lang = w.lang.clone().or_else(|| Some("nasm".to_string()));
            if let Some(h) = turbine_services::asm::hover(&source, line, byte, path.as_deref()) {
                let (s, e) = h.byte_range;
                let a = text.get(s..byte.min(e)).map(str_width).unwrap_or(0);
                let b = text.get(byte.min(e)..e).map(str_width).unwrap_or(1);
                let anchor = Rect::new(p.x - a as i32, p.y, (a + b).max(1) as i32, 1);
                let md = match hover_name(&h.markdown) {
                    Some(name) => format!("{}\n\n[✨ Explain with AI](ai:explain:{name})", h.markdown),
                    None => h.markdown,
                };
                self.asks.ask(super::asks::Ask::Tip { anchor, md, width: 70, lang });
                return;
            }
        }
        let (Some(key), Some(path)) = (w.lsp_key.clone(), w.ed.doc.path.clone()) else { return };
        let v = w.ed.doc.version;
        let stale = w.lsp_sent != Some(v);
        let Some(c) = self.lsp.get_mut(&key).filter(|c| c.is_open(&path)) else { return };
        if stale {
            super::sync_doc(c, &path, &w.ed.doc);
            w.lsp_sent = Some(v);
        }
        let id = c.hover(&path, Pos { line: line as u32, character: lsp::utf16_col(&text, byte) });
        let anchor = self.word_anchor(p);
        self.tip.hover = Some((key, id, anchor));
    }

    /// The word under the mouse in the front editor, on the screen: a tip
    /// about it stays put while the mouse moves over the word (not a new
    /// one at each cell, following the mouse).
    fn word_anchor(&self, p: Point) -> Rect {
        let one = Rect::new(p.x, p.y, 1, 1);
        let Some(w) = self.windows.last() else { return one };
        let Some(ch) = w.ed.char_at(p) else { return one };
        let (line, _) = w.ed.doc.char_to_line_byte(ch);
        let start = w.ed.doc.rope.line_to_char(line);
        let chars: Vec<char> = w.ed.doc.line(line).chars().collect();
        let i = ch - start;
        let word = |c: &char| c.is_alphanumeric() || *c == '_';
        if !chars.get(i).is_some_and(word) {
            return one;
        }
        let a = (0..i).rev().take_while(|k| word(&chars[*k])).count();
        let b = chars[i..].iter().take_while(|c| word(c)).count();
        Rect::new(p.x - a as i32, p.y, (a + b) as i32, 1)
    }

    /// A hover answer for the tooltip: true when it was the tooltip's.
    pub(super) fn hover_answer(&mut self, key: &(String, PathBuf), id: i64, text: &str) -> bool {
        let Some((k, i, anchor)) = &self.tip.hover else { return false };
        if k != key || *i != id {
            return false;
        }
        let anchor = *anchor;
        self.tip.hover = None;
        // (Still resting there: the server's words, without its code fences.)
        if self.tip.at.is_some_and(|(p, _)| anchor.contains(p)) && self.tip.shown.is_none() && !text.trim().is_empty() {
            // (The server's Markdown rendered, its code in its colours.)
            // (Inline code in the hovered file's language.)
            // (Rendered off the UI thread — its code is parsed to colour
            // it — and shown when it's ready, if still resting there.)
            let lang = self.windows.last().and_then(|w| w.lang.clone());
            // (A C library function clangd has only the declaration of: what
            // its man page says, under it.)
            let cpp = if lang.as_deref() == Some("cpp") { cpp_candidates(text) } else { Vec::new() };
            let sys = system_symbol(text);
            if lang.as_deref().is_some_and(|l| l == "c" || l == "cpp") && (sys.is_some() || !cpp.is_empty()) {
                let name = sys.unwrap_or_default();
                let (tx, rx) = std::sync::mpsc::channel();
                // (A DOS program: its compiler's reference first - Watcom's,
                // DJGPP's (Borland's conio and bios too) - read off the UI thread.)
                let file = self.windows.last().and_then(|w| w.ed.doc.path.clone());
                let root = key.1.clone();
                std::thread::spawn(move || {
                    let toolchain = file.and_then(|f| turbine_services::dos::toolchain(&f, &root));
                    // (C++'s standard library: cppreference's page first.)
                    let found = (!cpp.is_empty()).then(|| turbine_services::mandoc::cpp_summary(&cpp)).flatten();
                    let found = found.or_else(|| (!name.is_empty()).then(|| turbine_services::mandoc::summary_from(&name, &turbine_services::mandoc::sources_for(toolchain))).flatten());
                    let _ = tx.send(found);
                });
                self.tip.man = Some((anchor, text.to_string(), lang, rx));
                return true;
            }
            // (The project's own code, nothing to look up: the AI can read
            // it and say what it does.)
            let md = match hover_name(text) {
                Some(name) => format!("{text}\n\n[✨ Explain with AI](ai:explain:{name})"),
                None => text.to_string(),
            };
            self.asks.ask(super::asks::Ask::Tip { anchor, md, width: 70, lang });
        }
        true
    }

    /// Ask the AI in the chat what something in the file shown does.
    pub(super) fn ai_explain(&mut self, name: &str) {
        self.tip = TipState::default();
        self.close_tip_windows(None);
        let file = self.windows.iter().rev().find(|w| w.special.is_none() && w.term.is_none() && w.dock.is_none()).and_then(|w| w.ed.doc.path.clone());
        let place = file.map(|f| format!(" in {}", f.display())).unwrap_or_default();
        self.show_chat();
        self.chat_turn(
            &format!("Explain `{name}`"),
            &format!("Explain what `{name}`{place} does: its purpose, its parameters and what it returns, and how the code uses it. Read the code (look, read; open it if needed); don't change anything, and keep it short."),
        );
    }

    /// A hover waiting for its man page: shown once it's read.
    fn man_tick(&mut self) -> Option<Instant> {
        let (_, _, _, rx) = self.tip.man.as_ref()?;
        let extra = match rx.try_recv() {
            Ok(e) => e,
            Err(std::sync::mpsc::TryRecvError::Empty) => return Some(Instant::now() + Duration::from_millis(50)),
            Err(_) => None,
        };
        let (anchor, md, lang, _) = self.tip.man.take()?;
        let md = match extra {
            Some(e) => format!("{md}\n\n---\n\n{e}"),
            None => md,
        };
        self.asks.ask(super::asks::Ask::Tip { anchor, md, width: 70, lang });
        None
    }

    /// A rendered hover: shown, if the mouse still rests where it asked.
    pub(super) fn tip_rendered(&mut self, anchor: Rect, r: crate::markdown::Rendered, md: String) {
        if !(self.tip.at.is_some_and(|(p, _)| anchor.contains(p)) && self.tip.shown.is_none()) {
            return;
        }
        let rich = self.style_rich(&r);
        let plain: String = rich.iter().map(|l| l.iter().map(|(t, _)| t.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n");
        let mut links: Vec<Vec<(usize, usize, String)>> = vec![Vec::new(); rich.len()];
        for (line, a, b, target) in &r.links {
            if let Some(l) = links.get_mut(*line) {
                l.push((*a, *b, target.clone()));
            }
        }
        self.tip.shown = Some((anchor, plain));
        self.tip.rich = Some(rich);
        self.tip.links = links;
        self.tip.md = Some(md);
    }

    /// Markdown as a tooltip's coloured lines: rendered as the guide is,
    /// each kind of text in the code colours (on the tip's black).
    pub(super) fn markdown_rich(&self, md: &str, width: usize) -> Vec<Vec<(String, Style)>> {
        self.markdown_rich_in(md, width, None)
    }

    /// The same, inline code highlighted as `lang` (a hover's: its file's).
    pub(super) fn markdown_rich_in(&self, md: &str, width: usize, lang: Option<&str>) -> Vec<Vec<(String, Style)>> {
        self.style_rich(&render_tip(md, width, lang))
    }
}

/// A tooltip's Markdown rendered, its code in its language's colours (it
/// parses: off the UI thread).
/// The function clangd says a system header provides ("### function
/// `printf`  provided by `<stdio.h>`"): its name, to look up its man page.
pub(super) fn hover_name(md: &str) -> Option<String> {
    let head = md.lines().next()?;
    if !head.starts_with("### ") {
        return None;
    }
    let name = head.split('`').nth(1)?;
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')).then(|| name.to_string())
}

/// A C++ standard library name clangd's hover is about, the ways
/// cppreference may title it: std::string_view, and what it stands for
/// (std::basic_string_view), a member as std::vector::push_back.
pub(super) fn cpp_candidates(md: &str) -> Vec<String> {
    let Some(name) = hover_name(md) else { return Vec::new() };
    let std_lib = md.contains("namespace std") || md.contains("In std::") || md.lines().take(3).any(|l| l.trim_start().starts_with("provided by `<"));
    if !std_lib {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut types = Vec::new();
    for l in md.lines().map(str::trim) {
        // (Its namespace, or the class it's a member of.)
        if let Some(ns) = l.strip_prefix("// In namespace ") {
            out.push(format!("{}::{name}", ns.trim()));
        } else if let Some(scope) = l.strip_prefix("// In ") {
            let scope = turbine_services::mandoc::strip_templates(scope.trim());
            let scope = if scope.starts_with("std::") { scope } else { format!("std::{scope}") };
            out.push(format!("{scope}::{name}"));
        }
        // (A type alias's type: string_view's basic_string_view - asked
        // after the name itself.)
        if let Some(t) = l.strip_prefix("Type:").and_then(|t| t.find("std::").map(|i| t[i..].to_string())) {
            types.push(turbine_services::mandoc::strip_templates(t.split(|c: char| c == '`' || c == ' ').next().unwrap_or("")));
        }
    }
    out.push(format!("std::{name}"));
    out.extend(types);
    let mut seen = HashSet::new();
    out.retain(|n| seen.insert(n.clone()));
    out
}

pub(super) fn system_symbol(md: &str) -> Option<String> {
    let mut lines = md.lines();
    let head = lines.next()?;
    if !(head.starts_with("### function ") || head.starts_with("### macro ")) || !md.lines().take(3).any(|l| l.trim_start().starts_with("provided by `<")) {
        return None;
    }
    let name = head.split('`').nth(1)?;
    name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_').then(|| name.to_string())
}

pub(super) fn render_tip(md: &str, width: usize, lang: Option<&str>) -> crate::markdown::Rendered {
    {
        let mut r = crate::markdown::render(md, width);
        // Inline code (one colour as Markdown gives it) re-coloured by the
        // language's grammar, span by span.
        if let Some(lang) = lang {
            let string = turbine_ui::theme::SYNTAX_KINDS.iter().position(|k| *k == "string").unwrap_or(1) as u8;
            let lines: Vec<String> = r.text.lines().map(str::to_string).collect();
            for (i, line) in lines.iter().enumerate() {
                // (Code blocks are framed, and already coloured.)
                if line.starts_with('│') {
                    continue;
                }
                let Some(spans) = r.spans.get_mut(i) else { continue };
                let code: Vec<(u32, u32)> = spans.iter().filter(|x| x.2 == string).map(|x| (x.0, x.1)).collect();
                for (a, b) in code {
                    let Some(text) = line.get(a as usize..b as usize) else { continue };
                    if let Some(hl) = turbine_syntax::highlight(lang, text, Duration::from_millis(30)) {
                        spans.retain(|x| !(x.0 == a && x.1 == b && x.2 == string));
                        // (Plain parts stay the code's colour; tokens get theirs.)
                        spans.push((a, b, string));
                        for (sa, sb, k) in hl.first().cloned().unwrap_or_default() {
                            spans.push((a + sa, a + sb, k));
                        }
                    }
                }
            }
        }
        r
    }
}

impl Workbench {
    /// Rendered Markdown as a tooltip's coloured lines.
    pub(super) fn style_rich(&self, r: &crate::markdown::Rendered) -> Vec<Vec<(String, Style)>> {
        let base = self.theme.scheme.tooltip;
        let syn = &self.theme.scheme.syntax;
        let mut out = Vec::new();
        for (i, line) in r.text.lines().enumerate() {
            let spans = r.spans.get(i);
            let mut pieces: Vec<(String, Style)> = Vec::new();
            let mut cur = String::new();
            let mut cur_st = base;
            for (b, ch) in line.char_indices() {
                let kind = spans.and_then(|sp| sp.iter().rev().find(|(a, e, _)| (*a as usize) <= b && b < *e as usize)).map(|x| x.2 as usize);
                let st = match kind.and_then(|k| turbine_ui::theme::SYNTAX_KINDS.get(k).copied()) {
                    // (Headings bright and bold; key combinations as caps.)
                    Some("keyword" | "type") if spans.is_some_and(|sp| sp.iter().any(|x| x.0 == 0 && x.1 as usize >= line.len())) => Style { fg: vga::WHITE, attrs: turbine_ui::theme::Attrs { bold: true, ..base.attrs }, ..base },
                    Some("escape") => Style::new(vga::BLACK, vga::LIGHT_GRAY),
                    _ => {
                        let fg = kind.and_then(|k| syn.get(k).copied().flatten()).map(|c| turbine_ui::list::readable(c, base.bg)).unwrap_or(base.fg);
                        Style { fg, ..base }
                    }
                };
                if st != cur_st && !cur.is_empty() {
                    pieces.push((std::mem::take(&mut cur), cur_st));
                }
                cur_st = st;
                cur.push(ch);
            }
            if !cur.is_empty() {
                pieces.push((cur, cur_st));
            }
            out.push(pieces);
        }
        // (One blank line at most in a row: servers' Markdown has many.)
        out.dedup_by(|b, a| a.iter().all(|(t, _)| t.trim().is_empty()) && b.iter().all(|(t, _)| t.trim().is_empty()));
        // (No blank lines at the ends.)
        while out.last().is_some_and(|l| l.iter().all(|(t, _)| t.trim().is_empty())) {
            out.pop();
        }
        while out.first().is_some_and(|l| l.iter().all(|(t, _)| t.trim().is_empty())) {
            out.remove(0);
        }
        out
    }

    /// What hovering here shows, and the place it belongs to.
    pub(super) fn tip_at(&self, p: Point) -> Option<(Rect, String)> {
        if let Some(r) = self.ai_back_rect().filter(|r| r.contains(p)) {
            return Some((r, "Go back to where the AI is working: the view follows it again".to_string()));
        }
        if let Some(t) = self.debug_bar_tip(p) {
            return Some(t);
        }
        if let Some(r) = self.ai_stop_rect().filter(|r| r.contains(p)) {
            return Some((r, "Stop the AI (Esc does too): its turn ends, and anything you sent meanwhile goes to it".to_string()));
        }
        // The AI's lock: what it means.
        if let Some(r) = self.lock_rect().filter(|r| r.contains(p)) {
            return Some((r, self.lock_tip().to_string()));
        }
        // A change mark in the gutter: what the lines were.
        if self.dialog.is_none() {
            if let Some(t) = self.git_mark_tip(p) {
                return Some(t);
            }
        }
        // The error or warning under the mouse in the front editor.
        if self.dialog.is_none() {
            if let Some(w) = self.windows.last().filter(|w| w.term.is_none() && w.win.inner().contains(p)) {
                if let Some(d) = w.ed.diagnostic_at(p) {
                    let what = match d.severity {
                        1 => "Error",
                        2 => "Warning",
                        3 => "Info",
                        _ => "Hint",
                    };
                    return Some((self.word_anchor(p), format!("{what}: {}", d.message)));
                }
            }
        }
        // The file manager's commands, folders, files and figures.
        if self.dialog.is_none() {
            if let Some(x) = self.windows.last().filter(|w| w.win.rect.contains(p)).and_then(|w| self.xtrees.get(&w.win.id)) {
                return x.tip_at(p);
            }
        }
        // A tree row cut short: whole.
        if self.dialog.is_none() {
            if let Some(t) = self.docview_tip(p) {
                return Some(t);
            }
        }
        // Text drawn shortened ("…"): whole.
        if let Some(t) = turbine_ui::cut::at(p) {
            return Some(t);
        }
        let tree = self.tree();
        let n = deepest(&tree, p)?;
        // (A one-row control whose name doesn't fit: drawn cut.)
        let cut = n.rect.h == 1 && !matches!(n.role.as_str(), "editor" | "terminal" | "document" | "window" | "list" | "tree" | "pane" | "dialog" | "group" | "statusbar" | "menubar");
        let text = match &n.tip {
            Some(t) => t.clone(),
            None if cut && str_width(&n.name.replace('~', "")) as i32 > n.rect.w => n.name.replace('~', ""),
            None => return None,
        };
        (!text.trim().is_empty()).then(|| (n.rect, text))
    }

    /// Draw the tip under the mouse (above it at the bottom of the screen),
    /// kept on the screen, its parts in colours: a path's folders, its
    /// slashes and its name (in the tree's colour); sizes, dates,
    /// permissions and git's status each their own.
    pub(super) fn draw_tip(&self, c: &mut Canvas, theme: &Theme) {
        let (Some((anchor, text)), Some((at, _))) = (&self.tip.shown, self.tip.at) else { return };
        // (Where it first showed, not where the pointer is now.)
        let p = match self.tip.pinned.get() {
            Some((r, p)) if r == *anchor => p,
            _ => {
                self.tip.pinned.set(Some((*anchor, at)));
                at
            }
        };
        let screen = self.screen();
        let max_w = (screen.w - 4).clamp(10, 70) as usize;
        let base = theme.scheme.tooltip;
        let is_dir = text.lines().any(|l| l.starts_with("Folder"));
        // Each line as coloured pieces, then cut to the box's width.
        let mut lines: Vec<Vec<(String, Style)>> = Vec::new();
        let rich = self.tip.rich.clone();
        let source: Vec<Vec<(String, Style)>> = match rich {
            Some(r) => r,
            None => text.lines().map(|l| colour_line(l, is_dir, base)).collect(),
        };
        // (Where each link's characters land: (row, column, target).)
        let mut link_cells: Vec<(usize, usize, String)> = Vec::new();
        for (li, pieces) in source.into_iter().enumerate() {
            // (Word-wrapped: rows break between words, later rows under the
            // line's indent; each character keeps its colour and link.)
            let line_links = self.tip.links.get(li);
            let mut chars: Vec<(char, Style, usize)> = Vec::new();
            let mut plain = String::new();
            for (t, st) in &pieces {
                for ch in t.chars() {
                    chars.push((ch, *st, plain.len()));
                    plain.push(ch);
                }
            }
            let rows = turbine_ui::wordwrap::rows(&plain, max_w);
            for (k, (start, indent)) in rows.iter().enumerate() {
                let end = rows.get(k + 1).map_or(plain.len(), |n| n.0);
                let last = k + 1 == rows.len();
                let mut cur: Vec<(String, Style)> = Vec::new();
                let mut w = 0;
                if *indent > 0 {
                    cur.push((" ".repeat(*indent), base));
                    w = *indent;
                }
                let mut row: Vec<&(char, Style, usize)> = chars.iter().filter(|(_, _, b)| *b >= *start && *b < end).collect();
                // (Blanks at a row's end hang off it; a later row's first ones go.)
                if !last {
                    while row.last().is_some_and(|(c, _, _)| *c == ' ') {
                        row.pop();
                    }
                }
                if k > 0 {
                    let skip = row.iter().take_while(|(c, _, _)| *c == ' ').count();
                    row.drain(..skip);
                }
                for (ch, st, byte) in row {
                    if let Some((_, _, target)) = line_links.and_then(|ls| ls.iter().find(|(a, b, _)| *a <= *byte && *byte < *b)) {
                        link_cells.push((lines.len(), w, target.clone()));
                    }
                    match cur.last_mut() {
                        Some((s, x)) if *x == *st => s.push(*ch),
                        _ => cur.push((ch.to_string(), *st)),
                    }
                    w += str_width(&ch.to_string());
                }
                lines.push(cur);
            }
            if lines.len() >= 400 {
                break;
            }
        }
        // (A long one scrolls smoothly in place with the wheel or its right-edge scrollbar.)
        let total = lines.len();
        // (Up to half the screen, at least 16 rows.)
        let cap = ((screen.h / 2).max(16) as usize).min(40);
        let rows = total.min(cap);
        let needs_scroll = total > rows;
        let max_scroll = total.saturating_sub(rows);
        self.tip.total_rows.set(total);
        self.tip.max_scroll.set(max_scroll);
        let content_w = lines.iter().map(|l| l.iter().map(|(t, _)| str_width(t)).sum::<usize>()).max().unwrap_or(0) as i32;
        let w = (content_w + 2 + if needs_scroll { 1 } else { 0 }).min(screen.w);
        let skip = self.tip.scroll.get().min(max_scroll);
        self.tip.scroll.set(skip);
        let lines: Vec<Vec<(String, Style)>> = lines.into_iter().skip(skip).take(rows).collect();
        let h = rows as i32;
        let x = p.x.min(screen.right() - w).max(0);
        let y = if p.y + 1 + h <= screen.bottom() { p.y + 1 } else { (p.y - h).max(0) };
        let r = Rect::new(x, y, w, h);
        self.tip.drawn.set(Some(r));
        *self.tip.link_rects.borrow_mut() = link_cells
            .into_iter()
            .filter(|(row, _, _)| *row >= skip && *row < skip + rows)
            .map(|(row, col, t)| (Rect::new(x + 1 + col as i32, y + (row - skip) as i32, 1, 1), t))
            .collect();
        c.fill(r, " ", base);
        for (i, l) in lines.iter().enumerate() {
            let mut cx = x + 1;
            for (t, st) in l {
                cx = c.print(cx, y + i as i32, t, *st);
            }
        }
        if needs_scroll {
            let scroll_ch = if theme.style.scroll[0].is_empty() {
                ["▲", "▼", "◄", "►", "│", "█"]
            } else {
                theme.style.scroll
            };
            turbine_ui::frame::draw_vscroll(c, x + w - 1, y, h, skip, rows, total, theme.scheme.scrollbar, scroll_ch);
        }
        // (A shadow, as DOS windows have one.)
        if theme.style.shadows {
            c.shadow(r, theme.scheme.shadow);
        }
    }
}

impl Workbench {
    /// An Outline row's tooltip in colours: its name, then its first lines
    /// as the editor colours them.
    fn outline_rich_at(&self, p: Point) -> Option<Vec<Vec<(String, Style)>>> {
        let list = &self.shell.outline.list;
        if !list.area.contains(p) || !self.section_shown(crate::dock::Tab::Outline) && self.shell.dock.side_of(crate::dock::Tab::Outline).is_none() {
            return None;
        }
        let i = list.scroll + (p.y - list.area.y) as usize;
        let name = list.rows.get(i)?.text.clone();
        let &line = self.shell.outline.lines.get(i)?;
        let ei = self.editor_index()?;
        let ed = &self.windows[ei].ed;
        let base = self.theme.scheme.tooltip;
        let s = &self.theme.scheme;
        let mut out = vec![vec![(name, Style { fg: vga::WHITE, attrs: turbine_ui::theme::Attrs { bold: true, ..base.attrs }, ..base }), (format!("  line {}", line + 1), Style { fg: vga::DARK_GRAY, ..base })]];
        for l in line..(line + 8).min(ed.doc.len_lines()) {
            let text = ed.doc.line(l);
            let spans = ed.highlights.get(l);
            let mut pieces: Vec<(String, Style)> = vec![("  ".into(), base)];
            let mut cur = String::new();
            let mut cur_st = base;
            for (b, ch) in text.char_indices() {
                let kind = spans.and_then(|sp| sp.iter().rev().find(|(a, e, _)| (*a as usize) <= b && b < *e as usize)).map(|x| x.2 as usize);
                let fg = kind.and_then(|k| s.syntax.get(k).copied().flatten()).map(|c| turbine_ui::list::readable(c, base.bg)).unwrap_or(base.fg);
                let st = Style { fg, ..base };
                if st != cur_st && !cur.is_empty() {
                    pieces.push((std::mem::take(&mut cur), cur_st));
                }
                cur_st = st;
                if ch == '\t' {
                    cur.push_str("    ");
                } else {
                    cur.push(ch);
                }
            }
            if !cur.is_empty() {
                pieces.push((cur, cur_st));
            }
            out.push(pieces);
        }
        Some(out)
    }
}

/// A tooltip line's colours (on the tip's black).
fn colour_line(line: &str, is_dir: bool, base: Style) -> Vec<(String, Style)> {
    let fg = |c| Style { fg: c, ..base };
    // A path: folders, slashes, and the name in the tree's colour.
    if line.starts_with('/') || line.starts_with("~/") {
        let mut out = Vec::new();
        let parts: Vec<&str> = line.split('/').collect();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                out.push(("/".to_string(), fg(vga::YELLOW)));
            }
            let last = i + 1 == parts.len();
            let st = if last { fg(crate::filetypes::colour(part, is_dir)) } else { fg(vga::LIGHT_CYAN) };
            out.push((part.to_string(), st));
        }
        return out;
    }
    // A change's old and new lines.
    if let Some(v) = line.strip_prefix("- ") {
        return vec![("- ".into(), fg(vga::LIGHT_RED)), (v.to_string(), fg(vga::LIGHT_RED))];
    }
    if let Some(v) = line.strip_prefix("+ ") {
        return vec![("+ ".into(), fg(vga::LIGHT_GREEN)), (v.to_string(), fg(vga::LIGHT_GREEN))];
    }
    if let Some(v) = line.strip_prefix("Git: ") {
        let c = match v {
            "changed" => vga::YELLOW,
            "added" | "untracked (new)" => vga::LIGHT_GREEN,
            "deleted" | "in conflict" => vga::LIGHT_RED,
            "renamed" => vga::LIGHT_CYAN,
            _ => vga::YELLOW,
        };
        return vec![("Git: ".into(), fg(vga::WHITE)), (v.to_string(), fg(c))];
    }
    if let Some(v) = line.strip_prefix("Size: ") {
        return vec![("Size: ".into(), fg(vga::WHITE)), (v.to_string(), fg(vga::LIGHT_GREEN))];
    }
    for pre in ["Error: ", "Warning: ", "Info: ", "Hint: "] {
        if let Some(v) = line.strip_prefix(pre) {
            let c = match pre {
                "Error: " => vga::LIGHT_RED,
                "Warning: " => vga::YELLOW,
                _ => vga::LIGHT_CYAN,
            };
            return vec![(pre.to_string(), fg(c)), (v.to_string(), base)];
        }
    }
    // Facts apart by " · ": sizes, dates, permissions, a folder's count.
    if line.contains("  ·  ") {
        let mut out = Vec::new();
        for (i, f) in line.split("  ·  ").enumerate() {
            if i > 0 {
                out.push(("  ·  ".into(), fg(vga::DARK_GRAY)));
            }
            if let Some(d) = f.strip_prefix("modified ") {
                out.push(("modified ".into(), fg(vga::WHITE)));
                out.push((d.to_string(), fg(vga::YELLOW)));
            } else if f.len() == 9 && f.chars().all(|c| matches!(c, 'r' | 'w' | 'x' | '-')) {
                out.push((f.to_string(), fg(vga::LIGHT_MAGENTA)));
            } else if f.ends_with(" file") || matches!(f, "Picture" | "PDF document" | "Sound" | "Video" | "Archive" | "Document" | "Spreadsheet" | "Presentation" | "Font" | "Program" | "Text" | "File") {
                out.push((f.to_string(), fg(vga::WHITE)));
            } else if f.starts_with("Folder") {
                out.push((f.to_string(), fg(vga::LIGHT_BLUE)));
            } else {
                out.push((f.to_string(), fg(vga::LIGHT_GREEN)));
            }
        }
        return out;
    }
    vec![(line.to_string(), base)]
}

/// The innermost node under the point, the one drawn last winning.
fn deepest(n: &Node, p: Point) -> Option<&Node> {
    for ch in n.children.iter().rev() {
        if let Some(d) = deepest(ch, p) {
            return Some(d);
        }
    }
    (n.rect.contains(p) && n.role != "application").then_some(n)
}
