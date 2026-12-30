<img src="docs/icon.png" width="72" alt="">

# RunApart

Run as many copies of Claude, ChatGPT, Antigravity and similar desktop apps as you like, at the same time, each signed in to a different account.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/copies-dark.png">
  <img src="docs/copies.png" alt="Claude, ChatGPT and Antigravity, each with a number box and an Open new copy button. Below them the copies that were made: Claude with Personal and Work open, ChatGPT with Personal open and Client closed.">
</picture>

These apps normally allow one window with one account. RunApart starts the app you already have again, as a separate copy. Every copy has its own data folder, so its login, chats and settings never mix with another copy or with your normal app.

## Use it

1. Open RunApart. Next to each app, choose how many copies you want: use − and +, or type the number. Then click **Open new copy**. Brand-new, separate copies open.
2. Sign in to each with another account. You do this once per copy.
3. The copies stay in the list. Next time click **Open**, or **Open everything**, and you are still signed in.

There is no fixed limit; every copy needs about as much memory as the app itself. Copies get names like Claude 2 and Claude 3, and you can rename them, for example to Work. The first row under each app is your normal app, exactly as it was.

**Signing in to Claude:** use your email address, not Google. Open the emailed link on your phone and type the code it shows into the new window. Opened on the same computer, the link can sign in another Claude that is open. For the other apps, sign in to one new copy at a time.

**Updates:** close all copies of an app when it wants to update. On a Mac it cannot install the update while a copy is open.

![RunApart on a Mac. The Dock shows four Claude, three ChatGPT and one Antigravity, all open.](docs/on-a-mac.jpg)

## Apps

| App | macOS | Windows |
|---|---|---|
| Claude | Yes | Yes, from the current or the earlier installer |
| ChatGPT | Yes | Yes, from the Microsoft Store |
| Antigravity | Yes | Yes |
| Antigravity IDE | Yes | Yes |
| Grok Build (Cursor) | Yes | Yes |
| VS Code | Yes | Yes |

What was tested on macOS 15 and Windows Server 2025, with the real apps: separate copies of each app opened together, each in its own folder, were closed and opened again. At the same time ran, on the Mac, 4 copies of Claude, 3 of ChatGPT and 2 of Antigravity, and on Windows 3 of Claude, 2 of ChatGPT and 1 of Antigravity next to the normal Claude and ChatGPT. These tests did not sign in. **Signing in with real accounts has not been tested by us yet**, so please report it if a copy shows the wrong account.

Good to know:

- **ChatGPT**: its browser extension connects to the copy that was opened last.
- **Antigravity**: each copy keeps its login in a file in its own folder instead of the system's password store. Terminals inside a copy start in the copy's own home folder. Google's terms do not allow using several accounts to get around usage limits.
- **Antigravity IDE on Windows** is not signed by its maker, so RunApart cannot verify who made it.
- **Claude**: Claude Code inside a copy starts fresh too, with its own sessions, memory and settings. The normal `~/.claude` is only used by your normal Claude and by the terminal.
- **Grok Build**: rules and tool connections in `.cursor` in your home folder are used by every copy.
- Whether several accounts are allowed is up to each service. Please check its terms.

An app is missing? [Ask for it](https://github.com/Shahrukhalid/RunApart/issues/new?template=app-request.yml).

## Install

Download from [Releases](https://github.com/Shahrukhalid/RunApart/releases/latest).

**macOS 12 or later, Apple silicon.** Open the `.dmg` and drag RunApart to Applications. This version is not notarized by Apple, so the first start is blocked: open **System Settings, Privacy & Security** and choose **Open Anyway**.

**Windows 10 (22H2) or 11, 64-bit.** Run the `setup.exe`. It installs for your user only. It is not signed yet, so Windows may show a warning: choose **More info**, then **Run anyway**. There is also a portable `.zip`.

`SHA256SUMS.txt` on the release page lets you check a download. Intel Macs and Windows on ARM are not built yet.

## Privacy

RunApart has no account and sends nothing. It does not read your logins or change installed apps. Separate folders keep accounts from getting mixed up; they are not a security barrier. More in [Privacy](docs/PRIVACY.md) and [Security](SECURITY.md).

## Build it yourself

With a current stable Rust: `cargo run --release -p runapart`. See [Contributing](CONTRIBUTING.md), [How it works](docs/ARCHITECTURE.md) and [Design](docs/DESIGN.md).

## Licence

No licence has been chosen yet. The source is public to read, and all rights are reserved until then. Included third-party software keeps its own licences; they are listed in `THIRD-PARTY.txt` in every download.

Product names belong to their owners. RunApart is not connected to or endorsed by them.

Made by Shahrukh Khalid, [Nexonic Technologies](https://nexonictechnologies.com).
