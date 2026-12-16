"use strict";

function sameWire(edge, other) {
  return edge.id === other.id && edge.source === other.source && edge.sourceHandle === other.sourceHandle
    && edge.target === other.target && edge.targetHandle === other.targetHandle;
}

// Follow the rendered wires, including folded locals, drafts and preview
// detours. Never turn around at a fork or merge into a sibling's inputs.
function paths(model, { root, branch, wire }) {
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
  const active = branch && direct.length > 1 ? direct.find(edge => sameWire(edge, branch)) : undefined;
  const cards = new Map();
  const wires = new Map();
  function walk(index, endpoint, direction, start) {
    const seen = new Set([start]);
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
  // On a picked wire, walk away from its two ends. Starting both walks
  // at the producer would also include every other use of that output.
  walk(incoming, "source", "upstream", wire ? wire.source : root);
  walk(outgoing, "target", "downstream", wire ? wire.target : root);
  return { nodes, direct, active, cards, wires };
}

function traceConnections(model, branch) {
  const selected = model.nodes.filter(node => node.selected);
  const plain = { model, direct: [] };
  if (selected.length !== 1) return plain;
  const { nodes, direct, active, cards, wires } = paths(model, { root: selected[0].id, branch });
  if (!direct.length) return plain;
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

// Resolve against the displayed projection, including offscreen cards.
// Framing a tap or pin must never change selection to obtain its paths.
function frameIds({ model, active }, { preview, selectedWire } = {}) {
  if (preview) {
    const card = model.nodes.find(node => node.type === "code");
    if (!card?.data.canFrame) return [];
    const root = card.data.connected ? card.id : card.data.target.id;
    const branch = model.nodes.some(node => node.selected && node.id === root) ? active : undefined;
    const { cards } = paths(model, { root, branch });
    return [...new Set([card.id, root, ...cards.keys()])];
  }
  if (selectedWire) {
    const wire = model.edges.find(edge => sameWire(edge, selectedWire));
    if (!wire) return [];
    const { cards } = paths(model, { wire });
    return [...new Set([wire.source, wire.target, ...cards.keys()])];
  }
  return model.nodes.filter(node => node.selected || node.domAttributes?.["data-trace"]).map(node => node.id);
}

// Filter edges as well as endpoints. Two visible cards can share several
// wires, only one of which belongs to the stepped branch.
function isolateBranch(model, { root, branch }) {
  const { nodes, cards, wires, active } = paths(model, { root, branch });
  if (!nodes.has(root) || (branch && !active)) return;
  const visible = model.nodes.filter(node => node.id === root || cards.has(node.id));
  const edges = model.edges.filter(edge => wires.has(edge.id));
  const diagnostics = model.nodes.reduce((count, { id, data }) =>
    id === root || cards.has(id) ? count : count + (data.node?.diagnostics?.length || 0), 0);
  return {
    model: { ...model, nodes: visible, edges },
    hidden: { cards: model.nodes.length - visible.length, wires: model.edges.length - edges.length, diagnostics },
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

// Follow the visible compact edges. A stepped wire takes precedence over
// the last hop, so returning through a fork visits the same branch.
function neighbor(edges, id, downstream, active, previous) {
  const [start, end] = downstream ? ["source", "target"] : ["target", "source"];
  const choices = edges.filter(edge => edge[start] === id && edge[end] !== id);
  return (choices.find(edge => edge.id === active?.id)
    || choices.find(edge => edge[end] === previous) || choices[0])?.[end];
}

module.exports = { isolateBranch, neighbor, traceConnections, frameIds, destination, sameWire };
