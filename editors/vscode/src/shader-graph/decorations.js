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

module.exports = { cleanFrames, changeFrame, visibleFrames };
