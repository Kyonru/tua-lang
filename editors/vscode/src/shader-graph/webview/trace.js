"use strict";

function sameWire(edge, other) {
  return edge.id === other.id && edge.source === other.source && edge.sourceHandle === other.sourceHandle
    && edge.target === other.target && edge.targetHandle === other.targetHandle;
}

// Follow the rendered wires, including folded locals, drafts and preview
// detours. Never turn around at a fork or merge into a sibling's inputs.
function traceConnections(model, branch) {
  const selected = model.nodes.filter(node => node.selected);
  const plain = { model, direct: [] };
  if (selected.length !== 1) return plain;
  const root = selected[0].id;
  const nodes = new Map(model.nodes.map(node => [node.id, node]));
  const incoming = new Map();
  const outgoing = new Map();
  for (const edge of model.edges) {
    if (!nodes.has(edge.source) || !nodes.has(edge.target)) continue;
    if (!incoming.has(edge.target)) incoming.set(edge.target, []);
    if (!outgoing.has(edge.source)) outgoing.set(edge.source, []);
    incoming.get(edge.target).push(edge);
    outgoing.get(edge.source).push(edge);
  }
  const direct = [...(outgoing.get(root) || []), ...(incoming.get(root) || [])];
  if (!direct.length) return plain;
  const active = branch && direct.length > 1 ? direct.find(edge => sameWire(edge, branch)) : undefined;
  const cards = new Map();
  const wires = new Map();
  function walk(index, endpoint, direction) {
    const seen = new Set([root]);
    for (const id of seen) {
      for (const edge of index.get(id) || []) {
        if (active && id === root && edge !== active) continue;
        wires.set(edge.id, direction);
        const next = edge[endpoint];
        if (next === root) continue;
        cards.set(next, direction);
        seen.add(next);
      }
    }
  }
  walk(incoming, "source", "upstream");
  walk(outgoing, "target", "downstream");
  function mark(item, direction) {
    return { ...item, domAttributes: { ...item.domAttributes, "data-trace": direction } };
  }
  return {
    direct, active,
    label: active && describe(active, nodes),
    model: {
      ...model,
      nodes: model.nodes.map(node => cards.has(node.id) ? mark(node, cards.get(node.id)) : node),
      edges: model.edges.map(edge => mark(edge, wires.get(edge.id) || "other")),
    },
  };
}

function cardName(data) {
  return data.title || data.node?.label || "Code Preview";
}

function destination(edge, target) {
  const input = target.ports?.find(port => port.id === edge.targetHandle)
    || target.node?.op?.inputs.find(port => edge.targetHandle === edge.target + ":" + port.id);
  return cardName(target) + (input?.label ? " · " + input.label : "");
}

function describe(edge, nodes) {
  const source = nodes.get(edge.source).data;
  const target = nodes.get(edge.target).data;
  const output = (source.outputs || source.node?.op?.outputs)?.find(port => port.id === edge.sourceHandle);
  const from = cardName(source) + (output?.label ? "." + output.label : "");
  return from + " → " + destination(edge, target);
}

module.exports = { traceConnections, destination, sameWire };
