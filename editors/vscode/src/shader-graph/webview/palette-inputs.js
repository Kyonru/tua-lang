"use strict";

const { parameterOutputs } = require("./shader-parameters");
const { compatible } = require("./connections");

// Palette parameters can be absent from the compact canvas. Resolve their
// authored IDs directly, keeping the source index used for scope checks.
function paletteSource(key, info, op, nodes) {
  if (info?.parameter) {
    const id = key.slice("parameter:".length);
    const sourceIndex = nodes.findIndex(n => n.id === id);
    const node = nodes[sourceIndex];
    if (!node) return;
    return { node, sourceIndex, owner: id, stage: node.socket?.stage || "any", ports: parameterOutputs(node) };
  }
  if (op?.outputs.length) return { node: { id: "draft-palette", op }, stage: op.stage, ports: op.outputs };
  if (info?.wireType) return { helper: info };
}

function inputChoices(source, input) {
  if (!source || !input) return [];
  if (source.helper) {
    const { wireType, helperIndex, outside } = source.helper;
    return input.node?.socket?.input && input.node.socket.owner > helperIndex
      && !outside?.includes(input.node.socket.owner) && input.type === wireType
      ? [{ id: "out", type: wireType }] : [];
  }
  const ports = source.ports.filter(port => compatible({ ...source, port }, input));
  // Prefer the intact vector over a swizzle. Never guess between X and Y.
  const whole = ports.find(port => port.id === "out");
  return whole ? [whole] : ports;
}

function operationDrop(op, port, input, epoch, position) {
  const wire = op.wireInput && port.id === "out";
  if (input.preview) return { type: "place", operation: op.id, epoch, ...position, previewOutput: port.id };
  if (input.node.op) {
    const target = input.node.id;
    const id = input.port.id;
    const link = input.node.links[id];
    if (wire && link?.from) {
      return { type: "insertDraft", operation: op.id, target, input: id, epoch, ...position };
    }
    return { type: "place", operation: op.id, epoch, ...position, attach: { target, input: id, output: port.id } };
  }
  return wire ? { type: "insertWire", text: op.id, id: input.id, epoch }
    : { type: "chain", operation: op.id, output: port.id, id: input.id, epoch };
}

module.exports = { paletteSource, inputChoices, operationDrop };
