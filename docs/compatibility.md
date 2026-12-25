# Compatibility

What happens in real programs, failures included. A workflow opens each one on Windows Server 2025, asks for labels twenty times, clicks with them and writes this down. The numbers are from [this run](https://github.com/AugustoMelara-Dev/keyleap/actions/runs/51710601853), with the window at its usual size.

| Program | Labels | Of what can be clicked | Shortcut to labels, half of the times / 95 % | First time ever | Clicks that reached their element | Labels on a menu | Scrolls |
|---|---|---|---|---|---|---|---|
| Explorer, a folder with 4,667 items | 76 | 67 of 70 | 115 / 137 ms | 315 ms | 25 of 26 | yes | yes |
| Taskbar | 13 | 11 of 11 | 22 / 22 ms | 128 ms | 13 of 13 | | |
| Notepad | 10 | 10 of 10 | 28 / 29 ms | 74 ms | 10 of 10 | yes | yes |
| Terminal | 9 | 8 of 8 | 32 / 34 ms | 143 ms | 9 of 9 | | |
| VS Code | 67 | 63 of 66 | 63 / 69 ms | 126 ms | 23 of 23 | yes | yes |
| Edge, 300 links in sight | 318 | 40 of 40 | 98 / 108 ms | 216 ms | 28 of 29 | yes | yes |
| Chrome, 300 links in sight | 316 | 37 of 37 | 70 / 102 ms | 100 ms | 29 of 29 | yes | yes |
| Firefox, 300 links in sight | 318 | 39 of 39 | 81 / 83 ms | 1,213 ms | 29 of 29 | yes | yes |

"Of what can be clicked" compares the labels with a list made by looking at a picture of the window, without knowing which labels there were. In the browsers the list has every button of the browser and 24 of the links.

In these the click is stopped just before it happens: the test checks that the pointer is on the element, because pressing everything in a real program would close it.

The next ones are windows of ours, with every kind of control and a list of what must have a label. There the clicks are real.

| Test window | Controls found | Shortcut to labels, half of the times / 95 % | Clicks that worked |
|---|---|---|---|
| WinForms | 22 of 22 | 198 / 205 ms | 22 of 22 |
| WPF | 22 of 22 | 208 / 271 ms | 22 of 22 |
| WinUI 3 | 23 of 23 | 21 / 23 ms | 23 of 23 |
| Web page in Edge | 25 of 25 | 43 / 44 ms | 24 of 25 |
| Web page in Chrome | 25 of 25 | 32 / 37 ms | 24 of 25 |
| Web page in Firefox | 25 of 25 | 28 / 45 ms | 25 of 25 |

**About the times.** The machines of GitHub have no graphics card and are not all equally fast. The same version took from 75 to 160 ms in the same window on different days. They are good to compare one version with the next, not to know how it will feel on your computer.

No click in this table landed on another element. The ones that are missing were cancelled, with a notice.

## What fails today

- **Explorer, WinForms and WPF take longer than 100 ms** on these machines. They answer slowly when asked for their buttons.
- **A button hidden under something else in the same window can get a label.** Programs do not say it is hidden. Typing the label clicks nothing and says "Something covers it".
- **In WPF, that hidden button is pressed.** A picture laid over it does not show up in anything Windows can tell us. It is still the element that showed the label, but you could not see it.
- **The three window buttons of VS Code** have no label. Like other programs that draw their own title bar, it does not report them. `Alt+Space` opens the window menu with the same actions.
- **The small arrows that open a branch** in the side panel of Explorer have no label. The branch itself does, and the arrow keys open it.
- **Programs that run as administrator** cannot be clicked. Keyleap says so.
- **Games, maps and drawings** say nothing about what they contain. Use the grid: `Alt+,`.
- **Two monitors with different scales** have only been tried as one monitor at each scale: the machines of GitHub have one.

If something fails for you, [tell us in which program](https://github.com/AugustoMelara-Dev/keyleap/issues/new/choose).
