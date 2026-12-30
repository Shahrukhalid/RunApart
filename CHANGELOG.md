# Changes

## Not released yet

- RunApart is open source now, under the MIT licence. The text is in every download
- Everything is prepared for signed downloads

## 0.3.1

This version never guesses. An outside review of 0.3.0 found ten defects; all are fixed, and each has a test.

Safer:

- **A start only counts as checked if the copy writes to its own folder in that start.** Files from last time no longer count. Without that proof the copy stays open and RunApart asks you to look at the account
- **Removing never turns into deleting for good.** If the bin fails you can try again or keep the copy. Deleting without the bin is a separate question with a switch
- **Close never ends an app by force.** If it goes on in the background, RunApart says so, and ending it is a question of its own
- If two programs use one folder, or one that RunApart does not know, the state is "Not sure" and nothing is shown, closed or removed
- A copy whose folder is gone is not quietly given an empty one
- A copy that is being opened cannot be removed at the same moment, and the other way round

Your list:

- Profiles you had archived before 0.3 are put away again. Version 0.3.0 had made them active. Reports about a wrong account are back too. Newer names and changes stay
- If the list is missing or damaged, RunApart offers its backup instead of starting empty
- Two entries that name the same folder can no longer be active together
- Copies stay in the list when their app is missing. Everything but opening still works
- **Put away** takes a copy out of the list and keeps its data, with Undo

Signing in:

- New copies open one after another: the next one when you are signed in to the one before. **Wrong account** stops that
- **Open everything** starts only copies that you confirmed and that were seen in their own folder. After an app update one copy goes first, and if it fails, the others of that app stay closed
- With little free memory it stops and asks

**Antigravity copies are paused.** Google keeps one Antigravity login for the whole computer and has no option for more. Version 0.3.0 got around that with an undocumented trick, which could have changed your normal login. Existing copies keep their data.

Also: search and filters for more than six copies, a Details window, shortcuts follow a new name, the menu bar shows why something failed, and a portable VS Code is refused because it ignores separate folders. RunApart reads the list of programs half as often and draws only when something changed.

The list is saved in a new format. Version 0.3.0 cannot open it; the old list is kept as `profiles-before-0.3.1.json`.

Not tested by us: signing in with real accounts.

## 0.3.0

RunApart now does one thing: open as many separate copies of a desktop app as you like, each with its own login and data.

- One screen. **For each app, choose how many new copies you want and open them.** Use − and +, or type the number
- **ChatGPT**, **Antigravity** and **Antigravity IDE** are new. Claude, Grok Build (Cursor) and VS Code were there before
- Every copy has its own data folder. Logins, chats and settings never mix. Claude Code inside a copy of Claude is separate too
- **Open everything** starts all copies of all apps
- Your normal app is in the list too, with its own Open button. On a Mac its icon only brings forward a copy that is already open
- **Close** quits a copy, also when it only runs in the notification area
- Claude from the current Windows installer is found, and an interrupted update of the earlier one no longer gets in the way
- No separate check before the first start. Instead, every time a copy opens, RunApart makes sure it uses its own folder, and closes it again if not
- Desktop app profiles from earlier versions are kept, with their logins

Removed: website profiles in Chrome and Edge, terminal tools, the app catalog, workspaces, favourites, archive, the compatibility page and the command line. Folders of website profiles stay on your computer, and Settings shows where.

Not tested by us: signing in with real accounts. Please report it if a copy shows the wrong one.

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
