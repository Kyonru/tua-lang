"use strict";

function sectionKey(section) {
  return section.layoutKey || (section.lines?.[0]?.id ? "line:" + section.lines[0].id : "label:" + section.label);
}

function routeLayoutKey(section, route) {
  const line = section.lines?.[route.line];
  const choice = line?.choices?.[route.choice];
  const owner = route.kind === "choice"
    ? choice?.id || sectionKey(section) + ":" + route.line + ":" + route.choice
    : route.kind === "fallback" ? line?.id || sectionKey(section) : sectionKey(section);
  return "route:" + route.kind + ":" + owner;
}

function normalizeLayout(value) {
  if (!Array.isArray(value)) return [];
  const entries = new Map();
  for (const row of value.slice(-200)) {
    if (!row || typeof row.key !== "string" || row.key.length > 512 || !row.key) continue;
    const entry = { key: row.key };
    if (row.key.startsWith("route:")) {
      const route = row.routing;
      if (route && [route.sourceX, route.middleY, route.targetX].every(Number.isFinite)) {
        const bound = value => Math.max(-100000, Math.min(100000, value));
        entry.routing = { sourceX: bound(route.sourceX), middleY: bound(route.middleY), targetX: bound(route.targetX) };
      }
      if (entry.routing) entries.set(entry.key, entry);
      continue;
    }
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

// Preserve outward-facing endpoints while authors position the three
// interior segments. The coordinates are in graph space (independent of zoom).
function routedDialogueEdge(geometry, routing = geometry) {
  const { sx, sy, tx, ty, targetLeft } = geometry;
  const sourceX = Math.max(sx + 12, routing.sourceX);
  const targetX = targetLeft ? Math.min(tx - 12, routing.targetX) : Math.max(tx + 12, routing.targetX);
  const middleY = routing.middleY;
  return {
    routing: { sourceX, targetX, middleY },
    path: "M " + sx + " " + sy + " H " + sourceX + " V " + middleY + " H " + targetX + " V " + ty + " H " + tx,
    x: (sourceX + targetX) / 2,
    y: middleY,
  };
}

// Runs in the webview as well as in tests. Retain the original routed layout
// until a section is positioned by the author. The serialized call supplies
// routeShape explicitly so the production bundle can rename local functions.
function arrangedGraph(nodes, originalEdges, layout, dragged = false, routeShape = routedDialogueEdge) {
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
  const repositioned = dragged || layout.some(row => Number.isFinite(row.x));
  const edges = originalEdges.map(edge => {
    const manual = rows.get(edge.data.routeKey)?.routing;
    if (!repositioned && !manual) return edge;
    let geometry = edge.data.geometry;
    let targetHandle = edge.targetHandle;
    if (repositioned) {
      const source = byId.get(edge.source);
      const target = byId.get(edge.target);
      const sx = source.position.x + source.width;
      const sy = source.position.y + edge.data.sourceOffset;
      const forward = target.position.x > sx + 52;
      const tx = target.position.x + (forward ? 0 : target.width);
      const ty = target.position.y + edge.data.targetOffset;
      const original = edge.data.geometry;
      const sourceLane = Math.max(18, original.sourceX - original.sx);
      const targetLane = Math.max(18, Math.abs(original.targetX - original.tx));
      const cx = sx + sourceLane;
      const endX = tx + (forward ? -targetLane : targetLane);
      const topRoute = original.middleY < Math.min(original.sy, original.ty);
      const middleY = forward ? (topRoute ? bounds.y - 24 - edge.data.number * 12 : (sy + ty) / 2)
        : bounds.bottom + 24 + edge.data.number * 12;
      geometry = { sx, sy, tx, ty, targetLeft: forward, sourceX: cx, targetX: endX, middleY };
      targetHandle = forward ? "entry-left" : "entry";
    }
    const routed = routeShape(geometry, manual || geometry);
    return { ...edge, targetHandle, data: { ...edge.data, ...routed, geometry, manual: !!manual } };
  });
  for (const edge of edges) {
    if (!edge.data.routing) continue;
    const { sourceX, targetX, middleY } = edge.data.routing;
    bounds.x = Math.min(bounds.x, sourceX, targetX);
    bounds.right = Math.max(bounds.right, sourceX, targetX);
    bounds.y = Math.min(bounds.y, middleY);
    bounds.bottom = Math.max(bounds.bottom, middleY);
  }
  return { nodes: all, edges, bounds: { x: bounds.x - 20, y: bounds.y - 20, width: bounds.right - bounds.x + 40, height: bounds.bottom - bounds.y + 40 + (repositioned ? edges.length * 5 + 30 : 0) } };
}

module.exports = { sectionKey, routeLayoutKey, normalizeLayout, routedDialogueEdge, arrangedGraph };
