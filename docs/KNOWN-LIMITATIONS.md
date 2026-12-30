# Known limits

## Accounts

- **Not tested with real accounts.** [This list](TRIAL.md) says what is still to be tried. Each copy is seen using its own folder. That the logins stay apart follows from it for most apps, but nobody has tried it for a day with two accounts.
- **RunApart cannot see the account.** The check mark means: seen in its own folder, and you said the account is right.
- **Sign-in links** open in whichever window the system or browser picks. Codes are safer. RunApart does not intercept them.
- **Antigravity** copies are paused. [Why](COMPATIBILITY.md#antigravity-and-antigravity-ide-paused).
- **It is not a security barrier.** Any program you run can read the folders. Copies also share your user's password store, files, permissions and network.

## Checking a start

- The check looks for new or changed files, down to three levels. It shows that the app uses the folder, not that it uses nothing else.
- An app that has nothing to write for 25 seconds counts as not confirmed, although it may be fine. It stays open.

## Windows

- Tested on Windows Server 2025. Windows 10 and 11 should work the same, but that was not seen.
- Windows does not always let a program bring another window forward. RunApart then says so, and the taskbar button blinks.
- An app that keeps running in the notification area has to be quit there, or ended in RunApart.

## macOS

- Tested on macOS 15 and 26 with Apple silicon. Intel Macs are not built.
- The Dock shows several equal icons. Which is which shows only in RunApart.
- A copy whose last window was closed keeps running. **Show** brings it forward, but some apps open a new window only when you click their Dock icon.

## Glass

- Only the ground of the window is real glass. Menus, dialogs and the panel of details are nearly solid, because the system blurs what is behind a window, not what is inside it.
- Acrylic on Windows becomes a plain colour while another window is in front, with energy saving on, and in most remote sessions. That is how Windows does it.
- On Windows the title bar is the ordinary one of the system.

## New versions

- RunApart does not look for new versions yet, because there is no key for them. [Updates](UPDATES.md) tells what is ready.
- Versions before 0.4 have no updater. Install the new version over them; profiles stay.
- Somebody who controls your connection can keep the answer from you, so that you hear of a new version later. He cannot give you a false one.

## Everything else

- Downloads are not signed or notarized, so both systems warn at the first start.
- Every copy needs about as much memory as the app itself.
- A folder that comes back from the bin is not connected to the list by itself. [Recovery](RECOVERY.md) tells how.
- VoiceOver and Narrator were not listened to. The spoken names are tested.
- Whether several accounts are allowed is up to each service.
