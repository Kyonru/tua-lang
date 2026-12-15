"use strict";

const { randomBytes } = require("node:crypto");

// Draft-only changes commit synchronously after the last version check. For
// authored selections keep the exact patch in the extension until confirmation.
function verify(graph, panel, plan) {
  const state = graph.panels.get(panel);
  const { request, client, message } = plan;
  if (!state || state.removalRequest !== request || client !== graph.getClient()
      || graph.document.version !== message.documentVersion || graph.applying
      || state.selection !== message.selection) throw Error("The selection changed. Preview the removal again.");
  graph.drafts.check(message.epoch);
}

async function commit(graph, panel, plan, clipboard) {
  const { text, patch, drafts } = plan;
  verify(graph, panel, plan);
  let previous;
  if (text) {
    previous = await clipboard.readText();
    verify(graph, panel, plan);
    await clipboard.writeText(text);
  }
  try {
    verify(graph, panel, plan);
    if (patch) await graph.apply(panel, patch);
    if (drafts.length) {
      graph.drafts.discard(drafts);
      graph.publishDrafts();
    }
  } catch (error) {
    if (text && await clipboard.readText() === text) await clipboard.writeText(previous);
    throw error;
  }
}

async function remove(graph, panel, message, clipboard) {
  const state = graph.panels.get(panel);
  const saved = state.removal;
  state.removal = undefined;
  if (message.type === "confirmRemoval") {
    if (!saved || saved.request !== message.token) throw Error("Preview the removal again.");
    return commit(graph, panel, saved, clipboard);
  }
  const request = randomBytes(12).toString("hex");
  state.removalRequest = request;
  const client = graph.getClient();
  const edge = message.type === "disconnect";
  const ids = edge ? [message.id] : message.items?.map(item => item.id);
  if (!ids?.length || ids.length > 64 || new Set(ids).size !== ids.length) throw Error("Choose 1 to 64 nodes.");
  const drafts = ids.filter(id => graph.drafts.items.has(id));
  const selection = ids.filter(id => !graph.drafts.items.has(id));
  const plan = { client, request, message, drafts };
  verify(graph, panel, plan);
  if (message.type === "cut") plan.text = await graph.fragment(message, client);
  if (!selection.length) return commit(graph, panel, plan, clipboard);
  const params = { ...graph.params(message.documentVersion), action: edge ? "disconnect" : "remove",
    selection, node: selection[0] };
  const patch = await client.sendRequest("tua/shaderGraphEdit", params);
  verify(graph, panel, plan);
  if (patch.documentVersion !== message.documentVersion) throw Error("The shader changed. Try again.");
  state.removal = { ...plan, patch };
  const references = graph.currentNodes.filter(n => selection.includes(n.id)).map(n => {
    const parent = graph.currentNodes[n.parent];
    const consumer = parent?.kind === "argument_list" ? graph.currentNodes[parent.parent] : parent;
    const context = consumer && n.socket?.input ? consumer : n;
    return "Line " + (n.range.start.line + 1) + " · " + context.label;
  });
  graph.post(panel, { type: "removalPreview", token: request, action: message.type, references,
    drafts: drafts.length, oldText: patch.oldText, newText: patch.newText,
    documentVersion: message.documentVersion, epoch: message.epoch });
}

module.exports = { remove };
