// A drawing with nothing to label: only a point to reach.

/** The map as it is on the page, in device pixels: what the grid enlarges. */
export function mapPicture(density) {
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(document.documentElement.clientWidth * density);
  canvas.height = Math.round(innerHeight * density);
  const paper = canvas.getContext("2d", { willReadFrequently: true });
  const style = (element) => getComputedStyle(element);
  const box = (element) => {
    const { left, top, width, height } = element.getBoundingClientRect();
    return [left, top, width, height];
  };
  const map = document.getElementById("map");
  paper.scale(density, density);
  paper.fillStyle = style(document.body).backgroundColor;
  paper.fillRect(0, 0, innerWidth, innerHeight);
  paper.beginPath();
  paper.rect(...box(map));
  paper.clip();
  paper.fillStyle = style(map).backgroundColor;
  paper.fillRect(...box(map));
  for (const path of map.querySelectorAll("path")) {
    const { a, b, c, d, e, f } = path.getScreenCTM();
    const { fill, stroke, strokeWidth, strokeLinecap } = style(path);
    const line = new Path2D(path.getAttribute("d"));
    paper.save();
    paper.transform(a, b, c, d, e, f);
    if (fill !== "none") {
      paper.fillStyle = fill;
      paper.fill(line);
    }
    if (stroke !== "none") {
      Object.assign(paper, { strokeStyle: stroke, lineWidth: parseFloat(strokeWidth), lineCap: strokeLinecap });
      paper.stroke(line);
    }
    paper.restore();
  }
  const sign = document.getElementById("cafe");
  const ring = sign.querySelector("i");
  const round = (element, inset) => {
    const [left, top, width, height] = box(element);
    paper.beginPath();
    paper.roundRect(left + inset, top + inset, width - inset * 2, height - inset * 2, height / 2 - inset);
  };
  paper.fillStyle = style(sign).backgroundColor;
  round(sign, 0);
  paper.fill();
  const edge = parseFloat(style(ring).borderTopWidth);
  Object.assign(paper, { strokeStyle: style(ring).borderTopColor, lineWidth: edge });
  round(ring, edge / 2);
  paper.stroke();
  const words = document.createRange();
  words.selectNodeContents(sign);
  words.setStartAfter(ring);
  const { left, top, height } = words.getBoundingClientRect();
  Object.assign(paper, { font: style(sign).font, fillStyle: style(sign).color, textBaseline: "middle" });
  paper.fillText(words.toString().trim(), left, top + height / 2);
  return paper.getImageData(0, 0, canvas.width, canvas.height);
}

export function listenToMap(words) {
  const map = document.getElementById("map");
  const said = document.getElementById("map-said");
  const target = document.querySelector("#cafe i");
  map.addEventListener("click", (event) => {
    const box = map.getBoundingClientRect();
    map.querySelector(".dot")?.remove();
    const dot = document.createElement("span");
    dot.className = "dot";
    dot.style.left = `${event.clientX - box.left}px`;
    dot.style.top = `${event.clientY - box.top}px`;
    map.append(dot);
    const place = target.getBoundingClientRect();
    const across = event.clientX - (place.left + place.right) / 2;
    const down = event.clientY - (place.top + place.bottom) / 2;
    const hit = Math.hypot(across, down) <= place.width / 2 + 4;
    map.classList.toggle("hit", hit);
    // The clicks of the core are made by the page, and the browser says so.
    said.textContent = hit ? (event.isTrusted ? words.hit_mouse : words.hit) : words.miss;
  });
}
