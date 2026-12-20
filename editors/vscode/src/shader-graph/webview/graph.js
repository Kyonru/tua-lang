/* global acquireVsCodeApi */
"use strict";

const vscode = acquireVsCodeApi();
const graph = document.getElementById("graph");
const focusSelection = document.getElementById("focus-selection");
let canvasZoom = 1;
const { createCanvas } = require("./canvas.jsx");
const { projectFlow, canLink, inputPosition, placementHeight, freePosition, width: cardWidth, portY } = require("./projection");
const { draftMove } = require("../drafts");
const { operations, draftNode, draftHeight, wirePosition, trackRange, resolvePin } = require("./cards");
const { endpoints, compatible, createMenu } = require("./connections");
const menu = createMenu();
let sockets;
// Whether the graph already shows that an edit is on its way.
let waiting = false;
let marked;
const markButton = document.createElement("button");
markButton.id = "marked-output";
markButton.hidden = true;
markButton.onclick = clearMark;
document.getElementById("viewport").append(markButton);

function clearMark() {
  marked = undefined;
  markButton.hidden = true;
}

function markOutput(output) {
  if (sockets.outputs.get(output.owner + ":" + output.port.id) !== output || pending) return;
  marked = { owner: output.owner, port: output.port.id, from: output.node.id,
    version: controls.documentVersion, epoch: controls.epoch };
  markButton.textContent = output.name + " → Choose an input · Esc ×";
  markButton.title = "Cancel connection from " + output.name;
  markButton.hidden = false;
  report("Output marked. Choose a matching input or press Escape to cancel.");
}

window.addEventListener("keydown", event => {
  if (marked && event.key === "Escape") clearMark();
}, true);
const inspector = document.getElementById("inspector");
const { drawInspector, make, sourceWires } = require("./inspector");
// The toolbar keeps the compact node count and progress. Every other message
// is a toast at the bottom of the canvas, so reporting never moves the layout.
const status = document.getElementById("status");
const toast = require("./toast").createToast({
  toast: document.getElementById("toast"),
  text: document.getElementById("toast-text"),
  close: document.getElementById("toast-close"),
});
// report(text) shows a toast; report(text, true) updates the toolbar count.
// Pass { kind, sticky } to name the message kind or keep an ongoing state open.
function report(text, options = false) {
  if (options === true) {
    status.textContent = text;
    return;
  }
  toast.show(text, options || {});
}
const preview = document.getElementById("preview");
const controls = { foldedStages: new Set(), operations, expandedInputs: new Set(), documentVersion: -1, nodes: [], drafts: [], layout: { collapsed: [], positions: {} } };
const { previewId, previewInput, tapSource, previewPorts, previewEdges } = require("./code-preview");
const { usesOf, showUses } = require("./reroutes");
const { routeKeys } = require("../decorations");
const { askLabel } = require("./decoration-label");
let draftFrames = [];
function editFrame(previous, next, version) {
  if (pending || controls.documentVersion !== version) return;
  if (!(next || previous).members.some(key => key.startsWith("draft-"))) {
    send("frame", { previous, next });
    return;
  }
  if (previous && !draftFrames.includes(previous)) return;
  draftFrames = draftFrames.filter(frame => frame !== previous);
  if (next) draftFrames.push(next);
  render();
}

const { neighbor } = require("./trace");
const { wireType } = require("./value-types");
const { operationDrop } = require("./palette-inputs");
const { wireDrop } = require("./wire-drop");
const { wireFeedback } = require("./wire-feedback");
let code;
let previewSequence = 0;
let displayedEdges = new Map();
let selected;
let selection = new Set();
let selectionRevision = 0;
let selectedEdge;
const { tools, modified } = require("./selection");

function setSelection(ids) {
  if (selectedEdge) {
    send("selectionChanged", { selection: ++selectionRevision });
    selectedEdge = undefined;
    graph.querySelector(".picked-wire")?.classList.remove("picked-wire");
  }
  if (!selectionRevision || ids.length !== selection.size || ids.some(id => !selection.has(id))) {
    send("selectionChanged", { selection: ++selectionRevision });
  }
  selection = new Set(ids);
  document.getElementById("selection-count").textContent = selection.size > 1 ? selection.size + " selected" : "";
}

function choose(ids, focus = true) {
  setSelection(ids);
  const node = visible.find(item => item.id === ids.at(-1));
  if (node) select(node, focus, true);
  else {
    selected = draft = undefined;
    canvas.select(undefined, false);
    renderInspector();
    palette.update();
    graph.focus();
  }
}

function click(node, event) {
  // Ctrl/Cmd+Shift-click pins a card in the Preview tab, like Node Wrangler.
  if (event.shiftKey && (event.ctrlKey || event.metaKey)) {
    const target = previewTarget(node);
    if (target) {
      select(node);
      previewPanel.pin(target);
      openPreviewTab();
      return report("Pinned " + target.label + " in Preview");
    }
  }
  if (!modified(event)) return select(node);
  const ids = new Set(selection);
  if (!ids.delete(node.id)) ids.add(node.id);
  choose([...ids]);
}

function groupMove(ids, dx, dy, version = controls.documentVersion, epoch = controls.epoch) {
  if (!ids.length || pending || version !== controls.documentVersion || epoch !== controls.epoch) return;
  send("moveGroup", { ids, dx: Math.round(dx), dy: Math.round(dy), epoch });
}
let draft;
let visible = [];
let entries = [];
let restoredView;
let pending = false;
let scopeKey;
let applied;
const scope = document.getElementById("scope");
function revealBinding(node) {
  if (!visible.includes(node)) {
    controls.syntax = false;
    document.getElementById("syntax").setAttribute("aria-pressed", "false");
    scopeKey = undefined;
    render(node.start);
  }
  select(node, false);
  canvas.select(node.id, false);
  requestAnimationFrame(() => canvas.center(node.id));
}

function followStageNode(index) {
  const site = controls.nodes[index];
  if (!site) return;
  const owner = site.socket?.owner ?? controls.nodes.findIndex(n => n.function && site.start >= n.start && site.start < n.end);
  const fn = controls.nodes[owner]?.function;
  const stage = fn?.name === "position" ? "vertex" : fn?.name === "effect" ? "pixel" : undefined;
  if (stage) controls.foldedStages.delete(stage);
  if (controls.scope != null && controls.scope !== owner) scopeKey = undefined;
  controls.syntax = false;
  document.getElementById("syntax").setAttribute("aria-pressed", "false");
  render(site.start);
  const target = entries.find(e => e.node.start <= site.start && site.start < e.node.end)?.node || site;
  if (visible.includes(target)) {
    select(target, false);
    canvas.select(target.id, false);
    requestAnimationFrame(() => canvas.center(target.id));
  }
}

function pickEdge(wire, element) {
  choose([]);
  selectedEdge = wire;
  send("selectionChanged", { selection: ++selectionRevision });
  element?.classList.add("picked-wire");
  if (wire.interpolated) {
    showInspector(true);
    parameters.show(false);
    renderInspector();
    canvas.refreshPreview();
    report("Stage wire selected · " + (wire.data?.varying || wire.label) + " · Inspect varying, follow endpoints or open Code Preview");
  } else {
    report(wire.data?.key ? "Wire selected · B bend · R reroute · F frame · Delete disconnect" : "Wire selected · F to frame · Delete to disconnect");
  }
}

// A folded stage hides the wire but not the varying. Keep inspecting it so
// either endpoint can still be followed.
function keepStageWire(wire) {
  const same = [...displayedEdges.values()].find(edge => edge.interpolated
    && edge.data?.varying === wire.data?.varying && edge.data?.read === wire.data?.read);
  if (same) return pickEdge(same, graph.querySelector('.react-flow__edge[data-id="' + CSS.escape(same.id) + '"]'));
  choose([]);
  selectedEdge = wire;
  showInspector(true);
  parameters.show(false);
  renderInspector();
  report("Stage wire " + (wire.data?.varying || wire.label) + " · stage folded · Follow reveals either endpoint");
}

// Keyboard and Controls path to a stage wire. Both stages must be visible to
// draw it, so unfold them first without changing any card position.
function selectStageWire(name, read) {
  if (pending) return;
  const find = () => [...displayedEdges.values()].find(edge => edge.interpolated && edge.data?.varying === name
    && (read == null || edge.data.read === read));
  if (!find() && (controls.foldedStages.size || controls.scope != null)) {
    controls.foldedStages.clear();
    if (controls.scope != null) openFunction(undefined);
    else render(undefined, false, undefined, true);
  }
  const wire = find();
  if (!wire) return report("Stage wire " + name + " is not drawn. Use its Controls actions instead.");
  graph.querySelector(".picked-wire")?.classList.remove("picked-wire");
  pickEdge(wire, graph.querySelector('.react-flow__edge[data-id="' + CSS.escape(wire.id) + '"]'));
  requestAnimationFrame(() => canvas.center(wire.target));
}

// Number fields drive the previews while they are edited.
const live = {
  tune: (ids, field) => previews.tune(ids, field),
  adjust: (id, value) => previews.adjust(id, value),
  settle: committed => previews.settle(committed),
};
const parameters = require("./controls").createControls(controls, send, report, revealBinding, node => {
  const point = canvas.beside(node.id) || canvas.point();
  if (point && !pending) send("place", { ...point, operation: "sampleTexture", epoch: controls.epoch,
    attach: { from: node.id, output: "out", input: "texture" } });
}, followStageNode, selectStageWire, live);
const { createSubgraphs, breadcrumbs } = require("./subgraphs");
const subgraphs = createSubgraphs(() => ({ ...controls, selection, selectionRevision, pending }), send, report);
const path = breadcrumbs(controls, (parent, call) => {
  const owner = controls.nodes.find(n => n.function && n.function.name === parent);
  scopeKey = owner?.key || owner?.id;
  selected = undefined;
  render(undefined, true);
  focusInstance(call);
});

function focusInstance(call) {
  if (!call || !visible.includes(call)) return;
  select(call);
  requestAnimationFrame(() => canvas.center(call.id));
}

const updatePresets = require("./preset-picker").createPresetPicker(send,
  () => ({ pending, selected, dirty: controls.dirty, nodes: controls.nodes, documentVersion: controls.documentVersion }),
  (key, version) => place(key, canvas.point(), version, true));
function beginWireMove({ node, title, canPosition }) {
  if (node.op) {
    const move = draftMove(controls.drafts, node, node.op, controls.documentVersion);
    if (!move) return wireDrops.beginLayout();
    wireDrops.begin({ ...node.op, movingId: node.id, revision: node.revision, blocked: move.blocked });
  } else if (node.socket?.moveInput != null) {
    wireDrops.begin({ movingId: node.id, authored: node.socket, title, canPosition });
  } else {
    wireDrops.beginLayout();
  }
}

// Whether canvas connections can change the source. Beside directives such as
// #define a name can mean different things, so those wires change in GLSL.
const rewirable = () => !pending && !controls.incomplete && !controls.truncated && !controls.sourceWires;

const wireDrops = wireDrop(graph, () => {
  if (rewirable() && sockets) {
    return { version: controls.documentVersion, epoch: controls.epoch, edges: displayedEdges, sockets };
  }
}, ({ source, edge, operation, input, x, y }) => {
  const point = canvas.point(x, y);
  if (!point) return;
  if (operation) {
    if (operation.authored) {
      send("moveWire", { id: input.node.id, from: operation.movingId, epoch: controls.epoch });
      return;
    }
    const move = operation.movingId && { from: operation.movingId, revision: operation.revision,
      output: operation.outputs[0].id, operation: operation.id };
    if (!input.node.op) {
      send("insertWire", { id: input.node.id, text: operation.id, epoch: controls.epoch, ...move });
    } else {
      const position = freePosition(canvas.items().filter(n => n.id !== operation.movingId), { x: point.x - cardWidth / 2, y: point.y - portY },
        cardWidth, draftHeight(operation));
      send("insertDraft", { target: input.node.id, input: input.port.id, operation: operation.id,
        epoch: controls.epoch, ...position, ...move });
    }
    return;
  }
  const pin = input?.node.op ? undefined : controls.nodes.find(n => n.id === edge.id);
  if (!pin && !input?.node.op) return;
  const height = code?.collapsed ? 72 : 204;
  const position = freePosition(canvas.items(), { x: point.x - 168, y: point.y - 53 }, 336, height);
  code = { position, collapsed: !!code?.collapsed };
  tapOutput(source, pin ? { pin } : { draft: edge.id });
}, wireFeedback(graph, id => entries.find(entry => entry.node.id === id)));

const palette = require("./palette").createPalette(graph,
  () => ({ ...controls, selected, pending, selection, subgraphs, sockets }), send, report,
  (x, y) => canvas.point(x, y), place, wireDrops, connectInput, () => parameters.addVertexStage());

function connectInput(item, id, ports, current) {
  function apply(port) {
    if (!current(port)) return report("The input changed. Drop again.");
    const input = sockets.inputs.get(id);
    const { source, epoch } = item;
    if (source.helper) return send("insertWire", { id, text: item.key, epoch });
    const op = source.node.op;
    if (!op) {
      connectSource({ ...source, port }, input);
      if (input.preview) render();
      return;
    }
    let position;
    if (input.node?.op || input.preview) {
      const items = canvas.items();
      const receiver = input.preview ? { position: code.position, data: {} } : items.find(n => n.id === input.node.id);
      if (!receiver) return;
      position = inputPosition(items, receiver, id, placementHeight(op, draftHeight(op)), op.outputs.length > 1);
    }
    const { type, ...args } = operationDrop(op, port, input, epoch, position);
    send(type, args);
  }
  if (ports.length === 1) apply(ports[0]);
  else menu.outputs(item.name, ports, apply);
}

function place(operation, position, version, centered = false) {
  if (!position || pending || version !== controls.documentVersion) return;
  if (position.boundary) {
    scopeKey = undefined;
    render(position.boundary.start);
    canvas.center(position.boundary.id);
    return;
  }
  if (operation.startsWith("parameter:")) {
    const id = operation.slice("parameter:".length);
    const node = controls.nodes.find(item => item.id === id);
    if (!node?.key) return report("The shader changed. Choose the parameter again.");
    // Project once with the declaration visible to measure its automatic
    // origin. Save only the offset, using the same layout as a card drag.
    const layout = { ...controls.layout, positions: { ...controls.layout.positions, [node.key]: { x: 0, y: 0 } } };
    const projected = projectFlow({ ...controls, layout, syntax: false });
    const card = projected.nodes.find(item => item.id === id);
    if (!card) return report("Choose a parameter in the current function.");
    const items = projected.nodes.filter(item => item !== card);
    items.push(...canvas.items().filter(item => item.type === "draft"));
    if (code) items.push({ position: code.position, width: 336, height: code.collapsed ? 72 : 204 });
    position = freePosition(items, position, cardWidth, card.height);
    const x = Math.round(position.x - card.position.x);
    const y = Math.round(position.y - card.position.y);
    if (Math.max(Math.abs(x), Math.abs(y)) > 2000) return report("Place the parameter closer to the graph.");
    controls.syntax = false;
    document.getElementById("syntax").setAttribute("aria-pressed", "false");
    send("layout", { id, documentVersion: version, x, y, placeParameter: true });
    return;
  }
  if (centered) {
    const items = canvas.items().slice();
    if (operation === "preview") position = freePosition(items, position, 336, 204);
    else {
      if (code) items.push({ position: code.position, width: 336, height: code.collapsed ? 72 : 204 });
      const op = operations.get(operation);
      if (op) position = freePosition(items, position, cardWidth, draftHeight(op));
    }
  }
  if (operation === "preview") return showCode(undefined, position);
  send("place", { operation, ...position });
}

function showCode(node, position) {
  if (pending) return;
  const center = canvas.point();
  if (!center) return;
  code = { pin: node, position: position || freePosition(canvas.items(), canvas.beside(node?.id) || center, 336, 204), collapsed: false };
  canvas.refreshPreview();
  requestAnimationFrame(() => {
    const rect = graph.querySelector(".code-card")?.getBoundingClientRect();
    const bounds = graph.getBoundingClientRect();
    if (rect && (rect.right > bounds.right || rect.bottom > bounds.bottom || rect.left < bounds.left || rect.top < bounds.top)) {
      canvas.center("code-preview");
    }
  });
}

function tapOutput(src, branch) {
  code.pin = undefined;
  code.tap = {
    draft: src.node.op ? src.node.id : undefined,
    pin: src.node.op ? undefined : src.node,
    branch, output: src.port.id, type: src.port.type, token: ++previewSequence,
  };
  canvas.refreshPreview();
}

function withPreview(model) {
  const tap = code?.tap;
  const { documentVersion, epoch, nodes } = controls;
  const blocked = pending || controls.incomplete || controls.truncated;
  const branch = tap?.branch;
  const edgeId = branch && (branch.draft || resolvePin(branch.pin, nodes)?.id);
  let source = !blocked && tapSource(tap, nodes, sockets);
  const edge = branch && displayedEdges.get(edgeId);
  const missing = branch && (!edge || edge.source !== source?.owner || (edge.sourceHandle || "out") !== tap.output);
  if (missing) source = undefined;

  previewPorts(sockets, !!code, source);
  if (!code) return model;
  if (source && (tap.version !== documentVersion || tap.epoch !== epoch)) {
    Object.assign(tap, { version: documentVersion, epoch, request: ++previewSequence, text: undefined, error: undefined });
    send("previewChain", { from: source.node.id, output: source.port.id, epoch, request: tap.request });
  }
  const target = tap ? source?.node : code.pin ? resolvePin(code.pin, nodes) : selected;
  const stageWire = !tap && !code.pin && selectedEdge?.interpolated ? selectedEdge : undefined;
  let stagePreview;
  if (stageWire && !blocked) {
    stagePreview = require("./varyings").stagePreview(controls, stageWire);
  }
  const width = 336;
  const height = code.collapsed ? 72 : stagePreview ? 286 : 204;
  const card = {
    id: previewId, type: "code", position: code.position, width, height,
    measured: { width, height }, draggable: true, zIndex: 20,
    handles: [
      { id: previewInput, type: "target", position: "left", x: -7, y: 46, width: 14, height: 14 },
      { id: "out", type: "source", position: "right", x: width - 7, y: 46, width: 14, height: 14 },
    ],
    data: {
      category: "Source", target, pinned: !!code.pin, collapsed: code.collapsed, documentVersion, stagePreview,
      canFrame: !blocked && !!target && (tap ? !tap.error : model.nodes.some(node => node.id === target.id)),
      connected: !!tap, port: source?.port, blocked, input: previewInput, id: previewId,
      waiting: pending || (source && !tap.text && !tap.error),
      error: tap && (!source ? "Output unavailable. Reconnect a value." : tap.error),
      text: tap ? source && tap.text : target?.range ? controls.sourceText.slice(target.start, target.end) : "",
      actions: {
        frame: () => canvas.frameBranch(true),
        portMenu, disconnect, valid: validConnection,
        // A stage wire preview copies its three source statements together.
        send: (type, node) => type === "copySnippet" && tap
          ? send("copyChain", { request: tap.request, documentVersion })
          : send(type, { id: node?.id, stageIds: node?.stageIds, documentVersion }),
        pin() {
          if (tap) return disconnect(previewInput);
          code.pin = code.pin ? undefined : target;
          canvas.refreshPreview();
        },
        collapse() { code.collapsed = !code.collapsed; canvas.refreshPreview(); },
        close() { code = undefined; menu.close(); render(); },
      },
    },
  };
  return { ...model, nodes: [...model.nodes, card], edges: previewEdges(model.edges, source, model.nodes, edgeId) };
}

function openFunction(index, call) {
  path.enter(call);
  const node = controls.nodes[index];
  if (call && node) previews.openCall(call.id, node.id, controls.nodes[controls.scope]?.id);
  scopeKey = node?.function ? node.key || node.id : undefined;
  selected = undefined;
  render(undefined, true);
}

scope.onchange = () => openFunction(scope.value === "" ? undefined : Number(scope.value));

function updateScope(reveal) {
  const options = [new Option("Subgraphs", "")];
  controls.scope = undefined;
  controls.nodes.forEach((node, index) => {
    if (!node.function) return;
    options.push(new Option(node.function.name + "  ·  L" + (node.range.start.line + 1), String(index)));
    if ((node.key || node.id) === scopeKey && (reveal == null || (reveal >= node.start && reveal < node.end))) {
      controls.scope = index;
    }
  });
  if (controls.scope == null) scopeKey = undefined;
  else options[0].text = "← All GLSL";
  scope.replaceChildren(...options);
  scope.value = String(controls.scope ?? "");
  path.render();
  scope.title = controls.scope == null ? "Focus a function" : "Viewing " + controls.nodes[controls.scope].function.name;
}

function showApplied() {
  if (!applied || applied.documentVersion > controls.documentVersion) return;
  const change = applied;
  applied = undefined;
  if (pending || change.documentVersion !== controls.documentVersion) return;
  if (change.type === "wireApplied") {
    if (change.connectionEnd == null) return;
    const recipient = entries.find(e => !e.node.op && e.ports?.some(p => p.input.end === change.connectionEnd));
    if (recipient) {
      // A consumed draft now has a real GLSL producer. Follow the exact
      // receiving operand from the acknowledged edit, never a label match.
      if (code?.tap && change.preview === code.tap.token) {
        const input = recipient.ports.find(p => p.input.end === change.connectionEnd);
        const edge = displayedEdges.get(input.id);
        const producer = edge ? sockets.outputs.get(edge.source + ":" + (edge.sourceHandle || "out"))
          : tapSource({ pin: input.input, output: "out", type: code.tap.type }, controls.nodes, sockets);
        if (producer && producer.port.type === code.tap.type) tapOutput(producer);
      }
      const inserted = change.inserting && recipient.ports.find(p => p.input.end === change.connectionEnd)?.input;
      const focus = inserted && visible.includes(inserted) ? inserted : recipient.node;
      select(focus, false);
      canvas.select(focus.id, false);
    }
    return;
  }
  if (change.binding) {
    const node = controls.nodes.find(n => n.uniform?.name === change.binding);
    if (node) revealBinding(node);
    return;
  }
  palette.resetSearch();
  if (change.subgraph) {
    const { kind, name, caller } = change.subgraph;
    const index = controls.nodes.findIndex(n => n.function?.name === name);
    if (index < 0) return;
    if (kind === "interface" || kind === "custom") return openFunction(index);
    const owner = controls.nodes.find(n => n.function && n.function.name === caller);
    const call = controls.nodes.findLast(n => n.callee === index && (!owner || n.start > owner.start && n.end < owner.end));
    openFunction(undefined);
    focusInstance(call);
    return;
  }
  if (change.functionName) {
    const index = controls.nodes.findIndex(node => node.function?.name === change.functionName);
    if (index >= 0) openFunction(index);
    return;
  }
  const inserted = visible.find(n => n.start === change.start && (n.floatOwner != null || n.callee != null))
    || visible.find(n => n.start === change.start && n.kind === "local_declaration")
    || visible.find(n => n.start === change.start + 1 && n.floatOwner != null);
  if (inserted) {
    select(inserted);
    requestAnimationFrame(() => canvas.center(inserted.id));
  }
}

function send(type, extra = {}) {
  vscode.postMessage({ type, id: selected?.id, documentVersion: controls.documentVersion, ...extra });
}

function labelFor(node) {
  return node.kind === "ERROR" ? "Source block" : node.kind.replaceAll("_", " ");
}

let previousHop;
function select(node, focus = true, keep = false) {
  if (!node || !visible.includes(node)) return;
  if (!keep) setSelection([node.id]);
  if (selected !== node) {
    draft = undefined;
    previousHop = undefined;
  }
  if (focus === true && (node.diagnostics || node.issues?.length || node.macroInvocation)) showInspector(true);
  selected = node;
  previewPanel.follow(previewTarget(node));
  palette.update();
  if (focus) canvas.select(node.id, focus !== "inline");
  renderInspector();
  if (!pending && draft === undefined && !node.operation) send("select");
}

function keyboard(event, node, index) {
  const isolated = canvas.isolated();
  const choices = isolated ? isolated.nodes.map(n => n.data.node).filter(Boolean) : visible;
  if (isolated) index = choices.indexOf(node);
  let target;
  switch (event.key) {
    case "ArrowUp": target = choices[index - 1]; break;
    case "ArrowDown": target = choices[index + 1]; break;
    case "ArrowRight":
    case "ArrowLeft": {
      const right = event.key === "ArrowRight";
      if (controls.syntax && !isolated) {
        target = right ? visible.find(item => item.id === entries[index].parentId)
          : entries.find(child => child.parentId === node.id)?.node;
      } else {
        const id = neighbor(isolated?.edges || [...displayedEdges.values()], node.id, right, canvas.activeWire(), previousHop);
        target = visible.find(item => item.id === id);
      }
      break;
    }
    case "Home": target = choices[0]; break;
    case "End": target = choices.at(-1); break;
    default: return;
  }
  event.preventDefault();
  if (target) {
    if (event.shiftKey) choose([...selection].filter(id => id !== target.id).concat(target.id));
    else select(target);
    previousHop = node.id;
    // Name the destination stage whenever keyboard navigation crosses it.
    const stageOf = item => entries.find(entry => entry.node === item)?.stage;
    const to = stageOf(target);
    if (to && to !== stageOf(node)) report((to === "vertex" ? "Vertex" : "Pixel") + " stage · " + target.label);
  }
}

// Rendered previews. Cards get a placeholder; the controller draws into it.
const previews = require("./preview/controller").createPreviews({ document, graph, send,
  switchedOff: id => entries.find(entry => entry.node.id === id)?.off });

const { switchedOff } = require("./preview/conditions");

// The Preview tab follows the selection or a pinned card.
const previewPanel = require("./preview/panel").createPreviewPanel({
  document, previews, send,
  lineOf: id => {
    const node = controls.nodes?.find(item => item.id === id);
    return node && node.range.start.line + 1;
  },
  defined: () => render(),
  body: document.getElementById("preview-body"),
  tab: document.getElementById("preview-tab"),
  jump(target) {
    const node = target.id ? visible.find(item => item.id === target.id) : visible.find(item => entries.find(e => e.node === item)?.boundary === "pixel");
    if (!node) return report("That card is not visible in this view.");
    select(node);
    requestAnimationFrame(() => canvas.center(node.id));
  },
});
function previewTarget(node) {
  const entry = node && entries.find(item => item.node === node);
  if (!entry || !previews.previewable(node, entry)) return undefined;
  const label = entry.title || entry.resultLabel || node.label;
  if (entry.boundary === "vertex") return { final: "vertex", id: node.id, label: "Vertex Position" };
  return entry.boundary === "pixel" ? { final: true, id: node.id, label: "Pixel Color" } : { id: node.id, label };
}
function openPreviewTab() {
  showInspector(true);
  parameters.show(false);
  document.getElementById("inspector-body").hidden = true;
  document.getElementById("inspect-tab").setAttribute("aria-pressed", "false");
  previewPanel.show(true);
}
document.getElementById("preview-tab").onclick = openPreviewTab;
document.addEventListener("tua-side-panel", () => {
  if (previewPanel.visible) previewPanel.show(false);
});

// Pixel Color previews by default; other cards opt in. Layout-only state.
function markPreviews(items) {
  const chosen = controls.layout.previews || {};
  const ids = new Set();
  const members = require("./preview/members").effectMembers(controls.nodes || []);
  for (const entry of items) {
    const node = entry.node;
    if (!node || entry.node.op || !previews.previewable(node, entry, members.has(node.id))) {
      entry.preview = undefined;
      continue;
    }
    const final = entry.boundary === "vertex" ? "vertex" : entry.boundary === "pixel";
    const on = chosen[node.key] ?? final === true;
    entry.preview = { on, final };
    if (on && !final) ids.add(node.id);
  }
  return ids;
}

function render(reveal, changingScope = false, placed, keepPanels = false) {
  const oldFocus = document.hasFocus() && document.activeElement.matches(".node");
  const oldKey = selected?.key;
  const oldId = selected?.id;
  const oldKind = selected?.kind;
  const previousScope = controls.scope;
  updateScope(reveal);
  if (changingScope || previousScope !== controls.scope) {
    clearMark();
    canvas.endIsolation(false);
    canvas.forgetView();
  }
  // A draft or preview can be the first use of an otherwise hidden parameter.
  // Reveal it only while connected, without creating a layout entry.
  const drafts = controls.drafts.map(card => draftNode(card, 0, controls.documentVersion));
  const receivers = new Map();
  for (const draft of drafts) {
    for (const link of Object.values(draft.data.node.links)) {
      if (link.documentVersion === controls.documentVersion) receivers.set(link.from, draft);
    }
  }
  const pin = code?.tap?.pin && resolvePin(code.tap.pin, controls.nodes);
  if (pin) receivers.set(pin.id, { position: code.position, data: {} });
  const projection = projectFlow({ ...controls, receivers, draftNodes: drafts, reveal });
  for (const card of drafts) {
    card.data.index = projection.nodes.length;
    projection.nodes.push(card);
  }
  draftFrames = draftFrames.filter(frame => frame.members.every(key =>
    !key.startsWith("draft-") || controls.drafts.some(d => d.id === key)));
  projection.frames = [...(controls.layout.frames || []), ...draftFrames];
  entries = projection.nodes.map(item => item.data);
  sockets = endpoints(entries, controls.nodes, controls.documentVersion, controls.syntax ? undefined : controls.stageLink);
  if (marked && (marked.version !== controls.documentVersion || marked.epoch !== controls.epoch
      || sockets.outputs.get(marked.owner + ":" + marked.port)?.node.id !== marked.from)) clearMark();
  const shown = new Set(projection.nodes.map(n => n.id));
  // Draft links keep their authored initializer ID even when Locals is folded.
  const sources = new Map();
  if (controls.drafts.length) {
    for (const entry of entries) {
      sources.set(entry.node.id, { entry });
      if (entry.outputSource) sources.set(entry.outputSource.id, { entry });
      if (!entry.expanded && entry.aliases) {
        for (const alias of entry.aliases) sources.set(alias.value.id, { entry, channel: alias.channel });
      }
    }
  }
  for (const card of controls.drafts) {
    for (const [input, link] of Object.entries(card.links)) {
      if (link.documentVersion != null && link.documentVersion !== controls.documentVersion) continue;
      const { entry: source, channel } = sources.get(link.from) || {};
      if (!source) continue;
      const handle = card.id + ":" + input;
      projection.edges.push({ id: handle, source: source.node.id, target: card.id, targetHandle: handle,
        sourceHandle: source.node.op || source.outputs ? channel || link.output : undefined, className: "expression" });
    }
  }
  displayedEdges = new Map();
  const keys = routeKeys(projection.nodes, projection.edges, controls.nodes);
  for (const edge of projection.edges) {
    const key = !edge.interpolated && keys.get(edge.id);
    if (key) {
      const route = controls.layout.routes?.[key];
      const version = controls.documentVersion;
      edge.data = { key, route, version };
      if (route) {
        edge.type = route.label ? "folded" : "routed";
        if (route.label) {
          edge.data.producer = sockets.outputs.get(edge.source + ":" + (edge.sourceHandle || "out"))?.name || "output";
          edge.data.jump = side => jumpWire(edge, side === "producer" ? edge.target : edge.source);
          edge.data.menu = () => routeMenu(edge);
        }
        if (focusBend === key) {
          edge.data.focusBend = true;
          focusBend = undefined;
        }
        edge.data.destination = sockets.inputs.get(edge.targetHandle)?.name || "input";
        edge.data.edit = next => editRoute(edge, next);
      }
    }
    const type = wireType(edge, sockets);
    if (type) edge.domAttributes = { "data-glsl": type };
    displayedEdges.set(edge.id, edge);
  }
  visible = entries.map(item => item.node);
  if (!pending && !controls.incomplete && !controls.truncated) {
    status.dataset.sourceNodes = String(controls.nodes.length);
    report(visible.length + " nodes", true);
  }
  const containing = reveal === undefined ? [] : entries.filter(entry => {
    const range = entry.declaration || entry.node;
    return range.start <= reveal && reveal < range.end
      || !entry.expanded && entry.aliases?.some(({ node }) => node.start <= reveal && reveal < node.end);
  }).map(entry => entry.node);
  containing.sort((a, b) => (a.end - a.start) - (b.end - b.start));
  const target = (placed && visible.find(node => node.id === placed)) || containing[0] || (oldKey && visible.find(node => node.key === oldKey))
    || visible.find(node => node.id === oldId && node.kind === oldKind)
    || visible.find(node => node.wire?.name)
    || visible.find(node => node.kind === "identifier" && node.floatOwner != null)
    || visible.find(node => node.numeric && node.expressionInput) || visible[0];
  if (selected?.id !== target?.id) draft = undefined;
  const keep = !changingScope && !placed && reveal == null && selection.size > 1
    && [...selection].every(id => shown.has(id));
  if (!keep) setSelection(target ? [target.id] : []);
  selected = target;
  focusSelection.hidden = !target || canvasZoom >= 0.7;
  const off = switchedOff(controls.sourceText, previewPanel.defines);
  for (const entry of entries) {
    const { start, end } = entry.node;
    entry.off = entry.node.op ? undefined : off.find(part => part.start <= start && end <= part.end)?.reason;
  }
  const previewIds = markPreviews(entries);
  canvas.update(projection, controls.documentVersion, !controls.incomplete && !pending && !controls.sourceWires, restoredView,
    target, !placed && (oldFocus && oldKind !== "draft" || reveal !== undefined));
  if (!controls.incomplete && !controls.truncated) previews.sync(controls.documentVersion, previewIds);
  else if (controls.incomplete) previews.incomplete();
  previewPanel.layout(controls.layout?.testSets);
  previewPanel.source(controls.sourceText);
  restoredView = undefined;
  finder.refresh();
  if (target) {
    select(target, false, true);
    if (placed) {
      // Opening the Inspector can shrink the palette and move the canvas.
      // Keep the newly placed card at the pointer in screen coordinates.
      if (!keepPanels) canvas.preserveOrigin(() => {
        showInspector(true);
        palette.makeRoom();
      });
      requestAnimationFrame(() => graph.querySelector('[data-node="' + CSS.escape(placed) + '"]')?.focus({ preventScroll: true }));
    }
    if (changingScope) requestAnimationFrame(() => requestAnimationFrame(() => {
      if (selected !== target) return;
      if (controls.scope != null || projection.stages?.length) canvas.fit();
      else canvas.center(target.id, false);
    }));
  }
  else {
    selected = undefined;
    palette.update();
    renderInspector();
  }
}

function renderInspector() {
  const ends = selectedEdge?.interpolated && require("./varyings").stageWireEnds(controls, selectedEdge);
  previews.setWire(ends ? [ends.write, ends.read] : []);
  if (selectedEdge?.interpolated) {
    const body = document.getElementById("inspector-body");
    const section = require("./varyings").stageWireSection(selectedEdge, controls, {
      send: (type, extra) => send(type, { documentVersion: controls.documentVersion, ...extra }),
      manage: (kind, row, extra) => parameters.manageVarying(kind, row, extra),
      follow: followStageNode,
      previewWire: () => showCode(undefined),
    });
    if (section) {
      body.dataset.node = "stage-wire:" + (selectedEdge.data?.varying || selectedEdge.label);
      body.replaceChildren(section);
      previews.schedule();
      return;
    }
  }
  const entry = entries.find(item => item.node === selected);
  const documentVersion = controls.documentVersion;
  drawInspector(entry, controls, draft, pending, {
    send: (type, extra) => send(type, { id: entry.node.id, documentVersion, ...extra }),
    preview: () => showCode(entry.node),
    change: (type, extra) => changeDraft(type, entry.node, extra, documentVersion),
    parameters, report, labelFor, sockets, portMenu, subgraphs, transfers, live,
  });
}

function changeDraft(type, node, extra = {}, version = controls.documentVersion) {
  if (!pending && version === controls.documentVersion) send(type, { from: node.id, revision: node.revision, ...extra });
}

function validConnection(from, id, version, epoch, output) {
  if (!rewirable() || controls.documentVersion !== version
      || (epoch !== undefined && epoch !== controls.epoch)) return false;
  return compatible(sockets.outputs.get(from + ":" + (output || "out")), sockets.inputs.get(id));
}

function connect(from, id, output, bridge) {
  const target = sockets.inputs.get(id);
  if (!target || pending) return;
  const src = sockets.outputs.get(from + ":" + (output || "out"));
  if (src) connectSource(src, target, bridge);
}

function connectSource(src, target, bridge) {
  clearMark();
  const id = target.id;
  if (target.preview) return tapOutput(src);
  if (!bridge && src.vertexValue && target.pixelInput && compatible(src, target)) {
    return parameters.passValue({ expression: src.vertexValue, id, type: target.type }, true);
  }
  const args = { from: src.node.id, output: src.port.id, epoch: controls.epoch,
    preview: src.preview ? code.tap.token : undefined };
  if (target.node.op) {
    send("wireDraft", { ...args, target: target.node.id, input: target.port.id });
    return;
  }
  const scalar = !bridge && !src.node.op && args.output === "out" && canLink(src.node, target.node, src.sourceIndex);
  send(scalar ? "link" : "chain", { id, ...args, bridge });
}

function disconnect(id) {
  if (id === previewInput) {
    if (code) code.tap = undefined;
    setSelection([...selection]);
    render();
    return;
  }
  const input = sockets.inputs.get(id);
  if (input?.node.op) {
    if (input.node.links[input.port.id]) changeDraft("unwireDraft", input.node, { input: input.port.id });
    else report("This draft input is already disconnected.");
  } else if (controls.nodes.some(n => n.id === id)) {
    send("disconnect", { id, epoch: controls.epoch, selection: selectionRevision });
  } else report("This connection represents source structure. Edit its GLSL instead.");
}

function createFromWire(owner, id, anchor, version, epoch) {
  if (controls.documentVersion !== version || controls.epoch !== epoch) return;
  const source = sockets.outputs.get(owner + ":" + id);
  if (!source) return;
  const title = "Add node from " + source.name + (source.port.label ? " · " + source.port.type : "");
  portMenu(owner, "output", id, title, anchor);
}

function transfers(output) {
  const { documentVersion, epoch } = controls;
  return require("./consumer-transfer").batches(output, sockets, controls.nodes).map(batch => ({
    title: (batch.draft ? "Transfer draft consumers" : "Transfer consumers") + " (" + batch.inputs.length + ")…",
    show() {
      clearMark();
      menu.transfer(batch, (type, data) => send(type, { ...data, documentVersion, epoch }));
    },
  }));
}

function portMenu(owner, direction, id, title, anchor) {
  if (controls.sourceWires) return report(sourceWires(controls.sourceWires));
  if (!rewirable()) return;
  const { documentVersion, epoch } = controls;
  if (marked && direction === "input") {
    const { owner, port, version, epoch } = marked;
    if (!validConnection(owner, id, version, epoch, port)) {
      const src = sockets.outputs.get(owner + ":" + (port || "out"));
      const dst = sockets.inputs.get(id);
      report(src?.stage === "pixel" && dst?.stage === "vertex"
        ? "Reversed link · Pixel outputs cannot feed the Vertex stage."
        : "That input cannot accept the marked output. Choose another input or press Escape.");
      return;
    }
    return connect(owner, id, port);
  }
  const drop = anchor && canvas.point(anchor.x, anchor.y);
  menu.choose({
    mark: markOutput, transfers,
    owner, direction, id, title, anchor, index: sockets, nodes: controls.nodes, connect,
    disconnect: () => disconnect(id),
    insert(op, port, input, output) {
      if (pending || controls.documentVersion !== documentVersion || controls.epoch !== epoch) return;
      if (output) {
        const current = sockets.outputs.get(owner + ":" + id);
        if (current?.node.id !== output.node.id || current.port.id !== output.port.id) return;
      }
      const items = canvas.items();
      const receiver = input && items.find(item => item.id === owner);
      const height = placementHeight(op, draftHeight(op));
      let point;
      if (anchor || output) {
        const origin = anchor ? drop : canvas.beside(owner) || canvas.point();
        if (!origin) return;
        const occupied = items.slice();
        if (code) occupied.push({ position: code.position, width: 336, height: code.collapsed ? 72 : 204 });
        const bounds = graph.getBoundingClientRect();
        const top = canvas.point(bounds.left + 8, bounds.top + 8);
        const bottom = canvas.point(bounds.right - 8, bounds.bottom - 8);
        point = wirePosition(occupied, origin, op, port, top, bottom);
      } else if (receiver) {
        point = inputPosition(items, receiver, id, height, op.outputs.length > 1);
      } else {
        point = canvas.beside(owner) || canvas.point();
      }
      if (!point) return;
      if (receiver) canvas.showPair(receiver, point, height);
      send("place", { ...point, operation: op.id, epoch, documentVersion, keepPanels: !!anchor,
        attach: output ? { from: output.node.id, output: output.port.id, input: port.id }
          : input.node.op ? { target: input.node.id, input: input.port.id, output: port.id } : undefined });
    },
    helper: name => send("insert", { id, text: "call:" + name }),
  });
}

const canvas = createCanvas(graph, {
  select, choose, click, keyboard, labelFor, openFunction, groupMove, editFrame,
  foldStage(stage) {
    if (pending) return;
    const wire = selectedEdge?.interpolated ? selectedEdge : undefined;
    const folded = controls.foldedStages;
    if (folded.has(stage)) folded.delete(stage);
    else folded.add(stage);
    clearMark();
    canvas.endIsolation(false);
    render();
    if (wire) keepStageWire(wire);
  },
  selected: id => selection.has(id),
  selectedWire: () => selectedEdge, bend,
  pan: () => modes.pan(),
  withPreview, wireDrops, beginWireMove, preview: showCode, changeDraft, live,
  togglePreview(node, on) {
    if (!pending) send("layout", { id: node.id, documentVersion: controls.documentVersion, preview: on });
  },
  previewMounted: () => previews.schedule(),
  toggleLocals(node) {
    const key = node.key || node.id;
    if (!controls.expandedInputs.delete(key)) controls.expandedInputs.add(key);
    select(node, false);
    render();
  },
  report,
  movePreview(position) { if (code) code.position = position; },
  inspect(node, note = false) {
    select(node, "inline");
    showInspector(true);
    focusInspector(note);
  },
  values(node, values, version) {
    if ((!pending || parameters.edits.pending) && version === controls.documentVersion) {
      parameters.edits.set(node, values);
    }
  },
  color(node, color, version) {
    if ((!pending || parameters.edits.pending) && version === controls.documentVersion) {
      parameters.edits.setColor(node, color);
      return true;
    }
    return false;
  },
  renameResult(id, text, version) {
    if (!pending && version === controls.documentVersion) send("renameResult", { id, text });
    else report("The shader changed. Rename the current result.");
  },
  replace(id, text, version) {
    if ((!pending || parameters.edits.pending) && version === controls.documentVersion) {
      parameters.edits.replace(id, text);
    } else report("The shader changed. Check the field before editing again.");
  },
  unlink(id, version) {
    if (!pending && version === controls.documentVersion) disconnect(id);
  },
  source: node => send("source", { id: node.id }),
  valid: validConnection,
  epoch: () => controls.epoch,
  portMenu, disconnect, createFromWire,
  edge: pickEdge,
  connect(from, id, version, epoch, output) {
    if (validConnection(from, id, version, epoch, output)) connect(from, id, output);
  },
  move(id, version, x, y) {
    if (pending || version !== controls.documentVersion) return;
    const clamp = value => Math.max(-2000, Math.min(2000, Math.round(value)));
    send("layout", { id, documentVersion: version, x: clamp(x), y: clamp(y) });
  },
  zoom(value) {
    canvasZoom = value;
    graph.classList.toggle("overview", value < 0.45);
    focusSelection.hidden = value >= 0.7 || !selected;
    document.getElementById("zoom-reset").textContent = Math.round(value * 100) + "%";
  },
  remember({ x, y, zoom }) {
    if (controls.scope != null || finder.active()) return;
    // React Flow calls this on move end. Persist before the tab can close.
    send("view", { zoom, left: x, top: y });
  },
});

let focusBend;
function editRoute(wire, next) {
  const data = wire?.data;
  if (!data?.key || wire.type === "preview" || pending || data.version !== controls.documentVersion ||
      displayedEdges.get(wire.id)?.data?.key !== data.key) {
    report("Select a single wire with stable endpoints.");
    return;
  }
  send("route", { key: data.key, previous: data.route, next });
}

function bend(wire, point) {
  if (wire?.interpolated) return;
  if (wire?.data?.route?.label) return restoreWire(wire);
  if (wire?.data?.route?.bend) return editRoute(wire, null);
  if (!point && wire) {
    const path = graph.querySelector('.react-flow__edge[data-id="' + CSS.escape(wire.id) + '"] .react-flow__edge-path');
    if (path) {
      const { x, y } = path.getPointAtLength(path.getTotalLength() / 2);
      point = { x, y };
    }
  }
  if (!point) return report("Select a wire or step to one connection with [ or ].");
  focusBend = wire?.data?.key;
  editRoute(wire, { bend: { x: Math.round(point.x), y: Math.round(point.y) } });
}

function jumpWire(wire, id) {
  if (pending || displayedEdges.get(wire.id) !== wire) return report("This connection changed. Select it again.");
  canvas.jumpWire(id, wire);
}

function restoreWire(wire) {
  const { bend } = wire.data.route;
  editRoute(wire, bend ? { bend } : null);
}

function labelWire(wire) {
  if (!wire?.data?.key || wire.type === "preview") return report("Select a wire with stable endpoints or step to one with [ or ].");
  const route = wire.data.route;
  askLabel(route?.label ? "Rename reroute" : "Reroute label", route?.label || "Signal",
    label => editRoute(wire, { ...route, label }));
}

function routeMenu(wire) {
  const { producer, route } = wire.data;
  const cards = new Map(canvas.items().map(card => [card.id, card.data]));
  const uses = usesOf(wire, [...displayedEdges.values()]).map(edge => {
    const target = cards.get(edge.target);
    const name = sockets.inputs.get(edge.targetHandle)?.name || target.title || target.node.label;
    return { name, jump: () => jumpWire(edge, edge.target) };
  });
  showUses(route.label, { name: producer, jump: () => jumpWire(wire, wire.source) }, uses,
    () => restoreWire(wire), () => labelWire(wire));
}

function command(key) {
  if (key === "reroute") {
    const wire = selectedEdge || canvas.routeWire();
    if (wire?.data?.route?.label) restoreWire(wire);
    else labelWire(wire);
    return true;
  }
  if (key === "bend") {
    bend(selectedEdge || canvas.routeWire());
    return true;
  }
  if (key === "frame" && !pending) {
    const members = canvas.items().filter(n => selection.has(n.id))
      .map(n => n.type === "draft" ? n.id : n.data.canPosition && n.data.node.key).sort();
    if (!members.length || !members.every(Boolean) || members.length > 512) {
      report("Select up to 512 cards with stable positions to frame.");
      return true;
    }
    const existing = [...(controls.layout.frames || []), ...draftFrames].find(f =>
      f.members.length === members.length && members.every((key, i) => f.members[i] === key));
    const version = controls.documentVersion;
    askLabel(existing ? "Rename frame" : "Frame label", existing?.label || "Group", label =>
      editFrame(existing, { extraX: 0, extraY: 0, ...existing, members, label }, version));
    return true;
  }
  if (["arrange", "align-x", "align-y", "space-x", "space-y"].includes(key) && !pending) {
    try {
      const deltas = require("./arrange").arrange(canvas.items(), [...displayedEdges.values()], selection, key);
      if (deltas.some(d => d.dx || d.dy)) {
        send("moveGroup", { ids: deltas.map(d => d.id), deltas, epoch: controls.epoch });
      } else report("Selection is already arranged.");
    } catch (error) {
      report(error.message);
    }
    return true;
  }
  if (key === "extract" && !pending) {
    subgraphs.open("extract", selected);
    return true;
  }
  // Show or hide previews on the selected cards, or on every card in view.
  const previewAction = /^(show|hide)(-all)?-previews$/.exec(key);
  if (previewAction && !pending) {
    const all = !!previewAction[2];
    const ids = entries.filter(entry => entry.preview && entry.node?.key
      && (all || selection.has(entry.node.id))).map(entry => entry.node.id);
    if (!ids.length) report("No previewable cards " + (all ? "in this view." : "selected."));
    else send("setPreviews", { documentVersion: controls.documentVersion, ids: ids.slice(0, 512), on: previewAction[1] === "show" });
    return true;
  }
  const type = { c: "copy", v: "paste", d: "duplicate", x: "cut", delete: "remove", backspace: "remove" }[key];
  if (!type || pending) return false;
  if (selectedEdge && type === "remove") {
    if (selectedEdge.interpolated) {
      const row = (controls.varyings || []).find(v => v.name === (selectedEdge.data?.varying || selectedEdge.label));
      const readNode = selectedEdge.data?.read != null && controls.nodes[selectedEdge.data.read];
      if (row && readNode) parameters.manageVarying("replaceRead", row, { read: readNode.id });
      else if (row && !row.reads.length) parameters.manageVarying("remove", row);
      return true;
    }
    disconnect(selectedEdge.targetHandle);
    return true;
  }
  const items = canvas.items().filter(n => selection.has(n.id)).map(n => ({ id: n.id, ...n.position }));
  send(type, { items, selection: selectionRevision, epoch: controls.epoch, center: canvas.point(), scope: controls.scope });
  return true;
}

const finder = require("./find-graph").createFinder(canvas, () => ({
  entries, nodes: controls.nodes, sourceText: controls.sourceText, pending,
  version: controls.documentVersion, scope: controls.nodes[controls.scope]?.function?.name,
}), card => {
  if (pending || !visible.includes(card.node)) return;
  select(card.node, "inline");
  canvas.focusSelection();
}, card => {
  if (!pending && visible.includes(card.node)) send("source", { id: card.source?.id || card.id });
});

const modes = tools(graph, canvas, () => selection, choose, groupMove, command);
const actionsMenu = document.getElementById("selection-actions");
document.getElementById("edit-selection").onclick = () => {
  const wire = selectedEdge || canvas.routeWire();
  const bendAction = actionsMenu.querySelector('[data-key="bend"]');
  const foldAction = actionsMenu.querySelector('[data-key="reroute"]');
  foldAction.hidden = !wire?.data?.key || wire.type === "preview";
  foldAction.textContent = wire?.data?.route?.label ? "Show continuous wire (R)" : "Fold wire… (R)";
  bendAction.hidden = foldAction.hidden || !!wire?.data?.route?.label;
  bendAction.textContent = wire?.data?.route?.bend ? "Remove bend (B)" : "Add bend (B)";
  actionsMenu.querySelector(".arrange-selection").hidden = selection.size < 2;
  for (const action of ["show-previews", "hide-previews"]) actionsMenu.querySelector('[data-key="' + action + '"]').hidden = !selection.size;
  actionsMenu.hidden = !actionsMenu.hidden;
  if (!actionsMenu.hidden) actionsMenu.querySelector("button").focus();
};
actionsMenu.onclick = event => {
  const key = event.target.closest("button")?.dataset.key;
  if (key) {
    actionsMenu.hidden = true;
    graph.focus();
    command(key);
  }
};
document.addEventListener("mousedown", event => {
  if (!event.target.closest("#graph-tools")) actionsMenu.hidden = true;
});
actionsMenu.onkeydown = event => {
  if (event.key === "Escape") {
    actionsMenu.hidden = true;
    document.getElementById("edit-selection").focus();
  }
};

function focusInspector(note = false) {
  parameters.show(false);
  // The panel also holds the hidden Controls and Preview fields.
  const body = document.getElementById("inspector-body");
  const target = note ? body.querySelector(".inspect-notes textarea")
    : body.querySelector("textarea:not(.detail-field), input:not(.detail-field)") || body.querySelector("button");
  const group = target?.closest("details");
  if (group) group.open = true;
  target?.focus();
}

function showInspector(show) {
  inspector.hidden = !show;
  document.getElementById("details").setAttribute("aria-pressed", String(show));
}
document.getElementById("details").onclick = () => showInspector(inspector.hidden);
document.getElementById("close-inspector").onclick = () => {
  showInspector(false);
  document.getElementById("details").focus();
};
document.getElementById("syntax").onclick = event => {
  controls.syntax = !controls.syntax;
  event.currentTarget.setAttribute("aria-pressed", String(controls.syntax));
  render(selected?.start);
};
document.getElementById("open-text").onclick = () => send("openText");
const clearDialog = document.getElementById("clear-confirm");
const clearButton = document.getElementById("clear-shader");
clearButton.onclick = () => {
  if (pending) return;
  const documentVersion = controls.documentVersion;
  clearDialog.returnValue = "cancel";
  clearDialog.onclose = () => {
    if (clearDialog.returnValue === "clear" && !pending && documentVersion === controls.documentVersion) {
      send("clear", { documentVersion });
    }
  };
  clearDialog.showModal();
};
document.getElementById("zoom-out").onclick = canvas.zoomOut;
document.getElementById("zoom-in").onclick = canvas.zoomIn;
document.getElementById("zoom-reset").onclick = canvas.reset;
document.getElementById("fit").onclick = canvas.fit;
focusSelection.onclick = () => {
  // Wait for React Flow's resize observer before centering in the wider pane.
  if (palette.makeRoom()) requestAnimationFrame(() => requestAnimationFrame(canvas.focusSelection));
  else canvas.focusSelection();
};
// Show a proposed edit in the review dialog. Returns whether it is current.
function review(data, title, question, action, ...content) {
  if (pending || data.documentVersion !== controls.documentVersion) return false;
  preview.dataset.token = data.token;
  preview.querySelector("h2").textContent = title;
  preview.querySelector("p").textContent = question;
  preview.querySelector('button[value="apply"]').textContent = action;
  document.getElementById("patch").replaceChildren(...content);
  if (!preview.open) {
    preview.returnValue = "cancel";
    preview.showModal();
  }
  return true;
}
// A native close event is queued and can arrive after another preview
// has opened. Resolve only the explicit action on the current dialog.
preview.addEventListener("submit", event => {
  send(event.submitter?.value === "apply" ? "confirmMacro" : "cancelMacro", { token: preview.dataset.token });
});
preview.addEventListener("cancel", () => send("cancelMacro", { token: preview.dataset.token }));

window.addEventListener("message", ({ data }) => {
  switch (data.type) {
    case "catalog":
      require("../presets").configurePresets(data.templates || []);
      require("./palette").configure(data.operations);
      break;
    case "stagePreview":
      updatePresets(data);
      break;
    case "removalPreview":
      if (!pending && controls.documentVersion === data.documentVersion && data.epoch === controls.epoch) {
        menu.removal(data, token => send("confirmRemoval", { token, documentVersion: data.documentVersion }),
          token => send("cancelRemoval", { token }));
      }
      break;
    case "bridgePreview":
      if (!pending && controls.documentVersion === data.documentVersion) {
        menu.preview(data, token => send("confirmBridge", { token, documentVersion: data.documentVersion }));
      }
      break;
    case "snapshot": {
      const stale = data.documentVersion !== controls.documentVersion && document.activeElement.matches(".scalar");
      const sameSource = data.documentVersion === controls.documentVersion;
      Object.assign(controls, data);
      require("./values").derive(controls);
      parameters.refresh();
      clearButton.disabled = !data.sourceText;
      if (code?.pin && !data.incomplete && !resolvePin(code.pin, data.nodes)) code.pin = { lost: true };
      pending = waiting = false;
      updatePresets();
      if (!sameSource) draft = undefined;
      render(data.reveal, false, data.placedParameter);
      const site = require("./varyings").varyingAt(controls, data.reveal);
      if (site) {
        showInspector(true);
        parameters.revealVarying(site);
      }
      showApplied();
      if (!data.incomplete && !data.truncated && toast.sticky()) toast.hide();
      if (data.incomplete) {
        report("Incomplete GLSL", true);
        report("Incomplete GLSL. Edit a source block to recover.", { kind: "warning", sticky: true });
      } else if (data.truncated) {
        report("Partial graph", true);
        report("Showing part of this large shader.", { kind: "warning", sticky: true });
      } else if (parameters.edits.conflict) report(parameters.edits.conflict);
      else if (stale) report("The shader changed. The active field was refreshed.");
      break;
    }
    case "previewSends":
      previewPanel.sends(data);
      break;
    case "previewImages":
      previewPanel.images(data);
      break;
    case "probe":
      previews.receive(data);
      break;
    case "chainText":
      if (!pending && code?.tap?.request === data.request) {
        code.tap.text = data.text;
        code.tap.error = data.error;
        canvas.refreshPreview();
      }
      break;
    case "drafts":
      if (controls.epoch !== data.epoch) wireDrops.end();
      menu.close();
      controls.epoch = data.epoch;
      controls.drafts = data.drafts;
      if (!pending) {
        render(undefined, false, data.previewOutput ? undefined : data.focus, data.keepPanels);
        if (data.previewOutput && code) {
          const output = sockets.outputs.get(data.focus + ":" + data.previewOutput);
          if (output) tapOutput(output);
        }
        if (data.selection) choose(data.selection, true);
      }
      break;
    case "wireApplied":
    case "paletteApplied":
      applied = data;
      showApplied();
      break;
    case "textures":
    case "parameterPreview":
      parameters.receive(data);
      break;
    case "subgraphPreview":
      subgraphs.receive(data);
      break;
    case "pending": {
      // Typing sends one of these for each character. With nothing selected
      // since the last one, the cards and panels already show the wait.
      const shown = waiting && !selected && !selection.size;
      waiting = true;
      clearMark();
      canvas.endIsolation(false);
      subgraphs.cancel();
      path.track(data.edits);
      parameters.pending();
      modes.cancel();
      wireDrops.end();
      setSelection([]);
      menu.close();
      pending = true;
      finder.refresh();
      clearButton.disabled = true;
      if (clearDialog.open) clearDialog.close("cancel");
      if (code) {
        code.pin = trackRange(code.pin, data.edits);
        if (code.tap) code.tap.pin = trackRange(code.tap.pin, data.edits);
        if (code.tap?.branch?.pin) code.tap.branch.pin = trackRange(code.tap.branch.pin, data.edits);
      }
      if (preview.open) { preview.returnValue = "cancel"; preview.close(); }
      if (shown) break;
      canvas.select(undefined, false);
      updatePresets();
      palette.update();
      report("Updating shader…", true);
      renderInspector();
      break;
    }
    case "selection":
      if (data.id === selected?.id && data.documentVersion === controls.documentVersion && !pending) {
        const active = inspector.contains(document.activeElement);
        if (!active || draft === undefined) {
          const returnFocus = active && document.activeElement.closest("#inspector-body")
            && !document.activeElement.closest(".inspect-notes, .inspect-rename");
          draft = { original: data.text, text: data.text };
          renderInspector();
          // A field that survived the redraw keeps its focus.
          if (returnFocus && !inspector.contains(document.activeElement)) focusInspector();
        }
      }
      break;
    case "view":
      palette.restore(data.closed);
      if (data.view) {
        restoredView = data.view;
      }
      break;
    case "macroPreview":
      review(data, "Inline Macro Here", "Replace this invocation with its preprocessed tokens?", "Inline",
        make("h3", "Invocation"), make("pre", data.oldText), make("h3", "Expansion"), make("pre", data.newText));
      break;
    case "portablePreview": {
      // Compile the result before the author decides.
      const outcome = make("p", "Checking the result…");
      outcome.setAttribute("role", "status");
      const changes = data.changes.flatMap(change => [make("h3", "Line " + change.line),
        make("pre", "− " + change.before.trim() + "\n+ " + change.after.trim())]);
      if (!review(data, "Fix for Mobile and Web", "Write out the whole-number conversions that desktop LÖVE makes by itself. The desktop result stays the same.",
        "Apply", outcome, ...changes)) break;
      previews.check(data.check).then(problem => {
        outcome.textContent = problem === "" ? "Checked: the result follows the GLSL rules for mobile and web."
          : problem === undefined ? "This editor could not check the result."
            : "Still won't compile on mobile or web after this, " + problem;
      });
      break;
    }
    case "status":
      if (data.presetError) updatePresets(data);
      subgraphs.receive(data);
      parameters.receive(data);
      report(data.text, { kind: data.kind });
      break;
  }
});
send("ready");
