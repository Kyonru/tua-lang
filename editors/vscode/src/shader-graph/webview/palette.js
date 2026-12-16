"use strict";

const { paletteSource, inputChoices } = require("./palette-inputs");
const { operationType } = require("./value-types");
const { parameterRows } = require("./shader-parameters");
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
  ["Interpolation", [["mix", "Mix"], ["step", "Step"], ["smoothstep", "Smoothstep"]]],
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

// Search by LÖVE terminology even when the GLSL parameter is renamed.
const stageNames = {
  sDFBoolean: "signed distance union intersection subtract difference cutout",
  sDFSoftBoolean: "signed distance smooth union intersection subtract difference blend",
  sDFLine: "signed distance vertical band",
  sDFCircle: "signed distance disk",
  sDFRect: "signed distance box rounded corners",
  sDFPolygon: "signed distance regular sides",
  sDFSample: "signed distance coverage fill threshold",
  sDFSampleStrip: "signed distance stroke outline band",
  pixelPoint: "single dot",
  pixelPointGrid: "dotted lattice spacing",
  pixelRay: "infinite line direction",
  pixelRays: "parallel stripe spacing",
  pixelLine: "segment endpoints",
  pixelLines: "parallel segments",
  pixelCircle: "ring outline",
  pixelPolygon: "outline sides rotation",
  halftoneMono: "print screen dots monochrome circle smooth square",
  halftoneColor: "print screen RGB dots circle smooth square",
  patternZigZag: "triangle stripe chevron",
  patternSineWaves: "sin stripe undulate",
  patternRoundWaves: "arc stripe scallop",
  patternDots: "polka stagger grid",
  patternSpiral: "coil radial bands",
  patternWhirl: "pinwheel twist radial",
  simpleNoise: "hash grain",
  gradientNoise: "smooth value lattice",
  fBMNoise: "fractal brownian motion octaves",
  truchetTiles: "square triangle hexagon arc scroll",
  ripple: "sine distortion",
  voronoiCells: "cellular distance",
  checkerboard: "checker grid",
  randomIntegerRange: "seed discrete min max",
  randomCircle: "disk perimeter seed",
  randomSphere: "ball surface seed",
  randomRotation: "unit quaternion seed",
  randomColor: "RGB HSV hue saturation value seed",
  reflectionSymmetry: "mirror glide fold",
  rotationSymmetry: "radial kaleidoscope sectors",
  tilingSymmetry: "square hexagon triangle herringbone grid cells",
  quaternionFromEuler: "orientation degrees pitch yaw roll",
  quaternionFromAngleAxis: "rotation degrees",
  quaternionFromToRotation: "align directions",
  quaternionMultiply: "compose rotations",
  quaternionSlerp: "spherical interpolation shortest path",
  complexConjugate: "imaginary negate",
  complexReciprocal: "inverse",
  complexExp: "exponential",
  complexLog: "logarithm phase",
  complexPower: "exponent polar warp",
  spriteTextureSample: "clamp alpha image",
  billboardUV: "tilt perspective pivot mask depth",
  parallaxUV: "height view offset",
  fakeDepthShade: "lighting normal derivatives rim",
  atlasSliceUV: "spritesheet grid frame",
  stackedSpriteSample: "sprite sheet atlas layers",
  opacity2D: "fade alpha",
  fresnel2D: "edge radial mask",
  outline2D: "border stroke thickness",
  waterNoiseUV: "texture noise scroll",
  waterDisplaceV2: "texture noise distortion",
  waveDistort: "animated ripple",
  hitFlash: "damage blink",
  chromaticAberration: "RGB split fringe",
  tilingOffset: "repeat pan scroll",
  rotateUV: "rotation radians pivot",
  twirlUV: "swirl vortex",
  polarCoordinates: "radius angle",
  zoomUV: "scale magnify",
  flipUV: "mirror horizontal vertical",
  compositeAlpha: "Porter Duff over in out atop xor alpha",
  effectMix: "opacity mask",
  alphaMask: "threshold transparency",
  lumaMask: "luminance brightness",
  colorKeyMask: "chroma key tolerance",
  paletteSwap: "replace remap recolor",
  maskCombine: "multiply add min max subtract",
  blendModes: "normal multiply screen overlay add difference",
  colorRamp: "gradient midpoint",
  labColorConvert: "linear RGB CIELAB LCH perceptual D65",
  labComplementary: "opposite perceptual",
  labSplitScheme: "triad degrees harmony LCH",
  labDualScheme: "tetrad degrees harmony LCH",
  desaturate: "gray grey grayscale luminance",
  hueShift: "rotate turns tint",
  gammaCorrect: "power exponent",
  sprite: "MainTex texture image",
  textureCoords: "UV texture_coords VaryingTexCoord",
  screenCoords: "love_PixelCoord screen_coords pixel coordinates",
  vertexColor: "VaryingColor tint color",
  vertexPosition: "VertexPosition",
  transformMatrix: "transform_projection",
  screenSize: "resolution width height dimensions viewport",
};

function canPlace(key) {
  return placeable.has(key) || key.startsWith("parameter:");
}

function matchesItem(query, name, key, title, info) {
  const op = operations.get(key);
  const terms = info?.parameter ? [name, title, info.owner, info.type] : [name, title, key, stageNames[key], op?.love?.symbol, op?.love?.alias];
  if (key.startsWith("sample:")) terms.push(...op.inputs.map(p => p.label + " " + p.default));
  if (op?.category === "LÖVE Inputs") terms.push("love", op.stage, "automatic");
  const haystack = terms.join(" ").toLowerCase();
  return query.split(/\s+/).every(word => haystack.includes(word));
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

function createPalette(graph, getState, send, report, point, place, wireDrops, connectInput) {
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
  let filter = "all";
  let drag;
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
      const wire = fn.wireType && { id, wireType: fn.wireType, helperIndex: index };
      return [[id, fn.name, "ƒ", wire]];
    });
    const groups = paletteGroups(helpers, context ? "nodes" : filter, parameterRows(nodes, scope));
    for (const item of filters) item.setAttribute("aria-pressed", String(item.dataset.filter === filter));
    const prompt = !context && filter === "effects" ? "Search effects" : "Search nodes";
    search.placeholder = prompt + "…";
    search.setAttribute("aria-label", prompt);
    const fragment = document.createDocumentFragment();
    for (const [name, rows] of groups) {
      const results = rows.filter(([key, title, , info]) => (!context || canPlace(key))
        && matchesItem(query, name, key, title, info));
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
      const count = document.createElement("span");
      count.textContent = String(results.length);
      summary.append(artwork("chevron"), name, count);
      details.dataset.category = name;
      details.append(summary);
      for (const [key, name, icon, info] of results) {
        const row = document.createElement("button");
        row.dataset.item = key;
        const label = document.createElement("span");
        label.textContent = name;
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
        row.draggable = !pending;
        row.disabled = pending;
        row.addEventListener("click", () => canAdd && !targeted
          ? add(key, documentVersion) : use(key, selected, documentVersion));
        row.addEventListener("dragstart", event => {
          const state = getState();
          const source = paletteSource(key, info, op, nodes);
          drag = { key, version: documentVersion, epoch: state.epoch, scope, name, source, wire: key === "preview" || !!wireType };
          if (source && state.sockets) {
            for (const el of graph.querySelectorAll(".target.connectable")) {
              if (choices(drag, el.dataset.handleid, state).length) el.classList.add("input-drop-ready");
            }
          }
          if (drag.wire) wireDrops.begin(info || op, name);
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
          center.append(artwork("add"));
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
    hint.textContent = context ? "Choose a node to place here." : pending ? "Updating shader…"
      : filter === "effects" || (filter === "all" && selected?.builtin?.title === "Texel")
        ? "Drop on Texel to wrap it, or on empty canvas to place a draft."
        : selected?.floatOwner != null ? "Click to apply to the selection. Use + to place at center."
          : "Drop on a matching input, wire or empty canvas.";
  }

  function choices(item, id, state = getState()) {
    if (state.pending || state.incomplete || state.truncated || item.version !== state.documentVersion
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
    if (drag) drag.highlight = undefined;
  }

  function endDrag() {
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
    if (context && !panel.contains(event.target)) show(false);
  });
  window.addEventListener("blur", endDrag);
  graph.addEventListener("dragleave", event => {
    if (!graph.contains(event.relatedTarget)) {
      ghost.remove();
      clearInput();
      if (drag?.wire) wireDrops.clear();
    }
  });

  // Chromium can deliver only dragenter on the first frame over a
  // different SVG stroke. Retarget the hint and the drop together.
  graph.addEventListener("dragenter", hover);
  graph.addEventListener("dragover", hover);
  function hover(event) {
    if (!drag) return;
    event.preventDefault();
    const input = inputAt(event);
    if (drag.highlight !== input?.handle || !input?.ports.length) clearInput();
    if (input) {
      if (drag.wire) wireDrops.clear();
      event.dataTransfer.dropEffect = input.ports.length ? "copy" : "none";
      if (!input.ports.length) return ghost.remove();
      drag.highlight = input.handle;
      input.handle.classList.add("input-drop-target");
      const action = input.ports.length > 1 ? "Choose output · " : "Connect ";
      return showGhost(event, action + drag.name + " → " + input.handle.getAttribute("aria-label").split(" · ")[0]);
    }
    const wire = drag.wire && wireDrops.move(event);
    const free = wire || onPane(event) && (canPlace(drag.key) || drag.key.startsWith("call:"));
    event.dataTransfer.dropEffect = event.target.closest(".drop-ready") || free ? "copy" : "none";
    if (free && !wire) showGhost(event, "+ " + drag.name);
    else ghost.remove();
  }
  graph.addEventListener("drop", event => {
    if (!drag) return;
    event.preventDefault();
    const { key, version } = drag;
    const valid = event.dataTransfer.getData("text/x-tua-shader-node") === key;
    const input = inputAt(event);
    if (input) {
      const item = drag;
      endDrag();
      if (valid && input.ports.length) {
        connectInput(item, input.id, input.ports, port => choices(item, input.id).some(p => p.id === port.id));
      }
      return;
    }
    const placeNormally = valid && (!drag.wire || wireDrops.finish(event) === "move");
    endDrag();
    if (!placeNormally) return;
    if (onPane(event) && key.startsWith("call:")) return use(key, undefined, version);
    if (onPane(event) && canPlace(key)) {
      place(key, point(event.clientX, event.clientY), version);
      return;
    }
    if (key.startsWith("parameter:")) return;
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
      filter = "all";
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
