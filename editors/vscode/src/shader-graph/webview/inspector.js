"use strict";

const { floatValue } = require("../drafts");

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
  const group = make("section");
  group.append(make("h3", title), ...items);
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
  const heading = make("h3", name);
  heading.title = name;
  const meta = make("div", undefined, "inspect-meta");
  meta.append(make("span", family || category));
  if (node.op) {
    meta.append(make("span", node.op.stage === "any" ? "Draft" : node.op.stage + " draft"));
  } else {
    const { start, end } = node.range;
    meta.append(make("span", start.line === end.line ? "Line " + (start.line + 1)
      : "Lines " + (start.line + 1) + "–" + (end.line + 1)));
  }
  group.append(heading, meta);
  if (!node.op) {
    const tools = make("div", undefined, "inspect-actions");
    const source = button("Open Source", () => actions.send("source"), "source");
    const preview = button("Preview Code", actions.preview, "code");
    source.disabled = preview.disabled = pending;
    tools.append(source, preview);
    group.append(tools);
  }
  return group;
}

function sourceEditor(node, draft, pending, send) {
  const group = section(node.numeric ? "Value" : "GLSL source");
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
  const actions = make("div", undefined, "inspect-actions");
  const apply = button("Apply Source Edit", () => send("replace", { text: field.value }));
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
  actions.append(apply, reset);
  group.append(field, actions);
  return group;
}

function layoutSection(node, controls, send) {
  const point = controls.layout.positions[node.key] || { x: 0, y: 0 };
  const movement = make("div", undefined, "inspect-move");
  for (const [direction, x, y] of [["left", -24, 0], ["up", 0, -16], ["down", 0, 16], ["right", 24, 0]]) {
    const move = button("Move node " + direction, () => send("layout", { x: point.x + x, y: point.y + y }), "arrow", true);
    move.dataset.direction = direction;
    movement.append(move);
  }
  const group = section("Layout", movement);
  group.className = "inspect-layout";
  if (controls.nodes.some(child => controls.nodes[child.parent] === node)) {
    const collapsed = controls.layout.collapsed.includes(node.key);
    group.append(button(collapsed ? "Expand Group" : "Collapse Group", () => send("layout", { collapsed: !collapsed })));
  }
  return group;
}

function draftSections(node, version, pending, actions) {
  const groups = [];
  for (const [name, ports] of [["Inputs", node.op.inputs], ["Outputs", node.op.outputs]]) {
    if (!ports.length) continue;
    const group = section(name);
    for (const port of ports) {
      const row = make("div", undefined, "inspect-port");
      row.append(make("span", port.label), make("code", port.type));
      if (name === "Inputs") {
        const link = node.links[port.id];
        const value = node.values[port.id] ?? port.default;
        if (link) {
          const stale = link.documentVersion != null && link.documentVersion !== version;
          row.append(make("span", stale ? "Stale" : "Connected"));
        } else if (port.type === "float") {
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
            if (event.key === "Enter" || event.key === "Escape") field.blur();
          };
          field.onblur = () => {
            const text = field.value.trim();
            field.value = value;
            try {
              const next = floatValue(text);
              if (next !== value) actions.change("editDraft", { input: port.id, value: next });
            } catch (error) {
              actions.report(error.message);
            }
          };
          row.append(field);
        } else row.append(make("code", value));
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
  if (node.op) {
    body.replaceChildren(...items, ...draftSections(node, controls.documentVersion, pending, actions));
    return;
  }
  if (node.diagnostics?.length) {
    const list = make("ul");
    list.setAttribute("aria-label", "Validator diagnostics");
    for (const message of node.diagnostics) list.append(make("li", message));
    const problems = section("Diagnostics", list);
    problems.className = "inspect-diagnostics";
    problems.firstChild.prepend(icon("warning"));
    items.push(problems);
  }
  const source = sourceEditor(node, draft, pending, actions.send);
  if (!pending && node.macroInvocation) source.append(button("Check Inline Macro", () => actions.send("inlineMacro")));
  items.push(source);
  if (!pending && !controls.incomplete && node.numeric && node.expressionInput) {
    const choices = make("select");
    choices.setAttribute("aria-label", "Numeric input source");
    for (const other of controls.nodes) {
      if (!other.numeric || other.id === node.id) continue;
      choices.add(new Option(other.label + " · line " + (other.range.start.line + 1), other.id));
    }
    if (choices.length) items.push(section("Input source", choices,
      button("Reconnect Input", () => actions.send("reconnect", { from: choices.value }))));
  }
  if (!pending && controls.canSaveLayout && node.key) items.push(layoutSection(node, controls, actions.send));
  body.replaceChildren(...items);
}

module.exports = { drawInspector, make };
