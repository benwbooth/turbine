//! An SFTP (version 3) client over a child's stdin and stdout: `ssh -s host
//! sftp`, so OpenSSH does the connecting (your ~/.ssh/config, agent and
//! keys) and every SSH server serves it, macOS's and Windows' too; nothing
//! is installed on the host.
//!
//! Requests can come from any thread at once: each gets an id, and a
//! reader thread hands every answer to whoever asked. Reads and writes of
//! a whole file keep several requests out at once (the link's latency is
//! paid a few times, not once a chunk).

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const INIT: u8 = 1;
const VERSION: u8 = 2;
const OPEN: u8 = 3;
const CLOSE: u8 = 4;
const READ: u8 = 5;
const WRITE: u8 = 6;
const LSTAT: u8 = 7;
const FSETSTAT: u8 = 10;
const OPENDIR: u8 = 11;
const READDIR: u8 = 12;
const REMOVE: u8 = 13;
const MKDIR: u8 = 14;
const RMDIR: u8 = 15;
const REALPATH: u8 = 16;
const STAT: u8 = 17;
const RENAME: u8 = 18;
const EXTENDED: u8 = 200;
const STATUS: u8 = 101;
const HANDLE: u8 = 102;
const DATA: u8 = 103;
const NAME: u8 = 104;
const ATTRS: u8 = 105;

const FX_OK: u32 = 0;
const FX_EOF: u32 = 1;
const FX_NO_SUCH_FILE: u32 = 2;
const FX_PERMISSION_DENIED: u32 = 3;

const READ_FLAG: u32 = 1;
const WRITE_FLAG: u32 = 2;
const CREAT: u32 = 8;
const TRUNC: u32 = 0x10;
const EXCL: u32 = 0x20;

/// Bytes a read or write asks for at once, and how many are out at once.
const CHUNK: usize = 32 * 1024;
const WINDOW: usize = 32;

/// A file's attributes as SFTP gives them (what it has of them).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attrs {
    pub size: Option<u64>,
    pub perm: Option<u32>,
    pub mtime: Option<u32>,
}

impl Attrs {
    pub fn is_dir(&self) -> bool {
        self.perm.is_some_and(|p| p & 0o170000 == 0o040000)
    }
    pub fn is_symlink(&self) -> bool {
        self.perm.is_some_and(|p| p & 0o170000 == 0o120000)
    }
    pub fn is_file(&self) -> bool {
        self.perm.is_some_and(|p| p & 0o170000 == 0o100000)
    }
    pub fn modified(&self) -> Option<SystemTime> {
        self.mtime.map(|t| UNIX_EPOCH + Duration::from_secs(t as u64))
    }
}

struct Packet {
    kind: u8,
    body: Vec<u8>,
}

pub struct Sftp {
    stdin: Mutex<ChildStdin>,
    pending: Arc<Mutex<HashMap<u32, Sender<Packet>>>>,
    next: AtomicU32,
    /// The server's extensions (posix-rename@openssh.com, ...).
    extensions: Vec<String>,
    child: Mutex<Child>,
}

impl Drop for Sftp {
    fn drop(&mut self) {
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

// ---- the wire -----------------------------------------------------------------------

struct Buf(Vec<u8>);

impl Buf {
    fn new(kind: u8) -> Buf {
        Buf(vec![0, 0, 0, 0, kind])
    }
    fn u32(mut self, v: u32) -> Buf {
        self.0.extend_from_slice(&v.to_be_bytes());
        self
    }
    fn u64(mut self, v: u64) -> Buf {
        self.0.extend_from_slice(&v.to_be_bytes());
        self
    }
    fn bytes(mut self, b: &[u8]) -> Buf {
        self = self.u32(b.len() as u32);
        self.0.extend_from_slice(b);
        self
    }
    fn path(self, p: &Path) -> Buf {
        self.bytes(path_bytes(p).as_slice())
    }
    fn attrs(self, a: &Attrs) -> Buf {
        let flags = if a.perm.is_some() { 4 } else { 0 };
        let mut b = self.u32(flags);
        if let Some(p) = a.perm {
            b = b.u32(p);
        }
        b
    }
    fn done(mut self) -> Vec<u8> {
        let n = (self.0.len() - 4) as u32;
        self.0[..4].copy_from_slice(&n.to_be_bytes());
        self.0
    }
}

fn path_bytes(p: &Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        p.as_os_str().as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        p.to_string_lossy().replace('\\', "/").into_bytes()
    }
}

fn bytes_path(b: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(b))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(b).into_owned())
    }
}

struct Rd<'a>(&'a [u8]);

impl<'a> Rd<'a> {
    fn u32(&mut self) -> io::Result<u32> {
        if self.0.len() < 4 {
            return Err(bad("short packet"));
        }
        let v = u32::from_be_bytes(self.0[..4].try_into().unwrap());
        self.0 = &self.0[4..];
        Ok(v)
    }
    fn u64(&mut self) -> io::Result<u64> {
        Ok(((self.u32()? as u64) << 32) | self.u32()? as u64)
    }
    fn bytes(&mut self) -> io::Result<&'a [u8]> {
        let n = self.u32()? as usize;
        if self.0.len() < n {
            return Err(bad("short packet"));
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn attrs(&mut self) -> io::Result<Attrs> {
        let flags = self.u32()?;
        let mut a = Attrs::default();
        if flags & 1 != 0 {
            a.size = Some(self.u64()?);
        }
        if flags & 2 != 0 {
            self.u32()?;
            self.u32()?;
        }
        if flags & 4 != 0 {
            a.perm = Some(self.u32()?);
        }
        if flags & 8 != 0 {
            self.u32()?;
            a.mtime = Some(self.u32()?);
        }
        if flags & 0x8000_0000 != 0 {
            for _ in 0..self.u32()? {
                self.bytes()?;
                self.bytes()?;
            }
        }
        Ok(a)
    }
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("sftp: {what}"))
}

fn read_packet(r: &mut impl Read) -> io::Result<Packet> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let n = u32::from_be_bytes(len) as usize;
    if n == 0 || n > 64 << 20 {
        return Err(bad("bad packet length"));
    }
    let mut body = vec![0u8; n];
    r.read_exact(&mut body)?;
    let kind = body[0];
    body.remove(0);
    Ok(Packet { kind, body })
}

/// A STATUS answer as an error (or Ok for FX_OK).
fn status(body: &[u8], what: &Path) -> io::Result<()> {
    let mut r = Rd(body);
    let code = r.u32()?;
    let msg = r.bytes().map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    let kind = match code {
        FX_OK => return Ok(()),
        FX_EOF => io::ErrorKind::UnexpectedEof,
        FX_NO_SUCH_FILE => io::ErrorKind::NotFound,
        FX_PERMISSION_DENIED => io::ErrorKind::PermissionDenied,
        _ => io::ErrorKind::Other,
    };
    Err(io::Error::new(kind, format!("{}: {}", what.display(), if msg.is_empty() { "failed".into() } else { msg })))
}

impl Sftp {
    /// Talk SFTP to a child that serves it (`ssh -s host sftp`).
    pub fn start(mut child: Child) -> io::Result<Sftp> {
        let mut stdin = child.stdin.take().ok_or_else(|| bad("no stdin"))?;
        let mut stdout = child.stdout.take().ok_or_else(|| bad("no stdout"))?;
        stdin.write_all(&Buf::new(INIT).u32(3).done())?;
        stdin.flush()?;
        let v = read_packet(&mut stdout).map_err(|e| io::Error::new(e.kind(), format!("SFTP didn't start: {e}")))?;
        if v.kind != VERSION {
            return Err(bad("no VERSION"));
        }
        let mut r = Rd(&v.body);
        r.u32()?;
        let mut extensions = Vec::new();
        while let Ok(name) = r.bytes() {
            extensions.push(String::from_utf8_lossy(name).into_owned());
            let _ = r.bytes();
        }
        let pending: Arc<Mutex<HashMap<u32, Sender<Packet>>>> = Arc::default();
        let p2 = pending.clone();
        std::thread::spawn(move || {
            while let Ok(p) = read_packet(&mut stdout) {
                let id = Rd(&p.body).u32().unwrap_or(0);
                if let Some(tx) = p2.lock().unwrap().remove(&id) {
                    let _ = tx.send(p);
                }
            }
            // (Gone: everyone waiting hears so.)
            p2.lock().unwrap().clear();
        });
        Ok(Sftp { stdin: Mutex::new(stdin), pending, next: AtomicU32::new(1), extensions, child: Mutex::new(child) })
    }

    /// Whether the server is still there.
    pub fn alive(&self) -> bool {
        self.child.lock().is_ok_and(|mut c| matches!(c.try_wait(), Ok(None)))
    }

    /// Send a request (made by `f` with its id); its answer comes on the receiver.
    fn send(&self, kind: u8, f: impl FnOnce(Buf) -> Buf) -> io::Result<Receiver<Packet>> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = channel();
        self.pending.lock().unwrap().insert(id, tx);
        let pkt = f(Buf::new(kind).u32(id)).done();
        let mut s = self.stdin.lock().unwrap();
        s.write_all(&pkt).and_then(|_| s.flush()).inspect_err(|_| {
            self.pending.lock().unwrap().remove(&id);
        })?;
        Ok(rx)
    }

    fn wait(rx: Receiver<Packet>) -> io::Result<Packet> {
        rx.recv_timeout(Duration::from_secs(120)).map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "the SSH connection closed"))
    }

    fn call(&self, kind: u8, f: impl FnOnce(Buf) -> Buf) -> io::Result<Packet> {
        Self::wait(self.send(kind, f)?)
    }

    /// A request answered with a STATUS.
    fn ok(&self, p: &Path, kind: u8, f: impl FnOnce(Buf) -> Buf) -> io::Result<()> {
        let a = self.call(kind, f)?;
        match a.kind {
            STATUS => status(&a.body[4..], p),
            _ => Err(bad("unexpected answer")),
        }
    }

    fn handle(&self, p: &Path, a: Packet) -> io::Result<Vec<u8>> {
        match a.kind {
            HANDLE => Ok(Rd(&a.body[4..]).bytes()?.to_vec()),
            STATUS => status(&a.body[4..], p).and(Err(bad("no handle"))),
            _ => Err(bad("unexpected answer")),
        }
    }

    fn close(&self, h: &[u8]) {
        if let Ok(rx) = self.send(CLOSE, |b| b.bytes(h)) {
            let _ = Self::wait(rx);
        }
    }

    fn attrs_of(&self, kind: u8, p: &Path) -> io::Result<Attrs> {
        let a = self.call(kind, |b| b.path(p))?;
        match a.kind {
            ATTRS => Rd(&a.body[4..]).attrs(),
            STATUS => status(&a.body[4..], p).and(Err(bad("no attributes"))),
            _ => Err(bad("unexpected answer")),
        }
    }

    pub fn stat(&self, p: &Path) -> io::Result<Attrs> {
        self.attrs_of(STAT, p)
    }

    pub fn lstat(&self, p: &Path) -> io::Result<Attrs> {
        self.attrs_of(LSTAT, p)
    }

    pub fn realpath(&self, p: &Path) -> io::Result<PathBuf> {
        let a = self.call(REALPATH, |b| b.path(p))?;
        match a.kind {
            NAME => {
                let mut r = Rd(&a.body[4..]);
                r.u32()?;
                Ok(bytes_path(r.bytes()?))
            }
            STATUS => status(&a.body[4..], p).and(Err(bad("no name"))),
            _ => Err(bad("unexpected answer")),
        }
    }

    /// A folder's entries (not . and ..): name and attributes.
    pub fn read_dir(&self, p: &Path) -> io::Result<Vec<(String, Attrs)>> {
        let h = self.handle(p, self.call(OPENDIR, |b| b.path(p))?)?;
        let mut out = Vec::new();
        let r = (|| loop {
            let a = self.call(READDIR, |b| b.bytes(&h))?;
            match a.kind {
                NAME => {
                    let mut r = Rd(&a.body[4..]);
                    for _ in 0..r.u32()? {
                        let name = String::from_utf8_lossy(r.bytes()?).into_owned();
                        r.bytes()?;
                        let at = r.attrs()?;
                        if name != "." && name != ".." {
                            out.push((name, at));
                        }
                    }
                }
                STATUS => {
                    return match status(&a.body[4..], p) {
                        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(()),
                        r => r,
                    };
                }
                _ => return Err(bad("unexpected answer")),
            }
        })();
        self.close(&h);
        r.map(|_| out)
    }

    /// A whole file, its chunks asked for several at a time.
    pub fn read(&self, p: &Path) -> io::Result<Vec<u8>> {
        let h = self.handle(p, self.call(OPEN, |b| b.path(p).u32(READ_FLAG).u32(0))?)?;
        let r = self.read_all(p, &h);
        self.close(&h);
        r
    }

    /// A file's first `n` bytes (at most a chunk), for telling what it is.
    pub fn read_head(&self, p: &Path, n: usize) -> io::Result<Vec<u8>> {
        let h = self.handle(p, self.call(OPEN, |b| b.path(p).u32(READ_FLAG).u32(0))?)?;
        let a = self.call(READ, |b| b.bytes(&h).u64(0).u32(n.min(CHUNK) as u32));
        self.close(&h);
        let a = a?;
        match a.kind {
            DATA => Ok(Rd(&a.body[4..]).bytes()?.to_vec()),
            STATUS => match status(&a.body[4..], p) {
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(Vec::new()),
                Err(e) => Err(e),
                Ok(()) => Ok(Vec::new()),
            },
            _ => Err(bad("unexpected answer")),
        }
    }

    fn read_all(&self, p: &Path, h: &[u8]) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut asked: std::collections::VecDeque<(u64, Receiver<Packet>)> = Default::default();
        let mut next_off = 0u64;
        let mut eof = false;
        loop {
            while !eof && asked.len() < WINDOW {
                let off = next_off;
                asked.push_back((off, self.send(READ, |b| b.bytes(h).u64(off).u32(CHUNK as u32))?));
                next_off += CHUNK as u64;
            }
            let Some((off, rx)) = asked.pop_front() else { break };
            let a = Self::wait(rx)?;
            match a.kind {
                DATA => {
                    // (After a short read, what was still out is let go.)
                    if eof || off != out.len() as u64 {
                        eof = true;
                        continue;
                    }
                    let data = Rd(&a.body[4..]).bytes()?;
                    out.extend_from_slice(data);
                    if data.len() < CHUNK {
                        // (Short: the rest read on from where it stopped, in order.)
                        eof = true;
                        let rest = self.read_from(p, h, out.len() as u64)?;
                        out.extend(rest);
                    }
                }
                STATUS => match status(&a.body[4..], p) {
                    Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => eof = true,
                    Err(e) => return Err(e),
                    Ok(()) => return Err(bad("unexpected status")),
                },
                _ => return Err(bad("unexpected answer")),
            }
        }
        Ok(out)
    }

    /// The rest of a file from `off`, a chunk at a time (after a short read).
    fn read_from(&self, p: &Path, h: &[u8], mut off: u64) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        loop {
            let a = self.call(READ, |b| b.bytes(h).u64(off).u32(CHUNK as u32))?;
            match a.kind {
                DATA => {
                    let d = Rd(&a.body[4..]).bytes()?;
                    if d.is_empty() {
                        return Ok(out);
                    }
                    off += d.len() as u64;
                    out.extend_from_slice(d);
                }
                STATUS => {
                    return match status(&a.body[4..], p) {
                        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(out),
                        Err(e) => Err(e),
                        Ok(()) => Ok(out),
                    };
                }
                _ => return Err(bad("unexpected answer")),
            }
        }
    }

    /// Write a whole file (made, or emptied first), with these permissions
    /// when it's made. `excl`: only if it isn't there yet.
    pub fn write(&self, p: &Path, data: &[u8], perm: Option<u32>, excl: bool) -> io::Result<()> {
        let flags = WRITE_FLAG | CREAT | if excl { EXCL } else { TRUNC };
        let at = Attrs { perm, ..Default::default() };
        let h = self.handle(p, self.call(OPEN, |b| b.path(p).u32(flags).attrs(&at))?)?;
        let r = (|| {
            let mut asked = std::collections::VecDeque::new();
            for (k, chunk) in data.chunks(CHUNK).enumerate() {
                if asked.len() >= WINDOW {
                    let a = Self::wait(asked.pop_front().unwrap())?;
                    status(&a.body[4..], p)?;
                }
                let off = (k * CHUNK) as u64;
                asked.push_back(self.send(WRITE, |b| b.bytes(&h).u64(off).bytes(chunk))?);
            }
            for rx in asked {
                let a = Self::wait(rx)?;
                status(&a.body[4..], p)?;
            }
            if let Some(perm) = perm {
                // (The mode asked for, whatever the umask made of it.)
                let _ = self.call(FSETSTAT, |b| b.bytes(&h).attrs(&Attrs { perm: Some(perm), ..Default::default() }));
            }
            Ok(())
        })();
        self.close(&h);
        r
    }

    pub fn mkdir(&self, p: &Path) -> io::Result<()> {
        self.ok(p, MKDIR, |b| b.path(p).u32(0))
    }

    pub fn rmdir(&self, p: &Path) -> io::Result<()> {
        self.ok(p, RMDIR, |b| b.path(p))
    }

    pub fn remove(&self, p: &Path) -> io::Result<()> {
        self.ok(p, REMOVE, |b| b.path(p))
    }

    /// Rename, replacing what's at `to` (OpenSSH's posix-rename where the
    /// server has it; plain SFTP's rename won't replace).
    pub fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if self.extensions.iter().any(|e| e == "posix-rename@openssh.com") {
            self.ok(from, EXTENDED, |b| b.bytes(b"posix-rename@openssh.com").path(from).path(to))
        } else {
            let _ = self.remove(to);
            self.ok(from, RENAME, |b| b.path(from).path(to))
        }
    }
}
