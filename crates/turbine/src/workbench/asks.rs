//! Questions the UI thread doesn't wait for: a worker thread of its own
//! answers them (keeping each language's grammar and queries loaded), and
//! the answers are taken on ticks. Whether a line opens a block (smart
//! indent after Enter), a language's closing words, and its snippets.

use super::*;
use std::sync::mpsc::{Receiver, Sender, channel};
use turbine_services::lsp::CompletionItem;

pub(super) enum Ask {
    /// Does `line` open a block (its text then `line_text`)?
    Indent { win: u32, lang: String, text: String, line: usize, line_text: String },
    /// A language's closing words and snippets.
    Language { lang: String, root: PathBuf },
    /// A hover's Markdown, rendered (its code parsed for colour).
    Tip { anchor: Rect, md: String, width: usize, lang: Option<String> },
}

pub(super) enum Answer {
    Indent { win: u32, line: usize, line_text: String, opens: bool },
    Language { lang: String, outdent: Vec<String>, snippets: Vec<CompletionItem> },
    Tip { anchor: Rect, rendered: crate::markdown::Rendered, md: String },
}

pub(super) struct Asker {
    tx: Sender<Ask>,
    rx: Receiver<Answer>,
    pub pending: usize,
}

impl Default for Asker {
    fn default() -> Self {
        let (tx, asks) = channel::<Ask>();
        let (done, rx) = channel();
        let _ = std::thread::Builder::new().name("turbine-asks".into()).spawn(move || {
            while let Ok(a) = asks.recv() {
                let answer = match a {
                    Ask::Indent { win, lang, text, line, line_text } => {
                        let opens = turbine_syntax::opens_indent(&lang, &text, line, Duration::from_millis(300)) == Some(true);
                        Answer::Indent { win, line, line_text, opens }
                    }
                    Ask::Tip { anchor, md, width, lang } => Answer::Tip { anchor, rendered: super::tooltip::render_tip(&md, width, lang.as_deref()), md },
                    Ask::Language { lang, root } => Answer::Language {
                        outdent: turbine_syntax::outdent_words(&lang),
                        snippets: super::snippets::for_language(&lang, &root),
                        lang,
                    },
                };
                if done.send(answer).is_err() {
                    return;
                }
            }
        });
        Asker { tx, rx, pending: 0 }
    }
}

impl Asker {
    pub fn ask(&mut self, a: Ask) {
        if self.tx.send(a).is_ok() {
            self.pending += 1;
        }
    }

    pub fn answers(&mut self) -> Vec<Answer> {
        let v: Vec<Answer> = self.rx.try_iter().collect();
        self.pending = self.pending.saturating_sub(v.len());
        v
    }
}

impl Workbench {
    /// Send what the editors want to know; take what's been answered.
    pub(super) fn poll_asks(&mut self) {
        // (Enter after a line the quick rules didn't indent after: ask the
        // language, which may.)
        for i in 0..self.windows.len() {
            let Some(line) = self.windows[i].ed.asked_indent.take() else { continue };
            let w = &self.windows[i];
            let Some(lang) = w.lang.clone() else { continue };
            let ask = Ask::Indent { win: w.win.id, lang, text: w.ed.doc.rope.to_string(), line, line_text: w.ed.doc.line(line) };
            self.asks.ask(ask);
        }
        for a in self.asks.answers() {
            match a {
                Answer::Indent { win, line, line_text, opens } => {
                    let Some(w) = self.windows.iter_mut().find(|w| w.win.id == win) else { continue };
                    let ed = &mut w.ed;
                    // (Only while the lines are as they were asked about.)
                    let now = ed.doc.line(line);
                    if !opens || line + 1 >= ed.doc.len_lines() || now.trim() != line_text.trim() {
                        continue;
                    }
                    // (Its own indent as it is now: it may have moved since.)
                    let opener: String = now.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
                    let next = ed.doc.line(line + 1);
                    let has: String = next.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
                    if has.chars().count() > opener.chars().count() {
                        continue;
                    }
                    let unit = ed.indent_unit();
                    let want = format!("{opener}{unit}");
                    let at = ed.doc.rope.line_to_char(line + 1);
                    let (n_has, n_want) = (has.chars().count(), want.chars().count());
                    let c = ed.cursor;
                    ed.doc.replace(at, at + n_has, &want, c);
                    if c >= at + n_has {
                        ed.cursor = c + n_want - n_has;
                    } else if c > at {
                        ed.cursor = at + n_want;
                    }
                }
                Answer::Tip { anchor, rendered, md } => self.tip_rendered(anchor, rendered, md),
                Answer::Language { lang, outdent, snippets } => {
                    for w in self.windows.iter_mut().filter(|w| w.lang.as_deref() == Some(lang.as_str())) {
                        w.ed.outdent_words = outdent.clone();
                    }
                    self.snippet_cache.insert(lang, snippets);
                }
            }
        }
    }

    /// A language's snippets and closing words, asked for once it's seen
    /// (again after your snippets change).
    pub(super) fn learn_language(&mut self, lang: &str) {
        if self.snippet_cache.contains_key(lang) {
            if let Some(words) = self.windows.iter().find(|w| w.lang.as_deref() == Some(lang) && !w.ed.outdent_words.is_empty()).map(|w| w.ed.outdent_words.clone()) {
                for w in self.windows.iter_mut().filter(|w| w.lang.as_deref() == Some(lang)) {
                    w.ed.outdent_words = words.clone();
                }
            }
            return;
        }
        // (Asked for once: an empty list until it's answered.)
        self.snippet_cache.insert(lang.to_string(), Vec::new());
        let root = self.shell.explorer.root.clone();
        self.asks.ask(Ask::Language { lang: lang.to_string(), root });
    }
}
