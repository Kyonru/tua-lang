"use strict";

const { resolvePin } = require("./cards");

const previewId = "code-preview";
const previewInput = previewId + ":in";
const previewOutput = previewId + ":out";

// A preview owns no value. Resolve its pin against the latest visible ports
// rather than retaining a node ID that can be reused after a text change.
function tapSource(tap, nodes, sockets) {
  if (!tap) return;
  const id = tap.draft || resolvePin(tap.pin, nodes)?.id;
  if (!id) return;
  for (const output of sockets.outputs.values()) {
    if (!output.preview && output.node.id === id && output.port.id === tap.output && output.port.type === tap.type) return output;
  }
  // A committed constant can fold into the receiving card's numeric field.
  const input = sockets.inputs.get(id);
  if (input?.inlineOwner && input.node.numeric && tap.output === "out" && input.type === tap.type) {
    return { inline: input, node: input.node, sourceIndex: nodes.indexOf(input.node), stage: input.stage,
      port: { id: "out", type: input.type } };
  }
}

function previewPorts(sockets, open, source) {
  sockets.inputs.delete(previewInput);
  sockets.outputs.delete(previewOutput);
  if (!open) return;
  sockets.inputs.set(previewInput, { id: previewInput, name: "Code Preview · In", preview: true, connected: !!source });
  if (source) sockets.outputs.set(previewOutput, {
    ...source, owner: previewId, preview: true, name: "Code Preview · Out · " + source.port.type,
  });
}

// Only the displayed paths change. Keep original target handles for disconnect,
// selection, and undo, and keep sibling channels on their own wires.
function previewEdges(edges, source, nodes = [], branch) {
  if (!source) return edges;
  const domAttributes = { "data-glsl": source.port.type };
  if (source.inline) return [...edges, {
    domAttributes, id: previewId + ":inline", source: previewId, sourceHandle: "out", target: source.inline.inlineOwner,
    targetHandle: source.inline.id, type: "preview", className: "expression preview-out",
  }];
  const output = source.port.id;
  const routed = edges.map(edge => edge.source === source.owner && (edge.sourceHandle || "out") === output
    && (branch === undefined ? edge.className !== "structure" : edge.id === branch)
    ? { ...edge, domAttributes, source: previewId, sourceHandle: "out", type: "preview", className: edge.className + " preview-out" }
    : edge);
  const handles = nodes.find(n => n.id === source.owner)?.handles;
  const named = handles?.some(h => h.type === "source" && h.id === output);
  routed.push({
    domAttributes, id: previewInput, source: source.owner, sourceHandle: named || output !== "out" ? output : undefined,
    target: previewId, targetHandle: previewInput, type: "preview", className: "expression preview-wire",
  });
  return routed;
}

module.exports = { previewId, previewInput, tapSource, previewPorts, previewEdges };
