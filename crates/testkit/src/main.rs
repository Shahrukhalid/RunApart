//! A stand-in for a browser or desktop app. Its file name decides how it behaves:
//!
//! - `honest`: uses the folder it is given.
//! - `shared`: accepts the folder but keeps everything in one common place.
//! - `leaky`: uses its folder and also writes to the common place.
//! - `single`: hands over to a copy that is already open, then exits.
//! - `silent`: opens and never loads the page.
//!
//! The checks must accept the first, give no result for the last and reject all others.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// macOS waits for an app to report that it has started, and asks it politely to quit. A plain
/// program does neither, so the stand-in runs a real, empty app loop there.
#[cfg(target_os = "macos")]
fn main() {
    std::thread::spawn(|| {
        behave();
        std::process::exit(0);
    });
    let main_thread = objc2::MainThreadMarker::new().expect("main thread");
    objc2_app_kit::NSApplication::sharedApplication(main_thread).run();
}

#[cfg(not(target_os = "macos"))]
fn main() {
    behave();
}

fn behave() {
    let exe = std::env::current_exe().expect("own path");
    let mode = exe.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_owned();
    // Beside the program, or beside the .app bundle on macOS.
    let common =
        exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).unwrap_or(&exe).with_file_name("normal");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let given = args.iter().find_map(|a| a.strip_prefix("--user-data-dir=")).map(PathBuf::from);
    let url = args.iter().find(|a| a.starts_with("http://127.0.0.1:"));

    let dir = match (mode.as_str(), given) {
        ("shared", _) | (_, None) => common.clone(),
        (_, Some(dir)) => dir,
    };
    std::fs::create_dir_all(&dir).expect("data folder");
    let _guard = (mode == "single").then(|| {
        std::fs::create_dir_all(&common).expect("common folder");
        let file = std::fs::File::create(common.join("lock")).expect("lock file");
        if file.try_lock().is_err() {
            std::process::exit(0);
        }
        file
    });
    for name in ["Preferences", "Local State", "Cookies", "History"] {
        std::fs::write(dir.join(name), "x").expect("write");
    }
    if mode == "leaky" {
        std::fs::create_dir_all(&common).expect("common folder");
        std::fs::write(common.join("Preferences"), format!("{}", std::process::id())).expect("write");
    }
    match url {
        Some(url) if mode != "silent" => browse(&dir, url),
        _ => std::thread::sleep(Duration::from_secs(150)),
    }
}

/// Speaks the same small protocol as the page in `fixture.rs`.
fn browse(dir: &Path, url: &str) {
    let rest = url.strip_prefix("http://").expect("scheme");
    let (host, path) = rest.split_once('/').expect("path");
    let (base, phase) = path.rsplit_once('/').expect("phase");
    let jar = dir.join("jar");
    let read = || {
        let marker = std::fs::read_to_string(&jar).unwrap_or_default();
        let cookie = if marker.is_empty() { String::new() } else { format!("runapart={marker}") };
        format!(r#"{{"cookie":"{cookie}","storage":"{marker}"}}"#)
    };
    let report = |phase: &str, before: &str| {
        let body = format!(r#"{{"before":{before},"after":{}}}"#, read());
        request(
            host,
            &format!(
                "POST /{base}/report/{phase} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ),
        );
    };
    let page = request(host, &format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n"));
    let before = read();
    if phase == "write" {
        let marker = page.split("marker = \"").nth(1).and_then(|s| s.split('"').next()).expect("marker");
        std::fs::write(&jar, marker).expect("write");
    }
    report(phase, &before);
    let mut read_done = phase != "write";
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_secs(150) {
        std::thread::sleep(Duration::from_millis(200));
        let next = request(host, &format!("GET /{base}/next HTTP/1.1\r\nHost: {host}\r\n\r\n"));
        if next.ends_with("read") && !read_done {
            read_done = true;
            report("read", &read());
        }
        if next.ends_with("close") {
            return;
        }
    }
}

fn request(host: &str, text: &str) -> String {
    let mut out = String::new();
    if let Ok(mut stream) = TcpStream::connect(host) {
        let _ = stream.write_all(text.as_bytes());
        let _ = stream.read_to_string(&mut out);
    }
    out
}
