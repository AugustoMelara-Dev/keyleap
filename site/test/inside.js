// Runs inside the page, before its own scripts. It reads the labels the only
// way a person can: from the pixels on screen.
"use strict";

window.inside = {
  core: null,
  clicks: [],

  /** Keeps the core within reach and stops clicks right after noting them. */
  async watch(script, stop) {
    const { Keyleap } = await import(script);
    for (const name of ["setScreen", "activate"]) {
      const original = Keyleap.prototype[name];
      Keyleap.prototype[name] = function (...values) {
        inside.core = this;
        return original.apply(this, values);
      };
    }
    if (!stop) return;
    const note = (event) => {
      if (event.isTrusted) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      inside.clicks.push(event.target);
    };
    addEventListener("click", note, true);
  },

  /** Every whole label on the overlay: its letters and where it is, in CSS
   * pixels of the window. With `anyTip`, also the ones that lead to more
   * letters instead of a click: their corner has another colour. */
  labels(anyTip = false) {
    const overlay = document.querySelector(".overlay");
    if (overlay.hidden) return [];
    const scale = Math.round(devicePixelRatio * 100);
    const { width, height } = overlay;
    const pixels = new Uint32Array(overlay.getContext("2d").getImageData(0, 0, width, height).data.buffer);
    const letters = [..."sadfjklecmpgh"];
    const texts = [...letters, ...letters.flatMap((a) => letters.map((b) => a + b))];
    const box = overlay.getBoundingClientRect();
    const found = [];
    // The edge of a letter may round differently from one place to another.
    const near = (a, b, s) => Math.abs(((a >>> s) & 255) - ((b >>> s) & 255)) < 4;
    const same = (a, b) => a === b || (near(a, b, 24) && near(a, b, 0) && near(a, b, 8) && near(a, b, 16));
    for (const text of texts) {
      const picture = inside.core.label(text, 0, scale);
      const [w, h] = [picture.width, picture.height];
      const wanted = new Uint32Array(new Uint8ClampedArray(picture.bytes()).buffer);
      // Only solid pixels: the edges mix with what is under them.
      const solid = [];
      const tip = (i) => anyTip && (i % w) + Math.floor(i / w) < h / 2;
      for (let i = 0; i < wanted.length; i++) if (wanted[i] >>> 24 === 255 && !tip(i)) solid.push(i);
      // From all over the label: a stretch of one colour looks like its edge.
      solid.sort((a, b) => ((a * 7919) % 1009) - ((b * 7919) % 1009));
      search: for (let y = 0; y + h <= height; y++) {
        next: for (let x = 0; x + w <= width; x++) {
          for (const i of solid) {
            if (!same(pixels[(y + Math.floor(i / w)) * width + x + (i % w)], wanted[i])) continue next;
          }
          const by = devicePixelRatio;
          found.push({ text, left: box.left + x / by, top: box.top + y / by, width: w / by, height: h / by });
          break search;
        }
      }
    }
    return found;
  },

  /** The last element clicked: how far the label was from it, and its name. */
  landed({ left, top, width, height }) {
    const element = inside.clicks[0];
    const count = new Set(inside.clicks).size;
    inside.clicks = [];
    if (!element) return null;
    const box = element.getBoundingClientRect();
    const across = Math.max(box.left - (left + width), left - box.right, 0);
    const down = Math.max(box.top - (top + height), top - box.bottom, 0);
    return { away: Math.max(across, down), count, name: element.textContent.trim() || element.id, key: `${box.left},${box.top}` };
  },

  interactive: () =>
    [...document.querySelectorAll("a[href], button, input, [tabindex='0']")].filter(
      (e) => !e.disabled && e.checkVisibility() && !e.closest(".menu"),
    ),

  /** What has the focus: its number in `interactive` and whether it shows. */
  focused() {
    const element = document.activeElement;
    const { outlineStyle, outlineWidth, outlineColor } = getComputedStyle(element);
    const visible = outlineStyle !== "none" && parseFloat(outlineWidth) >= 2 && !/, 0\)$/.test(outlineColor);
    return { index: inside.interactive().indexOf(element), visible, name: element.outerHTML.slice(0, 90) };
  },

  /** Texts under 14 px or without AA contrast. */
  badTexts() {
    const parse = (color) => color.match(/[\d.]+/g).map(Number);
    const light = (color) => {
      const [r, g, b] = color.map((c) => (c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const behind = (element) => {
      for (let up = element; up; up = up.parentElement) {
        const color = parse(getComputedStyle(up).backgroundColor);
        if (color.length === 3 || color[3] === 1) return color.slice(0, 3);
      }
      return [255, 255, 255];
    };
    const bad = [];
    const check = (element, style, text) => {
      const size = parseFloat(style.fontSize);
      const [a, b] = [light(parse(style.color).slice(0, 3)), light(behind(element))];
      const contrast = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
      const enough = size >= 24 || (size >= 18.66 && style.fontWeight >= 700) ? 3 : 4.5;
      if (size < 14 || contrast < enough) bad.push(`${text.trim().slice(0, 40)}: ${size}px, ${contrast.toFixed(2)}`);
    };
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const { parentElement: element, data } = walker.currentNode;
      if (data.trim() && element.checkVisibility()) check(element, getComputedStyle(element), data);
    }
    for (const input of document.querySelectorAll("input[placeholder]")) {
      check(input, getComputedStyle(input, "::placeholder"), input.placeholder);
    }
    return bad;
  },

  /** Elements that stick out of the page, and texts cut by their box. */
  overflowing() {
    const wide = document.documentElement.clientWidth;
    const out = [...document.body.querySelectorAll("*")].filter((e) => {
      if (!e.checkVisibility() || e.closest("svg, .overlay, .skip")) return false;
      const { left, right } = e.getBoundingClientRect();
      return left < -0.5 || right > wide + 0.5 || (e.matches("button, a, h1, h2, h3, p, b, small") && e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== "inline");
    });
    return out.map((e) => e.outerHTML.slice(0, 90));
  },
};
