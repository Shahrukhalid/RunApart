# Changes

## 0.2.1

A small fix and maintenance.

- On a busy computer the separation check waits longer and says so. A browser that is only slow no longer counts as failed; the check offers to try again. As before, nothing opens without a passed check
- Updated the library for dates (jiff 1.1) and the one for Windows features (windows 0.101)
- The build steps on GitHub now point at exact commits of the tools they use

## 0.2.0

A new interface, built around one question: is this the right account?

- Every row shows the app, the profile name, how it opens and whether it is open, next to one clear button
- Choosing a row never opens it. Enter or the button does, and asking twice opens it once
- Keyboard use throughout: search, move, open, rename, details
- Add an app or website from one search field that also accepts an address, with a preview of what will be created
- Details beside the list, with the reason behind every "Separate", "Shared" and "Unknown"
- Workspaces report each profile on its own and can retry only what failed
- Archive can be undone
- Favourites, first-letter marks and a warning when two names are easy to mix up
- The menu bar and notification area list open profiles first, then favourites
- Light, dark and system themes, text from 80% to 200%, reduced motion, and opening at login
- Names in Urdu, Arabic and Persian are drawn correctly
- A new icon

## 0.1.0

First version, for macOS on Apple silicon and 64-bit Windows.

- Named profiles for websites in Google Chrome and Microsoft Edge, each with its own storage and its name in the window title
- Separate copies of VS Code, Claude Desktop and Grok Build (Cursor)
- Commands for Claude Code, Codex CLI and Kimi Code CLI with their own folders
- A separation check that must pass on your computer before anything opens, and again after an update
- "What stays separate?" for every profile, with what was tested and what was not
- Guided sign-in, one profile at a time
- Workspaces that open several profiles together
- Desktop shortcuts, a menu in the menu bar or notification area, and a command line
- Archive first, then move to the bin

Known limits: the downloads are not signed or notarized yet. Signing in with several real accounts has not been tested by us. See docs/COMPATIBILITY.md.
