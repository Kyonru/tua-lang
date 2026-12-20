"use strict";

function stageMatches(a, b) {
  return !!a && !!b && a !== "none" && b !== "none" && (a === "any" || b === "any" || a === b);
}

// A number macro exists from its #define to the end of the file, or of the
// stage block that holds it. One inside another condition has no stage: it may
// be missing where a wire would read it.
function macroStage(nodes, define) {
  const name = /^\s*#\s*define\s+(\w+)/.exec(define.label)?.[1];
  let at = define.parent;
  while (at != null) {
    const block = nodes[at];
    const [, kind, guard] = /^\s*#\s*(ifn?def)\s+(\w+)/.exec(block?.label) || [];
    if (kind === "ifdef" && (guard === "VERTEX" || guard === "PIXEL")) return guard.toLowerCase();
    // `#ifndef PI` around `#define PI` always leaves PI defined.
    if (kind !== "ifndef" || guard !== name) return "none";
    at = block.parent;
  }
  return "any";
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
  function trace(id, replacing, moving = false) {
    const upstream = new Set();
    const stages = new Set();
    let unresolved = false;
    function visit(key) {
      if (upstream.has(key)) return;
      upstream.add(key);
      const card = drafts.get(key);
      const source = sources.get(key);
      const define = source?.macroType ? source : nodes[source?.constant];
      const stage = card?.op.stage || (define ? macroStage(nodes, define) : source?.socket?.stage);
      if (stage && stage !== "any") stages.add(stage);
      for (const [port, link] of Object.entries(card?.links || {})) {
        if (key === id && replacing === port) continue;
        if (link.missing) {
          unresolved = true;
        } else if (version != null && link.documentVersion != null && version !== link.documentVersion) {
          if (replacing == null || moving) stages.add("stale");
        } else visit(link.from);
      }
    }
    visit(id);
    if (replacing != null && !moving) {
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

// The old primary input and former consumers stay behind on a move.
// Retained secondary inputs still constrain both ends of the new wire.
function insertionMatches(op, from, to, trace, movingId) {
  const stage = movingId == null ? op.stage : trace(movingId, op.wireInput, true).stage;
  return stageMatches(from, to) && stageMatches(stage, from) && stageMatches(stage, to);
}

module.exports = { macroStage, draftConstraints, stageMatches, insertionMatches };
