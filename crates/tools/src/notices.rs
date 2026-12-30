//! Collects the licence texts of everything that is linked into the programs.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::Path;

use serde_json::Value;

use crate::{Result, output};

fn part<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// All of it as one text, for the file beside the program.
pub fn text() -> Result<String> {
    let version = output("rustc", &["-vV"])?;
    let host = version.lines().find_map(|l| l.strip_prefix("host: ")).ok_or("rustc does not say where it runs")?;
    let meta = output("cargo", &["metadata", "--format-version", "1", "--locked", "--filter-platform", host])?;
    let meta: Value = serde_json::from_str(&meta)?;
    let packages: HashMap<&str, &Value> = list(&meta["packages"]).iter().map(|p| (part(p, "id"), p)).collect();
    let nodes: HashMap<&str, &Value> = list(&meta["resolve"]["nodes"]).iter().map(|n| (part(n, "id"), n)).collect();

    // Follow normal dependencies only: build tools and test helpers are not shipped.
    let ours = |p: &Value| matches!(part(p, "name"), "runapart" | "runapart-core" | "runapart-setup");
    let mut wanted = HashSet::new();
    let mut stack: Vec<&str> = packages.iter().filter(|(_, p)| ours(p)).map(|(id, _)| *id).collect();
    while let Some(current) = stack.pop() {
        if wanted.insert(current) {
            let deps = nodes.get(current).map(|n| list(&n["deps"])).unwrap_or_default();
            let normal = deps.iter().filter(|d| list(&d["dep_kinds"]).iter().any(|k| k["kind"].is_null()));
            stack.extend(normal.map(|d| part(d, "pkg")));
        }
    }
    let mut shipped: Vec<&Value> =
        wanted.iter().filter_map(|id| packages.get(id).copied()).filter(|p| p["source"].is_string()).collect();
    shipped.sort_by_key(|p| (part(p, "name"), part(p, "version")));
    if shipped.is_empty() {
        return Err("No dependencies were found, which cannot be right.".into());
    }

    let mut out = Vec::new();
    let line = "=".repeat(78);
    writeln!(out, "RunApart uses the software below. Each part belongs to its authors.\n")?;
    for (title, name) in [
        ("Figtree typeface", "Figtree-OFL.txt"),
        ("Noto Sans Arabic typeface", "NotoSansArabic-OFL.txt"),
        ("Phosphor Icons", "Symbols-MIT.txt"),
    ] {
        let words = std::fs::read_to_string(Path::new("crates/app/assets/fonts").join(name))?;
        writeln!(out, "{line}\n{title}\n{line}\n{words}")?;
    }
    // Many parts share the same text word for word; it is printed once with all their names.
    let mut texts: Vec<(String, Vec<&str>)> = Vec::new();
    let mut known: BTreeMap<String, usize> = BTreeMap::new();
    for package in shipped {
        let name = part(package, "name");
        let licence = package["license"].as_str().unwrap_or("see its text");
        writeln!(out, "{name} {}  {licence}  {}", part(package, "version"), part(package, "repository"))?;
        let folder = Path::new(part(package, "manifest_path")).parent().ok_or("a package without a folder")?;
        let mut files: Vec<_> = std::fs::read_dir(folder)?.flatten().map(|e| e.path()).collect();
        files.sort();
        for file in files.iter().filter(|f| f.is_file()) {
            let upper = file.file_name().unwrap_or_default().to_string_lossy().to_uppercase();
            if !["LICEN", "COPYING", "NOTICE", "UNLICENSE"].iter().any(|start| upper.starts_with(start)) {
                continue;
            }
            let words = String::from_utf8_lossy(&std::fs::read(file)?).replace("\r\n", "\n").trim().to_owned();
            let at = *known.entry(words.clone()).or_insert_with(|| {
                texts.push((words, Vec::new()));
                texts.len() - 1
            });
            if !texts[at].1.contains(&name) {
                texts[at].1.push(name);
            }
        }
    }
    for (words, names) in texts {
        writeln!(out, "\n{line}\n{}\n{line}\n{words}", names.join(", "))?;
    }
    Ok(String::from_utf8(out)?)
}
