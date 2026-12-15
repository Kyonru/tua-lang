"use strict";

const { recolor } = require("./values");

// Only one set may be outstanding per view. A second component can be
// committed before the first response, while the user is already typing
// in the next field. Rebind queued changes only after the exact edit lands.
function controlEdits(graph, send, report) {
  const queue = [];
  let active;
  let sequence = 0;

  function cancel() {
    active = undefined;
    queue.length = 0;
    report("The shader changed. Check your control values before editing again.");
  }

  function enqueue(node, edit) {
    const { node: index, ty, parts } = node.control;
    if (graph.nodes[index]?.id !== node.id) return cancel();
    queue.push({ index, ty, count: parts.length, ...edit });
    next();
  }

  function next() {
    while (!active && queue.length) {
      const edit = queue.shift();
      const node = graph.nodes[edit.index];
      if (node?.control?.ty !== edit.ty || node.control.parts.length !== edit.count) return cancel();
      // A pick represents the whole RGB selection. Calculate changed channels
      // only after earlier edits have landed, including channels now reset.
      const values = edit.values ?? recolor(node.control.tokens, edit.color);
      let expected = graph.sourceText;
      for (let i = values.length - 1; i >= 0; i--) {
        if (values[i] == null) continue;
        const part = graph.nodes[node.control.parts[i]];
        expected = expected.slice(0, part.start) + values[i] + expected.slice(part.end);
      }
      if (expected === graph.sourceText) continue;
      const request = "set-" + ++sequence;
      active = { request, expected, version: graph.documentVersion };
      send("parameter", { request, id: node.id, documentVersion: active.version, parameter: { kind: "set", values } });
    }
  }

  return {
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
