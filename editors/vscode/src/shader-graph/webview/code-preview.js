"use strict";

const { resolvePin } = require("./cards");

const previewId = "code-preview";
const previewInput = previewId + ":in";
const previewOutput = previewId + ":out";

// A preview owns no value. Resolve its pin against the latest visible ports
// rather than retaining a node ID that can be reused after a text change.
function tapSource(tap, nodes, sockets) {
  if (!tap) return;
  const id = tap.draft || resolvePin(tap.pin, nodes)?.id;
  if (!id) return;
  for (const output of sockets.outputs.values()) {
    if (!output.preview && output.node.id === id && output.port.id === tap.output && output.port.type === tap.type) return output;
  }
  // A committed constant can fold into the receiving card's numeric field.
  const input = sockets.inputs.get(id);
  if (input?.inlineOwner && input.node.numeric && tap.output === "out" && input.type === tap.type) {
    return { inline: input, node: input.node, sourceIndex: nodes.indexOf(input.node), stage: input.stage,
      port: { id: "out", type: input.type } };
  }
}

function previewPorts(sockets, open, source) {
  sockets.inputs.delete(previewInput);
  sockets.outputs.delete(previewOutput);
  if (!open) return;
  sockets.inputs.set(previewInput, { id: previewInput, name: "Code Preview · In", preview: true, connected: !!source });
  if (source) sockets.outputs.set(previewOutput, {
    ...source, owner: previewId, preview: true, name: "Code Preview · Out · " + source.port.type,
  });
}

// Only the displayed paths change. Keep original target handles for disconnect,
// selection, and undo, and keep sibling channels on their own wires.
function previewEdges(edges, source, nodes = [], branch) {
  if (!source) return edges;
  if (source.inline) return [...edges, {
    id: previewId + ":inline", source: previewId, sourceHandle: "out", target: source.inline.inlineOwner,
    targetHandle: source.inline.id, type: "preview", className: "expression preview-out",
  }];
  const output = source.port.id;
  const routed = edges.map(edge => edge.source === source.owner && (edge.sourceHandle || "out") === output
    && (branch === undefined ? edge.className !== "structure" : edge.id === branch)
    ? { ...edge, source: previewId, sourceHandle: "out", type: "preview", className: edge.className + " preview-out" }
    : edge);
  const handles = nodes.find(n => n.id === source.owner)?.handles;
  const named = handles?.some(h => h.type === "source" && h.id === output);
  routed.push({
    id: previewInput, source: source.owner, sourceHandle: named || output !== "out" ? output : undefined,
    target: previewId, targetHandle: previewInput, type: "preview", className: "expression preview-wire",
  });
  return routed;
}

// Arrow endpoints use the original snapshot, even when React Flow is
// temporarily drawing the preview in front of the wire during a drag.
function wireTarget(edge, sockets) {
  if (!edge || edge.targetHandle === "body" || edge.source === previewId || edge.target === previewId) return;
  const input = sockets.inputs.get(edge.targetHandle);
  const source = sockets.outputs.get(edge.source + ":" + (edge.sourceHandle || "out"));
  if (!source || (!input && edge.className === "structure")) return;
  return source;
}

// The invisible SVG interaction strokes are constant-width during a drag.
// At a crossing, prefer the wire closest to the pointer over DOM paint order.
function distance(path, x, y) {
  const matrix = path.getScreenCTM();
  const length = path.getTotalLength();
  const steps = Math.min(80, Math.max(4, Math.ceil(length * matrix.a / 4)));
  let best = Infinity;
  for (let i = 0; i <= steps; i++) {
    const p = path.getPointAtLength(length * i / steps).matrixTransform(matrix);
    best = Math.min(best, Math.hypot(p.x - x, p.y - y));
  }
  return best;
}

function wireDrop(graph, snapshot, insert) {
  const document = graph.ownerDocument;
  let active;
  let highlighted;
  function clear() {
    highlighted?.classList.remove("preview-drop");
    highlighted = undefined;
  }
  function end() {
    clear();
    active = undefined;
    graph.classList.remove("dragging-preview");
    graph.classList.remove("nowheel");
  }
  function begin() {
    end();
    active = snapshot();
    if (active) {
      graph.classList.add("dragging-preview");
      // React Flow checks this on ancestors before applying trackpad zoom.
      graph.classList.add("nowheel");
    }
  }
  function move(event) {
    const point = event.changedTouches?.[0] || event;
    const { clientX: x, clientY: y } = point;
    const state = snapshot();
    if (!active || !state || active.version !== state.version || active.epoch !== state.epoch) {
      end();
      return;
    }
    const hits = [];
    for (const element of document.elementsFromPoint(x, y)) {
      if (!graph.contains(element)) continue;
      if (element.closest(".react-flow__node:not(.react-flow__node-code), .react-flow__panel")) break;
      if (!element.matches(".react-flow__edge-interaction")) continue;
      const group = element.closest(".react-flow__edge");
      if (!group || group.classList.contains("preview-wire") || group.classList.contains("preview-out")) continue;
      const edge = state.edges.get(group.dataset.id);
      const source = wireTarget(edge, state.sockets);
      if (source) hits.push({ group, path: element, source, edge });
    }
    if (hits.length > 1) {
      for (const hit of hits) hit.distance = distance(hit.path, x, y);
      hits.sort((a, b) => a.distance - b.distance);
    }
    const hit = hits[0];
    if (highlighted !== hit?.group) {
      clear();
      highlighted = hit?.group;
      highlighted?.classList.add("preview-drop");
    }
    return hit && { source: hit.source, edge: hit.edge, x, y };
  }
  function drop(event) {
    const hit = move(event);
    end();
    if (hit) insert(hit);
    return !!hit;
  }
  document.defaultView.addEventListener("blur", end);
  document.defaultView.addEventListener("keydown", event => { if (event.key === "Escape") end(); });
  return { begin, move, clear, end, drop };
}

module.exports = { previewId, previewInput, tapSource, previewPorts, previewEdges, wireTarget, wireDrop };
