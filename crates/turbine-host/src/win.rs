//! Windows hosts over SSH (Windows' own OpenSSH server). Turbine keeps a
//! Windows path as its SFTP server writes it, `/C:/Users/me/project`, so it
//! joins and has parents like any other; programs there get it back as
//! `C:\Users\me\project`.
//!
//! Commands go to the host's default shell (PowerShell, or cmd, which then
//! starts PowerShell) as a PowerShell script, Base64 so that neither
//! shell's quoting touches it. A program is started from there by .NET
//! with the exact command line Windows programs read (and its input and
//! output the connection's own, byte for byte).

use std::path::{Path, PathBuf};

/// The default shell sshd runs commands with there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WinShell {
    PowerShell,
    Cmd,
}

/// A path a Windows program wrote (`C:\x\y`, `C:/x/y`, `/c:/x`) as Turbine
/// keeps it: `/C:/x/y`. Any other path as it is.
pub fn host_path(s: &str) -> PathBuf {
    let s = s.trim_end_matches(['\r', '\n']);
    let b = s.as_bytes();
    let drive = |i: usize| b.len() > i + 1 && b[i].is_ascii_alphabetic() && b[i + 1] == b':' && (b.len() == i + 2 || b[i + 2] == b'\\' || b[i + 2] == b'/');
    if drive(0) {
        let rest = s[2..].replace('\\', "/");
        return PathBuf::from(format!("/{}:{}", (b[0] as char).to_ascii_uppercase(), if rest.is_empty() { "/" } else { &rest }));
    }
    if b.first() == Some(&b'/') && drive(1) {
        return PathBuf::from(format!("/{}{}", (b[1] as char).to_ascii_uppercase(), s[2..].replace('\\', "/")));
    }
    PathBuf::from(s)
}

/// `/C:/x/y` as Windows writes it (`C:\x\y`); None for anything else.
pub fn win_path(s: &str) -> Option<String> {
    let b = s.as_bytes();
    if b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' && (b.len() == 3 || b[3] == b'/') {
        let rest = s[3..].replace('/', "\\");
        return Some(format!("{}:{}", (b[1] as char).to_ascii_uppercase(), if rest.is_empty() { "\\" } else { &rest }));
    }
    None
}

/// An argument for a Windows program: a path of Turbine's as Windows
/// writes it (alone, or after `--opt=`).
pub fn win_arg(a: &str) -> String {
    if let Some(w) = win_path(a) {
        return w;
    }
    if let Some((k, v)) = a.split_once('=') {
        if let Some(w) = win_path(v) {
            return format!("{k}={w}");
        }
    }
    a.to_string()
}

pub fn win_path_of(p: &Path) -> String {
    let s = p.to_string_lossy();
    win_path(&s).unwrap_or_else(|| s.replace('/', "\\"))
}

/// Quoted for PowerShell (single quotes; its curly ones count too).
pub fn ps_quote(s: &str) -> String {
    let mut o = String::from("'");
    for c in s.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            o.push(c);
        }
        o.push(c);
    }
    o.push('\'');
    o
}

/// One argument of a Windows command line (as the C runtime splits it).
pub fn cmdline_arg(a: &str) -> String {
    if !a.is_empty() && !a.contains([' ', '\t', '\n', '\x0b', '"']) {
        return a.to_string();
    }
    let mut o = String::from("\"");
    let mut slashes = 0;
    for c in a.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                o.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                o.push('"');
                slashes = 0;
            }
            _ => {
                o.extend(std::iter::repeat_n('\\', slashes));
                o.push(c);
                slashes = 0;
            }
        }
    }
    o.extend(std::iter::repeat_n('\\', slashes * 2));
    o.push('"');
    o
}

/// Every script starts so: no progress noise on stderr, UTF-8 out.
pub const PRELUDE: &str = "$ProgressPreference='SilentlyContinue'; try { [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false } catch {}\n";

/// A script's lines to go to `cwd` and set variables.
pub fn setup(cwd: Option<&Path>, env: &[(String, String)]) -> String {
    let mut s = String::from(PRELUDE);
    if let Some(d) = cwd {
        s.push_str(&format!("try {{ Set-Location -LiteralPath {} -ErrorAction Stop }} catch {{ [Console]::Error.WriteLine($_.ToString()); exit 127 }}\n[Environment]::CurrentDirectory = (Get-Location).ProviderPath\n", ps_quote(&win_path_of(d))));
    }
    for (k, v) in env {
        s.push_str(&format!("Set-Item -LiteralPath {} -Value {}\n", ps_quote(&format!("env:{k}")), ps_quote(&win_arg(v))));
    }
    s
}

/// A script that runs a program (found on PATH, or a path) with these
/// arguments exactly, its input and output the connection's, and ends
/// with its exit code.
pub fn run_program(program: &str, args: &[String]) -> String {
    let prog = win_arg(program);
    let line = args.iter().map(|a| cmdline_arg(&win_arg(a))).collect::<Vec<_>>().join(" ");
    format!(
        "$f = {p}\nif (-not ($f -match '[\\\\/:]')) {{ $c = Get-Command -CommandType Application -Name $f -ErrorAction SilentlyContinue | Select-Object -First 1; if (-not $c) {{ [Console]::Error.WriteLine(\"$f`: not found\"); exit 127 }}; $f = $c.Source }}\n$a = {a}\n$si = New-Object Diagnostics.ProcessStartInfo\n$si.UseShellExecute = $false\n$si.WorkingDirectory = (Get-Location).ProviderPath\nif ($f -match '\\.(cmd|bat)$') {{ $si.FileName = $env:ComSpec; $si.Arguments = '/d /s /c \"\"' + $f + '\" ' + $a + '\"' }} else {{ $si.FileName = $f; $si.Arguments = $a }}\ntry {{ $p = [Diagnostics.Process]::Start($si) }} catch {{ [Console]::Error.WriteLine($_.ToString()); exit 126 }}\n$p.WaitForExit()\nexit $p.ExitCode\n",
        p = ps_quote(&prog),
        a = ps_quote(&line),
    )
}

/// A script that runs a line of PowerShell, ending with its result.
pub fn run_line(line: &str) -> String {
    // (A program's failure is its exit code; a cmdlet's, 1.)
    format!("{line}\n$ok = $?\nif (-not $ok -and $LASTEXITCODE) {{ exit $LASTEXITCODE }}\nif (-not $ok) {{ exit 1 }}\nexit 0\n")
}

/// The command line for sshd that runs a script under its default shell.
pub fn remote_command(shell: WinShell, script: &str) -> String {
    let b64 = base64(&script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect::<Vec<u8>>());
    match shell {
        // (Its own quoting never sees the script: only Base64 in quotes.)
        WinShell::PowerShell => format!("& ([scriptblock]::Create([Text.Encoding]::Unicode.GetString([Convert]::FromBase64String('{b64}'))))"),
        WinShell::Cmd => format!("powershell -NoProfile -NonInteractive -EncodedCommand {b64}"),
    }
}

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_paths_and_quoting() {
        assert_eq!(host_path("C:\\Users\\me"), PathBuf::from("/C:/Users/me"));
        assert_eq!(host_path("c:/x/y\r\n"), PathBuf::from("/C:/x/y"));
        assert_eq!(host_path("/c:/x"), PathBuf::from("/C:/x"));
        assert_eq!(host_path("/C:\\Users\\me"), PathBuf::from("/C:/Users/me"));
        assert_eq!(host_path("D:"), PathBuf::from("/D:/"));
        assert_eq!(host_path("/home/me"), PathBuf::from("/home/me"));
        assert_eq!(host_path("rel\\x"), PathBuf::from("rel\\x"));
        assert_eq!(win_path("/C:/Users/me").as_deref(), Some("C:\\Users\\me"));
        assert_eq!(win_path("/C:").as_deref(), Some("C:\\"));
        assert_eq!(win_path("/home"), None);
        assert_eq!(win_arg("--root=/D:/p"), "--root=D:\\p");
        assert_eq!(ps_quote("it's"), "'it''s'");
        assert_eq!(cmdline_arg("plain"), "plain");
        assert_eq!(cmdline_arg(""), "\"\"");
        assert_eq!(cmdline_arg("a b"), "\"a b\"");
        assert_eq!(cmdline_arg("say \"hi\""), "\"say \\\"hi\\\"\"");
        assert_eq!(cmdline_arg("C:\\dir with space\\"), "\"C:\\dir with space\\\\\"");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"M"), "TQ==");
        assert!(remote_command(WinShell::PowerShell, "x").starts_with("& ([scriptblock]"));
        assert!(remote_command(WinShell::Cmd, "x").starts_with("powershell -NoProfile"));
    }
}
