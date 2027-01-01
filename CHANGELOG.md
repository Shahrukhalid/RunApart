# Changes

## 0.8.3

Safer, after an outside audit of 0.8.1. Each point has a test.

If a new version does not start:

- Your list of profiles is kept safely before the older one takes its place, each time in a folder of its own. If that does not work, nothing is replaced and the next start tries again

New versions:

- What you switched off stays off, also with two RunApart windows open or after a damaged settings file
- A choice that could not be saved is not shown as saved
- **Check for updates** always asks. Skipping one version no longer hides the ones after it
- A download that is gone is no longer called ready

Accounts:

- You can say that an account is right only while its window is open. An answer that comes too late no longer covers a newer "Wrong account", or a profile that was emptied meanwhile
- Profiles that were last checked by a version before 0.4 are looked at once more

Also:

- Changing the theme no longer undoes a setting that you changed in another window
- New copies that wait for their turn keep their places while their app is missing
- On a Mac, an app that you removed is gone from the list at once

## 0.8.2

**A copy that you quit is shown as closed at once.** Before, it could say "Not sure" for a while, because some apps leave small helpers running for a moment. It can also be opened again right away. Its login stays.

On the home screen, a closed copy no longer has an orange dot only because nobody has confirmed its account yet. Green means open, and orange means that something is wrong.

## 0.8.1

**Faster on a Mac.** RunApart now looks through your Applications folders once for all apps. Before, it did so again for every app that you do not have, which could take seconds.

Everything else is as in 0.8.0. Your profiles and logins stay as they are.

## 0.8.0

**Only desktop apps.** RunApart no longer opens websites in a browser window. Every app in the list is now the official desktop app of its maker.

**Ten more desktop apps**: **Gemini** (Windows), **Grok Bot**, **Manus Studio**, **ZCode** from Z.ai, **Genspark** (Windows), **Qwen** (Windows), **Kiro**, **Trae** (Windows), **Qoder** and **Replit**. Each was opened on real machines, two copies beside the normal app, and seen using its own folder. Nobody was signed in, so look at the account in each window.

**No longer in the list**: the chats of DeepSeek and Grok, and Gemini Notebook, because they have no desktop app. Perplexity, Microsoft Copilot, Mistral and Meta AI have one, but either it keeps one login for the whole computer or it could not be tried. [What happened with each](https://github.com/nexonic-technologies/RunApart/blob/main/docs/COMPATIBILITY.md#looked-at-and-not-offered).

**Copies of websites that you have stay.** They open as before, with their login, until you remove them. There are only no new ones.

Also:

- Copies of Kimi and Antigravity on a Mac find the system's password store. Before, macOS could say "Keychain Not Found" when signing in. RunApart asks you to look at each of these profiles once
- The list shows only apps that work on your system
- Short messages stay as long on a slow computer as on a fast one

## 0.7.0

**All apps are on the home screen from the start**: those on your computer, services on the web, and those you can still get. The search finds them by name.

**Add any other app.** Type the address of a website, or choose another app from your computer. Each copy gets a login of its own, like the others. RunApart lists only apps that can keep their data in another folder, and checks that each copy really does.

**Running now**, at the top of the home screen: every open window with one click to show it and an X to close it. **Close all** is on the page Running. A profile that is closed has a bin beside **Open**, and **Close and remove** does both in one go.

**Closing keeps the login**, in RunApart or in the app itself, like you are used to. The X in RunApart also ends apps that would otherwise go on in the notification area of Windows. RunApart notices at once when you come back to it.

Also:

- Opening a profile whose app is not installed, also from its desktop shortcut, says which official app is missing and where to get it. Once it is installed, the profile opens by itself
- Every notice has a small X in its corner
- A click on the RunApart logo leads back to the home screen
- About names Nexonic Technologies as the developer

## 0.6.0

**A new window, small and calm.** A card for each app, with its icon, the number of new copies you want, and the copies you have. They stand behind the card like a stack of sheets, and their marks on the card open them with one click. **All copies** has a card for each copy. Smaller type and buttons, thin lines instead of shadows, and one bar at the side, so about half as much again fits into the same window.

**Official icons everywhere.** Installed apps show their own. DeepSeek, Grok and the other services, and apps you have not installed, show the icon from their maker's website instead of letters. A switch in the settings turns that off.

**Desktop shortcuts wear the icon of the app they open**, no longer that of RunApart. On a Mac they are on the desktop now, too. Shortcuts you already have are changed at the next start.

**Menus at the top**: File, Profile, View, Apps and Help, with keys for what is used most. On a Mac they are in the menu bar of the system, on Windows at the top of the window. There, Alt and the first letter open one. The title bar of Windows 11 has the tone of the window now, so both systems look alike.

**A new icon**: three app windows, one behind the other.

## 0.5.0

**Many more apps.** New as desktop apps: **Google Antigravity**, **Antigravity IDE**, **Kimi** and **DeepSeek Harness**. New in a window of their own through Chrome, Edge or Brave, because they have no desktop app that can be opened several times: **DeepSeek, Grok, Perplexity, Gemini, Microsoft Copilot, Mistral, Qwen, Meta AI, Manus, Z.ai, Gemini Notebook** and **Genspark**. Every copy has its own login.

**Sign in with your usual browser.** At the end of a sign-in your browser calls the app. RunApart now asks which copy it is for, and passes it on to exactly that window. With no copy open, the normal app gets it without a question. A switch in the settings turns this off.

**Is the app missing?** RunApart says that you need to download the official desktop app first, and shows the way to its maker's website. It brings no apps along.

**A real installer for Windows**, with a welcome, a choice of the folder, a desktop shortcut, and what to do first.

**Slimmer.** Smaller header, side bar, rows, buttons and dialogs, so more fits on the screen.

**A new logo**: an R in two parts, with the sign for "run" in it.

Also:

- **Add app** and **New profile** show every supported app, installed or not
- On a Mac, an app that was downloaded and never opened is recognised, instead of being reported as not working
- Claude and ChatGPT were used with several real accounts and count as tested

## 0.4.0

A new window:

- **Glass.** Your desktop shines through, with the glass of macOS and of Windows 11. A rail, your apps on the left, the profiles beside them
- **Letters of its own.** Wide titles, and a clear typeface with equal digits for everything you read
- **Light, dark, or System**, which follows your computer and is the default. The small button at the top right changes it. Less transparency and less motion are switches in Settings, and what you set in the system counts too
- **New profile** at the top asks which app and how many. You can also drag an app onto the window. Search is always there
- **About RunApart**: the version, who makes it, and where to get help
- It fits small windows, can be used with the keyboard alone, and draws nothing while nothing changes

Two more apps: **Devin Desktop**, which was called Windsurf, and **Poe**. Nineteen others were looked at; [what happened](https://github.com/nexonic-technologies/RunApart/blob/main/docs/COMPATIBILITY.md#looked-at-and-not-offered).

One plain word for each profile: Running, Ready, Not signed in, Needs review, App missing. Its menu can also show its folder, and **Start empty** gives it a new folder and moves the old one to the bin.

RunApart can update itself, on a Mac and on Windows. It accepts only what is signed, goes back by itself if a new version does not start, and never closes the apps you opened. Install 0.4.0 over the version you have once more by hand; the ones after it can come by themselves.

You do not need to keep RunApart open:

- **Close it as soon as your copies are open. They stay.** If some are still starting, RunApart finishes that first and then ends

Safer. Two more outside reviews found fourteen cases. Each has a test:

- A copy that once shared a folder with another never gets that folder back, in whatever order the two are removed and brought back
- If two entries named one folder, the one that stays has to be confirmed again before it opens with others
- **Start with an empty folder** happens completely or not at all
- An incomplete list never takes the place of a good backup, and an old answer never overwrites a newer list
- Removing is written down first. Cut short anywhere, it is finished or taken back at the next start
- One broken entry in a very old list no longer stops RunApart
- A copy you reported as **Wrong account** never opens with the others, also when the rest of a group is resumed
- A start from the menu bar and one from the window no longer lose each other's answer
- If RunApart has to go on with an older list, it asks you to confirm each account again
- If your answer about an account cannot be saved, you can save it again, and nothing else opens until then
- After an app was updated or installed anew, each of its profiles is opened by itself once, and you say whether the account is still right. **Look at them now** does it one after another
- One line for signing in per app, however many times you click. **Check account again** takes a confirmation back

Under the hood:

- Everything is Rust now, also the Windows installer, the packages and the shortcuts. Shortcuts on a Mac made by earlier versions are replaced by themselves
- A smaller download, by about a third: only the letters, symbols and parts that are used. RunApart is in English; the extra typeface for Arabic script is gone, and such names now use the typeface of your system
- The project moved to [nexonic-technologies](https://github.com/nexonic-technologies/RunApart). Old links lead there
- RunApart is open source, under the MIT licence. The text is in every download
- Everything is prepared for downloads signed with a certificate from Apple and for Windows. They are not signed yet, so both systems ask at the first start

The list is saved in a new format. Version 0.3.1 cannot open it; the old list is kept as `profiles-before-0.4.json`.

**Not confirmed by a test:** signing in with real accounts, and RunApart on an ordinary Windows 11 desktop. The checks used the real apps without signing in, on macOS 15, macOS 26 and Windows Server 2025. So look at the account in each window before you use it.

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
