//! Assembly — retro (8080, Z80, 6502, 6809, m68k, PDP-11, 8086, MIPS, PPC,
//! SPARC, AVR) through modern (x86-64, ARM32/ARM64, RISC-V, LoongArch) across
//! NASM, YASM, GAS (AT&T & Intel), MASM, TASM, FASM, ca65, vasm, and RGBDS —
//! built-in syntax highlighting, outline symbols, folds, autoindent, and
//! live syntax checking without needing external tree-sitter grammars.

use crate::{LineSpans, Structure, Symbol, kind_index};
use std::collections::HashMap;

fn k(name: &str) -> u8 {
    kind_index(name).unwrap_or(0)
}

const DIRECTIVES: &[&str] = &[
    "section", "segment", "ends", "global", "extern", "extrn", "public", "org", "bits", "use16", "use32", "use64",
    "default", "format", "entry", "align", "even", "times", "equ", "proc", "endp", "macro", "endm", "struc",
    "endstruc", "struct", "assume", "include", "incbin", "db", "dw", "dd", "dq", "dt", "do", "dy", "dz",
    "resb", "resw", "resd", "resq", "rest", "rb", "rw", "rd", "rq",
    "dc.b", "dc.w", "dc.l", "ds.b", "ds.w", "ds.l", "dcb.b", "dcb.w", "dcb.l",
    "defb", "defw", "defm", "defs", "fcb", "fdb", "fcc", "rmb", "opt", "processor", "cpu", "device", "machine",
    "model", "end",
];

const QUALIFIERS: &[&str] = &[
    "byte", "word", "dword", "qword", "tword", "oword", "xmmword", "ymmword", "zmmword",
    "ptr", "rel", "abs", "offset", "short", "near", "far", "noprefix",
];

const DATA_DIRS: &[&str] = &[
    "db", "dw", "dd", "dq", "dt", "resb", "resw", "resd", "resq", "rb", "rw", "rd", "rq",
    ".byte", ".2byte", ".4byte", ".8byte", ".word", ".hword", ".short", ".int", ".long", ".quad",
    ".ascii", ".asciz", ".string", ".space", ".skip", ".zero", ".fill", ".float", ".double",
    "dc.b", "dc.w", "dc.l", "ds.b", "ds.w", "ds.l", "defb", "defw", "defm", "defs", "fcb", "fdb", "fcc",
];

fn is_register(tok: &str) -> bool {
    // AT&T / SPARC `%reg` or MIPS / LoongArch `$reg`
    if let Some(r) = tok.strip_prefix('%') {
        return !r.is_empty() && r.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
    }
    if let Some(r) = tok.strip_prefix('$') {
        let rl = r.to_ascii_lowercase();
        if matches!(
            rl.as_str(),
            "zero" | "at" | "v0" | "v1" | "a0" | "a1" | "a2" | "a3" | "a4" | "a5" | "a6" | "a7"
                | "t0" | "t1" | "t2" | "t3" | "t4" | "t5" | "t6" | "t7" | "t8" | "t9"
                | "s0" | "s1" | "s2" | "s3" | "s4" | "s5" | "s6" | "s7" | "s8" | "s9"
                | "k0" | "k1" | "gp" | "tp" | "sp" | "fp" | "ra"
        ) {
            return true;
        }
    }
    let l = tok.to_ascii_lowercase();
    if matches!(
        l.as_str(),
        // x86
        "rax" | "rbx" | "rcx" | "rdx" | "rsi" | "rdi" | "rbp" | "rsp" | "rip"
            | "eax" | "ebx" | "ecx" | "edx" | "esi" | "edi" | "ebp" | "esp" | "eip"
            | "ax" | "bx" | "cx" | "dx" | "si" | "di" | "bp" | "sp" | "ip"
            | "al" | "ah" | "bl" | "bh" | "cl" | "ch" | "dl" | "dh" | "sil" | "dil" | "bpl" | "spl"
            | "cs" | "ds" | "es" | "ss" | "fs" | "gs" | "flags" | "eflags" | "rflags"
            // ARM / RISC-V / MIPS / PPC / 68k / Z80 / 6502
            | "xzr" | "wzr" | "wsp" | "lr" | "pc" | "fp" | "cpsr" | "spsr" | "sr" | "ccr" | "usp" | "ssp"
            | "zero" | "ra" | "gp" | "tp" | "ctr" | "xer" | "sreg" | "psw" | "dp"
            | "af" | "af'" | "bc" | "de" | "hl" | "ix" | "iy"
    ) {
        return true;
    }
    // Numbered register families: r0..r31 (+ x86 r8d/r8w/r8b), x0..x30, w0..w30, d0..d7, a0..a7, t0..t6, s0..s11, v0..v31, xmm0..31, ymm0..31, zmm0..31, cr0..cr8, dr0..dr7, st0..st7, mm0..mm7, ft0..11, fs0..11, fa0..7
    for (pre, max) in [
        ("xmm", 31u8), ("ymm", 31), ("zmm", 31), ("mm", 7), ("st", 7), ("cr", 8), ("dr", 7),
        ("ft", 11), ("fs", 11), ("fa", 7),
    ] {
        if let Some(n) = l.strip_prefix(pre).and_then(|s| s.parse::<u8>().ok()) {
            if n <= max {
                return true;
            }
        }
    }
    if let Some(rest) = l.strip_prefix('r') {
        let num = rest.trim_end_matches(|c| matches!(c, 'd' | 'w' | 'b'));
        if let Ok(n) = num.parse::<u8>() {
            if n <= 31 && (num.len() == rest.len() || (8..=15).contains(&n)) {
                return true;
            }
        }
    }
    for (pre, max) in [('x', 30u8), ('w', 30), ('v', 31), ('q', 31), ('d', 31), ('s', 31), ('a', 7), ('t', 9), ('f', 31)] {
        if let Some(n) = l.strip_prefix(pre).and_then(|s| s.parse::<u8>().ok()) {
            if n <= max {
                return true;
            }
        }
    }
    false
}

fn is_tok_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'%' | b'$' | b'@' | b'\'')
}

fn is_number_token(tok: &str) -> bool {
    let s = tok.trim_start_matches('#');
    if s.is_empty() {
        return false;
    }
    if let Some(rest) = s.strip_prefix('$') {
        if let Some(h) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
            return !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit() || c == '_');
        }
        if let Some(b) = rest.strip_prefix("0b").or_else(|| rest.strip_prefix("0B")) {
            return !b.is_empty() && b.chars().all(|c| c == '0' || c == '1' || c == '_');
        }
        return !rest.is_empty() && rest.chars().all(|c| c.is_ascii_hexdigit() || c == '_');
    }
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        return !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit() || c == '_');
    }
    if let Some(b) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")).or_else(|| s.strip_prefix('%')) {
        return !b.is_empty() && b.chars().all(|c| c == '0' || c == '1' || c == '_');
    }
    if let Some(h) = s.strip_suffix('h').or_else(|| s.strip_suffix('H')) {
        return h.starts_with(|c: char| c.is_ascii_digit()) && h.chars().all(|c| c.is_ascii_hexdigit() || c == '_');
    }
    if let Some(b) = s.strip_suffix('b').or_else(|| s.strip_suffix('B')) {
        return b.len() >= 2 && b.chars().all(|c| c == '0' || c == '1' || c == '_');
    }
    s.chars().next().is_some_and(|c| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_digit() || c == '_')
}

fn is_directive(tok: &str) -> bool {
    if tok.starts_with('.') && tok.len() > 1 && !tok.starts_with(".L") && !tok.starts_with(".l") {
        // GAS directives like .text, .data, .globl, .byte, .align, .macro, ...
        // (Keep `.loop` / `.done` local labels distinct from well-known directives.)
        let l = tok.to_ascii_lowercase();
        if matches!(
            l.as_str(),
            ".text" | ".data" | ".bss" | ".rodata" | ".code" | ".const" | ".section" | ".global" | ".globl"
                | ".extern" | ".local" | ".weak" | ".type" | ".size" | ".align" | ".balign" | ".p2align"
                | ".byte" | ".2byte" | ".4byte" | ".8byte" | ".word" | ".hword" | ".short" | ".int" | ".long"
                | ".quad" | ".float" | ".double" | ".ascii" | ".asciz" | ".string" | ".space" | ".skip"
                | ".zero" | ".fill" | ".comm" | ".lcomm" | ".equ" | ".set" | ".equiv" | ".macro" | ".endm"
                | ".if" | ".ifdef" | ".ifndef" | ".else" | ".elseif" | ".endif" | ".include" | ".incbin"
                | ".org" | ".code16" | ".code32" | ".code64" | ".intel_syntax" | ".att_syntax"
                | ".arch" | ".cpu" | ".fpu" | ".thumb" | ".arm" | ".syntax" | ".option" | ".attribute"
                | ".model" | ".stack" | ".386" | ".486" | ".586" | ".686" | ".8086" | ".286"
                | ".proc" | ".endproc" | ".segment" | ".res" | ".setcpu" | ".p02" | ".p816" | ".z80"
                | ".ent" | ".end" | ".frame" | ".abicalls" | ".file" | ".loc" | ".cfi_startproc" | ".cfi_endproc"
                | ".cfi_def_cfa_offset" | ".cfi_offset" | ".cfi_def_cfa_register" | ".cfi_restore"
        ) {
            return true;
        }
    }
    if tok.starts_with('%') && tok.len() > 1 {
        let l = tok.to_ascii_lowercase();
        if matches!(
            l.as_str(),
            "%define" | "%assign" | "%undef" | "%include" | "%macro" | "%endmacro" | "%rep" | "%endrep"
                | "%if" | "%ifdef" | "%ifndef" | "%elif" | "%else" | "%endif" | "%push" | "%pop" | "%use"
        ) {
            return true;
        }
    }
    if tok.starts_with('#') {
        let l = tok.to_ascii_lowercase();
        if matches!(l.as_str(), "#define" | "#include" | "#if" | "#ifdef" | "#ifndef" | "#else" | "#elif" | "#endif" | "#undef") {
            return true;
        }
    }
    DIRECTIVES.contains(&tok.to_ascii_lowercase().as_str())
}

/// Highlight one line, updating `in_block_comment`, and collecting syntax errors.
fn highlight_line(
    line: &str,
    line_idx: usize,
    in_block_comment: &mut bool,
    errors: &mut Vec<(usize, usize, usize, String)>,
) -> LineSpans {
    let b = line.as_bytes();
    let mut out: LineSpans = Vec::new();
    let mut i = 0usize;

    if *in_block_comment {
        if let Some(end) = line.find("*/") {
            out.push((0, (end + 2) as u32, k("comment")));
            *in_block_comment = false;
            i = end + 2;
        } else {
            if !line.is_empty() {
                out.push((0, line.len() as u32, k("comment")));
            }
            return out;
        }
    }

    let mut seen_mnemonic = false;
    let mut paren_stack: Vec<(u8, usize)> = Vec::new();
    let mut last_comma: Option<usize> = None;
    let mut prev_was_comma = false;

    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        // Block comment /* ... */
        if c == b'/' && b.get(i + 1) == Some(&b'*') {
            if let Some(rel) = line[i + 2..].find("*/") {
                let e = i + 2 + rel + 2;
                out.push((i as u32, e as u32, k("comment")));
                i = e;
                continue;
            } else {
                out.push((i as u32, line.len() as u32, k("comment")));
                *in_block_comment = true;
                break;
            }
        }

        // Line comments: `;`, `//`, or `#` (when not preprocessor `#define` and not immediate `#123`/`#$FF`/`#0x10`)
        if c == b';' || (c == b'/' && b.get(i + 1) == Some(&b'/')) {
            out.push((i as u32, line.trim_end().len() as u32, k("comment")));
            break;
        }
        if c == b'#' {
            let rest = &line[i..];
            let is_preproc = !seen_mnemonic
                && (rest.starts_with("#define") || rest.starts_with("#include") || rest.starts_with("#if") || rest.starts_with("#else") || rest.starts_with("#elif") || rest.starts_with("#endif") || rest.starts_with("#undef"));
            let is_imm = seen_mnemonic && b.get(i + 1).is_some_and(|n| n.is_ascii_digit() || matches!(n, b'$' | b'%' | b'-' | b'+' | b'\'' | b'_' | b'a'..=b'z' | b'A'..=b'Z'));
            if is_preproc {
                let mut e = i + 1;
                while e < b.len() && b[e].is_ascii_alphabetic() {
                    e += 1;
                }
                out.push((i as u32, e as u32, k("attribute")));
                seen_mnemonic = true;
                i = e;
                continue;
            } else if !is_imm {
                out.push((i as u32, line.trim_end().len() as u32, k("comment")));
                break;
            } else {
                // Immediate `#...`
                let mut e = i + 1;
                if e < b.len() && matches!(b[e], b'-' | b'+') {
                    e += 1;
                }
                while e < b.len() && is_tok_byte(b[e]) {
                    e += 1;
                }
                let tok = &line[i..e];
                let kind = if is_number_token(tok) { "number" } else { "constant" };
                out.push((i as u32, e as u32, k(kind)));
                prev_was_comma = false;
                last_comma = None;
                i = e;
                continue;
            }
        }

        // String or char literal
        if c == b'"' || c == b'\'' {
            let mut j = i + 1;
            let mut closed = false;
            while j < b.len() {
                if b[j] == b'\\' && j + 1 < b.len() {
                    j += 2;
                    continue;
                }
                if b[j] == c {
                    j += 1;
                    closed = true;
                    break;
                }
                j += 1;
            }
            out.push((i as u32, j as u32, k("string")));
            if !closed {
                errors.push((line_idx, i, j, "Unterminated string literal".into()));
            }
            prev_was_comma = false;
            last_comma = None;
            i = j;
            continue;
        }

        // Punctuation & brackets
        if matches!(c, b'[' | b'(' | b'{') {
            paren_stack.push((c, i));
            out.push((i as u32, (i + 1) as u32, k("punctuation")));
            prev_was_comma = false;
            last_comma = None;
            i += 1;
            continue;
        }
        if matches!(c, b']' | b')' | b'}') {
            let want = match c {
                b']' => b'[',
                b')' => b'(',
                _ => b'{',
            };
            if paren_stack.last().is_some_and(|(o, _)| *o == want) {
                paren_stack.pop();
            } else {
                errors.push((line_idx, i, i + 1, format!("Unmatched `{}`", c as char)));
            }
            out.push((i as u32, (i + 1) as u32, k("punctuation")));
            prev_was_comma = false;
            last_comma = None;
            i += 1;
            continue;
        }
        if c == b',' {
            if prev_was_comma {
                errors.push((line_idx, i, i + 1, "Empty operand before `,`".into()));
            }
            prev_was_comma = true;
            last_comma = Some(i);
            out.push((i as u32, (i + 1) as u32, k("punctuation")));
            i += 1;
            continue;
        }
        if matches!(c, b'+' | b'-' | b'*' | b'/' | b'&' | b'|' | b'^' | b'~' | b'=' | b'<' | b'>' | b'!' | b':') {
            out.push((i as u32, (i + 1) as u32, k("operator")));
            if c != b':' {
                prev_was_comma = false;
                last_comma = None;
            }
            i += 1;
            continue;
        }

        // Word / token
        if is_tok_byte(c) {
            let mut e = i;
            while e < b.len() && is_tok_byte(b[e]) {
                e += 1;
            }
            let mut tok = &line[i..e];
            // Only keep trailing `'` for Z80 `af'`.
            if tok.ends_with('\'') && !tok.eq_ignore_ascii_case("af'") {
                tok = tok.trim_end_matches('\'');
                e = i + tok.len();
            }
            prev_was_comma = false;
            last_comma = None;

            // Check invalid hex/binary prefix literals like `0x` or `0b102`.
            if (tok.eq_ignore_ascii_case("0x") || tok.eq_ignore_ascii_case("0b")) && seen_mnemonic {
                errors.push((line_idx, i, e, format!("Incomplete numeric literal `{tok}`")));
                out.push((i as u32, e as u32, k("number")));
                i = e;
                continue;
            }
            if let Some(bin) = tok.strip_prefix("0b").or_else(|| tok.strip_prefix("0B")) {
                if !bin.is_empty() && !bin.chars().all(|ch| ch == '0' || ch == '1' || ch == '_') {
                    errors.push((line_idx, i, e, format!("Invalid binary literal `{tok}`")));
                }
            }

            // Label definition (`foo:`):
            if !seen_mnemonic && b.get(e) == Some(&b':') {
                let kind = if tok.starts_with('.') || tok.starts_with('@') || tok.chars().all(|c| c.is_ascii_digit()) {
                    "label"
                } else {
                    "function"
                };
                out.push((i as u32, (e + 1) as u32, k(kind)));
                i = e + 1;
                continue;
            }

            // Colonless definition (`NAME equ ...`, `NAME = ...`, `NAME db ...`, `NAME proc`, `NAME macro`)
            if !seen_mnemonic {
                let after = line[e..].trim_start();
                let next_w = after.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
                if after.starts_with('=') || matches!(next_w.as_str(), "equ" | "proc" | "macro") || DATA_DIRS.contains(&next_w.as_str()) {
                    let kind = if matches!(next_w.as_str(), "proc" | "macro") {
                        "function"
                    } else if after.starts_with('=') || next_w == "equ" {
                        "constant"
                    } else {
                        "variable"
                    };
                    out.push((i as u32, e as u32, k(kind)));
                    i = e;
                    continue;
                }
            }

            // Classify token
            let kind = if is_directive(tok) {
                seen_mnemonic = true;
                "attribute"
            } else if !seen_mnemonic {
                seen_mnemonic = true;
                "keyword"
            } else if is_register(tok) {
                "type"
            } else if is_number_token(tok) {
                "number"
            } else if QUALIFIERS.contains(&tok.to_ascii_lowercase().as_str()) {
                "keyword"
            } else {
                // Identifiers in operand position (labels, variables, constants)
                "variable"
            };
            out.push((i as u32, e as u32, k(kind)));
            i = e;
            continue;
        }

        i += 1;
    }

    for (open, pos) in paren_stack {
        errors.push((line_idx, pos, pos + 1, format!("Unclosed `{}`", open as char)));
    }
    if let Some(pos) = last_comma {
        if seen_mnemonic {
            errors.push((line_idx, pos, pos + 1, "Trailing `,` in operand list".into()));
        }
    }

    out
}

/// Colours, folds, definitions, and live syntax checks for assembly source.
pub fn analyze(text: &str) -> (Vec<LineSpans>, Structure) {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut st = Structure::default();
    let mut in_block_comment = false;
    let mut spans = Vec::with_capacity(lines.len());

    let mut block_stack: Vec<(&'static str, usize)> = Vec::new();
    let mut cur_label: Option<usize> = None;
    let mut seen_labels: HashMap<String, usize> = HashMap::new();

    for (li, l) in lines.iter().enumerate() {
        let was_comment = in_block_comment;
        spans.push(highlight_line(l, li, &mut in_block_comment, &mut st.errors));
        if was_comment {
            continue;
        }
        let code = strip_comment_quick(l).trim();
        if code.is_empty() {
            continue;
        }
        let lower = code.to_ascii_lowercase();
        let first = lower.split_whitespace().next().unwrap_or("");
        let second = lower.split_whitespace().nth(1).unwrap_or("");

        // Block openers / closers (proc/endp, macro/endm, %macro/%endmacro, struc/endstruc, %if/%endif)
        if second == "proc" || first == ".proc" {
            st.defs.push(li);
            block_stack.push(("proc", li));
            continue;
        }
        if first == "endp" || second == "endp" || first == ".endproc" {
            if let Some((_, s)) = pop_matching(&mut block_stack, "proc") {
                if li > s {
                    st.folds.push((s, li));
                }
            }
            continue;
        }
        if first == "%macro" || first == ".macro" || second == "macro" {
            st.defs.push(li);
            block_stack.push(("macro", li));
            continue;
        }
        if first == "%endmacro" || first == ".endm" || first == "endm" {
            if let Some((_, s)) = pop_matching(&mut block_stack, "macro") {
                if li > s {
                    st.folds.push((s, li));
                }
            }
            continue;
        }
        if first == "struc" || second == "struc" || second == "struct" {
            st.defs.push(li);
            block_stack.push(("struc", li));
            continue;
        }
        if first == "endstruc" || first == "ends" || second == "ends" {
            if let Some((_, s)) = pop_matching(&mut block_stack, "struc") {
                if li > s {
                    st.folds.push((s, li));
                }
            }
            continue;
        }

        // Section breaks close the current top-level label fold.
        if matches!(first, "section" | ".section" | "segment" | ".text" | ".data" | ".bss" | ".rodata" | ".code") {
            close_label_fold(&lines, &mut cur_label, li, &mut st.folds);
            continue;
        }

        // Top-level label definitions (`foo:`): fold until next top-level label, and flag duplicates.
        if let Some(colon) = code.find(':') {
            let name = &code[..colon];
            if !name.is_empty() && !name.contains(char::is_whitespace) && !name.starts_with('"') && !name.starts_with('\'') {
                let is_local = name.starts_with('.') || name.starts_with('@') || name.chars().all(|c| c.is_ascii_digit());
                if !is_local {
                    close_label_fold(&lines, &mut cur_label, li, &mut st.folds);
                    st.defs.push(li);
                    cur_label = Some(li);
                    if let Some(&prev) = seen_labels.get(name) {
                        let start_b = l.find(name).unwrap_or(0);
                        st.errors.push((li, start_b, start_b + name.len(), format!("Duplicate label `{name}` (first defined on line {})", prev + 1)));
                    } else {
                        seen_labels.insert(name.to_string(), li);
                    }
                }
            }
        }
    }

    close_label_fold(&lines, &mut cur_label, lines.len(), &mut st.folds);
    for (kind, start) in block_stack {
        st.errors.push((start, 0, lines[start].len(), format!("Unclosed `{kind}` block")));
    }

    st.folds.sort();
    (spans, st)
}

fn pop_matching<'a>(stack: &mut Vec<(&'a str, usize)>, want: &str) -> Option<(&'a str, usize)> {
    let pos = stack.iter().rposition(|(k, _)| *k == want)?;
    Some(stack.remove(pos))
}

fn close_label_fold(lines: &[&str], cur: &mut Option<usize>, before: usize, folds: &mut Vec<(usize, usize)>) {
    let Some(start) = cur.take() else { return };
    let mut end = before.saturating_sub(1);
    while end > start && lines[end].trim().is_empty() {
        end -= 1;
    }
    if end > start {
        folds.push((start, end));
    }
}

/// Outline symbols (functions, labels, variables, constants, macros, sections).
pub fn symbols(text: &str) -> Vec<Symbol> {
    let mut out = Vec::new();
    for (li, l) in text.split('\n').enumerate() {
        let code = strip_comment_quick(l).trim();
        if code.is_empty() {
            continue;
        }
        let lower = code.to_ascii_lowercase();
        let mut parts = code.split_whitespace();
        let first = parts.next().unwrap_or("");
        let second = parts.next().unwrap_or("");
        let fl = first.to_ascii_lowercase();
        let sl = second.to_ascii_lowercase();

        if matches!(fl.as_str(), "section" | ".section" | "segment") && !second.is_empty() {
            out.push(Symbol { name: second.trim_matches(',').to_string(), kind: "module", line: li, depth: 0 });
            continue;
        }
        if matches!(fl.as_str(), ".text" | ".data" | ".bss" | ".rodata" | ".code") {
            out.push(Symbol { name: first.to_string(), kind: "module", line: li, depth: 0 });
            continue;
        }
        if matches!(fl.as_str(), "%macro" | ".macro") && !second.is_empty() {
            out.push(Symbol { name: second.trim_matches(',').to_string(), kind: "function", line: li, depth: 0 });
            continue;
        }
        if matches!(fl.as_str(), "%define" | "%assign" | "#define") && !second.is_empty() {
            let name = second.split('(').next().unwrap_or(second);
            out.push(Symbol { name: name.to_string(), kind: "constant", line: li, depth: 0 });
            continue;
        }
        if matches!(fl.as_str(), ".equ" | ".set" | ".equiv") && !second.is_empty() {
            out.push(Symbol { name: second.trim_end_matches(',').to_string(), kind: "constant", line: li, depth: 0 });
            continue;
        }
        if let Some(colon) = code.find(':') {
            let name = &code[..colon];
            if !name.is_empty() && !name.contains(char::is_whitespace) && !name.starts_with('"') && !name.starts_with('\'') {
                let after = code[colon + 1..].trim();
                let after_first = after.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
                let is_local = name.starts_with('.') || name.starts_with('@') || name.chars().all(|c| c.is_ascii_digit());
                let kind = if DATA_DIRS.contains(&after_first.as_str()) {
                    "variable"
                } else {
                    "function"
                };
                out.push(Symbol { name: name.to_string(), kind, line: li, depth: usize::from(is_local) });
                continue;
            }
        }
        if sl == "proc" || sl == "macro" {
            out.push(Symbol { name: first.to_string(), kind: "function", line: li, depth: 0 });
        } else if sl == "equ" {
            out.push(Symbol { name: first.to_string(), kind: "constant", line: li, depth: 0 });
        } else if code.contains('=') && !lower.contains("==") {
            let name = code.split('=').next().unwrap_or("").trim();
            if !name.is_empty() && !name.contains(char::is_whitespace) {
                out.push(Symbol { name: name.to_string(), kind: "constant", line: li, depth: 0 });
            }
        } else if DATA_DIRS.contains(&sl.as_str()) {
            out.push(Symbol { name: first.to_string(), kind: "variable", line: li, depth: 0 });
        }
    }
    out
}

/// Whether pressing Enter after `line` should indent the new line.
pub fn opens_indent(text: &str, line: usize) -> bool {
    let Some(raw) = text.split('\n').nth(line) else { return false };
    let code = strip_comment_quick(raw).trim();
    if code.is_empty() {
        return false;
    }
    // Label line (`_start:`, `.loop:`) with nothing after `:` opens an indented block.
    if let Some(name) = code.strip_suffix(':') {
        if !name.is_empty() && !name.contains(char::is_whitespace) {
            return true;
        }
    }
    let lower = code.to_ascii_lowercase();
    let first = lower.split_whitespace().next().unwrap_or("");
    let second = lower.split_whitespace().nth(1).unwrap_or("");
    matches!(
        first,
        "%macro" | ".macro" | ".proc" | "struc" | "%if" | "%ifdef" | "%ifndef" | "%else" | "%elif"
            | ".if" | ".ifdef" | ".ifndef" | ".else" | ".elseif" | "%rep"
    ) || matches!(second, "proc" | "macro" | "struc" | "struct" | "segment")
}

/// Closing keywords that step back one indent level when typed on a line.
pub fn outdent_words() -> Vec<String> {
    [
        "endp", ".endproc", "%endmacro", ".endm", "endm", "endstruc", "ends",
        "%endif", ".endif", "endif", "%else", "%elif", ".else", ".elseif", "%endrep",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

fn strip_comment_quick(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_str: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_str {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            if b == b'\'' && i >= 2 && line[i - 2..i].eq_ignore_ascii_case("af") {
                i += 1;
                continue;
            }
            in_str = Some(b);
            i += 1;
            continue;
        }
        if b == b';' || (b == b'/' && bytes.get(i + 1) == Some(&b'/')) {
            return &line[..i];
        }
        i += 1;
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_folds_outline_autoindent_and_checks_asm() {
        let src = "\
; x86-64 NASM demo
section .data
msg db \"Hello\", 0
LEN equ 5

section .text
global _start
_start:
    mov rax, 1
    mov rdi, 1
    mov rsi, msg
    mov rdx, LEN
    syscall
";
        let (spans, st) = analyze(src);
        assert!(st.errors.is_empty(), "clean asm should have no errors: {:?}", st.errors);
        let kind = |line: usize, text: &str| {
            let l = src.split('\n').nth(line).unwrap();
            let at = l.find(text).unwrap() as u32;
            spans[line].iter().find(|s| s.0 == at).map(|s| crate::KINDS[s.2 as usize])
        };
        assert_eq!(kind(0, ";"), Some("comment"));
        assert_eq!(kind(1, "section"), Some("attribute"));
        assert_eq!(kind(2, "msg"), Some("variable"));
        assert_eq!(kind(2, "db"), Some("attribute"));
        assert_eq!(kind(2, "\"Hello\""), Some("string"));
        assert_eq!(kind(3, "LEN"), Some("constant"));
        assert_eq!(kind(7, "_start:"), Some("function"));
        assert_eq!(kind(8, "mov"), Some("keyword"));
        assert_eq!(kind(8, "rax"), Some("type"));
        assert_eq!(kind(8, "1"), Some("number"));
        assert!(st.folds.contains(&(7, 12)), "label fold: {:?}", st.folds);
        assert!(opens_indent(src, 7), "label opens indent");
        assert!(!opens_indent(src, 8), "instruction does not open indent");
        let syms: Vec<(String, &str)> = symbols(src).into_iter().map(|s| (s.name, s.kind)).collect();
        assert!(syms.contains(&("_start".into(), "function")), "{syms:?}");
        assert!(syms.contains(&("msg".into(), "variable")), "{syms:?}");
        assert!(syms.contains(&("LEN".into(), "constant")), "{syms:?}");
    }

    #[test]
    fn catches_syntax_errors() {
        let bad = "_start:\n    mov rax, [rbx\n    db \"unterminated\n_start:\n    add rax, \n";
        let (_, st) = analyze(bad);
        assert!(st.errors.iter().any(|e| e.3.contains("Unclosed `[`")), "{:?}", st.errors);
        assert!(st.errors.iter().any(|e| e.3.contains("Unterminated string")), "{:?}", st.errors);
        assert!(st.errors.iter().any(|e| e.3.contains("Duplicate label `_start`")), "{:?}", st.errors);
        assert!(st.errors.iter().any(|e| e.3.contains("Trailing `,`")), "{:?}", st.errors);
    }
}
