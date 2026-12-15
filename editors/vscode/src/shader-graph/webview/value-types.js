"use strict";

// The main value drives the card accent. Individual channels always use
// their own port type, even when a vector also exposes scalar components.
function operationType(op) {
  if (!op) return;
  if (!op.outputs.length) return op.inputs[0]?.type;
  return op.love?.type || op.outputs.find(port => port.id === "out")?.type
    || (op.outputs.every(port => port.type === op.outputs[0].type) ? op.outputs[0].type : undefined);
}

function cardType(entry) {
  const { node } = entry;
  if (entry.port) return entry.port.type; // Code Preview
  if (!node) return;
  if (entry.boundary) return entry.ports.find(port => port.input.socket?.boundary)?.type || entry.ports[0]?.type;
  if (node.op || entry.love) return operationType(node.op || entry.love);
  const type = entry.outputSource?.socket?.type || node.socket?.type || node.uniform?.type
    || node.wire?.scalar || entry.outputs?.find(port => port.id === "out")?.type || entry.output;
  return type === "number" ? "float" : type;
}

function wireType(edge, sockets) {
  if (edge.targetHandle === "body") return;
  const input = sockets.inputs.get(edge.targetHandle);
  if (edge.className === "structure" && !input?.type) return;
  const source = sockets.outputs.get(edge.source + ":" + (edge.sourceHandle || "out"));
  return source?.port.type || input?.type;
}

module.exports = { operationType, cardType, wireType };
