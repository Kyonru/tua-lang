"use strict";

// Webview-side helpers, inlined into evaluated test scripts. Palette items drag
// with pointer events, and a drop lands on whatever is under the release point,
// so these pick points that are actually exposed, as a real pointer would.
module.exports = String.raw`
function blankCanvas(fx = 0.5, fy = 0.5) {
  const pane = document.querySelector(".react-flow__pane").getBoundingClientRect();
  for (const [x, y] of [[fx, fy], [0.5, 0.5], [0.7, 0.35], [0.6, 0.7], [0.85, 0.5], [0.4, 0.25], [0.8, 0.85]]) {
    const px = Math.round(pane.left + pane.width * x);
    const py = Math.round(pane.top + pane.height * y);
    if (document.elementFromPoint(px, py)?.matches(".react-flow__pane")) return [px, py];
  }
  throw Error("No blank canvas under the pointer");
}
function pointOn(element) {
  const b = element.getBoundingClientRect();
  const hits = [];
  for (const fy of [0.15, 0.5, 0.3, 0.8]) {
    for (const fx of [0.5, 0.25, 0.75, 0.1, 0.9]) {
      const x = Math.round(b.left + b.width * fx);
      const y = Math.round(b.top + b.height * fy);
      const hit = document.elementFromPoint(x, y);
      if (element.contains(hit)) return [x, y];
      hits.push(hit ? (hit.id || hit.className || hit.tagName) : "outside the view");
    }
  }
  throw Error("Drop target is covered: " + element.outerHTML.slice(0, 80) + " · " + [...new Set(hits)].join(", "));
}
function palettePointer(row, type, [x, y]) {
  row.dispatchEvent(new PointerEvent(type, {
    bubbles: true, pointerId: 1, pointerType: "mouse", button: 0,
    buttons: type === "pointerup" ? 0 : 1, clientX: x, clientY: y,
  }));
}
function paletteDrag(row, to, { cancel = false } = {}) {
  const point = Array.isArray(to) ? to : pointOn(to);
  const start = row.getBoundingClientRect();
  palettePointer(row, "pointerdown", [start.left + 6, start.top + 6]);
  palettePointer(row, "pointermove", point);
  if (cancel) document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  palettePointer(row, "pointerup", point);
  return point;
}
`;
