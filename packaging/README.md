# Packaging

`build.ps1` makes the installer (x64 and ARM64 in one file), a portable zip for each processor and `SHA256SUMS.txt`, in `target/package/out`. It needs Windows and Inno Setup 6.7. `check.ps1` installs, updates and removes the result on a real desktop; run it only on a machine you can throw away. `.github/workflows/package.yml` does both and publishes nothing.

| File | What it does |
|---|---|
| `look/` | Draws the icon and the pictures with the core, and writes them into the programs |
| `setup.iss` | What gets installed, and every text |
| `page.pas` | The only page |
| `close.pas` | Closes the app before an update |
| `remove.pas` | Asks once, removes everything and says so |
| `desktop.ps1` | Hands and eyes for `check.ps1` |

A program of ours gets its icon, version and manifest with a `build.rs` of one line, and `packaging` and `tagleap-core` as build dependencies:

```rust
fn main() {
    packaging::dress("tagleap-settings.exe", "TagLeap settings");
}
```

## winget

`winget.ps1` writes the three manifests for the installer that `build.ps1` left, and the `package` workflow checks them with `winget validate`. It sends nothing: that is a pull request by hand, after the release exists.

## Why Inno Setup

| | Inno Setup 6.7 | NSIS 3 | WiX |
|---|---|---|---|
| Per user, without administrator | One line | By hand, with its own uninstall entry | Possible, but an MSI is made for the whole machine |
| Dark mode | Follows Windows | None | None in its own dialogs |
| One page of our own | Yes, in its script | Yes, with a plugin | Needs a program of our own around it |
| Licence | Free, also for commercial use | zlib | MS-RL |

Inno Setup leaves the copy of itself that uninstalls in the temporary folder until another installer runs. `remove.pas` takes it away.
