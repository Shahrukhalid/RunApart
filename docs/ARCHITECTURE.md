# How RunApart works

It starts an app that is already installed once more, with another data folder.

| Crate | What it is |
|---|---|
| `crates/core` | All rules: which apps, how each gets its own folder, starting and recognising copies, the saved list |
| `crates/app` | The window, the tray menu and `--open <id>` for shortcuts, drawn with egui |
| `crates/testkit` | A stand-in app that behaves well or badly, for the tests. Not shipped |

Everything goes through `engine::Engine`.

## The apps

`adapter.rs` has one entry per app: who made it, and what a copy needs to keep to its own folder.

| App | Own folder through |
|---|---|
| Claude | `--user-data-dir`, `CLAUDE_CONFIG_DIR` for Claude Code inside it |
| Grok Build | `--user-data-dir` |
| VS Code | `--user-data-dir`, `--shared-data-dir`, `COPILOT_HOME` |
| ChatGPT | `--user-data-dir`, `CODEX_HOME`, `CODEX_ELECTRON_USER_DATA_PATH`. Its own updater is off in copies |
| Antigravity, Antigravity IDE | `--user-data-dir` and a private home folder. `SSH_CONNECTION` is set, which makes it keep the login in a file there instead of in the password store that all copies share |

VS Code based apps also get their own extensions folder. On macOS the private home folder links to your Git identity, SSH keys, shell setup and keychain, so terminals inside the app still work. On Windows Git is pointed to your own settings.

## Opening a copy

**Open new copies** makes as many entries as chosen, each with the next free name ("Claude 2") and an empty folder, and opens them one after another.

1. Take the copy's lock. A second request at the same moment is refused.
2. Look for a running program that was started with this folder. If there is one, bring it forward and stop here. If it is unclear, stop.
3. Find the app and verify who made it.
4. Start it without API keys and other account settings from the environment.
5. Wait until the copy is up and has written to every folder it was given. If it did not, it would be using the normal login, so it is closed again and the reason is shown.

Step 5 runs every time. An app update that ignores the folders is noticed at once.

Process numbers are reused by the system, so a copy is recognised by the folder in its command line. If the list of programs cannot be read, the state is "Not sure", never "Not open".

## Data

One file, `profiles.json`, changed under a lock and replaced in one step, with a backup of the previous version. The list from before 0.3 is kept as `profiles-before-0.3.json`.

Every copy has a folder with a short random name in `.runapart` in the home folder. On macOS, apps put sockets inside it and those paths may have at most 103 characters. On Windows, what a packaged app writes to `AppData` is moved into the package's own folder, so the copies have to be somewhere else.

## Decisions

- **egui**: one Rust program without a web view. Text fields and menus are drawn by the app, so they carry names for screen readers.
- **A JSON file instead of a database**: the data is small, and the file can be read when something goes wrong.
- **macOS starts apps through NSWorkspace**, so permission requests belong to the app and not to RunApart.
- **Claude and ChatGPT on Windows are app packages** and start through their alias, so they keep their identity.
- **The normal app has its own Open button**, because on macOS its icon only brings forward whichever copy is open.
- **Closing** asks the app to quit. If it stays open with a window, it may be asking something, so it is left alone. If it only stays in the notification area, it is ended.
