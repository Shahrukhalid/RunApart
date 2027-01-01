# How RunApart works

It starts an app that is already installed once more, with another data folder.

| Crate | What it is |
|---|---|
| `crates/core` | All rules: which apps, how each gets its own folder, starting and recognising copies, the saved list |
| `crates/app` | The window, the tray menu and `--open <id>` for shortcuts, drawn with egui |
| `crates/setup` | The installer and the uninstaller for Windows. The windows of the installer are in `crates/app/src/setup.rs` |
| `crates/update` | New versions of RunApart: finding, checking, installing, going back. [How](UPDATES.md) |
| `crates/testkit` | A stand-in app that behaves well or badly, for the tests. Not shipped |
| `crates/tools` | Packaging, signing, the trial of packages, release steps, licence list and the pictures of the README. Not shipped |

Everything that runs is Rust, also what the build machines do. `cargo run -p runapart-tools -- inventory` checks that.

Everything goes through `engine::Engine`.

## The apps

`adapter.rs` has one entry per app: who made it, and what a copy needs to keep to its own folder. `added.rs` makes the same kind of entry for Electron apps that a person adds, with the maker it had at that moment.

| App | Own folder through |
|---|---|
| Claude | `--user-data-dir`, `CLAUDE_CONFIG_DIR` for Claude Code inside it |
| Cursor | `--user-data-dir` |
| VS Code | `--user-data-dir`, `--shared-data-dir`, `COPILOT_HOME` |
| ChatGPT | `--user-data-dir`, `CODEX_HOME`, `CODEX_ELECTRON_USER_DATA_PATH`. Its own updater is off in copies |
| Antigravity, Antigravity IDE, Kimi, Kiro, Trae | `--user-data-dir` and a home folder of its own (`own_home`) |
| Manus, Grok Bot, ZCode, Qoder | They take no folder. The place where all programs keep their data moves with the home folder (`fixed_folder`): `CFFIXED_USER_HOME` on macOS, `APPDATA` and `LOCALAPPDATA` on Windows |
| Gemini, Genspark, Qwen, Replit, Poe, Devin | `--user-data-dir` |
| DeepSeek Harness | `--user-data-dir`, `DSH_HOME` |

VS Code based apps also get their own extensions folder.

A home folder of its own has a link to `Library/Keychains` on macOS, so the app finds the system's password store as usual. Nothing is copied, and removing a copy removes only the link.

`OLD_SITES` are websites from versions 0.5 to 0.7. They are only there for copies that exist.

Each entry has a `revision`. It goes up when RunApart changes how it starts the app, and earlier checks no longer count.

## Opening a copy

1. Take the copy's lock and read its entry again. A second request at the same moment, to open, put away or remove it, is refused.
2. Look at what is running (see below). If the copy is open, bring it forward and stop here. If that is unclear, stop.
3. Find the app and verify who made it.
4. If the folder of a copy that was used before is gone, stop. No empty one takes its place.
5. Note which files are in its folders and when they changed.
6. Start it without API keys and other account settings from the environment.
7. Wait until its own process is up, stays up, and something in **every** folder it was given is new or changed. That is the proof, and it is noted with the version of the app, the system and the way of starting.

Without proof after 25 seconds: a new copy is closed again, because it would be using the normal login. One that was used before may hold work, so it stays open and the person is told.

## Which program is it?

`process.rs` calls a copy open only if one main process was told to use exactly its folder **and** runs from where the app is installed or where this copy was started. Process number and start time must fit too where the program cannot be read. Two processes on one folder, an unknown program, a leftover helper or a list that cannot be read give "Not sure". Some apps leave a helper running for good. So as soon as the app itself is gone, the copy is shown as closed and can be opened again (`Table::app_is_gone`). Before its folder is removed or emptied, helpers get twelve seconds to go, and only those that come from the app or from the copy's own folder are ended (`Table::left_behind`).

If a window cannot be brought forward, the app is not started again. The exception is an app that hid its window in the notification area and is known to show it when asked again (`hands_over`). RunApart then checks that no second process stays.

**Close** asks the app to quit and tells what came of it. `Engine::end` ends it by force, and only the confirmed question calls that.

## RunApart may be closed

A copy belongs to the system and not to RunApart. macOS starts it for RunApart (`NSWorkspace`), and on Windows it is detached and leaves the group of processes RunApart may be in. There is no helper and no service. After a restart RunApart finds open copies by looking at what runs.

If the window is closed while something is still starting, `App::leave` hides it, waits for the answers and ends then. A failure brings it back.

## Links from the browser

`handover.rs`. As long as an app has copies, RunApart is registered for its links (`Engine::tend_links`, looked at after every start of a copy and all the time while the window is there, because many apps take theirs back). `Link::read` lets only plain links of known apps through.

- **macOS** starts or calls RunApart with an Apple event. The chosen copy gets the same event, addressed to its process.
- **Windows** starts `RunApart.exe --link <link>`, a small window with only the question. The chosen copy gets the link by starting its app once more on the same folder, which hands it over and ends. What was registered before is kept beside it in the registry and put back.

With no copy open, the normal app gets the link without a question.

## The installer for Windows

`setup.exe` holds the files. Started by a person, it unpacks `RunApart.exe` into a temporary folder and starts it with `--setup`: that draws the windows and starts `setup.exe /VERYSILENT` with what was chosen. Where no window can be drawn, `setup.exe` asks with a plain dialog of Windows. `/VERYSILENT`, `/DIR=` and `/TASKS=` work as before.

## New copies and signing in

A click on **Open 3 new copies** makes three entries and opens the first. `queue.rs` keeps one line per app: the next one opens when the one before it is confirmed, however many requests were made. **Wrong account** stops that line. The answers are saved with the copy.

Together with others (**Open all**) only copies start that were confirmed and once seen in their own folder. That is looked at again right before each start (`Way::Together`). They start one after another. The first one that does not keep to its folder stops the others of that app. `Metadata::not_together` is the one place that decides it. After a change of the app, its installation, the system or `revision`, every copy is "Needs review" until it was opened by itself and its account was confirmed again. Below about 1 GB of free memory the rest waits for an answer.

## Data

One file, `profiles.json`, changed under a lock and replaced in one step, with a backup of the previous version. Reading never writes.

- `Metadata::sort_out` runs at every read. Entries that contradict each other are put aside, with the same result each time, and nothing is lost.
- `Metadata::contradiction` runs before every save. A list that would mix up two copies is never written.
- A missing list with a backup or with folders of copies is a question to the person, not a first start. [Recovery](RECOVERY.md) has all cases.
- Removing is written down before it begins and carried out in steps. Wherever it is cut short, the next start finishes it or takes it back.
- An answer about a missing or damaged list only counts for the files it was asked about.
- Lists from before are kept as `profiles-before-0.3.json`, `profiles-before-0.3.1.json` and `profiles-before-0.4.json`.

Every copy has a folder with a short random name in `.runapart` in the home folder. On macOS, apps put sockets inside it and those paths may have at most 103 characters. On Windows, what a packaged app writes to `AppData` is moved into the package's own folder, so the copies have to be somewhere else.

## The window

`jobs.rs` does everything slow on other threads. Each answer carries the number of its request, so a late one never closes another dialog, and a time, so an older list never replaces a newer one. One look at the running programs serves the rows, the normal apps and the menu bar, and the window draws again only when something is different.

What was not looked at yet is "Checking". When the list of programs cannot be read, every row is "Not sure".

## Decisions

- **egui**: one Rust program without a web view. Text fields and menus are drawn by the app, so they carry names for screen readers.
- **A JSON file instead of a database**: the data is small, and the file can be read when something goes wrong.
- **Glass from the system** on a Mac, through `window-vibrancy`. A blur of our own would need a picture of the screen, and the permission for it.
- **A shortcut on macOS is a small app** with `open-profile` in it, a compiled program that starts RunApart with the number of the profile. It carries the icon of the app it opens, and the desktop has a link to it. Older ones, with a shell script or without that icon, are replaced at the next start. On Windows a shortcut is a link whose icon was taken from the app and kept in `icons/`, because some apps move with every update.
- **One list of menus** (`menu.rs`) for both systems, with words, keys and what each line does. macOS shows it in its own menu bar, elsewhere the window draws it.
- **No logos in this repository.** They come from the installed app, or from its maker when they are needed.
- **macOS starts apps through NSWorkspace**, so permission requests belong to the app and not to RunApart.
- **Claude and ChatGPT on Windows are app packages** and start through their alias, so they keep their identity.
- **The normal app has its own Open button**, because on macOS its icon only brings forward whichever copy is open.
- **Nothing is ended by force** without a question that says what can be lost.
- **Folders and variables only.** No app is changed and no login is touched. One exception was decided by the owner on 31 December 2026: Antigravity is told that it runs over SSH, because it then keeps its login in the copy's folder. The person is told that Google has not approved it.
- **The person confirms the account.** RunApart could only find out by reading logins, and it never does.
