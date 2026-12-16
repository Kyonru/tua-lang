"use strict";

function modified(event) {
  return event.shiftKey || event.metaKey || event.ctrlKey;
}

function boxHits(items, a, b) {
  return items.filter(({ position: p, width, height }) =>
    p.x < Math.max(a.x, b.x) && p.x + width > Math.min(a.x, b.x)
    && p.y < Math.max(a.y, b.y) && p.y + height > Math.min(a.y, b.y)).map(item => item.id);
}

function tools(graph, canvas, getIds, choose, move, command) {
  const pointer = document.getElementById("mode-select");
  const hand = document.getElementById("mode-pan");
  let pan = true;
  let held = false;
  let cancel;
  function update() {
    hand.setAttribute("aria-pressed", String(pan || held));
    pointer.setAttribute("aria-pressed", String(!pan && !held));
    graph.classList.toggle("select-mode", !pan && !held);
    canvas.refreshPreview();
  }
  function mode(value) {
    pan = value;
    update();
    graph.focus();
  }
  hand.onclick = () => mode(true);
  pointer.onclick = () => mode(false);
  graph.tabIndex = 0;
  graph.addEventListener("mousedown", event => {
    if (pan || held || event.button !== 0 || !event.target.matches(".react-flow__pane")) return;
    event.preventDefault();
    event.stopPropagation();
    graph.focus();
    const bounds = graph.getBoundingClientRect();
    const start = canvas.point(event.clientX, event.clientY);
    if (!start) return;
    cancel?.();
    const box = document.createElement("div");
    box.className = "selection-box";
    graph.parentElement.append(box);
    function draw(e) {
      Object.assign(box.style, {
        left: Math.min(event.clientX, e.clientX) - bounds.left + graph.offsetLeft + "px",
        top: Math.min(event.clientY, e.clientY) - bounds.top + "px",
        width: Math.abs(event.clientX - e.clientX) + "px",
        height: Math.abs(event.clientY - e.clientY) + "px",
      });
    }
    function finish(e) {
      cancel();
      const hits = boxHits(canvas.selectable(), start, canvas.point(e.clientX, e.clientY));
      choose(modified(event) ? [...new Set([...getIds(), ...hits])] : hits);
    }
    cancel = () => {
      box.remove();
      window.removeEventListener("mousemove", draw);
      window.removeEventListener("mouseup", finish);
      cancel = undefined;
    };
    window.addEventListener("mousemove", draw);
    window.addEventListener("mouseup", finish);
  }, true);
  function release() {
    if (held) {
      held = false;
      update();
    }
  }
  window.addEventListener("blur", () => { cancel?.(); release(); });
  window.addEventListener("keyup", event => { if (event.key === " ") release(); });
  for (const [name, key] of [["copy", "c"], ["paste", "v"], ["cut", "x"]]) {
    graph.addEventListener(name, event => {
      if (event.target.closest("input,textarea,select,[contenteditable],.code-card")) return;
      if (command(key)) event.preventDefault();
    });
  }
  document.getElementById("viewport").addEventListener("keydown", event => {
    if (event.defaultPrevented || event.isComposing || event.ctrlKey || event.metaKey || event.altKey
        || !event.target.closest("#graph, #graph-tools, #view-actions")
        || event.target.closest("input,select,textarea,[contenteditable]")) return;
    const key = event.key.toLowerCase();
    if (key === "escape" && canvas.endIsolation()) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    if ((key === "b" || key === "r") && !event.repeat && command(key === "b" ? "bend" : "reroute")) {
      event.preventDefault();
      return;
    }
    if (key !== "i" && key !== "f") return;
    event.preventDefault();
    if (key === "i") {
      if (!event.repeat) canvas.toggleIsolation();
      return;
    }
    if (event.repeat) return;
    if (event.shiftKey) canvas.restoreView();
    else canvas.frameBranch(!!event.target.closest(".code-card"));
  }, true);
  graph.addEventListener("keydown", event => {
    if (event.defaultPrevented || event.isComposing || event.target.closest("input,select,textarea,button,.react-flow__handle,.code-card,[contenteditable]")) return;
    const key = event.key.toLowerCase();
    const shortcut = event.ctrlKey || event.metaKey;
    const arrows = { arrowup: [0, -16], arrowdown: [0, 16], arrowleft: [-24, 0], arrowright: [24, 0] };
    if (!shortcut && !event.altKey && (key === "[" || key === "]") && canvas.stepTrace(key === "[" ? -1 : 1)) {
      event.preventDefault();
      return;
    }
    if (event.altKey && Object.hasOwn(arrows, key)) move([...getIds()], ...arrows[key]);
    else if (shortcut && key === "a") choose(canvas.selectable().map(n => n.id));
    else if (shortcut || key === "delete" || key === "backspace") {
      if (!command(key)) return;
    } else if (key === "escape") {
      if (cancel) cancel();
      else if (!canvas.stepTrace(0)) choose([]);
    } else if (key === " ") {
      held = true;
      update();
    } else if (key === "v" || key === "h") mode(key === "h");
    else return;
    event.preventDefault();
    event.stopPropagation();
  }, true);
  return { pan: () => pan || held, cancel: () => cancel?.() };
}

module.exports = { tools, modified, boxHits };
