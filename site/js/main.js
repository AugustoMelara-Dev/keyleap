import load, { TagLeap } from "./core/tagleap_page.js";
import { density, Desktop, paint } from "./desktop.js";
import { Keyboard } from "./keyboard.js";
import { listenToMap, mapPicture } from "./map.js";
import { notes } from "./notes.js";
import { Trap } from "./trap.js";

const byId = (id) => document.getElementById(id);
const words = JSON.parse(byId("words").textContent);
const said = byId("said");
const letters = byId("letters");
/** A phone has no keys: there the letters come as buttons. */
const touch = matchMedia("(hover: none) and (pointer: coarse)");
/** The visitor asked for labels, instead of finding them there. */
let asked = false;

notes(words.notes);
if (touch.matches) {
  byId("map-try").textContent = words.grid.try_touch;
  words.grid.hit = words.grid.hit_mouse = words.grid.hit_touch;
}
listenToMap(words.grid);
const trap = new Trap(words.rule);
document.documentElement.classList.add("ready");
if (touch.matches) {
  said.innerHTML = words.say.start_touch;
  offerToSend();
}

const desktop = new Desktop(byId("download"), {
  changed,
  told(text) {
    said.textContent = text;
    if (keyboard.what === "rule") trap.refused();
  },
  clicked(how, name) {
    const text = (touch.matches && words.say[`${how}_touch`]) || words.say[how];
    said.textContent = text.replace("{name}", name);
    if (keyboard.what === "rule") trap.clicked(said.textContent);
    if (!asked && !touch.matches) said.append(` ${words.say.next}`);
  },
});

try {
  await load({ module_or_path: new URL("./core/tagleap_page_bg.wasm", import.meta.url) });
} catch (error) {
  // The page still reads well as a page. Only the demonstration is off.
  document.documentElement.classList.add("still");
  throw error;
}
const core = new TagLeap(desktop, words.lang);
desktop.attach(core);
const keyboard = new Keyboard(core, {
  start,
  escaped: () => (said.textContent = words.say.off),
});

function start(what, polite = false) {
  if (what === "grid") byId("map").scrollIntoView({ block: "center", behavior: "instant" });
  if (what === "scroll") byId("licence").scrollIntoView({ block: "nearest", behavior: "instant" });
  if (what === "rule") byId("trap").scrollIntoView({ block: "center", behavior: "instant" });
  asked ||= !polite;
  // On a phone the notes fit above the letters, and the rest does not.
  desktop.within = polite ? byId(touch.matches ? "notes" : "hero") : what === "rule" ? byId("trap") : null;
  desktop.below = touch.matches && !polite ? roomForLetters() : 0;
  desktop.measure();
  keyboard.started(what, polite);
  core.activate(what);
  if (what === "rule") trap.set(() => core.isShowing && keyboard.what === "rule");
  if (what === "grid") {
    const { width, height, data } = mapPicture(density());
    core.setUnder(width, height, data);
  }
}

/** A program for Windows is of no use on a phone: what helps is its address. */
function offerToSend() {
  for (const link of document.querySelectorAll("[data-get]")) {
    const text = link.querySelector("span");
    text.textContent = words.hero.send;
    link.addEventListener("click", async (event) => {
      event.preventDefault();
      const url = location.origin + location.pathname;
      if (navigator.share) return navigator.share({ title: document.title, url }).catch(() => {});
      await navigator.clipboard.writeText(url);
      text.textContent = words.hero.copied;
    });
  }
}

function changed() {
  const showing = core.isShowing;
  byId("show").textContent = showing && keyboard.what === "labels" ? words.hide : words.show;
  byId("show-grid").textContent = showing && keyboard.what === "grid" ? words.grid.hide : words.grid.show;
  document.documentElement.classList.toggle("showing-grid", showing && keyboard.what === "grid");
  offerLetters();
}

/** The height of the letters with all of them there: it only gets smaller. */
function roomForLetters() {
  letters.replaceChildren(...Array.from({ length: 15 }, () => document.createElement("button")));
  arrange();
  letters.classList.add("floating");
  letters.hidden = false;
  const { offsetHeight } = letters;
  letters.replaceChildren();
  letters.hidden = true;
  return offsetHeight;
}

/** Whole rows, with Esc at the end of the last one. */
function arrange() {
  const { length } = letters.children;
  const columns = innerWidth > 600 ? length : Math.ceil(length / Math.ceil(length / 7));
  letters.style.setProperty("--columns", columns);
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
  arrange();
  letters.children[focused]?.focus();
}

function setColors(core) {
  if (matchMedia("(forced-colors: active)").matches) core.setContrast(...systemColors());
  else core.setTheme(matchMedia("(prefers-color-scheme: dark)").matches);
}

function dress() {
  setColors(core);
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
  button.addEventListener("click", () => {
    const { start: what } = button.dataset;
    const act = () => {
      if (["labels", "grid"].includes(what) && core.isShowing && keyboard.what === what) keyboard.press("Escape");
      else start(what);
    };
    // Its own label may have pressed it, and the core is busy until it is done.
    queueMicrotask(act);
  });
}

/** Labels go when the page changes, unless the visitor is clicking one thing
 * after another. */
function lookAgain() {
  desktop.measure();
  core.screenChanged();
  if (!core.isShowing) said.textContent = words.say.gone;
}

// A click with the mouse, or a new width, may have moved anything.
addEventListener(
  "click",
  (event) => {
    if (event.isTrusted && core.isShowing && !event.target.closest("#letters, [data-start]")) lookAgain();
  },
  true,
);
/** Scrolling took the labels out of sight: they came back halfway. */
let halfway = false;
addEventListener("scroll", () => {
  if (!core.isShowing || !desktop.leftBehind()) return;
  halfway = true;
  lookAgain();
}, { passive: true });
addEventListener("scrollend", () => {
  if (halfway && core.isShowing) lookAgain();
  halfway = false;
});
let width = innerWidth;
addEventListener("resize", () => {
  if (innerWidth === width) return;
  width = innerWidth;
  const untouched = core.isShowing && keyboard.polite;
  if (core.isShowing && !untouched) lookAgain();
  else core.screenChanged();
  dress();
  if (untouched) start("labels", true);
});
// Typing in the notes moves what is below, and those labels were a gift.
for (const type of ["input", "keydown"]) {
  byId("notes").addEventListener(type, (event) => {
    if (type === "keydown" && event.key !== "Enter") return;
    queueMicrotask(() => core.isShowing && keyboard.polite && start("labels", true));
  });
}

await document.fonts.ready;
dress();
/** Whoever opens the page halfway gets them on the way up. */
function greet() {
  if (said.getBoundingClientRect().bottom <= 0) return;
  removeEventListener("scrollend", greet);
  if (!asked && !core.isShowing) start("labels", true);
}
addEventListener("scrollend", greet);
greet();
