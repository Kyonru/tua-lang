/* global acquireVsCodeApi */
"use strict";

const vscode = acquireVsCodeApi();
const graph = document.getElementById("graph");
const { createCanvas } = require("./canvas.jsx");
const { projectFlow, canLink } = require("./projection");
const { draftNode, trackRange, resolvePin } = require("./cards");
const { endpoints, compatible, createMenu } = require("./connections");
const menu = createMenu();
let sockets;
const inspector = document.getElementById("inspector");
const status = document.getElementById("status");
const preview = document.getElementById("preview");
const controls = { documentVersion: -1, nodes: [], drafts: [], layout: { collapsed: [], positions: {} } };
let code;
let selected;
let draft;
let visible = [];
let entries = [];
let viewTimer;
let restoredView;
let pending = false;
let scopeKey;
let applied;
const scope = document.getElementById("scope");
const updatePresets = require("./preset-picker").createPresetPicker(send, () => ({ pending, selected, documentVersion: controls.documentVersion }));
const palette = require("./palette").createPalette(graph,
  () => ({ ...controls, selected, pending }), send, text => { status.textContent = text; },
  (x, y) => canvas.point(x, y), place);

function place(operation, position, version) {
  if (!position || pending || version !== controls.documentVersion) return;
  if (position.boundary) {
    scopeKey = undefined;
    render(position.boundary.start);
    canvas.center(position.boundary.id);
    return;
  }
  if (operation === "preview") return showCode(undefined, position);
  send("place", { operation, ...position });
}

function showCode(node, position) {
  if (pending) return;
  const center = canvas.point();
  if (!center) return;
  code = { pin: node, position: position || canvas.beside(node?.id) || center, collapsed: false };
  canvas.refreshPreview();
  requestAnimationFrame(() => {
    const rect = graph.querySelector(".code-card")?.getBoundingClientRect();
    const bounds = graph.getBoundingClientRect();
    if (rect && (rect.right > bounds.right || rect.bottom > bounds.bottom || rect.left < bounds.left || rect.top < bounds.top)) {
      canvas.center("code-preview");
    }
  });
}

function codeCard() {
  if (!code) return;
  const target = code.pin ? resolvePin(code.pin, controls.nodes) : selected;
  const width = 336;
  const height = code.collapsed ? 42 : 176;
  const documentVersion = controls.documentVersion;
  return {
    id: "code-preview", type: "code", position: code.position, width, height,
    measured: { width, height }, draggable: true, zIndex: 20,
    data: {
      category: "Source", target, pinned: !!code.pin, collapsed: code.collapsed, waiting: pending,
      text: target?.range ? controls.sourceText.slice(target.start, target.end) : "",
      actions: {
        send: (type, node) => send(type, { id: node?.id, documentVersion }),
        pin() { code.pin = code.pin ? undefined : target; canvas.refreshPreview(); },
        collapse() { code.collapsed = !code.collapsed; canvas.refreshPreview(); },
        close() { code = undefined; canvas.refreshPreview(); },
      },
    },
  };
}

function openFunction(index) {
  const node = controls.nodes[index];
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
  scope.title = controls.scope == null ? "Focus a function" : "Viewing " + controls.nodes[controls.scope].function.name;
}

function showApplied() {
  if (!applied || applied.documentVersion > controls.documentVersion) return;
  const change = applied;
  applied = undefined;
  if (pending || change.documentVersion !== controls.documentVersion) return;
  palette.resetSearch();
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

function make(tag, text) {
  const element = document.createElement(tag);
  if (text !== undefined) element.textContent = text;
  return element;
}

function button(label, listener, primary = false) {
  const element = make("button", label);
  element.addEventListener("click", listener);
  if (primary) element.className = "primary";
  return element;
}

function send(type, extra = {}) {
  vscode.postMessage({ type, id: selected?.id, documentVersion: controls.documentVersion, ...extra });
}

function labelFor(node) {
  return node.kind === "ERROR" ? "Source block" : node.kind.replaceAll("_", " ");
}

function select(node, focus = true) {
  if (!node || !visible.includes(node)) return;
  if (selected !== node) draft = undefined;
  if (focus === true && (node.diagnostics || node.macroInvocation)) showInspector(true);
  selected = node;
  palette.update();
  if (focus) canvas.select(node.id, focus !== "inline");
  renderInspector();
  if (!pending && draft === undefined && !node.operation) send("select");
}

function keyboard(event, node, index) {
  let target;
  switch (event.key) {
    case "ArrowUp": target = visible[index - 1]; break;
    case "ArrowDown": target = visible[index + 1]; break;
    case "ArrowRight": target = visible.find(item => item.id === entries[index].parentId); break;
    case "ArrowLeft": target = entries.find(child => child.parentId === node.id)?.node; break;
    case "Home": target = visible[0]; break;
    case "End": target = visible.at(-1); break;
    default: return;
  }
  event.preventDefault();
  if (target) select(target);
}

function attachDiagnostics() {
  for (const node of controls.nodes) delete node.diagnostics;
  for (const diagnostic of controls.diagnostics) {
    const lineNodes = controls.nodes.filter(node => node.range.start.line === diagnostic.line);
    const named = lineNodes.filter(node => node.kind === "identifier" &&
      diagnostic.text.match(/[a-z_][a-z_0-9]*/gi)?.includes(node.label));
    const statements = lineNodes.filter(node => node.kind.endsWith("_statement") || node.kind === "declaration");
    const matching = controls.nodes.filter(node => node.start <= diagnostic.start && node.end >= diagnostic.end);
    const uniform = !controls.syntax && matching.find(item => item.uniform);
    const node = uniform || named[0] || statements[0] || matching.at(-1) || lineNodes[0];
    if (node) (node.diagnostics ||= []).push(diagnostic.text);
  }
}

function render(reveal, changingScope = false, placed) {
  const oldFocus = document.hasFocus() && document.activeElement.matches(".node");
  const oldKey = selected?.key;
  const oldId = selected?.id;
  const oldKind = selected?.kind;
  attachDiagnostics();
  updateScope(reveal);
  const projection = projectFlow(controls);
  for (const card of controls.drafts) projection.nodes.push(draftNode(card, projection.nodes.length, controls.documentVersion));
  entries = projection.nodes.map(item => item.data);
  sockets = endpoints(entries);
  const shown = new Set(projection.nodes.map(n => n.id));
  for (const card of controls.drafts) {
    for (const [input, link] of Object.entries(card.links)) {
      if (!shown.has(link.from) || (link.documentVersion != null && link.documentVersion !== controls.documentVersion)) continue;
      const handle = card.id + ":" + input;
      const source = entries.find(entry => entry.node.id === link.from);
      projection.edges.push({ id: handle, source: link.from, target: card.id, targetHandle: handle,
        sourceHandle: source.node.op || source.outputs ? link.output : undefined, className: "expression" });
    }
  }
  visible = entries.map(item => item.node);
  if (!pending && !controls.incomplete && !controls.truncated) {
    status.textContent = (controls.scope == null ? controls.nodes.length : visible.length) + " nodes";
  }
  const containing = reveal === undefined ? [] : visible.filter(node => node.start <= reveal && reveal < node.end);
  containing.sort((a, b) => (a.end - a.start) - (b.end - b.start));
  const target = (placed && visible.find(node => node.id === placed)) || containing[0] || (oldKey && visible.find(node => node.key === oldKey))
    || visible.find(node => node.id === oldId && node.kind === oldKind)
    || visible.find(node => node.wire?.name)
    || visible.find(node => node.kind === "identifier" && node.floatOwner != null)
    || visible.find(node => node.numeric && node.expressionInput) || visible[0];
  selected = target;
  canvas.update(projection, controls.documentVersion, !controls.incomplete && !pending, restoredView,
    target, !placed && (oldFocus || reveal !== undefined));
  restoredView = undefined;
  if (target) {
    select(target, false);
    if (placed) {
      showInspector(true);
      requestAnimationFrame(() => graph.querySelector('[data-node="' + CSS.escape(placed) + '"]')?.focus({ preventScroll: true }));
    }
    if (changingScope) requestAnimationFrame(() => requestAnimationFrame(() => {
      if (controls.scope != null) canvas.fit();
      else canvas.center(target.id);
    }));
  }
  else {
    selected = undefined;
    palette.update();
    inspector.replaceChildren(make("p", "This shader has no syntax to show."));
  }
}

function renderInspector() {
  if (!selected) return;
  if (selected.operation) {
    const card = selected;
    inspector.replaceChildren(make("h2", card.label + " · Draft"),
      make("p", "Drag between matching ports or click a socket for connections. Connect to an authored input to write GLSL."),
      make("p", card.op.outputs.map(p => p.label + " · " + p.type).join(", ")),
      make("p", "Unconnected drafts disappear when the document closes."),
      button("Discard draft", () => changeDraft("discard", card)));
    return;
  }
  const nodes = [make("h2", labelFor(selected))];
  if (!selected.editable || pending || draft === undefined) nodes.push(make("pre", selected.label));
  nodes.push(button("Open Source", () => send("source")));
  nodes.push(button("Preview Code", () => showCode(selected)));
  if (selected.diagnostics?.length) {
    const list = make("ul");
    list.setAttribute("aria-label", "Validator diagnostics");
    for (const message of selected.diagnostics) list.append(make("li", message));
    nodes.push(list);
  }
  if (selected.editable && !pending && draft !== undefined) {
    const field = make(selected.numeric ? "input" : "textarea");
    field.value = draft;
    field.setAttribute("aria-label", selected.numeric ? "GLSL numeric literal" : "GLSL source block");
    field.addEventListener("input", () => { draft = field.value; });
    const save = button("Apply Source Edit", () => send("replace", { text: field.value }), true);
    field.addEventListener("keydown", event => {
      if (event.key === "Enter" && (selected.numeric || event.ctrlKey || event.metaKey)) {
        event.preventDefault();
        save.click();
      }
    });
    nodes.push(field, save);
  }
  if (!pending && !controls.incomplete && selected.numeric && selected.expressionInput) {
    const choices = make("select");
    choices.setAttribute("aria-label", "Numeric input source");
    for (const node of controls.nodes.filter(node => node.numeric && node.id !== selected.id)) {
      const option = make("option", node.label + " · line " + (node.range.start.line + 1));
      option.value = node.id;
      choices.append(option);
    }
    if (choices.length) nodes.push(choices, button("Reconnect Input", () => send("reconnect", { from: choices.value })));
  }
  if (!pending && selected.macroInvocation) {
    nodes.push(button("Check Inline Macro", () => send("inlineMacro")));
  }
  if (!pending && controls.canSaveLayout && selected.key) {
    const point = controls.layout.positions[selected.key] || { x: 0, y: 0 };
    const move = (label, x, y) => button(label, () => send("layout", { x: point.x + x, y: point.y + y }));
    const movement = make("div");
    movement.className = "controls";
    for (const [glyph, direction, x, y] of [["←", "left", -24, 0], ["→", "right", 24, 0], ["↑", "up", 0, -16], ["↓", "down", 0, 16]]) {
      const control = move(glyph, x, y);
      control.setAttribute("aria-label", "Move node " + direction);
      movement.append(control);
    }
    nodes.push(movement);
    if (controls.nodes.some(node => controls.nodes[node.parent] === selected)) {
      const collapsed = controls.layout.collapsed.includes(selected.key);
      nodes.push(button(collapsed ? "Expand Group" : "Collapse Group", () => send("layout", { collapsed: !collapsed })));
    }
  }
  inspector.replaceChildren(...nodes);
}

function changeDraft(type, node, extra = {}, version = controls.documentVersion) {
  if (!pending && version === controls.documentVersion) send(type, { from: node.id, revision: node.revision, ...extra });
}

function validConnection(from, id, version, epoch, output) {
  if (pending || controls.incomplete || controls.truncated || controls.documentVersion !== version
      || (epoch !== undefined && epoch !== controls.epoch)) return false;
  return compatible(sockets.outputs.get(from + ":" + (output || "out")), sockets.inputs.get(id));
}

function connect(from, id, output, bridge) {
  const target = sockets.inputs.get(id);
  if (!target || pending) return;
  const args = { from, output: output || "out", epoch: controls.epoch };
  if (target.node.op) {
    send("wireDraft", { ...args, target: target.node.id, input: target.port.id });
    return;
  }
  const src = sockets.outputs.get(from + ":" + args.output);
  const scalar = !bridge && src && !src.node.op && args.output === "out" && canLink(src.node, target.node, src.sourceIndex);
  send(scalar ? "link" : "chain", { id, ...args, bridge });
}

function portMenu(owner, direction, id, title) {
  if (pending || controls.incomplete || controls.truncated) return;
  menu.choose({
    owner, direction, id, title, index: sockets, nodes: controls.nodes, connect,
    disconnect(input) {
      if (input.node.op) changeDraft("unwireDraft", input.node, { input: input.port.id });
      else send(input.node.wire?.binding != null ? "unlink" : "disconnect", { id });
    },
    insert(op, port, input, output) {
      const point = canvas.beside(owner) || canvas.point();
      if (!point) return;
      if (input) point.x -= 420;
      send("place", { ...point, operation: op.id, epoch: controls.epoch,
        attach: output ? { from: owner, output: id, input: port.id }
          : input.node.op ? { target: input.node.id, input: input.port.id, output: port.id } : undefined });
    },
    helper: name => send("insert", { id, text: "call:" + name }),
  });
}

const canvas = createCanvas(graph, {
  select, keyboard, labelFor, openFunction,
  codeCard, preview: showCode, changeDraft,
  report(text) { status.textContent = text; },
  movePreview(position) { if (code) code.position = position; },
  inspect(node) {
    select(node);
    showInspector(true);
    inspector.querySelector("textarea, input, button")?.focus();
  },
  replace(id, text, version) {
    if (!pending && version === controls.documentVersion) send("replace", { id, text, documentVersion: version });
  },
  unlink(id, version) {
    if (!pending && version === controls.documentVersion) send("unlink", { id, documentVersion: version });
  },
  source: node => send("source", { id: node.id }),
  valid: validConnection,
  epoch: () => controls.epoch,
  portMenu,
  connect(from, id, version, epoch, output) {
    if (validConnection(from, id, version, epoch, output)) connect(from, id, output);
  },
  move(id, version, x, y) {
    if (pending || version !== controls.documentVersion) return;
    const clamp = value => Math.max(-2000, Math.min(2000, Math.round(value)));
    send("layout", { id, documentVersion: version, x: clamp(x), y: clamp(y) });
  },
  zoom(value) {
    document.getElementById("zoom-reset").textContent = Math.round(value * 100) + "%";
  },
  remember({ x, y, zoom }) {
    if (controls.scope != null) return;
    clearTimeout(viewTimer);
    viewTimer = setTimeout(() => send("view", { zoom, left: x, top: y }), 150);
  },
});

function showInspector(show) {
  inspector.hidden = !show;
  document.getElementById("details").setAttribute("aria-pressed", String(show));
}
document.getElementById("details").onclick = () => showInspector(inspector.hidden);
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
preview.addEventListener("close", () => send(preview.returnValue === "apply" ? "confirmMacro" : "cancelMacro"));

window.addEventListener("message", ({ data }) => {
  switch (data.type) {
    case "catalog":
      require("./palette").configure(data.operations);
      break;
    case "bridgePreview":
      if (!pending && controls.documentVersion === data.documentVersion) {
        menu.preview(data, token => send("confirmBridge", { token, documentVersion: data.documentVersion }));
      }
      break;
    case "snapshot": {
      const stale = data.documentVersion !== controls.documentVersion && document.activeElement.matches(".scalar");
      Object.assign(controls, data);
      clearButton.disabled = !data.sourceText;
      if (code?.pin && !data.incomplete && !resolvePin(code.pin, data.nodes)) code.pin = { lost: true };
      pending = false;
      updatePresets();
      draft = undefined;
      status.textContent = data.incomplete ? "Incomplete GLSL. Edit a source block to recover."
        : data.truncated ? "Showing part of this large shader." : data.nodes.length + " nodes";
      render(data.reveal);
      showApplied();
      if (stale) status.textContent = "The shader changed. The active field was refreshed.";
      break;
    }
    case "drafts":
      menu.close();
      controls.epoch = data.epoch;
      controls.drafts = data.drafts;
      if (!pending) render(undefined, false, data.focus);
      break;
    case "paletteApplied":
      applied = data;
      showApplied();
      break;
    case "pending":
      menu.close();
      pending = true;
      clearButton.disabled = true;
      if (clearDialog.open) clearDialog.close("cancel");
      if (code) {
        code.pin = trackRange(code.pin, data.edits);
        canvas.refreshPreview();
      }
      updatePresets();
      palette.update();
      status.textContent = "Updating shader…";
      if (preview.open) { preview.returnValue = "cancel"; preview.close(); }
      renderInspector();
      break;
    case "selection":
      if (data.id === selected?.id && data.documentVersion === controls.documentVersion && !pending) {
        const active = inspector.contains(document.activeElement);
        if (!active || draft === undefined) {
          draft = data.text;
          renderInspector();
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
      document.getElementById("patch").replaceChildren(
        make("h3", "Invocation"), make("pre", data.oldText), make("h3", "Expansion"), make("pre", data.newText));
      if (!preview.open) { preview.returnValue = "cancel"; preview.showModal(); }
      break;
    case "status":
      status.textContent = data.text;
      break;
  }
});
send("ready");
