<p align="center">
<picture>
  <source media="(prefers-color-scheme: dark) and (prefers-reduced-motion: reduce) and (max-width: 600px)" srcset="docs/readme/still/hero-dark-phone.svg">
  <source media="(prefers-color-scheme: dark) and (prefers-reduced-motion: reduce)" srcset="docs/readme/still/hero-dark.svg">
  <source media="(prefers-color-scheme: dark) and (max-width: 600px)" srcset="docs/readme/hero-dark-phone.svg">
  <source media="(prefers-color-scheme: dark)" srcset="docs/readme/hero-dark.svg">
  <source media="(prefers-reduced-motion: reduce) and (max-width: 600px)" srcset="docs/readme/still/hero-phone.svg">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/still/hero.svg">
  <source media="(max-width: 600px)" srcset="docs/readme/hero-phone.svg">
  <img src="docs/readme/hero.svg" alt="RunApart opens four profiles, two of Claude and two of ChatGPT, each in its own window. Then RunApart is closed, and the four windows stay open." width="100%">
</picture>
</p>

<h1 align="center"><img src="docs/readme/logo.svg" alt="" width="52" align="absmiddle"> RunApart</h1>

**Open as many copies of Claude, ChatGPT and similar desktop apps as you like, at the same time. Each copy keeps its data in its own folder, so you can sign in to another account in each.**

### Download

| Your computer | File | |
|---|---|---|
| **Mac** with Apple chip, macOS 12 or later | [**Download for Mac** (.dmg)](https://github.com/nexonic-technologies/RunApart/releases/latest/download/RunApart-macos-apple-silicon.dmg) | Drag RunApart to Applications |
| **Windows** 10 (22H2) or 11, 64-bit | [**Download for Windows** (setup)](https://github.com/nexonic-technologies/RunApart/releases/latest/download/RunApart-windows-x64-setup.exe) | A few clicks, with a desktop shortcut. For you only, without administrator rights |
| **Windows**, without installing | [**Portable** (.zip)](https://github.com/nexonic-technologies/RunApart/releases/latest/download/RunApart-windows-x64-portable.zip) | Unpack and start |

The first start needs [one extra click](#install), because the downloads are not signed yet. All versions: [Releases](https://github.com/nexonic-technologies/RunApart/releases).

[![Checks](https://github.com/nexonic-technologies/RunApart/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/nexonic-technologies/RunApart/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/nexonic-technologies/RunApart?color=4B53C9&labelColor=23221F)](https://github.com/nexonic-technologies/RunApart/releases/latest)
[![For macOS and Windows](https://img.shields.io/static/v1?label=for&message=macOS%20and%20Windows&color=4B53C9&labelColor=23221F)](#install)
[![MIT licence](https://img.shields.io/static/v1?label=licence&message=MIT&color=4B53C9&labelColor=23221F)](LICENSE)
[![Made with Rust](https://img.shields.io/static/v1?label=made%20with&message=Rust&color=4B53C9&labelColor=23221F)](docs/ARCHITECTURE.md)

These apps normally give you one window with one account. RunApart starts the app you already have again, as a separate copy. RunApart itself needs no account and does not track you. It cannot see which account a window shows, so look at the account in each window before you use it.

[**Download**](#download) | [How it works](#how-it-works) | [Apps](#apps) | [Install](#install) | [Help](#help) | [Privacy](#privacy)

## How it works

<p>
<picture>
  <source media="(prefers-reduced-motion: reduce) and (max-width: 600px)" srcset="docs/readme/still/how-it-works-phone.svg">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/still/how-it-works.svg">
  <source media="(max-width: 600px)" srcset="docs/readme/how-it-works-phone.svg">
  <img src="docs/readme/how-it-works.svg" alt="Three steps. Choose how many copies you want. Sign in, one after another. Next time, open all of them with one click." width="100%">
</picture>
</p>

1. **Choose how many.** Click **New profile**, pick an app, set or type the number, then click **Open new copy**. Or do both right on the card of the app.
2. **Sign in** to the new window. Your browser opens for it as usual. At the end RunApart asks **which window it is for**, so the login never lands in the wrong one. Then click **I am signed in**. The next copy opens then, so accounts do not get mixed up on the way. If a window shows the wrong account, click **Wrong account** and the others wait.
3. **Open all** next time. Profiles that you confirmed and that were seen using their own folder start together, one after another.

**Then close RunApart if you like.** The copies you opened are ordinary windows of their own app. They stay open, and nothing of RunApart keeps running in the background.

A copy can have a **desktop shortcut**, with the icon of its app. Copies get names like Claude 2 and Claude 3. Rename them as you like, for example to Work. There is no fixed limit; every copy needs about as much memory as the app itself.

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
| Sign out, sign in, again and again | A window for each account |
| Work and private chats in one place | Each copy has its own chats and settings |
| One window at a time | Claude and ChatGPT side by side, several of each |
| Trying another account means signing out of your main one | Your normal app stays exactly as it was |

This is how it looks on a real Mac:

![RunApart on a Mac. The open windows are at the top, each with an X to close it. Below them is a card for each app, with the number of new copies and the copies there are. On the page Running each profile has its own card.](docs/on-a-mac.jpg)

And on Windows, the same. An app that is not installed says so and shows the way to its maker:

![RunApart on Windows, with the same cards and the menus at the top of the window.](docs/on-windows.jpg)

## Apps

RunApart is for **desktop apps**, not for websites.

| App | macOS | Windows |
|---|---|---|
| Claude | Yes | Yes, from the current or the earlier installer |
| ChatGPT | Yes | Yes, from the Microsoft Store |
| Google Antigravity, Antigravity IDE | Yes | Yes |
| Gemini | No, one login for the whole Mac | Yes |
| Cursor, now also called Grok Build | Yes | Yes |
| Grok Bot | Yes | Yes |
| VS Code | Yes | Yes |
| Devin Desktop, before Windsurf | Yes | Yes |
| DeepSeek Harness | Yes | Yes |
| Kimi | Yes | Yes |
| Manus Studio | Yes | Yes, from the Microsoft Store |
| ZCode, from Z.ai | Yes | Yes |
| Genspark | Not tried | Yes |
| Qwen | Not tried | Yes |
| Kiro | Yes | Yes |
| Trae | Not yet | Yes |
| Qoder | Yes | Yes |
| Replit | Yes | Yes, from the Microsoft Store |
| Poe | Yes | Yes |

**The chats of DeepSeek and Grok, and Gemini Notebook, are not in the list**: their makers have no desktop app for them. Perplexity, Microsoft Copilot, Mistral Vibe, GitHub Copilot, Factory and others have one, but their copies would not keep to an account of their own: [what happened with each](docs/COMPATIBILITY.md#looked-at-and-not-offered).

**RunApart brings no apps along.** Install the official app first; RunApart finds it by itself. If it is missing, RunApart says so and shows the way to its maker's website.

Google has not approved several Antigravity accounts side by side. [What that means](docs/COMPATIBILITY.md#antigravity-and-antigravity-ide).

**Any other app:** choose **Add app** and pick it from your computer. RunApart lists those that can keep their data in another folder and checks each copy, but nobody has tried them with several accounts. Something does not work? [Ask for it](https://github.com/nexonic-technologies/RunApart/issues/new?template=app-request.yml).

<details>
<summary><b>What was tested, and what not</b></summary>

With the real apps, nobody signed in, on macOS 15 and Windows Server 2025: two copies of each app at the same time. Each start was seen writing to its own folder. Versions and details are in [Compatibility](docs/COMPATIBILITY.md).

**With real accounts, only Claude and ChatGPT were used so far**, by the developer on 31 December 2026. For the others, separate folders are a good reason to expect separate logins, but no proof. Please [report it](https://github.com/nexonic-technologies/RunApart/issues/new?template=problem.yml) if a copy shows the wrong account. More in [Known limits](docs/KNOWN-LIMITATIONS.md).

</details>

<details>
<summary><b>Good to know about each app</b></summary>

- **Claude**: Claude Code inside a copy starts fresh too, with its own sessions, memory and settings. The normal `~/.claude` is only used by your normal Claude and by the terminal.
- **ChatGPT**: its browser extension connects to the copy that was opened last.
- **Kimi and Antigravity**: each copy has a home folder of its own, because these apps keep part of the login there. Your Git settings are used all the same.
- **Cursor**: rules and tool connections in `.cursor` in your home folder are used by every copy.

Whether several accounts are allowed is up to each service. Please check its terms.

</details>

## Install

The files are [at the top of this page](#download).

| | File | First start |
|---|---|---|
| **macOS 12 or later**, Apple silicon | `.dmg` | Drag RunApart to Applications. macOS blocks the first start, because this version is not notarized by Apple: open **System Settings, Privacy & Security** and choose **Open Anyway**. |
| **Windows 10 (22H2) or 11**, 64-bit | `setup.exe`, or the portable `.zip` | Windows may show a warning, because it is not signed yet: choose **More info**, then **Run anyway**. The installer asks where RunApart goes and whether you want a desktop shortcut. |

`SHA256SUMS.txt` on the same page lets you check a download. Intel Macs and Windows on ARM are not built yet.

## Help

<details>
<summary><b>Do I have to keep RunApart open?</b></summary>

No. Close it as soon as you have opened what you need; the copies stay open. If some of them are still starting, RunApart finishes that first, without a window, and then ends. Open it again whenever you like: it recognises the copies that are open.

</details>

<details>
<summary><b>How do I sign in to a second Claude?</b></summary>

As usual, in the new window. Your browser opens, and at the end it calls Claude. RunApart takes that call and asks **which Claude it is for**: choose the window where you started. Windows may first ask which app opens the link; choose RunApart.

If your browser goes straight to an account you already use, sign out on that page first. RunApart passes the link on as it is and keeps nothing of it. You can switch this off in the settings.

</details>

<details>
<summary><b>And to the other apps?</b></summary>

The same way. Apps that are called from the browser at the end, such as Antigravity, Cursor, Kimi, Manus and VS Code, get the same question. ChatGPT and Poe do not need it.

</details>

<details>
<summary><b>How do I get a new version of RunApart?</b></summary>

Download it at the top of this page and install it over the one you have. Your profiles stay. From 0.4 on, RunApart can also update itself: [how it works](docs/UPDATES.md).

</details>

<details>
<summary><b>An app wants to update</b></summary>

Close all copies of it first. On a Mac it cannot install the update while a copy is open. After an update, each copy is checked again when it opens.

</details>

<details>
<summary><b>A copy is missing, or the list is gone</b></summary>

Copies are never deleted without asking. Look under **Put away**, the box in the bar on the left. If the list itself is damaged or missing, RunApart offers its backup. [Recovery](docs/RECOVERY.md) has every case.

</details>

<details>
<summary><b>How do I remove a copy, or everything?</b></summary>

Close the copy, open its menu with the three dots and choose **Remove**. Its folder goes to the Trash or Recycle Bin. **Put away** instead keeps everything and only takes it out of the list. Your account itself and your normal app are not affected. To remove everything, remove your copies first and then RunApart; [Privacy](docs/PRIVACY.md) names the folders.

</details>

<details>
<summary><b>Something else is wrong</b></summary>

**Settings, Copy support summary** copies the versions of your apps, without names or accounts. Paste it into a [problem report](https://github.com/nexonic-technologies/RunApart/issues/new?template=problem.yml).

</details>

## Privacy

RunApart has no account and sends nothing about you. On the internet it only asks GitHub for a newer version of itself, and makers of apps for their official icon; you can switch off both. It does not read your logins or change installed apps. Separate folders keep accounts from getting mixed up; they are not a security barrier. More in [Privacy](docs/PRIVACY.md) and [Security](SECURITY.md).

## For developers

With a current stable Rust: `cargo run --release -p runapart`. Read [Contributing](CONTRIBUTING.md), [How it is built](docs/ARCHITECTURE.md), [Testing](docs/TESTING.md), [Design](docs/DESIGN.md) and [what comes next](NEXT.md). [Audit resolution](docs/AUDIT-RESOLUTION.md) shows what an outside review of 0.3.0 found and what was done.

## Licence

[MIT](LICENSE). Use it, change it and share it, as long as the licence text stays with it. Included third-party software keeps its own licences; they are listed in `THIRD-PARTY.txt` in every download.

Downloads are not signed yet. The [code signing policy](docs/CODE-SIGNING-POLICY.md) says who will sign them and how.

Product names belong to their owners. RunApart is not connected to or endorsed by them.

Developed by [Nexonic Technologies](https://nexonictechnologies.com). If RunApart helps you, a star helps others find it.
