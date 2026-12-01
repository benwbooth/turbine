//! Snippets in completions, as VS Code's: Turbine's own for common
//! languages, yours (File > Preferences > User Snippets: VS Code's format,
//! ~/.config/turbine/snippets/<language>.json, and *.code-snippets there
//! and in a project's .vscode folder), and the language server's. The
//! variables VS Code has ($TM_FILENAME, $CURRENT_YEAR…) are filled in.

use super::*;
use turbine_services::lsp::CompletionItem;

/// Turbine's own snippets, per language: (language, prefix, body,
/// description).
const BUILT_IN: &[(&str, &str, &str, &str)] = &[
    ("rust", "fn", "fn ${1:name}(${2}) ${3:-> ${4:()} }{\n\t$0\n}", "Function"),
    ("rust", "test", "#[test]\nfn ${1:name}() {\n\t$0\n}", "Test function"),
    ("rust", "impl", "impl ${1:Type} {\n\t$0\n}", "impl block"),
    ("rust", "struct", "#[derive(Debug, Clone)]\nstruct ${1:Name} {\n\t${2:field}: ${3:Type},\n}", "Struct"),
    ("rust", "match", "match ${1:value} {\n\t${2:pattern} => ${3:todo!()},\n\t_ => $0,\n}", "match"),
    ("rust", "for", "for ${1:item} in ${2:iter} {\n\t$0\n}", "for loop"),
    ("c", "main", "int main(int argc, char *argv[]) {\n\t$0\n\treturn 0;\n}", "main"),
    ("c", "for", "for (int ${1:i} = 0; $1 < ${2:n}; $1++) {\n\t$0\n}", "for loop"),
    ("c", "inc", "#include <${1:stdio}.h>", "#include"),
    ("c", "struct", "typedef struct ${1:name} {\n\t$0\n} $1;", "typedef struct"),
    ("cpp", "main", "int main(int argc, char *argv[]) {\n\t$0\n\treturn 0;\n}", "main"),
    ("cpp", "for", "for (${1:auto} ${2:i} = 0; $2 < ${3:n}; ++$2) {\n\t$0\n}", "for loop"),
    ("cpp", "class", "class ${1:Name} {\npublic:\n\t$1();\n\t~$1();\n\nprivate:\n\t$0\n};", "class"),
    ("python", "def", "def ${1:name}(${2}):\n\t${0:pass}", "Function"),
    ("python", "class", "class ${1:Name}:\n\tdef __init__(self${2}):\n\t\t${0:pass}", "Class"),
    ("python", "main", "if __name__ == \"__main__\":\n\t${0:main()}", "if __name__ == \"__main__\""),
    ("python", "for", "for ${1:item} in ${2:items}:\n\t${0:pass}", "for loop"),
    ("javascript", "fn", "function ${1:name}(${2}) {\n\t$0\n}", "Function"),
    ("javascript", "af", "(${1}) => {\n\t$0\n}", "Arrow function"),
    ("javascript", "log", "console.log($0);", "console.log"),
    ("typescript", "fn", "function ${1:name}(${2}): ${3:void} {\n\t$0\n}", "Function"),
    ("typescript", "log", "console.log($0);", "console.log"),
    ("typescript", "interface", "interface ${1:Name} {\n\t$0\n}", "Interface"),
    ("go", "func", "func ${1:name}(${2}) ${3:error} {\n\t$0\n}", "Function"),
    ("go", "iferr", "if err != nil {\n\treturn ${1:err}\n}", "if err != nil"),
    ("go", "main", "package main\n\nfunc main() {\n\t$0\n}", "main"),
    ("bash", "if", "if [[ ${1:condition} ]]; then\n\t$0\nfi", "if"),
    ("bash", "for", "for ${1:x} in ${2:list}; do\n\t$0\ndone", "for loop"),
    ("bash", "fn", "${1:name}() {\n\t$0\n}", "Function"),
    ("basic", "sub", "SUB ${1:Name} (${2})\n\t$0\nEND SUB", "SUB"),
    ("basic", "function", "FUNCTION ${1:Name} (${2}) AS ${3:INTEGER}\n\t$0\nEND FUNCTION", "FUNCTION"),
    ("basic", "for", "FOR ${1:i} = ${2:1} TO ${3:10}\n\t$0\nNEXT $1", "FOR … NEXT"),
    ("markdown", "link", "[${1:text}](${2:url})", "Link"),
    ("markdown", "code", "```${1:lang}\n$0\n```", "Code block"),
];

/// A snippet file's snippets (VS Code's JSON, its // comments allowed):
/// (prefixes, body, description, the languages it's for).
fn read_file(p: &Path) -> Vec<(Vec<String>, String, String, Vec<String>)> {
    let Ok(text) = std::fs::read_to_string(p) else { return Vec::new() };
    let clean: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    let Ok(Value::Object(m)) = serde_json::from_str::<Value>(&clean) else { return Vec::new() };
    m.iter()
        .filter_map(|(name, v)| {
            let prefixes: Vec<String> = match &v["prefix"] {
                Value::String(s) => vec![s.clone()],
                Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                _ => return None,
            };
            let body = match &v["body"] {
                Value::String(s) => s.clone(),
                Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("\n"),
                _ => return None,
            };
            let desc = v["description"].as_str().unwrap_or(name).to_string();
            let scope = v["scope"].as_str().map(|s| s.split(',').map(|x| x.trim().to_string()).collect()).unwrap_or_default();
            Some((prefixes, body, desc, scope))
        })
        .collect()
}

/// Where your snippets are kept.
pub(super) fn user_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
    base.join("turbine").join("snippets")
}

/// VS Code's name for a language, where Turbine's differs (its snippet
/// files go by VS Code's: shellscript.json, typescriptreact.json).
fn vscode_lang(lang: &str) -> &str {
    match lang {
        "bash" => "shellscript",
        "tsx" => "typescriptreact",
        "c-sharp" => "csharp",
        l => l,
    }
}

/// Every snippet for a language, as completion items.
pub(super) fn for_language(lang: &str, root: &Path) -> Vec<CompletionItem> {
    let mut out: Vec<CompletionItem> = Vec::new();
    let item = |prefix: &str, body: &str, desc: &str| CompletionItem {
        label: prefix.to_string(),
        insert: body.to_string(),
        detail: format!("{desc} (snippet)"),
        kind: 15,
        start: None,
        filter: None,
        snippet: true,
    };
    // (The C ones serve C++ too, as C's are C++'s.)
    for (l, prefix, body, desc) in BUILT_IN {
        if *l == lang || (lang == "cpp" && *l == "c" && !BUILT_IN.iter().any(|b| b.0 == "cpp" && b.1 == *prefix)) {
            out.push(item(prefix, body, desc));
        }
    }
    let dir = user_dir();
    let mut files: Vec<(PathBuf, bool)> = vec![(dir.join(format!("{lang}.json")), false), (dir.join(format!("{}.json", vscode_lang(lang))), false)];
    // (Yours here; the project's on its host.)
    if let Ok(rd) = std::fs::read_dir(&dir) {
        files.extend(rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "code-snippets")).map(|p| (p, true)));
    }
    if let Ok(rd) = turbine_host::fs::read_dir(root.join(".vscode")) {
        files.extend(rd.into_iter().map(|e| e.path).filter(|p| p.extension().is_some_and(|e| e == "code-snippets")).map(|p| (p, true)));
    }
    files.dedup();
    for (f, scoped) in files {
        for (prefixes, body, desc, scope) in read_file(&f) {
            // (A .code-snippets file says which languages; none: all.)
            if scoped && !scope.is_empty() && !scope.iter().any(|s| s == lang || s == vscode_lang(lang)) {
                continue;
            }
            for p in prefixes {
                // (Yours win over Turbine's of the same prefix.)
                out.retain(|i| i.label != p);
                out.push(item(&p, &body, &desc));
            }
        }
    }
    out
}

impl Workbench {
    /// A snippet variable's value (VS Code's), for the front editor.
    pub(super) fn snippet_var(&self, name: &str) -> Option<String> {
        let w = self.windows.last()?;
        let path = w.ed.doc.path.clone();
        let (line, _) = w.ed.cursor_line_col();
        let now = chrono_now();
        Some(match name {
            "TM_SELECTED_TEXT" | "SELECTION" => w.ed.selected_text()?,
            "TM_CURRENT_LINE" => w.ed.doc.line(line),
            "TM_CURRENT_WORD" => self.word_at_cursor(),
            "TM_LINE_INDEX" => line.to_string(),
            "TM_LINE_NUMBER" => (line + 1).to_string(),
            "TM_FILENAME" => path?.file_name()?.to_string_lossy().into_owned(),
            "TM_FILENAME_BASE" => path?.file_stem()?.to_string_lossy().into_owned(),
            "TM_DIRECTORY" => path?.parent()?.display().to_string(),
            "TM_FILEPATH" => path?.display().to_string(),
            "RELATIVE_FILEPATH" => {
                let p = path?;
                p.strip_prefix(&self.shell.explorer.root).unwrap_or(&p).display().to_string()
            }
            "WORKSPACE_NAME" => self.shell.explorer.root.file_name()?.to_string_lossy().into_owned(),
            "WORKSPACE_FOLDER" => self.shell.explorer.root.display().to_string(),
            "CLIPBOARD" => self.clipboard.clone(),
            "LINE_COMMENT" => w.ed.line_comment.clone()?,
            "BLOCK_COMMENT_START" => w.ed.block_comment.clone()?.0,
            "BLOCK_COMMENT_END" => w.ed.block_comment.clone()?.1,
            "CURRENT_YEAR" => format!("{:04}", now.0),
            "CURRENT_YEAR_SHORT" => format!("{:02}", now.0 % 100),
            "CURRENT_MONTH" => format!("{:02}", now.1),
            "CURRENT_DATE" => format!("{:02}", now.2),
            "CURRENT_HOUR" => format!("{:02}", now.3),
            "CURRENT_MINUTE" => format!("{:02}", now.4),
            "CURRENT_SECOND" => format!("{:02}", now.5),
            "CURRENT_SECONDS_UNIX" => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs().to_string(),
            "RANDOM" => format!("{:06}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.subsec_nanos() % 1_000_000),
            "RANDOM_HEX" => format!("{:06x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.subsec_nanos() & 0xFF_FFFF),
            _ => return None,
        })
    }

    /// Put a snippet (its syntax) in place of from..to in the front editor.
    pub(super) fn insert_snippet_text(&mut self, from: usize, to: usize, body: &str) {
        let s = turbine_ui::editor::snippet::parse(body, &|v| self.snippet_var(v));
        // (Tabs in a snippet's body: the file's own indent step.)
        let Some(w) = self.windows.last_mut() else { return };
        let unit = w.ed.indent_unit();
        let s = indent_tabs(s, &unit);
        w.ed.insert_snippet(from, to, &s);
    }

    /// File > Preferences > User Snippets: your snippets for the front
    /// file's language, made with an example the first time.
    pub(super) fn edit_user_snippets(&mut self) {
        let lang = self.windows.last().and_then(|w| w.lang.clone()).unwrap_or_else(|| "global".into());
        let dir = user_dir();
        let _ = std::fs::create_dir_all(&dir);
        let p = if lang == "global" { dir.join("global.code-snippets") } else { dir.join(format!("{}.json", vscode_lang(&lang))) };
        if !p.exists() {
            let example = format!(
                "{{\n\t// Your {lang} snippets, as VS Code's: the prefix you type, the body\n\t// ($1, ${{2:default}} and $0 are where Tab goes), a description.\n\t\"Print\": {{\n\t\t\"prefix\": \"pr\",\n\t\t\"body\": [\"print($1)\", \"$0\"],\n\t\t\"description\": \"Print something\"\n\t}}\n}}\n"
            );
            let _ = std::fs::write(&p, example);
        }
        self.open_path(&p);
    }
}

/// A snippet's tabs (at a line's start) as the file indents.
fn indent_tabs(s: turbine_ui::editor::snippet::Snippet, unit: &str) -> turbine_ui::editor::snippet::Snippet {
    if unit == "\t" {
        return s;
    }
    let mut text = String::new();
    let mut map: Vec<usize> = Vec::with_capacity(s.text.chars().count() + 1);
    let mut at_start = true;
    for ch in s.text.chars() {
        map.push(text.chars().count());
        if ch == '\t' && at_start {
            text.push_str(unit);
        } else {
            text.push(ch);
            at_start = ch == '\n';
        }
    }
    map.push(text.chars().count());
    let stops = s.stops.iter().map(|&(n, a, b)| (n, map[a], map[b])).collect();
    turbine_ui::editor::snippet::Snippet { text, stops }
}

/// (year, month, day, hour, minute, second), local time.
fn chrono_now() -> (i64, u32, u32, u32, u32, u32) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as libc::time_t).unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: localtime_r writes only into tm.
    if unsafe { libc::localtime_r(&secs, &mut tm) }.is_null() {
        return (1970, 1, 1, 0, 0, 0);
    }
    (tm.tm_year as i64 + 1900, tm.tm_mon as u32 + 1, tm.tm_mday as u32, tm.tm_hour as u32, tm.tm_min as u32, tm.tm_sec as u32)
}
