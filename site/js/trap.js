// The rule of the app, tried on purpose: a notice lands on a button just after
// its letter showed up. What refuses the click is the core, not this file.

/** Enough to read the letter, and less than most people take to type it. */
const DELAY = 450;

export class Trap {
  #cover = document.getElementById("trap-cover");
  #said = document.getElementById("trap-said");
  #words;
  #timer;

  constructor(words) {
    this.#words = words;
  }

  /** `stillOn` tells whether the letters are there when the notice comes. */
  set(stillOn) {
    clearTimeout(this.#timer);
    this.#cover.hidden = true;
    this.#said.textContent = this.#words.ready;
    this.#timer = setTimeout(() => {
      if (!stillOn()) return;
      this.#cover.hidden = false;
      this.#said.textContent = this.#words.late;
    }, DELAY);
  }

  refused() {
    this.#said.textContent = this.#words.saved;
  }

  /** Faster than the notice, or on the other button. */
  clicked(text) {
    clearTimeout(this.#timer);
    this.#said.textContent = text;
  }
}
