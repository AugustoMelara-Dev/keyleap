// The small notes program of the first screen. It knows nothing about labels:
// it is an ordinary program with buttons, a list and text fields.

function make(tag, attributes = {}, ...children) {
  const element = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) {
    if (name.startsWith("on")) element.addEventListener(name.slice(2), value);
    else if (value === true) element.setAttribute(name, "");
    else if (value !== false && value !== undefined) element.setAttribute(name, value);
  }
  element.append(...children);
  return element;
}

const byId = (id) => document.getElementById(id);

export function notes(words) {
  let all = words.all.map(([title, lines]) => ({
    title,
    pinned: false,
    lines: lines.map((text) => ({ text, done: false })),
  }));
  all[0].lines[0].done = true;
  let open = all[0];
  let renaming = null;
  let menu = null;

  const shown = () => {
    const wanted = byId("find").value.trim().toLowerCase();
    const has = ({ title, lines }) => [title, ...lines.map((l) => l.text)].some((t) => t.toLowerCase().includes(wanted));
    return all.filter(has).sort((a, b) => b.pinned - a.pinned);
  };

  const count = ({ lines }) =>
    lines.length
      ? words.done.replace("{done}", lines.filter((l) => l.done).length).replace("{all}", lines.length)
      : words.empty;

  function row(note) {
    if (note === renaming) {
      const finish = (keep) => {
        if (renaming !== note) return;
        renaming = null;
        if (keep) note.title = field.value.trim() || words.untitled;
        draw();
      };
      const field = make("input", {
        value: note.title,
        maxlength: 40,
        "aria-label": words.title,
        onblur: () => finish(true),
        onkeydown: (event) => ["Enter", "Escape"].includes(event.key) && finish(event.key === "Enter"),
      });
      return make("li", {}, field);
    }
    const button = make(
      "button",
      {
        type: "button",
        "aria-pressed": String(note === open),
        "aria-label": note.title,
        "data-note": all.indexOf(note),
        onclick: () => choose(note),
        ondblclick: () => rename(note),
        oncontextmenu: (event) => showMenu(event, note),
      },
      make("b", {}, note.title),
      make("small", {}, count(note)),
    );
    if (note.pinned) button.append(make("i", { title: words.pin, class: "pinned" }));
    return make("li", {}, button);
  }

  function line(item) {
    const box = make("input", {
      type: "checkbox",
      checked: item.done,
      onchange: () => {
        item.done = box.checked;
        draw();
      },
    });
    return make("div", { class: "line" }, make("label", {}, box, make("span", {}, item.text)));
  }

  function draw() {
    // Everything is made again, so the focus has to find its new element.
    const active = document.activeElement;
    const lines = [...byId("note").querySelectorAll("input")];
    const [note, position] = [active?.dataset?.note, lines.indexOf(active)];
    const list = shown();
    byId("list").replaceChildren(...(list.length ? list.map(row) : [make("li", { class: "none" }, words.none)]));
    byId("pin").textContent = open?.pinned ? words.unpin : words.pin;
    byId("pin").disabled = byId("delete").disabled = !open;
    const add = make("input", {
      class: "add",
      "aria-label": words.add,
      placeholder: words.add,
      maxlength: 60,
      autocomplete: "off",
      onkeydown: (event) => {
        if (event.key !== "Enter" || !add.value.trim()) return;
        open.lines.push({ text: add.value.trim(), done: false });
        draw();
      },
    });
    byId("note").replaceChildren(...(open ? [make("h2", {}, open.title), ...open.lines.map(line), add] : []));
    const renamed = byId("list").querySelector("input");
    if (renamed) renamed.select();
    else if (note !== undefined) byId("list").querySelector(`[data-note="${note}"]`)?.focus({ preventScroll: true });
    else if (position >= 0) [...byId("note").querySelectorAll("input")].at(active.className ? -1 : position).focus({ preventScroll: true });
  }

  function choose(note) {
    open = note;
    draw();
  }

  function rename(note) {
    open = renaming = note;
    draw();
  }

  function pin(note) {
    note.pinned = !note.pinned;
    draw();
  }

  function remove(note) {
    all = all.filter((other) => other !== note);
    if (open === note) [open] = shown();
    draw();
  }

  function closeMenu() {
    menu?.remove();
    menu = null;
  }

  function showMenu(event, note) {
    event.preventDefault();
    closeMenu();
    const item = (text, act) => make("button", { type: "button", onclick: () => (closeMenu(), act(note)) }, text);
    menu = make(
      "div",
      { class: "menu", role: "group", "aria-label": note.title, onkeydown: (e) => e.key === "Escape" && closeMenu() },
      item(note.pinned ? words.unpin : words.pin, pin),
      item(words.rename, rename),
      item(words.delete, remove),
    );
    const box = byId("notes").getBoundingClientRect();
    menu.style.left = `${Math.min(event.clientX - box.left, box.width - 200)}px`;
    byId("notes").append(menu);
    const lowest = innerHeight - menu.offsetHeight - 8;
    menu.style.top = `${Math.max(0, Math.min(event.clientY, lowest)) - box.top}px`;
    menu.firstChild.focus({ preventScroll: true });
  }

  byId("find").addEventListener("input", draw);
  byId("pin").addEventListener("click", () => pin(open));
  byId("delete").addEventListener("click", () => remove(open));
  byId("new").addEventListener("click", () => {
    byId("find").value = "";
    const note = { title: words.untitled, pinned: false, lines: [] };
    all.unshift(note);
    rename(note);
  });
  document.addEventListener("pointerdown", (event) => menu && !menu.contains(event.target) && closeMenu());
  draw();
}
