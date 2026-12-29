# Contributing

Problems and app requests are welcome as issues. Please leave out account names, sign-in links, tokens and logs.

## Build and test

You need a current stable Rust.

```bash
cargo run -p runapart                 # the window
cargo run -p runapart-core -- --help  # the command line
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

Set `RUNAPART_DATA_DIR` to an empty folder while developing, so your own profiles stay out of it.

The test with a real browser opens windows, so it runs only when asked:

```bash
RUNAPART_E2E=google-chrome cargo test -p runapart-testkit --test real_browser -- --nocapture
```

Pictures of every screen, with made-up data:

```bash
RUNAPART_PICTURES=/tmp/screens cargo test -p runapart --test screens
```

## Adding an app

A new recipe goes into `crates/core/src/adapter.rs`, with:

1. the exact app identity: bundle identifier and developer team on macOS, file name and signing organisation on Windows
2. the maker's own documentation for the setting, or a clear note that it is only reported by others
3. an honest line for each area in "What stays separate?". Use Unknown unless it was tested
4. the check that must pass before profiles open

Raise `revision` when a recipe changes. Results from before then stop counting.

The catalog (`crates/core/data/catalog.json`) is for names and links only. It cannot start anything, and fields that look like commands are rejected.

Never test an unproven recipe with your own signed-in app. Use a separate user account or a virtual machine.
