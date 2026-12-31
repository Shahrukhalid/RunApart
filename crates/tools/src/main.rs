//! Helpers for building and checking RunApart: `cargo run -p runapart-tools -- <name>`.

mod art;
mod authorship;
mod inventory;
mod notices;
mod package;
mod pictures;
mod release;
mod signing;
mod smoke;
mod symbols;
mod update;

use std::ffi::OsStr;
use std::process::{Command, ExitCode};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const NAMES: &str = "\
authorship                       who wrote it, and that nobody else is named
inventory                        what the project is written in, and that everything that runs is Rust
notices                          licences of everything inside
pictures                         draws the pictures of the README
symbols                          makes the font with the symbols of the window
package macos                    app and disk image, on a Mac
package windows [program|pack]   program, zip and installer, on Windows
package store                    the package for the Microsoft Store, after `package windows`
smoke [install|update]           starts what was packaged and looks at its window
release-check                    everything about a release that can be known before
release new|notes|publish        steps of the release workflow
keychain add|remove              the signing certificate on a build machine
signed prepare|collect           files for the signing service, and back
signer                           notes who signed the package that was built here
update-key new <file>|check      the key that signs new versions, for the owner";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = |n: usize| args.get(n).map(String::as_str).unwrap_or_default();
    let done = match word(0) {
        "authorship" => authorship::check(),
        "inventory" => inventory::show(),
        "keychain" => signing::keychain(word(1)),
        "notices" => notices::text().map(|text| print!("{text}")),
        "package" => package::package(word(1), word(2)),
        "pictures" => pictures::draw(),
        "release" => release::release(word(1)),
        "release-check" => release::check(),
        "signed" => signing::signed(word(1)),
        "symbols" => symbols::draw(),
        "signer" => update::note_signer(),
        "update-key" => update::key(word(1), word(2)),
        "smoke" => smoke::smoke(word(1)),
        _ => Err(format!("Choose one:\n\n{NAMES}").into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// What a command prints, if it succeeds.
fn output(program: &str, args: &[&str]) -> Result<String> {
    capture(program, args)
}

fn capture<S: AsRef<OsStr>>(program: impl AsRef<OsStr>, args: impl IntoIterator<Item = S>) -> Result<String> {
    let program = program.as_ref();
    let run = Command::new(program).args(args).output().map_err(|e| format!("{}: {e}", program.display()))?;
    if !run.status.success() {
        return Err(format!("{} failed: {}", program.display(), String::from_utf8_lossy(&run.stderr)).into());
    }
    Ok(String::from_utf8(run.stdout)?)
}

/// Runs a command that shows its own words, with a few variables set for it.
fn run<S: AsRef<OsStr>>(
    program: impl AsRef<OsStr>,
    args: impl IntoIterator<Item = S>,
    env: &[(&str, &str)],
) -> Result<()> {
    let program = program.as_ref();
    let status = Command::new(program)
        .args(args)
        .envs(env.iter().copied())
        .status()
        .map_err(|e| format!("{}: {e}", program.display()))?;
    if status.success() { Ok(()) } else { Err(format!("{} failed: {status}", program.display()).into()) }
}

/// The version of this workspace. This program is built from it, so it knows.
fn version() -> Result<String> {
    Ok(env!("CARGO_PKG_VERSION").to_owned())
}
