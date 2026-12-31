//! What a RunApart shortcut on a Mac starts: it reads from its own bundle which profile it stands
//! for, and hands over to RunApart. It decides nothing else and changes nothing.

#[cfg(target_os = "macos")]
fn main() {
    use std::os::unix::process::CommandExt;
    let Some((program, id)) = runapart_core::platform::shortcut_target() else { std::process::exit(1) };
    // Only comes back if RunApart could not be started.
    let e = std::process::Command::new(program).arg("--open").arg(id.to_string()).exec();
    eprintln!("{e}");
    std::process::exit(1);
}

/// Windows has links for this.
#[cfg(not(target_os = "macos"))]
fn main() {}
