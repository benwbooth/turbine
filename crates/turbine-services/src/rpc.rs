//! A program spoken to with JSON-RPC over its stdin/stdout, framed with
//! `Content-Length` headers (language servers and debug adapters both).
//!
//! A writer thread and a reader thread do the I/O; the UI thread only
//! touches channels, so nothing here ever blocks it.

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Debug)]
pub enum Incoming {
    Message(Value),
    /// A line the program wrote to stderr (its log).
    Log(String),
    /// The program is gone (and why).
    Exited(String),
}

pub struct RpcProcess {
    /// None when talking over in-process pipes (tests, built-in servers).
    child: Option<Child>,
    /// The TCP port, for an adapter that listens on one.
    port: Option<u16>,
    out: Sender<Value>,
    inc: Receiver<Incoming>,
    pub name: String,
}

/// Is a program on PATH?
pub fn on_path(name: &str) -> bool {
    // (On another host: asked of it once, in the background, then known.)
    if !turbine_host::current().is_local() {
        return turbine_host::current().which(name, None, false).is_some();
    }
    if Path::new(name).is_absolute() {
        return Path::new(name).is_file();
    }
    std::env::var_os("PATH").is_some_and(|p| {
        std::env::split_paths(&p).any(|d| d.join(name).is_file() || d.join(format!("{name}.exe")).is_file())
    })
}

/// Read one Content-Length framed message.
pub fn read_message(r: &mut impl BufRead) -> std::io::Result<Option<Value>> {
    let mut len: Option<usize> = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            if len.is_some() {
                break;
            }
            continue;
        }
        if let Some(v) = line.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("content-length")) {
            len = v.1.trim().parse().ok();
        }
    }
    let mut buf = vec![0u8; len.unwrap_or(0)];
    r.read_exact(&mut buf)?;
    Ok(Some(serde_json::from_slice(&buf).unwrap_or(Value::Null)))
}

pub fn write_message(w: &mut impl Write, v: &Value) -> std::io::Result<()> {
    let body = serde_json::to_vec(v).unwrap_or_default();
    write!(w, "Content-Length: {}\r\n\r\n", body.len())?;
    w.write_all(&body)?;
    w.flush()
}

/// A program on the window's host (this machine, or over SSH), with these
/// variables over its own.
fn host_command(argv: &[String], cwd: Option<&Path>, env: &std::collections::HashMap<String, String>) -> Command {
    let mut c = turbine_host::command(argv[0].clone()).args(argv[1..].iter().cloned());
    if let Some(d) = cwd {
        c = c.current_dir(d);
    }
    for (k, v) in env {
        c = c.env(k.clone(), v.clone());
    }
    c.build()
}

impl RpcProcess {
    pub fn spawn(argv: &[String], cwd: Option<&Path>) -> std::io::Result<RpcProcess> {
        Self::spawn_env(argv, cwd, &std::collections::HashMap::new())
    }

    /// With the project's environment (direnv's) over the process's own.
    pub fn spawn_env(argv: &[String], cwd: Option<&Path>, env: &std::collections::HashMap<String, String>) -> std::io::Result<RpcProcess> {
        let mut cmd = host_command(argv, cwd, env);
        cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd.spawn()?;
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let name = argv[0].rsplit(['/', '\\']).next().unwrap_or(&argv[0]).to_string();
        let mut p = Self::from_streams(&name, Box::new(stdout), Box::new(stdin), Some(Box::new(stderr)))?;
        p.child = Some(child);
        Ok(p)
    }

    /// An adapter that listens on a TCP port rather than talking on its
    /// stdin and stdout (dlv dap, js-debug, rdbg): `{port}` in its command
    /// becomes a free port, and the connection is made off the caller's
    /// thread (a first `nix shell` start can take minutes), messages queued
    /// until it's up. Its own output comes in as log lines.
    pub fn spawn_tcp(argv: &[String], cwd: Option<&Path>, env: &std::collections::HashMap<String, String>) -> std::io::Result<RpcProcess> {
        let port = std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let argv: Vec<String> = argv.iter().map(|a| a.replace("{port}", &port.to_string())).collect();
        let mut cmd = host_command(&argv, cwd, env);
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd.spawn()?;
        // (An adapter on another host: its port reached through the connection.)
        let host = turbine_host::current();
        if !host.is_local() {
            let h = host.clone();
            std::thread::spawn(move || {
                // (Once it's had a moment to listen; asked again a few times.)
                for _ in 0..20 {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    if h.forward_port(port).is_ok() {
                        break;
                    }
                }
            });
        }
        let name = argv[0].rsplit(['/', '\\']).next().unwrap_or(&argv[0]).to_string();
        let (out, out_rx) = mpsc::channel::<Value>();
        let (inc_tx, inc) = mpsc::channel();
        for (k, stream) in [("o", child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>)), ("e", child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>))] {
            let Some(stream) = stream else { continue };
            let tx = inc_tx.clone();
            std::thread::Builder::new().name(format!("rpc-{k}-{name}")).spawn(move || {
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    if tx.send(Incoming::Log(line)).is_err() {
                        return;
                    }
                }
            })?;
        }
        connect_thread(port, &name, out_rx, inc_tx)?;
        Ok(RpcProcess { child: Some(child), out, inc, name, port: Some(port) })
    }

    /// Another connection to an adapter already listening on `port` (a
    /// child session, as js-debug's `startDebugging` asks for).
    pub fn connect_tcp(port: u16, name: &str) -> std::io::Result<RpcProcess> {
        let (out, out_rx) = mpsc::channel::<Value>();
        let (inc_tx, inc) = mpsc::channel();
        connect_thread(port, name, out_rx, inc_tx)?;
        Ok(RpcProcess { child: None, out, inc, name: name.to_string(), port: Some(port) })
    }

    /// The TCP port it talks on, when it does.
    pub fn port(&self) -> Option<u16> {
        self.port
    }

    /// Talk over any pair of streams (an in-process server in tests).
    pub fn from_streams(
        name: &str,
        stdout: Box<dyn Read + Send>,
        mut stdin: Box<dyn Write + Send>,
        stderr: Option<Box<dyn Read + Send>>,
    ) -> std::io::Result<RpcProcess> {
        let name = name.to_string();
        let (out, out_rx) = mpsc::channel::<Value>();
        let (inc_tx, inc) = mpsc::channel();
        std::thread::Builder::new().name(format!("rpc-w-{name}")).spawn(move || {
            for v in out_rx {
                if write_message(&mut stdin, &v).is_err() {
                    break;
                }
            }
        })?;
        let tx = inc_tx.clone();
        std::thread::Builder::new().name(format!("rpc-r-{name}")).spawn(move || {
            let mut r = BufReader::new(stdout);
            loop {
                match read_message(&mut r) {
                    Ok(Some(v)) => {
                        if trace() {
                            eprintln!("lsp <- {}", v.to_string().chars().take(20000).collect::<String>());
                        }
                        if tx.send(Incoming::Message(v)).is_err() {
                            return;
                        }
                    }
                    Ok(None) => {
                        if trace() {
                            eprintln!("lsp: closed its output");
                        }
                        let _ = tx.send(Incoming::Exited("closed its output".into()));
                        return;
                    }
                    Err(e) => {
                        let _ = tx.send(Incoming::Exited(e.to_string()));
                        return;
                    }
                }
            }
        })?;
        if let Some(stderr) = stderr {
            std::thread::Builder::new().name(format!("rpc-e-{name}")).spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    if trace() {
                        eprintln!("lsp log: {line}");
                    }
                    if inc_tx.send(Incoming::Log(line)).is_err() {
                        return;
                    }
                }
            })?;
        }
        Ok(RpcProcess { child: None, out, inc, name, port: None })
    }

    pub fn send(&self, v: Value) {
        if trace() {
            eprintln!("lsp -> {}", v.to_string().chars().take(20000).collect::<String>());
        }
        let _ = self.out.send(v);
    }

    pub fn incoming(&self) -> Vec<Incoming> {
        self.inc.try_iter().collect()
    }
}

impl RpcProcess {
    /// The program's process id (None when in-process).
    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(|c| c.id())
    }
}

impl Drop for RpcProcess {
    fn drop(&mut self) {
        if let Some(c) = &mut self.child {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn framing_round_trips() {
        let mut buf = Vec::new();
        write_message(&mut buf, &json!({"a": "é"})).unwrap();
        write_message(&mut buf, &json!([1, 2])).unwrap();
        let mut r = std::io::Cursor::new(buf);
        assert_eq!(read_message(&mut r).unwrap(), Some(json!({"a": "é"})));
        assert_eq!(read_message(&mut r).unwrap(), Some(json!([1, 2])));
        assert_eq!(read_message(&mut r).unwrap(), None);
    }
}

/// TURBINE_LSP_TRACE=1: every message to and from servers on stderr.
fn trace() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var_os("TURBINE_LSP_TRACE").is_some_and(|v| !v.is_empty()))
}

/// Connect to 127.0.0.1:`port` off the caller's thread (retrying while the
/// adapter starts, up to five minutes), then pump messages both ways.
fn connect_thread(port: u16, name: &str, out_rx: Receiver<Value>, inc_tx: Sender<Incoming>) -> std::io::Result<()> {
    let name = name.to_string();
    let tx = inc_tx;
    let tname = name.clone();
        std::thread::Builder::new().name(format!("rpc-c-{name}")).spawn(move || {
            let start = std::time::Instant::now();
            let stream = loop {
                match std::net::TcpStream::connect(("127.0.0.1", port)) {
                    Ok(s) => break s,
                    Err(_) if start.elapsed() < std::time::Duration::from_secs(300) => std::thread::sleep(std::time::Duration::from_millis(100)),
                    Err(e) => {
                        let _ = tx.send(Incoming::Exited(format!("never listened on port {port}: {e}")));
                        return;
                    }
                }
            };
            let _ = stream.set_nodelay(true);
            let Ok(reader) = stream.try_clone() else { return };
            let rtx = tx.clone();
            let _ = std::thread::Builder::new().name(format!("rpc-r-{tname}")).spawn(move || {
                let mut r = BufReader::new(reader);
                loop {
                    match read_message(&mut r) {
                        Ok(Some(v)) => {
                            if rtx.send(Incoming::Message(v)).is_err() {
                                return;
                            }
                        }
                        Ok(None) => {
                            let _ = rtx.send(Incoming::Exited("closed the connection".into()));
                            return;
                        }
                        Err(e) => {
                            let _ = rtx.send(Incoming::Exited(e.to_string()));
                            return;
                        }
                    }
                }
            });
            let mut w = stream;
            for v in out_rx {
                if write_message(&mut w, &v).is_err() {
                    break;
                }
            }
        })?;
    Ok(())
}
