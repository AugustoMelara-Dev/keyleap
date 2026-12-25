# Contributing

Thanks for wanting to help. A good report of a program where TagLeap fails is worth as much as code.

## Build and run

You need Windows 10 (1809) or later, [Git](https://git-scm.com) and [Rust](https://rustup.rs). The installer of Rust offers the C++ build tools of Visual Studio, which it also needs: accept them. The right version of Rust installs itself the first time.

```bash
git clone https://github.com/AugustoMelara-Dev/tagleap
```
```bash
cd tagleap
```
```bash
cargo build --release -p tagleap -p tagleap-settings
```
```bash
target/release/tagleap
```

Its icon appears next to the clock. Press `Alt+.` and type two letters. To stop it, choose **Exit** on that icon.

## Test

```bash
cargo test
```

`scripts/verify` runs everything a pull request must pass, and needs Bash, which comes with Git for Windows, and one more tool:

```bash
cargo install cargo-deny --locked
```
```bash
scripts/verify
```

It also runs on Linux and macOS, where it checks the Windows code without running it. There it needs `cargo install cargo-xwin --locked` too. The core has no Windows in it, so labels, search, grid and all the rules can be worked on anywhere.

The tests that click for real live in `fixtures/driver`. They take over the mouse and the keyboard and change the display settings, so they run in GitHub Actions on every pull request. **Do not run them on your own computer.**

## Where things are

| Folder | What is there |
|---|---|
| `crates/core` | The logic: labels, states, search, grid and drawing. No Windows. Also runs on the web page |
| `crates/win` | Everything that talks to Windows. The only crate of the app with `unsafe`, each with a `SAFETY:` comment |
| `crates/app` | The resident program |
| `crates/settings` | The settings window and the first run |
| `fixtures` | Programs with known buttons, and the driver that uses them |
| `site` | The web page. `site/build` makes it and `site/check` tests it |
| `packaging` | The installer |

Dependencies go one way: `app` → `win` → `core`.

## The rule that comes first

A click lands on the element that showed the label, or it does not land. If the window moved, the element is gone or something covers it, TagLeap cancels and says so. A change that makes it faster or finds more buttons, but can miss, does not go in.

## A pull request

- One thing at a time, and small.
- A fix comes with a test that failed before it.
- Never write to disk or to a log what someone types, or the name of anything in another program. Your own test output counts.
- New dependencies need a good reason. There are very few on purpose.
- What people see is written in English and in Spanish. If you do not speak one of them, say so and we will help.
- Pictures of a window that shows something changed, in light and dark, help a lot.

By contributing you agree that your work goes under the [MIT license](LICENSE).
