# Testing

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
cargo deny check
```

GitHub runs the same on macOS and Windows for every pull request and for `main`, builds both packages and starts them.

## What each part proves

| Tests | What they use | What they show | What they do not show |
|---|---|---|---|
| `crates/core` | Made-up lists and process tables, temporary folders | Rules: reading and repairing the list, recognising a process, paths | That a real app behaves this way |
| `crates/testkit/tests/copies.rs` | A stand-in app that really runs | Starting, proof, closing, removing, two requests at once | Anything about a real app |
| `crates/app/tests/screens.rs` | The real window code with made-up copies | Every screen, button and answer, by the names a screen reader hears. Pictures in two themes and three sizes | How a real window feels, VoiceOver, Narrator |
| Real apps, by hand on throwaway build machines | The makers' apps, nobody signed in | [Compatibility](COMPATIBILITY.md) | Accounts |

The stand-in's file name decides how it behaves: `honest`, `forgetful`, `stubborn`, `single`, `polite`, `quiet` or `busy`. It writes a line at every start, and tests that expect a refusal check that line, so a start that failed for another reason does not pass for a refusal.

On Linux, `cargo test` works too and is used for development. RunApart is not released for it.

## Pictures

```bash
RUNAPART_PICTURES=/tmp/screens cargo test -p runapart --test screens
```

Look at them after every change to a screen.

## Rules

- Never use your own signed-in apps or `RUNAPART_DATA_DIR` with your own copies.
- A test is changed only when the wanted behaviour changes, and then it should ask for more, not less.

## Needs a person

- Two real test accounts per app: sign in, use both for a day, sign out of one, restart the computer, update the app
- Windows 10 and 11 on a desktop, an Intel Mac, a high-resolution screen on Windows
- VoiceOver and Narrator
- Signing certificates
