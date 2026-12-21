"use strict";

// The server supplies complete recipes alongside the operation catalog.
// This map belongs to a single webview. No shader text is generated here.
const templates = new Map();

function configurePresets(items) {
  templates.clear();
  for (const item of items) {
    const { op } = item;
    const controls = new Map(op.inputs.filter(p => p.components || (p.type === "float" && p.default !== "time"))
      .map(p => [p.label, p.default]));
    templates.set(item.symbol, { ...item, controls, name: op.title, category: op.category });
  }
}

function matchesPreset(choice, query) {
  const terms = [choice.name, choice.category, ...choice.op.inputs.flatMap(p => [p.label, p.default])];
  const words = terms.join(" ").replace(/([a-z])([A-Z])/g, "$1 $2").toLowerCase().replaceAll(" ", "");
  return words.includes(query.toLowerCase().replaceAll(" ", ""));
}

module.exports = { templates, configurePresets, matchesPreset };
