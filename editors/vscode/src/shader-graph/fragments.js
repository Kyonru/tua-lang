"use strict";

const { Drafts, draftValue, sourceOutputs } = require("./drafts");
const { cleanDetails } = require("./node-details");
const format = "tua.shader-graph";
const limit = 64 * 1024;

function requireValid(ok) {
  if (!ok) throw Error("Invalid or unsupported Shader Graph clipboard fragment.");
}

function record(value, fields) {
  requireValid(value && typeof value === "object" && !Array.isArray(value)
    && (!fields || Object.keys(value).every(key => fields.includes(key))));
}

function fragmentAnnotation(value) {
  if (value === undefined) return;
  record(value, ["label", "description"]);
  const details = cleanDetails(value);
  requireValid(details);
  if (details.label || details.description) return details;
}

// GLSL allows a precision suffix on decimal and exponent literals.
// Draft values use the same spelling without that suffix.
function fragmentValue(port, value) {
  if (typeof value === "string" && /[.eE]/.test(value)) value = value.replace(/[fF]$/, "");
  return draftValue(port, value);
}

function stageParameter(node) {
  if (node?.kind === "parameter_declaration" && ["pixel", "vertex"].includes(node.socket?.stage)
    && Number.isInteger(node.parameterIndex)) return node.socket.stage + "_" + node.parameterIndex;
}

function encode(items, drafts, authored, nodes, version) {
  const sources = new Map(nodes.map(node => [node.id, node]));
  items = items.filter(item => !stageParameter(sources.get(item.id)));
  if (!items.length) throw Error("Select a consumer with the shared shader parameter to copy its branch.");
  const indices = new Map(items.map(({ id }, i) => [id, i]));
  requireValid(indices.size === items.length && items.length > 0 && items.length <= 64);
  const cards = items.map(({ id, x, y }) => {
    const draft = drafts.items.get(id);
    const card = draft || authored.find(n => n.id === id);
    requireValid(card && Number.isFinite(x) && Number.isFinite(y));
    const links = {};
    for (const [key, link] of Object.entries(card.links)) {
      if (link.documentVersion != null && link.documentVersion !== version) throw Error("Repair stale inputs before copying.");
      const { from, output } = link;
      const source = sources.get(from);
      const uniform = link.uniform || source?.uniform?.name;
      const parameter = stageParameter(source);
      links[key] = indices.has(from) ? { from: indices.get(from), output }
        : parameter ? { parameter, output } : uniform ? { uniform, output } : { missing: link.missing || key, output };
    }
    const inputs = drafts.catalog.get(card.operation)?.inputs;
    const values = Object.fromEntries(Object.entries(card.values).map(([key, value]) =>
      [key, fragmentValue(inputs?.find(p => p.id === key), value)]));
    // The server supplies operations. Display details live on the draft or the current layout.
    const annotation = fragmentAnnotation((draft || sources.get(id))?.annotation);
    return { operation: card.operation, values, links, x, y, annotation };
  });
  const text = JSON.stringify({ format, version: 1, cards });
  requireValid(text.length <= limit);
  return text;
}

// Stage the whole paste separately. A bad final edge cannot consume IDs,
// overwrite drafts or leave half a selection behind.
function paste(text, drafts, nodes, version, scope, center) {
  requireValid(typeof text === "string" && text.length <= limit);
  let fragment;
  try { fragment = JSON.parse(text); } catch { requireValid(false); }
  record(fragment, ["format", "version", "cards"]);
  const { cards } = fragment;
  requireValid(fragment.format === format && fragment.version === 1 && Array.isArray(cards)
    && cards.length > 0 && cards.length <= 64);
  if (cards.length + drafts.items.size > 128) throw Error("Connect or discard some drafts first.");
  const stage = new Drafts();
  stage.catalog = drafts.catalog;
  stage.next = drafts.next;
  for (const card of cards) {
    record(card, ["operation", "values", "links", "x", "y", "annotation"]);
    record(card.values);
    record(card.links);
    requireValid([card.x, card.y].every(v => Number.isFinite(v) && Math.abs(v) <= 1e7));
  }
  const offset = axis => {
    if (!center) return 36;
    const values = cards.map(c => c[axis]);
    return center[axis] - (Math.min(...values) + Math.max(...values)) / 2 - (axis === "x" ? 88 : 40);
  };
  const dx = offset("x");
  const dy = offset("y");
  const ids = cards.map(c => stage.change({ type: "place", operation: c.operation, x: c.x + dx, y: c.y + dy }));
  cards.forEach(({ operation, values, links, annotation }, i) => {
    const card = stage.items.get(ids[i]);
    if (annotation !== undefined) card.annotation = fragmentAnnotation(annotation);
    const op = stage.catalog.get(operation);
    const port = key => op.inputs.find(p => p.id === key);
    for (const [input, value] of Object.entries(values)) {
      requireValid(port(input));
      card.values[input] = fragmentValue(port(input), value);
    }
    for (const [input, link] of Object.entries(links)) {
      record(link, ["from", "uniform", "parameter", "missing", "output"]);
      requireValid(Object.keys(link).length === 2 && typeof link.output === "string"
        && !!port(input) && !op.constant);
      const { output } = link;
      let from;
      if (Object.hasOwn(link, "from")) {
        requireValid(Number.isInteger(link.from) && link.from >= 0 && link.from < ids.length);
        from = ids[link.from];
      } else {
        const parameter = Object.hasOwn(link, "parameter");
        if (parameter) requireValid(typeof link.parameter === "string" && /^(pixel_[0-3]|vertex_[01])$/.test(link.parameter));
        const name = link.parameter ?? link.uniform ?? link.missing;
        requireValid(typeof name === "string" && /^[A-Za-z_][A-Za-z_0-9]{0,119}$/.test(name)
          && /^(out|[xyzwrgba]|xy|yx)$/.test(output));
        const matches = nodes.filter(n => {
          const bound = parameter
            ? stageParameter(n) === link.parameter && (scope == null || scope === n.socket.owner)
            : n.uniform && n.uniform.name === link.uniform && (scope == null || !n.uniform.shadowed.includes(scope));
          return bound && sourceOutputs(n).some(p => p.id === output && p.type === port(input).type);
        });
        if (matches.length !== 1) {
          card.links[input] = { missing: name, output };
          continue;
        }
        from = matches[0].id;
      }
      stage.wire({ from, output, target: card.id, input, documentVersion: version, epoch: stage.epoch }, nodes);
    }
  });
  for (const [id, card] of stage.items) drafts.items.set(id, card);
  drafts.next = stage.next;
  drafts.epoch++;
  return ids;
}

module.exports = { encode, paste };
