# Known limits

## Accounts

- **Only Claude and ChatGPT were used with real accounts so far.** [This list](TRIAL.md) says what is still to be tried. Each copy is seen using its own folder. That the logins stay apart follows from it for the other apps, but nobody has seen it.
- **RunApart cannot see the account.** The check mark means: seen in its own folder, and you said the account is right.
- **Sign-in links** come to RunApart while an app has copies, and it asks which copy they are for. Many apps take their links back whenever they start. RunApart notices that while it is open, and right after it opened a copy. If it was closed for a while and your normal app was started since, the next link goes there. Open RunApart before you sign in.
- **Claude on Windows from the current installer** keeps its links in a place that no other program can change. Windows asks which app opens the link, the first time or every time. Choose RunApart.
- **Antigravity**: Google has not approved several accounts side by side, and an update may end it. [More](COMPATIBILITY.md#antigravity-and-antigravity-ide).
- **Websites**: versions 0.5 to 0.7 could open some in a browser window. Copies from then still open, in the browser that made them. New ones are not made.
- **Apps with a home folder of their own** (Antigravity, Kimi, Manus, Grok Bot, ZCode, Kiro, Trae, Qoder): a copy does not see tools and settings that you keep in your home folder. In its dialogs for files your own folders are one step further away.
- **Apps that you add yourself** have to be built on Electron, because only those are known to take another folder. Each start is checked like the others. If such an app signs in through the browser, the answer goes to your normal app: RunApart takes over links only for the apps it knows.
- **The red button of a window on a Mac** closes the window and not the app, as with every Mac app. Quit the copy, or use the X in RunApart. The login stays in all cases.
- **It is not a security barrier.** Any program you run can read the folders. Copies also share your user's password store, files, permissions and network.

## Checking a start

- The check looks for new or changed files, down to three levels. It shows that the app uses the folder, not that it uses nothing else.
- An app that has nothing to write for 25 seconds counts as not confirmed, although it may be fine. It stays open.

## Windows

- Tested on Windows Server 2025. Windows 10 and 11 should work the same, but that was not seen.
- Windows does not always let a program bring another window forward. RunApart then says so, and the taskbar button blinks.
- An app that you close by its own X may keep running in the notification area. Quit it there, or use the X in RunApart, which ends it.

## macOS

- Tested on macOS 15 and 26 with Apple silicon. Intel Macs are not built.
- The Dock shows several equal icons. Which is which shows only in RunApart.
- The first desktop shortcut makes macOS ask whether RunApart may use the desktop folder. Without it the shortcut is in Applications, RunApart.
- A copy whose last window was closed keeps running. **Show** brings it forward, but some apps open a new window only when you click their Dock icon.

## New versions

- Versions before 0.4 have no updater. Install the new version over them; profiles stay.
- Somebody who controls your connection can keep the answer from you, so that you hear of a new version later. He cannot give you a false one.

## Everything else

- Downloads are not signed or notarized, so both systems warn at the first start.
- Every copy needs about as much memory as the app itself.
- A folder that comes back from the bin is not connected to the list by itself. [Recovery](RECOVERY.md) tells how.
- VoiceOver and Narrator were not listened to. The spoken names are tested.
- Whether several accounts are allowed is up to each service.
