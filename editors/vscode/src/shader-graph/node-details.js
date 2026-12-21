"use strict";

const labelLimit = 80;
const descriptionLimit = 1500;
const validKey = key => typeof key === "string" && /^[a-f0-9]{64}$/.test(key);

function cleanDetails(value) {
  if (!value || typeof value.label !== "string" || typeof value.description !== "string"
      || value.label.length > labelLimit || value.description.length > descriptionLimit
      || /[\x00-\x1f\x7f]/.test(value.label) || /[\x00-\x08\x0b-\x1f\x7f]/.test(value.description)) return;
  return { label: value.label.trim(), description: value.description.trim() };
}

function cleanAnnotations(data) {
  const result = {};
  for (const [key, value] of Object.entries(data || {})) {
    if (!validKey(key)) continue;
    const details = cleanDetails(value);
    if (details?.label || details?.description) result[key] = details;
  }
  return Object.keys(result).length ? { annotations: result } : {};
}

// Compare just this card against the latest sidecar, so edits in other
// splits to different cards, positions or disclosure state can still merge.
function updateDetails(layout, key, { previous, details }) {
  const next = cleanDetails(details);
  if (!validKey(key) || !next) throw Error("Invalid node details.");
  const saved = layout.annotations?.[key];
  if (saved?.label !== previous?.label || saved?.description !== previous?.description) {
    throw Error("Node details changed in another view. Review the current label and description.");
  }
  if (next.label || next.description) {
    layout.annotations ??= {};
    layout.annotations[key] = next;
  } else if (saved) {
    delete layout.annotations[key];
    if (!Object.keys(layout.annotations).length) delete layout.annotations;
  }
}

// Use the same server-provided initializer index as the result field
// on the card. A label or a local-looking snippet is never a binding.
function renameTarget(entry, nodes) {
  const { node } = entry;
  if (node.op) {
    if (canNameDraft(node.op)) return { kind: "draft", name: node.resultName || "" };
    return;
  }
  const source = entry.outputSource || node;
  const target = source.socket?.local != null ? source : nodes[source.socket?.binding];
  const declaration = nodes[target?.socket?.local];
  if (declaration?.kind === "identifier") {
    return { kind: "local", name: declaration.label, target };
  }
  const uniform = source.uniform ? source : nodes[source.uniformSource];
  if (uniform?.uniform && uniform.control
      && (uniform.uniform.shadowed || []).every(index => uniform.uniform.outside?.includes(index))) {
    return { kind: "uniform", name: uniform.uniform.name, target: uniform };
  }
}

function canNameDraft(op) {
  const primary = op.outputs[0];
  return !op.love && primary?.id === "out" && /^(float|vec[234])$/.test(primary.type);
}

module.exports = { renameTarget, canNameDraft, labelLimit, descriptionLimit, cleanDetails, cleanAnnotations, updateDetails };
