import load, { Keyleap } from "./core/keyleap_page.js";
import { density, Desktop, paint } from "./desktop.js";
import { Keyboard } from "./keyboard.js";
import { listenToMap, mapPicture } from "./map.js";
import { notes } from "./notes.js";

const byId = (id) => document.getElementById(id);
const words = JSON.parse(byId("words").textContent);
const said = byId("said");
const letters = byId("letters");
/** A phone has no keys: there the letters come as buttons. */
const touch = matchMedia("(hover: none) and (pointer: coarse)");
/** The visitor asked for labels, instead of finding them there. */
let asked = false;

notes(words.notes);
listenToMap(words.grid);
document.documentElement.classList.add("ready");
if (touch.matches) said.innerHTML = words.say.start_touch;

const desktop = new Desktop(byId("download"), {
  changed: offerLetters,
  told: (text) => (said.textContent = text),
  clicked(how, name) {
    said.textContent = words.say[how].replace("{name}", name);
    if (!asked) said.append(` ${words.say.next}`);
  },
});

try {
  await load({ module_or_path: new URL("./core/keyleap_page_bg.wasm", import.meta.url) });
} catch (error) {
  // The page still reads well as a page. Only the demonstration is off.
  document.documentElement.classList.add("still");
  throw error;
}
const core = new Keyleap(desktop, words.lang);
desktop.attach(core);
const keyboard = new Keyboard(core, {
  start,
  escaped: () => (said.textContent = words.say.off),
});

function start(what, polite = false) {
  if (what === "grid") byId("map").scrollIntoView({ block: "center", behavior: "instant" });
  if (what === "scroll") byId("licence").scrollIntoView({ block: "nearest", behavior: "instant" });
  asked ||= !polite;
  desktop.within = polite ? byId("hero") : null;
  desktop.measure();
  keyboard.started(what, polite);
  core.activate(what);
  if (what === "grid") {
    const { width, height, data } = mapPicture(density());
    core.setUnder(width, height, data);
  }
}

/** The letters that lead somewhere, one button for each. */
function offerLetters() {
  const next = touch.matches && core.isShowing ? core.nextLetters : "";
  const focused = [...letters.children].indexOf(document.activeElement);
  letters.replaceChildren();
  letters.hidden = !next;
  letters.classList.toggle("floating", asked);
  if (!next) return;
  const key = (text, name, label) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = text;
    if (label) button.setAttribute("aria-label", label);
    button.addEventListener("click", () => keyboard.press(name));
    letters.append(button);
  };
  for (const letter of next) key(letter.toUpperCase(), letter);
  if (keyboard.what === "grid") key("Enter", "Enter");
  key("Esc", "Escape", words.close);
  letters.children[focused]?.focus();
}

function dress() {
  if (matchMedia("(forced-colors: active)").matches) core.setContrast(...systemColors());
  else core.setTheme(matchMedia("(prefers-color-scheme: dark)").matches);
  for (const canvas of document.querySelectorAll("canvas[data-label]")) {
    paint(canvas, core.label(canvas.dataset.label, 0, Math.round(devicePixelRatio * 150)));
  }
  if (core.isShowing) desktop.draw();
}

/** Text, background, grey text, highlight and highlight text, as numbers. */
function systemColors() {
  const probe = document.createElement("i");
  document.body.append(probe);
  const colors = ["CanvasText", "Canvas", "GrayText", "Highlight", "HighlightText"].map((name) => {
    probe.style.color = name;
    const [red, green, blue] = getComputedStyle(probe).color.match(/\d+/g).map(Number);
    return (red << 16) | (green << 8) | blue;
  });
  probe.remove();
  return colors;
}

for (const query of ["(forced-colors: active)", "(prefers-color-scheme: dark)"]) {
  matchMedia(query).addEventListener("change", dress);
}
for (const button of document.querySelectorAll("[data-start]")) {
  button.addEventListener("click", () => start(button.dataset.start));
}

// A click with the mouse, or a new width, may have moved anything.
addEventListener(
  "click",
  (event) => {
    if (event.isTrusted && core.isShowing && !letters.contains(event.target)) core.screenChanged();
  },
  true,
);
addEventListener("scroll", () => core.isShowing && desktop.leftBehind() && core.screenChanged(), { passive: true });
let width = innerWidth;
addEventListener("resize", () => {
  if (innerWidth === width) return;
  width = innerWidth;
  const untouched = core.isShowing && keyboard.polite;
  core.screenChanged();
  dress();
  if (untouched) start("labels", true);
});

await document.fonts.ready;
dress();
if (byId("notes").getBoundingClientRect().bottom > 0) start("labels", true);
