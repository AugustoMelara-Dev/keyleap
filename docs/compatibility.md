# Compatibility

What happens in real programs, failures included. A workflow opens each one on Windows Server 2025, asks for labels twenty times, clicks with them and writes this down. The numbers are from [this run](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51717726958), with the window at its usual size.

| Program | Labels | Of what can be clicked | Shortcut to labels, half of the times / 95 % | First time ever | Clicks that reached their element | Labels on a menu | Scrolls |
|---|---|---|---|---|---|---|---|
| Explorer, a folder with 4,667 items | 76 | 68 of 71 | 120 / 121 ms | 367 ms | 25 of 26 | yes | yes |
| Taskbar | 13 | 11 of 11 | 43 / 48 ms | 153 ms | 13 of 13 | | |
| Notepad | 10 | 10 of 10 | 27 / 31 ms | 63 ms | 10 of 10 | yes | yes |
| Terminal | 9 | 8 of 8 | 21 / 22 ms | 166 ms | 9 of 9 | | |
| VS Code | 67 | 65 of 68 | 65 / 70 ms | 244 ms | 23 of 23 | yes | yes |
| Edge, 300 links in sight | 318 | 40 of 40 | 74 / 76 ms | 56 ms | 28 of 29 | yes | yes |
| Chrome, 300 links in sight | 316 | 37 of 37 | 72 / 95 ms | 49 ms | 29 of 29 | yes | yes |
| Firefox, 300 links in sight | 318 | 39 of 39 | 79 / 99 ms | 36 ms | 29 of 29 | yes | yes |

"Of what can be clicked" compares the labels with a list made by looking at a picture of the window, without knowing which labels there were. In the browsers the list has every button of the browser and 24 of the links.

In these the click is stopped just before it happens: the test checks that the pointer is on the element, because pressing everything in a real program would close it.

The next ones are windows of ours, with every kind of control and a list of what must have a label. There the clicks are real.

| Test window | Controls found | Shortcut to labels, half of the times / 95 % | Clicks that worked |
|---|---|---|---|
| WinForms | 22 of 22 | 193 / 218 ms | 22 of 22 |
| WPF | 24 of 24 | 105 / 118 ms | 24 of 24 |
| WinUI 3 | 23 of 23 | 31 / 39 ms | 23 of 23 |
| Web page in Edge | 25 of 25 | 37 / 42 ms | 25 of 25 |
| Web page in Chrome | 25 of 25 | 35 / 48 ms | 25 of 25 |
| Web page in Firefox | 25 of 25 | 27 / 30 ms | 25 of 25 |

**About the times.** The machines of GitHub have no graphics card and are not all equally fast. The same version took from 75 to 160 ms in the same window on different days. They are good to compare one version with the next, not to know how it will feel on your computer.

No click in this table landed on another element. The two that are missing were cancelled, with a notice: at that moment something else was on that point.

## What fails today

- **The chat box of VS Code** is refused some times, with "Something covers it", while Copilot asks you to sign in. It happened in two of the last four runs.
- **Explorer, WinForms and WPF take longer than 100 ms** on these machines. They answer slowly when asked for their buttons.
- **A button hidden under something else in the same window can get a label.** Programs do not say it is hidden. Typing the label clicks nothing and says "Something covers it".
- **In WPF, that hidden button is pressed.** A picture laid over it does not show up in anything Windows can tell us. It is still the element that showed the label, but you could not see it.
- **A web page that freezes and then changes** can get a click meant for what it had. While it does not answer, the browser answers for it with what it last knew. A mouse has the same problem.
- **A picture laid over a code editor** in the same page may take the click: editors say very little about where their text is.
- **The three window buttons of VS Code** have no label. Like other programs that draw their own title bar, it does not report them. `Alt+Space` opens the window menu with the same actions.
- **The small arrows that open a branch** in the side panel of Explorer have no label. The branch itself does, and the arrow keys open it.
- **Programs that run as administrator** cannot be clicked. Keyleap says so.
- **Games, maps and drawings** say nothing about what they contain. Use the grid: `Alt+,`.
- **Two monitors with different scales** have only been tried as one monitor at each scale: the machines of GitHub have one.

If something fails for you, [tell us in which program](https://github.com/AugustoMelara-Dev/keyleap/issues/new/choose).
