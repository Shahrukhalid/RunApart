//! Helpers for building and checking RunApart: `cargo run -p runapart-tools -- <name>`.

mod art;
mod authorship;
mod notices;
mod pictures;

use std::process::ExitCode;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    let name = std::env::args().nth(1).unwrap_or_default();
    let done = match name.as_str() {
        "authorship" => authorship::check(),
        "notices" => notices::print(),
        "pictures" => pictures::draw(),
        _ => Err("Choose one: authorship, notices, pictures".into()),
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
    let run = std::process::Command::new(program).args(args).output()?;
    if !run.status.success() {
        return Err(format!("{program} failed: {}", String::from_utf8_lossy(&run.stderr)).into());
    }
    Ok(String::from_utf8(run.stdout)?)
}
