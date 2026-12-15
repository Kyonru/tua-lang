"use strict";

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

  function next() {
    while (!active && queue.length) {
      const { index, ty, values } = queue.shift();
      const node = graph.nodes[index];
      if (node?.control?.ty !== ty || node.control.parts.length !== values.length) return cancel();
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
      if (graph.nodes[node.control.node]?.id !== node.id) return cancel();
      queue.push({ index: node.control.node, ty: node.control.ty, values });
      next();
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
