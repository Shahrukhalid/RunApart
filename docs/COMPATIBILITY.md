# Compatibility

Last updated 29 December 2026, for RunApart 0.2.1.

A result counts only for the exact combination in its row. RunApart repeats the check on your own computer before it opens anything, and again after every update.

Words used here:

- **Pass**: the check ran and found no mix-up
- **Untested**: nobody has tried it with RunApart
- **Blocked**: RunApart refuses to do it, for the reason given

## Browsers

The check uses made-up data on a local page: two and then three profiles open together, closed, and opened again in reverse order. A browser that runs but does not answer in time gives no result: it is neither passed nor failed, and nothing opens until a check passes.

| Browser | macOS 15, Apple silicon | Windows Server 2025, x64 |
|---|---|---|
| Google Chrome 159.0.8154.59 | Pass, three profiles | Pass, three profiles |
| Microsoft Edge 159.0.4402.55 | Pass, three profiles | Pass, three profiles |

This shows that browser storage stays separate. Signing in to real websites with several accounts is **untested** by us. Websites can also link accounts in other ways, for example by phone number.

Edge can sign in to the browser itself with your Windows account in a new profile. Check this if you use Edge.

## Desktop apps

The check starts two empty copies side by side and watches the app's normal folder. Nobody signs in.

| App | macOS 15, Apple silicon | Windows Server 2025, x64 | Two accounts signed in |
|---|---|---|---|
| VS Code | Pass (1.150.0) | Pass (1.151.1) | Untested |
| Claude Desktop | Pass (19.9903.1) | Pass (19.39161.7, installer version) | Untested |
| Grok Build, formerly Cursor | Pass (3.34.23) | Pass (3.36.19) | Untested |
| Claude Desktop from the Microsoft Store, or as a Windows package | | Blocked: Windows starts packages itself, so a separate folder cannot be guaranteed | |
| ChatGPT Desktop | Blocked: a second copy is reported to take over the browser extension connection of your normal app, and all copies share one sign-in port | Blocked | |
| Google Antigravity App and IDE | Blocked: the maker says all copies share one sign-in | Blocked | |
| DeepSeek Harness, Kimi Work, Kimi Code Desktop | Untested, cannot be opened | Untested, cannot be opened | |

Observed on macOS: two Claude Desktop copies share their log files and a key in the system keychain. VS Code copies share a keychain key too.

Features not tested in any desktop app: coding agents, extensions, connectors, links that return from the browser, updates while several copies are open, and restarting the computer.

## Terminal tools

| Tool | Setting | State |
|---|---|---|
| Claude Code | `CLAUDE_CONFIG_DIR` | Documented by the maker. Sign-in untested |
| Codex CLI | `CODEX_HOME` | Documented by the maker. Sign-in untested |
| Kimi Code CLI | `KIMI_CODE_HOME` | Documented by the maker. Sign-in untested |

These settings may not cover a sign-in kept in the system keychain. On Windows only real `.exe` programs are used, not script wrappers.

## Everything else

The built-in catalog has 233 products for searching. Being listed does not mean that a product is supported. Nine websites have a reviewed address. For all others you confirm the address yourself.

## How to repeat these tests

- Browsers: `runapart-cli check google-chrome --profiles 3`
- Desktop apps: `runapart-cli check vs-code`
- All of them on fresh computers: the workflows **Checks** and **Desktop app lab** in this repository
