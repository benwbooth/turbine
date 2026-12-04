//! Tooltips made windows: a click on a tip (or the wheel over it) makes it
//! a window where it was, with a [×] close box, the maximize / restore box,
//! and ◄Back► ◄Forward► ◄Browser► along its top. Its links open in it: a
//! web page (a hover's link to the docs) is fetched and shown as Markdown
//! there, a file opens at its line; Back and Forward (Alt+Left, Alt+Right)
//! go through the pages it has shown; Browser opens the page in the web
//! browser.

use super::*;
use std::sync::mpsc::Receiver;

pub(super) struct DocPage {
    /// Where it came from (None: the hover itself).
    pub url: Option<String>,
    pub md: String,
    pub title: String,
    /// The line it was scrolled to when left.
    pub line: usize,
}

#[derive(Default)]
pub(super) struct DocNav {
    pub pages: Vec<DocPage>,
    pub at: usize,
}

#[derive(Default)]
pub(super) struct DocWins {
    pub nav: HashMap<u32, DocNav>,
    /// A page being fetched: (window, address, the answer).
    loading: Option<(u32, String, Receiver<Result<String, String>>)>,
}

impl DocWins {
    pub fn busy(&self) -> bool {
        self.loading.is_some()
    }
}

/// A hover's name for its window: the item it's about (from its code:
/// `pub struct PathBuf {` is PathBuf), else its first line.
pub(super) fn hover_title(md: &str) -> String {
    // (clangd's "### function `play_sfx`": its name.)
    if let Some(name) = md.lines().next().filter(|l| l.starts_with("### ")).and_then(|l| l.split('`').nth(1)).filter(|n| !n.is_empty()) {
        return name.to_string();
    }
    const KEYWORDS: &[&str] = &["fn", "struct", "enum", "trait", "type", "union", "mod", "let", "static", "const", "macro_rules!", "class", "def", "interface", "function", "var", "func", "impl"];
    let mut in_code = false;
    let mut first_code: Option<String> = None;
    for l in md.lines() {
        let t = l.trim();
        if t.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if !in_code || t.is_empty() {
            continue;
        }
        first_code.get_or_insert_with(|| t.to_string());
        let mut words = t.split(|c: char| c.is_whitespace() || c == '(' || c == '<' || c == ':' || c == '{' || c == '=').filter(|w| !w.is_empty());
        while let Some(w) = words.next() {
            if w.starts_with("pub") || matches!(w, "async" | "unsafe" | "extern" | "export" | "default" | "mut") {
                continue;
            }
            if KEYWORDS.contains(&w) {
                if let Some(name) = words.next() {
                    return name.trim_matches(|c: char| !c.is_alphanumeric() && c != '_').to_string();
                }
            }
            break;
        }
    }
    first_code
        .or_else(|| md.lines().map(str::trim).find(|l| !l.is_empty()).map(str::to_string))
        .map(|s| s.chars().take(40).collect())
        .unwrap_or_else(|| "Hover".into())
}

/// A fetched page's title: its first heading, else its address's last part.
fn page_title(md: &str, url: &str) -> String {
    md.lines()
        .find_map(|l| l.strip_prefix("# "))
        .map(|t| t.trim().to_string())
        .unwrap_or_else(|| url.split('#').next().unwrap_or(url).trim_end_matches('/').rsplit('/').next().unwrap_or(url).to_string())
        .chars()
        .take(40)
        .collect()
}

impl Workbench {
    /// A tip as a window near where it was (`near`): its page, the box's
    /// buttons, room to read.
    pub(super) fn open_doc_window(&mut self, title: &str, md: &str, near: Rect) {
        // (The hovered file's language, for the page's inline code.)
        let lang = self.windows.last().filter(|w| w.special.is_none()).and_then(|w| w.lang.clone());
        self.show_rendered(title, md, None);
        let d = self.desktop();
        let Some(w) = self.windows.last_mut() else { return };
        let id = w.win.id;
        w.win.title = title.to_string();
        w.win.closable = true;
        let (ww, hh) = ((near.w + 4).max(60).min(d.w), (near.h + 6).max(16).min(d.h));
        let x = (near.x - 1).clamp(d.x, (d.right() - ww).max(d.x));
        let y = (near.y - 1).clamp(d.y, (d.bottom() - hh).max(d.y));
        if w.win.zoomed {
            w.win.toggle_zoom(d);
        }
        w.win.rect = Rect::new(x, y, ww, hh);
        self.docwins.nav.insert(id, DocNav { pages: vec![DocPage { url: None, md: md.to_string(), title: title.to_string(), line: 0 }], at: 0 });
        let kind = self.docwin_kind(id);
        if let Some(p) = self.preview.previews.get_mut(&id) {
            p.kind = kind;
            p.lang = lang;
        }
        // (The tooltip's own look: its colours, not a help page's.)
        if let Some(w) = self.windows.iter_mut().find(|w| w.win.id == id) {
            w.ed.help_look = false;
            w.ed.tip_look = true;
        }
    }

    /// A tooltip made a window: a popup as Eclipse's focused hover, not an
    /// editor - no tab, not in Open Editors or the session; Esc or a click
    /// anywhere else closes it.
    pub(super) fn is_tip_window(&self, id: u32) -> bool {
        self.docwins.nav.contains_key(&id)
    }

    /// Close the tooltips' popups (but `keep`).
    pub(super) fn close_tip_windows(&mut self, keep: Option<u32>) {
        let ids: Vec<u32> = self.windows.iter().map(|w| w.win.id).filter(|id| self.is_tip_window(*id) && Some(*id) != keep).collect();
        if ids.is_empty() {
            return;
        }
        self.windows.retain(|w| !ids.contains(&w.win.id));
        for id in &ids {
            self.docwins.nav.remove(id);
            self.preview.previews.remove(id);
        }
        self.renumber();
    }

    /// The page's kind: Back, Forward and Browser shown only when they
    /// can go somewhere.
    fn docwin_kind(&self, id: u32) -> preview::PageKind {
        let n = self.docwins.nav.get(&id);
        let at = n.map_or(0, |n| n.at);
        let len = n.map_or(0, |n| n.pages.len());
        let url = n.and_then(|n| n.pages.get(n.at)).is_some_and(|p| p.url.is_some());
        preview::PageKind::Doc { back: at > 0, forward: at + 1 < len, browser: url }
    }

    /// Show the window's current page (at the line it was left at, or `jump`).
    fn doc_show(&mut self, id: u32, jump: Option<String>) {
        let Some(page) = self.docwins.nav.get(&id).and_then(|n| n.pages.get(n.at)) else { return };
        let (md, title, line) = (page.md.clone(), page.title.clone(), page.line);
        let kind = self.docwin_kind(id);
        if let Some(p) = self.preview.previews.get_mut(&id) {
            p.kind = kind;
            p.source = preview::Source::Text(md);
            p.asked = None;
            p.rendered = None;
            p.back.clear();
            p.jump = Some(jump.unwrap_or_else(|| format!("@{line}")));
        }
        if let Some(w) = self.windows.iter_mut().find(|w| w.win.id == id) {
            w.win.title = title;
        }
    }

    /// Note where the window's page is scrolled to, for coming back.
    fn doc_remember(&mut self, id: u32) {
        let line = self.windows.iter().find(|w| w.win.id == id).map(|w| w.ed.scroll_y).unwrap_or(0);
        if let Some(n) = self.docwins.nav.get_mut(&id) {
            if let Some(p) = n.pages.get_mut(n.at) {
                p.line = line;
            }
        }
    }

    /// Back (-1) or Forward (1) through the window's pages.
    pub(super) fn doc_go(&mut self, id: u32, by: isize) {
        let Some(n) = self.docwins.nav.get(&id) else { return };
        let to = n.at as isize + by;
        if to < 0 || to as usize >= n.pages.len() {
            self.say(if by < 0 { "Nowhere to go back to" } else { "Nowhere to go forward to" });
            return;
        }
        self.doc_remember(id);
        self.docwins.nav.get_mut(&id).unwrap().at = to as usize;
        self.doc_show(id, None);
    }

    /// A link followed in a tip's window. True when it was dealt with here.
    pub(super) fn doc_link(&mut self, id: u32, target: &str) -> bool {
        if let Some(name) = target.strip_prefix("ai:explain:") {
            self.ai_explain(name);
            return true;
        }
        if !self.docwins.nav.contains_key(&id) {
            return false;
        }
        match target {
            "doc:back" => self.doc_go(id, -1),
            "doc:forward" => self.doc_go(id, 1),
            "doc:browser" => {
                let n = &self.docwins.nav[&id];
                match n.pages[n.at].url.clone() {
                    Some(u) => self.open_in_browser(&u),
                    None => self.say("This page is the hover itself: its links open in the browser with ◄Browser› once followed"),
                }
            }
            // (Another C library function's summary, in this window.)
            t if t.starts_with("cref:") => {
                let name = t["cref:".len()..].to_string();
                let file = self.windows.iter().rev().find(|w| w.special.is_none() && w.term.is_none() && w.dock.is_none()).and_then(|w| w.ed.doc.path.clone());
                let root = self.shell.explorer.root.clone();
                let (tx, rx) = std::sync::mpsc::channel();
                let n = name.clone();
                std::thread::spawn(move || {
                    let toolchain = file.and_then(|f| turbine_services::dos::toolchain(&f, &root));
                    let _ = tx.send(turbine_services::mandoc::summary_from(&n, &turbine_services::mandoc::sources_for(toolchain)).ok_or_else(|| format!("no reference has {n}")));
                });
                self.docwins.loading = Some((id, t.to_string(), rx));
                self.say(format!("Looking up {name}…"));
            }
            t if t.starts_with("http://") || t.starts_with("https://") => {
                let (page, frag) = t.split_once('#').map(|(p, f)| (p, Some(f))).unwrap_or((t, None));
                // (A part of the page shown: there, without fetching it again.)
                let here = self.docwins.nav.get(&id).and_then(|n| n.pages[n.at].url.clone());
                if let (Some(h), Some(f)) = (&here, frag) {
                    if h.split('#').next() == Some(page) {
                        if let Some(p) = self.preview.previews.get_mut(&id) {
                            p.jump = Some(format!("#{f}"));
                            p.asked = None;
                        }
                        return true;
                    }
                }
                let (tx, rx) = std::sync::mpsc::channel();
                let u = t.to_string();
                std::thread::spawn(move || {
                    let _ = tx.send(turbine_services::guides::page_markdown(&u));
                });
                self.docwins.loading = Some((id, t.to_string(), rx));
                self.say(format!("Loading {t}…"));
            }
            _ => return false,
        }
        true
    }

    pub(super) fn open_in_browser(&mut self, url: &str) {
        let r = std::process::Command::new("xdg-open").arg(url).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
        self.say(match r {
            Ok(_) => format!("Opening {url}"),
            Err(e) => format!("Can't open {url}: {e}"),
        });
    }

    /// Each tick: a page fetched for a window shown in it; closed windows' pages go.
    pub(super) fn doc_tick(&mut self) {
        let ids: HashSet<u32> = self.windows.iter().map(|w| w.win.id).collect();
        self.docwins.nav.retain(|id, _| ids.contains(id));
        let Some((_, _, rx)) = &self.docwins.loading else { return };
        let Ok(r) = rx.try_recv() else { return };
        let (id, url, _) = self.docwins.loading.take().unwrap();
        if !self.docwins.nav.contains_key(&id) {
            return;
        }
        match r {
            Ok(md) if !md.trim().is_empty() => {
                self.doc_remember(id);
                // (A function's summary: titled by its name; Browser opens
                // the reference page it came from.)
                let (title, page_url) = match url.strip_prefix("cref:") {
                    Some(name) => (name.to_string(), md.rsplit("](").next().and_then(|r| r.split(')').next()).filter(|u| u.starts_with("http")).map(str::to_string)),
                    None => (page_title(&md, &url), Some(url.clone())),
                };
                let n = self.docwins.nav.get_mut(&id).unwrap();
                n.pages.truncate(n.at + 1);
                n.pages.push(DocPage { title, url: page_url, md, line: 0 });
                n.at += 1;
                let jump = url.split_once('#').filter(|_| !url.starts_with("cref:")).map(|(_, f)| format!("#{f}")).unwrap_or_else(|| "@0".into());
                self.doc_show(id, Some(jump));
                self.message = None;
            }
            Ok(_) => self.say(format!("{url} has nothing to show here: ◄Browser› opens it in the browser")),
            Err(e) => self.say(format!("Can't show {url} here ({e})")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_titles() {
        assert_eq!(hover_title("```rust\nstd::path\n```\n\n```rust\npub struct PathBuf {\n    inner: OsString,\n}\n```\nAn owned path."), "PathBuf");
        assert_eq!(hover_title("```rust\npub fn list_dir(dir: &Path) -> Vec<Entry>\n```"), "list_dir");
        assert_eq!(hover_title("```python\ndef go(x)\n```"), "go");
        assert_eq!(hover_title("Just words"), "Just words");
        assert_eq!(page_title("# struct PathBuf\n\ntext", "https://x/y/struct.PathBuf.html"), "struct PathBuf");
        assert_eq!(page_title("text", "https://x/y/struct.PathBuf.html#method.push"), "struct.PathBuf.html");
    }
}
