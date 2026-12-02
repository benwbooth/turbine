//! Emmet: HTML and CSS written in shorthand, expanded with Tab (as VS
//! Code's built-in Emmet does).
//!
//! HTML: `ul>li.item*3`, `nav#top>a[href=/]{Home}+a{About}`, `(dt+dd)*2`,
//! `table>tr*2>td*3`, `li.n$*3` (numbered), `p>lorem10`, `!` (an HTML5
//! page). Children `>`, siblings `+`, up a level `^`, repeats `*N`, groups
//! `( )`, `#id`, `.class`, `[attr=value]`, `{text}`; a tag left out is the
//! one its parent implies (`ul>.x` is an li, a div elsewhere).
//!
//! CSS: `m10` margin: 10px, `m10-20` two values, `w100p` 100%, `fz1.5r`
//! 1.5rem, `df` display: flex, `jcsb` justify-content: space-between,
//! `c#f` color: #fff, `pos:a`, `bd`, `!` at the end !important, `+` for
//! several.
//!
//! The expansion has `|` where the cursor goes first (an empty attribute's
//! quotes, an empty element's inside); the caller takes it out.

/// Elements that have no end tag.
const VOID: &[&str] = &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];

/// Known HTML tags: a plain word expands on Tab only when it's one.
const TAGS: &[&str] = &[
    "a", "abbr", "address", "area", "article", "aside", "audio", "b", "base", "bdi", "bdo", "blockquote", "body", "br", "button", "canvas", "caption", "cite", "code", "col", "colgroup", "data", "datalist", "dd",
    "del", "details", "dfn", "dialog", "div", "dl", "dt", "em", "embed", "fieldset", "figcaption", "figure", "footer", "form", "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hgroup", "hr", "html", "i",
    "iframe", "img", "input", "ins", "kbd", "label", "legend", "li", "link", "main", "map", "mark", "menu", "meta", "meter", "nav", "noscript", "object", "ol", "optgroup", "option", "output", "p", "param",
    "picture", "pre", "progress", "q", "rp", "rt", "ruby", "s", "samp", "script", "section", "select", "slot", "small", "source", "span", "strong", "style", "sub", "summary", "sup", "table", "tbody", "td",
    "template", "textarea", "tfoot", "th", "thead", "time", "title", "tr", "track", "u", "ul", "var", "video", "wbr",
];

/// Attributes an element gets when none are given.
fn default_attrs(tag: &str) -> &'static [(&'static str, &'static str)] {
    match tag {
        "a" => &[("href", "")],
        "img" => &[("src", ""), ("alt", "")],
        "input" => &[("type", "text"), ("name", ""), ("id", "")],
        "link" => &[("rel", "stylesheet"), ("href", "")],
        "form" => &[("action", "")],
        "label" => &[("for", "")],
        "script" => &[],
        "iframe" => &[("src", ""), ("frameborder", "0")],
        "textarea" => &[("name", ""), ("id", ""), ("cols", "30"), ("rows", "10")],
        "select" => &[("name", ""), ("id", "")],
        "option" => &[("value", "")],
        "meta" => &[],
        _ => &[],
    }
}

/// The tag a parent implies for a child given none.
fn implied(parent: Option<&str>) -> &'static str {
    match parent {
        Some("ul" | "ol" | "menu") => "li",
        Some("table" | "tbody" | "thead" | "tfoot") => "tr",
        Some("tr") => "td",
        Some("select" | "optgroup" | "datalist") => "option",
        Some("dl") => "dt",
        Some("span" | "a" | "b" | "i" | "em" | "strong" | "small" | "label" | "code" | "p" | "button") => "span",
        _ => "div",
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Element {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    attrs: Vec<(String, Option<String>)>,
    text: Option<String>,
    children: Vec<Node>,
    repeat: usize,
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    El(Element),
    Group(Vec<Node>, usize),
}

struct P<'a> {
    s: &'a [char],
    i: usize,
}

impl P<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn word(&mut self, extra: &str) -> String {
        let st = self.i;
        while self.peek().is_some_and(|c| c.is_alphanumeric() || "-_:@$!".contains(c) || extra.contains(c)) {
            self.i += 1;
        }
        self.s[st..self.i].iter().collect()
    }
    fn until(&mut self, close: char) -> Option<String> {
        let st = self.i;
        let mut depth = 0;
        while let Some(c) = self.peek() {
            if c == close && depth == 0 {
                let t: String = self.s[st..self.i].iter().collect();
                self.i += 1;
                return Some(t);
            }
            if c == '{' {
                depth += 1;
            }
            if c == '}' && close != '}' && depth > 0 {
                depth -= 1;
            }
            self.i += 1;
        }
        None
    }
    fn number(&mut self) -> Option<usize> {
        let st = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        self.s[st..self.i].iter().collect::<String>().parse().ok()
    }

    /// A list of siblings, with `>` and `^` building the tree.
    fn list(&mut self) -> Option<Vec<Node>> {
        // (A stack of the open levels: each the list of nodes at it.)
        let mut levels: Vec<Vec<Node>> = vec![Vec::new()];
        loop {
            let item = self.item()?;
            levels.last_mut().unwrap().push(item);
            match self.peek() {
                Some('+') => {
                    self.i += 1;
                }
                Some('>') => {
                    self.i += 1;
                    levels.push(Vec::new());
                }
                Some('^') => {
                    while self.eat('^') {
                        Self::close(&mut levels);
                    }
                }
                _ => break,
            }
        }
        while levels.len() > 1 {
            Self::close(&mut levels);
        }
        levels.pop()
    }

    /// The innermost level done: its nodes the children of the last node
    /// of the level above.
    fn close(levels: &mut Vec<Vec<Node>>) {
        if levels.len() < 2 {
            return;
        }
        let kids = levels.pop().unwrap();
        let parent = levels.last_mut().unwrap().last_mut().unwrap();
        match parent {
            Node::El(e) => e.children.extend(kids),
            // (A group's last element takes them.)
            Node::Group(g, _) => {
                if let Some(Node::El(e)) = g.last_mut() {
                    e.children.extend(kids);
                }
            }
        }
    }

    fn item(&mut self) -> Option<Node> {
        if self.eat('(') {
            let inner = self.list()?;
            if !self.eat(')') {
                return None;
            }
            let n = if self.eat('*') { self.number()? } else { 1 };
            return Some(Node::Group(inner, n));
        }
        let mut e = Element { repeat: 1, ..Default::default() };
        let name = self.word("");
        if !name.is_empty() {
            e.tag = Some(name);
        }
        loop {
            match self.peek() {
                Some('#') => {
                    self.i += 1;
                    e.id = Some(self.word("."));
                    // (An id ending with a class's dot: give the dot back.)
                    if e.id.as_ref().is_some_and(|i| i.ends_with('.')) {
                        e.id.as_mut().unwrap().pop();
                        self.i -= 1;
                    }
                }
                Some('.') => {
                    self.i += 1;
                    let c = self.word("");
                    if c.is_empty() {
                        return None;
                    }
                    e.classes.push(c);
                }
                Some('[') => {
                    self.i += 1;
                    let body = self.until(']')?;
                    e.attrs.extend(attrs(&body));
                }
                Some('{') => {
                    self.i += 1;
                    e.text = Some(self.until('}')?);
                }
                Some('*') => {
                    self.i += 1;
                    e.repeat = self.number()?;
                }
                _ => break,
            }
        }
        if e == (Element { repeat: 1, ..Default::default() }) {
            return None;
        }
        Some(Node::El(e))
    }
}

/// `[a=b c="d e" f]` as attributes.
fn attrs(body: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let c: Vec<char> = body.chars().collect();
    let mut i = 0;
    while i < c.len() {
        while i < c.len() && c[i].is_whitespace() {
            i += 1;
        }
        let st = i;
        while i < c.len() && !c[i].is_whitespace() && c[i] != '=' {
            i += 1;
        }
        let name: String = c[st..i].iter().collect();
        if name.is_empty() {
            break;
        }
        let mut val = None;
        if i < c.len() && c[i] == '=' {
            i += 1;
            if i < c.len() && (c[i] == '"' || c[i] == '\'') {
                let q = c[i];
                i += 1;
                let st = i;
                while i < c.len() && c[i] != q {
                    i += 1;
                }
                val = Some(c[st..i.min(c.len())].iter().collect());
                i += 1;
            } else {
                let st = i;
                while i < c.len() && !c[i].is_whitespace() {
                    i += 1;
                }
                val = Some(c[st..i].iter().collect());
            }
        }
        out.push((name, val));
    }
    out
}

/// `$` numbering: `$` the number, `$$` padded to two, `@-` counting down,
/// `@3` from 3.
fn number(s: &str, i: usize, n: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut k = 0;
    while k < c.len() {
        if c[k] != '$' {
            out.push(c[k]);
            k += 1;
            continue;
        }
        let st = k;
        while k < c.len() && c[k] == '$' {
            k += 1;
        }
        let width = k - st;
        let (mut down, mut base) = (false, 1);
        if k < c.len() && c[k] == '@' {
            k += 1;
            if k < c.len() && c[k] == '-' {
                down = true;
                k += 1;
            }
            let ns = k;
            while k < c.len() && c[k].is_ascii_digit() {
                k += 1;
            }
            if k > ns {
                base = c[ns..k].iter().collect::<String>().parse().unwrap_or(1);
            }
        }
        let v = if down { base + n - 1 - i } else { base + i };
        out.push_str(&format!("{v:0width$}"));
    }
    out
}

const LOREM: &str = "Lorem ipsum dolor sit amet consectetur adipisicing elit sed do eiusmod tempor incididunt ut labore et dolore magna aliqua Ut enim ad minim veniam quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat";

fn lorem(n: usize) -> String {
    let words: Vec<&str> = LOREM.split(' ').collect();
    let mut t: Vec<&str> = (0..n).map(|i| words[i % words.len()]).collect();
    if t.is_empty() {
        t.push("Lorem");
    }
    format!("{}.", t.join(" "))
}

struct Out<'a> {
    indent: &'a str,
    jsx: bool,
    lines: Vec<String>,
}

impl Out<'_> {
    fn nodes(&mut self, nodes: &[Node], parent: Option<&str>, depth: usize, num: (usize, usize)) {
        for n in nodes {
            match n {
                Node::Group(g, r) => {
                    for i in 0..*r {
                        self.nodes(g, parent, depth, if *r > 1 { (i, *r) } else { num });
                    }
                }
                Node::El(e) => {
                    for i in 0..e.repeat {
                        self.element(e, parent, depth, if e.repeat > 1 { (i, e.repeat) } else { num });
                    }
                }
            }
        }
    }

    fn element(&mut self, e: &Element, parent: Option<&str>, depth: usize, (i, n): (usize, usize)) {
        let pad = self.indent.repeat(depth);
        let num = |s: &str| number(s, i, n);
        // (lorem, loremN: words, not an element.)
        if let Some(t) = e.tag.as_deref().and_then(|t| t.strip_prefix("lorem")).filter(|r| r.is_empty() || r.chars().all(|c| c.is_ascii_digit())) {
            if e.id.is_none() && e.classes.is_empty() && e.attrs.is_empty() {
                self.lines.push(format!("{pad}{}", lorem(t.parse().unwrap_or(30))));
                return;
            }
        }
        let tag = e.tag.clone().map(|t| num(&t)).unwrap_or_else(|| implied(parent).to_string());
        let mut a = String::new();
        if let Some(id) = &e.id {
            a.push_str(&format!(" id=\"{}\"", num(id)));
        }
        if !e.classes.is_empty() {
            let cls: Vec<String> = e.classes.iter().map(|c| num(c)).collect();
            a.push_str(&format!(" {}=\"{}\"", if self.jsx { "className" } else { "class" }, cls.join(" ")));
        }
        let given: Vec<&str> = e.attrs.iter().map(|(k, _)| k.as_str()).collect();
        for (k, v) in default_attrs(&tag).iter().filter(|(k, _)| !given.contains(k) && e.attrs.is_empty()) {
            let k = if self.jsx && *k == "for" { "htmlFor" } else { k };
            a.push_str(&format!(" {k}=\"{}\"", if v.is_empty() { "|" } else { v }));
        }
        for (k, v) in &e.attrs {
            let k = if self.jsx && k == "for" { "htmlFor".to_string() } else { k.clone() };
            match v {
                Some(v) => a.push_str(&format!(" {k}=\"{}\"", if v.is_empty() { "|".to_string() } else { num(v) })),
                None => a.push_str(&format!(" {k}=\"|\"")),
            }
        }
        if VOID.contains(&tag.as_str()) {
            self.lines.push(format!("{pad}<{tag}{a}{}>", if self.jsx { " /" } else { "" }));
            return;
        }
        let text = e.text.as_deref().map(num).unwrap_or_default();
        if e.children.is_empty() {
            let inner = if text.is_empty() { "|".to_string() } else { text };
            self.lines.push(format!("{pad}<{tag}{a}>{inner}</{tag}>"));
            return;
        }
        self.lines.push(format!("{pad}<{tag}{a}>{text}"));
        self.nodes(&e.children, Some(&tag), depth + 1, (i, n));
        self.lines.push(format!("{pad}</{tag}>"));
    }
}

const HTML5: &str = "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n\t<meta charset=\"UTF-8\">\n\t<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n\t<title>Document</title>\n</head>\n<body>\n\t|\n</body>\n</html>";

/// An HTML abbreviation expanded (`|` where the cursor goes), lines after
/// the first indented by `base`, each level by `indent`; None if it isn't
/// one. `jsx`: className and htmlFor, self-closing void tags.
pub fn expand_html(abbr: &str, indent: &str, base: &str, jsx: bool) -> Option<String> {
    if abbr == "!" || abbr == "html:5" {
        return Some(HTML5.replace('\t', indent).replace('\n', &format!("\n{base}")));
    }
    let chars: Vec<char> = abbr.chars().collect();
    let mut p = P { s: &chars, i: 0 };
    let tree = p.list()?;
    if p.i != chars.len() {
        return None;
    }
    let mut o = Out { indent, jsx, lines: Vec::new() };
    o.nodes(&tree, None, 0, (0, 1));
    if o.lines.is_empty() {
        return None;
    }
    // (Only the first | is the cursor's; the rest go.)
    let text = o.lines.join(&format!("\n{base}"));
    // (Nothing to fill in: the cursor after it.)
    let Some(first) = text.find('|') else { return Some(format!("{text}|")) };
    Some(format!("{}|{}", &text[..first], text[first + 1..].replace('|', "")))
}

/// Whether a word before the cursor in HTML is worth expanding on Tab: it
/// uses Emmet's syntax, or it's a known tag (a plain word stays a word).
pub fn html_worthy(abbr: &str) -> bool {
    if abbr == "!" {
        return true;
    }
    if abbr.chars().any(|c| ">+^*#.[{(".contains(c)) {
        return true;
    }
    TAGS.contains(&abbr) || abbr.strip_prefix("lorem").is_some_and(|r| r.chars().all(|c| c.is_ascii_digit()))
}

/// The abbreviation just before `col` in `line` (char index): where it
/// starts. Brackets, braces and quotes inside it may hold spaces.
pub fn html_abbr_start(line: &str, col: usize) -> Option<usize> {
    let c: Vec<char> = line.chars().collect();
    let col = col.min(c.len());
    let mut i = col;
    let mut depth = 0i32;
    while i > 0 {
        let ch = c[i - 1];
        match ch {
            ']' | '}' | ')' => depth += 1,
            '[' | '{' | '(' => {
                if depth == 0 && ch != '(' {
                    return None;
                }
                depth -= 1;
            }
            _ => {}
        }
        if depth == 0 && (ch.is_whitespace() || ch == '<' || ch == '"' || ch == '\'' || ch == '=' || ch == '`' || ch == ';') {
            break;
        }
        // (`>` after a tag's end: text after it, not an operator.)
        if depth == 0 && ch == '>' && i >= 2 && matches!(c[i - 2], '"' | '\'' | '/') {
            break;
        }
        i -= 1;
    }
    (i < col && depth == 0).then_some(i)
}

// ---- CSS -----------------------------------------------------------------------------

/// Abbreviation -> property.
const PROPS: &[(&str, &str)] = &[
    ("m", "margin"), ("mt", "margin-top"), ("mr", "margin-right"), ("mb", "margin-bottom"), ("ml", "margin-left"),
    ("p", "padding"), ("pt", "padding-top"), ("pr", "padding-right"), ("pb", "padding-bottom"), ("pl", "padding-left"),
    ("w", "width"), ("h", "height"), ("maw", "max-width"), ("mah", "max-height"), ("miw", "min-width"), ("mih", "min-height"),
    ("t", "top"), ("r", "right"), ("b", "bottom"), ("l", "left"), ("z", "z-index"), ("op", "opacity"),
    ("fz", "font-size"), ("fw", "font-weight"), ("ff", "font-family"), ("lh", "line-height"), ("ls", "letter-spacing"),
    ("c", "color"), ("bgc", "background-color"), ("bg", "background"), ("bgi", "background-image"), ("bd", "border"),
    ("bdt", "border-top"), ("bdb", "border-bottom"), ("bdrs", "border-radius"), ("bdc", "border-color"), ("bxsh", "box-shadow"),
    ("gap", "gap"), ("g", "gap"), ("fx", "flex"), ("fxd", "flex-direction"), ("fxw", "flex-wrap"), ("fxg", "flex-grow"), ("fxs", "flex-shrink"),
    ("ord", "order"), ("gtc", "grid-template-columns"), ("gtr", "grid-template-rows"), ("trs", "transition"), ("tf", "transform"),
    ("ti", "text-indent"), ("ov", "overflow"), ("ovx", "overflow-x"), ("ovy", "overflow-y"),
];

/// Abbreviations that are a whole declaration (keyword values).
const KEYWORDS: &[(&str, &str)] = &[
    ("d", "display: block"), ("db", "display: block"), ("dn", "display: none"), ("di", "display: inline"), ("dib", "display: inline-block"),
    ("df", "display: flex"), ("dif", "display: inline-flex"), ("dg", "display: grid"), ("dig", "display: inline-grid"),
    ("pos", "position: relative"), ("posr", "position: relative"), ("posa", "position: absolute"), ("posf", "position: fixed"), ("poss", "position: sticky"),
    ("tac", "text-align: center"), ("tal", "text-align: left"), ("tar", "text-align: right"), ("taj", "text-align: justify"),
    ("tdn", "text-decoration: none"), ("tdu", "text-decoration: underline"), ("ttu", "text-transform: uppercase"), ("ttl", "text-transform: lowercase"),
    ("fwb", "font-weight: bold"), ("fwn", "font-weight: normal"), ("fsi", "font-style: italic"),
    ("jcc", "justify-content: center"), ("jcsb", "justify-content: space-between"), ("jcsa", "justify-content: space-around"), ("jcfs", "justify-content: flex-start"), ("jcfe", "justify-content: flex-end"),
    ("aic", "align-items: center"), ("ais", "align-items: stretch"), ("aifs", "align-items: flex-start"), ("aife", "align-items: flex-end"), ("aib", "align-items: baseline"),
    ("fxdc", "flex-direction: column"), ("fxdr", "flex-direction: row"), ("fxww", "flex-wrap: wrap"),
    ("ovh", "overflow: hidden"), ("ova", "overflow: auto"), ("ovs", "overflow: scroll"), ("curp", "cursor: pointer"), ("cur", "cursor: pointer"),
    ("fll", "float: left"), ("flr", "float: right"), ("fln", "float: none"), ("clb", "clear: both"),
    ("bxzbb", "box-sizing: border-box"), ("vh", "visibility: hidden"), ("wsnw", "white-space: nowrap"), ("usn", "user-select: none"),
    ("bdn", "border: none"), ("bd+", "border: 1px solid #000"),
];

/// `prop:value` keywords (`d:f`, `pos:a`, `ta:c` ...): the key's letters.
fn colon_keyword(abbr: &str) -> Option<&'static str> {
    let (p, v) = abbr.split_once(':')?;
    let joined = format!("{p}{v}");
    KEYWORDS.iter().find(|(k, _)| *k == joined).map(|(_, d)| *d)
}

/// Unitless properties (a bare number stays bare).
const UNITLESS: &[&str] = &["z-index", "opacity", "line-height", "flex", "flex-grow", "flex-shrink", "order", "font-weight"];

fn css_value(prop: &str, v: &str) -> Option<String> {
    if let Some(hex) = v.strip_prefix('#') {
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) || hex.is_empty() || hex.len() > 6 {
            return None;
        }
        return Some(match hex.len() {
            1 => format!("#{}", hex.repeat(3)),
            2 => format!("#{}", hex.repeat(3)),
            _ => format!("#{hex}"),
        });
    }
    // Numbers, `-` between them (`--`: the next is negative).
    let mut parts = Vec::new();
    let mut rest = v;
    while !rest.is_empty() {
        let neg = rest.starts_with('-');
        let body = if neg { &rest[1..] } else { rest };
        let end = body.find('-').unwrap_or(body.len());
        let (num, tail) = body.split_at(end);
        let split = num.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(num.len());
        let (n, unit) = num.split_at(split);
        if n.is_empty() || n.parse::<f64>().is_err() {
            return None;
        }
        let n = if n.starts_with('.') { format!("0{n}") } else { n.to_string() };
        let unit = match unit {
            "" if n == "0" || UNITLESS.contains(&prop) => "",
            "" => "px",
            "p" => "%",
            "e" => "em",
            "r" => "rem",
            "x" => "ex",
            "w" => "vw",
            "h" => "vh",
            u if ["px", "em", "rem", "vh", "vw", "pt", "ch", "s", "ms", "deg"].contains(&u) => u,
            _ => return None,
        };
        parts.push(format!("{}{n}{unit}", if neg { "-" } else { "" }));
        rest = tail.strip_prefix('-').unwrap_or(tail);
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// One CSS abbreviation as a declaration (no `;`).
fn css_one(abbr: &str) -> Option<String> {
    let (abbr, important) = match abbr.strip_suffix('!') {
        Some(a) => (a, " !important"),
        None => (abbr, ""),
    };
    if let Some(d) = KEYWORDS.iter().find(|(k, _)| *k == abbr).map(|(_, d)| *d).or_else(|| colon_keyword(abbr)) {
        return Some(format!("{d}{important}"));
    }
    // A property's letters, then its value: the longest that fits.
    let split = abbr.find(|c: char| c.is_ascii_digit() || c == '#' || c == '-' || c == '.' || c == ':').unwrap_or(abbr.len());
    let (key, val) = abbr.split_at(split);
    let val = val.strip_prefix(':').unwrap_or(val);
    let prop = PROPS.iter().find(|(k, _)| *k == key).map(|(_, p)| *p)?;
    if val.is_empty() {
        let v = match prop {
            "background-image" => "url(|)",
            "border" => "1px solid #000",
            "transition" => "all 0.3s ease",
            _ => "|",
        };
        return Some(format!("{prop}: {v}{important}"));
    }
    Some(format!("{prop}: {}{important}", css_value(prop, val)?))
}

/// A CSS abbreviation (several with `+`) expanded, lines after the first
/// indented by `base`; None if it isn't one.
pub fn expand_css(abbr: &str, base: &str) -> Option<String> {
    if abbr.is_empty() {
        return None;
    }
    // ("bd+" is one abbreviation; elsewhere + joins.)
    let parts: Vec<String> = if abbr == "bd+" { vec![abbr.to_string()] } else { abbr.split('+').map(str::to_string).collect() };
    let decls: Option<Vec<String>> = parts.iter().map(|p| css_one(p).map(|d| format!("{d};"))).collect();
    let text = decls?.join(&format!("\n{base}"));
    Some(if text.contains('|') { text } else { format!("{text}|") })
}

/// The CSS abbreviation just before `col`: where it starts.
pub fn css_abbr_start(line: &str, col: usize) -> Option<usize> {
    let c: Vec<char> = line.chars().collect();
    let col = col.min(c.len());
    let mut i = col;
    while i > 0 && (c[i - 1].is_ascii_alphanumeric() || "#.:-+!%".contains(c[i - 1])) {
        i -= 1;
    }
    // (Not a value being typed: `color: re` stays.)
    let before: String = c[..i].iter().collect();
    if before.trim_end().ends_with(':') {
        return None;
    }
    (i < col).then_some(i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(a: &str) -> String {
        expand_html(a, "  ", "", false).unwrap()
    }

    #[test]
    fn html() {
        assert_eq!(h("ul>li.item*3"), "<ul>\n  <li class=\"item\">|</li>\n  <li class=\"item\"></li>\n  <li class=\"item\"></li>\n</ul>");
        assert_eq!(h("nav#top>a[href=/]{Home}+a{About}"), "<nav id=\"top\">\n  <a href=\"/\">Home</a>\n  <a href=\"|\">About</a>\n</nav>");
        assert_eq!(h("div>p^span"), "<div>\n  <p>|</p>\n</div>\n<span></span>");
        assert_eq!(h("(dt+dd)*2"), "<dt>|</dt>\n<dd></dd>\n<dt></dt>\n<dd></dd>");
        assert_eq!(h("ul>.x"), "<ul>\n  <li class=\"x\">|</li>\n</ul>");
        assert_eq!(h("li.n$*2"), "<li class=\"n1\">|</li>\n<li class=\"n2\"></li>");
        assert_eq!(h("li{$$@-}*3"), "<li>03</li>\n<li>02</li>\n<li>01</li>|");
        assert_eq!(h("img"), "<img src=\"|\" alt=\"\">");
        assert_eq!(h("input[type=email]"), "<input type=\"email\">|");
        assert!(h("p>lorem4").contains("Lorem ipsum dolor sit."));
        assert!(h("!").starts_with("<!DOCTYPE html>"));
        assert_eq!(expand_html("label.l+img", "  ", "", true).unwrap(), "<label className=\"l\" htmlFor=\"|\"></label>\n<img src=\"\" alt=\"\" />");
        assert_eq!(expand_html("div>p", "  ", "    ", false).unwrap(), "<div>\n      <p>|</p>\n    </div>");
        assert!(expand_html("a[", "  ", "", false).is_none());
        assert!(html_worthy("ul>li") && html_worthy("div") && !html_worthy("hello"));
        assert_eq!(html_abbr_start("  <p>hi ul>li", 14), Some(8));
        assert_eq!(html_abbr_start("a[title=\"a b\"]", 14), Some(0));
        assert_eq!(html_abbr_start("<div class=\"x\">ul", 17), Some(15));
    }

    #[test]
    fn css() {
        let c = |a: &str| expand_css(a, "").unwrap();
        assert_eq!(c("m10"), "margin: 10px;|");
        assert_eq!(c("m10-20"), "margin: 10px 20px;|");
        assert_eq!(c("m-10"), "margin: -10px;|");
        assert_eq!(c("w100p"), "width: 100%;|");
        assert_eq!(c("fz1.5r"), "font-size: 1.5rem;|");
        assert_eq!(c("df"), "display: flex;|");
        assert_eq!(c("d:f"), "display: flex;|");
        assert_eq!(c("jcsb"), "justify-content: space-between;|");
        assert_eq!(c("c#f"), "color: #fff;|");
        assert_eq!(c("bgc#e0"), "background-color: #e0e0e0;|");
        assert_eq!(c("lh1.5"), "line-height: 1.5;|");
        assert_eq!(c("op.5"), "opacity: 0.5;|");
        assert_eq!(c("p0"), "padding: 0;|");
        assert_eq!(c("m10!"), "margin: 10px !important;|");
        assert_eq!(c("df+aic"), "display: flex;\nalign-items: center;|");
        assert_eq!(c("c"), "color: |;");
        assert!(expand_css("hello", "").is_none());
        assert_eq!(css_abbr_start("  m10", 5), Some(2));
        assert_eq!(css_abbr_start("color: re", 9), None);
    }
}
