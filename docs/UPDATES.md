# How RunApart updates itself

The code is in `crates/update`. The window for it is `crates/app/src/news.rs` and `views/update.rs`.

**Only a released RunApart, from 0.4 on, looks for new versions.** One that was built for a test or on your own computer never does. The keys it trusts are in `crates/update/keys.txt`; without one it would look for nothing and install nothing. The versions before 0.4 have no updater at all: they are updated by hand, by installing the new version over the old one. Profiles stay.

## What happens

1. Five seconds after the start, and then once a day, RunApart reads `RunApart-update.json` from the newest release on GitHub. After a failure it waits an hour.
2. The file has to be signed with a key that is built into RunApart. Only then is anything in it read.
3. If it names a newer version for this system and processor, the package is downloaded beside the window. Its length and its SHA-256 have to be the ones in the signed file.
4. The person sees one line above the profiles and decides: update now, remind me later, skip this version. Three switches in the settings decide what happens without asking.
5. **Restart and update** puts the new version in place, closes the window and starts the new one. Apps that RunApart opened stay open.

## What is refused

- A file without a signature of a trusted key, or for another product or channel
- A version that is not newer. RunApart never goes back to an older one, except to the one it just came from
- An answer that is older than one it saw before, so nobody can hide a new version by playing back an old answer
- A package with one wrong byte, and one for another system or processor
- A program that is not signed by whom the signed file names. As long as there are no certificates, the file says that nobody signed it, and an unsigned RunApart accepts that. A signed one never takes an unsigned one
- Any address that is not `github.com` or GitHub's own store for downloads, and anything but HTTPS

## So that a RunApart always works

| Step | If it fails |
|---|---|
| The download goes to a private folder under another name | Deleted. Tried three times after a broken line |
| The new version is unpacked beside the old one and started once with `--version` | Nothing was changed |
| A note is written, then the two change places. On a Mac in one step, on Windows by renaming | The version before is put back |
| The new version starts and shows its window | After two minutes, or as soon as it ends, the one before comes back and starts |
| The new version is started later, by hand, and never shows its window | After three tries the one before comes back |
| Power cut | The note says what was under way. The next start tidies up |

The version before stays on the disk until the new one has shown its window. The list of profiles is copied before, and put back if the new version had already changed it over. The newer list is kept first, in a folder of its own under `update/taken-back`, and the newest ten of them stay. If it cannot be kept, or the older one cannot be put back, nothing is replaced, and the next start tries again. Profile folders are not touched by any of this.

What you chose in the settings is read again before RunApart asks GitHub by itself. If that file is damaged and its second copy too, nothing happens by itself until you choose again.

If RunApart cannot write where it is, was started from the disk image, or was installed in an unusual way, it says so and shows the downloads page instead.

## Keys

The first key was made on 31 December 2026. The owner makes each one, on his own computer:

```sh
cargo run -p runapart-tools -- update-key new ~/runapart-update-key.txt
```

1. The line it prints is public. Put it into `crates/update/keys.txt`.
2. The content of the file is secret. Put it into the GitHub environment `release` as `RUNAPART_UPDATE_KEY`, keep a copy offline, and delete the file.

**To replace a key**, add the new one to `keys.txt` and release a version that is still signed with the old one. The version after that is signed with the new one. When nearly everyone has it, take the old one out. Someone who skipped that version updates once by hand.

**If a key was stolen**, take it out at once and release. Whoever still has a version that trusts it has to update by hand, so say it on the page of the project.

## Tests

`cargo test -p runapart-update` tries the rules with a pretended server. `smoke update` tries the real thing on a Mac and on Windows in every check: a packaged RunApart updates itself from a server on that machine, goes back from a version that does not start, and refuses a package with one changed byte.
