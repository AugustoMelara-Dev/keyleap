// Which keys go to the core. The rule of the app: only while there is
// something on screen, except for the shortcuts themselves.

const MODIFIERS = { Shift: "shift", Control: "ctrl", Alt: "alt" };

/** The shortcuts the app comes with. A test in site/wasm keeps them equal. */
const SHORTCUTS = [
  { what: "labels", key: ".", code: "Period" },
  { what: "grid", key: ",", code: "Comma" },
  { what: "scroll", key: "-", code: "Minus" },
];

const writes = (element) => element instanceof HTMLInputElement && element.type !== "checkbox";

export class Keyboard {
  /** Labels the visitor did not ask for only take letters and Esc: every other
   * key, Tab first of all, still belongs to the browser. */
  polite = false;
  /** What is on screen: `labels`, `search`, `grid` or `scroll`. */
  what = "";
  #core;
  #on;
  /** Modifiers pressed since labels appeared. The ones still held from the
   * shortcut do not count. */
  #fresh = {};
  /** The last key taken: its repeats are ours too, even once labels are gone. */
  #taken = "";

  /** `on` hears `start(what)` for a shortcut and `escaped()`. */
  constructor(core, on) {
    this.#core = core;
    this.#on = on;
    addEventListener("keydown", (event) => this.#down(event), true);
    addEventListener("keyup", (event) => this.#up(event), true);
    addEventListener("blur", () => (this.#fresh = {}));
  }

  started(what, polite) {
    this.what = what;
    this.polite = polite;
    this.#fresh = {};
  }

  /** Returns whether the key was for the core. */
  press(key, code = "", repeat = false) {
    const { shift, ctrl, alt } = this.#fresh;
    const used = this.#core.key(key, code, repeat, Boolean(shift), Boolean(ctrl), Boolean(alt));
    if (key === "Escape") this.#on.escaped();
    return used;
  }

  #down(event) {
    if (event.isComposing) return;
    const showing = this.#core.isShowing;
    if (event.key in MODIFIERS) {
      if (showing) this.#fresh[MODIFIERS[event.key]] = true;
      return;
    }
    if (event.repeat && event.code === this.#taken) return event.preventDefault();
    const shortcut =
      event.altKey &&
      !event.ctrlKey &&
      !event.metaKey &&
      SHORTCUTS.find(({ key, code }) => key === event.key || code === event.code);
    if (shortcut) {
      event.preventDefault();
      this.#taken = event.code;
      if (showing && !this.polite && this.what === shortcut.what) this.press("Escape");
      else this.#on.start(shortcut.what);
      return;
    }
    if (!showing || event.metaKey || (this.polite && !this.#wanted(event))) return;
    if (!this.press(event.key, event.code, event.repeat)) return;
    this.#taken = event.code;
    event.preventDefault();
    event.stopPropagation();
  }

  #up(event) {
    delete this.#fresh[MODIFIERS[event.key]];
    if (event.code === this.#taken) this.#taken = "";
  }

  #wanted(event) {
    if (event.key === "Escape") return true;
    if (event.ctrlKey || event.altKey || writes(event.target)) return false;
    return event.key === "Backspace" || /^Key[A-Z]$/.test(event.code) || /^[a-z]$/i.test(event.key);
  }
}
