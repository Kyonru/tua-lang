"use strict";

const { operationFor, exampleButton } = require("./operation-example");

const { draftValue, displayValue } = require("../drafts");
const { renameTarget, labelLimit, descriptionLimit } = require("../node-details");
const { cardType } = require("./value-types");
const { operations } = require("./cards");
const { selectionGlyph } = require("./palette");

// Keep disclosure preferences local to this editor, including across snapshots.
const folded = new Set();

function make(tag, text, className) {
  const element = document.createElement(tag);
  if (text !== undefined) element.textContent = text;
  if (className) element.className = className;
  return element;
}

function icon(name) {
  return document.getElementById("inspect-" + name).content.cloneNode(true);
}

function button(label, listener, glyph, iconOnly = false) {
  const element = make("button", iconOnly ? undefined : label);
  if (glyph) element.prepend(icon(glyph));
  if (iconOnly) {
    element.title = label;
    element.setAttribute("aria-label", label);
  }
  element.onclick = listener;
  return element;
}

function section(title, ...items) {
  const group = make("details");
  const summary = make("summary");
  summary.append(icon("down"), title);
  group.append(summary, ...items);
  group.open = !folded.has(title);
  group.ontoggle = () => {
    if (!group.isConnected) return;
    if (group.open) folded.delete(title);
    else folded.add(title);
  };
  return group;
}

function selection(entry, actions, pending) {
  const { node, category, family, title } = entry;
  const group = make("section", undefined, "inspect-selection");
  let name = node.op ? node.label : title;
  if (category === "Source") {
    const kind = actions.labelFor(node);
    name = kind[0].toUpperCase() + kind.slice(1);
  }
  const heading = make("h3", node.annotation?.label || name);
  heading.title = name;
  const meta = make("div", undefined, "inspect-meta");
  if (node.annotation?.label) meta.append(make("span", name));
  meta.append(make("span", entry.resultLabel || family || category));
  if (node.op) {
    meta.append(make("span", node.op.stage === "any" ? "Draft" : node.op.stage + " draft"));
  } else {
    const { start, end } = node.range;
    meta.append(make("span", start.line === end.line ? "Line " + (start.line + 1)
      : "Lines " + (start.line + 1) + "–" + (end.line + 1)));
  }
  const mark = make("span", undefined, "palette-glyph");
  const type = cardType(entry);
  if (type) mark.dataset.glsl = type;
  mark.setAttribute("aria-hidden", "true");
  mark.append(selectionGlyph(entry) || icon(category === "Subgraph" ? "branch" : "code"));
  group.dataset.category = category;
  group.append(mark, heading, meta);
  if (entry.off) group.append(make("p", entry.off, "inspect-off"));
  const tools = make("div", undefined, "inspect-actions");
  const operation = operationFor(entry, operations);
  if (operation?.example) tools.append(exampleButton(operation, true));
  if (!node.op) {
    const source = button("Open Source", () => actions.send("source"), "source", true);
    const preview = button("Preview Code", actions.preview, "code", true);
    source.disabled = preview.disabled = pending;
    tools.append(source, preview);
  }
  if (tools.childElementCount) group.append(tools);
  return group;
}

function sourceEditor(node, draft, pending, send) {
  const group = section(node.numeric ? "Value" : "GLSL source");
  group.className = node.numeric ? "inspect-number" : "inspect-source";
  const type = node.socket?.type || node.wire?.scalar || node.uniform?.type;
  if (type) group.firstChild.append(make("code", type));
  if (pending || !node.editable || !draft) {
    group.append(make("pre", pending ? "Updating shader…" : draft?.text ?? node.label));
    return group;
  }
  const field = make(node.numeric ? "input" : "textarea");
  field.value = draft.text;
  field.spellcheck = false;
  field.setAttribute("aria-label", node.numeric ? "GLSL numeric literal" : "GLSL source block");
  const actions = make("div", undefined, "inspect-edit");
  const apply = button("Apply Source Edit", () => send("replace", { text: field.value }), "check", true);
  apply.className = "primary";
  apply.title = node.numeric ? "Apply with Enter" : "Apply with Ctrl+Enter or Cmd+Enter";
  const reset = button("Reset source edit (Escape)", () => {
    draft.text = draft.original;
    field.value = draft.text;
    update();
    field.focus();
  }, "reset", true);
  function update() {
    apply.disabled = reset.disabled = draft.text === draft.original;
    actions.classList.toggle("changed", !apply.disabled);
  }
  update();
  field.oninput = () => {
    draft.text = field.value;
    update();
  };
  field.onkeydown = event => {
    if (event.isComposing) return;
    if (event.key === "Enter" && (node.numeric || event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      apply.click();
    } else if (event.key === "Escape" && !reset.disabled) {
      event.preventDefault();
      event.stopPropagation();
      reset.click();
    }
  };
  actions.append(field, reset, apply);
  group.append(actions);
  return group;
}

function layoutSection(node, controls, send) {
  const point = controls.layout.positions[node.key] || { x: 0, y: 0 };
  const group = section("Layout");
  group.className = "inspect-layout";
  for (const [axis, before, after, step] of [["x", "left", "right", 24], ["y", "up", "down", 16]]) {
    const row = make("div", undefined, "inspect-axis");
    const stepper = make("div", undefined, "inspect-stepper");
    const move = (direction, delta) => {
      const next = point[axis] + delta;
      const action = button("Move node " + direction,
        () => send("layout", { ...point, [axis]: next }), "arrow", true);
      action.dataset.direction = direction;
      action.disabled = Math.abs(next) > 2000;
      return action;
    };
    const value = make("output", String(point[axis]));
    const label = axis.toUpperCase() + " offset";
    value.setAttribute("aria-label", label);
    stepper.append(move(before, -step), value, move(after, step));
    row.append(make("span", label), stepper);
    group.append(row);
  }
  if (point.x || point.y) {
    group.append(button("Reset position", () => send("layout", { x: 0, y: 0 }), "reset"));
  }
  if (controls.nodes.some(child => controls.nodes[child.parent] === node)) {
    const collapsed = controls.layout.collapsed.includes(node.key);
    group.append(button(collapsed ? "Expand Group" : "Collapse Group", () => send("layout", { collapsed: !collapsed })));
  }
  return group;
}

function portAction(node, direction, id, label, type, actions) {
  const title = label + " · " + direction + " · " + type;
  const action = button("Connections for " + title,
    () => actions.portMenu(node.id, direction, id, title), "link", true);
  action.setAttribute("aria-haspopup", "dialog");
  return action;
}

function portRow(label, type) {
  const row = make("div", undefined, "inspect-port");
  const socket = make("span", undefined, "inspect-socket");
  socket.dataset.glsl = type;
  const value = make("code", type);
  value.dataset.glsl = type;
  row.append(socket, make("span", label), value);
  return row;
}

// Use the same indexed endpoints as the canvas. A structural edge alone
// does not authorize a connection.
function connections(entry, actions) {
  const { node, ports = [], outputs } = entry;
  const rows = [];
  const inputs = node.numeric || node.kind === "bool_literal" ? [{ id: node.id, label: "Value" }] : ports;
  for (const { id, label, connection } of inputs) {
    const input = actions.sockets.inputs.get(id);
    if (!input?.type) continue;
    const row = portRow(label, input.type);
    row.append(portAction(node, "input", id, label, input.type, actions));
    rows.push(row);
    if (connection) {
      const wire = make("div", connection.source + " · " + connection.channel + " → " + label, "inspect-wire");
      wire.dataset.glsl = input.type;
      rows.push(wire);
    }
  }
  if (!entry.boundary && (!entry.vertical || entry.parentId)) {
    for (const { id } of outputs || [{ id: "out" }]) {
      const output = actions.sockets.outputs.get(node.id + ":" + id);
      if (!output) continue;
      const { label = "Output", type } = output.port;
      const row = portRow(label, type);
      row.append(portAction(node, "output", id, label, type, actions));
      rows.push(row);
    }
  }
  if (rows.length) return section("Connections", ...rows);
}

function draftSections(node, version, pending, canConnect, actions) {
  const groups = [];
  if (node.issues.length && !pending) {
    const hint = section("Draft needs input", ...node.issues.map(text => make("p", text)),
      make("p", "Reconnect the input or disconnect it to restore the default. This draft is outside GLSL."));
    hint.classList.add("draft-issues");
    groups.push(hint);
  }
  for (const [name, ports] of [["Inputs", node.op.inputs], ["Outputs", node.op.outputs]]) {
    if (!ports.length) continue;
    const group = section(name);
    for (const port of ports) {
      const row = portRow(port.label, port.type);
      if (name === "Inputs") {
        const link = node.links[port.id];
        const value = displayValue(port, node.values[port.id]);
        if (link) {
          const stale = link.documentVersion != null && link.documentVersion !== version;
          row.append(make("span", link.missing ? "Repair " + link.missing : stale ? "Stale" : "Connected"));
        } else if ((port.type === "float" && port.default !== "time") || port.components) {
          const field = make("input");
          field.value = value;
          field.disabled = pending;
          field.maxLength = 120;
          field.setAttribute("aria-label", "Draft " + port.label);
          field.onkeydown = event => {
            if (event.isComposing) return;
            if (event.key === "Escape") {
              event.stopPropagation();
              field.value = value;
            }
            if (event.key === "Enter" || event.key === "Escape") {
              event.preventDefault();
              commit();
              field.blur();
            }
          };
          // Enter also works when a split editor loses focus before blur.
          function commit() {
            const text = field.value.trim();
            field.value = value;
            try {
              const next = draftValue(port, text);
              if (displayValue(port, next) !== value) actions.change("editDraft", { input: port.id, value: next });
            } catch (error) {
              actions.report(error.message);
            }
          }
          field.onblur = commit;
          row.append(field);
        } else row.append(make("code", value));
      }
      const input = name === "Inputs";
      if (canConnect && !(input && node.op.constant)) {
        const id = input ? node.id + ":" + port.id : port.id;
        row.append(portAction(node, input ? "input" : "output", id, port.label, port.type, actions));
      }
      group.append(row);
    }
    groups.push(group);
  }
  const discard = button("Discard draft", () => actions.change("discard"), "clear");
  discard.disabled = pending;
  const footer = make("section", undefined, "inspect-draft");
  footer.append(make("p", "Connect to a shader input to write GLSL. Unconnected drafts are lost when the document closes."), discard);
  groups.push(footer);
  return groups;
}

// Images a preset reads besides the sprite, by the extern the game sends.
const BOUND_IMAGES = {
  noiseTexture: { label: "Noise texture", variable: "noiseImage" },
  normalTexture: { label: "Normal map", variable: "normalImage" },
  distortTexture: { label: "Distortion map", variable: "distortImage" },
  paletteTexture: { label: "Palette", variable: "paletteImage" },
};

// A preset instance edits the same tokens as Controls. Bind images by
// declaration ID so scope and type are checked again in the current snapshot.
function presetSection(node, graph, actions) {
  const { recipe, args } = node.preset;
  const { checked, laneKey, liveColor, liveNumber, rgb } = require("./values");
  const { beginScrub, scrubbable } = require("./preview/scrub");
  const { parameterRows } = require("./shader-parameters");
  const rows = [];
  let resettable = false;
  for (const [index, port] of recipe.op.inputs.entries()) {
    const arg = args[index];
    if (!arg || (!recipe.controls.has(port.label) && port.type !== "Image")) continue;
    const bound = port.type === "Image" && BOUND_IMAGES[port.default];
    const name = port.type === "Image" ? bound?.label || "Sprite"
      : port.label[0].toUpperCase() + port.label.slice(1).replace(/([a-z])([A-Z])/g, "$1 $2");
    const row = make("div", undefined, "preset-field");
    const label = make("span", name);
    label.title = name;
    row.append(label);
    if (port.type === "Image") {
      const field = make("select");
      field.setAttribute("aria-label", name);
      for (const [id, title, type] of parameterRows(graph.nodes, node.socket?.owner)) {
        if (type === "Image") field.add(new Option(title, id.slice("parameter:".length)));
      }
      const current = [...field.options].find(option => option.text === arg.label);
      if (!current) field.add(new Option(arg.label, ""));
      field.value = current?.value || "";
      field.disabled = field.options.length < 2 || arg.kind !== "identifier";
      field.onchange = () => actions.send("presetImage", { preset: recipe.op.id, port: port.id, from: field.value });
      row.append(field);
      if (bound) {
        resettable ||= arg.label !== port.default;
        row.append(make("code", 'shader:send("' + arg.label + '", ' + bound.variable + ")"));
      }
    } else if (arg.control?.parts.length && arg.control.parts.length === (port.components || 1) && arg.control.ty === port.type) {
      const { tokens } = arg.control;
      const field = make("input");
      field.setAttribute("aria-label", name);
      const original = tokens.join(", ");
      field.value = original;
      field.title = "Default · " + port.default;
      // Previews follow the field until it commits or cancels.
      const { ids } = arg.control;
      let committed = false;
      const lanes = () => {
        if (!port.components) return [liveNumber(field.value, arg.recipe)];
        try { return draftValue(port, field.value).split(" ").map(Number); } catch { return []; }
      };
      field.onfocus = () => {
        committed = false;
        actions.live.tune(ids, field);
      };
      field.oninput = () => {
        actions.live.tune(ids, field);
        const values = lanes();
        ids.forEach((_, i) => actions.live.adjust(laneKey(ids, i), values[i]));
      };
      field.onblur = () => actions.live.settle(committed);
      if (!port.components && scrubbable(original)) {
        field.dataset.scrub = "true";
        field.onpointerdown = event => beginScrub(event, arg.recipe);
      }
      resettable ||= tokens.join(" ") !== port.default;
      field.onkeydown = event => {
        if (event.key === "Escape") {
          event.stopPropagation();
          field.value = original;
        }
        if (event.key === "Escape" || event.key === "Enter") field.blur();
      };
      field.onchange = () => {
        try {
          const values = port.components ? draftValue(port, field.value).split(" ") : [checked(field.value, arg.recipe)];
          actions.parameters.edits.set(arg, values);
          committed = true;
        } catch (error) {
          field.value = original;
          actions.report(error.message);
        }
      };
      row.append(field);
      if (port.components === 4 && /color/i.test(port.label)) {
        const picker = make("input");
        picker.type = "color";
        picker.value = rgb(tokens);
        picker.setAttribute("aria-label", name + " RGB");
        picker.onfocus = () => actions.live.tune(ids, picker);
        picker.oninput = () => liveColor(actions.live, arg.control, picker);
        picker.onblur = () => actions.live.settle(false);
        picker.onchange = () => {
          actions.parameters.edits.setColor(arg, picker.value);
          actions.live.settle(true);
        };
        row.append(picker);
      }
    } else row.append(make("code", arg.label));
    rows.push(row);
  }
  const reset = button("Reset instance", () => actions.send("resetPreset", { preset: recipe.op.id }));
  reset.disabled = !resettable;
  reset.title = "Restore literal controls and the noise binding. Keep the sprite, UV and connected expressions.";
  const group = section("Preset controls", ...rows, reset);
  group.classList.add("inspect-preset");
  return group;
}

function nodeNotes(entry, controls, actions) {
  const { node } = entry;
  const previous = node.annotation;
  const label = make("input", undefined, "detail-field");
  label.placeholder = entry.title || node.label;
  label.maxLength = labelLimit;
  label.value = previous?.label || "";
  const description = make("textarea", undefined, "detail-field");
  description.placeholder = "What does this node do?";
  description.rows = 2;
  description.maxLength = descriptionLimit;
  description.value = previous?.description || "";
  const labelRow = make("label", "Display label");
  const descriptionRow = make("label", "Description");
  labelRow.append(label);
  descriptionRow.append(description);
  const save = button("Save details", () => {
    const details = { label: label.value, description: description.value };
    if (node.op) actions.change("annotateDraft", { details });
    else actions.send("layout", { previous, details });
  });
  const group = section("Node details", labelRow, descriptionRow, save);
  group.className = "inspect-notes";
  group.firstChild.append(make("code", node.op ? "Kept on connect" : controls.canSaveLayout ? "Layout only" : "Session only"));
  function reset() {
    label.value = previous?.label || "";
    description.value = previous?.description || "";
    update();
  }
  function update() {
    save.disabled = label.value === (previous?.label || "") && description.value === (previous?.description || "");
  }
  group.oninput = update;
  group.onkeydown = event => {
    if (event.isComposing || !event.target.matches(".detail-field")) return;
    if (event.key === "Escape") reset();
    else if (event.key === "Enter" && (event.target === label || event.ctrlKey || event.metaKey)) save.click();
    else return;
    event.preventDefault();
    event.stopPropagation();
  };
  update();
  return group;
}

function variableEditor({ kind, name, target }, actions) {
  const group = section(kind === "draft" ? "Draft result" : "GLSL variable");
  group.className = "inspect-rename";
  if (kind === "uniform") {
    group.firstChild.append(make("code", name));
    group.append(button("Rename binding…", () => actions.parameters.edit("rename", target)));
    return group;
  }
  const row = make("div", undefined, "inspect-edit");
  const field = make("input", undefined, "detail-field");
  field.setAttribute("aria-label", kind === "draft" ? "Draft result name" : "GLSL variable name");
  field.spellcheck = false;
  field.maxLength = 96;
  field.placeholder = "Optional result name";
  field.value = name;
  const apply = button(kind === "draft" ? "Set name" : "Rename", () => {
    const text = field.value.trim();
    if (kind === "draft") actions.change("nameDraft", { text });
    else actions.send("renameResult", { id: target.id, text });
  });
  function update() {
    const value = field.value.trim();
    apply.disabled = value === name || (!value && kind !== "draft");
  }
  field.oninput = update;
  field.onkeydown = event => {
    if (event.isComposing) return;
    if (event.key === "Escape") {
      field.value = name;
      update();
    } else if (event.key === "Enter") apply.click();
    else return;
    event.preventDefault();
    event.stopPropagation();
  };
  update();
  row.append(field, apply);
  group.append(row);
  return group;
}

function wiring(entry, actions) {
  const { node } = entry;
  const op = operations.get(node.op?.id || node.socket?.operation);
  const items = [];
  if (op?.replacements?.length) {
    const choices = make("select");
    choices.setAttribute("aria-label", "Replacement operation");
    for (const id of op.replacements) choices.add(new Option(operations.get(id).title, id));
    const mapping = make("div", undefined, "port-mapping");
    mapping.setAttribute("aria-live", "polite");
    choices.onchange = () => {
      const next = operations.get(choices.value);
      mapping.replaceChildren(...["inputs", "outputs"].flatMap(direction =>
        op[direction].map((port, i) => make("div",
          (direction === "inputs" ? "In · " : "Out · ") + port.label + " → " + next[direction][i].label + " · " + port.type))));
    };
    choices.onchange();
    const apply = button("Replace operation", () => {
      const data = { operation: choices.value };
      if (node.op) actions.change("replaceDraft", data);
      else actions.send("replaceOperation", data);
    });
    apply.className = "replace-operation";
    items.push(choices, mapping, apply);
  }
  if (node.op ? op?.swappable : node.socket?.swappable) {
    const swap = button("Swap inputs", () => node.op ? actions.change("swapDraft") : actions.send("swapInputs"));
    swap.className = "swap-inputs";
    swap.title = op.inputs.map(port => port.label).join(" ↔ ");
    items.push(swap);
  }
  for (const output of actions.sockets.outputs.values()) {
    if (output.owner !== node.id || output.preview) continue;
    for (const transfer of actions.transfers(output)) {
      const prefix = output.port.id === "out" ? "" : (output.port.label || output.port.id) + " · ";
      const move = button(prefix + transfer.title, transfer.show);
      move.className = "transfer-consumers";
      items.push(move);
    }
  }
  if (!items.length) return;
  const group = section("Rewire", ...items);
  group.className = "inspect-rewire";
  return group;
}

// Names the directive that keeps the connections in GLSL.
function sourceWires({ line, directive, reason }) {
  const shown = directive.length > 60 ? directive.slice(0, 59) + "…" : directive;
  return "Change this shader's connections in GLSL. Line " + line + ", " + shown + ", " + reason
    + ". Numbers and previews still work here.";
}

function drawInspector(entry, controls, draft, pending, actions) {
  const body = document.getElementById("inspector-body");
  if (!entry) {
    body.replaceChildren(make("p", "Select a node to inspect its inputs or source."));
    return;
  }
  const { node } = entry;
  if (body.dataset.node !== node.id) body.scrollTop = 0;
  body.dataset.node = node.id;
  const items = [selection(entry, actions, pending)];
  const canRead = !pending && !controls.incomplete && !controls.truncated;
  const canConnect = canRead && !controls.sourceWires;
  // A selection reply or another split's layout change can arrive while
  // typing. Keep the fields and their caret only for the same revision.
  const active = document.activeElement;
  function mount() {
    // Moving a kept section would blur its field and close an open picker, so
    // only take out the old sections and add the new ones around it.
    for (const child of [...body.childNodes]) if (!items.includes(child)) child.remove();
    items.forEach((item, i) => {
      if (body.childNodes[i] !== item) body.insertBefore(item, body.childNodes[i] || null);
    });
    if (active.isConnected && body.contains(active)) active.focus({ preventScroll: true });
  }
  function retain(selector, revision, create) {
    const identity = JSON.stringify([controls.documentVersion, node.id, node.detailKey, node.revision, revision]);
    const old = body.querySelector(selector);
    const group = old?.dataset.identity === identity ? old : create();
    group.dataset.identity = identity;
    items.push(group);
  }
  if (!pending && (node.detailKey || node.op)) {
    retain(".inspect-notes", [node.annotation, controls.canSaveLayout], () => nodeNotes(entry, controls, actions));
  }
  const variable = canConnect && renameTarget(entry, controls.nodes);
  if (variable) {
    retain(".inspect-rename", [variable.kind, variable.name, variable.target?.id], () => variableEditor(variable, actions));
  }
  function appendWiring() {
    if (canConnect) {
      const tools = wiring(entry, actions);
      if (tools) retain(".inspect-rewire", [node.op?.id, controls.epoch], () => tools);
    }
  }
  if (node.op) {
    items.push(...draftSections(node, controls.documentVersion, pending, canConnect, actions));
    appendWiring();
    mount();
    return;
  }
  if (canConnect && node.preset) {
    retain(".inspect-preset", [node.preset.recipe.op.id, controls.epoch], () => presetSection(node, controls, actions));
  }
  const owner = controls.nodes[node.callee ?? entry.helperOwner] || node;
  if (canConnect && owner.function?.helper) {
    const target = node.callee != null ? node : owner;
    const tools = [
      button("Edit interface", () => actions.subgraphs.open("interface", target)),
      button("Add linked instance", () => actions.subgraphs.open("instance", target)),
    ];
    if (node.callee != null) tools.push(button("Detach instance", () => actions.subgraphs.open("detach", node)));
    items.push(section("Subgraph", ...tools));
  }
  if (!pending && node.diagnostics?.length) {
    const list = make("ul");
    list.setAttribute("aria-label", "Validator diagnostics");
    for (const diagnostic of require("../diagnostics").diagnosticRows(node.diagnostics)) {
      const item = make("li");
      if (diagnostic.label) item.append(make("strong", [diagnostic.label, [...diagnostic.targets].join(", ")].filter(Boolean).join(" · ")));
      item.append(make("p", diagnostic.text));
      list.append(item);
    }
    const problems = make("section");
    problems.append(make("h3", "Diagnostics"), list);
    problems.className = "inspect-diagnostics";
    problems.firstChild.prepend(icon("warning"));
    if (node.diagnostics.some(d => d.raw)) {
      problems.append(button("Copy raw errors", () => actions.send("copyErrors")));
    }
    items.push(problems);
  }
  const source = sourceEditor(node, draft, pending, actions.send);
  if (canConnect && node.control?.exposable) source.append(button("Expose as extern", () => actions.parameters.edit("expose", node)));
  if (node.uniform && node.control) source.append(button("Open Controls", () => actions.parameters.show(true)));
  if (!pending && node.macroInvocation) source.append(button("Check Inline Macro", () => actions.send("inlineMacro")));
  items.push(source);
  if (canRead && node.numeric && node.expressionInput) {
    const choices = make("select");
    choices.setAttribute("aria-label", "Numeric input source");
    for (const other of controls.nodes) {
      if (!other.numeric || other.id === node.id) continue;
      choices.add(new Option(other.label + " · line " + (other.range.start.line + 1), other.id));
    }
    if (choices.length) {
      const row = make("div", undefined, "inspect-edit");
      row.append(choices, button("Reconnect Input", () => actions.send("reconnect", { from: choices.value }), "link", true));
      items.push(section("Reconnect input", row));
    }
  }
  if (canConnect) {
    const ports = connections(entry, actions);
    if (ports) items.push(ports);
  } else if (canRead) {
    items.push(make("p", sourceWires(controls.sourceWires), "inspect-source-wires"));
  }
  appendWiring();
  if (!pending && controls.canSaveLayout && node.key) items.push(layoutSection(node, controls, actions.send));
  mount();
}

module.exports = { drawInspector, make, sourceWires };
