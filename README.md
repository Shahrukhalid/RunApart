<img src="docs/icon.png" width="72" alt="">

# RunApart

One install. Multiple accounts. Side by side.

RunApart opens the same website or app several times, each with its own account and its own name: Personal, Work, Client. Your existing apps and sign-ins stay as they are.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/profiles-dark.png">
  <img src="docs/profiles.png" alt="A list of profiles for Claude, ChatGPT and VS Code. Personal and Work are open, Client is closed.">
</picture>

## What works today

| | How | What was tested |
|---|---|---|
| Websites, such as ChatGPT, Claude, Gemini, Grok, Kimi, DeepSeek, Copilot, Perplexity or any other public site | In separate Google Chrome or Microsoft Edge profiles | Three real browser profiles side by side on macOS and Windows |
| VS Code, Claude Desktop, Grok Build (Cursor) | Separate copies of the installed app | Two empty copies side by side. Signing in with two accounts was not tested |
| Claude Code, Codex CLI, Kimi Code CLI | A command to run in your own terminal | The folder setting only. Signing in was not tested |

Not available: ChatGPT Desktop and Google Antigravity, because their copies share a sign-in or affect your normal app. RunApart shows the reason. Details and versions are in [Compatibility](docs/COMPATIBILITY.md).

## How it keeps accounts apart

Before a browser or app is used the first time, RunApart checks it on your computer. It opens temporary copies, looks for any mix-up, and closes them again. Only then can profiles open. After an update, the check runs again.

Select a profile and open its details to see **What stays separate?** It says plainly what is separate, what is shared, and what nobody has tested.

![Details beside the list: sign-in is marked unknown, settings separate and project files shared.](docs/details.png)

RunApart does not read your passwords or accounts, change installed apps, or send anything. It is not a security barrier between profiles. More in [Privacy](docs/PRIVACY.md) and [Security](SECURITY.md).

## Install

Download from [Releases](https://github.com/Shahrukhalid/RunApart/releases/latest).

**macOS 12 or later, Apple silicon.** Open the `.dmg` and drag RunApart to Applications. This version is not notarized by Apple, so the first start is blocked: open **System Settings, Privacy & Security** and choose **Open Anyway**.

**Windows 10 (22H2) or 11, 64-bit.** Run the `setup.exe`. It installs for your user only. It is not signed yet, so Windows may show a warning: choose **More info**, then **Run anyway**. There is also a portable `.zip`.

`SHA256SUMS.txt` on the release page lets you check a download.

Tests run on macOS 15 and Windows Server 2025. Intel Macs and Windows on ARM are not built yet.

## First steps

1. Choose **Add app**, then a website or an app. You can also drop an app on the window.
2. Pick how it opens, and name your profiles.
3. Open them one at a time and sign in.

Everything works from the keyboard: Command or Ctrl with K finds a profile, the arrow keys choose, Enter opens it. Choosing a row never opens it by accident. The full list is in Settings.

If a service emails you a sign-in link, copy it into the profile's address bar. Clicking it opens your normal browser.

Profiles that belong together can be saved as a **workspace** and opened with one click.

## Command line

`runapart-cli` is installed next to the app and does the same things.

```bash
runapart-cli create claude --names Personal,Work,Client
runapart-cli check google-chrome
runapart-cli open work
runapart-cli --help
```

## Build it yourself

With a current stable Rust: `cargo run --release -p runapart`. See [Contributing](CONTRIBUTING.md), [How it works](docs/ARCHITECTURE.md) and [Design](docs/DESIGN.md).

## Licence

No licence has been chosen yet. The source is public to read, and all rights are reserved until then. Included third-party software keeps its own licences; they are listed in `THIRD-PARTY.txt` in every download.

Product names belong to their owners. RunApart is not connected to or endorsed by them.

Made by Shahrukh Khalid, [Nexonic Technologies](https://nexonictechnologies.com).
