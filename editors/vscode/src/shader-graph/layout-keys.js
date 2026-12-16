"use strict";

const { createHash } = require("node:crypto");
const digest = (scope, kind, syntax) => createHash("sha256").update([scope, kind, syntax].join("\0")).digest("hex");
const normalize = text => text.replace(/\b[0-9][.0-9a-z]*/gi, "#").replace(/\s+/g, "");

// A list or block spans its children. Its first statement is never an
// identity for all of its siblings. Distinguish locals by their declaration.
function syntax(kind, text) {
  if (kind === "statement_list" || kind === "compound_statement") return "";
  if (kind === "function_definition") return normalize(text.split("{", 1)[0]);
  if (["local_declaration", "declarator_list", "declarator"].includes(kind)) {
    return normalize(text.split("=", 1)[0]);
  }
  return normalize(text);
}

function assignKeys(nodes, source, layout, aliases) {
  const counts = new Map();
  const saved = new Set([...Object.keys(layout?.positions || {}), ...(layout?.collapsed || [])]);
  const results = new Map();
  const legacy = [];
  const oldCounts = new Map();
  for (const node of nodes) {
    const text = source.slice(node.start, node.end);
    const scope = nodes[node.parent]?.key || "";
    node.key = digest(scope, node.kind, syntax(node.kind, text));
    counts.set(node.key, (counts.get(node.key) || 0) + 1);
    // A unique initializer can keep its note through a local rename.
    // Include nested operations inside the initializer (compact view folds
    // parentheses). Repeated formulas use the ordinary declaration key.
    const parent = nodes[node.parent];
    if (node.socket?.local != null || parent?.detailKey) {
      const root = parent?.detailKey || nodes[node.socket.owner]?.key;
      node.detailKey = digest(root, "note:" + node.kind, syntax(node.kind, text));
      results.set(node.detailKey, (results.get(node.detailKey) || 0) + 1);
    }
    if (saved.size) {
      const line = text.trimStart().split(/\r?\n/, 1)[0];
      const old = node.kind === "function_definition" ? line.split("{", 1)[0].trimEnd()
        : line.replace(/\b[0-9][.0-9a-z]*/gi, "#").slice(0, 160);
      const key = digest(legacy[node.parent] || "", node.kind, old);
      legacy.push(key);
      if (saved.has(key)) oldCounts.set(key, (oldCounts.get(key) || 0) + 1);
    }
  }
  const occurrences = new Map();
  nodes.forEach((node, i) => {
    if (counts.get(node.key) !== 1) {
      // Identical sibling calculations still have distinct input slots.
      // Keep their layout automatic but distinguish their notes in source order.
      const occurrence = occurrences.get(node.key) || 0;
      occurrences.set(node.key, occurrence + 1);
      node.detailKey = digest(node.key, "occurrence", String(occurrence));
      node.key = undefined;
    } else if (oldCounts.get(legacy[i]) === 1 && !counts.has(legacy[i])) {
      aliases.set(legacy[i], node.key);
    }
    if (node.key && results.get(node.detailKey) !== 1) node.detailKey = node.key;
    if (node.detailKey && layout?.annotations?.[node.detailKey]) {
      node.annotation = layout.annotations[node.detailKey];
    }
  });
}

// Upgrade only uniquely matched entries. Opening a graph never writes the sidecar.
function migrateKeys(layout, aliases) {
  if (!aliases?.size) return layout;
  for (const [old, key] of aliases) {
    if (!Object.hasOwn(layout.positions, old)) continue;
    layout.positions[key] ??= layout.positions[old];
    delete layout.positions[old];
  }
  layout.collapsed = [...new Set(layout.collapsed.map(key => aliases.get(key) || key))];
  return layout;
}

module.exports = { assignKeys, migrateKeys };
