"use strict";

const { declarationName } = require("./values");

// Index the snapshot once per redraw. Names describe the declaration that
// owns a value. Only resolved references may appear in the use list.
function controlGroups(nodes) {
  const runtime = { id: "runtime", title: "Runtime inputs", rows: [] };
  const defaults = { id: "defaults", title: "Local defaults", rows: [] };
  const macros = { id: "macros", title: "Number macros", rows: [] };
  const textures = { id: "textures", title: "Textures", rows: [] };
  const parts = new Map();
  const sprites = new Map();
  for (const [index, node] of nodes.entries()) {
    if (nodes[node.parent]?.kind === "declarator" && node.kind !== "comment") {
      if (!parts.has(node.parent)) parts.set(node.parent, []);
      parts.get(node.parent).push(node);
    }
    const fn = nodes[node.socket?.owner]?.function;
    if (node.kind === "parameter_declaration" && node.parameterIndex === 1
        && fn?.name === "effect" && fn.inputTypes[1] === "Image") {
      sprites.set(index, { name: fn.inputs[1], uses: [] });
    }
  }
  for (const [index, node] of nodes.entries()) {
    const source = node.socket?.flow?.[0];
    if (node.kind === "identifier") sprites.get(source)?.uses.push(index);
    const sprite = sprites.get(index);
    // A card's color can join numbers that already have rows of their own.
    if ((!node.control || node.control.color_only) && !sprite) continue;
    const { ty, tokens, uses } = sprite ? { ty: "Image", tokens: [], uses: sprite.uses } : node.control;
    const define = nodes[node.parent]?.kind === "preproc_def";
    const group = ty === "Image" ? textures : define ? macros : node.uniform ? runtime : defaults;
    const name = sprite?.name || define && nodes[node.parent + 1].label || node.uniform?.name || node.recipe?.label || node.wire?.name
      || declarationName(parts.get(node.parent), node);
    const label = name || node.label;
    const line = "L" + (node.range.start.line + 1);
    const kind = sprite ? "sprite" : node.uniform ? (node.uniform.external ? "extern" : "uniform") : define ? "#define macro" : "literal GLSL";
    const search = [label, group.title, kind, ty, node.uniform?.type, line, node.label, ...tokens].join(" ").toLowerCase();
    group.rows.push({ node, label, line, ty, search, uses, sprite: !!sprite, named: !!name });
  }
  defaults.rows.sort((a, b) => Number(b.named) - Number(a.named) || Number(!!b.node.recipe) - Number(!!a.node.recipe));
  return [runtime, macros, defaults, textures].filter(group => group !== macros || macros.rows.length);
}

function filterGroups(groups, query) {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
  return groups.map(group => ({
    ...group, rows: group.rows.filter(row => terms.every(term => row.search.includes(term))),
  })).filter(group => group.rows.length);
}

// The webview's offsets are VS Code UTF-16 offsets. Keep the snippet short
// even if the entire shader is on one line.
function useContext(source, use) {
  const left = source.slice(Math.max(0, use.start - 65), use.start).split(/\r?\n/).at(-1).trimStart();
  const right = source.slice(use.end, use.end + 65).split(/\r?\n/)[0].trimEnd();
  return {
    before: left.length > 64 ? "…" + left.slice(-64) : left,
    value: source.slice(use.start, use.end),
    after: right.length > 64 ? right.slice(0, 64) + "…" : right,
  };
}

module.exports = { controlGroups, filterGroups, useContext };
