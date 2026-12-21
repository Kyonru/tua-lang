"use strict";

const { exampleButton } = require("./operation-example");

const { paletteSource, inputChoices } = require("./palette-inputs");
const { operationType } = require("./value-types");
const { parameterRows } = require("./shader-parameters");
const { matchOperation, highlight, completion, complete } = require("./operation-search");
const { operations } = require("./cards");
const placeable = new Map([...operations, ["preview", { title: "Code Preview", glyph: "‹/›" }]]);
const effects = new Map();
const original = [
  ["Inputs", [["float", "Float Constant", "1.0"], ["constant", "Shared constant", "x"]]],
  ["LÖVE Inputs", []],
  ["View", [["preview", "Code Preview"]]],
  ["Math", [["add", "Add", "+"], ["subtract", "Subtract", "−"], ["multiply", "Multiply", "×"],
    ["divide", "Divide", "÷"], ["pow", "Power", "xʸ"], ["sqrt", "Square root", "√"],
    ["mod", "Modulo", "%"], ["negate", "Negate", "−x"], ["oneMinus", "One minus", "1−x"]]],
  ["Range", [["abs", "Absolute", "|x|"], ["min", "Minimum", "min"], ["max", "Maximum", "max"],
    ["clamp", "Clamp"], ["floor", "Floor"], ["ceil", "Ceiling"], ["fract", "Fraction"]]],
  ["Trigonometry", [["sin", "Sine"], ["cos", "Cosine"], ["tan", "Tangent"],
    ["asin", "Arc sine"], ["acos", "Arc cosine"], ["atan", "Arc tangent"], ["radians", "Radians"], ["degrees", "Degrees"]]],
  ["Interpolation", [["mix", "Lerp"], ["step", "Step"], ["smoothstep", "Smoothstep"]]],
];

const categories = [...original];
const targetedKeys = new Set(original.flatMap(([, rows]) => rows.map(([key]) => key)));

function configure(items) {
  effects.clear();
  const groups = new Map(original.map(([name, rows]) => [name, rows.slice()]));
  for (const op of items) {
    operations.set(op.id, op);
    if (op.outputs.length) placeable.set(op.id, op);
    if (op.id.startsWith("sample:")) {
      if (!effects.has(op.category)) effects.set(op.category, []);
      effects.get(op.category).push([op.id, op.title, "◇"]);
      continue;
    }
    if (targetedKeys.has(op.id)) continue;
    if (!groups.has(op.category)) groups.set(op.category, []);
    const output = op.outputs[0];
    const glyph = !output ? "out" : op.outputs.length > 1 ? op.outputs.length + "×" :
      ({ vec2: "v2", vec3: "v3", vec4: "v4", Image: "img", mat3: "m3", mat4: "m4" })[output.type];
    groups.get(op.category).push([op.id, op.title, glyph]);
  }
  // Put shared graphics inputs first, then pixel and vertex inputs.
  const stages = ["any", "pixel", "vertex"];
  groups.get("LÖVE Inputs").sort(([a], [b]) =>
    stages.indexOf(operations.get(a).stage) - stages.indexOf(operations.get(b).stage));
  categories.splice(0, categories.length, ...groups);
}

function canPlace(key) {
  return placeable.has(key) || key.startsWith("parameter:");
}

function operationGlyph(key, glyph) {
  return glyph || (key.length <= 4 ? key : "ƒ");
}

function selectionGlyph(entry) {
  const { node, title } = entry;
  if (node.numeric) return "1.0";
  if (node.uniform) return "x";
  if (!node.op && !node.builtin && !node.operator) return;
  for (const [, rows] of categories) {
    const match = rows.find(([id, label]) => node.op ? id === node.op.id : label === title);
    if (match) return operationGlyph(match[0], match[2]);
  }
}

function accepts(node, key, nodes) {
  if (key.startsWith("sample:")) return node?.builtin?.title === "Texel" && node.builtin.inputs.length === 2;
  if (!node || (canPlace(key) && !targetedKeys.has(key)) || ["float", "preview"].includes(key)) return false;
  if (key === "constant") return Boolean(node.expressionInput && node.wire && (node.numeric || node.kind === "bool_literal"));
  if (node.floatOwner == null) return false;
  if (!key.startsWith("call:")) return true;
  return nodes.some((other, i) => i < node.floatOwner && other.function?.reusable && key === "call:" + other.function.name);
}

function paletteGroups(helpers, filter, parameters = []) {
  const groups = [];
  if (filter !== "effects") {
    groups.push(["Shader Parameters", parameters],
      ["Subgraphs", [["extract", "Create subgraph"], ["custom", "Custom GLSL function", "ƒ"], ...helpers]], ...categories);
  }
  if (filter !== "nodes") {
    for (const [name, rows] of effects) {
      // A preset family can have the same name as an operation category.
      groups.push([name === "Effect" ? "Pixel effects" : name + " effects", rows]);
    }
  }
  return groups;
}

function createPalette(graph, getState, send, report, point, place, wireDrops, connectInput, addVertexStage) {
  const panel = document.getElementById("palette");
  const toggle = document.getElementById("show-palette");
  const search = document.getElementById("search-nodes");
  const list = document.getElementById("palette-items");
  const hint = document.getElementById("palette-hint");
  const dialog = document.getElementById("extract");
  const field = dialog.querySelector("input");
  const closed = new Set();
  const filters = panel.querySelectorAll("[data-filter]");
  const artwork = id => document.getElementById("palette-" + id).content.cloneNode(true);
  let filter = "nodes";
  // Palette items drag with pointer events instead of native drag and drop,
  // which Electron hands to the operating system. `pressed` is a possible
  // drag; `drag` is an active one; `dragged` swallows the click that ends it.
  let drag;
  let pressed;
  // How each listed row starts its drag.
  const starts = new Map();
  let dragged;
  let request;
  let context;
  const saved = () => send("categories", { closed: [...closed] });
  const ghost = document.createElement("div");
  ghost.className = "placement-ghost";
  const starter = document.createElement("div");
  starter.className = "starter";
  starter.hidden = true;
  const fragment = document.createElement("button");
  fragment.className = "primary";
  fragment.textContent = "Start fragment";
  fragment.onclick = () => send("startFragment");
  const preset = document.createElement("button");
  preset.textContent = "Start from a preset";
  preset.onclick = () => document.getElementById("show-presets").click();
  starter.append(fragment, preset);
  graph.parentElement.append(starter);

  function add(key, version) {
    const atCursor = context;
    const position = atCursor || point();
    if (!position) return;
    if (context) show(false);
    place(key, atCursor ? position : { x: position.x - (key === "preview" ? 168 : 88),
      y: position.y - (key === "preview" ? 102 : 55) }, version, !atCursor);
  }

  function use(key, target, version) {
    const { pending, nodes, documentVersion } = getState();
    if (pending || version !== documentVersion) return report("The shader changed. Choose the input again.");
    const op = operations.get(key);
    if (op && !op.outputs.length) {
      const output = nodes.find(n => n.socket?.boundary && n.socket.stage === op.stage);
      if (!output && key === "fragmentOutput" && !getState().sourceText?.trim()) {
        show(false);
        return send("startFragment", { documentVersion: version });
      }
      if (!output && key === "vertexOutput" && getState().canAddVertex && addVertexStage) {
        show(false);
        return addVertexStage();
      }
      if (!output) return report("Open a shader with a " + op.stage + " return value first.");
      show(false);
      place(key, { boundary: nodes[output.parent] }, version);
      return;
    }
    const { selection, subgraphs } = getState();
    if (key === "custom" || (key === "extract" && (selection.size > 1 || target?.floatOwner == null))) {
      return subgraphs.open(key, target);
    }
    if (key.startsWith("call:") && !accepts(target, key, nodes)) {
      const helper = nodes.find(n => n.function?.name === key.slice(5));
      if (helper?.function.helper) return subgraphs.open("instance", helper);
    }
    if (!accepts(target, key, nodes)) {
      if (key.startsWith("sample:")) return report("Select a two-input Texel card or drag the preset onto one.");
      return report(key === "constant" ? "Select a scalar literal in a simple statement."
        : key.startsWith("call:") ? "Select a float input after the helper definition."
          : "Select a float input or a supported float expression.");
    }
    if (key.startsWith("sample:")) {
      send("sample", { id: target.id, documentVersion, preset: key });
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
    const { nodes, selected, pending, documentVersion, sourceText, drafts, scope } = getState();
    starter.hidden = !!sourceText?.trim() || !!drafts.length || pending;
    if (pending) {
      if (dialog.open) dialog.close("cancel");
      if (context) show(false);
      endDrag();
    }
    // A layout refresh in another split must not detach the native drag source.
    if (panel.hidden || drag) return;
    const query = search.value.trim().toLowerCase();
    const helpers = nodes.flatMap(({ function: fn }, index) => {
      if (fn?.operation || (!fn?.helper && !fn?.reusable)) return [];
      const id = "call:" + fn.name;
      const wire = fn.wireType && { id, wireType: fn.wireType, helperIndex: index, outside: fn.outside };
      return [[id, fn.name, "ƒ", wire]];
    });
    const groups = paletteGroups(helpers, context ? "nodes" : filter, parameterRows(nodes, scope));
    for (const item of filters) item.setAttribute("aria-pressed", String(item.dataset.filter === filter));
    const prompt = !context && filter === "effects" ? "Search effects" : "Search nodes";
    search.placeholder = prompt + "…";
    search.setAttribute("aria-label", prompt);
    const fragment = document.createDocumentFragment();
    const matches = [];
    starts.clear();
    for (const [name, rows] of groups) {
      const results = [];
      for (const row of rows) {
        const [key, title, , info] = row;
        if (context && !canPlace(key)) continue;
        const op = operations.get(key);
        const extra = [name, info?.owner, info?.type];
        if (key.startsWith("sample:")) extra.push(...op.inputs.map(p => p.label + " " + p.default));
        const rank = matchOperation(query, op, title, extra);
        if (rank !== undefined) results.push({ row, rank });
      }
      if (results.length) matches.push({ name, results: results.sort((a, b) => a.rank - b.rank) });
    }
    matches.sort((a, b) => a.results[0].rank - b.results[0].rank);
    for (const { name, results } of matches) {
      const details = document.createElement("details");
      details.open = Boolean(query || context) || !closed.has(name);
      details.addEventListener("toggle", () => {
        if (!details.isConnected || query || context || details.open === !closed.has(name)) return;
        if (details.open) closed.delete(name);
        else closed.add(name);
        saved();
      });
      const summary = document.createElement("summary");
      const count = document.createElement("span");
      count.textContent = String(results.length);
      summary.append(artwork("chevron"), name, count);
      details.dataset.category = name;
      details.append(summary);
      for (const { row: [key, name, icon, info] } of results) {
        const row = document.createElement("button");
        row.dataset.item = key;
        const label = document.createElement("span");
        highlight(label, name, query);
        const canAdd = canPlace(key);
        const targeted = !context && accepts(selected, key, nodes);
        const op = operations.get(key);
        const action = key === "fragmentOutput" && !sourceText?.trim() ? "Start fragment" : op && !op.outputs.length ? "Go to stage output"
          : canAdd && !targeted ? "Place on canvas" : "Apply to selection or drag onto a node";
        const stage = op && op.stage !== "any" ? " · " + op.stage + " stage" : "";
        const binding = op?.love ? " · " + op.love.symbol : "";
        const wireType = info?.wireType || (op?.wireInput && op.outputs[0].type);
        row.title = name + binding + stage + " · " + action + (wireType ? " · Drop on a " + wireType + " wire" : "");
        const glyph = document.createElement("span");
        glyph.setAttribute("aria-hidden", "true");
        glyph.className = "palette-glyph";
        const type = info?.type || info?.wireType || operationType(op);
        if (type) glyph.dataset.glsl = type;
        if (key === "preview" || key === "extract") glyph.append(artwork(key === "preview" ? "preview" : "branch"));
        else glyph.textContent = operationGlyph(key, icon);
        row.append(glyph, label);
        if (info?.parameter) {
          row.dataset.binding = name;
          if (info.owner === "extern" || info.owner === "uniform") row.dataset.stage = info.owner;
          row.title = name + " · " + info.type + " · " + info.owner + " · Drop on an input or empty canvas";
          row.setAttribute("aria-label", row.title);
        } else if (op?.category === "LÖVE Inputs" && op.stage !== "any") {
          row.dataset.stage = op.stage;
          row.setAttribute("aria-label", name + stage);
        }
        row.disabled = pending;
        row.addEventListener("click", () => {
          // The click that ends a drag must not also add the node.
          if (dragged === row) {
            dragged = undefined;
            return;
          }
          if (canAdd && !targeted) add(key, documentVersion);
          else use(key, selected, documentVersion);
        });
        row.addEventListener("pointerdown", event => {
          // A stale flag from a drag without a final click must not eat this one.
          dragged = undefined;
          if (event.button !== 0 || event.pointerType === "touch" || row.disabled) return;
          pressed = { pointer: event.pointerId, x: event.clientX, y: event.clientY };
          hold(row);
        });
        starts.set(row, () => {
          const state = getState();
          const source = paletteSource(key, info, op, nodes);
          drag = { key, version: documentVersion, epoch: state.epoch, scope, name, source, wire: key === "preview" || !!wireType };
          if (source && state.sockets) {
            for (const el of graph.querySelectorAll(".target.connectable")) {
              if (choices(drag, el.dataset.handleid, state).length) el.classList.add("input-drop-ready");
            }
          }
          if (drag.wire) wireDrops.begin(info || op, name);
          const eligible = new Set(nodes.filter(node => accepts(node, key, nodes)).map(node => node.id));
          for (const card of graph.querySelectorAll(".node")) {
            if (eligible.has(card.dataset.node)) card.classList.add("drop-ready");
          }
        });
        row.addEventListener("pointermove", event => {
          if (pressed?.row !== row) return;
          if (!drag) {
            // A short movement is still a click.
            if (Math.hypot(event.clientX - pressed.x, event.clientY - pressed.y) < 5) return;
            // An edit is landing. The drag starts once the row is ready again.
            if (row.disabled) return;
            starts.get(row)();
            document.body.classList.add("palette-dragging");
          }
          hover(at(event));
        });
        row.addEventListener("pointerup", event => {
          if (pressed?.row !== row) return;
          pressed = undefined;
          if (!drag) return;
          dragged = row;
          drop(at(event));
        });
        row.addEventListener("pointercancel", cancelDrag);
        row.addEventListener("lostpointercapture", () => {
          if (pressed?.row === row) pressed = undefined;
        });
        const line = document.createElement("div");
        line.className = "palette-line";
        line.append(row);
        if (canAdd && !context) {
          const center = document.createElement("button");
          center.className = "add-center";
          center.append(artwork("add"));
          center.title = "Add " + name + " at center";
          center.setAttribute("aria-label", center.title);
          center.disabled = pending;
          center.onclick = () => add(key, documentVersion);
          line.append(center);
        }
        if (op?.example) line.append(exampleButton(op, true));
        details.append(line);
      }
      fragment.append(details);
    }
    if (!fragment.childNodes.length) {
      const empty = document.createElement("div");
      empty.className = "palette-empty";
      empty.setAttribute("role", "status");
      empty.textContent = !context && filter === "effects" ? "No matching effects" : "No matching nodes";
      const reset = document.createElement("button");
      reset.textContent = "Clear search";
      reset.onclick = () => {
        search.value = "";
        update();
        search.focus();
      };
      empty.append(reset);
      fragment.append(empty);
    }
    list.replaceChildren(fragment);
    // The pressed row was just replaced. Follow the press to its new row, or
    // a refresh between pressing and moving would swallow the drag.
    if (pressed) {
      const item = pressed.row.dataset.item;
      const row = [...starts.keys()].find(next => next.dataset.item === item);
      if (row) hold(row);
      else pressed = undefined;
    }
    const suggestion = completion(search, matches[0]?.results[0].row[1]);
    hint.textContent = suggestion || (context ? "Choose a node to place here." : pending ? "Updating shader…"
      : filter === "effects" || (filter === "all" && selected?.builtin?.title === "Texel")
        ? "Drag onto Texel to wrap it, or onto empty canvas to place a draft."
        : selected?.floatOwner != null ? "Click to apply to the selection. Use + to place at center."
          : "Drag onto a matching input, wire or empty canvas, or click to add.");
  }

  function hold(row) {
    pressed.row = row;
    // Capture keeps the moves and the release on this row; synthetic or
    // already-released pointers cannot be captured and still work.
    try {
      row.setPointerCapture(pressed.pointer);
    } catch {}
  }

  function choices(item, id, state = getState()) {
    if (state.pending || state.incomplete || state.truncated || state.sourceWires || item.version !== state.documentVersion
        || item.epoch !== state.epoch || item.scope !== state.scope) return [];
    return inputChoices(item.source, state.sockets?.inputs.get(id));
  }

  function inputAt(event) {
    if (!drag.source) return;
    const el = event.target.closest(".react-flow__handle.target, [data-drop-input]");
    if (!el) return;
    const id = el.dataset.handleid || el.dataset.dropInput;
    const handle = el.matches(".target") ? el : el.previousElementSibling;
    const ports = handle?.matches(".target.connectable") ? choices(drag, id) : [];
    return { id, handle, ports };
  }

  function clearInput() {
    drag?.highlight?.classList.remove("input-drop-target");
    drag?.stageHighlight?.classList.remove("stage-drop-target");
    if (drag) drag.highlight = drag.stageHighlight = undefined;
  }

  function stageAt(event) {
    const el = document.elementsFromPoint(event.clientX, event.clientY)
      .find(item => item.matches?.(".stage-region[data-stage]"));
    if (el) return { element: el, stage: el.dataset.stage };
    const card = event.target.closest?.(".node[data-stage]");
    if (card) return { element: undefined, stage: card.dataset.stage };
  }

  function stageLabel(stage) {
    return stage === "vertex" ? "Vertex" : stage === "pixel" ? "Pixel" : undefined;
  }

  function endDrag() {
    document.body.classList.remove("palette-dragging");
    delete document.body.dataset.dropEffect;
    clearInput();
    for (const el of graph.querySelectorAll(".input-drop-ready")) el.classList.remove("input-drop-ready");
    if (drag?.wire) wireDrops.end();
    drag = undefined;
    ghost.remove();
    for (const card of graph.querySelectorAll(".drop-ready")) card.classList.remove("drop-ready");
  }

  function showGhost(event, text) {
    ghost.textContent = text;
    ghost.style.left = event.clientX + 10 + "px";
    ghost.style.top = event.clientY + 12 + "px";
    if (!ghost.isConnected) document.body.append(ghost);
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
    if (context && !panel.contains(event.target) && !document.querySelector("#node-example[open]")) show(false);
  });
  // Canceling keeps swallowing the click that the eventual release produces.
  function cancelDrag() {
    if (drag) dragged = pressed?.row;
    pressed = undefined;
    endDrag();
  }
  window.addEventListener("blur", cancelDrag);
  document.addEventListener("keydown", event => {
    if (event.key !== "Escape" || !drag) return;
    event.stopPropagation();
    cancelDrag();
    report("Placement canceled.", { kind: "info" });
  }, true);

  // A pointer-captured move reports the palette row as its target. Describe
  // what is under the pointer instead, in the shape the drop logic expects.
  function at(event) {
    const target = document.elementFromPoint(event.clientX, event.clientY);
    return {
      clientX: event.clientX,
      clientY: event.clientY,
      altKey: event.altKey,
      target: target && graph.contains(target) ? target : undefined,
      dataTransfer: { dropEffect: "none" },
    };
  }

  function hover(event) {
    if (!drag) return;
    if (!event.target) {
      // Back over the palette or outside the canvas: nothing to drop on.
      ghost.remove();
      clearInput();
      if (drag.wire) wireDrops.clear();
      document.body.dataset.dropEffect = "none";
      return;
    }
    hoverGraph(event);
    document.body.dataset.dropEffect = event.dataTransfer.dropEffect;
  }
  function hoverGraph(event) {
    const input = inputAt(event);
    if (drag.highlight !== input?.handle || !input?.ports.length) clearInput();
    if (input) {
      if (drag.wire) wireDrops.clear();
      event.dataTransfer.dropEffect = input.ports.length ? "copy" : "none";
      if (!input.ports.length) {
        const dstStage = input.handle?.closest?.(".node")?.dataset.stage;
        const srcStage = drag.source?.stage;
        if (srcStage === "pixel" && dstStage === "vertex") {
          return showGhost(event, "Reversed link · Pixel cannot feed Vertex");
        }
        return ghost.remove();
      }
      drag.highlight = input.handle;
      input.handle.classList.add("input-drop-target");
      const dstStage = stageLabel(input.handle.closest?.(".node")?.dataset.stage);
      const action = input.ports.length > 1 ? "Choose output · " : "Connect ";
      return showGhost(event, action + drag.name + " → " + input.handle.getAttribute("aria-label").split(" · ")[0]
        + (dstStage ? " · " + dstStage : ""));
    }
    const targetStage = stageAt(event);
    const op = operations.get(drag.key);
    const wrongStage = targetStage && op?.stage && op.stage !== "any" && op.stage !== targetStage.stage;
    const wire = drag.wire && wireDrops.move(event);
    const free = !wrongStage && (wire || onPane(event) && (canPlace(drag.key) || drag.key.startsWith("call:")));
    event.dataTransfer.dropEffect = !wrongStage && (event.target.closest(".drop-ready") || free) ? "copy" : "none";
    if (wrongStage) {
      return showGhost(event, drag.name + " requires the " + stageLabel(op.stage) + " stage");
    }
    if (free && !wire) {
      if (targetStage?.element) {
        drag.stageHighlight = targetStage.element;
        targetStage.element.classList.add("stage-drop-target");
      }
      const label = stageLabel(targetStage?.stage);
      showGhost(event, "+ " + drag.name + (label ? " · " + label : ""));
    } else ghost.remove();
  }
  function drop(event) {
    if (!drag) return;
    const { key, version, name } = drag;
    if (!event.target) {
      endDrag();
      return;
    }
    const input = inputAt(event);
    if (input) {
      const item = drag;
      endDrag();
      if (!input.ports.length) return report("That input does not accept " + name + ".", { kind: "warning" });
      connectInput(item, input.id, input.ports, port => choices(item, input.id).some(p => p.id === port.id));
      return;
    }
    const placeNormally = !drag.wire || wireDrops.finish(event) === "move";
    const targetStage = stageAt(event);
    const op = operations.get(key);
    endDrag();
    if (!placeNormally) return;
    if (targetStage && op?.stage && op.stage !== "any" && op.stage !== targetStage.stage) {
      return report(op.title + " requires the " + stageLabel(op.stage) + " stage.");
    }
    if (onPane(event) && key.startsWith("call:")) return use(key, undefined, version);
    if (onPane(event) && canPlace(key)) {
      place(key, point(event.clientX, event.clientY), version);
      return;
    }
    const id = !key.startsWith("parameter:") && event.target.closest(".node")?.dataset.node;
    if (id) return use(key, getState().nodes.find(node => node.id === id), version);
    report("Drop " + name + " on empty canvas, a matching input or a wire.", { kind: "warning" });
  }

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
  for (const item of filters) {
    item.onclick = () => {
      filter = item.dataset.filter;
      update();
      list.scrollTop = 0;
    };
  }
  for (const mode of ["expand", "collapse"]) {
    document.getElementById(mode + "-all").onclick = () => {
      search.value = "";
      for (const [name] of paletteGroups([], filter)) {
        if (mode === "collapse") closed.add(name);
        else closed.delete(name);
      }
      saved();
      update();
    };
  }
  document.getElementById("close-palette").onclick = () => show(false);
  search.addEventListener("input", () => {
    update();
    list.scrollTop = 0;
  });
  search.addEventListener("keydown", event => {
    if (event.isComposing || complete(event, search)) return;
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
      filter = "nodes";
      show(true);
    }
  });
  return {
    update,
    makeRoom() {
      if (!panel.hidden && !context && graph.clientWidth < 300) {
        show(false);
        return true;
      }
      return false;
    },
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

module.exports = { createPalette, accepts, configure, paletteGroups, selectionGlyph };
