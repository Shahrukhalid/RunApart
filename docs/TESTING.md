# Testing

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked --no-fail-fast
cargo test --workspace --all-features --locked --no-fail-fast
cargo build --workspace --release --locked
cargo run -p runapart-tools -- inventory
cargo deny check
```

GitHub runs the same on macOS and Windows for every pull request and for `main`, builds both packages and starts them.

## What each part proves

| Tests | What they use | What they show | What they do not show |
|---|---|---|---|
| `crates/core` | Made-up lists and process tables, temporary folders | Rules: reading and repairing the list, recognising a process, paths | That a real app behaves this way |
| `crates/testkit/tests/copies.rs` | A stand-in app that really runs | Starting, proof, closing, removing, two requests at once | Anything about a real app |
| `crates/core/tests/first_review.rs`, `follow_up.rs` | The cases of two outside reviews, with made-up lists | That what they found stays fixed | Anything about a real app |
| `crates/app/tests/screens.rs` | The real window code with made-up copies | Every screen, button and answer, by the names a screen reader hears. Pictures in two themes and several sizes | How a real window feels, VoiceOver, Narrator |
| `tools smoke`, `tools smoke install` | The finished packages: first start, lists of formats 1, 2 and 3, installing over the newest release, updating while open, removing. On a Mac also a picture of the screen with glass on | That people get something that starts | Signing |
| Real apps, by hand on throwaway build machines | The makers' apps, nobody signed in | [Compatibility](COMPATIBILITY.md) | Accounts |

The stand-in's file name decides how it behaves: `honest`, `forgetful`, `sharing`, `stubborn`, `single`, `polite`, `quiet`, `inert` or `busy`. A second part, as in `honest-claude`, says which app it stands for: it then listens only to what that app is told, so one that is told wrongly shows up as a shared login. It writes a line at every start, and tests that expect a refusal check that line, so a start that failed for another reason does not pass for a refusal.

`copies_go_on_without_runapart` opens copies from a process that ends, and looks for them afterwards.

On Linux, `cargo test` works too and is used for development. RunApart is not released for it.

## Pictures

```bash
RUNAPART_PICTURES=/tmp/screens cargo test -p runapart --test screens
```

Look at them after every change to a screen.

They show what RunApart draws, not the system's glass around it. That is only on a picture of the screen, and only with transparency switched on, which it is not on build machines. The first version of the glass lay on top of the window there, and every picture made by the program itself looked fine.

## Rules

- Never use your own signed-in apps or `RUNAPART_DATA_DIR` with your own copies.
- A test is changed only when the wanted behaviour changes, and then it should ask for more, not less.

## Needs a person

- Two real test accounts per app: sign in, use both for a day, sign out of one, restart the computer, update the app
- Windows 10 and 11 on a desktop, an Intel Mac, a high-resolution screen on Windows
- VoiceOver and Narrator
- Signing certificates

## Size and speed

Measured on 30 December 2026 on build machines with macOS 15 (Apple silicon) and Windows Server 2025. Bytes:

| | 0.3.1 | 0.4.0 |
|---|---|---|
| Disk image for macOS | 6,079,023 | 4,299,579 |
| Installer for Windows | 6,397,229 | 4,556,288 |
| Zip for Windows | 6,319,501 | 4,050,236 |
| Program on Windows | 13,530,112 | 8,005,632 |

What did it: only the 48 symbols that are used instead of the whole font, typefaces with Latin letters only, one way of drawing per system, and building for size. The new version includes the updater, which the old one did not have.

How the build settings compare, before the updater was added. Processor time and time until the window is at rest are the middle of 8 starts with 100 profiles:

| | Program on macOS | Start | Program on Windows | Start |
|---|---|---|---|---|
| Speed, thin (before) | 10,163,440 | 2.9 s, 3.3 s | 10,748,928 | 8.9 s, 3.4 s |
| Speed, fat | 8,829,984 | 2.6 s, 3.1 s | 9,962,496 | 8.6 s, 3.4 s |
| Level 2, fat | 8,370,640 | 2.6 s, 3.2 s | 9,507,840 | 9.0 s, 3.5 s |
| Size, thin | 9,065,632 | 2.7 s, 3.1 s | 8,068,096 | 8.9 s, 3.4 s |
| **Size, fat (now)** | 6,769,840 | 2.8 s, 3.3 s | 7,453,696 | 8.7 s, 3.4 s |
| Smallest, fat | 5,367,312 | 3.2 s, 3.5 s | 6,605,824 | 8.8 s, 3.4 s |

These machines have no graphics card, so the processor draws. A normal computer starts it much faster. "Smallest" was not taken because it is slower on a Mac.

`package` fails when a download grows beyond the limits in `crates/tools/src/package.rs`.
