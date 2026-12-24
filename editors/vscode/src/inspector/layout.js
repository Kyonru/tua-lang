"use strict";

const number = value => Number.isFinite(value) ? String(Math.round(value * 100) / 100) : "—";
const size = r => `${number(r.width)} × ${number(r.height)}`;
const box = r => `${size(r)} at ${number(r.x)}, ${number(r.y)}`;
const validId = value => Number.isSafeInteger(value) && value > 0;

// Reconstruct only the sampled branches. Never trust an origin supplied by a
// player. The same local mapping and workspace checks apply as for stores.
function readLayouts(sample, describe) {
  if (!sample || !Number.isSafeInteger(sample.frame) || !sample.rows || typeof sample.rows !== "object") return;
  const rows = new Map();
  for (const item of Object.values(sample.rows).slice(0, 80)) {
    if (!validId(item?.id) || rows.has(item.id) || typeof item.kind !== "string" ||
        !Number.isFinite(item.width) || !Number.isFinite(item.height) ||
        (item.parent != null && !rows.has(item.parent))) continue;
    const origin = describe?.({ id: item.id, source: item.source, revision: item.revision, line: item.line, kind: "layouts", constructor: item.kind });
    rows.set(item.id, { ...item, origin });
  }
  const catalogue = Object.values(sample.catalogue || {}).slice(0, 80)
    .filter(item => validId(item?.id) && typeof item.kind === "string")
    .map(item => ({ id: item.id, origin: describe?.({ id: item.id, source: item.source, revision: item.revision, line: item.line, kind: "layouts", constructor: item.kind }) }));
  return {
    guides: Number.isInteger(sample.guides) ? sample.guides : 134,
    state: sample.state, request: sample.request, catalogue, searchLimited: sample.searchLimited === true,
    rows, frame: sample.frame, selected: rows.has(sample.selected) ? sample.selected : undefined,
    picking: sample.picking === true, picked: Number.isSafeInteger(sample.picked) ? sample.picked : 0,
    limited: sample.limited === true, pickLimited: sample.pickLimited === true, detail: sample.detail,
  };
}

function details(prefix, data, origin) {
  if (!data?.target) return [];
  const result = [];
  function row(key, label, description, icon) {
    result.push({ id: prefix + "/" + key, label, description, icon, tooltip: label + " · " + description });
  }
  for (const [axis, dimension] of [["X", "Width"], ["Y", "Height"]]) {
    const excess = data["overflow" + axis];
    if (!(excess > 0)) continue;
    const info = data[dimension.toLowerCase()];
    if (!info) continue;
    const reservation = info.limit === "available";
    const need = reservation ? info.requested : info.required;
    const cause = reservation ? info.mode === "fixed" ? "fixed" : info.minimum === need ? "min" : "preferred" : "content";
    const limit = reservation ? info.available : info.assigned;
    row(axis, `${dimension} +${number(excess)} px`,
      `${number(need)} ${cause} · ${number(limit)} ${reservation ? "free" : info.limit}`, "warning");
  }
  const primary = result.splice(0);
  if (origin) primary.push({
    id: prefix + "/source", label: "Creation site", description: origin.file + ":" + origin.line,
    icon: "go-to-file", command: "tua.inspector.goToSource", arguments: [{ origin }],
  });
  row("target", "Layout", box(data.target), "symbol-ruler");
  if (data.presented && box(data.presented) !== box(data.target)) row("presented", "On screen", box(data.presented), "eye");
  if (data.clip) row("clip", "Clip", box(data.clip), "screen-normal");
  for (const dimension of ["Width", "Height"]) {
    const low = data["min" + dimension], high = data["max" + dimension];
    const axis = data[dimension.toLowerCase()];
    if (!axis) continue;
    const mode = axis.mode === "fill" ? "fill ×" + number(axis.weight) : axis.mode;
    const description = `${mode} · ${number(axis.required)} required · ${number(axis.requested)} preferred · ${number(axis.assigned)} assigned · ${number(axis.available)} available`;
    row(dimension, dimension, description);
    row(dimension + "Range", dimension + " limits", `min ${number(low)} · max ${high == null ? "unbounded" : number(high)}`);
  }
  const sides = [data.top, data.right, data.bottom, data.left];
  row("padding", "Padding", sides.every(value => value === sides[0])
    ? number(data.top) + " px" : sides.map(number).join("  ") + " · top, right, bottom, left");
  row("gap", "Gap", number(data.gap) + " px");
  row("anchor", "Anchor", number(data.anchorX) + ", " + number(data.anchorY));
  row("pass", "Last root pass", data.measured === 0 && data.arranged === 0 && data.visited === 1
    ? "Cached · 0 measured" : `${number(data.visited)} visited · ${number(data.measured)} measured · ${number(data.arranged)} arranged`);
  primary.push({ id: prefix + "/model", label: "Box model", description: size(data.target),
    icon: "symbol-ruler", children: result });
  return primary;
}

function layoutGroup(entry, prefix) {
  const sample = entry.snapshot.layouts;
  if (!sample) {
    if (entry.status === "connected" && entry.options && !entry.options.categories.includes("layouts")) {
      return { id: prefix + ":layouts:off", label: "Layouts disabled", description: "Run with Layout Inspector",
        icon: "layout", command: "tua.runLayoutInspector" };
    }
    return;
  }
  const key = prefix + ":layouts:" + entry.connectionGeneration;
  const live = entry.status === "connected" && entry.session.active;
  const group = {
    id: key, label: "Layouts", description: "Frame " + number(sample.frame),
    icon: "layout", expanded: true, children: [],
  };
  function action(label, icon, verb) {
    return { id: key + "/" + verb, label, icon, command: "tua.inspector.layout", arguments: [key, verb, 0] };
  }
  if (!sample.rows.size) {
    const label = sample.state === "unarranged" ? "Call root:arrange(viewport) on a visible tree"
      : sample.state === "rectangles" ? "Rectangles alone have no retained tree" : "Waiting for Layout";
    group.children.push({ id: key + "/empty", label, icon: "info" });
    return group;
  }
  if (live) {
    if (!sample.picking) group.children.push(action("Pick in game", "inspect", "pick"));
    if (sample.selected) group.children.push(action("Layout guides…", "settings-gear", "guides"));
    if (sample.picking || sample.selected) group.children.push(action(sample.picking ? "Cancel picking" : "Clear highlight", "close", "clear"));
  }
  const nodes = new Map();
  for (const row of sample.rows.values()) {
    const parent = nodes.get(row.parent) || group;
    const id = key + "/" + row.id;
    const selected = live && sample.selected === row.id;
    const label = typeof row.label === "string" ? row.label.replace(/[\x00-\x1f]/g, " ").trim().slice(0, 96) : "";
    const name = row.origin?.name ? row.origin.name + (label ? " · " + label : "") : label || row.kind + " #" + row.id;
    const warning = row.localOverflow && !row.scrollOnly;
    const status = warning ? " · overflow" : row.fits === false && !row.scrollOnly ? " · check children" : "";
    const virtual = row.virtual == null ? "" : ` · ${number(row.virtual)} items` +
      (row.scroll > 0 ? ` · ${number(row.scroll)} px scroll range` : "");
    const issues = selected && sample.detail ? [
      sample.detail.overflowX > 0 && "W +" + number(sample.detail.overflowX),
      !row.scrollOnly && sample.detail.overflowY > 0 && "H +" + number(sample.detail.overflowY),
    ].filter(Boolean) : [];
    const summary = issues.length ? issues.join(" · ") + " px" : "";
    const item = {
      id, label: name, origin: row.origin, layoutId: row.id, layoutKey: key,
      description: summary ? summary + " · " + size(row) + virtual : size(row) + virtual + status,
      tooltip: `${summary ? summary + " short · " : ""}${name} · ${row.kind} · ${size(row)}\nArranged at frame ${number(row.frame ?? sample.frame)}`,
      icon: selected ? "target" : warning ? "warning" : row.count ? "layers" : "symbol-field",
      children: selected ? details(id, sample.detail, row.origin) : [],
      expandable: live && row.count > 0, loaded: row.loaded === true,
    };
    if (selected && sample.detail?.editable) {
      const data = sample.detail;
      const temporary = Number.isFinite(data.temporary);
      const description = temporary ? number(data.original) + " " + data.originalMode + " → " + number(data.temporary) + " px" : "This run only";
      item.children.push({ id: id + "/widthEdit", label: temporary ? "Temporary width" : "Try width…", icon: "edit",
        description, command: "tua.inspector.layout", arguments: [key, "width", row.id] });
      const changed = temporary || data.changes;
      const widthOnly = !data.changes || (data.changes.width && Object.keys(data.changes).length === 1);
      if (changed) item.children.push({ id: id + "/reset", label: widthOnly ? "Reset width" : "Reset changes", icon: "discard",
        command: "tua.inspector.layout", arguments: [key, "reset", row.id] });
      if (changed && entry.canApplyLayout) item.children.push({ id: id + "/apply", label: "Apply to source…",
        icon: "diff", command: "tua.inspector.layout", arguments: [key, "apply", row.id] });
      if (data.editError) item.children.push({ id: id + "/failed", label: "Layout change rejected", icon: "warning" });
    }
    if (selected && row.scrollOnly) item.children = item.children.filter(child => child.id !== id + "/Y");
    if (live) {
      item.command = "tua.inspector.layout";
      item.arguments = [key, "select", row.id];
    }
    parent.children.push(item);
    nodes.set(row.id, item);
  }
  if (live && sample.pickLimited) group.children.push({ id: key + "/pick-limit", label: "Pick search limited", description: "Some boxes were skipped", icon: "info" });
  if (sample.limited) group.children.push({ id: key + "/limit", label: "Layout sample limited", description: "Collapse unused branches", icon: "info" });
  return group;
}

function findLayout(group, id) {
  if (!group) return;
  for (const node of group.children || []) {
    if (node.layoutId === id) return node;
    const found = findLayout(node, id);
    if (found) return found;
  }
}

module.exports = { readLayouts, layoutGroup, findLayout };
