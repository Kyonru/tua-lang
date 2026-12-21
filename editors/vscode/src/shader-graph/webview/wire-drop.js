"use strict";

const { insertionMatches } = require("../draft-constraints");
const { sameWire } = require("./trace");
const { previewId } = require("./code-preview");

// Arrow endpoints use the original snapshot, even when React Flow is
// temporarily drawing the preview in front of the wire during a drag.
function wireTarget(edge, sockets, operation) {
  if (!edge || edge.interpolated || edge.targetHandle === "body" || edge.source === previewId || edge.target === previewId) return;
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
      return input.node.socket?.owner > operation.helperIndex
        && !operation.outside?.includes(input.node.socket.owner) && operation.wireType === input.type ? source : undefined;
    }
    if (!operation.wireInput || operation.outputs[0].type !== input.type) return;
    if (!insertionMatches(operation, source.stage, input.stage, sockets.trace, operation.movingId)) return;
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

function wireDrop(graph, snapshot, insert, feedback = () => {}) {
  const document = graph.ownerDocument;
  let active;
  let highlighted;
  function clear() {
    highlighted?.classList.remove("wire-drop-target");
    highlighted = undefined;
    if (active?.hit) {
      active.hit = undefined;
      feedback();
    }
  }
  function end() {
    clear();
    active = undefined;
    graph.classList.remove("dragging-wire-node");
    graph.classList.remove("nowheel");
  }
  function begin(operation, paletteName) {
    end();
    const state = snapshot();
    if (!state) return beginLayout();
    active = { version: state.version, epoch: state.epoch, operation, paletteName };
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
    if (!source) {
      clear();
      return;
    }
    const { operation, paletteName } = active;
    const moveOnly = !paletteName && !!event.altKey;
    const group = moveOnly ? undefined : nearest.group;
    if (highlighted !== group) {
      highlighted?.classList.remove("wire-drop-target");
      highlighted = group;
      highlighted?.classList.add("wire-drop-target");
    }
    const input = state.sockets.inputs.get(nearest.edge.targetHandle);
    active.hit = { source, edge: nearest.edge, operation, paletteName, moveOnly, input, x, y };
    feedback(active.hit);
    return active.hit;
  }
  function finish(event) {
    const shown = active?.hit;
    const hit = move(event);
    // A canceled gesture can still receive React Flow's final pointer-up.
    // Only a live drag that missed the wires may change the layout.
    if (!active) return "canceled";
    end();
    if (!hit || hit.moveOnly || shown?.moveOnly) return "move";
    // A final pointer-up can land on a different branch at a crossing.
    // Do not apply a change the user never saw highlighted.
    if (!shown || !sameWire(shown.edge, hit.edge)) return "canceled";
    insert(hit);
    return "inserted";
  }
  document.defaultView.addEventListener("blur", end);
  function modifier(event) {
    if (event.key === "Escape" && event.type === "keydown") return end();
    if (event.key !== "Alt" || event.repeat || !active?.hit || active.paletteName) return;
    // Re-evaluate a stationary pointer when Alt/Option changes mid-drag.
    const { x, y } = active.hit;
    move({ clientX: x, clientY: y, altKey: event.type === "keydown" });
  }
  document.defaultView.addEventListener("keydown", modifier);
  document.defaultView.addEventListener("keyup", modifier);
  return { begin, beginLayout, move, clear, end, finish };
}

module.exports = { wireTarget, wireDrop };
