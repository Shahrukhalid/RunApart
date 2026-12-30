<p>
<picture>
  <source media="(prefers-reduced-motion: reduce) and (max-width: 600px)" srcset="docs/readme/still/hero-phone.svg">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/still/hero.svg">
  <source media="(max-width: 600px)" srcset="docs/readme/hero-phone.svg">
  <img src="docs/readme/hero.svg" alt="RunApart. The number box goes from 1 to 4, and four separate Claude windows come apart, each signed in to its own account." width="100%">
</picture>
</p>

[![Checks](https://github.com/nexonic-technologies/RunApart/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nexonic-technologies/RunApart/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/nexonic-technologies/RunApart?color=2454CE&labelColor=0E1830)](https://github.com/nexonic-technologies/RunApart/releases/latest)
[![For macOS and Windows](https://img.shields.io/static/v1?label=for&message=macOS%20and%20Windows&color=2454CE&labelColor=0E1830)](#install)
[![Made with Rust](https://img.shields.io/static/v1?label=made%20with&message=Rust&color=2454CE&labelColor=0E1830)](docs/ARCHITECTURE.md)

**Open as many copies of Claude, ChatGPT, Antigravity and similar desktop apps as you like, at the same time. Each copy has its own login, chats and settings.**

These apps normally give you one window with one account. RunApart starts the app you already have again, as a separate copy, and keeps the copies apart. RunApart itself needs no account and does not track you.

[**Download**](https://github.com/nexonic-technologies/RunApart/releases/latest) | [How it works](#how-it-works) | [Apps](#apps) | [Install](#install) | [Help](#help) | [Privacy](#privacy)

## How it works

<p>
<picture>
  <source media="(prefers-reduced-motion: reduce) and (max-width: 600px)" srcset="docs/readme/still/how-it-works-phone.svg">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/still/how-it-works.svg">
  <source media="(max-width: 600px)" srcset="docs/readme/how-it-works-phone.svg">
  <img src="docs/readme/how-it-works.svg" alt="Three steps. Choose how many copies you want. Sign in once in each, with its own account. Next time, open everything with one click." width="100%">
</picture>
</p>

1. **Choose how many.** Next to each app, use − and + or type the number, then click **Open new copy**.
2. **Sign in once** in each new window, with another account.
3. **Open everything** next time. The copies stay in your list, still signed in.

Copies get names like Claude 2 and Claude 3. Rename them as you like, for example to Work. There is no fixed limit; every copy needs about as much memory as the app itself.

## Every copy on its own

<p>
<picture>
  <source media="(prefers-reduced-motion: reduce) and (max-width: 600px)" srcset="docs/readme/still/own-folders-phone.svg">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/still/own-folders.svg">
  <source media="(max-width: 600px)" srcset="docs/readme/own-folders-phone.svg">
  <img src="docs/readme/own-folders.svg" alt="Your normal Claude and the copies Claude 2, 3 and 4 each have their own folder with login, chats and settings. Claude 4 is removed, and the others stay as they are." width="100%">
</picture>
</p>

| One app, one account | With RunApart |
|---|---|
| Sign out, sign in, again and again | Every account stays open in its own window |
| Work and private chats in one place | Each copy has its own chats and settings |
| One window at a time | Claude, ChatGPT and Antigravity side by side, several of each |
| Trying another account means signing out of your main one | Your normal app stays exactly as it was |

This is how it looks on a real Mac, with four Claude, three ChatGPT and one Antigravity open:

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

An app is missing? [Ask for it](https://github.com/nexonic-technologies/RunApart/issues/new?template=app-request.yml).

<details>
<summary><b>What was tested, and what not</b></summary>

With the real apps, on macOS 15 and Windows Server 2025: separate copies of each app opened together, each in its own folder, were closed and opened again.

| At the same time | Claude | ChatGPT | Antigravity |
|---|---|---|---|
| macOS | 4 | 3 | 2 |
| Windows, beside the normal Claude and ChatGPT | 3 | 2 | 1 |

These tests did not sign in. **Signing in with real accounts has not been tested by us yet**, so please [report it](https://github.com/nexonic-technologies/RunApart/issues/new?template=problem.yml) if a copy shows the wrong account.

</details>

<details>
<summary><b>Good to know about each app</b></summary>

- **Claude**: Claude Code inside a copy starts fresh too, with its own sessions, memory and settings. The normal `~/.claude` is only used by your normal Claude and by the terminal.
- **ChatGPT**: its browser extension connects to the copy that was opened last.
- **Antigravity**: each copy keeps its login in a file in its own folder instead of the system's password store. Terminals inside a copy start in the copy's own home folder. Google's terms do not allow using several accounts to get around usage limits.
- **Antigravity IDE on Windows** is not signed by its maker, so RunApart cannot verify who made it.
- **Grok Build**: rules and tool connections in `.cursor` in your home folder are used by every copy.

Whether several accounts are allowed is up to each service. Please check its terms.

</details>

## Install

Get the file for your computer from [the latest release](https://github.com/nexonic-technologies/RunApart/releases/latest).

| | File | First start |
|---|---|---|
| **macOS 12 or later**, Apple silicon | `.dmg` | Drag RunApart to Applications. macOS blocks the first start, because this version is not notarized by Apple: open **System Settings, Privacy & Security** and choose **Open Anyway**. |
| **Windows 10 (22H2) or 11**, 64-bit | `setup.exe`, or the portable `.zip` | Installs for your user only. Windows may show a warning, because it is not signed yet: choose **More info**, then **Run anyway**. |

`SHA256SUMS.txt` on the same page lets you check a download. Intel Macs and Windows on ARM are not built yet.

## Help

<details>
<summary><b>How do I sign in to a second Claude?</b></summary>

Use your email address, not Google. Open the emailed link on your phone and type the code it shows into the new window. Opened on the same computer, the link can sign in another Claude that is open.

</details>

<details>
<summary><b>And to the other apps?</b></summary>

Sign in to one new copy at a time. If your browser goes straight to an account you already use, sign out on that page first.

</details>

<details>
<summary><b>An app wants to update</b></summary>

Close all copies of it first. On a Mac it cannot install the update while a copy is open. Afterwards, open them again; you stay signed in.

</details>

<details>
<summary><b>How do I remove a copy, or everything?</b></summary>

Close the copy, open its menu with the three dots and choose **Remove**. Its folder goes to the Trash or Recycle Bin. Your account itself and your normal app are not affected. To remove everything, remove your copies first and then RunApart; [Privacy](docs/PRIVACY.md) names the folders.

</details>

<details>
<summary><b>Something else is wrong</b></summary>

**Settings, Copy support summary** copies the versions of your apps, without names or accounts. Paste it into a [problem report](https://github.com/nexonic-technologies/RunApart/issues/new?template=problem.yml).

</details>

## Privacy

RunApart has no account and sends nothing. It does not read your logins or change installed apps. Separate folders keep accounts from getting mixed up; they are not a security barrier. More in [Privacy](docs/PRIVACY.md) and [Security](SECURITY.md).

## For developers

With a current stable Rust: `cargo run --release -p runapart`. Read [Contributing](CONTRIBUTING.md), [How it is built](docs/ARCHITECTURE.md), [Design](docs/DESIGN.md) and [what comes next](NEXT.md).

## Licence

No licence has been chosen yet. The source is public to read, and all rights are reserved until then. Included third-party software keeps its own licences; they are listed in `THIRD-PARTY.txt` in every download.

Product names belong to their owners. RunApart is not connected to or endorsed by them.

Made by Shahrukh Khalid, [Nexonic Technologies](https://nexonictechnologies.com). If RunApart helps you, a star helps others find it.
