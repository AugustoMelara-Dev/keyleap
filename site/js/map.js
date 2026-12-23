// A drawing with nothing to label: only a point to reach.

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
