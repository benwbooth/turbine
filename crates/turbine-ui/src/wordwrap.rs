//! Smart word wrap for any text drawn in a box (tooltips, dialogs, lists):
//! rows break after blanks (and after - or /), a word too long for a row is
//! split, blanks at a row's end hang off it, and later rows line up under
//! the line's indent and its list marker ("- ", "1. ", "> ").

use turbine_text::unicode::str_width;

/// The rows of one line wrapped at `width` columns: each row's first byte
/// and the columns it's indented by.
pub fn rows(text: &str, width: usize) -> Vec<(usize, usize)> {
    let w = width.max(4);
    let mut rows = vec![(0usize, 0usize)];
    if str_width(text) <= w {
        return rows;
    }
    // (Later rows' indent: the leading blanks, and a list marker's width.)
    let lead: usize = text.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum();
    let rest = text.trim_start_matches([' ', '\t']);
    let marker = ["- ", "* ", "+ ", "> ", "• "].iter().find(|m| rest.starts_with(**m)).map(|m| str_width(m)).or_else(|| {
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        (digits > 0 && rest[digits..].starts_with(". ")).then_some(digits + 2)
    });
    let indent = (lead + marker.unwrap_or(0)).min(w / 2);
    let mut col = 0usize; // (columns into the line)
    let mut start_col = 0usize;
    let mut room = w;
    // (A place to break: its byte and column.)
    let mut brk: Option<(usize, usize)> = None;
    for (i, ch) in text.char_indices() {
        let cw = str_width(ch.encode_utf8(&mut [0; 4]));
        let blank = ch == ' ' || ch == '\t';
        if col + cw > start_col + room && col > start_col && !blank {
            let (b, c) = brk.filter(|(_, c)| *c > start_col).unwrap_or((i, col));
            rows.push((b, indent));
            start_col = c;
            room = w - indent;
            brk = None;
        }
        col += cw;
        if blank || ch == '-' || ch == '/' {
            brk = Some((i + ch.len_utf8(), col));
        }
    }
    rows
}

/// A line wrapped: its rows' text, indented, blanks at their ends dropped.
pub fn wrap_line(text: &str, width: usize) -> Vec<String> {
    let r = rows(text, width);
    r.iter()
        .enumerate()
        .map(|(k, (start, indent))| {
            let end = r.get(k + 1).map_or(text.len(), |n| n.0);
            let part = &text[*start..end];
            let part = if k + 1 < r.len() { part.trim_end() } else { part };
            format!("{}{}", " ".repeat(*indent), if k > 0 { part.trim_start() } else { part })
        })
        .collect()
}

/// Text of several lines wrapped, joined with \n.
pub fn wrap(text: &str, width: usize) -> String {
    text.lines().flat_map(|l| wrap_line(l, width)).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaks_between_words() {
        assert_eq!(wrap_line("the quick brown fox jumps over", 12), vec!["the quick", "brown fox", "jumps over"]);
    }

    #[test]
    fn splits_a_word_too_long() {
        assert_eq!(wrap_line("abcdefghijkl", 5), vec!["abcde", "fghij", "kl"]);
    }

    #[test]
    fn hangs_under_a_list_marker() {
        assert_eq!(wrap_line("- one two three four", 10), vec!["- one two", "  three", "  four"]);
    }

    #[test]
    fn breaks_after_slashes_in_paths() {
        assert_eq!(wrap_line("/home/ben/src/turbine/crates", 14), vec!["/home/ben/src/", "turbine/crates"]);
    }
}
