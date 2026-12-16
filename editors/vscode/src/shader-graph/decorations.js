"use strict";

const stableKey = key => typeof key === "string" && /^[a-f0-9]{64}$/.test(key);
const labelOK = label => typeof label === "string" && label.length <= 80 && !!label.trim() && !/[\r\n]/.test(label);
const extent = n => Number.isInteger(n) && n >= 0 && n <= 4000;
const sameMembers = (a, b) => a.members.length === b.members.length && a.members.every((key, i) => b.members[i] === key);

function validFrame(frame) {
  return labelOK(frame?.label) && extent(frame.extraX) && extent(frame.extraY) &&
    Array.isArray(frame.members) && frame.members.length > 0 && frame.members.length <= 512 &&
    frame.members.every((key, i) => stableKey(key) && (!i || key > frame.members[i - 1]));
}

function cleanFrames(data) {
  if (!Array.isArray(data)) return {};
  const items = data.slice(0, 128).filter(validFrame);
  const frames = items.filter(a => !items.some(b => a !== b && sameMembers(a, b)))
    .map(({ label, members, extraX, extraY }) => ({ label, members, extraX, extraY }));
  return frames.length ? { frames } : {};
}

function changeFrame(layout, previous, next) {
  const frames = layout.frames || [];
  if ((previous && !validFrame(previous)) || (next && !validFrame(next)) || (!next && !previous) ||
      (previous && next && !sameMembers(previous, next))) throw Error("Invalid frame.");
  const found = frames.find(f => sameMembers(f, previous || next));
  if (found?.label !== previous?.label || found?.extraX !== previous?.extraX || found?.extraY !== previous?.extraY) {
    throw Error("This frame changed in another view. Review the current layout.");
  }
  const updated = frames.filter(f => f !== found);
  if (next) updated.push(next);
  if (updated.length > 128) throw Error("The frame limit has been reached.");
  if (updated.length) layout.frames = updated;
  else delete layout.frames;
}

function visibleFrames(frames, nodes) {
  if (!frames?.length) return [];
  const keyed = new Map();
  for (const node of nodes) {
    const key = node.type === "draft" ? node.id : node.data.node?.key;
    if (key) keyed.set(key, keyed.has(key) ? null : node);
  }
  return frames.flatMap(frame => {
    const cards = frame.members.map(key => keyed.get(key));
    if (!cards.every(Boolean)) return [];
    const x = Math.min(...cards.map(n => n.position.x)) - 22;
    const y = Math.min(...cards.map(n => n.position.y)) - 50;
    const width = Math.max(...cards.map(n => n.position.x + n.width)) - x + 22 + frame.extraX;
    const height = Math.max(...cards.map(n => n.position.y + n.height)) - y + 22 + frame.extraY;
    return [{ frame, ids: cards.map(n => n.id), x, y, width, height }];
  });
}


// A route key is only a lookup into edges the projection already produced.
// Include the operand as well as the consumer to distinguish parallel uses.
function routeKeys(cards, edges, nodes) {
  const owners = new Map(cards.map(card => [card.id, card.data.node.key]));
  const inputs = new Map(nodes.map(n => [n.id, n.key]));
  const keys = new Map();
  const seen = new Map();
  for (const edge of edges) {
    const parts = [owners.get(edge.source), owners.get(edge.target), inputs.get(edge.targetHandle)];
    if (edge.targetHandle !== edge.id || !parts.every(stableKey)) continue;
    const key = [...parts, edge.sourceHandle || "out"].join(":");
    if (!validRouteKey(key)) continue;
    if (seen.has(key)) keys.delete(seen.get(key));
    else keys.set(edge.id, key);
    seen.set(key, edge.id);
  }
  return keys;
}

function validRouteKey(key) {
  return typeof key === "string" && /^(?:[0-9a-f]{64}:){3}[a-zA-Z0-9_]{1,80}$/.test(key);
}

function cleanRoute(route) {
  if (route?.label !== undefined && !labelOK(route.label)) return;
  const item = {};
  if (route?.bend !== undefined) {
    const { x, y } = route.bend || {};
    if (![x, y].every(n => Number.isInteger(n) && Math.abs(n) <= 1e7)) return;
    item.bend = { x, y };
  }
  if (route?.label) item.label = route.label;
  return item.bend || item.label ? item : undefined;
}

function cleanRoutes(data) {
  if (!data || typeof data !== "object" || Array.isArray(data)) return {};
  const routes = {};
  for (const [key, value] of Object.entries(data)) {
    const item = cleanRoute(value);
    if (validRouteKey(key) && item) routes[key] = item;
  }
  return Object.keys(routes).length ? { routes } : {};
}

function changeRoute(layout, key, previous, next, live) {
  if (!validRouteKey(key) || !key.split(":").slice(0, 3).every(k => live.has(k))) {
    throw Error("Select a wire with stable endpoints.");
  }
  const current = layout.routes?.[key];
  if (JSON.stringify(current) !== JSON.stringify(previous)) throw Error("The wire changed in another view. Select it again.");
  if (next) {
    const item = cleanRoute(next);
    if (!item) throw Error("Invalid wire decoration.");
    layout.routes ??= {};
    layout.routes[key] = item;
  } else if (current) {
    delete layout.routes[key];
    if (!Object.keys(layout.routes).length) delete layout.routes;
  }
}

module.exports = { cleanFrames, changeFrame, visibleFrames, routeKeys, cleanRoutes, changeRoute };
