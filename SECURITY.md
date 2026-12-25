# Security

Keyleap reads your keyboard, so you should not have to trust it blindly. This page says what it does and where to check it. If you find a line of code that does something else, that is a security problem: please report it.

## What happens with your keys

| Moment | What Keyleap can see | Where to check |
|---|---|---|
| Nothing on screen | Only its own shortcuts. Windows tells it that one was pressed, and nothing about any other key | `RegisterHotKey`, through [`keyboard.rs`](crates/win/src/keyboard.rs) and [`host.rs`](crates/win/src/host.rs) |
| Labels, search, grid or scrolling on screen | Every key, because your next letters are for it. They do not reach the program below | `Hook` in [`keyboard.rs`](crates/win/src/keyboard.rs): the hook lives exactly as long as that value |
| `Esc` while labels are on their way | Only `Esc`, as one more shortcut, and until you let go of it | `watch_escape` in [`keyboard.rs`](crates/win/src/keyboard.rs) |
| Just after the last letter | The end of that same key press, for a second and a half at most, so that a held key does not end up written in your document | [`capture.rs`](crates/core/src/capture.rs) |
| Between two clicks in a row, with Ctrl or Shift still down | For the same second and a half at most, whether that key is still down, and `Esc`. The other keys go to the program below. If the next labels take longer, everything is cancelled | `waits_with_a_modifier` in [`front.rs`](crates/core/src/front.rs) |

`Esc` always cancels, in any state. Locking the computer cancels too, and so does moving the window below. When you asked to keep clicking, with `Tab`, a window that moves gets new labels instead.

## What it never does

- **It opens no network connection.** There is no code for it. The app depends on one library, the one Microsoft publishes to talk to Windows, and the list of parts it uses in [`crates/win/Cargo.toml`](crates/win/Cargo.toml) has none for networking.
- **It never writes what you type**, or the names of buttons in other programs, to disk or to a log. Names stay in memory while labels are on screen, inside a type that refuses to print itself: `ForeignText` in [`target.rs`](crates/core/src/target.rs).
- **It takes no picture of your screen to disk.** While the grid is open it keeps one in memory, to enlarge the part you chose, and forgets it when the grid closes: `Surface::of_screen` in [`overlay.rs`](crates/win/src/overlay.rs).

- **After a click it does not listen for the next key.** To know whether a menu that shows up is yours, it asks Windows when the last key or mouse movement was. Windows gives a time, never which key: `last_input` in [`hand.rs`](crates/win/src/hand.rs).

It writes one file, `%APPDATA%\Keyleap\settings.txt`, which is text and can be read. If that file is ever damaged, it is kept next to the new one as `settings.old`. While saving, `settings.new` exists for an instant. If you ask it to start with Windows, it also writes one value in the registry, where Windows keeps the list of programs that do.

## What it cannot do

It runs with your own rights and asks for no more. So it cannot click on programs that run as administrator, and it says so when you try.

## It is not signed yet

Windows warns that it does not know who made it. Each release comes with its SHA-256 sums and a record of the workflow that built it from this code. You can also build it yourself: see [CONTRIBUTING.md](CONTRIBUTING.md).

## Reporting a problem

Please do not open a public issue for something that can harm people. Use **Report a vulnerability** in the [Security tab](https://github.com/AugustoMelara-Dev/keyleap/security). Say which version, what you did and what happened. This is a one-person project, so there is no promised response time, but these reports go first.

Only the latest version gets fixes.
