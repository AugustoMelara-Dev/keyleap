// What Windows does for the app, done here by the page: say what can be
// clicked, click it, scroll it and show the pixels the core drew.

const CLICKABLE = "a[href], button, input:not([type=checkbox]), label, [data-scrolls]";

/** Device pixels per CSS pixel. The core works in device pixels. */
const density = () => window.devicePixelRatio || 1;

/** The part of an element that shows, in device pixels from the top left of the
 * document, so that scrolling the page does not move anything. */
function sidesOf(element, everything) {
  let { left, top, right, bottom } = element.getBoundingClientRect();
  const crop = (box) => {
    left = Math.max(left, box.left);
    top = Math.max(top, box.top);
    right = Math.min(right, box.right);
    bottom = Math.min(bottom, box.bottom);
  };
  for (let up = element.parentElement; up && up !== document.body; up = up.parentElement) {
    if (getComputedStyle(up).overflowY !== "visible") crop(up.getBoundingClientRect());
  }
  if (!everything) crop({ left: 0, top: 0, right: document.documentElement.clientWidth, bottom: innerHeight });
  const by = density();
  const x = (value) => Math.round((value + scrollX) * by);
  const y = (value) => Math.round((value + scrollY) * by);
  return [x(left), y(top), x(right), y(bottom)];
}

/** The core takes anything over 600 by 80 device pixels for background and puts
 * labels on top of it. On a dense screen that is a plain row of a list, so it
 * hears of such a row as the part next to its label. */
function besideLabel([left, top, right, bottom]) {
  const by = density();
  if (right - left > 600 * by || bottom - top > 80 * by) return [left, top, right, bottom];
  const middle = (top + bottom) >> 1;
  return [left, Math.max(top, middle - 40), Math.min(right, left + 600), Math.min(bottom, middle + 40)];
}

/** The same five points the app tries: the centre and the middle of each side. */
function pointWithin(element, [left, top, right, bottom]) {
  const by = density();
  const [w, h] = [(right - left) / 4, (bottom - top) / 4];
  const [x, y] = [(left + right) / 2, (top + bottom) / 2];
  const points = [[x, y], [left + w, y], [right - w, y], [x, top + h], [x, bottom - h]];
  return points
    .map(([px, py]) => [px / by - scrollX, py / by - scrollY])
    .find(([px, py]) => element.contains(document.elementFromPoint(px, py)));
}

const nameOf = (element) =>
  (element.getAttribute("aria-label") || element.textContent).replace(/\s+/g, " ").trim();

function mouse(element, type, [clientX, clientY], more) {
  const event = new MouseEvent(type, { bubbles: true, cancelable: true, view: window, clientX, clientY, ...more });
  return element.dispatchEvent(event);
}

/** One click of each kind. `keep` is the element that takes the focus. */
const CLICKS = {
  left(element) {
    (element.control ?? element).focus({ preventScroll: true });
    element.click();
  },
  right: (element, at) => mouse(element, "contextmenu", at, { button: 2 }),
  double(element, at) {
    CLICKS.left(element);
    mouse(element, "dblclick", at, { detail: 2 });
  },
  middle(element, at) {
    mouse(element, "auxclick", at, { button: 1 });
    const link = element.closest("a[href]");
    if (link) window.open(link.href, "_blank", "noopener");
  },
  // A page cannot move the pointer.
  move() {},
};

export class Desktop {
  /** Set to an element to label only what is inside it, seen or not. */
  within = null;
  #core;
  #elements = [];
  #canvas = document.createElement("canvas");
  #apart;
  #on;
  #notice;
  /** While the page itself is what scrolls: where it was when it started. */
  #anchor = null;

  /** `apart` is the link that carries its label in large. `on` hears about what
   * happens: `changed()`, `clicked(how, name)` and `told(text)`. */
  constructor(apart, on) {
    this.#apart = apart;
    this.#on = on;
    this.#canvas.className = "overlay";
    this.#canvas.setAttribute("aria-hidden", "true");
    this.#canvas.hidden = true;
    document.body.append(this.#canvas);
  }

  attach(core) {
    this.#core = core;
  }

  #area() {
    if (this.within) return sidesOf(this.within, true);
    const area = [scrollX, scrollY, scrollX + document.documentElement.clientWidth, scrollY + innerHeight];
    return area.map((value) => Math.round(value * density()));
  }

  /** Tells the core where labels may go. Call it before every activation. */
  measure() {
    const [left, top, right, bottom] = this.#area();
    this.#core.setScreen(left, top, right - left, bottom - top, Math.round(density() * 100));
  }

  // From here on, what the core calls.

  read(turn, scrolling) {
    const root = this.within ?? document;
    const everything = Boolean(this.within);
    const seen = [...root.querySelectorAll(CLICKABLE)].filter((element) => {
      if ("scrolls" in element.dataset !== scrolling) return false;
      return !element.disabled && element.checkVisibility() && !element.closest("[data-unlabelled]");
    });
    const found = seen
      .map((element) => ({ element, sides: sidesOf(element, everything) }))
      .filter(({ element, sides }) => everything || pointWithin(element, sides));
    if (scrolling && document.documentElement.scrollHeight > innerHeight) {
      const page = document.documentElement;
      found.push({ element: page, sides: this.#area() });
    }
    this.#elements = found;
    const apart = found.findIndex(({ element }) => element === this.#apart);
    const names = found.map(({ element }) => nameOf(element));
    queueMicrotask(() => {
      this.#core.found(turn, Int32Array.from(found.flatMap(({ sides }) => besideLabel(sides))), names, apart);
    });
  }

  draw() {
    // The core is busy until it returns, and its picture has to be asked for.
    queueMicrotask(() => {
      this.#show(this.#core.picture());
      const tag = this.#apart.querySelector("canvas");
      paint(tag, this.#core.apartPicture(Math.round(density() * 170)));
      this.#on.changed();
    });
  }

  clear() {
    this.#canvas.hidden = true;
    this.#apart.querySelector("canvas").hidden = true;
    this.#anchor = null;
    queueMicrotask(() => this.#on.changed());
  }

  /** The central rule: the click lands on the element that showed the label,
   * where it showed it, or it does not land. */
  click(turn, target, how) {
    const { element, sides } = this.#elements[target];
    const answer = (what, ...rest) => queueMicrotask(() => this.#core[what](turn, ...rest));
    if (!element.isConnected || !element.checkVisibility()) return answer("clickRefused", "gone");
    const now = sidesOf(element, Boolean(this.within));
    if (now.some((side, i) => Math.abs(side - sides[i]) > 1)) return answer("clickRefused", "moved");
    let at = pointWithin(element, sides);
    if (!at && this.within) {
      element.scrollIntoView({ block: "center", behavior: "instant" });
      at = pointWithin(element, sides);
    }
    if (!at) return answer("clickRefused", "covered");
    const name = nameOf(element);
    CLICKS[how](element, at);
    this.#on.clicked(how, name);
    answer("clicked");
  }

  clickAt(turn, x, y, how) {
    const at = [x / density() - scrollX, y / density() - scrollY];
    const element = document.elementFromPoint(...at);
    if (element && how === "left") mouse(element, "click", at);
    else if (element) CLICKS[how](element, at);
    queueMicrotask(() => this.#core.clicked(turn));
  }

  scroll(target, across, down, amount) {
    const { element } = this.#elements[target];
    const step = { line: 60, half: element.clientHeight / 2, end: element.scrollHeight }[amount];
    if (element === document.documentElement) this.#anchor ??= scrollY;
    element.scrollBy({ left: across * step, top: down * step, behavior: "instant" });
  }

  tell(text) {
    queueMicrotask(() => {
      this.measure();
      this.#show(this.#core.message(text));
      this.#on.told(text);
      this.#notice = setTimeout(() => (this.#canvas.hidden = true), 3000);
    });
  }

  /** True when what is drawn went out of sight. */
  leftBehind() {
    if (this.#anchor !== null) {
      // The page moves under a frame that stays.
      this.#canvas.style.translate = `0 ${scrollY - this.#anchor}px`;
      return false;
    }
    const { top, bottom } = this.#canvas.getBoundingClientRect();
    return !this.#canvas.hidden && (bottom < 0 || top > innerHeight);
  }

  #show(picture) {
    clearTimeout(this.#notice);
    if (picture && this.#anchor === null) {
      this.#canvas.style.translate = "";
      this.#canvas.style.left = `${picture.left / density()}px`;
      this.#canvas.style.top = `${picture.top / density()}px`;
    }
    paint(this.#canvas, picture);
  }
}

/** Puts a picture of the core on a canvas, one device pixel for each of its own. */
export function paint(canvas, picture) {
  canvas.hidden = !picture;
  if (!picture) return;
  const { width, height } = picture;
  canvas.width = width;
  canvas.height = height;
  canvas.style.width = `${width / density()}px`;
  canvas.style.height = `${height / density()}px`;
  canvas.getContext("2d").putImageData(new ImageData(picture.bytes(), width, height), 0, 0);
}
