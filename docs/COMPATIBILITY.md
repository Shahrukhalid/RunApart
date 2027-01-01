# Compatibility

What is known about each app, and how. Three things are kept apart everywhere, also in the app:

| | What it means | Who says so |
|---|---|---|
| **Starts** | A separate process runs beside the normal app | RunApart sees it |
| **Own folder** | That process wrote to the folders it was given, in this start | RunApart sees it, at every start |
| **Own account** | The window shows the account you expect | Only you can see it. RunApart asks and remembers your answer |

"Own account" was seen with real accounts by the developer: **Claude and ChatGPT** on 31 December 2026, and by 1 January 2027 most of the other apps in the list. Not every app was tried, and there is no list for each app yet. So look at the account in each window before you use it.

## Tried with the real apps

30 and 31 December 2026, build machines with macOS 15 (Apple silicon) and Windows Server 2025 (x64), nobody signed in. Two copies beside the normal app, opened, closed, and opened again with the files of the last time, three starts each.

| App | macOS | Windows |
|---|---|---|
| Claude | 19.9903.1: starts and own folder, 6 of 6 | 20.10192.0.0: starts and own folder, 6 of 6. Hidden window comes back |
| ChatGPT | 26.1212.21740: 6 of 6 | 26.1218.14179.0: 6 of 6. Hidden window comes back |
| Cursor (Grok Build) | 3.34.23: 6 of 6 | 3.36.19: 8 of 8 |
| VS Code | 1.150.0: 6 of 6 | 1.151.1: 8 of 8 |
| Devin Desktop | 3.14.30833: 6 of 6, also on macOS 26 | 3.18.13: 6 of 6 |
| Poe | 1.1.47: 6 of 6, also on macOS 26 | 1.1.48: 6 of 6. Hidden window comes back |
| Antigravity | 2.40.1: two copies at once, own folders | 2.43.1: the same |
| Antigravity IDE | 2.10.0: two copies at once, own folders | 2.10.0: the same. Google does not sign this program, so RunApart knows it only by its place |
| Kimi | 3.2.33: two copies at once, own folders | 3.2.35: the same |
| DeepSeek Harness | 0.3.0-rc.2: two copies at once, own folders | 0.1.7: the same |
| Gemini | Not offered, see below | 1.29.3: 6 of 6 |
| Grok Bot | 1.11.3: 6 of 6 | 1.17.0: 6 of 6 |
| Manus Studio | 2.1.13: two copies at once, own folders. It asks before it quits | 2.1.15, from the Microsoft Store: 6 of 6 |
| ZCode | 4.2.0: 6 of 6 | 4.2.4: 6 of 6 |
| Genspark | Not tried | 1.0.4562: 6 of 6 |
| Qwen | Not tried | 1.0.3: 6 of 6. Its maker does not sign this program, so RunApart knows it only by its place |
| Kiro | 1.7.25: 6 of 6 | 1.7.124: 6 of 6 |
| Trae | Not offered, see below | 3.6.46: 6 of 6 |
| Qoder | 0.6.9: 6 of 6 | 0.6.13: 6 of 6 |
| Replit | 1.1.35: 6 of 6 | 2026.716.36, from the Microsoft Store: 6 of 6 |

On macOS every copy quit when asked, Manus after a question of its own. On Windows, Claude, ChatGPT, Poe and Kimi go on in the notification area after **Close**, and were ended with the separate question; the others quit.

Not tried: Windows 10, Windows 11 and Windows on ARM, Intel Macs, macOS 12 to 14, restarting the computer, and the update of an app while copies exist.

## Each app

### Claude

- **Own folder through** `--user-data-dir` and `CLAUDE_USER_DATA_DIR`; `CLAUDE_CONFIG_DIR` for Claude Code inside it.
- **Where the login is.** In the app's data folder, encrypted with a key from the system's password store that all copies share. For Claude Code, the maker describes separate configuration folders as the way to keep several accounts ([documentation](https://code.claude.com/docs/en/authentication)).
- **Signing in.** With the browser. At the end RunApart asks which Claude the link is for.
- **Windows.** Closed windows go on in the notification area. **Close** says so. **Show** brings the window back.
- Installers: the current package and the earlier one.

### ChatGPT

- **Own folder through** `--user-data-dir`, `CODEX_ELECTRON_USER_DATA_PATH` and `CODEX_HOME`.
- **Where the login is.** In `auth.json` under `CODEX_HOME`, or in the system's password store, depending on the setting `cli_auth_credentials_store` ([documentation](https://learn.chatgpt.com/docs/auth)). An organisation can enforce one of them. With the password store, whether copies stay apart was not tested.
- **Shared.** The browser extension connects to the copy that was opened last. The app's own updater is off in copies.

### Cursor (Grok Build)

- **Own folder through** `--user-data-dir` and `--extensions-dir`.
- **Shared.** Rules and tool connections in `.cursor` in your home folder.

### VS Code

- **Own folder through** `--user-data-dir`, `--extensions-dir`, `--shared-data-dir`, and `COPILOT_HOME` for Copilot.
- **Shared.** Some extensions keep files in your home folder.
- **Portable mode is refused.** With a `data` folder beside the app, VS Code ignores the folders it is given ([documentation](https://code.visualstudio.com/docs/setup/portable)). The same check applies to Cursor.

### Devin Desktop

- Called Windsurf until June 2026. The app kept its identity (`com.exafunction.windsurf`), so both names are the same entry.
- **Own folder through** `--user-data-dir`, `--extensions-dir` and `--shared-data-dir`, as in VS Code, from which it is made.
- **Where the login is.** In the store for secrets inside the app's data folder. That a second account stays apart was not tested.
- **Shared.** Rules, workflows and tool connections in `.codeium` and `.devin` in your home folder.

### Poe

- **Own folder through** `--user-data-dir`. Nothing outside that folder was written by a copy.
- **Windows.** Closed windows go on in the notification area.

### Antigravity and Antigravity IDE

- **Own folder through** `--user-data-dir`, a home folder of its own, and the variables `SSH_CONNECTION` and `SSH_CLIENT`. With them the app keeps its login in a file in that home folder instead of the one entry in the system's password store.
- **Not approved.** Google describes one sign-in for the app, the IDE and the command line on a computer ([documentation](https://antigravity.google/docs/cli/install)). There is no supported option for a second account. Asked in Google's own forum in December 2026, the answer was that it is neither explicitly permitted nor approved. An update can end it, and could then change the login of your normal Antigravity. RunApart says so at every sign-in.
- RunApart does not switch accounts to get around usage limits, and Google's terms do not allow that.
- Not tried with real accounts.

### Kimi

- **Own folder through** `--user-data-dir` and a home folder of its own, because parts of it use `.kimi-work` there.
- Leaves a helper for browsers running after it was closed. RunApart knows that and opens the copy again all the same.
- **Windows.** Closed windows go on in the notification area.

### DeepSeek Harness

- **Own folder through** `--user-data-dir` and `DSH_HOME`. A trial version, for work with code. It is the only one that DeepSeek has for computers; the chat is a website ([its maker's list](https://www.deepseek.com/en/download/)).

### Gemini

- **Only on Windows.** Own folder through `--user-data-dir`; the login is in there.
- On a Mac the app is another program, whose permissions name a part of the system's password store that belongs to the app and not to a folder. Copies would share the login.

### Grok Bot, Manus Studio, ZCode and Qoder

- They take no folder. **Own folder through** a home folder of its own, with the place in it where all programs keep their data.
- Grok Bot is for bots. The Grok chat has no app for computers ([its maker's list](https://grok.com/product/download)).
- ZCode on a Mac writes its name over what it was started with. RunApart then knows a copy by the number and the start time of its process.
- Manus loads tools of its own into each copy, on a Mac about 1.7 GB.
- Qoder keeps the logins of connected tools in the system's password store, one for all copies.

### Genspark, Qwen and Replit

- **Own folder through** `--user-data-dir`. Nothing outside that folder was written by a copy.

### Kiro and Trae

- **Own folder through** `--user-data-dir` and a home folder of its own. Kiro keeps its login in `.aws/sso/cache` there, Trae its extensions and rules.

### Websites from before

Versions 0.5 to 0.7 could open twelve websites in a window of Chrome, Edge or Brave. RunApart is for desktop apps, so it makes no new copies of them. Copies that exist still open, in the browser that made them, with their login.

## Links from the browser

31 December 2026, the same machines, nobody signed in. Whether a link that is given to one copy arrives in that copy and in no other:

| App | macOS | Windows |
|---|---|---|
| Claude | Accepted by the chosen copy | Accepted by the chosen copy. With the package, Windows asks which app opens the link |
| Kimi | Seen in the log of the chosen copy | Seen in the log of the chosen copy |
| Antigravity, Antigravity IDE, VS Code | Accepted by the chosen copy | Accepted by the chosen copy |
| DeepSeek Harness | Accepted by the chosen copy | Accepted by the chosen copy |
| Grok Bot, Manus, Replit, ZCode, Kiro, Qoder | Accepted by the chosen copy | Accepted by the chosen copy |
| Genspark, Qwen | Not tried | Accepted by the chosen copy |
| Cursor, Devin | Not tried | Not tried |

Claude, Kimi and Antigravity take their links back at every start.

The whole way was tried with the packaged RunApart too: two copies of Claude and of Kimi on a Mac, of Claude, Kimi and Antigravity on Windows, a made-up link opened as a browser does it, the question answered with the keyboard. With no copy open, the normal app got the link. After RunApart was removed on Windows, every link led to its own app again.

## Looked at, and not offered

30 and 31 December 2026, with the makers' own downloads. An app is only offered when a copy keeps its login to itself, as far as can be seen without an account.

| App, maker | Identity on macOS | What happened | So |
|---|---|---|---|
| Gemini on a Mac, Google | `com.google.GeminiMacOS`, EQHXZ8M8AV | Runs several times. Its permissions name a part of the system's password store that belongs to the app and not to a folder, so copies would share the login | Not possible. On Windows it is |
| Perplexity | `ai.perplexity.macv3`, 7S8W4W365S | On a Mac as with Gemini. It has a switch between accounts of its own. For Windows no download was found that a build machine may use | Not possible |
| Comet, Perplexity | A browser | Has profiles of its own | Not needed |
| Microsoft Copilot | `com.microsoft.m365copilot`, UBF8T346G9 | Takes another folder, but its permissions name Microsoft's common place for accounts, one for the whole computer | Needs review |
| GitHub Copilot, the app | `com.github.githubapp`, VEKTX9H2N7 | Runs several times on a Mac, but with the same common place for accounts. On Windows a second start shows the first window | Not possible |
| Factory | `com.electron.factory`, SW6TL4V6Q5 | Takes another folder, but keeps its login in the system's password store, one for all | Not possible |
| OpenCode | `ai.opencode.desktop`, 5NZ4Q7NXJ4 | Every copy needs the same port, so the second one only shows an error | Not possible |
| MiniMax Code | Not tried | Takes another folder, but also keeps files in the home folder. With one of its own it does not start | Needs review |
| CodeBuddy, now WorkBuddy Code, Tencent | `com.tencent.codebuddy`, FN2V63AD2J | Takes another folder, but also uses places outside it | Needs review |
| Doubao, ByteDance | `com.bot.pc.doubao`, 96L78H6LMH | A second start shows the first window | Not possible |
| Mistral Vibe, before Le Chat | `ai.mistral.lechat.desktop`, 8FQF64XL6Y | A second start shows the first window. With a home folder of its own it was not tried, because its maker does not let build machines download it | Needs review |
| Meta AI, only for Mac | Not tried | As with Mistral, the download could not be had | Needs review |
| Genspark on a Mac, Qwen on a Mac | Not tried | The same | Needs review |
| Trae on a Mac, ByteDance | `com.trae.app`, 79M8227NKH | Two copies open, but a helper that names the same folder stays apart from its copy, so RunApart cannot tell which of the two is the copy | Needs review. On Windows it works |
| Zed | `dev.zed.Zed`, MQ55VZLNZQ | A second start shows the first window, and it keeps one login in the system's password store ([documentation](https://zed.dev/docs/development)) | Not possible |
| DeepSeek chat | None | Its maker has no app for computers, only DeepSeek Harness ([list](https://www.deepseek.com/en/download/)) | No desktop app |
| Grok chat, xAI | None | Its maker has none ([list](https://grok.com/product/download)) | No desktop app |
| Gemini Notebook, before NotebookLM | None | Google has none | No desktop app |
| Codex | | Is part of ChatGPT now | [ChatGPT](#chatgpt) |
| Claude Code | | A program for the terminal. Inside Claude it is separate in each copy | [Claude](#claude) |

"Needs review" means: it could work, and somebody with two accounts would have to see it.

## When a check counts

A check belongs to one app version, one system version and one way of starting the app (`revision` in `adapter.rs`). If any of them changes, the copy is checked again when it opens, and until then it does not count as verified.
