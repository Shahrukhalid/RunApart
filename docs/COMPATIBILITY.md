# Compatibility

What is known about each app, and how. Three things are kept apart everywhere, also in the app:

| | What it means | Who says so |
|---|---|---|
| **Starts** | A separate process runs beside the normal app | RunApart sees it |
| **Own folder** | That process wrote to the folders it was given, in this start | RunApart sees it, at every start |
| **Own account** | The window shows the account you expect | Only you can see it. RunApart asks and remembers your answer |

"Own account" was **not tested with real accounts** for any app. That needs test accounts and is the first point in [NEXT.md](../NEXT.md).

## Tried with the real apps

30 December 2026, build machines with macOS 15 (Apple silicon) and Windows Server 2025 (x64), nobody signed in. Two copies beside the normal app, opened, closed, and opened again with the files of the last time, three starts each.

| App | macOS | Windows |
|---|---|---|
| Claude | 19.9903.1: starts and own folder, 6 of 6 | 20.10192.0.0: starts and own folder, 6 of 6. Hidden window comes back |
| ChatGPT | 26.1212.21740: 6 of 6 | 26.1218.14179.0: 6 of 6. Hidden window comes back |
| Grok Build (Cursor) | 3.34.23: 6 of 6 | 3.36.19: 8 of 8 |
| VS Code | 1.150.0: 6 of 6 | 1.151.1: 8 of 8 |
| Antigravity | 2.40.1: copies refused, the normal app opens | 2.43.1.0: the same |
| Antigravity IDE | Not tried | Not tried |

On macOS every copy quit when asked. On Windows, Claude and ChatGPT go on in the notification area after **Close**, and were ended with the separate question; the others quit.

Not tried: Windows 10, Windows 11 and Windows on ARM, Intel Macs, macOS 12 to 14, restarting the computer, and the update of an app while copies exist.

## Each app

### Claude

- **Own folder through** `--user-data-dir` and `CLAUDE_USER_DATA_DIR`; `CLAUDE_CONFIG_DIR` for Claude Code inside it.
- **Where the login is.** In the app's data folder, encrypted with a key from the system's password store that all copies share. For Claude Code, the maker describes separate configuration folders as the way to keep several accounts ([documentation](https://code.claude.com/docs/en/authentication)).
- **Signing in.** Use the email address and type the code. A sign-in link opened on the same computer goes to whichever Claude the system picks.
- **Windows.** Closed windows go on in the notification area. **Close** says so. **Show** brings the window back.
- Installers: the current package and the earlier one.

### ChatGPT

- **Own folder through** `--user-data-dir`, `CODEX_ELECTRON_USER_DATA_PATH` and `CODEX_HOME`.
- **Where the login is.** In `auth.json` under `CODEX_HOME`, or in the system's password store, depending on the setting `cli_auth_credentials_store` ([documentation](https://learn.chatgpt.com/docs/auth)). An organisation can enforce one of them. With the password store, whether copies stay apart was not tested.
- **Shared.** The browser extension connects to the copy that was opened last. The app's own updater is off in copies.

### Grok Build (Cursor)

- **Own folder through** `--user-data-dir` and `--extensions-dir`.
- **Shared.** Rules and tool connections in `.cursor` in your home folder.

### VS Code

- **Own folder through** `--user-data-dir`, `--extensions-dir`, `--shared-data-dir`, and `COPILOT_HOME` for Copilot.
- **Shared.** Some extensions keep files in your home folder.
- **Portable mode is refused.** With a `data` folder beside the app, VS Code ignores the folders it is given ([documentation](https://code.visualstudio.com/docs/setup/portable)). The same check applies to Grok Build.

### Antigravity and Antigravity IDE: paused

Google describes one sign-in for the app, the IDE and the command line on a computer. Signing in to one shares it with the others, and there is no option for a second account or another place ([documentation](https://antigravity.google/docs/cli/install)).

Version 0.3.0 started copies with a home folder of their own and told them they ran over SSH, so that the login went into a file. That is not documented, may stop working with any update, and could then change the login of your normal Antigravity. So it was removed, and no copies are opened. Existing ones stay in the list with their data and can be renamed, put away or removed. Your normal Antigravity is not touched.

It comes back when Google offers a supported way. RunApart does not switch accounts to get around usage limits.

## When a check counts

A check belongs to one app version, one system version and one way of starting the app (`revision` in `adapter.rs`). If any of them changes, the copy is checked again when it opens, and until then it does not count as verified.
