# How RunApart works

## Parts

| Crate | What it is |
|---|---|
| `crates/core` | All rules, plus the command line `runapart-cli` |
| `crates/app` | The window, tray menu and shortcuts, drawn with egui |
| `crates/testkit` | Stand-in apps that behave well or badly, for the tests. Not shipped |

The window and the command line both go through `engine::Engine`. There is no second path that skips a check.

## Words used in the code

- **Adapter** (`adapter.rs`): a reviewed recipe for one app. It names the signed app, says how to give it another folder, and lists what stays shared
- **Gate**: the check an adapter must pass before profiles open
- **Evidence**: the result of a check, for one app version, recipe revision, system and processor. A different version needs a new result
- **Launch plan**: the exact program, arguments, variables and folders. It is built once and then used unchanged

## Opening a profile

1. Take the profile's lock. A second request at the same moment is refused.
2. Look for a running program that was started with this exact folder. If there is one, bring it forward and stop here. If it is unclear, stop.
3. Find the app again and verify its signature.
4. Refuse if an organisation policy forces one shared folder.
5. Require a passed check for this exact version.
6. Start it and wait until its own process is up, stays up and uses the folder. An app that hands over to an open copy does not count as opened.

Process numbers are reused by the system, so a profile's window is recognised by the folder in its command line, never by number alone. If the list of programs cannot be read, the state is "unknown", not "closed".

## The checks

**Browser check** (`fixture.rs`, `separation.rs`). A page on the loopback address opens in two empty profiles at once. Each must start empty, stores its own random marker in a cookie and in local storage, and must still see only its own marker while both are open. Everything is closed and opened again in reverse order, and each profile must have kept its own marker.

**Launch check** for desktop apps. Two empty copies must run side by side, each writing to its own folder, while the app's normal folder does not change. It does not sign in, so it says nothing about accounts.

The tests run both checks against stand-in apps that ignore their folder, write to two places, or hand over to an open copy. All of those must fail.

## Data

One JSON file, `profiles.json`, changed under a lock and replaced in one step, with a backup of the previous version. Profile folders have short random names, because some apps put sockets inside them and macOS limits those paths to about 100 characters.

## Decisions

- **egui** for the window: one Rust program without a web view. The cost is that text fields and menus are drawn by the app and not by the system. They carry names for screen readers.
- **JSON file instead of a database**: the data is small, and the file can be read when something goes wrong.
- **macOS starts apps through NSWorkspace**, so permission requests belong to the app and not to RunApart.
- **Windows Store packages are refused**: Windows starts them itself, so a separate folder cannot be guaranteed.
