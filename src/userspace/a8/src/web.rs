// SPDX-License-Identifier: GPL-2.0-or-later
//! Admin web server. Unprivileged, locked into an empty directory, holds no secrets except its TLS key.
//! It only speaks HTTP; every decision (login, sessions, settings) is made by the core process.
use crate::sys::{self, IN, OUT, PollFd};
use crate::tls::{Ctx, Tls};
use std::borrow::Cow;
use std::fs::File;
use std::io::{ErrorKind, Read, Result, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

const HEAD: usize = 6144;
const BODY: usize = 65536;
const FILES: &[(&str, &str, &[u8])] = &[
    (
        "/",
        "text/html; charset=utf-8",
        include_bytes!("../../www/index.html"),
    ),
    (
        "/app.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../www/app.js"),
    ),
    (
        "/app.css",
        "text/css; charset=utf-8",
        include_bytes!("../../www/app.css"),
    ),
    (
        "/icon.svg",
        "image/svg+xml",
        include_bytes!("../../www/icon.svg"),
    ),
];

/// Ask the core process. Reply: status, new session token ("-" none, "!" log out), JSON body, maybe a file.
pub fn ask(
    path: &str,
    cmd: &str,
    token: &str,
    ip: &str,
    body: &str,
    want_fd: bool,
) -> Result<(u16, String, String, Option<File>)> {
    let mut s = UnixStream::connect(path)?;
    s.set_read_timeout(Some(Duration::from_secs(30)))?;
    let m = format!("{cmd}\n{token}\n{ip}\n{body}");
    s.write_all(&(m.len() as u32).to_le_bytes())?;
    s.write_all(m.as_bytes())?;
    let mut n = [0; 4];
    s.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n) as usize;
    if n > 1 << 20 {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut b = vec![0; n];
    s.read_exact(&mut b)?;
    let b = String::from_utf8(b).map_err(|_| ErrorKind::InvalidData)?;
    let (h, body) = b.split_once('\n').ok_or(ErrorKind::InvalidData)?;
    let (code, tok) = h.split_once(' ').ok_or(ErrorKind::InvalidData)?;
    let code = code.parse().map_err(|_| ErrorKind::InvalidData)?;
    let f = if want_fd && code == 200 {
        Some(sys::recv_fd(&s)?)
    } else {
        None
    };
    Ok((code, tok.into(), body.into(), f))
}

/// `a8 update SIZE [unsigned] < file`: the same way as the page, for the owner at the console or over SSH.
pub fn update(size: &str, unsigned: bool) -> Result<()> {
    let c = "/run/ctl/ctl";
    let say = |b: &str| Err(std::io::Error::other(b.to_string()));
    let n: u64 = size.parse().map_err(|_| ErrorKind::InvalidInput)?;
    if n > crate::flash::FW_LEN as u64 + 4096 {
        return say("file too large for this router");
    }
    let (_, _, b, f) = ask(c, "upload", "", "console", size, true)?;
    let Some(mut f) = f else { return say(&b) };
    // one byte more than announced is enough to notice a wrong size
    let got = std::io::copy(&mut std::io::stdin().take(n + 1), &mut f)?;
    drop(f);
    let (code, _, b2, _) = ask(c, "image", "", "console", "{}", false)?;
    if got != n || code != 200 {
        return say(&format!("not installed: {got} of {n} bytes arrived; {b2}"));
    }
    let u = if unsigned {
        r#"{"unsigned":"1"}"#
    } else {
        "{}"
    };
    let (code, _, b, _) = ask(c, "flash", "", "console", u, false)?;
    if code != 200 {
        return say(&b);
    }
    println!("{b2} is being written, the router restarts by itself");
    Ok(())
}

enum Stream {
    Plain(TcpStream),
    Tls(Tls),
}
impl Stream {
    fn sock(&self) -> &TcpStream {
        match self {
            Stream::Plain(s) => s,
            Stream::Tls(t) => &t.sock,
        }
    }
    fn read(&mut self, b: &mut [u8]) -> Result<usize> {
        match self {
            Stream::Plain(s) => s.read(b),
            Stream::Tls(t) => t.read(b),
        }
    }
    fn write(&mut self, b: &[u8]) -> Result<usize> {
        match self {
            Stream::Plain(s) => s.write(b),
            Stream::Tls(t) => t.write(b),
        }
    }
}

/// A parsed request head. Strict on purpose: anything unusual is refused rather than guessed at.
#[derive(Debug, PartialEq)]
pub struct Req<'a> {
    pub post: bool,
    pub path: &'a str,
    pub host: &'a str,
    pub cookie: &'a str,
    pub origin: Option<&'a str>,
    pub ours: bool,
    pub len: usize,
    pub close: bool,
}
pub fn parse(head: &[u8]) -> std::result::Result<Req<'_>, (u16, &'static str)> {
    let h = std::str::from_utf8(head).map_err(|_| (400, "bad request"))?;
    if h.bytes()
        .any(|c| c < 32 && c != b'\r' && c != b'\n' && c != b'\t' || c == 127)
    {
        return Err((400, "bad request"));
    }
    let mut lines = h.split("\r\n");
    let mut p = lines.next().unwrap_or("").split(' ');
    let (Some(m), Some(path), Some(v), None) = (p.next(), p.next(), p.next(), p.next()) else {
        return Err((400, "bad request"));
    };
    if v != "HTTP/1.1" && v != "HTTP/1.0" {
        return Err((400, "bad request"));
    }
    if !path.starts_with('/') || path.len() > 200 {
        return Err((400, "bad request"));
    }
    let mut r = Req {
        post: match m {
            "GET" => false,
            "POST" => true,
            _ => return Err((405, "method not allowed")),
        },
        path: path.split('?').next().unwrap_or("/"),
        host: "",
        cookie: "",
        origin: None,
        ours: false,
        len: 0,
        close: v == "HTTP/1.0",
    };
    let (mut hosts, mut lens) = (0, 0);
    for l in lines {
        let Some((k, v)) = l.split_once(':') else {
            return Err((400, "bad request"));
        };
        if k.is_empty() || k.contains([' ', '\t', '\r', '\n']) || v.contains(['\r', '\n']) {
            return Err((400, "bad request"));
        }
        let v = v.trim();
        match k.to_ascii_lowercase().as_str() {
            "host" => {
                hosts += 1;
                r.host = v
            }
            "cookie" => {
                if let Some(c) = v.split(';').find_map(|c| c.trim().strip_prefix("a8s=")) {
                    r.cookie = c
                }
            }
            "origin" => r.origin = Some(v),
            "x-a8" => r.ours = v == "1",
            "content-length" => {
                lens += 1;
                if v.is_empty() || v.len() > 9 || !v.bytes().all(|c| c.is_ascii_digit()) {
                    return Err((400, "bad length"));
                }
                r.len = v.parse().unwrap_or(usize::MAX)
            }
            "transfer-encoding" => return Err((411, "send a Content-Length")),
            "connection" => {
                if v.eq_ignore_ascii_case("close") {
                    r.close = true
                }
            }
            _ => {}
        }
    }
    if hosts > 1 || lens > 1 || (hosts == 0 && v == "HTTP/1.1") {
        return Err((400, "bad request"));
    }
    if r.cookie.len() > 64 || !r.cookie.bytes().all(|c| c.is_ascii_hexdigit()) {
        r.cookie = ""
    }
    Ok(r)
}
/// Host names this server answers to. Refusing the rest stops DNS rebinding.
pub fn host_ok(host: &str, name: &str) -> bool {
    let h = if let Some(r) = host.strip_prefix('[') {
        return r
            .split(']')
            .next()
            .is_some_and(|a| a.parse::<IpAddr>().is_ok());
    } else {
        host.split(':').next().unwrap_or("")
    };
    h.parse::<IpAddr>().is_ok()
        || h.eq_ignore_ascii_case(name)
        || h.len() == name.len() + 4
            && h.get(..name.len())
                .is_some_and(|x| x.eq_ignore_ascii_case(name))
            && h.get(name.len()..)
                .is_some_and(|x| x.eq_ignore_ascii_case(".lan"))
}

/// f None: the speed test, which counts the bytes and throws them away.
struct Up {
    f: Option<File>,
    left: usize,
    tok: String,
    close: bool,
    size: usize,
    t0: Instant,
}
static NOISE: [u8; 16384] = [0x5a; 16384];
struct Conn {
    s: Stream,
    ip: IpAddr,
    inb: Vec<u8>,
    out: Vec<u8>,
    off: usize,
    file: &'static [u8],
    foff: usize,
    /** speed test: bytes still to send */
    blast: usize,
    up: Option<Up>,
    close: bool,
    eof: bool,
    drain: Option<Instant>,
    t: Instant,
}
struct Srv {
    name: String,
    ip: String,
    setup: bool,
    tls: Option<Ctx>,
}

impl Conn {
    fn reply(&mut self, code: u16, ct: &str, extra: &str, body: Cow<'static, [u8]>, close: bool) {
        let why = match code {
            200 => "OK",
            302 => "Found",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            405 => "Method Not Allowed",
            413 => "Too Large",
            429 => "Too Many Requests",
            503 => "Busy",
            _ => "Error",
        };
        let coop = if matches!(self.s, Stream::Tls(_)) {
            "Cross-Origin-Opener-Policy: same-origin\r\n"
        } else {
            ""
        }; // browsers ignore it on plain http
        self.out = format!("HTTP/1.1 {code} {why}\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\n{coop}Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; form-action 'none'; frame-ancestors 'none'; base-uri 'none'\r\n{extra}{}\r\n", body.len(), if close { "Connection: close\r\n" } else { "" }).into_bytes();
        (self.off, self.foff, self.close, self.file) = (0, 0, close, &[]);
        match body {
            Cow::Borrowed(b) => self.file = b,
            Cow::Owned(b) => self.out.extend_from_slice(&b),
        }
    }
    fn err(&mut self, code: u16, m: &str) {
        let mut o = crate::json::Obj::new();
        o.s("error", m);
        self.reply(
            code,
            "application/json",
            "",
            Cow::Owned(o.end().into_bytes()),
            true,
        )
    }
    fn core(&mut self, cmd: &str, tok: &str, body: &str, close: bool) {
        match ask(
            "/ctl",
            cmd,
            tok,
            &self.ip.to_canonical().to_string(),
            body,
            false,
        ) {
            Ok((code, t, b, _)) => {
                let sec = if matches!(self.s, Stream::Tls(_)) {
                    "; Secure"
                } else {
                    ""
                };
                let ck = match t.as_str() {
                    "-" => String::new(),
                    "!" => format!(
                        "Set-Cookie: a8s=; Path=/; Max-Age=0; HttpOnly; SameSite=Strict{sec}\r\n"
                    ),
                    t => format!("Set-Cookie: a8s={t}; Path=/; HttpOnly; SameSite=Strict{sec}\r\n"),
                };
                self.reply(
                    code,
                    "application/json",
                    &ck,
                    Cow::Owned(b.into_bytes()),
                    close,
                )
            }
            Err(e) => {
                crate::log(&format!("web: core: {e}"));
                self.err(503, "the router is busy, try again")
            }
        }
    }
    /// Returns false when the connection should be dropped.
    fn step(&mut self, srv: &Srv, mut ready: bool) -> Result<bool> {
        loop {
            if let Some(r) = self.once(srv, ready)? {
                return Ok(r);
            }
            ready = false
        }
    }
    /// One request at most; None = go round again. Not recursive, so pipelining cannot eat the stack.
    fn once(&mut self, srv: &Srv, ready: bool) -> Result<Option<bool>> {
        // finish sending first
        let mut turns = 0;
        while self.off < self.out.len() || self.foff < self.file.len() || self.blast > 0 {
            turns += 1;
            if turns > 64 {
                return Ok(Some(true));
            } // others want their turn, too
            let b = if self.off < self.out.len() {
                &self.out[self.off..]
            } else if self.foff < self.file.len() {
                &self.file[self.foff..]
            } else {
                &NOISE[..self.blast.min(NOISE.len())]
            };
            let n = match self.s.write(b) {
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(Some(true)),
                Err(e) => return Err(e),
            };
            if n == 0 {
                return Ok(Some(false));
            }
            if self.off < self.out.len() {
                self.off += n
            } else if self.foff < self.file.len() {
                self.foff += n
            } else {
                self.blast -= n
            }
            self.t = Instant::now();
        }
        if !self.out.is_empty() {
            (self.out, self.off, self.file, self.foff) = (Vec::new(), 0, &[], 0);
            if self.close {
                let _ = self.s.sock().shutdown(std::net::Shutdown::Write);
                return Ok(Some(self.drain.is_some()));
            }
        }
        // refused in the middle of a big upload: swallow the rest for a moment, or the browser never shows our answer
        if let Some(d) = self.drain {
            let mut b = [0u8; 4096];
            for _ in 0..16 {
                match self.s.read(&mut b) {
                    Ok(0) => return Ok(Some(false)),
                    Ok(_) => {}
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) => return Err(e),
                }
            } // and then it is the others' turn
            return Ok(Some(d.elapsed() < Duration::from_secs(10)));
        }
        if ready || self.up.is_some() || matches!(self.s, Stream::Tls(_)) {
            let mut b = [0u8; 16384];
            for _ in 0..if matches!(self.s, Stream::Tls(_)) {
                4096
            } else {
                16
            } {
                // TLS: also empty the library's own buffer
                if self.inb.len() > HEAD + BODY {
                    break;
                }
                match self.s.read(&mut b) {
                    Ok(0) => {
                        self.eof = true;
                        break;
                    }
                    Ok(n) => {
                        self.t = Instant::now();
                        if let Some(u) = &mut self.up {
                            let k = n.min(u.left);
                            if let Some(f) = &mut u.f {
                                f.write_all(&b[..k])?
                            }
                            u.left -= k;
                            self.inb.extend_from_slice(&b[k..n])
                        } else {
                            self.inb.extend_from_slice(&b[..n])
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) => return Err(e),
                }
            }
        }
        if let Some(u) = &self.up {
            if u.left > 0 {
                return Ok(Some(!self.eof));
            }
            let (tok, close) = (u.tok.clone(), u.close);
            if u.f.is_none() {
                let mut o = crate::json::Obj::new();
                o.n("bytes", u.size as u64)
                    .n("ms", u.t0.elapsed().as_millis() as u64);
                self.up = None;
                self.reply(
                    200,
                    "application/json",
                    "",
                    Cow::Owned(o.end().into_bytes()),
                    close,
                );
                return Ok(None);
            }
            self.up = None;
            self.core("image", &tok, "", close);
            return Ok(None);
        }
        let Some(p) = self.inb.windows(4).position(|w| w == b"\r\n\r\n") else {
            if self.inb.len() > HEAD {
                self.inb.clear();
                self.err(431, "request head too large");
                return Ok(None);
            }
            return Ok(Some(!self.eof));
        };
        let head: Vec<u8> = self.inb[..p].to_vec();
        let r = match parse(&head) {
            Ok(r) if p <= HEAD => r,
            Ok(_) => {
                self.err(431, "request head too large");
                self.inb.clear();
                return Ok(None);
            }
            Err((c, m)) => {
                self.inb.clear();
                self.err(c, m);
                return Ok(None);
            }
        };
        let cmd = r.path.strip_prefix("/api/").filter(|_| r.post);
        if !r.post || cmd.is_none() {
            self.inb.drain(..p + 4);
            if r.len > 0 {
                self.err(413, "unexpected data");
                return Ok(None);
            }
            if !host_ok(r.host, &srv.name) {
                if srv.setup {
                    self.err(403, "unknown host name")
                } else {
                    self.reply(
                        302,
                        "text/plain",
                        &format!("Location: http://{}/\r\n", srv.ip),
                        Cow::Borrowed(b""),
                        true,
                    )
                }
            } else if r.post {
                self.err(404, "not found")
            } else if let Some((_, ct, b)) = FILES.iter().find(|f| f.0 == r.path) {
                self.reply(200, ct, "", Cow::Borrowed(b), r.close)
            } else {
                self.err(404, "not found")
            }
            return Ok(None);
        }
        let cmd = cmd.unwrap_or("");
        // Cross-site protection: our own header (forces a CORS preflight, which we never grant),
        // a matching Origin, SameSite cookie, and a known host name.
        let same = r.origin.is_none_or(|o| {
            o.split_once("://")
                .is_some_and(|(_, h)| h.eq_ignore_ascii_case(r.host))
        });
        if !r.ours || !same || !host_ok(r.host, &srv.name) {
            self.inb.clear();
            self.err(403, "request refused");
            return Ok(None);
        }
        if cmd == "upload" {
            if r.len > crate::flash::FW_LEN as usize + 4096 {
                self.inb.clear();
                self.drain = Some(Instant::now());
                self.err(413, "file too large for this router");
                return Ok(None);
            }
            match ask(
                "/ctl",
                "upload",
                r.cookie,
                &self.ip.to_canonical().to_string(),
                &r.len.to_string(),
                true,
            ) {
                Ok((200, _, _, Some(mut f))) => {
                    let mut rest = self.inb.split_off(p + 4);
                    let k = rest.len().min(r.len);
                    f.write_all(&rest[..k])?;
                    self.up = Some(Up {
                        f: Some(f),
                        left: r.len - k,
                        tok: r.cookie.into(),
                        close: r.close,
                        size: r.len,
                        t0: Instant::now(),
                    });
                    self.inb = rest.split_off(k);
                    return Ok(None);
                }
                Ok((c, _, b, _)) => {
                    self.inb.clear();
                    self.drain = Some(Instant::now());
                    self.reply(c, "application/json", "", Cow::Owned(b.into_bytes()), true)
                }
                Err(_) => {
                    self.inb.clear();
                    self.err(503, "the router is busy, try again")
                }
            }
            return Ok(None);
        }
        // speed test between this device and the router: "sink" takes any amount of data, "blast" sends {"mb":"N"}
        if cmd == "sink" {
            if !matches!(
                ask(
                    "/ctl",
                    "session",
                    r.cookie,
                    &self.ip.to_canonical().to_string(),
                    "",
                    false
                ),
                Ok((200, ..))
            ) {
                self.inb.clear();
                self.drain = Some(Instant::now());
                self.err(401, "please log in");
                return Ok(None);
            }
            let mut rest = self.inb.split_off(p + 4);
            let k = rest.len().min(r.len);
            self.up = Some(Up {
                f: None,
                left: r.len - k,
                tok: String::new(),
                close: r.close,
                size: r.len,
                t0: Instant::now(),
            });
            self.inb = rest.split_off(k);
            return Ok(None);
        }
        let public = matches!(cmd, "hello" | "login" | "setup");
        let most = match cmd {
            "setup" => 8192, // may bring the keys of the management tunnel
            _ if public => 2048,
            _ => BODY,
        };
        if r.len > most {
            self.inb.clear();
            self.err(413, "too much data");
            return Ok(None);
        }
        if self.inb.len() < p + 4 + r.len {
            return Ok(Some(!self.eof));
        }
        let body = String::from_utf8(self.inb[p + 4..p + 4 + r.len].to_vec());
        self.inb.drain(..p + 4 + r.len);
        if cmd == "blast" {
            let mb: usize = body
                .ok()
                .and_then(|b| crate::json::flat(&b))
                .and_then(|j| {
                    j.iter()
                        .find(|x| x.0 == "mb")
                        .and_then(|x| x.1.parse().ok())
                })
                .unwrap_or(0);
            if !(1..=2000).contains(&mb) {
                self.err(400, "mb must be 1 to 2000")
            } else if !matches!(
                ask(
                    "/ctl",
                    "session",
                    r.cookie,
                    &self.ip.to_canonical().to_string(),
                    "",
                    false
                ),
                Ok((200, ..))
            ) {
                self.err(401, "please log in")
            } else {
                self.out = format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", mb << 20).into_bytes();
                (self.off, self.file, self.foff, self.close, self.blast) =
                    (0, &[], 0, true, mb << 20);
            }
            return Ok(None);
        }
        match (
            body,
            matches!(cmd, "ev" | "upload" | "image")
                || !cmd.bytes().all(|c| c.is_ascii_lowercase()),
        ) {
            (Ok(b), false) => self.core(cmd, r.cookie, &b, r.close),
            _ => self.err(400, "bad request"),
        }
        Ok(None)
    }
}

/// `a8 web <name> <lan ip> <set-up done 0|1>`
pub fn main(args: &[String]) -> Result<()> {
    let [name, ip, done] = args else {
        return Err(ErrorKind::InvalidInput.into());
    };
    let tls = std::fs::read("/run/a8/tls.crt")
        .ok()
        .zip(std::fs::read("/run/a8/tls.key").ok())
        .and_then(|(c, k)| Ctx::server(&c, &k));
    let l80 = TcpListener::bind("[::]:80").or_else(|_| TcpListener::bind("0.0.0.0:80"))?;
    let l443 = if tls.is_some() {
        TcpListener::bind("[::]:443")
            .or_else(|_| TcpListener::bind("0.0.0.0:443"))
            .ok()
    } else {
        None
    };
    let ls: Vec<(TcpListener, bool)> = std::iter::once((l80, false))
        .chain(l443.map(|l| (l, true)))
        .collect();
    for (l, _) in &ls {
        l.set_nonblocking(true)?
    }
    std::os::unix::fs::chroot("/run/ctl")?;
    std::env::set_current_dir("/")?;
    sys::drop_to(100)?;
    let srv = Srv {
        name: name.clone(),
        ip: ip.clone(),
        setup: done == "1",
        tls,
    };
    let mut cs: Vec<Conn> = Vec::new();
    loop {
        let mut p: Vec<PollFd> = ls
            .iter()
            .map(|(l, _)| PollFd {
                fd: l.as_raw_fd(),
                events: IN,
                revents: 0,
            })
            .collect();
        for c in &cs {
            p.push(PollFd {
                fd: c.s.sock().as_raw_fd(),
                events: if c.out.is_empty() { IN } else { OUT },
                revents: 0,
            })
        }
        sys::wait(&mut p, if cs.is_empty() { -1 } else { 5000 });
        let known = cs.len();
        for (i, (l, tls)) in ls.iter().enumerate() {
            if p[i].revents != 0 {
                while let Ok((s, a)) = l.accept() {
                    if cs.len() >= 24 {
                        break;
                    }
                    let a: SocketAddr = a;
                    if s.set_nonblocking(true).is_err() {
                        continue;
                    }
                    let _ = s.set_nodelay(true);
                    let s = match (&srv.tls, tls) {
                        (Some(c), true) => match c.accept(s) {
                            Some(t) => Stream::Tls(t),
                            None => continue,
                        },
                        _ => Stream::Plain(s),
                    };
                    cs.push(Conn {
                        s,
                        ip: a.ip(),
                        inb: Vec::new(),
                        out: Vec::new(),
                        off: 0,
                        file: &[],
                        foff: 0,
                        blast: 0,
                        up: None,
                        close: false,
                        eof: false,
                        drain: None,
                        t: Instant::now(),
                    })
                }
            }
        }
        let mut i = 0;
        cs.retain_mut(|c| {
            let rev = if i < known {
                p[ls.len() + i].revents
            } else {
                0
            };
            i += 1;
            if rev != 0 && !matches!(c.step(&srv, true), Ok(true)) {
                return false;
            }
            c.t.elapsed() < Duration::from_secs(if c.up.is_some() { 30 } else { 15 })
        });
        // full house: drop whoever has been quiet the longest
        if cs.len() >= 24
            && let Some(i) = (0..cs.len()).max_by_key(|i| cs[*i].t.elapsed())
            && cs[i].t.elapsed() > Duration::from_secs(2)
        {
            cs.swap_remove(i);
        }
    }
}
pub fn hook(cmd: &str, body: &str) -> Result<()> {
    // no waiting for the answer: core may itself be waiting for our parent to stop
    let mut s = UnixStream::connect("/run/ctl/ctl")?;
    let m = format!("{cmd}\n\n\n{body}");
    s.write_all(&(m.len() as u32).to_le_bytes())?;
    s.write_all(m.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn heads() {
        let r = parse(b"POST /api/login?x HTTP/1.1\r\nHost: 192.168.0.1\r\nCookie: x=1; a8s=ab12\r\nX-A8: 1\r\nContent-Length: 12").unwrap();
        assert_eq!(
            (r.post, r.path, r.host, r.cookie, r.ours, r.len),
            (true, "/api/login", "192.168.0.1", "ab12", true, 12)
        );
        for b in [
            "GET / HTTP/1.1",
            "GET /",
            "",
            "PUT / HTTP/1.1\r\nHost: a",
            "GET / HTTP/1.1\r\nHost: a\r\nHost: b",
            "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: 1\r\nContent-Length: 2",
            "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: -1",
            "POST / HTTP/1.1\r\nHost: a\r\nContent-Length: +1",
            "POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: chunked",
            "GET / HTTP/1.1\r\nHost : a",
            "GET / HTTP/1.1\r\nHost: a\r\n b",
            "GET x HTTP/1.1\r\nHost: a",
            "GET / HTTP/1.1\r\nHost: a\nX: b",
        ] {
            assert!(parse(b.as_bytes()).is_err(), "{b}")
        }
    }
    #[test]
    fn hosts() {
        for h in [
            "192.168.0.1",
            "192.168.0.1:80",
            "router",
            "Router.LAN",
            "router.lan:443",
            "[fe80::1]",
        ] {
            assert!(host_ok(h, "router"), "{h}")
        }
        for h in [
            "evil.com",
            "router.evil.com",
            "routerxlan",
            "",
            "192.168.0.1.evil.com",
            "[x]",
            "é.lan",
        ] {
            assert!(!host_ok(h, "router"), "{h}")
        }
    }
}
