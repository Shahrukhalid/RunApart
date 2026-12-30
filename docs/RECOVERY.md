# Recovery

RunApart keeps two things: a small list, and one folder per copy. The folders hold everything that matters, and RunApart never deletes one without asking.

| | macOS | Windows |
|---|---|---|
| List | `~/Library/Application Support/RunApart/profiles.json` | `%LOCALAPPDATA%\RunApart\profiles.json` |
| Folders | `~/.runapart`, older ones in `p` beside the list | `%USERPROFILE%\.runapart`, older ones in `p` beside the list |

Close RunApart before you change anything there by hand, and copy both places somewhere first.

## The list is missing

RunApart says so and changes nothing until you choose:

- **Use the backup.** `profiles.json.bak` is the list before the last change. The window says how old it is and how many copies it has. Your very last change may be missing.
- **Start with an empty list.** The folders stay where they are, and an unused backup is kept as `profiles.unused-….json`.

## The list is damaged

RunApart goes on with the backup and tells you. With the next change the damaged file is kept as `profiles.damaged-….json`: each one once, at most three. Without a usable backup you get the same question as above.

## Copies are "put away" that you did not put away

- **Archived before version 0.3.** Version 0.3.0 had made them active again. Choose **Restore** if you want them.
- **Named the folder of another copy.** Both would have opened the same account. Look at the account in the copy that is still in the list before you use it. **Restore** gives the other one a new, empty folder, also after the first one was removed.

Nothing you did after the update to 0.3.0 is undone: new names, colours and new copies stay, and an archived copy that you opened since stays active.

## "The folder of … is missing"

It was moved or deleted outside RunApart. Put it back under the same name, or choose **Start with an empty folder** and sign in again.

## You removed a copy by mistake

Its folder is in the Trash or Recycle Bin as "RunApart" and its name. **Restoring it from there does not bring back its line in the list.** To get both back:

1. Make a new copy of the same app and close it.
2. Open its **Details** and choose **Show folder**.
3. Replace what is inside with the contents of the folder from the bin.

This was tried with stand-in apps only. To take a copy out of the list and be able to undo it, use **Put away** instead.

## A removal was interrupted

If the computer went off in the middle, RunApart finishes the removal at the next start or takes it back, depending on how far it was. If only a part could be deleted, the copy stays in the list as half removed, does not open, and offers to finish.

## Going back to an earlier version

Version 0.3.1 cannot read the list of 0.4. Its own is kept as `profiles-before-0.4.json`, next to the list. Close RunApart, keep `profiles.json` under another name, rename the kept one to `profiles.json` and install 0.3.1. Copies made since then are not in it; their folders stay.

Version 0.3.0 cannot read the new list. Its own is kept as `profiles-before-0.3.1.json`; renamed to `profiles.json` it works there. The one from before 0.3 is `profiles-before-0.3.json`.
