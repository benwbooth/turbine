//! BASIC — FreeBASIC, QB64 and QBasic/QuickBASIC — without a grammar:
//! keywords (any case), strings, numbers (&H, &O, &B too), type suffixes,
//! comments (' and REM), metacommands ('$DYNAMIC, $INCLUDE) and the
//! preprocessor (#include, #define); folds for every block (SUB … END SUB,
//! IF … END IF, FOR … NEXT, DO … LOOP, SELECT … END SELECT, TYPE …), and
//! the outline's subs, functions and types.

use crate::{LineSpans, Structure, Symbol, kind_index};

fn k(name: &str) -> u8 {
    kind_index(name).unwrap_or(0)
}

const KEYWORDS: &[&str] = &[
    "abs", "access", "alias", "and", "andalso", "any", "append", "as", "asm", "base", "beep", "binary", "bload", "bsave", "byref", "byval", "call",
    "case", "cast", "chain", "chdir", "circle", "class", "clear", "close", "cls", "color", "common", "const", "constructor", "continue", "cptr",
    "data", "declare", "def", "defint", "deflng", "defsng", "defdbl", "defstr", "delete", "destructor", "dim", "do", "draw", "dynamic", "else",
    "elseif", "end", "enum", "environ", "eqv", "erase", "error", "exit", "explicit", "export", "extends", "extern", "field", "files", "for",
    "function", "get", "gosub", "goto", "if", "imp", "implements", "import", "input", "is", "kill", "let", "lib", "line", "locate", "lock",
    "loop", "lprint", "lset", "mod", "name", "namespace", "new", "next", "not", "on", "open", "operator", "option", "or", "orelse", "out",
    "output", "overload", "override", "paint", "palette", "pascal", "pointer", "poke", "preserve", "preset", "print", "private", "property",
    "protected", "pset", "public", "put", "random", "randomize", "read", "redim", "rem", "reset", "restore", "resume", "return", "rset",
    "run", "scope", "screen", "seek", "select", "shared", "shl", "shr", "sleep", "sound", "static", "stdcall", "step", "stop", "sub", "swap",
    "system", "then", "to", "type", "union", "unlock", "until", "using", "var", "view", "virtual", "wait", "wend", "while", "width", "window",
    "with", "write", "xor", "cdecl", "naked", "abstract", "base", "this", "nothing", "_define", "_title", "_fullscreen", "_limit", "_display",
    "_dest", "_source", "_putimage", "_newimage", "_loadimage", "_freeimage", "_sndplay", "_sndopen", "_sndclose", "_keyhit", "_keydown",
    "_mousex", "_mousey", "_mouseinput", "_mousebutton", "_rgb", "_rgb32", "_rgba", "_rgba32", "_delay", "_autodisplay", "_font",
    "_printstring", "_width", "_height", "_screenexists", "_exit", "_console", "_dontwait", "_unsigned", "_offset", "_mem",
];

const TYPES: &[&str] = &[
    "integer", "long", "single", "double", "string", "byte", "ubyte", "short", "ushort", "uinteger", "ulong", "longint", "ulongint", "boolean",
    "zstring", "wstring", "object", "_byte", "_integer64", "_float", "_bit", "_unsigned",
];

const CONSTANTS: &[&str] = &["true", "false", "null", "__fb_version__", "__file__", "__line__", "__function__"];

/// Built-in functions (the ones with $ are names with their suffix).
const FUNCTIONS: &[&str] = &[
    "asc", "atn", "chr$", "chr", "cint", "clng", "cos", "csng", "cdbl", "csrlin", "date$", "eof", "exp", "fix", "fre", "hex$", "hex", "inkey$",
    "inkey", "inp", "input$", "instr", "int", "lbound", "lcase$", "lcase", "left$", "left", "len", "loc", "lof", "log", "ltrim$", "ltrim",
    "mid$", "mid", "mkdir", "oct$", "peek", "point", "pos", "right$", "right", "rnd", "rtrim$", "rtrim", "sgn", "sin", "space$", "space",
    "spc", "sqr", "str$", "str", "string$", "tab", "tan", "time$", "timer", "trim$", "trim", "ubound", "ucase$", "ucase", "val", "varptr",
    "varseg", "sizeof", "allocate", "deallocate", "callocate", "reallocate", "command$", "command", "shell", "rgb", "rgba", "screenres",
    "screenlock", "screenunlock", "screensync", "multikey", "getmouse", "setmouse", "imagecreate", "imagedestroy",
];

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// One line's colours.
fn line(l: &str) -> LineSpans {
    let b = l.as_bytes();
    let mut out: LineSpans = Vec::new();
    let t = l.trim_start();
    let lead = l.len() - t.len();
    // The preprocessor (FreeBASIC's #include, QB64's $INCLUDE metacommand
    // and $IF too): the directive, then the rest coloured as usual.
    let mut i = lead;
    if t.starts_with('#') || (t.starts_with('$') && t.len() > 1 && t.as_bytes()[1].is_ascii_alphabetic()) {
        let e = lead + 1 + t[1..].bytes().take_while(|c| is_word(*c)).count();
        out.push((lead as u32, e as u32, k("attribute")));
        i = e;
    }
    while i < b.len() {
        let c = b[i];
        // A comment to the line's end: ' (a metacommand in it: '$DYNAMIC).
        if c == b'\'' {
            let kind = if l[i + 1..].trim_start().starts_with('$') { "attribute" } else { "comment" };
            out.push((i as u32, l.trim_end().len() as u32, k(kind)));
            break;
        }
        // FreeBASIC's block comment /' … '/ on one line.
        if c == b'/' && b.get(i + 1) == Some(&b'\'') {
            let e = l[i + 2..].find("'/").map(|p| i + 2 + p + 2).unwrap_or(l.len());
            out.push((i as u32, e as u32, k("comment")));
            i = e;
            continue;
        }
        if c == b'"' {
            let mut j = i + 1;
            while j < b.len() && b[j] != b'"' {
                j += 1;
            }
            let e = (j + 1).min(b.len());
            out.push((i as u32, e as u32, k("string")));
            i = e;
            continue;
        }
        // &H1F, &O17, &B101.
        if c == b'&' && matches!(b.get(i + 1).map(|c| c.to_ascii_uppercase()), Some(b'H' | b'O' | b'B')) && b.get(i + 2).is_some_and(|c| c.is_ascii_hexdigit()) {
            let e = i + 2 + b[i + 2..].iter().take_while(|c| c.is_ascii_hexdigit()).count();
            let e = e + b[e..].iter().take_while(|c| matches!(c, b'&' | b'%' | b'u' | b'U' | b'l' | b'L')).count().min(2);
            out.push((i as u32, e as u32, k("number")));
            i = e;
            continue;
        }
        if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(|d| d.is_ascii_digit())) && !(i > 0 && is_word(b[i - 1])) {
            let mut e = i;
            while e < b.len() && (b[e].is_ascii_digit() || b[e] == b'.') {
                e += 1;
            }
            // 1E10, 1D-3, then a type suffix (!, #, %, &).
            if e < b.len() && matches!(b[e], b'e' | b'E' | b'd' | b'D') && b.get(e + 1).is_some_and(|d| d.is_ascii_digit() || *d == b'-' || *d == b'+') {
                e += 2;
                while e < b.len() && b[e].is_ascii_digit() {
                    e += 1;
                }
            }
            if e < b.len() && matches!(b[e], b'!' | b'#' | b'%' | b'&') {
                e += 1;
            }
            out.push((i as u32, e as u32, k("number")));
            i = e;
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let mut e = i;
            while e < b.len() && is_word(b[e]) {
                e += 1;
            }
            // A type suffix belongs to the name: NAME$, COUNT%.
            let suffix = e < b.len() && matches!(b[e], b'$' | b'%' | b'!' | b'#' | b'&');
            let word = l[i..e].to_ascii_lowercase();
            let with = if suffix { format!("{word}{}", b[e] as char) } else { word.clone() };
            // REM: a comment to the end.
            if word == "rem" {
                out.push((i as u32, l.trim_end().len() as u32, k("comment")));
                break;
            }
            let kind = if FUNCTIONS.contains(&with.as_str()) || (!suffix && FUNCTIONS.contains(&word.as_str())) {
                Some("function")
            } else if KEYWORDS.contains(&word.as_str()) && !suffix {
                Some("keyword")
            } else if TYPES.contains(&word.as_str()) && !suffix {
                Some("type")
            } else if CONSTANTS.contains(&word.as_str()) {
                Some("constant")
            } else if e < b.len() && b[e] == b':' && out.is_empty() && i == lead && b.get(e + 1) != Some(&b'=') {
                // A label: `Start:` at the line's start.
                Some("label")
            } else {
                None
            };
            let end = if suffix { e + 1 } else { e };
            if let Some(kind) = kind {
                out.push((i as u32, end as u32, k(kind)));
            }
            i = end;
            continue;
        }
        if b"=<>+-*/\\^".contains(&c) {
            out.push((i as u32, i as u32 + 1, k("operator")));
        }
        i += 1;
    }
    // A line number (QBasic's): 10 PRINT.
    if let Some(first) = out.first_mut() {
        if first.0 as usize == lead && first.2 == k("number") && b.get(first.1 as usize) == Some(&b' ') {
            first.2 = k("label");
        }
    }
    out
}

/// The line's words, upper-cased, without its comment or strings.
fn words(l: &str) -> Vec<String> {
    let mut code = String::new();
    let mut in_str = false;
    for c in l.chars() {
        match c {
            '"' => in_str = !in_str,
            '\'' if !in_str => break,
            _ if in_str => {}
            _ => code.push(c),
        }
    }
    code.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$' || c == '#'))
        .filter(|w| !w.is_empty())
        .map(|w| w.to_ascii_uppercase())
        .collect()
}

/// What a line opens or closes: Some(opener) to push, a close to pop.
enum Block {
    Open(&'static str),
    Close(&'static str),
    Both,
    None,
}

fn block(l: &str) -> Block {
    let w = words(l);
    let first = w.first().map(String::as_str).unwrap_or("");
    let second = w.get(1).map(String::as_str).unwrap_or("");
    let first = if matches!(first, "PRIVATE" | "PUBLIC" | "STATIC") { second } else { first };
    match (first, second) {
        ("END", "SUB" | "FUNCTION" | "TYPE" | "IF" | "SELECT" | "ENUM" | "UNION" | "WITH" | "SCOPE" | "NAMESPACE" | "PROPERTY" | "OPERATOR" | "CONSTRUCTOR" | "DESTRUCTOR" | "CLASS") => {
            Block::Close("")
        }
        ("#ENDIF" | "$END" | "#ENDMACRO", _) => Block::Close(""),
        ("NEXT" | "LOOP" | "WEND", _) => Block::Close(""),
        ("ELSE" | "ELSEIF" | "CASE" | "#ELSE" | "#ELSEIF", _) => Block::Both,
        ("SUB" | "FUNCTION" | "PROPERTY" | "OPERATOR" | "CONSTRUCTOR" | "DESTRUCTOR", _) => Block::Open("def"),
        // (TYPE x AS INTEGER is FreeBASIC's alias, one line.)
        ("TYPE" | "UNION" | "CLASS", _) if !w.iter().any(|x| x == "AS") => Block::Open("type"),
        ("ENUM", _) => Block::Open("type"),
        ("SELECT" | "WITH" | "SCOPE" | "NAMESPACE" | "#MACRO", _) => Block::Open("block"),
        ("#IF" | "#IFDEF" | "#IFNDEF" | "$IF", _) => Block::Open("block"),
        ("FOR" | "DO", _) => {
            // FOR … : NEXT on one line stays one line.
            if w.iter().skip(1).any(|x| x == "NEXT" || x == "LOOP") { Block::None } else { Block::Open("block") }
        }
        ("WHILE", _) => {
            if w.iter().any(|x| x == "WEND") { Block::None } else { Block::Open("block") }
        }
        ("IF", _) => {
            // A block IF ends its line with THEN; IF … THEN action is one line.
            if w.last().is_some_and(|x| x == "THEN") { Block::Open("block") } else { Block::None }
        }
        _ => Block::None,
    }
}

/// Colours and structure (folds, where definitions start).
pub fn analyze(text: &str) -> (Vec<LineSpans>, Structure) {
    let lines: Vec<&str> = text.split('\n').collect();
    let spans = lines.iter().map(|l| line(l)).collect();
    let mut st = Structure::default();
    let mut stack: Vec<usize> = Vec::new();
    let mut in_comment = false;
    for (n, l) in lines.iter().enumerate() {
        // (Inside FreeBASIC's /' … '/: nothing opens or closes.)
        if in_comment {
            if l.contains("'/") {
                in_comment = false;
            }
            continue;
        }
        if l.contains("/'") && !l.contains("'/") {
            in_comment = true;
        }
        match block(l) {
            Block::Open(what) => {
                if what == "def" || what == "type" {
                    st.defs.push(n);
                }
                stack.push(n);
            }
            Block::Close(_) => {
                if let Some(s) = stack.pop() {
                    if n > s {
                        st.folds.push((s, n));
                    }
                }
            }
            Block::Both => {
                if let Some(s) = stack.pop() {
                    if n > s + 1 {
                        st.folds.push((s, n - 1));
                    }
                }
                stack.push(n);
            }
            Block::None => {}
        }
    }
    st.folds.sort();
    (spans, st)
}

/// The outline: subs, functions, types and their kin.
pub fn symbols(text: &str) -> Vec<Symbol> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    for (n, l) in text.split('\n').enumerate() {
        let w = words(l);
        let mut it = w.iter().map(String::as_str).peekable();
        let mut first = it.next().unwrap_or("");
        if matches!(first, "PRIVATE" | "PUBLIC" | "STATIC" | "DECLARE") {
            if first == "DECLARE" {
                continue;
            }
            first = it.next().unwrap_or("");
        }
        let kind = match first {
            "SUB" => "function",
            "FUNCTION" | "OPERATOR" => "function",
            "PROPERTY" | "CONSTRUCTOR" | "DESTRUCTOR" => "method",
            "TYPE" | "UNION" if !w.iter().any(|x| x == "AS") => "struct",
            "CLASS" => "class",
            "ENUM" => "enum",
            "NAMESPACE" => "module",
            "END" => {
                if matches!(w.get(1).map(String::as_str), Some("TYPE" | "UNION" | "CLASS" | "ENUM" | "NAMESPACE")) {
                    depth = depth.saturating_sub(1);
                }
                continue;
            }
            _ => continue,
        };
        // The name as written (its case), from the original line.
        let t = l.trim_start();
        let lower = t.to_ascii_lowercase();
        let key = first.to_ascii_lowercase();
        let name = lower.find(&key).map(|p| &t[p + key.len()..]).unwrap_or("").trim_start();
        let name: String = name.chars().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '%' | '.' | '!' | '#' | '&')).collect();
        if name.is_empty() && !matches!(first, "CONSTRUCTOR" | "DESTRUCTOR" | "OPERATOR" | "ENUM") {
            continue;
        }
        let name = if name.is_empty() { first.to_ascii_lowercase() } else { name };
        out.push(Symbol { name, kind, line: n, depth });
        if matches!(kind, "struct" | "class" | "enum" | "module") {
            depth += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_folds_and_outline() {
        let src = "' a game\n'$DYNAMIC\n#include \"fbgfx.bi\"\nTYPE Player\n    x AS INTEGER\nEND TYPE\n\nSUB Draw (p AS Player)\n    IF p.x > 10 THEN\n        PRINT \"far\"; &HFF\n    ELSE\n        PRINT LEFT$(\"near\", 2)\n    END IF\nEND SUB\n\nFUNCTION Twice% (n%)\n    Twice% = n% * 2\nEND FUNCTION\n10 PRINT \"old\": REM line number\n";
        let (spans, st) = analyze(src);
        let kind = |line: usize, text: &str| {
            let l = src.split('\n').nth(line).unwrap();
            let at = l.find(text).unwrap() as u32;
            spans[line].iter().find(|s| s.0 == at).map(|s| crate::KINDS[s.2 as usize])
        };
        assert_eq!(kind(0, "'"), Some("comment"));
        assert_eq!(kind(1, "'"), Some("attribute"));
        assert_eq!(kind(2, "#include"), Some("attribute"));
        assert_eq!(kind(3, "TYPE"), Some("keyword"));
        assert_eq!(kind(4, "INTEGER"), Some("type"));
        assert_eq!(kind(9, "\"far\""), Some("string"));
        assert_eq!(kind(9, "&HFF"), Some("number"));
        assert_eq!(kind(11, "LEFT$"), Some("function"));
        assert_eq!(kind(18, "10"), Some("label"));
        assert_eq!(kind(18, "REM"), Some("comment"));
        assert!(st.folds.contains(&(3, 5)) && st.folds.contains(&(7, 13)) && st.folds.contains(&(8, 9)) && st.folds.contains(&(10, 12)) && st.folds.contains(&(15, 17)), "{:?}", st.folds);
        assert_eq!(st.defs, vec![3, 7, 15]);
        let syms: Vec<(String, &str)> = symbols(src).into_iter().map(|s| (s.name, s.kind)).collect();
        assert_eq!(syms, vec![("Player".into(), "struct"), ("Draw".into(), "function"), ("Twice%".into(), "function")]);
    }
}
