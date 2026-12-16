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
    const operation = entry.title || node.label;
    const title = node.annotation?.label || operation;
    const owner = owners[entry.sourceIndex] || (isDraft ? "Draft" : "Global");
    const line = node.range?.start.line + 1;
    const label = name && name !== title ? title + " · " + name : title;
    const names = [name, title, operation].filter(Boolean);
    const aliases = entry.expanded ? [] : (entry.aliases || []).map(alias => ({
      name: normalize(alias.name), expression: normalize(alias.value.label), source: alias.node,
      label: title + "." + alias.channel.toUpperCase() + " · " + alias.name,
      location: owner + " · L" + (alias.node.range.start.line + 1),
    }));
    // A function or statement can span the entire graph. Its body would
    // duplicate every match and make indexing nested expressions quadratic.
    const expression = !isDraft && !node.function && node.end - node.start <= 2048
      ? sourceText.slice(node.start, node.end) : node.label;
    return {
      id: node.id, node, label, location: isDraft ? "Draft" : owner + " · L" + line,
      aliases, names: names.map(normalize),
      text: normalize([label, operation, node.annotation?.description, owner, expression, ...aliases.map(a => a.source.label)].join(" ")),
      expression: normalize(expression),
    };
  });
}

function normalize(value) {
  return (value || "").trim().toLowerCase().replace(/\s+/g, " ");
}

function findCards(index, input) {
  const query = normalize(input);
  if (!query) return [];
  const words = query.split(" ");
  const exact = [], starts = [], contains = [];
  for (const card of index) {
    const alias = card.aliases.find(a => a.name === query || a.expression === query);
    if (card.names.includes(query) || card.expression === query) exact.push(card);
    else if (alias) exact.push({ ...card, ...alias });
    else if (card.names.some(name => name.startsWith(query))) starts.push(card);
    else if (words.every(word => card.text.includes(word))) contains.push(card);
  }
  // An exact node name wins over incidental mentions in consumers.
  // For example "Wave" finds the calls and "p" finds the subtraction.
  const order = (a, b) => ((a.source || a.node).start ?? Infinity) - ((b.source || b.node).start ?? Infinity);
  return exact.length ? exact.sort(order) : starts.sort(order).concat(contains.sort(order));
}

module.exports = { indexCards, findCards };
