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
| Devin Desktop | 3.14.30833: 6 of 6, also on macOS 26 | 3.18.13: 6 of 6 |
| Poe | 1.1.47: 6 of 6, also on macOS 26 | 1.1.48: 6 of 6. Hidden window comes back |
| Antigravity | 2.40.1: copies refused, the normal app opens | 2.43.1.0: the same |
| Antigravity IDE | Not tried | Not tried |

On macOS every copy quit when asked. On Windows, Claude, ChatGPT and Poe go on in the notification area after **Close**, and were ended with the separate question; the others quit.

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

### Devin Desktop

- Called Windsurf until June 2026. The app kept its identity (`com.exafunction.windsurf`), so both names are the same entry.
- **Own folder through** `--user-data-dir`, `--extensions-dir` and `--shared-data-dir`, as in VS Code, from which it is made.
- **Where the login is.** In the store for secrets inside the app's data folder. That a second account stays apart was not tested.
- **Shared.** Rules, workflows and tool connections in `.codeium` and `.devin` in your home folder.

### Poe

- **Own folder through** `--user-data-dir`. Nothing outside that folder was written by a copy.
- **Windows.** Closed windows go on in the notification area.

### Antigravity and Antigravity IDE: paused

Google describes one sign-in for the app, the IDE and the command line on a computer. Signing in to one shares it with the others, and there is no option for a second account or another place ([documentation](https://antigravity.google/docs/cli/install)).

Version 0.3.0 started copies with a home folder of their own and told them they ran over SSH, so that the login went into a file. That is not documented, may stop working with any update, and could then change the login of your normal Antigravity. So it was removed, and no copies are opened. Existing ones stay in the list with their data and can be renamed, put away or removed. Your normal Antigravity is not touched.

It comes back when Google offers a supported way. RunApart does not switch accounts to get around usage limits.

## Looked at, and not offered

30 December 2026, with the makers' own downloads. An app is only offered when a copy keeps its login to itself, as far as can be seen without an account.

| App, maker | Identity on macOS | What happened | So |
|---|---|---|---|
| Gemini, Google | `com.google.GeminiMacOS`, EQHXZ8M8AV | Ignores another folder. Runs in Apple's sandbox | Not possible |
| Microsoft Copilot | `com.microsoft.m365copilot`, UBF8T346G9 | Takes another folder, but Microsoft accounts may come from the system | Needs review |
| GitHub Copilot, the app | `com.github.githubapp`, VEKTX9H2N7 | A second start shows the first window | Not possible |
| Perplexity | `ai.perplexity.macv3`, 7S8W4W365S | Ignores another folder | Not possible |
| Comet, Perplexity | A browser | Has profiles of its own | Not needed |
| Mistral Vibe, before Le Chat | `ai.mistral.lechat.desktop`, 8FQF64XL6Y | A second start shows the first window | Not possible |
| Grok Bot, Anysphere | `com.anysphere.sand`, DCNK4UB866 | A second start shows the first window | Not possible |
| Grok chat, xAI | None | No desktop app for it was found | |
| DeepSeek chat | None | No desktop app from DeepSeek was found, only ones by others | |
| DeepSeek Harness | `com.deepseek.dsh`, NAN929V4UM | Takes another folder, but all copies use `.dsh` in the home folder. Still a trial version | Needs review |
| Kimi, Moonshot AI | `com.moonshot.kimichat`, 2J9472RW75 | Takes another folder, but parts of it use `.kimi-work` in the home folder | Needs review |
| Qwen, Alibaba | Windows only | The program is not signed, so nobody can tell whether it is genuine | Not offered |
| Manus | `im.manus.desktop`, 5V8XDGQQB6 | A second start shows the first window | Not possible |
| Kiro, Amazon | `dev.kiro.desktop`, 94KV3E626L | Takes another folder, but keeps one login for the computer in `.aws/sso/cache` | Not possible |
| Zed | `dev.zed.Zed`, MQ55VZLNZQ | Takes another folder, but keeps one login in the system's password store ([documentation](https://zed.dev/docs/development)) | Not possible |
| Trae, ByteDance | `com.trae.app`, 79M8227NKH | Takes another folder, but also writes to its normal one | Needs review |
| Qoder | `com.qoder.app`, B6U242QL73 | A second start shows the first window | Not possible |
| Codex | | Is part of ChatGPT now | [ChatGPT](#chatgpt) |
| Claude Code | | A program for the terminal. Inside Claude it is separate in each copy | [Claude](#claude) |

"Needs review" means: it could work, and somebody with two accounts would have to see it.

## When a check counts

A check belongs to one app version, one system version and one way of starting the app (`revision` in `adapter.rs`). If any of them changes, the copy is checked again when it opens, and until then it does not count as verified.
