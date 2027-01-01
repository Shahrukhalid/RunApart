# Contributing

New here? [Start with this page](NEXT.md). Problems and app requests are welcome as issues. Please also read [how we work together](CODE_OF_CONDUCT.md). Please leave out account names, sign-in links, tokens and logs.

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

## Add an app

1. Look for the **official desktop app** on its maker's own site. A website alone is not enough.
2. Try it on a throwaway computer with nobody signed in: two copies beside the normal app, each opened, closed and opened again. First with `--user-data-dir`. If it ignores that, with a home folder of its own (`own_home`), and if it still uses one fixed folder, with `fixed_folder`.
3. Look at where the login goes. If it is in the system's password store under one name for all, the app cannot be offered.
4. Add the entry to `ADAPTERS` in `crates/core/src/adapter.rs`, with who signs the app on each system. Leave out a system where it was not tried.
5. Add the app's sign-in links to `packaging/macos/Info.plist`.
6. Write what happened in [Compatibility](docs/COMPATIBILITY.md), also when the answer is no, and add the app to the table in the [README](README.md).

## Packages and pictures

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
