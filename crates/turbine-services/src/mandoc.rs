//! What a C library function does, from its man page (man7.org's Linux
//! man-pages: the C standard library and POSIX): its one-line summary,
//! the start of its description and what it returns, for a C/C++ hover
//! that has only the declaration. Asked only for names a system header
//! provides (never the project's own), cached on disk, a "none" kept for
//! names it doesn't have. A name man7.org lacks is looked up in the
//! DJGPP C Library Reference (delorie.com) next: DOS's own functions
//! (dosmemget, __dpmi_int, _farpokeb...).

use std::path::{Path, PathBuf};
use std::time::Duration;

/// The C library's reference pages, by where they're from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// man7.org's Linux man-pages: standard C and POSIX.
    Man7,
    /// The DJGPP C Library Reference (also Borland's conio.h and bios.h).
    Djgpp,
    /// The Open Watcom C Library Reference.
    Watcom,
}

impl Source {
    fn key(self) -> &'static str {
        match self {
            Source::Man7 => "man7",
            Source::Djgpp => "djgpp",
            Source::Watcom => "watcom",
        }
    }
}

/// The references to ask, first the one for the program's compiler.
pub fn sources_for(toolchain: Option<crate::dos::Toolchain>) -> Vec<Source> {
    use crate::dos::Toolchain as T;
    match toolchain {
        None => vec![Source::Man7, Source::Djgpp],
        Some(T::Djgpp) => vec![Source::Djgpp, Source::Man7],
        Some(T::Watcom32 | T::Watcom16) => vec![Source::Watcom, Source::Man7, Source::Djgpp],
        // (Borland's own conio.h and bios.h are DJGPP's too.)
        Some(T::Turbo) => vec![Source::Djgpp, Source::Watcom, Source::Man7],
    }
}

/// What the first of these references that has `name` says, as Markdown.
pub fn summary_from(name: &str, sources: &[Source]) -> Option<String> {
    if name.is_empty() || name.len() > 64 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(5))).build().into();
    sources.iter().find_map(|s| from_source(*s, name, &agent))
}

/// The page's summary as Markdown, if man7.org (or DJGPP's reference) has `name`.
pub fn summary(name: &str) -> Option<String> {
    summary_from(name, &sources_for(None))
}

/// One reference's page for a name, kept on disk (a "none" for a name it
/// hasn't; offline, nothing kept, so it's asked again later).
fn from_source(src: Source, name: &str, agent: &ureq::Agent) -> Option<String> {
    // ("-2": kept since its links to other functions were kept too.)
    let dir = cache_dir().join(format!("{}-2", src.key()));
    let cache = dir.join(format!("{name}.md"));
    if let Ok(t) = std::fs::read_to_string(&cache) {
        return (t != "none").then_some(t);
    }
    let mut failed = false;
    let found = match src {
        Source::Man7 => man7(name, agent, &mut failed),
        Source::Djgpp => djgpp(name, agent, &mut failed),
        Source::Watcom => watcom(name, agent, &mut failed),
    };
    let _ = std::fs::create_dir_all(&dir);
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

fn man7(name: &str, agent: &ureq::Agent, failed: &mut bool) -> Option<String> {
    ["3", "2", "3p"].iter().find_map(|sec| {
        let url = format!("https://man7.org/linux/man-pages/man{sec}/{name}.{sec}.html");
        match agent.get(&url).call() {
            Ok(mut r) => {
                let html = r.body_mut().read_to_string().ok()?;
                to_markdown(&html, name, sec, &url)
            }
            Err(ureq::Error::StatusCode(404)) => None,
            Err(_) => {
                *failed = true;
                None
            }
        }
    })
}

const WATCOM: &str = "https://open-watcom.github.io/open-watcom-v2-wikidocs/clib.html";

/// The Open Watcom reference (one page, read once and kept): the name's part.
fn watcom(name: &str, agent: &ureq::Agent, failed: &mut bool) -> Option<String> {
    let file = cache_dir().join("watcom-clib.html");
    let html = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(_) => {
            let big: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).build().into();
            let _ = agent;
            let t = match big.get(WATCOM).call() {
                Ok(mut r) => r.body_mut().with_config().limit(32 << 20).read_to_string().ok()?,
                Err(_) => {
                    *failed = true;
                    return None;
                }
            };
            let _ = std::fs::create_dir_all(cache_dir());
            let _ = std::fs::write(&file, &t);
            t
        }
    };
    watcom_markdown(&html, name)
}

/// A <dl>'s part of a Watcom entry ("Description:", "Returns:"): its text.
fn watcom_part(entry: &str, what: &str) -> Option<String> {
    let at = entry.find(&format!("<dt>{what}"))?;
    let rest = &entry[at..];
    let start = rest.find("<dd>")? + 4;
    let end = rest[start..].find("</dl>").map_or(rest.len(), |e| e + start);
    Some(plain(&rest[start..end].replace("<br>", "\n")))
}

fn watcom_markdown(html: &str, name: &str) -> Option<String> {
    let at = html.find(&format!("<h2 id=\"{name}\">"))?;
    let rest = &html[at + 4..];
    let entry = &rest[..rest.find("<h2 ").unwrap_or(rest.len())];
    let desc = watcom_part(entry, "Description:")?;
    let mut md = format!("**{name}** — Open Watcom C library\n");
    let mut n = 0;
    for p in paragraphs(&desc) {
        if n > 0 && n + p.len() > 600 {
            break;
        }
        n += p.len();
        md.push_str(&format!("\n{p}\n"));
    }
    if let Some(r) = watcom_part(entry, "Returns:").map(|r| paragraphs(&r)).and_then(|p| p.into_iter().next()) {
        md.push_str(&format!("\n**Returns:** {r}\n"));
    }
    if let Some(r) = watcom_part(entry, "See Also:").map(|r| paragraphs(&r).join(" ")).filter(|r| !r.is_empty()) {
        md.push_str(&format!("\n**See also:** {r}\n"));
    }
    md.push_str(&format!("\n[{name} in the Open Watcom C Library Reference]({WATCOM}#{name})\n"));
    Some(md)
}

/// The C++ standard library's reference: cppreference.com's offline copy
/// (nixpkgs' cppreference-doc - the site itself turns programs away),
/// fetched the first time, its pages indexed by their titles once and kept.
/// The first of `names` it has (std::string_view, std::basic_string_view…):
/// that page's header, its first paragraphs, a link to it on the web.
pub fn cpp_summary(names: &[String]) -> Option<String> {
    let root = cppref_root()?;
    let index = cppref_index(&root)?;
    let (name, rel) = names.iter().find_map(|n| index.lines().find_map(|l| l.split_once('\t').filter(|(k, _)| k == n).map(|(_, r)| (n.clone(), r.to_string()))))?;
    let html = std::fs::read_to_string(root.join(&rel)).ok()?;
    cppref_markdown(&html, &name, &rel)
}

/// The offline reference's folder (html/), built or fetched by Nix once.
fn cppref_root() -> Option<PathBuf> {
    let kept = cache_dir().join("cppreference-path");
    if let Some(p) = std::fs::read_to_string(&kept).ok().map(|t| PathBuf::from(t.trim())).filter(|p| p.exists()) {
        return Some(p);
    }
    let out = std::process::Command::new("nix")
        .args(["--extra-experimental-features", "nix-command flakes", "build", "--no-link", "--print-out-paths", "nixpkgs#cppreference-doc"])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let root = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()).join("share/cppreference/doc/html");
    let _ = std::fs::create_dir_all(cache_dir());
    let _ = std::fs::write(&kept, root.display().to_string());
    root.exists().then_some(root)
}

/// Every C++ page's names (its title's, template arguments dropped) and
/// file: "std::basic_string_view\ten/cpp/string/basic_string_view.html".
fn cppref_index(root: &Path) -> Option<String> {
    let kept = cache_dir().join("cppreference-index.txt");
    if let Ok(t) = std::fs::read_to_string(&kept) {
        return Some(t);
    }
    let mut out = String::new();
    let mut stack = vec![root.join("en/cpp")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).ok()?.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().is_none_or(|x| x != "html") {
                continue;
            }
            let Ok(head) = std::fs::read(&p).map(|b| String::from_utf8_lossy(&b[..b.len().min(4096)]).into_owned()) else { continue };
            let Some(title) = head.split("<title>").nth(1).and_then(|t| t.split(" - cppreference.com").next()) else { continue };
            let rel = p.strip_prefix(root).unwrap_or(&p).display().to_string();
            for name in title.replace("&lt;", "<").replace("&gt;", ">").split(", ") {
                let name = strip_templates(name.trim());
                if name.starts_with("std::") {
                    out.push_str(&format!("{name}\t{rel}\n"));
                }
            }
        }
    }
    let _ = std::fs::write(&kept, &out);
    Some(out)
}

/// std::basic_string_view<CharT,Traits>::size → std::basic_string_view::size.
pub fn strip_templates(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cppref_markdown(html: &str, name: &str, rel: &str) -> Option<String> {
    let body = &html[html.find("id=\"mw-content-text\"")?..];
    let url = format!("https://en.cppreference.com/w/{}", rel.trim_start_matches("en/").trim_end_matches(".html"));
    let mut md = format!("**{name}** — C++ standard library");
    if let Some(h) = body.split("Defined in header <code>").nth(1).and_then(|t| t.split("</code>").next()) {
        md.push_str(&format!(" · {}", plain(h).trim()));
    }
    md.push('\n');
    // (Its first paragraphs: those outside the declaration tables.)
    let mut n = 0;
    let mut at = 0;
    while let Some(i) = body[at..].find("<p>") {
        let start = at + i;
        let Some(end) = body[start..].find("</p>").map(|e| start + e) else { break };
        at = end;
        let before = &body[..start];
        if before.matches("<table").count() > before.matches("</table>").count() {
            continue;
        }
        let p = plain(&body[start + 3..end]).split_whitespace().collect::<Vec<_>>().join(" ");
        if p.len() < 20 {
            continue;
        }
        if n > 0 && n + p.len() > 700 {
            break;
        }
        n += p.len();
        md.push_str(&format!("\n{p}\n"));
    }
    if n == 0 {
        return None;
    }
    md.push_str(&format!("\n[{name} on cppreference.com]({url})\n"));
    Some(md)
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
    let h = &linkify(h);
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

/// Links to other functions' pages ("See section memmove", memmove(3),
/// Watcom's See Also) as Markdown links to their summaries: cref:memmove.
/// Other links: their words only.
fn linkify(h: &str) -> String {
    let mut out = String::new();
    let mut rest = h;
    while let Some(at) = rest.find("<a ").or_else(|| rest.find("<A ")).map(|a| {
        // (Whichever comes first.)
        let b = rest.find("<A ").unwrap_or(usize::MAX);
        let c = rest.find("<a ").unwrap_or(usize::MAX);
        a.min(b).min(c)
    }) {
        out.push_str(&rest[..at]);
        let tag = &rest[at..];
        let Some(close) = tag.find('>') else { break };
        let Some(end) = tag[close..].find("</a>").or_else(|| tag[close..].find("</A>")).map(|e| e + close) else { break };
        let text = &tag[close + 1..end];
        let words = text.replace("&lt;", "<").replace("&gt;", ">");
        let words = words.trim();
        // (A function's name, maybe with its man section: memmove(3).)
        let name = words.split('(').next().unwrap_or("").trim();
        let is_name = !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !text.contains('<');
        if is_name && tag[..close].to_ascii_lowercase().contains("href") {
            out.push_str(&format!("[{words}](cref:{name})"));
        } else {
            out.push_str(text);
        }
        rest = &tag[end + 4..];
    }
    out.push_str(rest);
    out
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
    if let Some(r) = section(html, "SEE_ALSO").map(|r| paragraphs(&r).join(" ")).filter(|r| !r.is_empty()) {
        md.push_str(&format!("\n**See also:** {r}\n"));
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
    fn a_watcom_entry_becomes_a_summary() {
        let html = r##"<h2 id="_dos_getvect"> _dos_getvect </h2>
<dl><dt>Synopsis:<dd><br><tt>#include &lt;dos.h&gt;</tt></dl>
<dl><dt>Description:
<dd>The<tt> _dos_getvect</tt> function gets the current value of interrupt vector number<i> intnum</i>.
</dl>
<dl><dt>Returns:
<dd>A far pointer to the current interrupt handler.
</dl>
<h2 id="_dos_keep"> _dos_keep </h2>"##;
        let md = watcom_markdown(html, "_dos_getvect").unwrap();
        assert!(md.starts_with("**_dos_getvect** — Open Watcom C library\n"), "{md}");
        assert!(md.contains("The _dos_getvect function gets the current value of interrupt vector number intnum."), "{md}");
        assert!(md.contains("**Returns:** A far pointer"), "{md}");
        assert!(watcom_markdown(html, "nope").is_none());
    }

    #[test]
    fn the_compilers_reference_first() {
        use crate::dos::Toolchain as T;
        assert_eq!(sources_for(Some(T::Watcom32))[0], Source::Watcom);
        assert_eq!(sources_for(Some(T::Turbo))[0], Source::Djgpp);
        assert_eq!(sources_for(None)[0], Source::Man7);
    }

    /// (Network.)
    #[test]
    #[ignore]
    fn watcom_dos_getvect() {
        let md = summary_from("_dos_getvect", &[Source::Watcom]).expect("its entry");
        println!("{md}");
        assert!(md.contains("interrupt vector"));
    }

    #[test]
    fn links_to_functions_become_their_summaries() {
        assert_eq!(linkify(r#"use memmove instead. See section <A HREF="libc_521.html#SEC1">memmove</A>."#), "use memmove instead. See section [memmove](cref:memmove).");
        assert_eq!(linkify(r##"<a href="../man3/memmove.3.html">memmove(3)</a>, <a href="#top">top &gt;</a>"##), "[memmove(3)](cref:memmove), top &gt;");
        assert!(plain(r#"See <A HREF="libc_1.html">memmove</A>"#).contains("[memmove](cref:memmove)"));
    }

    #[test]
    fn a_cppreference_page_becomes_a_summary() {
        assert_eq!(strip_templates("std::basic_string_view<CharT,Traits>::size"), "std::basic_string_view::size");
        let html = r##"<div id="mw-content-text"><table class="t-dcl-begin"><tr><td>Defined in header <code><a href="x">&lt;string_view&gt;</a></code></td></tr><tr><td><p>class CharT</p></td></tr></table>
<p>The class template <code>basic_string_view</code> describes an object that can refer to a constant contiguous sequence of <code>CharT</code>.</p>
<p>Several typedefs for common character types are provided.</p></div>"##;
        let md = cppref_markdown(html, "std::basic_string_view", "en/cpp/string/basic_string_view.html").unwrap();
        assert!(md.starts_with("**std::basic_string_view** — C++ standard library · <string_view>\n"), "{md}");
        assert!(md.contains("The class template basic_string_view describes an object") && !md.contains("class CharT\n"), "{md}");
        assert!(md.contains("(https://en.cppreference.com/w/cpp/string/basic_string_view)"));
    }

    /// (The offline reference, fetched: cargo test -- --ignored cppref --nocapture.)
    #[test]
    #[ignore]
    fn cppref_string_view() {
        let md = cpp_summary(&["std::string_view".into(), "std::basic_string_view".into()]).expect("its page");
        println!("{md}");
        assert!(md.contains("contiguous sequence"));
    }

    #[test]
    fn only_plain_names_are_asked() {
        assert_eq!(summary("../etc"), None);
        assert_eq!(summary(""), None);
    }
}
