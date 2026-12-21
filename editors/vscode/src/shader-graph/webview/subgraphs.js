"use strict";

const { make } = require("./inspector");
const { trackRange, resolvePin } = require("./cards");

function button(text, action, primary) {
  const b = make("button", text, primary ? "primary" : "");
  b.type = "button";
  b.onclick = action;
  return b;
}

function field(label, value, choices) {
  const input = make(choices ? "select" : "input");
  if (choices) for (const item of choices) input.add(new Option(item, item));
  input.setAttribute("aria-label", label);
  input.value = value;
  input.spellcheck = false;
  return input;
}

function group(label, input) {
  const row = make("label", label);
  row.append(input);
  return row;
}

function instanceInputs(graph, call, def, form, destination) {
  const { nodes, sourceText } = graph;
  const args = nodes.filter(n => n.kind !== "comment" && nodes[n.parent]?.kind === "argument_list"
    && nodes[nodes[n.parent].parent] === call);
  const fields = [];
  for (const [i, port] of def.ports.entries()) {
    if (port.role === "out") continue;
    const initial = port.default || (port.type === "bool" ? "false" : port.type === "float" ? "0.0"
      : port.type === "Image" ? destination?.function.inputs[destination.function.inputTypes.indexOf("Image")] || ""
        : port.type + "(0.0)");
    const input = field(port.name, args[i] ? sourceText.slice(args[i].start, args[i].end) : initial);
    form.append(group(port.name + " · " + port.type, input));
    fields.push(input);
  }
  return () => fields.map(input => input.value.trim());
}

function interfaceFields(def, form, count) {
  const replacements = [];
  const rows = def.ports.map(port => {
    const row = make("div", undefined, "signature-row");
    const input = field("Name of " + port.name, port.name);
    const type = field("Type of " + port.name, port.type, ["float", "bool", "vec2", "vec3", "vec4", "Image"]);
    const role = field("Role of " + port.name, port.role, port.role === "out" ? ["out"] : ["input", "control", "texture"]);
    const value = field("Default for " + port.name, port.default);
    const replace = field("Replace existing values for " + port.name, "");
    replace.type = "checkbox";
    const choice = make("label", undefined, "replace-arguments");
    choice.append(replace, "Replace values in " + count + (count === 1 ? " call" : " calls"));
    replacements.push(replace);
    type.disabled = role.disabled = port.role === "out";
    function update() {
      value.disabled = role.value !== "control";
      const changingControl = port.role === "control" && type.value !== port.type;
      choice.hidden = !count || value.disabled || (port.role !== "input" && !changingControl);
      if (choice.hidden) replace.checked = false;
      if (role.value === "texture") type.value = "Image";
      if (role.value === "control" && !value.value) value.value = type.value === "bool" ? "false" : "0.0";
    }
    type.onchange = () => {
      replace.checked = false;
      if (role.value === "control") value.value = type.value === port.type ? port.default : "";
      if (type.value === "Image") role.value = "texture";
      else if (role.value === "texture") role.value = "input";
      update();
    };
    role.onchange = update;
    update();
    row.append(group("Name", input), group("Type", type), group("Role", role), group("Default", value), choice);
    form.append(row);
    return () => ({ name: input.value.trim(), type: type.value, role: role.value, default: value.disabled ? "" : value.value.trim() });
  });
  return () => ({
    ports: rows.map(read => read()),
    replaceInputs: replacements.flatMap((box, i) => box.checked ? [i] : []),
  });
}

function createSubgraphs(getState, send, report) {
  const dialog = make("dialog");
  dialog.id = "subgraph-editor";
  dialog.setAttribute("aria-labelledby", "subgraph-heading");
  document.body.append(dialog);
  let request = 0;
  let error;
  let details;
  let revision;
  const close = () => { request++; dialog.close(); };
  dialog.oncancel = () => { request++; };
  function open(kind, node) {
    const graph = getState();
    if (graph.pending) return;
    const { nodes, selection, documentVersion } = graph;
    const defNode = nodes[node?.callee] || node;
    const def = defNode?.function;
    const fresh = stem => {
      let i = 1;
      while (graph.sourceText.includes(stem + i)) i++;
      return stem + i;
    };
    const title = { extract: "Extract selection", custom: "Custom GLSL function", instance: "Add linked instance",
      interface: "Edit interface", detach: "Detach instance" }[kind];
    const heading = make("h2", title);
    heading.id = "subgraph-heading";
    const form = make("div", undefined, "subgraph-form");
    const actions = make("div", undefined, "controls");
    error = make("p", "", "parameter-error");
    error.setAttribute("role", "alert");
    const name = field("Function name", kind === "custom" ? fresh("tuaCurve") : kind === "extract" ? fresh("tuaGraph")
      : kind === "detach" ? fresh(def.name + "Copy") : def.name);
    name.readOnly = kind === "instance";
    form.append(group("Function name", name));
    let read = () => ({});
    let note;
    if (kind === "custom") {
      const code = make("textarea");
      code.setAttribute("aria-label", "Helper GLSL");
      code.spellcheck = false;
      code.value = "float " + name.value + "(float phase, out float other)\n{\n    other = cos(phase);\n    return sin(phase);\n}";
      form.append(group("GLSL definition", code));
      note = "Use the same name in both fields. One typed return and optional out parameters.";
      read = () => ({ source: code.value });
    } else if (kind === "extract") {
      note = "Move selected expressions or consecutive local declarations into a helper. Tua infers inputs and results.";
      read = () => ({ selection: [...selection] });
    } else if (kind === "instance") {
      const target = field("Caller", "", []);
      const index = nodes.indexOf(defNode);
      const destinations = nodes.filter((n, i) => i > index && n.function);
      for (const dest of destinations) target.add(new Option(dest.function.name, dest.id));
      const destination = destinations.find(n => n.start < node.start && n.end > node.end)
        || destinations.find(n => n === nodes[graph.scope]) || destinations.find(n => n.function.name === "effect") || destinations[0];
      if (!destination) return report("Choose a helper defined before its caller.");
      target.value = destination.id;
      form.append(group("Caller", target));
      const args = instanceInputs(graph, node, def, form, destination);
      note = "Supply in-scope values. Wire the new results to a later input to use them.";
      read = () => ({ target: target.value, arguments: args() });
    } else if (kind === "interface") {
      const count = nodes.filter(n => nodes[n.callee] === defNode).length;
      note = "Return · " + def.output + "   /   " + count + " calls. New controls keep existing arguments unless you choose to replace them. Review every affected call.";
      read = interfaceFields(def, form, count);
    } else note = "Clone this definition and its helper dependencies. Externs stay shared.";
    const preview = () => {
      error.textContent = "";
      send("subgraph", { id: node?.id, documentVersion, request: ++request, selection: graph.selectionRevision,
        subgraph: { kind, name: name.value.trim(), ...read() } });
    };
    actions.append(button("Cancel", close), button("Preview", preview, true));
    revision = graph.selectionRevision;
    details = [heading, make("p", note), form, error, actions];
    dialog.replaceChildren(...details);
    dialog.showModal();
    if (!name.readOnly) name.select();
  }

  function receive(data) {
    const graph = getState();
    if (!dialog.open || data.request !== request || graph.documentVersion !== data.documentVersion) return;
    if (data.type === "status") { error.textContent = data.text; return; }
    const footer = make("div", undefined, "controls");
    footer.append(button("Back", () => dialog.replaceChildren(...details)), button("Cancel", close),
      button("Apply to GLSL", () => {
        close();
        if (revision !== getState().selectionRevision) return report("The selection changed. Preview the edit again.");
        send("confirmSubgraph", { token: data.token, documentVersion: data.documentVersion });
      }, true));
    dialog.replaceChildren(details[0], make("p", "Checked GLSL · one undo step"), make("h3", "Before"),
      make("pre", data.oldText || "∅"), make("h3", "After"), make("pre", data.newText), footer);
  }

  return { open, receive, cancel() { if (dialog.open) close(); } };
}

// Track exact ranges through edits. Identical call text can occur many times.
function breadcrumbs(graph, goBack) {
  const nav = make("nav");
  nav.id = "subgraph-path";
  nav.setAttribute("aria-label", "Subgraph path");
  document.getElementById("viewport").append(nav);
  const stack = [];
  function render() {
    nav.hidden = graph.scope == null;
    if (nav.hidden) { stack.length = 0; return; }
    const nodes = graph.nodes;
    nav.replaceChildren();
    for (const [i, step] of stack.entries()) {
      const call = resolvePin(step.pin, nodes);
      const crumb = button(step.parent || "All GLSL", () => {
        stack.splice(i);
        goBack(step.parent, call);
      });
      crumb.title = call ? "Return to " + call.label : "The original call changed";
      nav.append(crumb, make("span", "›"));
    }
    if (!stack.length) nav.append(button("All GLSL", () => goBack()), make("span", "›"));
    nav.append(make("strong", nodes[graph.scope].function.name));
    nav.scrollLeft = nav.scrollWidth;
  }
  return {
    enter(call) {
      if (!call) stack.length = 0;
      else stack.push({ parent: graph.nodes[graph.scope]?.function.name, pin: call });
    },
    track(edits) { for (const step of stack) step.pin = trackRange(step.pin, edits); },
    render,
  };
}

module.exports = { createSubgraphs, breadcrumbs };
