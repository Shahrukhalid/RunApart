use std::process::{Command, Output};

fn cli(data: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_runapart-cli")).args(args).env("RUNAPART_DATA_DIR", data).output().unwrap()
}

fn text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr)
}

#[test]
fn creates_lists_archives_and_removes() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let made = cli(&data, &["create", "kimi-code-cli", "--names", "Personal,Client Ünï"]);
    assert!(made.status.success(), "{}", text(&made));
    assert!(text(&cli(&data, &["list"])).contains("Client Ünï"));
    let listed: serde_json::Value = serde_json::from_slice(&cli(&data, &["list", "--json"]).stdout).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 2);

    assert_eq!(
        cli(&data, &["remove", "personal", "--yes", "--permanently"]).status.code(),
        Some(2),
        "not archived yet"
    );
    assert!(cli(&data, &["archive", "personal"]).status.success());
    assert_eq!(cli(&data, &["remove", "personal"]).status.code(), Some(2), "asks first");
    assert!(cli(&data, &["remove", "personal", "--yes", "--permanently"]).status.success());
    assert!(!text(&cli(&data, &["list", "--all"])).contains("Personal"));
}

#[test]
fn explains_what_it_will_not_do() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let shared = cli(&data, &["check", "google-antigravity-app"]);
    assert_eq!(shared.status.code(), Some(3));
    assert!(text(&shared).contains("sign-in is shared"));
    assert_eq!(cli(&data, &["create", "http://example.com"]).status.code(), Some(2));
    assert_eq!(cli(&data, &["open", "nobody"]).status.code(), Some(2));
    let site = cli(&data, &["inspect", "https://example.com/?token=abc"]);
    assert!(text(&site).contains("https://example.com/\n") && !text(&site).contains("abc"));
}

/// The tool must get the profile's own folder, and must not get another profile's or a key.
#[cfg(unix)]
#[test]
fn terminal_tools_run_with_their_own_folder_only() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let bin = tmp.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let tool = bin.join("kimi");
    std::fs::write(
        &tool,
        "#!/bin/sh\necho \"home=$KIMI_CODE_HOME key=$OPENAI_API_KEY other=$CLAUDE_CONFIG_DIR args=$*\"\nexit 7\n",
    )
    .unwrap();
    std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(cli(&data, &["create", "kimi-code-cli", "--names", "A,B"]).status.success());
    let run = |name: &str| {
        Command::new(env!("CARGO_BIN_EXE_runapart-cli"))
            .args(["run", name, "--", "hello world", "--flag"])
            .env("RUNAPART_DATA_DIR", &data)
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("KIMI_CODE_HOME", "/somewhere/else")
            .env("CLAUDE_CONFIG_DIR", "/somewhere/else")
            .env("OPENAI_API_KEY", "not-a-real-key")
            .output()
            .unwrap()
    };
    let (a, b) = (run("a"), run("b"));
    assert_eq!(a.status.code(), Some(7), "{}", text(&a));
    let (a, b) = (text(&a), text(&b));
    assert!(a.contains("key= other= args=hello world --flag"), "{a}");
    assert!(!a.contains("/somewhere/else"));
    assert_ne!(a, b);
}
