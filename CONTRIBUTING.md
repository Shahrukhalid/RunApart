# Contributing

Problems and app requests are welcome as issues. Please also read [how we work together](CODE_OF_CONDUCT.md). Please leave out account names, sign-in links, tokens and logs.

By sending a change you agree that it is published under the project's [MIT licence](LICENSE).

## Build and test

You need a current stable Rust.

```bash
cargo run -p runapart
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

Set `RUNAPART_DATA_DIR` to an empty folder while developing, so your own copies stay out of it.

Pictures of every screen, with made-up data:

```bash
RUNAPART_PICTURES=/tmp/screens cargo test -p runapart --test screens
```

Packages, each on its own system, and a trial of them:

```bash
cargo run -p runapart-tools -- package macos
cargo run -p runapart-tools -- package windows
cargo run -p runapart-tools -- smoke
```

Please write everything that runs in Rust. A check refuses scripts.

Moving pictures of the README, after a change in `crates/tools/src/pictures.rs`:

```bash
cargo run -p runapart-tools -- pictures
```

## Adding an app

A new app is one entry in `crates/core/src/adapter.rs`, with:

1. who made it: bundle identifier and developer team on macOS, file name and signing organisation on Windows
2. how a copy gets its own folder, and which files prove that it uses it (`proof`)
3. what to know when signing in, and what the copies still share

First show on a throwaway computer that two copies run side by side and that the normal folder does not change. Never try an unproven entry with your own signed-in app.
