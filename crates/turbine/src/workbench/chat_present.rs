//! The AI chat shown as a page, not as Markdown source: its markup hidden
//! (headings' #s, `**`, inline code's backticks, code fences) and its code
//! blocks in their language's colours. The log keeps its Markdown (copied,
//! saved, read back as it was): this is only how it's drawn - the editor's
//! concealed bytes and its first-choice spans.

use super::*;
use turbine_ui::theme::SYNTAX_KINDS;

fn kind(name: &str) -> u8 {
    SYNTAX_KINDS.iter().position(|k| *k == name).unwrap_or(0) as u8
}

/// A code block's colours, kept while its text stays the same (the chat is
/// drawn again for every word streamed in).
#[derive(Default)]
pub(super) struct CodeCache {
    blocks: HashMap<(String, String), Vec<Vec<(u32, u32, u8)>>>,
}

impl CodeCache {
    fn spans(&mut self, lang: &str, text: &str) -> Vec<Vec<(u32, u32, u8)>> {
        let key = (lang.to_string(), text.to_string());
        if let Some(s) = self.blocks.get(&key) {
            return s.clone();
        }
        let name = turbine_syntax::detect(Some(Path::new(&format!("x.{lang}"))), "").or_else(|| (!lang.is_empty()).then(|| lang.to_string()));
        let s = name.and_then(|l| turbine_syntax::highlight(&l, text, Duration::from_millis(200))).unwrap_or_default();
        if self.blocks.len() > 200 {
            self.blocks.clear();
        }
        self.blocks.insert(key, s.clone());
        s
    }
}

/// The page's look for a chat log: per line, its hidden bytes and spans.
pub(super) fn present(doc: &Document, cache: &mut CodeCache) -> (Vec<Vec<(u32, u32)>>, Vec<Vec<(u32, u32, u8)>>) {
    let n = doc.len_lines();
    let mut conceal = vec![Vec::new(); n];
    let mut spans = vec![Vec::new(); n];
    // (The code block open: its language and first line.)
    let mut block: Option<(String, usize)> = None;
    let mut close_block = |from: usize, to: usize, lang: &str, spans: &mut Vec<Vec<(u32, u32, u8)>>| {
        let text: String = (from..to).map(|l| doc.line(l).to_string() + "\n").collect();
        for (k, s) in cache.spans(lang, &text).into_iter().enumerate() {
            if let Some(line) = spans.get_mut(from + k) {
                *line = s;
            }
        }
    };
    for l in 0..n {
        let line = doc.line(l);
        let line = line.trim_end_matches('\n');
        let lead = line.len() - line.trim_start().len();
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("```") {
            match block.take() {
                Some((lang, from)) => close_block(from, l, &lang, &mut spans),
                None => block = Some((rest.trim().to_string(), l + 1)),
            }
            // (The fence's backticks hidden; its language a dim label.)
            conceal[l].push((lead as u32, (lead + 3) as u32));
            if !rest.trim().is_empty() {
                spans[l].push(((lead + 3) as u32, line.len() as u32, kind("comment")));
            }
            continue;
        }
        if block.is_some() {
            continue;
        }
        // (Steps, their text and thinking: as they are.)
        if t.starts_with("▶ ") || line.starts_with(super::cli_run::STEP_TEXT) || line.starts_with("   → ") || t.starts_with("> ") || t == ">" {
            continue;
        }
        // A heading: its #s hidden, the words bright.
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            conceal[l].push((lead as u32, (lead + hashes + 1) as u32));
            spans[l].push(((lead + hashes + 1) as u32, line.len() as u32, kind("keyword")));
            continue;
        }
        inline(line, &mut conceal[l], &mut spans[l]);
    }
    // (A block still streaming in: coloured as far as it goes.)
    if let Some((lang, from)) = block {
        close_block(from, n, &lang, &mut spans);
    }
    (conceal, spans)
}

/// A line's inline code (`x`) and bold (**x**): markers hidden, the words
/// coloured.
fn inline(line: &str, conceal: &mut Vec<(u32, u32)>, spans: &mut Vec<(u32, u32, u8)>) {
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'`' {
            if let Some(e) = line[i + 1..].find('`').map(|e| e + i + 1).filter(|e| *e > i + 1) {
                conceal.push((i as u32, (i + 1) as u32));
                conceal.push((e as u32, (e + 1) as u32));
                spans.push(((i + 1) as u32, e as u32, kind("string")));
                i = e + 1;
                continue;
            }
        }
        if line[i..].starts_with("**") {
            if let Some(e) = line[i + 2..].find("**").map(|e| e + i + 2).filter(|e| *e > i + 2) {
                conceal.push((i as u32, (i + 2) as u32));
                conceal.push((e as u32, (e + 2) as u32));
                spans.push(((i + 2) as u32, e as u32, kind("type")));
                i = e + 2;
                continue;
            }
        }
        i += line[i..].chars().next().map_or(1, char::len_utf8);
    }
}

impl Workbench {
    /// The chat drawn as a page (after its log changed).
    pub(super) fn chat_present(&mut self) {
        let Some(w) = self.windows.iter_mut().find(|w| w.special == Some("chat")) else { return };
        let (conceal, spans) = present(&w.ed.doc, &mut self.chat_code);
        w.ed.conceal = conceal;
        w.ed.semantic = spans;
        w.ed.semantic_version = w.ed.doc.version;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_hides_and_code_is_coloured() {
        let doc = Document::from_str("## Claude\n\nIt **undoes** `kb_install`.\n\n```c\nstatic void f(void) {}\n```\n");
        let (conceal, spans) = present(&doc, &mut CodeCache::default());
        assert_eq!(conceal[0], vec![(0, 3)], "the heading's ##");
        assert_eq!(conceal[2], vec![(3, 5), (11, 13), (14, 15), (25, 26)], "** and backticks");
        assert!(spans[2].contains(&(15, 25, kind("string"))) && spans[2].contains(&(5, 11, kind("type"))));
        assert_eq!(conceal[4], vec![(0, 3)], "the fence's backticks");
        assert!(spans[5].iter().any(|s| s.2 == kind("keyword") || s.2 == kind("type")), "C's colours: {:?}", spans[5]);
        assert_eq!(conceal[6], vec![(0, 3)]);
    }
}
