# Design

One idea runs through everything: **the label**. A small key with its top left corner cut off. When a single key separates you from the click, the missing corner comes back in pink. It is the product, the icon, the tray states and the language of the web page.

The numbers here are the contract. In code they live in `crates/core/src/paint.rs`, which draws the labels both in the app and on the page.

## Rules

1. **Pink means "your next key acts here".** Nothing else is pink: not a selected option, not a switch, not a button.
2. Colour never carries a meaning alone. The remaining letter also sits in a filled block, and the typed one goes grey.
3. Labels appear with no animation. Other movement lasts 120 ms or less, only when it explains something, and never when the system asks for less motion.
4. Hierarchy comes from size and weight. No card inside a card.
5. A label keeps its size and place while you type, so nothing jumps.

## Label, at 100 %

| | px |
|---|---|
| Height | 20 |
| Side padding | 4 |
| Letter advance | 9 |
| Corner cut | 7, at 45 degrees |
| Other corners | radius 3.5 |
| Outline | 1, inside the size |
| Letter | Atkinson Hyperlegible Mono 700, 15 |

A one-letter label is 17 x 20 and a two-letter label is 26 x 20. No shadow: the outline is enough on any background, and it costs nothing to draw.

| State | What changes |
|---|---|
| Two keys left | Empty corner |
| One key left | Pink corner |
| One key left, after typing | Pink corner, pink block under the remaining letter, grey typed letter |
| No match | The label goes away |

## Colour

| Token | Dark label | Light label | High contrast |
|---|---|---|---|
| line | `#FFFFFF` | `#16171A` | window text, 2 px |
| plate | `#16171A` | `#FFFFFF` | window |
| letter | `#FFFFFF` | `#16171A` | window text |
| typed | `#8B8F97` | `#70747C` | grey text |
| accent | `#FF3D85` | `#FF3D85` | highlight |
| on accent | `#16171A` | `#16171A` | highlight text |

With a high contrast theme, a label with nothing typed yet is the other way round: a solid block of window text with the letters cut out. Every button there is already an outline.

"Auto" uses the dark label when apps are light and the light label when apps are dark, so labels always stand out.

| Settings and page | Light | Dark |
|---|---|---|
| background | `#FCFCFD` | `#1B1C1F` |
| ink | `#16171A` | `#F3F4F6` |
| second tone | `#5E626B` | `#A4A8B1` |
| divider | `#DEE0E4` | `#34363B` |
| control border | `#8A8E97` | `#7B7F88` |
| field | `#FFFFFF` | `#131416` |

A selected option has a 2 px ink border. The main action is solid ink.

## Type

Atkinson Hyperlegible Next for text (400, 600, 700) and Atkinson Hyperlegible Mono for labels. Both were made for people with low vision and are under the SIL Open Font License 1.1. The files are in `assets/fonts`. Text is never smaller than 14 px.

## Other surfaces

- **Search:** one line at the bottom centre, 40 px high. It says which match of how many, and shows Enter as a key. Matches get marks at their corners; the one that Enter clicks gets the pink frame.
- **Grid:** each line is one light and one dark pixel, so it shows on any background. Cells carry normal labels in their top left corner. The first letter names a block of twelve and the second a cell in it, always in the same order. From the second step on, a panel shows the chosen part enlarged. It stays in its place with the same size, its cells are equal, a dot marks where each click would land, and the rest of the screen goes 30 % darker.
- **Menus:** a menu that a click opens gets its labels by itself, and only the menu does, so they have one letter.
- **Tray:** on is a solid key with a T and its pink corner. Paused is an outline with two bars. Problem is a solid amber key (`#FFB224`) with "!". They differ in shape and fill, not only in colour. In its menu, Exit sits apart.
- **Settings:** one window, one left edge for every control, letters shown as separate cells, and a preview that shows labels both when they appear and after the first letter. A tick always means "it works here".
- **First run:** the window has only the button that closes it, so the letters are on what you practise with.
- **Web page:** the main button carries a large real label, and the product works on the page itself.

## Where a label goes

1. Beside its element, with a gap of 3 px at 100 %, and never on the words of its element or of the next one.
2. Closer to its own element than to any other.
3. A row or a column of similar elements puts all its labels on the same side.
4. A wide element has its label near where its words start.
5. In a crowded bar, such as a toolbar or the taskbar, all of them share one line and only slide along it.
6. With no room outside, over a corner or an edge. It never leaves the screen, and the others never cover more than 40 % of it.

## What we avoid

Purple gradients, frosted glass, cream backgrounds, card inside card, three equal columns of icon, title and sentence, a pill above the title, emoji as icons, neon glow, robots, fake screenshots.

Added after the first round of proposals: a keycap with a thick bottom edge, half-and-half split blocks, an empty dark slab that fills half of a page, the logo blown up as decoration, and the cut corner applied to every control just because it is the theme. Fields and switches in settings have plain corners.
