//! A tiny local page used to prove that two browser profiles keep their own storage.
//!
//! It listens on the loopback address only, for a few minutes at most, under a random path. It
//! handles made-up markers and never sees a real website, cookie or account.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::error::{Error, Result};

const LIFETIME: Duration = Duration::from_secs(1200);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phase {
    /// First visit: must be empty, then the marker is stored.
    Write,
    /// All windows open together: each must still see only its own marker.
    Read,
    Close,
    /// After every window was closed and opened again in reverse order.
    Reopen,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Self::Write => "write",
            Self::Read => "read",
            Self::Close => "close",
            Self::Reopen => "reopen",
        }
    }
    fn parse(text: &str) -> Option<Self> {
        [Self::Write, Self::Read, Self::Close, Self::Reopen].into_iter().find(|p| p.name() == text)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seen {
    pub cookie: String,
    pub storage: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub before: Seen,
    pub after: Seen,
}

#[derive(Default)]
struct Board {
    phase: Vec<Phase>,
    reports: HashMap<(usize, Phase), Report>,
}

struct Shared {
    secret: String,
    markers: Vec<String>,
    address: SocketAddr,
    board: Mutex<Board>,
    changed: Condvar,
    stop: AtomicBool,
    deadline: Instant,
}

pub struct Fixture {
    shared: Arc<Shared>,
}

impl Fixture {
    pub fn start(slots: usize) -> Result<Self> {
        let failed = |e: std::io::Error| Error::launch(format!("The local test page could not start: {e}"));
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(failed)?;
        let address = listener.local_addr().map_err(failed)?;
        let random = || uuid::Uuid::new_v4().simple().to_string();
        let shared = Arc::new(Shared {
            secret: random(),
            markers: (0..slots).map(|_| random()).collect(),
            address,
            board: Mutex::new(Board { phase: vec![Phase::Write; slots], ..Default::default() }),
            changed: Condvar::new(),
            stop: AtomicBool::new(false),
            deadline: Instant::now() + LIFETIME,
        });
        let server = Arc::clone(&shared);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if server.stop.load(Ordering::Relaxed) || Instant::now() > server.deadline {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let server = Arc::clone(&server);
                std::thread::spawn(move || {
                    let _ = server.handle(stream);
                });
            }
        });
        Ok(Self { shared })
    }

    pub fn url(&self, slot: usize, phase: Phase) -> String {
        format!("http://{}/{}/{slot}/{}", self.shared.address, self.shared.secret, phase.name())
    }

    pub fn marker(&self, slot: usize) -> &str {
        &self.shared.markers[slot]
    }

    pub fn markers(&self) -> &[String] {
        &self.shared.markers
    }

    /// Tells open pages what to do next.
    pub fn announce(&self, slot: usize, phase: Phase) {
        self.board().phase[slot] = phase;
    }

    pub fn wait_for(&self, slot: usize, phase: Phase, limit: Duration) -> Option<Report> {
        let begin = Instant::now();
        let mut board = self.board();
        loop {
            if let Some(report) = board.reports.get(&(slot, phase)) {
                return Some(report.clone());
            }
            let left = limit.checked_sub(begin.elapsed())?;
            board = self.shared.changed.wait_timeout(board, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    fn board(&self) -> std::sync::MutexGuard<'_, Board> {
        self.shared.board.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        // Wakes the accept loop so the port closes now.
        let _ = TcpStream::connect_timeout(&self.shared.address, Duration::from_millis(500));
    }
}

struct Request {
    method: String,
    path: String,
    host: String,
    origin: Option<String>,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<Option<Request>> {
    const MAX_HEAD: usize = 16 * 1024;
    const MAX_BODY: usize = 4 * 1024;
    let mut data = Vec::new();
    let mut chunk = [0u8; 2048];
    let head_end = loop {
        if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
        let n = stream.read(&mut chunk)?;
        if n == 0 || data.len() + n > MAX_HEAD {
            return Ok(None);
        }
        data.extend_from_slice(&chunk[..n]);
    };
    let Ok(head) = std::str::from_utf8(&data[..head_end]) else {
        return Ok(None);
    };
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (method, path) = (first.next().unwrap_or_default().to_owned(), first.next().unwrap_or_default().to_owned());
    let (mut host, mut origin, mut length) = (String::new(), None, 0usize);
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            return Ok(None);
        };
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "host" => host = value.to_owned(),
            "origin" => origin = Some(value.to_owned()),
            "content-length" => match value.parse() {
                Ok(n) if n <= MAX_BODY => length = n,
                _ => return Ok(None),
            },
            _ => {}
        }
    }
    let mut body = data[head_end + 4..].to_vec();
    while body.len() < length {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(None);
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(length);
    Ok(Some(Request { method, path, host, origin, body }))
}

impl Shared {
    fn handle(&self, mut stream: TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        stream.set_write_timeout(Some(Duration::from_secs(10)))?;
        let Some(request) = read_request(&mut stream)? else {
            return respond(&mut stream, "400 Bad Request", "text/plain", "", b"");
        };
        let (status, kind, policy, body) = self.answer(&request);
        respond(&mut stream, status, kind, &policy, body.as_bytes())
    }

    fn answer(&self, request: &Request) -> (&'static str, &'static str, String, String) {
        let refuse = |status| (status, "text/plain", String::new(), String::new());
        let address = self.address.to_string();
        // The exact host blocks other sites from reaching this page through DNS tricks.
        if request.host != address || Instant::now() > self.deadline {
            return refuse("403 Forbidden");
        }
        let parts: Vec<&str> = request.path.trim_start_matches('/').split('/').collect();
        let [secret, slot, action, rest @ ..] = parts.as_slice() else {
            return refuse("404 Not Found");
        };
        let Some(slot) = slot.parse::<usize>().ok().filter(|s| *s < self.markers.len()) else {
            return refuse("404 Not Found");
        };
        if *secret != self.secret {
            return refuse("404 Not Found");
        }
        let mut board = self.board.lock().unwrap_or_else(|e| e.into_inner());
        match (request.method.as_str(), *action, rest) {
            ("GET", "next", []) => ("200 OK", "text/plain", String::new(), board.phase[slot].name().to_owned()),
            ("GET", phase @ ("write" | "reopen"), []) => {
                let nonce = uuid::Uuid::new_v4().simple().to_string();
                let policy = format!(
                    "default-src 'none'; connect-src 'self'; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'; base-uri 'none'; form-action 'none'"
                );
                let page = PAGE
                    .replace("@nonce@", &nonce)
                    .replace("@base@", &format!("/{}/{slot}", self.secret))
                    .replace("@phase@", phase)
                    .replace("@marker@", &self.markers[slot]);
                ("200 OK", "text/html; charset=utf-8", policy, page)
            }
            ("POST", "report", [phase]) => {
                if request.origin.as_deref() != Some(&format!("http://{address}")) {
                    return refuse("403 Forbidden");
                }
                let (Some(phase), Ok(report)) = (Phase::parse(phase), serde_json::from_slice::<Report>(&request.body))
                else {
                    return refuse("400 Bad Request");
                };
                board.reports.entry((slot, phase)).or_insert(report);
                self.changed.notify_all();
                refuse("204 No Content")
            }
            _ => refuse("404 Not Found"),
        }
    }
}

fn respond(stream: &mut TcpStream, status: &str, kind: &str, policy: &str, body: &[u8]) -> std::io::Result<()> {
    let policy = if policy.is_empty() { "default-src 'none'" } else { policy };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nContent-Security-Policy: {policy}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: same-origin\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}

const PAGE: &str = r#"<!doctype html><html lang="en"><meta charset="utf-8"><title>RunApart check</title>
<style nonce="@nonce@">body{font:16px/1.5 system-ui,sans-serif;margin:3rem auto;max-width:26rem;padding:0 1rem;color:#17212b;background:#f5f7f8}
@media (prefers-color-scheme:dark){body{color:#e8edf0;background:#161c22}}</style>
<h1>Checking this browser</h1><p>RunApart is making sure that separate profiles keep separate storage. This page is on your own computer, and the window closes by itself.</p>
<script nonce="@nonce@">
const base = "@base@", first = "@phase@", marker = "@marker@";
const read = () => ({ cookie: document.cookie, storage: localStorage.getItem("runapart") ?? "" });
const report = (phase, before) => fetch(`${base}/report/${phase}`, { method: "POST", body: JSON.stringify({ before, after: read() }) });
(async () => {
  const before = read();
  if (first === "write") {
    document.cookie = `runapart=${marker}; path=/; max-age=900; SameSite=Strict`;
    localStorage.setItem("runapart", marker);
  }
  await report(first, before);
  let readDone = first !== "write";
  for (;;) {
    await new Promise(r => setTimeout(r, 300));
    let next;
    try { next = await (await fetch(`${base}/next`)).text(); } catch { continue; }
    if (next === "read" && !readDone) { readDone = true; await report("read", read()); }
    if (next === "close") { window.close(); return; }
  }
})();
</script></html>"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn send(fixture: &Fixture, text: &str) -> String {
        let mut stream = TcpStream::connect(fixture.shared.address).unwrap();
        stream.write_all(text.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = stream.read_to_string(&mut out);
        out
    }

    #[test]
    fn answers_only_the_right_host_path_and_origin() {
        let fixture = Fixture::start(2).unwrap();
        let host = fixture.shared.address.to_string();
        let secret = fixture.shared.secret.clone();
        let get = |path: &str, host: &str| send(&fixture, &format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n"));
        assert!(get(&format!("/{secret}/0/write"), &host).starts_with("HTTP/1.1 200"));
        assert!(get(&format!("/{secret}/0/write"), "evil.example").starts_with("HTTP/1.1 403"));
        assert!(get("/wrong/0/write", &host).starts_with("HTTP/1.1 404"));
        assert!(get(&format!("/{secret}/9/write"), &host).starts_with("HTTP/1.1 404"));
        assert!(get("/favicon.ico", &host).starts_with("HTTP/1.1 404"));

        let body = r#"{"before":{"cookie":"","storage":""},"after":{"cookie":"a","storage":"a"}}"#;
        let post = |origin: &str, body: &str| {
            send(
                &fixture,
                &format!(
                    "POST /{secret}/0/report/write HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                ),
            )
        };
        assert!(post("http://evil.example", body).starts_with("HTTP/1.1 403"));
        assert!(post(&format!("http://{host}"), r#"{"x":1}"#).starts_with("HTTP/1.1 400"));
        assert!(fixture.wait_for(0, Phase::Write, Duration::from_millis(10)).is_none());
        assert!(post(&format!("http://{host}"), body).starts_with("HTTP/1.1 204"));
        assert_eq!(fixture.wait_for(0, Phase::Write, Duration::from_secs(1)).unwrap().after.cookie, "a");
        assert!(send(&fixture, "garbage\r\n\r\n").starts_with("HTTP/1.1 403"));
        assert!(send(&fixture, "POST / HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n").starts_with("HTTP/1.1 400"));
    }

    #[test]
    fn listens_on_loopback_only_and_stops() {
        let fixture = Fixture::start(1).unwrap();
        let address = fixture.shared.address;
        assert!(address.ip().is_loopback());
        drop(fixture);
        std::thread::sleep(Duration::from_millis(300));
        assert!(TcpStream::connect_timeout(&address, Duration::from_millis(500)).is_err());
    }
}
