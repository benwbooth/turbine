//! What Helix knows about each language (a digest of its languages.toml,
//! MPL-2.0, made by scripts/helix-languages.py): language servers, comment
//! tokens, the indent unit, auto-pairs, file types, project roots, a
//! formatter and a debugger. Turbine's own tables come first; this is
//! what every other language falls back on.

use serde_json::Value;
use std::sync::OnceLock;

fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("helix_languages.json")).unwrap_or(Value::Null))
}

fn lang(name: &str) -> Option<&'static Value> {
    data().get(name)
}

fn strs(v: &'static Value) -> Vec<&'static str> {
    v.as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default()
}

/// The language servers Helix runs for a language: each one's command and
/// arguments.
pub fn servers(name: &str) -> Vec<Vec<&'static str>> {
    lang(name).and_then(|l| l["servers"].as_array()).map(|a| a.iter().map(strs).filter(|c| !c.is_empty()).collect()).unwrap_or_default()
}

/// A line comment's token.
pub fn comment(name: &str) -> Option<&'static str> {
    lang(name)?["comment"].as_str()
}

/// A block comment's start and end.
pub fn block_comment(name: &str) -> Option<(&'static str, &'static str)> {
    let b = strs(&lang(name)?["block"]);
    (b.len() == 2).then(|| (b[0], b[1]))
}

/// One level of indentation (spaces, or a tab).
pub fn indent_unit(name: &str) -> Option<&'static str> {
    lang(name)?["indent"].as_str()
}

/// The pairs that close themselves.
pub fn pairs(name: &str) -> Option<&'static [(char, char)]> {
    static P: OnceLock<std::sync::Mutex<std::collections::HashMap<String, &'static [(char, char)]>>> = OnceLock::new();
    let m = P.get_or_init(Default::default);
    if let Some(p) = m.lock().ok()?.get(name) {
        return Some(p);
    }
    let list: Vec<(char, char)> = lang(name)?["pairs"]
        .as_array()?
        .iter()
        .filter_map(|p| {
            let p = strs(p);
            Some((p.first()?.chars().next()?, p.get(1)?.chars().next()?))
        })
        .collect();
    let leaked: &'static [(char, char)] = Box::leak(list.into_boxed_slice());
    m.lock().ok()?.insert(name.to_string(), leaked);
    Some(leaked)
}

/// A formatter's command (reads the file on stdin, writes it formatted).
pub fn formatter(name: &str) -> Option<Vec<&'static str>> {
    let f = strs(&lang(name)?["formatter"]);
    (!f.is_empty()).then_some(f)
}

/// Files that mark a project's root.
pub fn roots(name: &str) -> Vec<&'static str> {
    lang(name).map(|l| strs(&l["roots"])).unwrap_or_default()
}

/// A debug adapter's command and arguments, and its transport ("stdio"
/// or "tcp").
pub fn debugger(name: &str) -> Option<(Vec<&'static str>, &'static str)> {
    let d = &lang(name)?["debugger"];
    let mut argv = vec![d["command"].as_str()?];
    argv.extend(strs(&d["args"]));
    Some((argv, d["transport"].as_str().unwrap_or("stdio")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn helix_knows_every_languages_basics() {
        assert_eq!(super::servers("tcl"), Vec::<Vec<&str>>::new());
        assert!(super::servers("gdscript").is_empty() || !super::servers("gdscript")[0].is_empty());
        assert_eq!(super::servers("haskell")[0][0], "haskell-language-server-wrapper");
        assert_eq!(super::comment("tcl"), Some("#"));
        assert_eq!(super::block_comment("haskell"), Some(("{-", "-}")));
        assert_eq!(super::indent_unit("haskell"), Some("  "));
        assert!(super::pairs("rust").is_some_and(|p| p.contains(&('(', ')'))));
    }
}
