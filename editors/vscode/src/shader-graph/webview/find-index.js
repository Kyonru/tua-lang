"use strict";

// Index the projection, including virtualized cards. The server's parent
// indices and ranges are authoritative even when compact mode folds a local.
function indexCards(entries, nodes, sourceText) {
  const owners = [];
  nodes.forEach((node, i) => {
    owners[i] = node.function?.name || owners[node.parent];
  });
  return entries.map(entry => {
    const { node } = entry;
    const isDraft = node.kind === "draft";
    const name = entry.resultName || node.resultName || node.uniform?.name || node.wire?.name;
    const title = entry.title || node.label;
    const owner = owners[entry.sourceIndex] || (isDraft ? "Draft" : "Global");
    const line = node.range?.start.line + 1;
    const label = name && name !== title ? title + " · " + name : title;
    const names = [name, title, ...(entry.aliases || []).map(a => a.node.wire?.name)].filter(Boolean);
    // A function or statement can span the entire graph. Its body would
    // duplicate every match and make indexing nested expressions quadratic.
    const expression = !isDraft && !node.function && node.end - node.start <= 2048
      ? sourceText.slice(node.start, node.end) : node.label;
    return {
      id: node.id, node, label, location: isDraft ? "Draft" : owner + " · L" + line,
      names: names.map(normalize),
      text: normalize([label, owner, expression, ...names, ...(entry.aliases || []).map(a => a.node.label)].join(" ")),
      expression: normalize(expression),
    };
  });
}

function normalize(value) {
  return value.trim().toLowerCase().replace(/\s+/g, " ");
}

function findCards(index, input) {
  const query = normalize(input);
  if (!query) return [];
  const words = query.split(" ");
  const exact = [], starts = [], contains = [];
  for (const card of index) {
    if (card.names.includes(query) || card.expression === query) exact.push(card);
    else if (card.names.some(name => name.startsWith(query))) starts.push(card);
    else if (words.every(word => card.text.includes(word))) contains.push(card);
  }
  // An exact node name wins over incidental mentions in consumers.
  // For example "Wave" finds the calls and "p" finds the subtraction.
  const order = (a, b) => (a.node.start ?? Infinity) - (b.node.start ?? Infinity);
  return exact.length ? exact.sort(order) : starts.sort(order).concat(contains.sort(order));
}

module.exports = { indexCards, findCards };
