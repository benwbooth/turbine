//! `turbine serve`: the workbench in a browser. It runs here, where the
//! files are (or on its SSH host, as any window does); the page
//! (web/, Rust built to WebAssembly) draws its screen and sends back keys,
//! the mouse, pastes and its size, over a WebSocket.
//!
//! What goes to the page is the screen's changed rows, as runs of cells in
//! one style. Every page open on it shows the same window (the last to
//! resize sets its size).
//!
//! It listens on 127.0.0.1 unless told otherwise, and only a page that has
//! the token (printed at start, kept in a cookie after) gets in: the
//! window can run anything its user can.

use crate::workbench::Workbench;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use turbine_ui::event::{Button, Event, Key, KeyEvent, KeyKind, Mods, MouseEvent, MouseKind};
use turbine_ui::{App, Point, Surface};

/// What a page sends.
#[derive(Debug, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Up {
    Size { w: i32, h: i32 },
    Key { k: String, c: String, m: u8, #[serde(default)] r: bool, #[serde(default)] up: bool },
    Text { s: String },
    Paste { s: String },
    Mouse { k: String, b: i16, x: i32, y: i32, m: u8, #[serde(default)] dx: i32, #[serde(default)] dy: i32 },
}

enum In {
    Open(u64, Sender<String>),
    Msg(Up),
    Gone(u64),
}

/// Where the page's files are: TURBINE_WEB_DIR, beside the program
/// (share/turbine/web), or the source tree's web/dist.
pub fn web_dir() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = std::env::var_os("TURBINE_WEB_DIR").map(PathBuf::from).into_iter().collect();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(bin) = exe.parent() {
            c.push(bin.join("../share/turbine/web"));
        }
    }
    c.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/dist")));
    c.into_iter().find(|d| d.join("turbine_web_bg.wasm").is_file())
}

/// The token a page needs: TURBINE_WEB_TOKEN's (a service's, kept
/// between runs), else a new random one.
fn token() -> (String, bool) {
    if let Some(t) = std::env::var("TURBINE_WEB_TOKEN").ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
        return (t, true);
    }
    (random_token(), false)
}

fn random_token() -> String {
    let mut b = [0u8; 16];
    if std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).is_err() {
        // (No urandom: the clock and the process, which is weaker.)
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0) ^ (std::process::id() as u128) << 64;
        b = n.to_le_bytes();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Serve the workbench on `addr`. When it quits, `again` makes a fresh
/// one on the same address (pages see "restarting" and then it): a
/// server's Turbine never just stops.
pub fn serve(addr: &str, mut wb: Workbench, mut again: impl FnMut() -> Workbench) -> io::Result<()> {
    let listener = TcpListener::bind(addr)?;
    let local = listener.local_addr()?;
    let (tok, fixed) = token();
    let dir = web_dir();
    let host = if local.ip().is_unspecified() { "localhost".to_string() } else { local.ip().to_string() };
    if fixed {
        eprintln!("turbine: serving on http://{host}:{}/ (sign in with TURBINE_WEB_TOKEN)", local.port());
    } else {
        eprintln!("turbine: serving on http://{host}:{}/?token={tok}", local.port());
    }
    if dir.is_none() {
        eprintln!("turbine: the web page isn't built (web/build.sh), or TURBINE_WEB_DIR isn't set");
    }
    let (tx, rx) = channel::<In>();
    let t2 = tok.clone();
    std::thread::spawn(move || {
        let mut next_id = 1u64;
        for stream in listener.incoming().flatten() {
            let (tx, tok, dir) = (tx.clone(), t2.clone(), dir.clone());
            let id = next_id;
            next_id += 1;
            std::thread::spawn(move || {
                let _ = handle(stream, id, &tok, dir.as_deref(), tx);
            });
        }
    });
    let mut pages: HashMap<u64, (Sender<String>, bool)> = HashMap::new();
    let mut size = (120, 36);
    loop {
        if !run(&mut wb, &rx, &mut pages, &mut size)? {
            return Ok(());
        }
        // (Its open files and unsaved text kept, as any Turbine's on quitting.)
        wb.save_session(true);
        drop(wb);
        eprintln!("turbine: quit; starting again");
        wb = again();
        // (Every page gets the new one's whole screen.)
        for (_, fresh) in pages.values_mut() {
            *fresh = true;
        }
    }
}

/// One request: the page and its files, or the WebSocket.
fn handle(stream: TcpStream, id: u64, tok: &str, dir: Option<&std::path::Path>, tx: Sender<In>) -> io::Result<()> {
    // (Looked at, not read: the WebSocket handshake reads it itself.)
    let mut buf = vec![0u8; 8192];
    let start = Instant::now();
    let head = loop {
        let n = stream.peek(&mut buf)?;
        if let Some(end) = buf[..n].windows(4).position(|w| w == b"\r\n\r\n") {
            break String::from_utf8_lossy(&buf[..end]).into_owned();
        }
        if n == buf.len() || start.elapsed() > Duration::from_secs(5) || n == 0 {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let mut lines = head.lines();
    let mut req = lines.next().unwrap_or("").split(' ');
    let (method, target) = (req.next().unwrap_or(""), req.next().unwrap_or("/"));
    let headers: HashMap<String, String> = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string())).collect();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let q_token = query.split('&').find_map(|kv| kv.strip_prefix("token=")).map(url_decode);
    let c_token = headers.get("cookie").and_then(|c| c.split(';').find_map(|kv| kv.trim().strip_prefix("turbine_token=")));
    let by_cookie = c_token.is_some_and(|c| same_secret(c, tok));
    let by_query = q_token.as_deref().is_some_and(|q| same_secret(q.trim(), tok));
    let authorized = by_cookie || by_query;
    // (A wrong token costs a moment: guessing one is slow.)
    if !authorized && (q_token.is_some() || c_token.is_some()) {
        std::thread::sleep(Duration::from_millis(750));
    }
    if path == "/ws" {
        // (Only from this server's own page: another site can't drive it.
        // Behind a proxy the page's host is the one it forwards.)
        let same = headers.get("origin").is_none_or(|o| {
            ["host", "x-forwarded-host"].iter().filter_map(|h| headers.get(*h)).any(|h| o.ends_with(&format!("//{h}")))
        });
        if !authorized || !same {
            return respond(stream, head.len(), "403 Forbidden", "text/plain", b"no token", None);
        }
        return socket(stream, id, tx);
    }
    if method != "GET" {
        return respond(stream, head.len(), "405 Method Not Allowed", "text/plain", b"", None);
    }
    match path {
        "/" | "/index.html" => {
            if !authorized {
                let page = sign_in(q_token.is_some());
                return respond(stream, head.len(), "401 Unauthorized", "text/html; charset=utf-8", page.as_bytes(), None);
            }
            // Kept a year; Secure where the page came over HTTPS (a proxy's).
            let https = headers.get("x-forwarded-proto").is_some_and(|p| p.eq_ignore_ascii_case("https"));
            let cookie = format!("turbine_token={tok}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Strict{}", if https { "; Secure" } else { "" });
            // (Signed in by the address: on to the plain one, so the token
            // isn't left in the address bar or the history.)
            if by_query {
                return redirect(stream, head.len(), "/", &cookie);
            }
            let page: &[u8] = if dir.is_some() { INDEX.as_bytes() } else { NOT_BUILT.as_bytes() };
            respond(stream, head.len(), "200 OK", "text/html; charset=utf-8", page, Some(&cookie))
        }
        // The fonts the page draws with (the desktop app's): plain names only.
        f if f.starts_with("/fonts/") && f[7..].ends_with(".ttf") && !f[7..].contains(['/', '\\']) && !f[7..].starts_with('.') => {
            let Some(d) = dir else { return respond(stream, head.len(), "404 Not Found", "text/plain", b"", None) };
            match std::fs::read(d.join(&f[1..])) {
                Ok(b) => respond(stream, head.len(), "200 OK", "font/ttf", &b, None),
                Err(_) => respond(stream, head.len(), "404 Not Found", "text/plain", b"", None),
            }
        }
        "/turbine_web.js" | "/turbine_web_bg.wasm" => {
            let Some(d) = dir else { return respond(stream, head.len(), "404 Not Found", "text/plain", b"", None) };
            let ty = if path.ends_with(".wasm") { "application/wasm" } else { "text/javascript" };
            match std::fs::read(d.join(&path[1..])) {
                Ok(b) => respond(stream, head.len(), "200 OK", ty, &b, None),
                Err(_) => respond(stream, head.len(), "404 Not Found", "text/plain", b"", None),
            }
        }
        _ => respond(stream, head.len(), "404 Not Found", "text/plain", b"", None),
    }
}

/// Whether two secrets are equal, taking as long whatever they share.
fn same_secret(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// A query value: %XX and + undone.
fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex) {
            (b'+', _) => out.push(b' '),
            (b'%', Some(v)) => {
                out.push(v);
                i += 2;
            }
            (c, _) => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The sign-in page: the token asked for (a form, no script).
fn sign_in(wrong: bool) -> String {
    let note = if wrong { "<p class=wrong>That isn't the token.</p>" } else { "" };
    format!(
        "<!doctype html><html lang=en><head><meta charset=utf-8><meta name=viewport content=\"width=device-width, initial-scale=1\"><title>Turbine</title>\
<style>body{{background:#0000aa;color:#fff;font:16px monospace;display:flex;min-height:100vh;margin:0;align-items:center;justify-content:center}}\
form{{background:#aaa;color:#000;padding:20px 28px;border:3px double #fff;box-shadow:8px 8px #000}}h1{{font-size:16px;margin:0 0 12px}}\
input{{font:16px monospace;width:22em;padding:4px}}button{{font:16px monospace;margin-top:12px;padding:2px 14px}}.wrong{{color:#a00}}</style></head>\
<body><form method=get action=/><h1>Turbine</h1>{note}<label>Token<br><input name=token type=password autofocus autocomplete=current-password></label><br>\
<button>Sign in</button><p>It's the one <code>turbine serve</code> printed, or TURBINE_WEB_TOKEN.</p></form></body></html>"
    )
}

fn redirect(mut stream: TcpStream, head_len: usize, to: &str, cookie: &str) -> io::Result<()> {
    let mut skip = vec![0u8; head_len + 4];
    let _ = stream.read_exact(&mut skip);
    let h = format!("HTTP/1.1 303 See Other\r\nLocation: {to}\r\nSet-Cookie: {cookie}\r\nContent-Length: 0\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n");
    stream.write_all(h.as_bytes())?;
    stream.flush()
}

fn respond(mut stream: TcpStream, head_len: usize, status: &str, ty: &str, body: &[u8], cookie: Option<&str>) -> io::Result<()> {
    // (The request, read now that it's answered.)
    let mut skip = vec![0u8; head_len + 4];
    let _ = stream.read_exact(&mut skip);
    let mut h = format!("HTTP/1.1 {status}\r\nContent-Type: {ty}\r\nContent-Length: {}\r\nCache-Control: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: frame-ancestors 'none'\r\nReferrer-Policy: no-referrer\r\n", body.len(), if ty.starts_with("font/") { "public, max-age=86400" } else { "no-store" });
    if let Some(c) = cookie {
        h.push_str(&format!("Set-Cookie: {c}\r\n"));
    }
    h.push_str("\r\n");
    stream.write_all(h.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

/// A page's WebSocket: what it sends to the workbench, frames back.
fn socket(stream: TcpStream, id: u64, tx: Sender<In>) -> io::Result<()> {
    use tungstenite::Message;
    let mut ws = tungstenite::accept(stream).map_err(|e| io::Error::other(e.to_string()))?;
    let (otx, orx) = channel::<String>();
    if tx.send(In::Open(id, otx)).is_err() {
        return Ok(());
    }
    ws.get_ref().set_read_timeout(Some(Duration::from_millis(8)))?;
    ws.get_ref().set_nodelay(true)?;
    loop {
        match ws.read() {
            Ok(Message::Text(t)) => {
                if let Ok(m) = serde_json::from_str::<Up>(&t) {
                    if tx.send(In::Msg(m)).is_err() {
                        break;
                    }
                }
            }
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
        let mut quit = false;
        loop {
            match orx.try_recv() {
                Ok(o) => {
                    let bye = o.starts_with("{\"t\":\"bye\"");
                    if ws.send(Message::text(o)).is_err() || bye {
                        quit = true;
                        break;
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    quit = true;
                    break;
                }
            }
        }
        if quit {
            break;
        }
    }
    let _ = ws.close(None);
    let _ = tx.send(In::Gone(id));
    Ok(())
}

/// The workbench's loop: what pages send, ticks, and the screen to them
/// when it changed. True when the workbench quit (false: the server's
/// listener is gone).
fn run(wb: &mut Workbench, rx: &Receiver<In>, pages: &mut HashMap<u64, (Sender<String>, bool)>, size: &mut (i32, i32)) -> io::Result<bool> {
    wb.event(Event::Resize(size.0, size.1));
    let mut surf = Surface::new(size.0, size.1);
    let mut shown: Option<Surface> = None;
    let mut title = String::new();
    let mut next: Option<Instant> = None;
    loop {
        let wait = next.map(|t| t.saturating_duration_since(Instant::now())).unwrap_or(Duration::from_millis(250)).min(Duration::from_millis(250));
        let mut ins = Vec::new();
        match rx.recv_timeout(wait) {
            Ok(i) => ins.push(i),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => return Ok(false),
        }
        ins.extend(rx.try_iter());
        for i in ins {
            match i {
                In::Open(id, tx) => {
                    pages.insert(id, (tx, true));
                    let _ = pages[&id].0.send(json!({"t": "title", "s": title}).to_string());
                }
                In::Gone(id) => {
                    pages.remove(&id);
                }
                In::Msg(Up::Size { w, h }) => {
                    let (w, h) = (w.clamp(20, 1000), h.clamp(8, 500));
                    if (w, h) != *size {
                        *size = (w, h);
                        wb.event(Event::Resize(w, h));
                        surf = Surface::new(w, h);
                        shown = None;
                    }
                }
                In::Msg(m) => {
                    for ev in events(m) {
                        wb.event(ev);
                    }
                }
            }
        }
        next = wb.tick(Instant::now());
        if wb.should_quit() {
            for (tx, _) in pages.values() {
                let _ = tx.send(json!({"t": "restart"}).to_string());
            }
            return Ok(true);
        }
        if let Some(c) = wb.take_clipboard() {
            for (tx, _) in pages.values() {
                let _ = tx.send(json!({"t": "clip", "s": c}).to_string());
            }
        }
        let t = {
            let t = wb.title();
            if t.is_empty() { "Turbine".to_string() } else { format!("{t} - Turbine") }
        };
        if t != title {
            title = t;
            for (tx, _) in pages.values() {
                let _ = tx.send(json!({"t": "title", "s": title}).to_string());
            }
        }
        if pages.is_empty() {
            // (Nobody looking: ticks go on, nothing's drawn.)
            shown = None;
            continue;
        }
        surf.cursor = None;
        wb.render(&mut surf);
        let changed = |y: i32| shown.as_ref().is_none_or(|s| s.w != surf.w || s.h != surf.h || row(s, y) != row(&surf, y));
        let rows: Vec<i32> = (0..surf.h).filter(|y| changed(*y)).collect();
        let cursor_moved = shown.as_ref().is_none_or(|s| s.cursor != surf.cursor || s.cursor_blink != surf.cursor_blink);
        let any_new = pages.values().any(|(_, fresh)| *fresh);
        if rows.is_empty() && !cursor_moved && !any_new {
            continue;
        }
        // (The style's character cell: 9 dots wide as the VGA's, or 8.)
        let dots = wb.theme().style.dots;
        let diff = (!rows.is_empty() || cursor_moved).then(|| frame(&surf, &rows, false, dots));
        let full = any_new.then(|| frame(&surf, &(0..surf.h).collect::<Vec<_>>(), true, dots));
        for (tx, fresh) in pages.values_mut() {
            let msg = if *fresh { full.as_ref() } else { diff.as_ref() };
            if let Some(m) = msg {
                let _ = tx.send(m.clone());
            }
            *fresh = false;
        }
        shown = Some(surf.clone());
    }
}

fn row(s: &Surface, y: i32) -> &[turbine_ui::surface::Cell] {
    let w = s.w as usize;
    let a = y as usize * w;
    s.cells.get(a..a + w).unwrap_or(&[])
}

fn rgb(c: turbine_ui::theme::Color) -> u32 {
    (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32
}

/// Rows of the screen as runs of cells in one style.
fn frame(s: &Surface, rows: &[i32], full: bool, dots: u8) -> String {
    let mut out = Vec::with_capacity(rows.len());
    for &y in rows {
        let mut runs: Vec<Value> = Vec::new();
        let mut cur: Option<(i32, u32, u32, u8, Vec<String>)> = None;
        for x in 0..s.w {
            let Some(c) = s.get(x, y) else { continue };
            if c.is_continuation() {
                continue;
            }
            let a = c.style.attrs;
            let wide = s.get(x + 1, y).is_some_and(|n| n.is_continuation());
            let f = (a.bold as u8) | (a.italic as u8) << 1 | (a.underline as u8) << 2 | (a.reverse as u8) << 3 | (wide as u8) << 4;
            let key = (rgb(c.style.fg), rgb(c.style.bg), f);
            match &mut cur {
                Some((_, fg, bg, ff, texts)) if (*fg, *bg, *ff) == key => texts.push(c.text.clone()),
                _ => {
                    if let Some((x0, fg, bg, ff, texts)) = cur.take() {
                        runs.push(json!({"x": x0, "fg": fg, "bg": bg, "f": ff, "s": texts}));
                    }
                    cur = Some((x, key.0, key.1, key.2, vec![c.text.clone()]));
                }
            }
        }
        if let Some((x0, fg, bg, ff, texts)) = cur {
            runs.push(json!({"x": x0, "fg": fg, "bg": bg, "f": ff, "s": texts}));
        }
        out.push(json!({"y": y, "runs": runs}));
    }
    let cursor = s.cursor.map(|(p, shape)| {
        let n = match shape {
            turbine_ui::CursorShape::Underline => 0,
            turbine_ui::CursorShape::Block => 1,
            turbine_ui::CursorShape::Bar => 2,
        };
        json!([p.x, p.y, n, s.cursor_blink])
    });
    json!({"t": "frame", "w": s.w, "h": s.h, "full": full, "rows": out, "cursor": cursor, "dots": dots}).to_string()
}

fn mods(m: u8) -> Mods {
    Mods { shift: m & 1 != 0, ctrl: m & 2 != 0, alt: m & 4 != 0, meta: m & 8 != 0 }
}

/// The key a browser's code names, unshifted (US layout), for Ctrl and
/// Alt chords: Ctrl+Shift+` is '`' with Shift, as kitty's keys say.
fn code_char(code: &str) -> Option<char> {
    if let Some(l) = code.strip_prefix("Key") {
        return l.chars().next().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_lowercase());
    }
    if let Some(d) = code.strip_prefix("Digit") {
        return d.chars().next();
    }
    Some(match code {
        "Backquote" => '`',
        "Minus" => '-',
        "Equal" => '=',
        "BracketLeft" => '[',
        "BracketRight" => ']',
        "Backslash" => '\\',
        "Semicolon" => ';',
        "Quote" => '\'',
        "Comma" => ',',
        "Period" => '.',
        "Slash" => '/',
        "Space" => ' ',
        _ => return None,
    })
}

/// A browser's key as Turbine's.
fn key_event(k: &str, code: &str, m: u8, repeat: bool, up: bool) -> Option<KeyEvent> {
    let mut mo = mods(m);
    let key = match k {
        "Enter" => Key::Enter,
        "Escape" => Key::Esc,
        "Backspace" => Key::Backspace,
        "Tab" if mo.shift => {
            mo.shift = false;
            Key::BackTab
        }
        "Tab" => Key::Tab,
        "ArrowUp" => Key::Up,
        "ArrowDown" => Key::Down,
        "ArrowLeft" => Key::Left,
        "ArrowRight" => Key::Right,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "Insert" => Key::Insert,
        "Delete" => Key::Delete,
        f if f.len() > 1 && f.starts_with('F') && f[1..].parse::<u8>().is_ok() => Key::F(f[1..].parse().ok()?),
        _ => {
            let mut chars = k.chars();
            let typed = chars.next().filter(|_| chars.next().is_none())?;
            let c = if mo.ctrl || mo.alt || mo.meta {
                // (A chord: the key itself, not what the layout makes of it.)
                match code_char(code) {
                    Some(c) if mo.shift && c.is_ascii_alphabetic() => c.to_ascii_uppercase(),
                    Some(c) => c,
                    None => typed.to_lowercase().next().unwrap_or(typed),
                }
            } else {
                typed
            };
            if !c.is_alphabetic() && !mo.ctrl && !mo.alt && !mo.meta {
                mo.shift = false;
            }
            Key::Char(c)
        }
    };
    let kind = if up { KeyKind::Release } else if repeat { KeyKind::Repeat } else { KeyKind::Press };
    Some(KeyEvent { key, mods: mo, kind })
}

fn events(m: Up) -> Vec<Event> {
    match m {
        Up::Size { .. } => Vec::new(),
        // (A modifier key itself, for taps: which one from its code.)
        Up::Key { c, up, .. } if turbine_ui::ModKey::from_dom_code(&c).is_some() => vec![Event::ModKey(turbine_ui::ModKey::from_dom_code(&c).unwrap(), !up)],
        Up::Key { k, c, m, r, up } => key_event(&k, &c, m, r, up).map(Event::Key).into_iter().collect(),
        Up::Text { s } => s.chars().filter(|c| !c.is_control()).map(|c| Event::Key(KeyEvent::plain(Key::Char(c)))).collect(),
        Up::Paste { s } => vec![Event::Paste(s)],
        Up::Mouse { k, b, x, y, m, dx, dy } => {
            let button = match b {
                1 => Button::Middle,
                2 => Button::Right,
                _ => Button::Left,
            };
            let pos = Point::new(x, y);
            let mo = mods(m);
            let one = |kind| Event::Mouse(MouseEvent { kind, pos, mods: mo });
            match k.as_str() {
                "down" => vec![one(MouseKind::Down(button))],
                "up" => vec![one(MouseKind::Up(button))],
                "drag" => vec![one(MouseKind::Drag(button))],
                "move" => vec![one(MouseKind::Moved)],
                // (A trackpad's fingers down or lifted, as the page judges.)
                "touch" => vec![Event::ScrollTouch(b == 1)],
                "wheel" => {
                    let mut v = Vec::new();
                    let vert = if dy < 0 { MouseKind::ScrollUp } else { MouseKind::ScrollDown };
                    v.extend((0..dy.unsigned_abs().min(50)).map(|_| one(vert)));
                    let side = if dx < 0 { MouseKind::ScrollLeft } else { MouseKind::ScrollRight };
                    v.extend((0..dx.unsigned_abs().min(50)).map(|_| one(side)));
                    v
                }
                _ => Vec::new(),
            }
        }
    }
}

/// The page: the module wasm-bindgen made, started. (Its one line of
/// script is wasm-bindgen's loader; the page itself is Rust.)
const INDEX: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Turbine</title><style>html,body{margin:0;background:#000}</style></head>
<body><script type="module">import init from "/turbine_web.js"; init();</script></body></html>
"#;


const NOT_BUILT: &str = "<!doctype html><title>Turbine</title><p>The web page isn't built: run <code>web/build.sh</code> in Turbine's source (or set <code>TURBINE_WEB_DIR</code>).</p>";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_keys() {
        let k = |key: &str, code: &str, m: u8| key_event(key, code, m, false, false).unwrap();
        assert_eq!(k("a", "KeyA", 0), KeyEvent::plain(Key::Char('a')));
        assert_eq!(k("A", "KeyA", 1), KeyEvent::new(Key::Char('A'), Mods::SHIFT));
        assert_eq!(k("p", "KeyP", 2), KeyEvent::new(Key::Char('p'), Mods::CTRL));
        assert_eq!(k("P", "KeyP", 3), KeyEvent::new(Key::Char('P'), Mods::CTRL.with_shift()));
        assert_eq!(k("~", "Backquote", 3), KeyEvent::new(Key::Char('`'), Mods::CTRL.with_shift()));
        assert_eq!(k("!", "Digit1", 1), KeyEvent::plain(Key::Char('!')));
        assert_eq!(k("Tab", "Tab", 1), KeyEvent::plain(Key::BackTab));
        assert_eq!(k("F5", "F5", 0), KeyEvent::plain(Key::F(5)));
        assert_eq!(k("é", "KeyE", 0), KeyEvent::plain(Key::Char('é')));
        assert!(key_event("Unidentified", "", 0, false, false).is_none());
    }

    #[test]
    fn tokens_and_queries() {
        assert!(same_secret("ab12", "ab12"));
        assert!(!same_secret("ab12", "ab13"));
        assert!(!same_secret("ab1", "ab12"));
        assert_eq!(url_decode("a%20b+c%2"), "a b c%2");
        assert_eq!(url_decode("%zz"), "%zz");
        assert!(sign_in(true).contains("isn't the token"));
    }

    #[test]
    fn frames_are_runs() {
        let mut s = Surface::new(6, 1);
        {
            let mut c = s.canvas();
            c.print(0, 0, "ab", turbine_ui::theme::Style::new(turbine_ui::theme::vga::WHITE, turbine_ui::theme::vga::BLUE));
            c.print(2, 0, "中x", turbine_ui::theme::Style::new(turbine_ui::theme::vga::WHITE, turbine_ui::theme::vga::BLUE));
        }
        let f: Value = serde_json::from_str(&frame(&s, &[0], true, 9)).unwrap();
        let runs = &f["rows"][0]["runs"];
        assert_eq!(runs[0]["s"], json!(["a", "b"]));
        assert_eq!(runs[1]["s"], json!(["中"]));
        assert_eq!(runs[1]["f"], json!(16));
        assert_eq!(runs[2]["x"], json!(4));
    }
}
