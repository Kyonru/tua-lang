"use strict";

function stageMatches(a, b) {
  return !!a && !!b && (a === "any" || b === "any" || a === b);
}

// Share reachability between the socket picker, drag checks and controller.
// A generic operation inherits restrictions from its upstream values. An
// input replacement must also satisfy downstream users, excluding its old edge.
function draftConstraints(cards, nodes, version) {
  const sources = new Map(nodes.map(node => [node.id, node]));
  const drafts = new Map(cards.map(card => [card.id, card]));
  const consumers = new Map();
  for (const card of cards) {
    for (const { from } of Object.values(card.links || {})) {
      if (!drafts.has(from)) continue;
      if (!consumers.has(from)) consumers.set(from, new Set());
      consumers.get(from).add(card.id);
    }
  }
  function trace(id, replacing) {
    const upstream = new Set();
    const stages = new Set();
    let unresolved = false;
    function visit(key) {
      if (upstream.has(key)) return;
      upstream.add(key);
      const card = drafts.get(key);
      const stage = card?.op.stage || sources.get(key)?.socket?.stage;
      if (stage && stage !== "any") stages.add(stage);
      for (const [port, link] of Object.entries(card?.links || {})) {
        if (key === id && replacing === port) continue;
        if (link.missing) {
          unresolved = true;
        } else if (version != null && link.documentVersion != null && version !== link.documentVersion) {
          if (replacing == null) stages.add("stale");
        } else visit(link.from);
      }
    }
    visit(id);
    if (replacing != null) {
      const downstream = new Set([id]);
      for (const key of downstream) {
        for (const user of consumers.get(key) || []) {
          downstream.add(user);
          visit(user);
        }
      }
    }
    const stage = stages.size > 1 || stages.has("stale") ? undefined : stages.values().next().value || "any";
    return { upstream, stage, unresolved };
  }
  return trace;
}

module.exports = { draftConstraints, stageMatches };
