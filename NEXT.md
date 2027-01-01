# Start here

For everyone who takes over work on RunApart. As of 1 January 2027, version 0.8.0.

## What it is

RunApart opens many separate copies of official **desktop apps**, each with its own login and its own folder, on macOS and Windows. It is not for websites, brings no app installers along, and looks and works the same on both systems. The window is in English only.

## Read in this order

1. [README](README.md): what people get, and the list of apps
2. [Compatibility](docs/COMPATIBILITY.md): what was tried with each app, and why some are not offered
3. [Architecture](docs/ARCHITECTURE.md): how a copy is kept apart
4. [Contributing](CONTRIBUTING.md) and [Testing](docs/TESTING.md): build, tests, how to add an app
5. [Releasing](docs/RELEASING.md): a new version in `Cargo.toml` that reaches `main` is published by itself when every check is green

| Where | What |
|---|---|
| `crates/core` | Everything without a window: the list of apps (`adapter.rs`), starting and recognising copies (`engine.rs`, `process.rs`), macOS and Windows (`platform/`) |
| `crates/app` | The window |
| `crates/update`, `crates/setup` | Updates, and the installer for Windows |
| `crates/testkit`, `crates/tools` | A stand-in app for tests, and packages, pictures and checks |

## Next, most important first

1. **Real accounts.** Claude and ChatGPT were used with several accounts. All others were only opened with nobody signed in, the ten apps that are new in 0.8.0 too. Two test accounts per app, never your main ones. [The list to tick](docs/TRIAL.md). Write the result in [Compatibility](docs/COMPATIBILITY.md).
2. **Apps that could not be finished.** Trae on a Mac: a helper that names the same folder is counted as a second copy, see `owners_of` in `process.rs`. Genspark, Qwen, Mistral Vibe and Meta AI on a Mac: the makers do not let build machines download them, so they have to be tried on a Mac of your own. MiniMax Code: does not start with a home folder of its own on Windows.
3. **First real update.** Watch one installed RunApart go to the next version. So far that was only done on build machines.
4. **Microsoft Store edition.** Finished on the branch `next/store`, not merged. It waits for the company's store account; the steps are in `docs/STORE.md` on that branch. Bring `main` into it first.
5. **Signing for macOS.** Prepared and switched off, waits for the company's Apple account. [Step by step](docs/SIGNING.md). Releases do not wait for it.
6. **Windows 10 and 11** on a real desktop: window to the front, notification area, high-resolution screen.
7. Screen readers: VoiceOver and Narrator. Intel Macs and Windows on ARM: build and test separately.
8. **Antigravity**: look at every update of it. Change to a supported way as soon as its maker offers one.

## Good to know

- Checks that stop with "The job was not acquired by Runner" only found no free Mac. Run the failed jobs again.
- `Test on macOS` is the only check that runs the code for the Mac. A change that is quick on Linux can be slow there.
- Never run old checks again while new ones are going: that cancels the new ones.
- Entries in `OLD_SITES` look unused. They keep copies of websites from 0.5 to 0.7 working, so leave them in.
