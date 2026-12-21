"use strict";

const { matchOperation, highlight, completion, complete } = require("./operation-search");
const { canLink } = require("./projection");
const { operations } = require("./cards");
const { draftConstraints, macroStage, stageMatches } = require("../draft-constraints");
const { sourceOutputs } = require("../drafts");

function recipes(a, b, stage) {
  const list = [];
  const sizes = ["float", "vec2", "vec3", "vec4"];
  if (sizes.includes(a) && sizes.indexOf(a) < sizes.indexOf(b)) list.push(["combine", "Combine"]);
  if (a === "float" && sizes.indexOf(b) > 0) list.push(["scale", "Scale"]);
  if (a === "Image" && b === "vec4" && stage === "pixel") list.push(["sample", "Sample at UV"]);
  if (a === b && sizes.includes(a)) list.push(["mix", "Mix 50%"]);
  if (a === "vec4" && b === "vec4") list.push(["multiply", "Multiply blend"], ["over", "Alpha over"]);
  return list;
}

// The menu and drag affordances use the same snapshot. Core checks the
// complete reachable chain before the controller can apply any change.
function endpoints(entries, nodes, version, stageLink) {
  const drafts = entries.filter(e => e.node.op).map(e => e.node);
  const trace = drafts.length && draftConstraints(drafts, nodes || entries.map(e => e.outputSource || e.node), version);
  const inputs = new Map();
  const outputs = new Map();
  for (const { node, title, ports = [], sourceIndex, outputs: channels, outputSource } of entries) {
    const draft = node.op;
    const name = draft ? node.label + " · " + node.id : title + " · L" + (node.range.start.line + 1);
    const source = outputSource || node;
    const origin = draft && trace(node.id);
    // A value macro can be read wherever its #define applies.
    const constant = draft ? undefined : source.macroType ? source : source.socket?.input
      && nodes?.[source.parent]?.kind !== "declarator" ? nodes?.[source.constant] : undefined;
    const stage = draft ? origin.stage : constant ? macroStage(nodes, constant) : source.socket?.stage || "any";
    if (draft || constant || source.socket?.input || source.socket?.local != null || node.kind === "parameter_declaration" && node.socket || node.uniform || node.wire && (node.numeric || node.builtin || node.kind === "bool_literal")) {
      for (const port of draft?.outputs || channels || sourceOutputs(source).slice(0, 1)) {
        outputs.set(node.id + ":" + port.id, { node: source, owner: node.id, port, stage, constant, upstream: origin?.upstream, unresolved: origin?.unresolved, sourceIndex, name: name + " · " + (port.label || port.type) });
      }
    }
    if (draft && !draft.constant) {
      for (const port of draft.inputs) {
        const id = node.id + ":" + port.id;
        inputs.set(id, { id, type: port.type, stage: trace(node.id, port.id).stage, node, port, name: name + " · " + port.label });
      }
    }
    for (const { input, label, id, type, inline } of ports) {
      if (!input.socket?.input && !(input.wire && input.expressionInput && !input.builtin)) continue;
      inputs.set(id, { id, type, stage: input.socket?.stage || "any", node: input, inlineOwner: inline ? node.id : undefined, name: name + " · " + label });
    }
  }
  if (stageLink && !stageLink.reason) {
    const values = new Map();
    for (const { node, channel, expression, ty } of stageLink.sources) {
      if (nodes[node]) values.set(nodes[node].id + ":" + channel + ":" + ty, expression);
    }
    for (const output of outputs.values()) {
      if (output.stage !== "vertex" || output.node.op) continue;
      const [index, port] = output.node.socket?.flow || [];
      const parameter = port === "out" && nodes[index]?.kind === "parameter_declaration";
      const own = parameter && output.node.socket.local == null ? nodes[index] : output.node;
      output.vertexValue = values.get(own.id + ":" + output.port.id + ":" + output.port.type);
    }
    for (const { node, ty } of stageLink.inputs) {
      const input = inputs.get(nodes[node]?.id);
      if (input?.stage === "pixel" && input.type === ty) input.pixelInput = true;
    }
  }
  return { inputs, outputs, trace };
}

function compatible(a, b, bridge = false) {
  if (b?.preview) return !!a && !a.preview && !bridge;
  if (!a || !b || (a.node.id === b.node.id && !a.node.socket?.love) || (!bridge && a.port.type !== b.type)) return false;
  if (!bridge && a.vertexValue && b.pixelInput) return true;
  if (!stageMatches(a.stage, b.stage)) return false;
  if (b.node.op) return !bridge && !a.upstream?.has(b.node.id);
  if (!bridge && !a.node.op && a.port.id === "out" && canLink(a.node, b.node, a.sourceIndex)) return true;
  const dst = b.node.socket;
  if (!dst?.input) return false;
  if (a.node.op) return !a.unresolved;
  if (a.node.socket?.love) return a.node.socket.owner === dst.owner
    && (a.node.id !== b.node.id || a.port.id !== a.node.socket.love[1]);
  if (a.node.uniform) return a.sourceIndex < dst.owner && !a.node.uniform.shadowed.includes(dst.owner);
  const src = a.node.socket;
  if (a.constant) return a.constant.end <= b.node.start && a.node.id !== b.node.id;
  if (a.node.results?.length && src?.statement >= dst.statement) return false;
  return !!((src?.input || src?.local != null && src.statement < dst.statement || a.node.kind === "parameter_declaration" && src) && src.block === dst.block && src.statement <= dst.statement
    && (a.node.end <= b.node.start || b.node.end <= a.node.start));
}

// Keep one row per receiving operation until the user searches. A loose
// wire always shows every compatible operand, even before searching.
function operationChoices(catalog, input, output) {
  const choices = [];
  for (const op of catalog) {
    if (!op.outputs.length || !stageMatches(op.stage, (input || output).stage)) continue;
    if (!input && op.constant) continue;
    let alternative = false;
    for (const port of input ? op.outputs : op.inputs) {
      if (port.type !== (input ? input.type : output.port.type)) continue;
      choices.push({ op, port, alternative });
      alternative = !input;
    }
  }
  return choices;
}

function createMenu() {
  const dialog = document.createElement("dialog");
  dialog.id = "wire-menu";
  dialog.setAttribute("aria-labelledby", "wire-heading");
  document.body.append(dialog);
  dialog.addEventListener("click", event => {
    if (!dialog.classList.contains("wire-create") || event.target !== dialog) return;
    const rect = dialog.getBoundingClientRect();
    if (event.clientX < rect.left || event.clientX > rect.right || event.clientY < rect.top || event.clientY > rect.bottom) {
      dialog.close();
    }
  });
  function element(tag, text) {
    const node = document.createElement(tag);
    node.textContent = text;
    return node;
  }
  function button(label, action) {
    const b = element("button", label);
    b.onclick = () => {
      if (!dialog.open || !dialog.contains(b)) return;
      dialog.close();
      action();
    };
    return b;
  }
  function open(title) {
    dialog.classList.remove("wire-create");
    dialog.style.removeProperty("left");
    dialog.style.removeProperty("top");
    const heading = element("h2", title);
    heading.id = "wire-heading";
    dialog.replaceChildren(heading);
    if (!dialog.open) dialog.showModal();
  }
  return {
    close() { if (dialog.open) dialog.close(); },
    removal({ action, references, drafts, oldText, newText, token }, confirm, cancel) {
      const verb = action === "cut" ? "Cut" : action === "disconnect" ? "Disconnect" : "Delete";
      open(verb + " selection?");
      const list = element("ul", "");
      for (const reference of references) list.append(element("li", reference));
      dialog.append(list);
      if (drafts) dialog.append(element("p", "Also discard " + drafts + " draft(s). Undo restores GLSL only."));
      let accepted = false;
      // The close event arrives after the dialog has closed. When the next
      // removal preview has already reopened the menu, that event belongs to an
      // earlier dialog and must not cancel this preview.
      const closed = () => {
        if (dialog.open) return;
        dialog.removeEventListener("close", closed);
        if (!accepted) cancel(token);
      };
      dialog.addEventListener("close", closed);
      dialog.append(element("h3", "Current GLSL"), element("pre", oldText),
        element("h3", newText ? "Replacement GLSL" : "Remove declaration"), element("pre", newText),
        button("Cancel", () => {}), button(verb, () => { accepted = true; confirm(token); }));
      dialog.querySelector("button").focus();
    },
    preview({ oldText, newText, token }, confirm) {
      open("Preview connection");
      dialog.append(element("h3", "Current GLSL"), element("pre", oldText),
        element("h3", "Proposed GLSL"), element("pre", newText),
        button("Cancel", () => {}), button("Apply connection", () => confirm(token)));
      dialog.querySelector("button").focus();
    },
    transfer(batch, apply) {
      require("./consumer-transfer").transferDialog(batch, { element, button, dialog, open }, apply);
    },
    outputs(title, ports, choose) {
      open("Connect " + title);
      const list = element("section", "");
      for (const port of ports) {
        list.append(button((port.label || port.id) + " · " + port.type, () => choose(port)));
      }
      dialog.append(list, button("Cancel", () => {}));
      list.firstChild.focus();
    },
    choose({ title, index, direction, owner, id, connect, disconnect, insert, helper, nodes, anchor, mark, transfers }) {
      const input = direction === "input" && index.inputs.get(id);
      const output = direction === "output" && index.outputs.get(owner + ":" + id);
      if (!input && !output) return;
      const activeStage = (input || output).stage;
      const stageName = activeStage === "vertex" ? "Vertex stage" : activeStage === "pixel" ? "Pixel stage" : undefined;
      open(stageName ? title + " · " + stageName : title);
      const note = stageName === "Vertex stage" && output
        ? "Vertex values must be interpolated through a varying to reach Pixel. Choose Pass to Pixel below."
        : stageName === "Pixel stage" && input
          ? "Vertex values require interpolation (Pass to Pixel). Pixel outputs cannot feed Vertex."
          : undefined;
      if (note) {
        const hintEl = element("small", note);
        hintEl.className = "stage-picker-hint";
        dialog.append(hintEl);
      }
      const query = element("input", "");
      query.placeholder = anchor ? "Search compatible nodes…" : output ? "Search to see all compatible inputs…" : "Find a port or operation…";
      query.setAttribute("aria-label", anchor ? "Find a compatible node" : "Find a connection");
      const list = element("section", "");
      const rows = [];
      if (input?.preview) {
        if (input.connected) rows.push(button("Disconnect preview", disconnect));
      } else if (input && (!input.node.op || input.node.links[input.port.id])) {
        if (input.node.op || ["float","vec2","vec3","vec4","mat3","mat4","bool"].includes(input.type)) {
          rows.push(button(input.node.op ? "Disconnect · restore default" : "Disconnect · reset " + input.type, () => disconnect(input)));
        } else rows.push(element("p", "Choose a replacement binding to disconnect."));
      }
      const bridges = [];
      let blockedCrossStage = 0;
      for (const candidate of anchor ? [] : (input ? index.outputs : index.inputs).values()) {
        const a = output || candidate;
        const b = input || candidate;
        const use = kind => connect(a.owner, b.id, a.preview ? "out" : a.port.id, kind);
        if (compatible(a, b)) rows.push(button((a.vertexValue && b.pixelInput ? "Pass to Pixel · " : "Connect · ") + candidate.name, () => use()));
        else if (a.stage === "vertex" && b.stage === "pixel" && a.port.type === b.type && !a.vertexValue) blockedCrossStage++;
        if (compatible(a, b, true)) {
          for (const [kind, label] of recipes(a.port.type, b.type, b.stage)) {
            bridges.push(button(label + " · " + candidate.name + "…", () => use(kind)));
          }
        }
      }
      if (blockedCrossStage > 0) {
        const info = element("small", blockedCrossStage + " cross-stage port(s) unavailable · interpolation needs a straight-line position() write and matching type.");
        info.className = "stage-picker-hint";
        dialog.append(info);
      }
      rows.push(...bridges);
      if (input && !input.preview && input.node.floatOwner != null) {
        nodes.forEach((n, i) => {
          if (n.function?.reusable && i < input.node.floatOwner) rows.push(button("Wrap · " + n.function.name, () => helper(n.function.name)));
        });
      }
      const choices = input?.preview ? [] : operationChoices(operations.values(), input, output);
      const options = new Map();
      for (const { op, port, alternative } of choices) {
        const row = button("Add · " + op.title + " · " + port.label, () => insert(op, port, input, output));
        options.set(row, { op, port, alternative });
        row.dataset.operation = op.id;
        row.dataset.input = port.id;
        if (anchor) row.setAttribute("aria-label", op.title + " · " + port.label + " input");
        rows.push(row);
      }
      const hint = element("small", "");
      hint.className = "completion-hint";
      const refresh = () => {
        const term = query.value.trim().toLowerCase();
        const found = [];
        for (const row of rows) {
          const option = options.get(row);
          if (!option) {
            const text = row.textContent;
            if (!term || text.toLowerCase().includes(term)) {
              highlight(row, text, term);
              found.push({ row, rank: 0 });
            }
            continue;
          }
          const { op, port, alternative } = option;
          if (!term && alternative && !anchor) continue;
          const rank = matchOperation(term, op, op.title, [port.label]);
          if (rank === undefined) continue;
          const title = element(anchor ? "strong" : "span", "");
          const label = element("span", "");
          highlight(title, op.title, term, !port.label.toLowerCase().includes(term));
          highlight(label, port.label, term, false);
          if (anchor) row.replaceChildren(title, " ", label);
          else row.replaceChildren("Add · ", title, " · ", label);
          found.push({ row, rank });
        }
        found.sort((a, b) => a.rank - b.rank);
        hint.textContent = completion(query, options.get(found[0]?.row)?.op.title);
        list.replaceChildren(...(found.length ? found.map(item => item.row)
          : [element("p", "No compatible ports in this scope and stage.")]));
        list.scrollTop = 0;
      };
      query.oninput = refresh;
      query.onkeydown = event => {
        if (event.isComposing || complete(event, query)) return;
        if (event.key === "Enter") list.querySelector("button")?.click();
        if (event.key === "ArrowDown") list.querySelector("button")?.focus();
      };
      list.onkeydown = event => {
        if (event.isComposing) return;
        if (event.key === "Enter") event.target.closest("button")?.click();
        else if (event.key === "ArrowDown") event.target.nextElementSibling?.focus();
        else if (event.key === "ArrowUp") (event.target.previousElementSibling || query).focus();
        else return;
        event.preventDefault();
      };
      refresh();
      dialog.append(query, list, hint, button("Cancel", () => {}));
      if (output && !anchor && !output.preview) {
        for (const item of transfers(output)) dialog.append(button(item.title, item.show));
        dialog.append(button("Mark output", () => mark(output)));
      }
      if (anchor) {
        dialog.classList.add("wire-create");
        dialog.style.left = Math.max(8, Math.min(anchor.x, window.innerWidth - dialog.offsetWidth - 8)) + "px";
        dialog.style.top = Math.max(8, Math.min(anchor.y, window.innerHeight - dialog.offsetHeight - 8)) + "px";
      }
      query.focus();
    },
  };
}

module.exports = { endpoints, compatible, createMenu, recipes, operationChoices };
