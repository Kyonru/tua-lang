"use strict";

function sectionKey(section) {
  return section.layoutKey || (section.lines?.[0]?.id ? "line:" + section.lines[0].id : "label:" + section.label);
}

function normalizeLayout(value) {
  if (!Array.isArray(value)) return [];
  const entries = new Map();
  for (const row of value.slice(-200)) {
    if (!row || typeof row.key !== "string" || row.key.length > 512 || !row.key) continue;
    const entry = { key: row.key };
    if (Number.isFinite(row.x) && Number.isFinite(row.y)) {
      entry.x = Math.max(-100000, Math.min(100000, row.x));
      entry.y = Math.max(-100000, Math.min(100000, row.y));
    }
    if (typeof row.group === "string" && row.group.trim()) entry.group = row.group.trim().slice(0, 80);
    if (typeof row.color === "string" && /^#[0-9a-f]{6}$/i.test(row.color)) entry.color = row.color.toLowerCase();
    if (Object.keys(entry).length > 1) entries.set(entry.key, entry);
  }
  return [...entries.values()];
}

// Runs in the webview as well as in tests. Retain the original routed layout
// until a section is positioned by the author.
function arrangedGraph(nodes, originalEdges, layout, dragged = false) {
  const rows = new Map(layout.map(row => [row.key, row]));
  const positioned = nodes.map(node => {
    const row = rows.get(node.data.key);
    const position = row && Number.isFinite(row.x) ? { x: row.x, y: row.y } : node.position;
    return { ...node, position, data: { ...node.data, color: row?.color } };
  });
  const byId = new Map(positioned.map(node => [node.id, node]));
  const groupMembers = new Map();
  for (const node of positioned) {
    const label = rows.get(node.data.key)?.group;
    if (!label) continue;
    const members = groupMembers.get(label) || [];
    members.push(node);
    groupMembers.set(label, members);
  }
  const boundsFor = list => ({
    x: Math.min(...list.map(node => node.position.x)),
    y: Math.min(...list.map(node => node.position.y)),
    right: Math.max(...list.map(node => node.position.x + node.width)),
    bottom: Math.max(...list.map(node => node.position.y + node.height)),
  });
  const groups = [...groupMembers].map(([label, members], i) => {
    const bounds = boundsFor(members);
    return { id: "group:" + i, type: "dialogueGroup", position: { x: bounds.x - 12, y: bounds.y - 36 },
      width: bounds.right - bounds.x + 24, height: bounds.bottom - bounds.y + 48,
      draggable: false, selectable: false, zIndex: -1, data: { label } };
  });
  const all = [...groups, ...positioned];
  const bounds = boundsFor(all);
  const edges = !dragged && !layout.some(row => Number.isFinite(row.x)) ? originalEdges : originalEdges.map(edge => {
    const source = byId.get(edge.source);
    const target = byId.get(edge.target);
    const sx = source.position.x + source.width;
    const sy = source.position.y + edge.data.sourceOffset;
    const forward = target.position.x > sx + 52;
    const tx = target.position.x + (forward ? 0 : target.width);
    const ty = target.position.y + edge.data.targetOffset;
    const lane = 18 + (edge.data.number % 7) * 7;
    const cx = sx + lane;
    const endX = tx + (forward ? -lane : lane);
    const middleY = forward ? (sy + ty) / 2 : bounds.bottom + 24 + edge.data.number * 5;
    const path = "M " + sx + " " + sy + " H " + cx + " V " + middleY + " H " + endX + " V " + ty + " H " + tx;
    return { ...edge, targetHandle: forward ? "entry-left" : "entry", data: { ...edge.data, path, x: cx, y: (sy + middleY) / 2 } };
  });
  return { nodes: all, edges, bounds: { x: bounds.x - 20, y: bounds.y - 20, width: bounds.right - bounds.x + 40, height: bounds.bottom - bounds.y + 40 + (dragged || layout.some(row => Number.isFinite(row.x)) ? edges.length * 5 + 30 : 0) } };
}

module.exports = { sectionKey, normalizeLayout, arrangedGraph };
