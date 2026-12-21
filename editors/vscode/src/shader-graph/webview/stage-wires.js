"use strict";

// Only fold a direct assignment when core established the producer and
// every read still has its own visible, typed receiver. Keep explicit
// source cards for ambiguous branches, diagnostics and pinned details.
function stageWires(entries, edges, nodes, varyings, keep) {
  const byId = new Map(entries.filter(c => !c.inline && !c.omit && !c.reference).map(c => [c.node.id, c]));
  const byHandle = new Map(edges.map(edge => [edge.targetHandle, edge]));
  const incoming = new Map();
  for (const edge of edges) {
    if (!incoming.has(edge.target)) incoming.set(edge.target, []);
    incoming.get(edge.target).push(edge);
  }
  const parameters = new Map();
  for (const { node, outputs } of byId.values()) {
    const [index, port] = node.socket?.flow || [];
    if (port === "out" && node.socket.local == null && outputs && nodes[index]?.kind === "parameter_declaration") {
      parameters.set(index, node);
    }
  }
  const remove = new Set();
  for (const row of varyings) {
    if (!row.route || !row.reads.length) continue;
    const write = nodes[row.writes[0]];
    const assignment = nodes[write.parent];
    const rhs = incoming.get(assignment.id)?.find(e => e.targetHandle !== write.id);
    const source = byId.get(rhs?.source);
    if (!source || !byId.has(assignment.id) || keep.has(write.parent) || assignment.annotation) continue;
    const [producer, channel] = row.route;
    const value = source.outputSource || source.node;
    const parameter = parameters.get(producer);
    if (parameter) {
      if (value.socket?.flow?.[0] !== producer || value.socket.flow[1] !== channel ||
          value.annotation || !byId.get(parameter.id).outputs.some(p => p.id === channel)) continue;
    } else if (value !== nodes[producer] || (rhs.sourceHandle || "out") !== channel) continue;
    const uses = row.reads.map(i => byHandle.get(nodes[i].id));
    if (uses.some((edge, i) => !edge || edge.source !== nodes[row.reads[i]].id ||
      !byId.has(edge.target) || keep.has(row.reads[i]) || nodes[row.reads[i]].annotation)) continue;
    for (let i = 0; i < uses.length; i++) {
      const edge = uses[i];
      remove.add(edge.source);
      Object.assign(edge, {
        source: parameter?.id || rhs.source,
        sourceHandle: parameter ? channel : rhs.sourceHandle,
        type: "interpolated",
        className: "stage-wire",
        label: row.name,
        interpolated: true,
        data: {
          ...edge.data,
          varying: row.name,
          type: row.types?.[0],
          write: row.writes[0],
          read: row.reads[i],
          declaration: row.declarations[0],
          expression: row.expression,
          readCount: row.reads.length,
        },
      });
      const port = byId.get(edge.target).ports.find(p => p.id === edge.targetHandle);
      if (port) port.connection = { source: "Interpolated · " + row.name, channel: row.name };
    }
    if (parameter) remove.add(rhs.source);
    remove.add(write.id);
    remove.add(assignment.id);
    let decl = row.declarations[0];
    while (nodes[decl]?.parent != null) decl = nodes[decl].parent;
    const declaration = nodes[decl];
    if (declaration?.kind === "declaration" && !keep.has(decl) && !declaration.annotation &&
        !declaration.label.includes(",") && !incoming.has(declaration.id) && declaration.label.endsWith(";")) {
      remove.add(declaration.id);
    }
  }
  for (const id of remove) {
    const entry = byId.get(id);
    if (entry) entry.omit = true;
  }
  return edges.filter(edge => !remove.has(edge.source) && !remove.has(edge.target));
}

module.exports = { stageWires };
