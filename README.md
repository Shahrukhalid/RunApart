<h1 align="center"><img src="docs/readme/logo.svg" alt="" width="52" align="absmiddle"> RunApart</h1>

<p align="center"><b>Several accounts of Claude, ChatGPT and other desktop apps, side by side.</b><br>
RunApart opens separate copies of the app you already have. Each copy keeps its data in its own folder.</p>

<p align="center">
<a href="https://github.com/nexonic-technologies/RunApart/actions/workflows/ci.yml"><img src="https://github.com/nexonic-technologies/RunApart/actions/workflows/ci.yml/badge.svg?branch=main" alt="Checks"></a>
<a href="https://github.com/nexonic-technologies/RunApart/releases/latest"><img src="https://img.shields.io/github/v/release/nexonic-technologies/RunApart?color=4B53C9&labelColor=23221F" alt="Release"></a>
<a href="LICENSE"><img src="https://img.shields.io/static/v1?label=licence&message=MIT&color=4B53C9&labelColor=23221F" alt="MIT licence"></a>
</p>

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

## Download

| System | Download |
|---|---|
| **macOS 12 or later**, Apple silicon | [RunApart for Mac (.dmg)](https://github.com/nexonic-technologies/RunApart/releases/latest/download/RunApart-macos-apple-silicon.dmg) |
| **Windows 10 (22H2) or 11**, 64-bit | [RunApart for Windows (setup)](https://github.com/nexonic-technologies/RunApart/releases/latest/download/RunApart-windows-x64-setup.exe) or [portable (.zip)](https://github.com/nexonic-technologies/RunApart/releases/latest/download/RunApart-windows-x64-portable.zip) |

The downloads are not signed yet, so the first start needs one extra click:

- **Mac:** open **System Settings, Privacy & Security** and choose **Open Anyway**
- **Windows:** choose **More info**, then **Run anyway**

RunApart offers new versions by itself. Your profiles stay.

## How it works

<picture>
  <source media="(prefers-reduced-motion: reduce) and (max-width: 600px)" srcset="docs/readme/still/how-it-works-phone.svg">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/still/how-it-works.svg">
  <source media="(max-width: 600px)" srcset="docs/readme/how-it-works-phone.svg">
  <img src="docs/readme/how-it-works.svg" alt="Three steps. Choose how many copies you want. Sign in, one after another. Next time, open all of them with one click." width="100%">
</picture>

1. **Choose** an app and how many copies you want.
2. **Sign in** to each new window, check its account and confirm it in RunApart.
3. **Open all** of them together next time.

You can close RunApart afterwards. The copies stay open, and each one keeps its own login.

![RunApart on a Mac: the open windows at the top, and a card for each app with its copies. It looks the same on Windows.](docs/on-a-mac.jpg)

## Open a copy from your desktop

Give a copy its own shortcut, and you do not have to open RunApart first.

<picture>
  <source media="(prefers-reduced-motion: reduce) and (max-width: 600px)" srcset="docs/readme/still/shortcut-phone.svg">
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/readme/still/shortcut.svg">
  <source media="(max-width: 600px)" srcset="docs/readme/shortcut-phone.svg">
  <img src="docs/readme/shortcut.svg" alt="Choose Create shortcut in the menu of a copy. Then double-click the new icon on the desktop, and the copy opens in its own window." width="100%">
</picture>

1. In RunApart, click the **three dots** on a copy and choose **Create shortcut**.
2. Double-click the new icon on your desktop. The copy opens with its own login.

On a Mac the shortcut is also in **Applications, RunApart** in your home folder. macOS may ask once whether RunApart may use the desktop.

## Supported apps

Install the official app first. RunApart finds it by itself.

| System | Apps |
|---|---|
| **Mac and Windows** | Claude, ChatGPT, Antigravity, Antigravity IDE, Cursor, VS Code, Devin Desktop, DeepSeek Harness, Grok Bot, Kimi, Kiro, Manus Studio, Poe, Qoder, Replit, ZCode |
| **Windows only** | Gemini, Genspark, Qwen, Trae |

Other desktop apps can be added with **Add app**. Versions, limits and apps that do not work are in [Compatibility](docs/COMPATIBILITY.md).

## Good to know

- **Check the account in each window.** RunApart separates the data folders, but it cannot see who is signed in.
- **Signing in with the browser:** RunApart asks which window the sign-in is for.
- **Tested with several real accounts:** most of the apps, including Claude and ChatGPT, but not every one yet. [Tell us](https://github.com/nexonic-technologies/RunApart/issues/new?template=problem.yml) if one shows the wrong account.
- **Antigravity:** Google has not approved several accounts side by side.
- Whether you may use several accounts is up to each service. Please check its terms.

## Privacy

RunApart needs no account, does not track you and does not read your logins. It only goes online to look for its own updates and for app icons, and you can switch off both. More in [Privacy](docs/PRIVACY.md) and [Security](SECURITY.md).

## Help and development

[Known limits](docs/KNOWN-LIMITATIONS.md) · [Recovery](docs/RECOVERY.md) · [Report a problem](https://github.com/nexonic-technologies/RunApart/issues/new?template=problem.yml) · [Ask for an app](https://github.com/nexonic-technologies/RunApart/issues/new?template=app-request.yml) · [Contributing](CONTRIBUTING.md) · [Architecture](docs/ARCHITECTURE.md)

## Licence

[MIT](LICENSE). Developed by [Nexonic Technologies](https://nexonictechnologies.com). Product names belong to their owners. RunApart is not connected to or endorsed by them.
