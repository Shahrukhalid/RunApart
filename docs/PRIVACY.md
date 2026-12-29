# Privacy

RunApart has no account, no analytics and no server. It makes no network connection of its own.

## What it stores, and where

| | macOS | Windows |
|---|---|---|
| Folder | `~/Library/Application Support/RunApart` | `%LOCALAPPDATA%\RunApart` |

- `profiles.json`: profile names, colours, the app or website address each one opens, when it was last opened, workspaces and their project folders, check results and settings
- `p/`: one folder per profile. The app or browser keeps its own data there, including its sign-in. RunApart never reads those files. It only adds up their size before you remove a profile
- `run/` and `locks/`: small files that stop the same profile from opening twice

Website addresses are stored without anything after `?` or `#`, because those parts can contain private codes.

The folder stays on this computer and is not part of a roaming Windows profile. Backup programs may include it.

## Support summary

**Settings, Copy support summary** copies versions and check states. It contains no profile names, addresses, folders or accounts. Nothing is sent; you decide where to paste it.

## Removing everything

Remove your profiles in the app, or delete the folder above. Uninstalling RunApart keeps it, because it holds your sign-ins.
