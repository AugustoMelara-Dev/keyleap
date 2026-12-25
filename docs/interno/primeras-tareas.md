# Diez tareas para una primera contribución

Borradores en inglés, para abrir como issues con las etiquetas `good first issue` y `help wanted`. Nadie los publicó: los abrís vos el día del lanzamiento.

## 1. Add Portuguese
Texts live in two files: `crates/core/src/words.rs` (notices, menu, tray) and `crates/settings/src/copy.rs` (settings and first run). Today every text is a pair, English and Spanish. Turn the pair into something that takes a third language and add Portuguese.
**Done when:** the settings offer Português, `Language::Auto` picks it when Windows is in Portuguese, and `cargo test -p keyleap-core -p keyleap-settings` passes. The tests in `crates/settings/tests/looks.rs` already fail if a text does not fit at some scale.
**Help:** start with `Tongue` in `words.rs` and let the compiler show you the rest.

## 2. Translate the page to another language
The page takes its texts from `site/words/en.json` and `site/words/es.json`, and `site/build` makes one folder for each file.
**Done when:** `site/words/pt.json` (or your language) exists, the links between languages work and `site/build && site/check` passes with the new language in its list.
**Help:** `LANGUAGES` in `site/check` runs the main tests once per language.

## 3. Suggest letters for other keyboards
The labels use the letters under the strong fingers on QWERTY. On Dvorak, Colemak or AZERTY those letters are somewhere else. In settings people can choose letters by hand, but nobody suggests a good set.
**Done when:** the Labels section offers a set for the layout in use, and it changes nothing until the person accepts it.
**Help:** `DEFAULT_ALPHABET` in `crates/core/src/labels.rs`. The choice of letters is pure logic and can be tested without Windows.

## 4. Show the scrolling keys while a panel is chosen
After choosing a panel, a line at the bottom names some of the keys that move it. `G` and `Shift+G` (the ends) and `H` and `L` (sideways) also work, and nobody is told.
**Done when:** pressing `?` shows all of them and any other key takes them away, in English and Spanish, with a test in `crates/core/src/session/tests.rs`.
**Help:** the keys are in `crates/core/src/session/scroll.rs`, and `View::Scroll` in `crates/core/src/scene.rs` draws the line.

## 5. Tell us how it does in a program you use
Pick a program that is not in `docs/compatibility.md`, use it for ten minutes with Keyleap and write down what got no label, what got one that did nothing and what felt slow. No code needed.
**Done when:** there is an issue with the "It does not work in a program" form, or a row for the table.
**Help:** check that nothing private shows in your pictures.

## 6. A test window in Qt
`fixtures/` has programs with known buttons in Win32, WinForms, WPF, WinUI and the web. Many programs are made with Qt and we have none.
**Done when:** a small Qt program has the same controls as `fixtures/winforms`, with its list of names, and the matrix workflow builds it.
**Help:** copy how `winforms` appears in `.github/workflows/matrix.yml` and in `fixtures/driver/src/apps.rs`.

## 7. Show the shortcut in the tray menu
The menu of the icon has Pause, Settings and Exit. Nothing there reminds you which shortcut shows the labels.
**Done when:** the first line of the menu says "Labels" with its current shortcut at the right, as Windows menus do, and choosing it shows the labels.
**Help:** `crates/win/src/tray.rs` draws the menu, `MenuItem` in `crates/core/src/words.rs` has its texts. A tab in the text of a Windows menu puts what follows at the right.

## 8. A larger step in the grid with the arrows
In the last step of the grid the point can only move by choosing another cell. Moving it one pixel at a time with the arrows would finish the job.
**Done when:** the arrows move the point in the enlarged picture, `Enter` clicks there, it cannot leave the screen and there is a property test.
**Help:** `crates/core/src/grid.rs` keeps the area and `crates/core/src/lens.rs` draws it. No Windows involved.

## 9. Draw the letters of more alphabets in the settings
The settings draw their own text and carry only the letters of Western European languages. A program called 電卓 is listed by its file, `calc.exe`.
**Done when:** you propose, in an issue first, how to show those names without making the program much larger, for example by letting Windows draw them.
**Help:** `Font::can_write` in `crates/core/src/raster.rs` and `title_of` in `crates/settings/src/state.rs`.

## 10. Check the first run with a screen reader
We test that every control has a name and can be reached with the keyboard, but nobody has used the first run with NVDA or Narrator from beginning to end and told us how it feels.
**Done when:** there is an issue that says, step by step, what was read, what was missing and what was too much.
**Help:** no code needed. The first run opens with `keyleap-settings --welcome`.
