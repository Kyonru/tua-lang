"use strict";

// Use actual projected ports, never the display label, to collect destinations.
function usesOf(wire, edges) {
  return edges.filter(edge => edge.source === wire.source &&
    (edge.sourceHandle || "out") === (wire.sourceHandle || "out"));
}

// Dock each endpoint near its own handle, taking short wires, fan-out and
// other cards into account. Keep one React Flow edge for tracing and drops.
function dockRoutes(edges, nodes) {
  if (!edges.some(edge => edge.type === "folded")) return edges;
  const byId = new Map(nodes.map(n => [n.id, n]));
  const occupied = nodes.map(n => ({ ...n.position, width: n.width, height: n.height }));
  function dock(edge, side) {
    const card = byId.get(edge[side]);
    const source = side === "source";
    const handle = card.handles?.find(h => h.type === side && (!edge[side + "Handle"] || h.id === edge[side + "Handle"]));
    const width = Math.min(148, 52 + edge.data.route.label.length * 7);
    const x = card.position.x + (source ? card.width + 18 : -width - 18);
    const base = card.position.y + (handle ? handle.y + handle.height / 2 : card.height / 2);
    const blocked = occupied.filter(b => b.x < x + width + 6 && b.x + b.width + 6 > x);
    let y = base;
    for (let step = 0; step < 80; step++) {
      y = base + Math.ceil(step / 2) * (step % 2 ? -30 : 30);
      if (!blocked.some(b => y + 14 > b.y && y - 14 < b.y + b.height)) break;
    }
    occupied.push({ x, y: y - 12, width, height: 24 });
    return { x, y, width, tip: source ? x : x + width };
  }
  return edges.map(edge => edge.type === "folded" && byId.has(edge.source) && byId.has(edge.target)
    ? { ...edge, data: { ...edge.data, from: dock(edge, "source"), to: dock(edge, "target") } } : edge);
}

function showUses(label, source, uses, restore, rename) {
  const dialog = document.createElement("dialog");
  dialog.className = "reroute-menu";
  const title = document.createElement("h2");
  title.id = "reroute-title";
  title.textContent = label;
  dialog.setAttribute("aria-labelledby", title.id);
  dialog.append(title);
  function add(text, action, name) {
    const button = document.createElement("button");
    button.textContent = text;
    button.className = name;
    button.onclick = () => {
      dialog.close();
      action?.();
    };
    dialog.append(button);
  }
  add("← " + source.name, source.jump, "route-producer");
  const heading = document.createElement("h3");
  heading.textContent = "Uses · " + uses.length;
  dialog.append(heading);
  for (const item of uses) add(item.name, item.jump, "route-use");
  add("Rename reroute…", rename, "rename-route");
  add("Show continuous wire", restore, "restore-route");
  add("Close", undefined, "close-route");
  dialog.onclose = () => dialog.remove();
  document.body.append(dialog);
  dialog.showModal();
}

module.exports = { usesOf, dockRoutes, showUses };
