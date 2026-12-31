# Making a release

A change on `main` with a new version in `Cargo.toml` is released by the workflow **Checks**, after all tests, and only if nothing below is missing. Until then the checks run as usual, say what is missing, and publish nothing.

| Needed | Where |
|---|---|
| A key for updates | `crates/update/keys.txt` and `RUNAPART_UPDATE_KEY` in the environment `release`, see [Updates](UPDATES.md) |
| The trial with real accounts | Done by the owner with [this list](TRIAL.md). Then set the variable `TRIED_VERSION` to the version that was tried, such as `0.4.0`. It counts for that version and the later ones. After a change to how profiles are kept apart, do the trial again |

**Certificates can come later.** Without them the packages are published unsigned, and macOS and Windows warn at the first start. Once they are there ([Signing](SIGNING.md)), every new version is signed, and a signature that fails stops the release. Never take them away again: a RunApart that is signed does not accept an update that is not.

The environment `release` in **Settings, Environments** allows only the branch `main`. Add yourself there as a reviewer if a release should also wait for your click.

**Then it reaches everyone by itself.** With the packages goes `RunApart-update.json`. Each RunApart from 0.4 on looks for it after the start and once a day, and offers the new version. [How that works](UPDATES.md).

What is published is exactly what was tested in the same run. It is never built again.
