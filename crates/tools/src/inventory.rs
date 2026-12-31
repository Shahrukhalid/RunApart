//! What this project is written in. `inventory` lists every tracked file by kind and fails when
//! something that runs is not Rust: a script, a page's code, a build file of another language, or a
//! command line hidden in a workflow or in the program itself.

use std::collections::BTreeMap;
use std::path::Path;

use crate::{Result, output};

/// Endings of things that are run, or that become something that is run, outside Cargo.
const SCRIPTS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "fish",
    "ps1",
    "psm1",
    "bat",
    "cmd",
    "vbs",
    "py",
    "rb",
    "pl",
    "lua",
    "js",
    "mjs",
    "cjs",
    "ts",
    "tsx",
    "jsx",
    "php",
    "swift",
    "m",
    "mm",
    "c",
    "cc",
    "cpp",
    "h",
    "go",
    "java",
    "kt",
    "cs",
    "applescript",
    "scpt",
    "iss",
    "nsi",
    "wxs",
    "html",
    "css",
    "ipynb",
    "gradle",
    "awk",
];
const SCRIPT_NAMES: &[&str] = &["Makefile", "Justfile", "justfile", "Dockerfile", "Rakefile", "Vagrantfile"];
/// The only commands a workflow may give: Cargo, Rust's own installer and nothing around them.
const DIRECT: &[&str] = &["cargo ", "rustup "];
/// Joins several commands or works on text, so it belongs into a program.
const SHELL: &[&str] = &["&&", "||", "|", ";", "$(", "`", ">", "<"];

pub fn show() -> Result<()> {
    let mut kinds: BTreeMap<String, (usize, u64)> = BTreeMap::new();
    for file in tracked()? {
        let kind = Path::new(&file).extension().map_or_else(|| "(none)".into(), |e| e.to_string_lossy().into_owned());
        let size = std::fs::metadata(&file).map_or(0, |m| m.len());
        let entry = kinds.entry(kind).or_default();
        *entry = (entry.0 + 1, entry.1 + size);
    }
    println!("{:<12}{:>7}{:>12}", "kind", "files", "bytes");
    for (kind, (files, bytes)) in &kinds {
        println!("{kind:<12}{files:>7}{bytes:>12}");
    }
    check()
}

/// Also the files that are not added yet, so a script is noticed before it is committed.
fn tracked() -> Result<Vec<String>> {
    let list = output("git", &["ls-files", "--cached", "--others", "--exclude-standard"])?;
    Ok(list.lines().filter(|l| Path::new(l).is_file()).map(str::to_owned).collect())
}

pub fn check() -> Result<()> {
    let mut wrong = Vec::new();
    for file in tracked()? {
        let path = Path::new(&file);
        if let Some(why) = why_not(&file) {
            wrong.push(format!("{file}: {why}"));
            continue;
        }
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        if text.starts_with("#!/") || text.starts_with("#! ") {
            wrong.push(format!("{file}: it starts another program"));
        }
        if file.starts_with(".github/") && (file.ends_with(".yml") || file.ends_with(".yaml")) {
            wrong.extend(
                commands(&text).into_iter().filter_map(|c| hidden(&c).map(|why| format!("{file}: {why}: {c}"))),
            );
        }
        if file.ends_with(".rs") && !file.starts_with("crates/tools/src/inventory.rs") {
            wrong.extend(shells(&text).into_iter().map(|line| format!("{file}: it starts a shell: {line}")));
        }
    }
    if wrong.is_empty() {
        println!("Everything that runs is Rust.");
        return Ok(());
    }
    Err(format!("Not Rust:\n{}", wrong.join("\n")).into())
}

fn why_not(file: &str) -> Option<&'static str> {
    let path = Path::new(file);
    let name = path.file_name()?.to_string_lossy();
    let kind = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    (SCRIPTS.contains(&kind.as_str()) || SCRIPT_NAMES.contains(&name.as_ref()))
        .then_some("a script or source of another language")
}

/// What stands after each `run:` of a workflow, block texts included.
fn commands(workflow: &str) -> Vec<String> {
    let mut commands = Vec::new();
    let mut lines = workflow.lines().peekable();
    let deep = |line: &str| line.len() - line.trim_start().len();
    while let Some(line) = lines.next() {
        let bare = line.trim_start().trim_start_matches("- ");
        if let Some(shell) = bare.strip_prefix("shell:") {
            commands.push(format!("shell {}", shell.trim()));
        }
        let Some(rest) = bare.strip_prefix("run:") else { continue };
        if !matches!(rest.trim(), "" | "|" | ">" | "|-" | ">-") {
            commands.push(rest.trim().to_owned());
            continue;
        }
        while let Some(next) = lines.next_if(|next| next.trim().is_empty() || deep(next) > deep(line)) {
            commands.extend(Some(next.trim().to_owned()).filter(|n| !n.is_empty()));
        }
    }
    commands
}

fn hidden(command: &str) -> Option<&'static str> {
    if !DIRECT.iter().any(|d| command.starts_with(d)) {
        return Some("not a direct Cargo command");
    }
    SHELL.iter().any(|s| command.contains(s)).then_some("shell logic")
}

/// Lines of the program that start an interpreter with words to interpret. Names in tests and in
/// lists do not count, only a command that is really built.
fn shells(source: &str) -> Vec<String> {
    const NAMES: [&str; 10] =
        ["sh", "/bin/sh", "bash", "/bin/bash", "zsh", "cmd", "cmd.exe", "powershell", "powershell.exe", "osascript"];
    let starts = |line: &str| NAMES.iter().any(|n| line.contains(&format!("Command::new(\"{n}\")")));
    let makes = |line: &str| line.contains("\"#!/") && (line.contains("write(") || line.contains("format!("));
    let program = source.split("#[cfg(test)]\nmod tests").next().unwrap_or(source);
    program.lines().filter(|l| starts(l) || makes(l)).map(|l| l.trim().to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_are_noticed_and_data_is_not() {
        for file in ["scripts/x.sh", "a/b.PS1", "setup.iss", "Makefile", "web/app.ts"] {
            assert!(why_not(file).is_some(), "{file}");
        }
        for file in
            ["crates/app/src/main.rs", "Cargo.toml", "README.md", "a.png", ".github/workflows/ci.yml", "LICENSE"]
        {
            assert!(why_not(file).is_none(), "{file}");
        }
    }

    #[test]
    fn workflows_only_call_cargo() {
        let yaml = "steps:\n  - run: cargo test --locked\n  - name: x\n    run: |\n      version=$(sed x)\n      cargo build\n  - uses: a/b\n    shell: pwsh\n    run: cargo run > file\n";
        let found = commands(yaml);
        assert_eq!(found, ["cargo test --locked", "version=$(sed x)", "cargo build", "shell pwsh", "cargo run > file"]);
        let wrong: Vec<bool> = found.iter().map(|c| hidden(c).is_some()).collect();
        assert_eq!(wrong, [false, true, false, true, true]);
    }

    #[test]
    fn shells_in_the_program_are_noticed() {
        assert_eq!(shells("Command::new(\"/bin/sh\").arg(\"-c\")").len(), 1);
        assert_eq!(shells("std::fs::write(&file, format!(\"#!/bin/sh\\n\"))").len(), 1);
        assert_eq!(shells("Command::new(\"/usr/bin/open\")\nlet known = \"bash\";").len(), 0);
        assert_eq!(shells("fn x() {}\n#[cfg(test)]\nmod tests {\n    let s = format!(\"#!/bin/sh\");\n}").len(), 0);
    }
}
