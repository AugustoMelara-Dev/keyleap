<h1 align="center">Keyleap</h1>

<p align="center"><b>Every button gets a letter. Type it and it’s clicked.</b></p>

<p align="center"><img src="docs/media/keyleap.gif" width="960" alt="Labels appear over the buttons of a folder window. Typing two letters clicks one, and the labels go away."></p>

<p align="center"><a href="https://augustomelara-dev.github.io/keyleap/">Try it in your browser</a> · <a href="https://github.com/AugustoMelara-Dev/keyleap/releases/latest">Download for Windows</a> · <a href="README.es.md">Español</a></p>

Press `Alt+.` and a small key with one or two letters appears over everything you can click in the window. Type them and it is clicked. Your hands never left the keyboard.

## Install

```powershell
winget install AugustoMelara.Keyleap
```

Or download the installer from [Releases](https://github.com/AugustoMelara-Dev/keyleap/releases/latest). It works on Windows 10 (1809) and later, x64 and ARM64, asks for no administrator and removes itself from **Settings → Apps** without leaving anything behind. There is a portable version in the same place.

In the installer, press `K` or `Enter`. Then Keyleap opens and teaches you the keys with three clicks. After that it waits next to the clock.

**Windows will warn you.** Keyleap is not signed yet, so Windows says it does not know who made it. Choose **More info** and then **Run anyway**, or [build it yourself](CONTRIBUTING.md). Each release has its SHA-256 sums and a record of the workflow that built it.

## Keys

| Press | What happens |
|---|---|
| `Alt+.` | Labels in the window you are using |
| `Alt+Shift+.` | Labels in every window and the taskbar, on every monitor |
| `Alt+,` | A grid that reaches any point, for games, maps and old programs. Type the letters of a square to enlarge it, and `Enter` to click its centre |
| `Alt+-` | Scroll. If there are several panels, type the letters of one. `J` or `↓` goes down, `K` or `↑` goes up, `Esc` ends |

With labels on screen:

| Press | What happens |
|---|---|
| The letters, without capitals | Click |
| `Shift` + last letter | Right click |
| `Alt` + last letter | Double click |
| `Ctrl` + last letter | Middle click |
| `Ctrl+Shift` + last letter | Only move the pointer |
| `Space` | Search by name: type part of it and press `Enter` |
| `Tab` | Keep clicking: labels come back after each one |
| `Esc` | Close, always |

All the shortcuts can be changed, and so can the letters, the size and the colours of the labels: right-click the icon next to the clock and choose **Settings**.

## It clicks what showed the letter, or nothing

A click in the wrong place can delete a file or send a message. Before each click Keyleap checks that the button is still there, is still the same one and has nothing on top. If the window moved, the button is gone or something covers it, it cancels and tells you.

## Your keyboard

A program that reads your keys should explain itself.

- It reads them **only while there are letters on screen**. The rest of the time Windows only tells it when you press one of its shortcuts.
- It opens no network connection. There is no code for it.
- It never saves what you type, or the names of buttons in other programs.

[SECURITY.md](SECURITY.md) says in which file to check each of these.

## Where it works

It asks each program for its buttons through UI Automation, the same way screen readers do. [Compatibility](docs/compatibility.md) has the results in Explorer, the taskbar, Notepad, Terminal, VS Code, Edge, Chrome, Firefox and test windows of every kind, with times and failures.

What it cannot do:

- Click on programs that run as administrator. Windows does not allow it without a signature, and Keyleap says so.
- See inside games, maps and programs that do not say what they contain. The grid is for those.

## Other tools

There are good ones, and one may fit you better.

| | Choose it if |
|---|---|
| [Homerow](https://www.homerow.app) | You use a Mac. It is the reference for this kind of tool |
| [Neru](https://github.com/y3owk1n/neru) | You want one open source tool for Mac, Linux and Windows and like text configuration |
| [mousemaster](https://github.com/petoncle/mousemaster) | You want to do everything with the mouse from the keyboard and shape every key yourself |
| [Neverclick](https://www.neverclick.com) | The programs you use do not report their buttons: it looks at the screen instead |
| [Mouseless](https://mouseless.click) | You prefer a grid over labels |
| [Fluent Search](https://fluentsearch.net) | You also want a launcher and a file search in the same program |
| **Keyleap** | You want labels that look finished, with nothing to configure and code you can read |

## Help

A report of a program where it fails helps a lot: [open an issue](https://github.com/AugustoMelara-Dev/keyleap/issues/new/choose). To build it or change it, [CONTRIBUTING.md](CONTRIBUTING.md) has everything. What comes next is in [ROADMAP.md](ROADMAP.md).

[MIT license](LICENSE). The letters are [Atkinson Hyperlegible](https://www.brailleinstitute.org/freefont/), by the Braille Institute, under the SIL Open Font License.
