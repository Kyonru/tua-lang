"use strict";

const { destination } = require("./trace");

function describeDrop({ edge, operation, source, paletteName, moveOnly, input }, target) {
  if (moveOnly) {
    return operation?.authored && !operation.canPosition
      ? ["Keep connections", "Layout unavailable · Return to original position"]
      : ["Move only", "Keep existing connections"];
  }
  const type = source.port.type;
  const to = destination(edge, target);
  const name = paletteName || operation?.title;
  const action = !operation ? "Inspect only" : (operation.authored ? "Move " : "Insert ") + name;
  const line = (input?.node.range || target.node.range)?.start.line;
  const scope = !operation ? "Code Preview" : target.node.op ? "Draft" : "GLSL";
  const detail = [scope, type, line != null && "L" + (line + 1), !paletteName && "Alt / ⌥ to move only"];
  return [action + " → " + to, detail.filter(Boolean).join(" · ")];
}

// Render outside React Flow's transformed viewport. Keep the label readable
// at Fit zoom without letting it intercept the drop or cover the pointer.
function wireFeedback(graph, entry) {
  const document = graph.ownerDocument;
  const panel = document.createElement("div");
  panel.className = "wire-feedback";
  panel.setAttribute("role", "status");
  const title = document.createElement("strong");
  const detail = document.createElement("span");
  panel.append(title, detail);
  let previous;
  return hit => {
    if (!hit) {
      panel.remove();
      previous = undefined;
      return;
    }
    if (previous?.edge !== hit.edge || previous.moveOnly !== hit.moveOnly) {
      const target = entry(hit.edge.target);
      if (!target) return panel.remove();
      const text = describeDrop(hit, target);
      title.textContent = text[0];
      detail.textContent = text[1];
      panel.classList.toggle("move-only", hit.moveOnly);
      if (!panel.isConnected) document.body.append(panel);
      previous = hit;
    }
    const bounds = graph.getBoundingClientRect();
    panel.style.maxWidth = Math.max(0, bounds.width - 12) + "px";
    const x = Math.max(bounds.left + 6, Math.min(hit.x + 16, bounds.right - panel.offsetWidth - 6));
    const above = hit.y - panel.offsetHeight - 20;
    const y = above >= bounds.top + 6 ? above : Math.min(hit.y + 20, bounds.bottom - panel.offsetHeight - 6);
    panel.style.left = x + "px";
    panel.style.top = Math.max(bounds.top + 6, y) + "px";
  };
}

module.exports = { describeDrop, wireFeedback };
