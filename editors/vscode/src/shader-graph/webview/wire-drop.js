"use strict";

const { previewId } = require("./code-preview");

// Arrow endpoints use the original snapshot, even when React Flow is
// temporarily drawing the preview in front of the wire during a drag.
function wireTarget(edge, sockets, operation) {
  if (!edge || edge.targetHandle === "body" || edge.source === previewId || edge.target === previewId) return;
  const input = sockets.inputs.get(edge.targetHandle);
  const source = sockets.outputs.get(edge.source + ":" + (edge.sourceHandle || "out"));
  if (!source || (!input && edge.className === "structure")) return;
  if (operation) {
    if (!input || (!input.node.op && !input.node.socket?.input) || source.port.type !== input.type) return;
    if (operation.movingId && (edge.source === operation.movingId || edge.target === operation.movingId
        || operation.blocked?.has(edge.target))) return;
    if (operation.authored) {
      const socket = input.node.socket;
      const moving = operation.authored;
      return socket && socket.type === moving.type && socket.owner === moving.owner && socket.block === moving.block
        ? source : undefined;
    }
    if (operation.helperIndex != null) {
      return input.node.socket?.owner > operation.helperIndex && operation.wireType === input.type ? source : undefined;
    }
    if (!operation.wireInput || operation.outputs[0].type !== input.type) return;
    if (operation.stage !== "any" && [source.stage, input.stage].some(stage => stage !== "any" && stage !== operation.stage)) return;
  }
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
    highlighted?.classList.remove("wire-drop-target");
    highlighted = undefined;
  }
  function end() {
    clear();
    active = undefined;
    graph.classList.remove("dragging-wire-node");
    graph.classList.remove("nowheel");
  }
  function begin(operation) {
    end();
    const state = snapshot();
    if (!state) return beginLayout();
    active = { version: state.version, epoch: state.epoch, operation };
    graph.classList.add("dragging-wire-node");
    // React Flow checks this on ancestors before applying trackpad zoom.
    graph.classList.add("nowheel");
  }
  function beginLayout() {
    end();
    active = { layoutOnly: true };
  }
  function move(event) {
    if (!active || active.layoutOnly) return;
    const point = event.changedTouches?.[0] || event;
    const { clientX: x, clientY: y } = point;
    const state = snapshot();
    if (!state || active.version !== state.version || active.epoch !== state.epoch) {
      end();
      return;
    }
    const hits = [];
    for (const element of document.elementsFromPoint(x, y)) {
      if (!graph.contains(element)) continue;
      const card = element.closest(".react-flow__node");
      const moving = active.operation ? active.operation.movingId : previewId;
      if (element.closest(".react-flow__panel") || (card && card.dataset.id !== moving)) break;
      if (!element.matches(".react-flow__edge-interaction")) continue;
      const group = element.closest(".react-flow__edge");
      if (!group || group.classList.contains("preview-wire") || group.classList.contains("preview-out")) continue;
      const edge = state.edges.get(group.dataset.id);
      // The card and its incident wires follow the pointer. Look through
      // them, but never through another node or a closer incompatible wire.
      if (moving && (edge?.source === moving || edge?.target === moving)) continue;
      if (edge) hits.push({ group, path: element, edge });
    }
    if (hits.length > 1) {
      for (const hit of hits) hit.distance = distance(hit.path, x, y);
      hits.sort((a, b) => a.distance - b.distance);
    }
    // Pick the nearest branch first. A nearby compatible branch must not
    // steal a drop intended for an incompatible one.
    const nearest = hits[0];
    const source = nearest && wireTarget(nearest.edge, state.sockets, active.operation);
    const hit = source && nearest;
    if (highlighted !== hit?.group) {
      clear();
      highlighted = hit?.group;
      highlighted?.classList.add("wire-drop-target");
    }
    return hit && { source, edge: hit.edge, operation: active.operation, x, y };
  }
  function finish(event) {
    const hit = move(event);
    // A canceled gesture can still receive React Flow's final pointer-up.
    // Only a live drag that missed the wires may change the layout.
    if (!active) return "canceled";
    end();
    if (!hit) return "move";
    insert(hit);
    return "inserted";
  }
  document.defaultView.addEventListener("blur", end);
  document.defaultView.addEventListener("keydown", event => { if (event.key === "Escape") end(); });
  return { begin, beginLayout, move, clear, end, finish };
}

module.exports = { wireTarget, wireDrop };
