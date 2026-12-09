//! What a file is, as tessh's viewer tells (by its first bytes, then its
//! name): text Turbine edits, or pictures, PDFs, media, office documents,
//! archives and other binaries the desktop's own app shows (xdg-open).

use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text,
    Image,
    Pdf,
    Archive,
    /// Media, office documents, fonts…: an app of their own shows them.
    Outside,
    Binary,
}

fn head(p: &Path) -> Vec<u8> {
    turbine_host::fs::read_head(p, 8192).unwrap_or_default()
}

/// Text in any encoding: no NUL bytes (but UTF-16), and few control
/// characters. (Unlike tessh's rule, bytes that aren't UTF-8 are fine:
/// they're a code page Turbine decodes.)
pub fn is_text(b: &[u8]) -> bool {
    if b.starts_with(&[0xff, 0xfe]) || b.starts_with(&[0xfe, 0xff]) {
        return true;
    }
    if matches!(turbine_text::encoding::detect(b).0, turbine_text::encoding::TextEncoding::Utf16Le | turbine_text::encoding::TextEncoding::Utf16Be) {
        return true;
    }
    if b.contains(&0) {
        return false;
    }
    let ctl = b.iter().filter(|&&c| c < 0x20 && !matches!(c, b'\n' | b'\r' | b'\t' | 0x0c | 0x1b | 0x08 | 0x1a)).count();
    ctl * 20 <= b.len().max(1)
}

const OUTSIDE: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "opus", "wav", "m4a", "aac", "wma", "aiff", "mid", "midi", "mp4", "m4v", "mkv", "webm", "avi", "mov", "wmv", "flv", "mpg",
    "mpeg", "3gp", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "odg", "rtf", "epub", "mobi", "djvu", "ttf", "otf", "woff", "woff2", "tif",
    "tiff", "heic", "heif", "avif", "ico", "psd", "xcf", "kra", "blend", "dmg", "exe", "msi", "sqlite", "db", "png", "jpg", "jpeg", "gif", "webp", "bmp",
];

pub fn classify(p: &Path) -> Kind {
    let b = head(p);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if b.starts_with(b"\x89PNG") || b.starts_with(&[0xff, 0xd8, 0xff]) || b.starts_with(b"GIF8") || (b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP")) || (b.starts_with(b"BM") && ext == "bmp") {
        return Kind::Image;
    }
    if b.starts_with(b"%PDF") {
        return Kind::Pdf;
    }
    if b.starts_with(b"PK\x03\x04") || b.starts_with(b"PK\x05\x06") {
        return if OUTSIDE.contains(&ext.as_str()) { Kind::Outside } else { Kind::Archive };
    }
    let compressed = b.starts_with(&[0x1f, 0x8b]) || b.starts_with(b"BZh") || b.starts_with(&[0xfd, b'7', b'z', b'X', b'Z', 0]) || b.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]);
    if compressed || b.starts_with(&[b'7', b'z', 0xbc, 0xaf, 0x27, 0x1c]) || b.starts_with(b"Rar!") || b.get(257..262) == Some(b"ustar") {
        return Kind::Archive;
    }
    if matches!(ext.as_str(), "iso" | "7z" | "rar" | "cab" | "deb" | "rpm" | "cpio" | "tar" | "tgz" | "txz") {
        return Kind::Archive;
    }
    if is_text(&b) {
        return Kind::Text;
    }
    if OUTSIDE.contains(&ext.as_str()) { Kind::Outside } else { Kind::Binary }
}

/// Open a file in the desktop's app for it, detached (it outlives Turbine).
pub fn open_outside(p: &Path) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    let prog = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let p = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let mut c = std::process::Command::new(prog);
    c.arg(&p).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    c.spawn().map(|_| ())
}

/// An installed desktop application that can open a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesktopApp {
    pub name: String,
    pub exec: String,
    pub desktop_id: String,
}

/// Split an Exec= line (or user command) into argv and substitute freedesktop
/// `%f`/`%F`/`%u`/`%U` placeholders with `p` (appending `p` if none appeared).
pub fn split_exec_args(exec: &str, p: &Path) -> Vec<String> {
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let path_str = abs.to_string_lossy().into_owned();
    let mut raw = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) if c == q => quote = None,
            Some('"') if c == '\\' => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            Some(_) => cur.push(c),
            None if c == '\'' || c == '"' => quote = Some(c),
            None if c == '\\' => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            None if c.is_whitespace() => {
                if !cur.is_empty() {
                    raw.push(std::mem::take(&mut cur));
                }
            }
            None => cur.push(c),
        }
    }
    if !cur.is_empty() {
        raw.push(cur);
    }
    let mut out = Vec::with_capacity(raw.len() + 1);
    let mut inserted = false;
    for tok in raw {
        if matches!(tok.as_str(), "%i" | "%c" | "%k" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m") {
            continue;
        }
        if matches!(tok.as_str(), "%f" | "%F" | "%u" | "%U") {
            out.push(path_str.clone());
            inserted = true;
            continue;
        }
        let mut expanded = String::with_capacity(tok.len());
        let mut it = tok.chars().peekable();
        while let Some(c) = it.next() {
            if c == '%' {
                match it.peek().copied() {
                    Some('f' | 'F' | 'u' | 'U') => {
                        it.next();
                        expanded.push_str(&path_str);
                        inserted = true;
                    }
                    Some('%') => {
                        it.next();
                        expanded.push('%');
                    }
                    Some('i' | 'c' | 'k' | 'd' | 'D' | 'n' | 'N' | 'v' | 'm') => {
                        it.next();
                    }
                    _ => expanded.push(c),
                }
            } else {
                expanded.push(c);
            }
        }
        if !expanded.is_empty() {
            out.push(expanded);
        }
    }
    if !out.is_empty() && !inserted {
        out.push(path_str);
    }
    out
}

/// Open `p` with a desktop Exec= string or custom command, detached.
pub fn open_with_exec(exec: &str, p: &Path) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    let args = split_exec_args(exec, p);
    let Some((prog, rest)) = args.split_first() else {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "empty command"));
    };
    let mut c = std::process::Command::new(prog);
    c.args(rest).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    c.spawn().map(|_| ())
}

fn guess_mime(p: &Path) -> String {
    if p.is_dir() {
        return "inode/directory".into();
    }
    if let Ok(out) = std::process::Command::new("xdg-mime").args(["query", "filetype"]).arg(p).output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "html" | "htm" => "text/html",
        "md" => "text/markdown",
        "json" => "application/json",
        "xml" => "application/xml",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "mkv" => "video/x-matroska",
        "zip" => "application/zip",
        _ => "text/plain",
    }
    .into()
}

fn default_desktop_id(mime: &str) -> Option<String> {
    let out = std::process::Command::new("xdg-mime").args(["query", "default", mime]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

fn xdg_app_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dh) = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))) {
        dirs.push(dh.join("applications"));
    }
    let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    for d in data_dirs.split(':').filter(|s| !s.is_empty()) {
        dirs.push(std::path::PathBuf::from(d).join("applications"));
    }
    dirs
}

/// Discover installed desktop apps that can open `p`, default app first.
pub fn apps_for(p: &Path) -> Vec<DesktopApp> {
    let mime = guess_mime(p);
    let default_id = default_desktop_id(&mime);
    let dirs = xdg_app_dirs();
    apps_for_in(&mime, default_id.as_deref(), &dirs)
}

fn apps_for_in(mime: &str, default_id: Option<&str>, dirs: &[std::path::PathBuf]) -> Vec<DesktopApp> {
    let major = mime.split('/').next().unwrap_or("");
    let wild = format!("{major}/*");
    let mut seen_ids = std::collections::HashSet::new();
    let mut found: Vec<(u8, DesktopApp)> = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(id) = path.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
            if !seen_ids.insert(id.clone()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let (mut in_entry, mut name, mut exec, mut mimes, mut kind, mut hidden, mut term) = (false, None, None, Vec::new(), None, false, false);
            for line in text.lines() {
                let l = line.trim();
                if l.starts_with('[') && l.ends_with(']') {
                    in_entry = l == "[Desktop Entry]";
                    continue;
                }
                if !in_entry || l.is_empty() || l.starts_with('#') {
                    continue;
                }
                let Some((k, v)) = l.split_once('=') else { continue };
                match k.trim() {
                    "Name" if name.is_none() => name = Some(v.trim().to_string()),
                    "Exec" if exec.is_none() => exec = Some(v.trim().to_string()),
                    "Type" => kind = Some(v.trim().to_string()),
                    "NoDisplay" | "Hidden" if v.trim().eq_ignore_ascii_case("true") => hidden = true,
                    "Terminal" if v.trim().eq_ignore_ascii_case("true") => term = true,
                    "MimeType" => mimes.extend(v.split(';').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)),
                    _ => {}
                }
            }
            if hidden || term || kind.as_deref().is_some_and(|k| k != "Application") {
                continue;
            }
            let (Some(name), Some(exec)) = (name, exec) else { continue };
            let rank = if default_id == Some(id.as_str()) {
                0
            } else if mimes.iter().any(|m| m == mime) {
                1
            } else if mimes.iter().any(|m| m == &wild || m == "*/*" || (major == "text" && m == "text/plain")) {
                2
            } else {
                continue;
            };
            found.push((rank, DesktopApp { name, exec, desktop_id: id }));
        }
    }
    found.sort_by(|(ra, a), (rb, b)| ra.cmp(rb).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    let mut seen_pair = std::collections::HashSet::new();
    found.into_iter().map(|(_, a)| a).filter(|a| seen_pair.insert((a.name.clone(), a.exec.clone()))).collect()
}

/// A hex dump (offset, 16 bytes, and what they read as), the first 1 MB.
pub fn hex_dump(p: &Path) -> String {
    let bytes = turbine_host::fs::read(p).unwrap_or_default();
    let shown = &bytes[..bytes.len().min(1 << 20)];
    let mut out = String::with_capacity(shown.len() * 4 + 64);
    for (i, row) in shown.chunks(16).enumerate() {
        out.push_str(&format!("{:08x}  ", i * 16));
        for j in 0..16 {
            match row.get(j) {
                Some(b) => out.push_str(&format!("{b:02x} ")),
                None => out.push_str("   "),
            }
            if j == 7 {
                out.push(' ');
            }
        }
        out.push(' ');
        out.extend(row.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '·' }));
        out.push('\n');
    }
    if bytes.len() > shown.len() {
        out.push_str(&format!("… {} more bytes\n", bytes.len() - shown.len()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        let dir = std::env::temp_dir().join(format!("turbine-kind-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let w = |n: &str, b: &[u8]| {
            std::fs::write(dir.join(n), b).unwrap();
            classify(&dir.join(n))
        };
        assert_eq!(w("a.png", b"\x89PNG\r\n\x1a\n\0\0"), Kind::Image);
        assert_eq!(w("a.pdf", b"%PDF-1.7\n"), Kind::Pdf);
        assert_eq!(w("a.docx", b"PK\x03\x04rest"), Kind::Outside);
        assert_eq!(w("a.zip", b"PK\x03\x04rest"), Kind::Archive);
        assert_eq!(w("dos.txt", b"\xc9\xcd\xcd\xbb hi \xba\r\n"), Kind::Text);
        assert_eq!(w("u16.txt", "hi there you".encode_utf16().flat_map(|u| u.to_le_bytes()).collect::<Vec<_>>().as_slice()), Kind::Text);
        assert_eq!(w("a.bin", &[0, 1, 2, 3, 0, 0, 7, 8, 0, 0]), Kind::Binary);
        assert!(hex_dump(&dir.join("a.bin")).starts_with("00000000  00 01 02 03"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn exec_arg_splitting_and_desktop_discovery() {
        let p = Path::new("/tmp/my file.txt");
        assert_eq!(split_exec_args("gimp %F", p), vec!["gimp", "/tmp/my file.txt"]);
        assert_eq!(split_exec_args("code --reuse-window", p), vec!["code", "--reuse-window", "/tmp/my file.txt"]);
        assert_eq!(split_exec_args("env FOO='bar baz' app %i --file=%f %%", p), vec!["env", "FOO=bar baz", "app", "--file=/tmp/my file.txt", "%"]);

        let dir = std::env::temp_dir().join(format!("turbine-apps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.desktop"), "[Desktop Entry]\nType=Application\nName=Alpha\nExec=alpha %f\nMimeType=text/plain;text/markdown;\n").unwrap();
        std::fs::write(dir.join("b.desktop"), "[Desktop Entry]\nType=Application\nName=Beta\nExec=beta %U\nMimeType=text/markdown;\n").unwrap();
        std::fs::write(dir.join("hidden.desktop"), "[Desktop Entry]\nType=Application\nName=Hidden\nExec=h %f\nNoDisplay=true\nMimeType=text/markdown;\n").unwrap();
        std::fs::write(dir.join("img.desktop"), "[Desktop Entry]\nType=Application\nName=Img\nExec=img %f\nMimeType=image/png;\n").unwrap();
        let apps = apps_for_in("text/markdown", Some("b.desktop"), &[dir.clone()]);
        assert_eq!(apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), vec!["Beta", "Alpha"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// What a file is by its name alone (no reading it): for tooltips.
pub fn kind_by_name(p: &Path) -> Option<&'static str> {
    let ext = p.extension()?.to_string_lossy().to_lowercase();
    Some(match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "tif" | "tiff" | "avif" | "heic" | "svg" => "Picture",
        "pdf" => "PDF document",
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" | "mid" | "midi" => "Sound",
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "wmv" | "m4v" => "Video",
        "zip" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "zst" | "7z" | "rar" | "deb" | "rpm" | "iso" => "Archive",
        "doc" | "docx" | "odt" | "rtf" => "Document",
        "xls" | "xlsx" | "ods" => "Spreadsheet",
        "ppt" | "pptx" | "odp" => "Presentation",
        "ttf" | "otf" | "woff" | "woff2" => "Font",
        "exe" | "msi" | "appimage" | "so" | "dll" | "o" | "a" => "Program",
        "txt" | "text" | "log" => "Text",
        _ => return None,
    })
}
