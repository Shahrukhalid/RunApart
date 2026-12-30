# Privacy

RunApart has no account, no analytics and no server. It makes no network connection of its own.

## What it stores, and where

| | macOS | Windows |
|---|---|---|
| List and settings | `~/Library/Application Support/RunApart` | `%LOCALAPPDATA%\RunApart` |
| Copies | `~/.runapart` | `%USERPROFILE%\.runapart` |

- `profiles.json`: names of the copies, colours, which app each one opens, when it was last opened, and settings
- One folder per copy. No two copies share one. The app keeps its own data there, including its login. RunApart never reads those files. It only checks that they exist and adds up their size before you remove a copy
- `run/` and `locks/`: small files that stop the same copy from opening twice

Most apps protect the login with the system's password store. Antigravity copies keep it in a file in the copy's folder, readable for your user only as far as Antigravity sets it that way. Treat that folder like a password.

The folders stay on this computer and are not part of a roaming Windows profile. Backup programs may include it.

## Support summary

**Settings, Copy support summary** copies versions and which apps were found. It contains no names of copies or folders. Nothing is sent; you decide where to paste it.

## Removing everything

Remove your copies in the app, or delete the folders above. Uninstalling RunApart keeps them, because they hold your logins.
