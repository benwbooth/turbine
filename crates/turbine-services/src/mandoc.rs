//! What a C library function does, from its man page (man7.org's Linux
//! man-pages: the C standard library and POSIX): its one-line summary,
//! the start of its description and what it returns, for a C/C++ hover
//! that has only the declaration. Asked only for names a system header
//! provides (never the project's own), cached on disk, a "none" kept for
//! names it doesn't have. A name man7.org lacks is looked up in the
//! DJGPP C Library Reference (delorie.com) next: DOS's own functions
//! (dosmemget, __dpmi_int, _farpokeb...).

use std::path::PathBuf;
use std::time::Duration;

/// The page's summary as Markdown, if man7.org has one for `name`.
pub fn summary(name: &str) -> Option<String> {
    if name.is_empty() || name.len() > 64 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    // (".2": kept since the DJGPP reference was asked too.)
    let cache = cache_dir().join(format!("{name}.2.md"));
    if let Ok(t) = std::fs::read_to_string(&cache) {
        return (t != "none").then_some(t);
    }
    // (A page missing is a 404; anything else - offline - isn't kept as "none".)
    let mut failed = false;
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(3))).build().into();
    let found = ["3", "2", "3p"].iter().find_map(|sec| {
        let url = format!("https://man7.org/linux/man-pages/man{sec}/{name}.{sec}.html");
        match agent.get(&url).call() {
            Ok(mut r) => {
                let html = r.body_mut().read_to_string().ok()?;
                to_markdown(&html, name, sec, &url)
            }
            Err(ureq::Error::StatusCode(404)) => None,
            Err(_) => {
                failed = true;
                None
            }
        }
    });
    let found = found.or_else(|| if failed { None } else { djgpp(name, &agent, &mut failed) });
    let _ = std::fs::create_dir_all(cache_dir());
    match &found {
        Some(md) => {
            let _ = std::fs::write(&cache, md);
        }
        None if !failed => {
            let _ = std::fs::write(&cache, "none");
        }
        None => {}
    }
    found
}

const DJGPP: &str = "https://www.delorie.com/djgpp/doc/libc/";

/// The DJGPP reference's page for a function (its index read once, kept).
fn djgpp(name: &str, agent: &ureq::Agent, failed: &mut bool) -> Option<String> {
    let index = cache_dir().join("djgpp-index.txt");
    let list = match std::fs::read_to_string(&index) {
        Ok(t) => t,
        Err(_) => {
            let toc = match agent.get(&format!("{DJGPP}libc_toc.html")).call() {
                Ok(mut r) => r.body_mut().read_to_string().ok()?,
                Err(_) => {
                    *failed = true;
                    return None;
                }
            };
            let t = djgpp_index(&toc);
            let _ = std::fs::create_dir_all(cache_dir());
            let _ = std::fs::write(&index, &t);
            t
        }
    };
    let page = list.lines().find_map(|l| l.split_once('\t').filter(|(n, _)| *n == name).map(|(_, p)| p.to_string()))?;
    let url = format!("{DJGPP}{page}");
    match agent.get(&url).call() {
        Ok(mut r) => djgpp_markdown(&r.body_mut().read_to_string().ok()?, name, &url),
        Err(_) => {
            *failed = true;
            None
        }
    }
}

/// The table of contents' functions: "name\tlibc_N.html" lines.
fn djgpp_index(toc: &str) -> String {
    let mut out = String::new();
    for part in toc.split("HREF=\"").skip(1) {
        let Some((page, rest)) = part.split_once("\">") else { continue };
        let Some((name, _)) = rest.split_once("</A>") else { continue };
        if page.starts_with("libc_") && !page.contains('#') && !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            out.push_str(&format!("{name}\t{page}\n"));
        }
    }
    out
}

/// A part of a DJGPP page: the text under its <H3> heading.
fn djgpp_part(html: &str, heading: &str) -> Option<String> {
    let at = html.find(&format!("<H3> {heading}"))?;
    let rest = &html[at..];
    let body = &rest[rest.find("</H3>")? + 5..];
    let end = body.find("<H3>").or_else(|| body.find("<HR")).unwrap_or(body.len());
    // (Its examples as code.)
    let part = body[..end].replace("<pre>", "\n\n```c\n").replace("\n</pre>", "\n```\n\n").replace("</pre>", "\n```\n\n");
    Some(plain(&part))
}

fn djgpp_markdown(html: &str, name: &str, url: &str) -> Option<String> {
    let desc = djgpp_part(html, "Description")?;
    let mut md = format!("**{name}** — DJGPP C library");
    // (Portability: neither ANSI C nor POSIX - DOS's own.)
    if let Some(p) = djgpp_part(html, "Portability") {
        let words: Vec<&str> = p.split_whitespace().collect();
        let no = |what: &str| words.windows(2).any(|w| w[0].contains(what) && w[1] == "No") || words.iter().position(|w| w.contains(what)).and_then(|i| words.get(i + 1..i + 3)).is_some_and(|n| n.contains(&"No"));
        if no("C") && no("POSIX") {
            md.push_str(" (DOS only)");
        }
    }
    md.push('\n');
    let mut n = 0;
    for p in paragraphs(&desc) {
        if n > 0 && n + p.len() > 600 {
            break;
        }
        n += p.len();
        md.push_str(&format!("\n{p}\n"));
    }
    if let Some(r) = djgpp_part(html, "Return Value").map(|r| paragraphs(&r)).and_then(|p| p.into_iter().next()) {
        md.push_str(&format!("\n**Returns:** {r}\n"));
    }
    md.push_str(&format!("\n[{name} in the DJGPP C Library Reference]({url})\n"));
    Some(md)
}

static CACHE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Keep the pages somewhere else (tests).
pub fn set_cache_dir(dir: PathBuf) {
    if let Ok(mut c) = CACHE.lock() {
        *c = Some(dir);
    }
}

fn cache_dir() -> PathBuf {
    if let Some(d) = CACHE.lock().ok().and_then(|c| c.clone()) {
        return d;
    }
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache"));
    base.join("turbine/man")
}

/// A section's text (its <pre> after the heading with this id), tags gone.
fn section(html: &str, id: &str) -> Option<String> {
    let at = html.find(&format!("id=\"{id}\""))?;
    let rest = &html[at..];
    let start = rest.find("<pre>")? + 5;
    let end = rest[start..].find("</pre>")? + start;
    Some(plain(&rest[start..end]))
}

/// HTML to text: tags dropped, entities read.
fn plain(h: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in h.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&nbsp;", " ").replace("&amp;", "&")
}

/// Paragraphs (blank-line separated), each joined into one line.
fn paragraphs(t: &str) -> Vec<String> {
    t.split("\n\n")
        .map(|p| if p.trim_start().starts_with("```") { p.trim().to_string() } else { p.split_whitespace().collect::<Vec<_>>().join(" ") })
        .filter(|p| !p.is_empty() && p != "```")
        .collect()
}

fn to_markdown(html: &str, name: &str, sec: &str, url: &str) -> Option<String> {
    let title = section(html, "NAME")?;
    let what = title.split_once(" - ").map(|(_, w)| w).unwrap_or(&title).split_whitespace().collect::<Vec<_>>().join(" ");
    let mut md = format!("**{name}({sec})** — {what}\n");
    // (The description's first paragraphs, a few hundred characters.)
    if let Some(d) = section(html, "DESCRIPTION") {
        let mut n = 0;
        for p in paragraphs(&d) {
            if n > 0 && n + p.len() > 600 {
                break;
            }
            n += p.len();
            md.push_str(&format!("\n{p}\n"));
        }
    }
    if let Some(r) = section(html, "RETURN_VALUE").map(|r| paragraphs(&r)).and_then(|p| p.into_iter().next()) {
        md.push_str(&format!("\n**Returns:** {r}\n"));
    }
    md.push_str(&format!("\n[{name}({sec}) on man7.org]({url})\n"));
    Some(md)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_becomes_a_summary() {
        let html = r##"<h2><a id="NAME" href="#NAME"></a>NAME</h2><pre>
       printf, fprintf - formatted
       output conversion
</pre>
<h2><a id="DESCRIPTION" href="#DESCRIPTION"></a>DESCRIPTION</h2><pre>
       The functions in the <b>printf</b>() family produce output
       according to a <i>format</i>.

       Second &lt;para&gt;.
</pre>
<h2><a id="RETURN_VALUE" href="#RETURN_VALUE"></a>RETURN VALUE</h2><pre>
       The number of bytes printed.

       On error, negative.
</pre>"##;
        let md = to_markdown(html, "printf", "3", "https://man7.org/x").unwrap();
        assert!(md.starts_with("**printf(3)** — formatted output conversion\n"), "{md}");
        assert!(md.contains("The functions in the printf() family produce output according to a format."), "{md}");
        assert!(md.contains("Second <para>."), "{md}");
        assert!(md.contains("**Returns:** The number of bytes printed.\n"), "{md}");
        assert!(md.contains("[printf(3) on man7.org](https://man7.org/x)"));
    }

    /// (Network: cargo test -p turbine-services -- --ignored man7 --nocapture.)
    #[test]
    #[ignore]
    fn man7_printf() {
        let md = summary("printf").expect("printf's page");
        println!("{md}");
        assert!(md.contains("formatted output conversion"));
    }

    #[test]
    fn a_djgpp_page_becomes_a_summary() {
        let toc = r##"<A NAME="TOC881" HREF="libc_190.html">dosmemget</A>
<A NAME="TOC1" HREF="libc_1.html">1. Introduction</A>"##;
        assert_eq!(djgpp_index(toc), "dosmemget\tlibc_190.html\n");
        let html = r##"<H2> dosmemget </H2>
<H3> Syntax  </H3><P><pre>void dosmemget(int offset, int length, void *buffer);</pre></P><P>
<H3> Description   </H3>
<P>
This function transfers data from MS-DOS's conventional memory space to
the program's virtual address space.
</P><P>
<H3> Return Value  </H3>
<P>
None.
</P><P>
<H3> Portability   </H3>
<P><TABLE><TR><TD>ANSI/ISO C</TD></TD><TD> No</TR><TR><TD>POSIX</TD></TD><TD> No</TR></TABLE><P>
<H3> Example   </H3>"##;
        let md = djgpp_markdown(html, "dosmemget", "https://x/libc_190.html").unwrap();
        assert!(md.starts_with("**dosmemget** — DJGPP C library (DOS only)\n"), "{md}");
        assert!(md.contains("transfers data from MS-DOS's conventional memory space to the program's virtual address space."), "{md}");
        assert!(md.contains("**Returns:** None."), "{md}");
    }

    /// (Network.)
    #[test]
    #[ignore]
    fn djgpp_dosmemget() {
        let md = summary("dosmemget").expect("its page");
        println!("{md}");
        assert!(md.contains("conventional memory"));
    }

    #[test]
    fn only_plain_names_are_asked() {
        assert_eq!(summary("../etc"), None);
        assert_eq!(summary(""), None);
    }
}
