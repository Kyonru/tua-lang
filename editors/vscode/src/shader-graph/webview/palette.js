"use strict";

const { presets } = require("../presets");
const { operations } = require("./cards");
const placeable = new Map([...operations, ["preview", { title: "Code Preview", glyph: "‹/›" }]]);
const effects = new Map();
for (const preset of presets) {
  if (preset.entry !== "effect") continue;
  if (!effects.has(preset.category)) effects.set(preset.category, []);
  effects.get(preset.category).push(["sample:" + preset.id, preset.name, "◇"]);
}

const original = [
  ["Inputs", [["float", "Float Constant", "1.0"], ["constant", "Shared constant", "x"]]],
  ["View", [["preview", "Code Preview", "‹/›"]]],
  ["Math", [["add", "Add", "+"], ["subtract", "Subtract", "−"], ["multiply", "Multiply", "×"],
    ["divide", "Divide", "÷"], ["pow", "Power", "xʸ"], ["sqrt", "Square root", "√"],
    ["mod", "Modulo", "%"], ["negate", "Negate", "−x"], ["oneMinus", "One minus", "1−x"]]],
  ["Range", [["abs", "Absolute", "|x|"], ["min", "Minimum", "min"], ["max", "Maximum", "max"],
    ["clamp", "Clamp"], ["floor", "Floor"], ["ceil", "Ceiling"], ["fract", "Fraction"]]],
  ["Trigonometry", [["sin", "Sine"], ["cos", "Cosine"], ["tan", "Tangent"],
    ["asin", "Arc sine"], ["acos", "Arc cosine"], ["atan", "Arc tangent"], ["radians", "Radians"], ["degrees", "Degrees"]]],
  ["Interpolation", [["mix", "Mix"], ["step", "Step"], ["smoothstep", "Smoothstep"]]],
];

const categories = [...original, ...effects];
const targetedKeys = new Set(original.flatMap(([, rows]) => rows.map(([key]) => key)));

function configure(items) {
  const groups = new Map(original.map(([name, rows]) => [name, rows.slice()]));
  for (const op of items) {
    operations.set(op.id, op);
    if (op.outputs.length) placeable.set(op.id, op);
    if (targetedKeys.has(op.id)) continue;
    if (!groups.has(op.category)) groups.set(op.category, []);
    groups.get(op.category).push([op.id, op.title, op.stage === "vertex" ? "V" : op.stage === "pixel" ? "P" : "ƒ"]);
  }
  categories.splice(0, categories.length, ...groups, ...effects);
}

function accepts(node, key, nodes) {
  if (!node || (placeable.has(key) && !targetedKeys.has(key)) || ["float", "preview"].includes(key)) return false;
  if (key.startsWith("sample:")) return node.builtin?.title === "Texel" && node.builtin.inputs.length === 2;
  if (key === "constant") return Boolean(node.expressionInput && node.wire && (node.numeric || node.kind === "bool_literal"));
  if (node.floatOwner == null) return false;
  if (!key.startsWith("call:")) return true;
  return nodes.some((other, i) => i < node.floatOwner && other.function?.reusable && key === "call:" + other.function.name);
}

function createPalette(graph, getState, send, report, point, place) {
  const panel = document.getElementById("palette");
  const toggle = document.getElementById("show-palette");
  const search = document.getElementById("search-nodes");
  const list = document.getElementById("palette-items");
  const hint = document.getElementById("palette-hint");
  const dialog = document.getElementById("extract");
  const field = dialog.querySelector("input");
  const closed = new Set();
  let drag;
  let request;
  let context;
  const saved = () => send("categories", { closed: [...closed] });
  const ghost = document.createElement("div");
  ghost.className = "placement-ghost";
  const starter = document.createElement("button");
  starter.className = "starter primary";
  starter.textContent = "Start from a preset";
  starter.hidden = true;
  starter.onclick = () => document.getElementById("show-presets").click();
  graph.parentElement.append(starter);

  function add(key, version) {
    const atCursor = context;
    const position = atCursor || point();
    if (!position) return;
    if (context) show(false);
    place(key, atCursor ? position : { x: position.x - (key === "preview" ? 168 : 88),
      y: position.y - (key === "preview" ? 88 : 55) }, version);
  }

  function use(key, target, version) {
    const { pending, nodes, documentVersion } = getState();
    if (pending || version !== documentVersion) return report("The shader changed. Choose the input again.");
    const op = operations.get(key);
    if (op && !op.outputs.length) {
      const output = nodes.find(n => n.socket?.boundary && n.socket.stage === op.stage);
      if (!output) return report("Open a shader with a " + op.stage + " return value first.");
      show(false);
      place(key, { boundary: nodes[output.parent] }, version);
      return;
    }
    if (!accepts(target, key, nodes)) {
      if (key.startsWith("sample:")) return report("Select a two-input Texel card or drag the preset onto one.");
      return report(key === "constant" ? "Select a scalar literal in a simple statement."
        : key.startsWith("call:") ? "Select a float input after the helper definition."
          : "Select a float input or a supported float expression.");
    }
    if (key.startsWith("sample:")) {
      send("sample", { id: target.id, documentVersion, preset: key.slice(7) });
    } else if (key === "extract") {
      let n = 1;
      while (nodes.some(node => node.function?.name === "tuaGraph" + n)) n++;
      request = { id: target.id, documentVersion };
      field.value = "tuaGraph" + n;
      dialog.returnValue = "cancel";
      dialog.showModal();
      field.focus();
      field.select();
    } else {
      send("insert", { id: target.id, documentVersion, text: key });
    }
  }

  dialog.addEventListener("close", () => {
    const { documentVersion, pending } = getState();
    if (request && dialog.returnValue === "create" && !pending && request.documentVersion === documentVersion) {
      send("extract", { ...request, text: field.value });
    }
    request = undefined;
  });
  field.addEventListener("keydown", event => {
    if (event.key === "Enter") {
      event.preventDefault();
      if (field.reportValidity()) dialog.close("create");
    }
  });

  function update() {
    const { nodes, selected, pending, documentVersion, sourceText, drafts } = getState();
    starter.hidden = !!sourceText?.trim() || !!drafts.length || pending;
    if (pending) {
      if (dialog.open) dialog.close("cancel");
      if (context) show(false);
      endDrag();
    }
    if (panel.hidden) return;
    const query = search.value.trim().toLowerCase();
    const helpers = nodes.filter(node => node.function?.reusable)
      .map(node => ["call:" + node.function.name, node.function.name, "ƒ"]);
    const groups = [["Subgraphs", [["extract", "Create subgraph", "＋"], ...helpers]], ...categories];
    const fragment = document.createDocumentFragment();
    for (const [name, rows] of groups) {
      const results = rows.filter(([key, title]) => (!context || placeable.has(key))
        && (name + " " + key + " " + title).toLowerCase().includes(query));
      if (!results.length) continue;
      const details = document.createElement("details");
      details.open = Boolean(query || context) || !closed.has(name);
      details.addEventListener("toggle", () => {
        if (!details.isConnected || query || context || details.open === !closed.has(name)) return;
        if (details.open) closed.delete(name);
        else closed.add(name);
        saved();
      });
      const summary = document.createElement("summary");
      summary.textContent = name + " · " + results.length;
      details.append(summary);
      for (const [key, name, icon] of results) {
        const row = document.createElement("button");
        row.dataset.item = key;
        row.textContent = name;
        const canAdd = placeable.has(key);
        const targeted = !context && accepts(selected, key, nodes);
        row.title = name + (canAdd && !targeted ? " · Place on canvas" : " · Apply to selection or drag onto a node");
        const glyph = document.createElement("span");
        glyph.setAttribute("aria-hidden", "true");
        glyph.textContent = icon || "ƒ";
        row.prepend(glyph);
        row.draggable = !pending;
        row.disabled = pending;
        row.addEventListener("click", () => canAdd && !targeted
          ? add(key, documentVersion) : use(key, selected, documentVersion));
        row.addEventListener("dragstart", event => {
          drag = { key, version: documentVersion, name };
          event.dataTransfer.effectAllowed = "copy";
          event.dataTransfer.setData("text/x-tua-shader-node", key);
          const eligible = new Set(nodes.filter(node => accepts(node, key, nodes)).map(node => node.id));
          for (const card of graph.querySelectorAll(".node")) {
            if (eligible.has(card.dataset.node)) card.classList.add("drop-ready");
          }
        });
        row.addEventListener("dragend", endDrag);
        const line = document.createElement("div");
        line.className = "palette-line";
        line.append(row);
        if (canAdd && !context) {
          const center = document.createElement("button");
          center.className = "add-center";
          center.textContent = "+";
          center.title = "Add " + name + " at center";
          center.setAttribute("aria-label", center.title);
          center.disabled = pending;
          center.onclick = () => add(key, documentVersion);
          line.append(center);
        }
        details.append(line);
      }
      fragment.append(details);
    }
    if (!fragment.childNodes.length) fragment.append("No matching nodes");
    list.replaceChildren(fragment);
    hint.textContent = context ? "Choose a node to place here." : pending ? "Updating shader…" : selected?.builtin?.title === "Texel"
      ? "Choose a ◇ preset to wrap this sample." : selected?.floatOwner != null
      ? "Apply to " + selected.label.slice(0, 28) + " or drag onto another node."
          : "Drag + items onto empty canvas. Drop ◇ presets on Texel.";
  }

  function endDrag() {
    drag = undefined;
    ghost.remove();
    for (const card of graph.querySelectorAll(".drop-ready")) card.classList.remove("drop-ready");
  }

  function onPane(event) {
    return event.target.classList.contains("react-flow__pane");
  }

  graph.addEventListener("contextmenu", event => {
    if (!onPane(event) || getState().pending) return;
    event.preventDefault();
    context = point(event.clientX, event.clientY);
    if (!context) return;
    search.value = "";
    panel.classList.add("picker");
    panel.style.left = Math.max(0, Math.min(window.innerWidth - 218, event.clientX)) + "px";
    panel.style.top = Math.max(0, Math.min(window.innerHeight - 332, event.clientY)) + "px";
    show(true);
  });
  document.addEventListener("pointerdown", event => {
    if (context && !panel.contains(event.target)) show(false);
  });
  window.addEventListener("blur", endDrag);
  graph.addEventListener("dragleave", event => {
    if (!graph.contains(event.relatedTarget)) ghost.remove();
  });

  graph.addEventListener("dragover", event => {
    if (!drag) return;
    event.preventDefault();
    const free = onPane(event) && placeable.has(drag.key);
    event.dataTransfer.dropEffect = event.target.closest(".drop-ready") || free ? "copy" : "none";
    if (free) {
      ghost.textContent = "+ " + drag.name;
      ghost.style.left = event.clientX + 10 + "px";
      ghost.style.top = event.clientY + 12 + "px";
      document.body.append(ghost);
    } else ghost.remove();
  });
  graph.addEventListener("drop", event => {
    if (!drag) return;
    event.preventDefault();
    const { key, version } = drag;
    endDrag();
    if (event.dataTransfer.getData("text/x-tua-shader-node") !== key) return;
    if (onPane(event) && placeable.has(key)) {
      place(key, point(event.clientX, event.clientY), version);
      return;
    }
    const id = event.target.closest(".node")?.dataset.node;
    if (id) use(key, getState().nodes.find(node => node.id === id), version);
  });

  function show(open) {
    panel.hidden = !open;
    toggle.setAttribute("aria-expanded", String(open));
    if (open) {
      update();
      search.focus();
      search.select();
    } else {
      context = undefined;
      panel.classList.remove("picker");
      panel.style.left = panel.style.top = "";
      endDrag();
      toggle.focus();
    }
  }
  toggle.onclick = () => show(panel.hidden);
  for (const mode of ["expand", "collapse"]) {
    document.getElementById(mode + "-all").onclick = () => {
      search.value = "";
      closed.clear();
      if (mode === "collapse") for (const [name] of [["Subgraphs"], ...categories]) closed.add(name);
      saved();
      update();
    };
  }
  document.getElementById("close-palette").onclick = () => show(false);
  search.addEventListener("input", update);
  search.addEventListener("keydown", event => {
    if (event.key === "Enter") list.querySelector("details[open] button")?.click();
    if (event.key === "ArrowDown") list.querySelector("details[open] button")?.focus();
  });
  document.addEventListener("keydown", event => {
    if (event.key === "Escape" && drag) endDrag();
    if (document.querySelector("dialog[open]")) return;
    if (event.key === "Escape" && !panel.hidden && !event.target.matches?.(".scalar,textarea")) {
      event.preventDefault();
      show(false);
    }
    if (event.shiftKey && !event.ctrlKey && !event.metaKey && !event.altKey && event.key.toLowerCase() === "a"
        && !event.target.matches?.("input,textarea,select")) {
      event.preventDefault();
      show(true);
    }
  });
  return {
    update,
    restore(names) {
      for (const name of names || []) closed.add(name);
      update();
    },
    resetSearch() {
      search.value = "";
      update();
    },
  };
}

module.exports = { createPalette, accepts, configure };
