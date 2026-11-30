//! Snippets, as VS Code's and the language servers' (LSP snippet syntax):
//! `$1`, `${1:default}`, `${1|one,two|}`, `$0` (where the cursor ends),
//! nested placeholders, variables (`$TM_FILENAME`, `${TM_SELECTED_TEXT}`,
//! `$CURRENT_YEAR`…), and `\$ \} \\` escapes. Inserted, the first stop is
//! selected; Tab and Shift+Tab go from stop to stop; a stop that appears
//! more than once gets a cursor in each place, so they're typed together;
//! Esc, or going outside the stop, ends it.

use super::*;

/// A parsed snippet: its text, and its stops (number, char ranges in the
/// text), in the order they appear.
#[derive(Clone, Debug, PartialEq)]
pub struct Snippet {
    pub text: String,
    pub stops: Vec<(u32, usize, usize)>,
}

/// Values for a snippet's variables (VS Code's names); None: the
/// variable's default.
pub type Vars<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Parse snippet syntax.
pub fn parse(src: &str, vars: Vars) -> Snippet {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Snippet { text: String::new(), stops: Vec::new() };
    let mut i = 0;
    parse_into(&chars, &mut i, &mut out, vars, false);
    fill_mirrors(&mut out);
    out
}

/// A stop repeated bare (`$1` after `${1:name}`) shows the same text.
fn fill_mirrors(s: &mut Snippet) {
    loop {
        let found = s.stops.iter().enumerate().find_map(|(k, &(n, a, b))| {
            if a != b {
                return None;
            }
            let src = s.stops.iter().find(|&&(m, x, y)| m == n && y > x)?;
            Some((k, s.text.chars().skip(src.1).take(src.2 - src.1).collect::<String>()))
        });
        let Some((k, fill)) = found else { return };
        let at = s.stops[k].1;
        let n = fill.chars().count();
        let byte = s.text.char_indices().nth(at).map_or(s.text.len(), |(i, _)| i);
        s.text.insert_str(byte, &fill);
        for (j, st) in s.stops.iter_mut().enumerate() {
            if j == k {
                st.2 += n;
            } else {
                if st.1 >= at && !(st.1 == at && st.2 > at && j < k) {
                    st.1 += n;
                }
                if st.2 >= at && !(j < k && st.2 == at && st.1 < at) {
                    st.2 += n;
                }
            }
        }
    }
}

fn len(s: &str) -> usize {
    s.chars().count()
}

/// Parse until the end, or (nested) until an unescaped `}`.
fn parse_into(c: &[char], i: &mut usize, out: &mut Snippet, vars: Vars, nested: bool) {
    while *i < c.len() {
        let ch = c[*i];
        if ch == '\\' && *i + 1 < c.len() && matches!(c[*i + 1], '$' | '}' | '\\' | ',' | '|') {
            out.text.push(c[*i + 1]);
            *i += 2;
            continue;
        }
        if ch == '}' && nested {
            return;
        }
        if ch != '$' || *i + 1 >= c.len() {
            out.text.push(ch);
            *i += 1;
            continue;
        }
        let next = c[*i + 1];
        // $1
        if next.is_ascii_digit() {
            let mut j = *i + 1;
            while j < c.len() && c[j].is_ascii_digit() {
                j += 1;
            }
            let n: u32 = c[*i + 1..j].iter().collect::<String>().parse().unwrap_or(0);
            let at = len(&out.text);
            out.stops.push((n, at, at));
            *i = j;
            continue;
        }
        // $VAR
        if next.is_ascii_alphabetic() || next == '_' {
            let mut j = *i + 1;
            while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '_') {
                j += 1;
            }
            let name: String = c[*i + 1..j].iter().collect();
            out.text.push_str(&vars(&name).unwrap_or_default());
            *i = j;
            continue;
        }
        if next != '{' {
            out.text.push(ch);
            *i += 1;
            continue;
        }
        // ${…}
        let mut j = *i + 2;
        let start_name = j;
        while j < c.len() && (c[j].is_ascii_alphanumeric() || c[j] == '_') {
            j += 1;
        }
        let name: String = c[start_name..j].iter().collect();
        let numbered = !name.is_empty() && name.chars().all(|x| x.is_ascii_digit());
        let n: u32 = if numbered { name.parse().unwrap_or(0) } else { 0 };
        match c.get(j) {
            Some('}') => {
                if numbered {
                    let at = len(&out.text);
                    out.stops.push((n, at, at));
                } else {
                    out.text.push_str(&vars(&name).unwrap_or_default());
                }
                *i = j + 1;
            }
            Some(':') => {
                *i = j + 1;
                let at = len(&out.text);
                let before = out.stops.len();
                if numbered {
                    parse_into(c, i, out, vars, true);
                    let end = len(&out.text);
                    out.stops.insert(before, (n, at, end));
                } else {
                    // (A variable with a default: the value, else the default.)
                    let mut inner = Snippet { text: String::new(), stops: Vec::new() };
                    parse_into(c, i, &mut inner, vars, true);
                    match vars(&name) {
                        Some(v) if !v.is_empty() => out.text.push_str(&v),
                        _ => {
                            for (k, a, b) in inner.stops {
                                out.stops.push((k, a + at, b + at));
                            }
                            out.text.push_str(&inner.text);
                        }
                    }
                }
                *i += 1; // the closing }
            }
            Some('|') if numbered => {
                // A choice: the first one.
                let mut k = j + 1;
                let mut choice = String::new();
                while k < c.len() && c[k] != ',' && c[k] != '|' {
                    if c[k] == '\\' && k + 1 < c.len() {
                        k += 1;
                    }
                    choice.push(c[k]);
                    k += 1;
                }
                while k < c.len() && c[k] != '}' {
                    k += 1;
                }
                let at = len(&out.text);
                out.text.push_str(&choice);
                out.stops.push((n, at, at + len(&choice)));
                *i = k + 1;
            }
            _ => {
                out.text.push(ch);
                *i += 1;
            }
        }
    }
}

/// A snippet being filled in: its stops in the document (number, ranges),
/// in Tab order ($0 last), and which one is current.
#[derive(Clone, Debug)]
pub struct SnippetSession {
    stops: Vec<(u32, Vec<(usize, usize)>)>,
    current: usize,
    /// The document's length when the current stop was selected (what's
    /// typed in it since moves the later stops).
    len_at: usize,
}

impl EditorView {
    /// Put a snippet in place of `from..to` and select its first stop.
    pub fn insert_snippet(&mut self, from: usize, to: usize, snippet: &Snippet) {
        self.cursors.clear();
        self.doc.break_undo_group();
        // (Each line after the first indented as the line it goes into.)
        let line = self.doc.rope.char_to_line(from);
        let indent: String = self.doc.line(line).chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let mut text = String::new();
        let mut shift: Vec<(usize, usize)> = Vec::new(); // (at char in snippet, chars added before it)
        let mut added = 0;
        for (k, ch) in snippet.text.chars().enumerate() {
            text.push(ch);
            if ch == '\n' && !indent.is_empty() {
                text.push_str(&indent);
                added += indent.chars().count();
                shift.push((k + 1, added));
            }
        }
        let moved = |p: usize| p + shift.iter().rev().find(|(at, _)| *at <= p).map_or(0, |s| s.1);
        self.doc.replace(from, to, &text, self.cursor);
        self.doc.break_undo_group();
        let mut by: Vec<(u32, Vec<(usize, usize)>)> = Vec::new();
        for &(n, a, b) in &snippet.stops {
            let r = (from + moved(a), from + moved(b));
            match by.iter_mut().find(|s| s.0 == n) {
                Some(s) => s.1.push(r),
                None => by.push((n, vec![r])),
            }
        }
        by.sort_by_key(|s| if s.0 == 0 { u32::MAX } else { s.0 });
        let end = from + text.chars().count();
        if by.is_empty() {
            self.cursor = end;
            self.anchor = None;
            self.snippet = None;
            return;
        }
        // (No $0: the snippet's end is where the cursor goes last.)
        if by.last().is_none_or(|s| s.0 != 0) {
            by.push((0, vec![(end, end)]));
        }
        self.snippet = Some(SnippetSession { stops: by, current: 0, len_at: self.doc.rope.len_chars() });
        self.select_stop();
    }

    /// The current stop selected (a cursor in each of its places).
    fn select_stop(&mut self) {
        let Some(s) = &mut self.snippet else { return };
        s.len_at = self.doc.rope.len_chars();
        let (n, ranges) = s.stops[s.current].clone();
        let last = n == 0;
        let (a, b) = ranges[0];
        self.anchor = (a != b).then_some(a);
        self.cursor = b;
        self.cursors = ranges[1..].iter().map(|&(a, b)| (b, (a != b).then_some(a))).collect();
        self.pref_col = None;
        // ($0: the end; nothing more to fill.)
        if last {
            self.snippet = None;
        }
    }

    /// Tab (or Shift+Tab) in a snippet: the next (previous) stop. True when
    /// a snippet took it.
    pub(super) fn snippet_key(&mut self, ev: &KeyEvent) -> bool {
        let Some(s) = &self.snippet else { return false };
        let m = ev.mods;
        let back = match ev.key {
            Key::Tab if !m.ctrl && !m.alt && !m.shift => false,
            Key::BackTab => true,
            Key::Tab if m.shift && !m.ctrl && !m.alt => true,
            Key::Esc => {
                self.snippet = None;
                self.cursors.clear();
                return true;
            }
            _ => return false,
        };
        // (Gone outside the stop: the snippet's over; Tab is Tab again.)
        let (_, ranges) = &s.stops[s.current];
        let delta = self.doc.rope.len_chars() as isize - s.len_at as isize;
        let (a, b) = ranges[0];
        let end = (b as isize + delta.max(0)) as usize;
        if self.cursor < a || self.cursor > end.max(b) {
            self.snippet = None;
            return false;
        }
        // What was typed in this stop moves the stops after it (each place
        // of it took the same text).
        let s = self.snippet.as_mut().unwrap();
        let places = s.stops[s.current].1.clone();
        let per = if places.is_empty() { 0 } else { delta / places.len() as isize };
        for stop in s.stops.iter_mut() {
            for r in stop.1.iter_mut() {
                let before = places.iter().filter(|p| p.1 <= r.0 && **p != *r).count() as isize;
                let inside = places.contains(r);
                let shift = before * per;
                r.0 = (r.0 as isize + shift).max(0) as usize;
                r.1 = (r.1 as isize + shift + if inside { per } else { 0 }).max(0) as usize;
            }
        }
        if back {
            if s.current == 0 {
                return true;
            }
            s.current -= 1;
        } else {
            s.current += 1;
            if s.current >= s.stops.len() {
                self.snippet = None;
                return true;
            }
        }
        self.cursors.clear();
        self.select_stop();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{Key, KeyEvent, Mods};

    fn no_vars(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn parses_stops_defaults_choices_variables_and_escapes() {
        let s = parse("for ${1:i} in ${2:0..n} {\n\t$0\n}", &no_vars);
        assert_eq!(s.text, "for i in 0..n {\n\t\n}");
        assert_eq!(s.stops, vec![(1, 4, 5), (2, 9, 13), (0, 17, 17)]);
        let s = parse("${1|let,const|} ${2:${3:x}: T} \\$5 $TM_FILENAME ${UNKNOWN:dflt}", &|v| (v == "TM_FILENAME").then(|| "a.rs".to_string()));
        assert_eq!(s.text, "let x: T $5 a.rs dflt");
        assert_eq!(s.stops, vec![(1, 0, 3), (2, 4, 8), (3, 4, 5)]);
    }

    #[test]
    fn tab_goes_stop_to_stop_and_mirrors_type_together() {
        let mut ed = EditorView::new(Document::from_str("    x\n"));
        ed.cursor = 4;
        let s = parse("fn ${1:name}() -> ${2:T} {\n    let r: $2 = $1;\n    $0\n}", &no_vars);
        ed.insert_snippet(4, 5, &s);
        assert_eq!(ed.selected_text().as_deref(), Some("name"));
        let mut clip = String::new();
        for c in "go".chars() {
            ed.handle_key(&KeyEvent::new(Key::Char(c), Mods::NONE), &mut clip);
        }
        ed.handle_key(&KeyEvent::new(Key::Tab, Mods::NONE), &mut clip);
        assert_eq!(ed.selected_text().as_deref(), Some("T"));
        assert_eq!(ed.all_cursors().len(), 2, "$2 in both places");
        for c in "u8".chars() {
            ed.handle_key(&KeyEvent::new(Key::Char(c), Mods::NONE), &mut clip);
        }
        ed.handle_key(&KeyEvent::new(Key::Tab, Mods::NONE), &mut clip);
        // (Indented as the line it went into.)
        assert_eq!(ed.doc.rope.to_string(), "    fn go() -> u8 {\n        let r: u8 = go;\n        \n    }\n");
        assert!(ed.snippet.is_none(), "at $0 it's done");
        assert_eq!(ed.cursor_line_col(), (2, 8));
    }
}
