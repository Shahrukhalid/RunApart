# Making a release

A change on `main` with a new version in `Cargo.toml` is released by the workflow **Checks**, after all tests, and only if nothing below is missing. Until then the checks run as usual, say what is missing, and publish nothing.

| Needed | Where |
|---|---|
| Apple certificate and the key for Apple's check | Secrets, see [Signing](SIGNING.md) |
| Windows certificate | Secrets and variables, see [Signing](SIGNING.md) |
| A key for updates | `crates/update/keys.txt` and `RUNAPART_UPDATE_KEY` in the environment `release`, see [Updates](UPDATES.md) |
| The trial with real accounts | Done by the owner with [this list](TRIAL.md). Then set the variable `TRIED_VERSION` to the version, such as `0.4.0` |

In **Settings, Environments** make the environment `release`, allow only the branch `main`, and add yourself as a reviewer. Then a release also waits for your click.

What is published is exactly what was tested in the same run. It is never built again.
