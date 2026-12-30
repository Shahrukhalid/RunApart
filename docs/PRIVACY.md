# Privacy

RunApart has no account, no analytics and no server. The only thing it does on the internet is look on GitHub for a newer version of itself, once a day, and download it. GitHub then sees your internet address and the version of RunApart, as with every download. You can switch that off in the settings. Versions without a key for updates, which are all so far, make no connection at all. [How updates work](UPDATES.md).

## What it stores, and where

| | macOS | Windows |
|---|---|---|
| List and settings | `~/Library/Application Support/RunApart` | `%LOCALAPPDATA%\RunApart` |
| Copies | `~/.runapart` | `%USERPROFILE%\.runapart` |

- `profiles.json`: names of the copies, colours, which app each one opens, when it was last opened, whether you confirmed its account, with which app version it was last checked, and settings. `profiles.json.bak` is the version before the last change
- One folder per copy. No two copies share one. The app keeps its own data there, including its login. RunApart never reads what is in those files. It looks at names, times and sizes, to see whether a copy uses its folder and how large it is
- `update/`: what you want to happen with new versions, when RunApart last looked, and a downloaded version that waits
- `run/` and `locks/`: small files that stop the same copy from opening twice

Many apps protect the login with the system's password store, some keep it in a file in the copy's folder. Treat that folder like a password. Copies of Antigravity made with version 0.3.0 may have a login file in it.

The folders stay on this computer and are not part of a roaming Windows profile. Backup programs may include it.

## Support summary

**Settings, Copy support summary** copies versions and which apps were found. It contains no names of copies or folders. Nothing is sent; you decide where to paste it.

## Removing everything

Remove your copies in the app, or delete the folders above. Uninstalling RunApart keeps them, because they hold your logins.
