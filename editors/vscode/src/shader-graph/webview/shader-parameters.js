"use strict";

const { sourceOutputs } = require("../drafts");

const typedUniforms = new Set(["Image", "vec2", "vec3", "vec4", "mat3", "mat4", "bool", "int", "uint"]);

function uniformOutput(uniform) {
  return uniform?.connectable || typedUniforms.has(uniform?.type);
}

// Stage cards expose the full value and its individual components.
// Helper inputs and uniforms have one output on the compact canvas.
function parameterOutputs(node) {
  const ports = sourceOutputs(node);
  if (node.kind === "parameter_declaration" && node.socket?.stage !== "helper") {
    return ports.filter(port => port.id === "out" || port.type === "float"
      || (node.socket?.stage === "vertex" && port.id === "rgb"));
  }
  return ports.slice(0, 1);
}

// Each row refers to an authored declaration in this snapshot. Never add a
// document's names to the shared operation catalog or synthesize new GLSL.
function parameterRows(nodes, scope) {
  const inputs = [];
  const globals = [];
  const names = new Set();
  const duplicates = new Set();
  for (const { uniform } of nodes) {
    if (!uniform) continue;
    if (names.has(uniform.name)) duplicates.add(uniform.name);
    names.add(uniform.name);
  }
  nodes.forEach(({ id, kind, socket, parameterIndex, uniform, key }, index) => {
    if (!key) return;
    if (uniform) {
      if (!uniformOutput(uniform) || duplicates.has(uniform.name)) return;
      if (scope != null && (index >= scope || uniform.shadowed.includes(scope))) return;
      globals.push(row(id, uniform, uniform.external ? "extern" : "uniform"));
    } else if (kind === "parameter_declaration" && socket) {
      if (scope == null ? socket.stage === "helper" : socket.owner !== scope) return;
      const owner = nodes[socket.owner]?.function;
      const port = owner?.ports[parameterIndex];
      if (port && port.role !== "out") inputs.push(row(id, port, owner.name));
    }
  });
  return inputs.concat(globals);
}

function row(id, { name, type }, owner) {
  return ["parameter:" + id, name, type, { parameter: true, type, owner }];
}

module.exports = { parameterRows, parameterOutputs, uniformOutput };
