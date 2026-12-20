"use strict";

const { recolor } = require("./values");

// Mirror the token separator in tua-core for exact acknowledgement checks.
function withLiteral(source, { start, end }, value) {
  const gap = value.startsWith("-") && source[start - 1] === "-" ? " " : "";
  return source.slice(0, start) + gap + value + source.slice(end);
}

// One number can fill a whole vector, as in `vec3(1.0)`. It splits into
// channels once they differ, as tua-core writes it.
function splat(source, part, values) {
  const all = values.map(value => value ?? source.slice(part.start, part.end));
  return source.slice(0, part.start) + (all.every(value => value === all[0]) ? all[0] : all.join(", ")) + source.slice(part.end);
}

// Only one set may be outstanding per view. A second component can be
// committed before the first response, while the user is already typing
// in the next field. Rebind queued changes only after the exact edit lands.
function controlEdits(graph, send, report) {
  const queue = [];
  let active;
  let sequence = 0;
  let conflictVersion;
  const conflictMessage = "The shader changed. Check your values before editing again.";

  function cancel() {
    active = undefined;
    queue.length = 0;
    conflictVersion = graph.documentVersion;
    report(conflictMessage);
  }

  function enqueue(node, edit) {
    const { node: index, ty, parts } = node.control;
    if (graph.nodes[index]?.id !== node.id) return cancel();
    conflictVersion = undefined;
    queue.push({ index, ty, count: parts.length, ...edit });
    next();
  }

  function next() {
    while (!active && queue.length) {
      const edit = queue.shift();
      if (edit.inline) {
        // Syntax paths survive literal edits even when a preceding signed
        // literal changes the number of nodes and shifts every later offset.
        const node = graph.nodes.find(n => n.id === edit.inline);
        if (!node || !(node.numeric || node.kind === "bool_literal")) return cancel();
        const expected = withLiteral(graph.sourceText, node, edit.text);
        if (expected === graph.sourceText) continue;
        const request = "set-" + ++sequence;
        active = { request, expected, version: graph.documentVersion };
        send("replace", { request, id: node.id, documentVersion: active.version, text: edit.text });
        continue;
      }
      const node = graph.nodes[edit.index];
      if (node?.control?.ty !== edit.ty || node.control.parts.length !== edit.count) return cancel();
      // A pick represents the whole RGB selection. Calculate changed channels
      // only after earlier edits have landed, including channels now reset.
      const values = edit.values ?? recolor(node.control.tokens, edit.color);
      let expected = graph.sourceText;
      const { parts } = node.control;
      if (parts.length > 1 && parts[0] === parts[1]) expected = splat(expected, graph.nodes[parts[0]], values);
      else for (let i = values.length - 1; i >= 0; i--) {
        if (values[i] == null) continue;
        expected = withLiteral(expected, graph.nodes[parts[i]], values[i]);
      }
      if (expected === graph.sourceText) continue;
      const request = "set-" + ++sequence;
      active = { request, expected, version: graph.documentVersion };
      send("parameter", { request, id: node.id, documentVersion: active.version, parameter: { kind: "set", values } });
    }
  }

  return {
    get conflict() { return conflictVersion != null && conflictVersion === graph.documentVersion ? conflictMessage : undefined; },
    replace(id, text) {
      conflictVersion = undefined;
      queue.push({ inline: id, text });
      next();
    },
    get pending() { return !!active; },
    set(node, values) {
      if (values.length !== node.control.parts.length) return cancel();
      enqueue(node, { values });
    },
    setColor(node, color) {
      enqueue(node, { color });
    },
    refresh() {
      if (!active || active.version === graph.documentVersion) return false;
      if (graph.documentVersion !== active.version + 1 || graph.sourceText !== active.expected) {
        cancel();
        return false;
      }
      active = undefined;
      next();
      return true;
    },
    failed(request) {
      if (!active || active.request !== request) return false;
      cancel();
      return true;
    },
  };
}

module.exports = { controlEdits };
