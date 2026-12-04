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
/// Inlaid text: per line, (byte, text) drawn there (a table's borders and
/// padding).
pub(super) type Inlays = std::collections::BTreeMap<usize, Vec<(usize, String)>>;

pub(super) fn present(doc: &Document, cache: &mut CodeCache, width: usize) -> (Vec<Vec<(u32, u32)>>, Vec<Vec<(u32, u32, u8)>>, Inlays) {
    let n = doc.len_lines();
    let mut conceal = vec![Vec::new(); n];
    let mut spans = vec![Vec::new(); n];
    let mut inlays = Inlays::new();
    // (Tables: runs of | lines.)
    let mut tables: Vec<Vec<usize>> = Vec::new();
    let mut last_row: Option<usize> = None;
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
        if t.starts_with('|') && t[1..].contains('|') {
            match (tables.last_mut(), last_row) {
                (Some(run), Some(prev)) if prev + 1 == l => run.push(l),
                _ => tables.push(vec![l]),
            }
            last_row = Some(l);
        }
    }
    for run in tables {
        table(doc, &run, &mut conceal, &mut spans, &mut inlays, width);
    }
    // (A block still streaming in: coloured as far as it goes.)
    if let Some((lang, from)) = block {
        close_block(from, n, &lang, &mut spans);
    }
    (conceal, spans, inlays)
}

/// A row's cells: each one's content (trimmed) as a byte range.
fn cells(line: &str) -> Vec<(usize, usize)> {
    let mut pipes: Vec<usize> = line.char_indices().filter(|(_, c)| *c == '|').map(|(i, _)| i).collect();
    // (A row may leave off its last |.)
    if line[pipes.last().map_or(0, |p| p + 1)..].trim().is_empty() {
    } else {
        pipes.push(line.len());
    }
    pipes
        .windows(2)
        .map(|w| {
            let (a, b) = (w[0] + 1, w[1]);
            let inner = &line[a..b];
            let s = a + (inner.len() - inner.trim_start().len());
            let e = (b - (inner.len() - inner.trim_end().len())).max(s);
            (s, e)
        })
        .collect()
}

/// A |---|:--:| row.
fn rule_row(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) && t.contains('-')
}

/// A table drawn with its columns lined up: the |s hidden, box lines and
/// each cell's padding inlaid, the header row bright.
fn table(doc: &Document, run: &[usize], conceal: &mut [Vec<(u32, u32)>], spans: &mut [Vec<(u32, u32, u8)>], inlays: &mut Inlays, width: usize) {
    let lines: Vec<String> = run.iter().map(|l| doc.line(*l).trim_end_matches('\n').to_string()).collect();
    // (A cell's width as shown: its markup hidden.)
    let shown = |l: usize, a: usize, b: usize| -> usize {
        let hidden: usize = conceal[l].iter().map(|(x, y)| ((*y as usize).min(b)).saturating_sub((*x as usize).max(a))).sum();
        str_width(&doc.line(l)[a..b]).saturating_sub(hidden)
    };
    // (Each row's cells and their widths, before the markup's hiding changes.)
    let rows: Vec<Vec<(usize, usize, usize)>> = lines.iter().enumerate().map(|(k, line)| cells(line).into_iter().map(|(a, b)| (a, b, shown(run[k], a, b))).collect()).collect();
    let mut widths: Vec<usize> = Vec::new();
    for (k, line) in lines.iter().enumerate() {
        if rule_row(line) {
            continue;
        }
        for (c, (_, _, w)) in rows[k].iter().copied().enumerate() {
            if widths.len() <= c {
                widths.push(0);
            }
            widths[c] = widths[c].max(w);
        }
    }
    // (Wider than the pane: the widest columns give way, their long cells cut with …)
    let total = |w: &[usize]| w.iter().sum::<usize>() + 3 * w.len() + 1;
    while width > 0 && total(&widths) > width && widths.iter().any(|w| *w > 3) {
        if let Some(m) = widths.iter_mut().max_by_key(|w| **w) {
            *m -= 1;
        }
    }
    let header = run.len() > 1 && rule_row(&lines[1]);
    for (k, line) in lines.iter().enumerate() {
        let l = run[k];
        // (The rule under the header: a line across, ├──┼──┤.)
        if rule_row(line) {
            conceal[l] = vec![(0, line.len() as u32)];
            let parts: Vec<String> = widths.iter().map(|w| "─".repeat(w + 2)).collect();
            inlays.insert(l, vec![(0, format!("├{}┤", parts.join("┼")))]);
            continue;
        }
        let cs = &rows[k];
        let mut at: Vec<(usize, String)> = Vec::new();
        let mut prev_end = 0usize;
        for (c, (a, b, w)) in cs.iter().enumerate() {
            // (The | and blanks before it, and those after the last cell.)
            conceal[l].push((prev_end as u32, *a as u32));
            let col = widths.get(c).copied().unwrap_or(0);
            at.push((*a, if c == 0 { "│ ".to_string() } else { " │ ".to_string() }));
            if *w > col {
                // (Too long: what fits, then …; the rest hidden.)
                let text = &line[*a..*b];
                let mut shown_w = 0;
                let mut cut = *b;
                for (i, ch) in text.char_indices() {
                    let at_byte = *a + i;
                    if conceal[l].iter().any(|(x, y)| (*x as usize) <= at_byte && at_byte < *y as usize) {
                        continue;
                    }
                    let cw = str_width(ch.encode_utf8(&mut [0; 4]));
                    if shown_w + cw > col.saturating_sub(1) {
                        cut = at_byte;
                        break;
                    }
                    shown_w += cw;
                }
                conceal[l].push((cut as u32, *b as u32));
                at.push((cut, format!("…{}", " ".repeat(col.saturating_sub(shown_w + 1)))));
            } else {
                at.push((*b, " ".repeat(col - w)));
            }
            if header && k == 0 && b > a {
                spans[l].push((*a as u32, *b as u32, kind("keyword")));
            }
            prev_end = *b;
        }
        conceal[l].push((prev_end as u32, line.len() as u32));
        // (Columns a row hasn't: blank cells.)
        let mut tail = String::new();
        for w in widths.iter().skip(cs.len()) {
            tail.push_str(&format!(" │ {}", " ".repeat(*w)));
        }
        at.push((line.len(), format!("{tail} │")));
        // (Two at one place - an empty cell - as one.)
        let mut merged: Vec<(usize, String)> = Vec::new();
        for (b, t) in at {
            match merged.last_mut() {
                Some((pb, pt)) if *pb == b => pt.push_str(&t),
                _ => merged.push((b, t)),
            }
        }
        conceal[l].sort();
        conceal[l].retain(|(a, b)| b > a);
        inlays.insert(l, merged);
    }
}

/// A line's inline code (`x`), bold (**x**) and italic (*x*): markers
/// hidden, the words coloured.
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
        // (Italic, *x*: the * against a word on its inner side only, so
        // 2 * 3 and a*b*c stay as they are.)
        if b[i] == b'*' && b.get(i + 1).is_some_and(|c| !c.is_ascii_whitespace() && *c != b'*') && (i == 0 || !b[i - 1].is_ascii_alphanumeric()) {
            let close = (i + 2..b.len()).find(|&e| b[e] == b'*' && !b[e - 1].is_ascii_whitespace() && b.get(e + 1).is_none_or(|c| !c.is_ascii_alphanumeric() && *c != b'*'));
            if let Some(e) = close {
                conceal.push((i as u32, (i + 1) as u32));
                conceal.push((e as u32, (e + 1) as u32));
                spans.push(((i + 1) as u32, e as u32, kind("comment")));
                i = e + 1;
                continue;
            }
        }
        i += line[i..].chars().next().map_or(1, char::len_utf8);
    }
}

impl Workbench {
    /// The chat's pane changed width: its tables laid out again.
    pub(super) fn chat_present_tick(&mut self) {
        let Some(w) = self.windows.iter().find(|w| w.special == Some("chat")) else { return };
        let width = (w.ed.area().w.max(0) as usize).saturating_sub(1);
        if width != self.chat_present_w && w.ed.doc.rope.len_chars() > 0 {
            self.chat_present();
        }
    }

    /// The chat drawn as a page (after its log changed).
    pub(super) fn chat_present(&mut self) {
        let Some(w) = self.windows.iter_mut().find(|w| w.special == Some("chat")) else { return };
        // (Tables fit the pane: laid out for its width, again when it changes.)
        let width = (w.ed.area().w.max(0) as usize).saturating_sub(1);
        self.chat_present_w = width;
        let (conceal, spans, inlays) = present(&w.ed.doc, &mut self.chat_code, width);
        w.ed.conceal = conceal;
        w.ed.inlays = inlays;
        w.ed.inlays_version = w.ed.doc.version;
        w.ed.semantic = spans;
        w.ed.semantic_version = w.ed.doc.version;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_line_up_and_fit() {
        let doc = Document::from_str("| a | bb |\n|---|---|\n| ccc | d |\n");
        let (conceal, spans, inlays) = present(&doc, &mut CodeCache::default(), 80);
        assert_eq!(inlays[&1], vec![(0, "├─────┼────┤".to_string())], "the rule under the header");
        assert_eq!(conceal[1], vec![(0, 9)]);
        // (Each row: │ cells padded to the widest │.)
        let row = |l: usize| -> String {
            let line = doc.line(l).trim_end_matches('\n').to_string();
            let mut out = String::new();
            for (i, ch) in line.char_indices() {
                for (b, t) in inlays[&l].iter().filter(|(b, _)| *b == i) {
                    let _ = b;
                    out.push_str(t);
                }
                if !conceal[l].iter().any(|(x, y)| (*x as usize) <= i && i < *y as usize) {
                    out.push(ch);
                }
            }
            for (_, t) in inlays[&l].iter().filter(|(b, _)| *b == line.len()) {
                out.push_str(t);
            }
            out
        };
        assert_eq!(row(0), "│ a   │ bb │");
        assert_eq!(row(2), "│ ccc │ d  │");
        assert!(spans[0].iter().any(|s| s.2 == kind("keyword")), "the header bright");
        // (Too wide for the pane: the widest column gives way, cut with …)
        let doc = Document::from_str("| x | a long cell of words |\n");
        let (_, _, inlays) = present(&doc, &mut CodeCache::default(), 16);
        assert!(inlays[&0].iter().any(|(_, t)| t.starts_with('…')), "{:?}", inlays[&0]);
    }

    #[test]
    fn italics_hide_their_stars_but_not_maths() {
        let mut c = Vec::new();
        let mut sp = Vec::new();
        inline("*(Sent when it finishes)*", &mut c, &mut sp);
        assert_eq!(c, vec![(0, 1), (24, 25)]);
        for t in ["2 * 3 * 4", "a*b*c", "x = *p;"] {
            let mut c = Vec::new();
            inline(t, &mut c, &mut Vec::new());
            assert!(c.is_empty(), "{t}: {c:?}");
        }
    }

    #[test]
    fn markup_hides_and_code_is_coloured() {
        let doc = Document::from_str("## Claude\n\nIt **undoes** `kb_install`.\n\n```c\nstatic void f(void) {}\n```\n");
        let (conceal, spans, _) = present(&doc, &mut CodeCache::default(), 80);
        assert_eq!(conceal[0], vec![(0, 3)], "the heading's ##");
        assert_eq!(conceal[2], vec![(3, 5), (11, 13), (14, 15), (25, 26)], "** and backticks");
        assert!(spans[2].contains(&(15, 25, kind("string"))) && spans[2].contains(&(5, 11, kind("type"))));
        assert_eq!(conceal[4], vec![(0, 3)], "the fence's backticks");
        assert!(spans[5].iter().any(|s| s.2 == kind("keyword") || s.2 == kind("type")), "C's colours: {:?}", spans[5]);
        assert_eq!(conceal[6], vec![(0, 3)]);
    }
}
