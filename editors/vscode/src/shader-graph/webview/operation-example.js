"use strict";

// Use the server's typed identity. Display titles, custom labels and helper
// names alone are ambiguous (a shader can even declare its own sin).
function operationFor({ node, boundary, love, callee }, catalog) {
  if (node.op || love) return node.op || love;
  if (boundary === "pixel") return catalog.get("fragmentOutput");
  if (boundary === "vertex") return catalog.get("vertexOutput");
  if (node.numeric && node.socket?.type === "float") return catalog.get("float");
  return catalog.get(callee?.operation || node.socket?.operation);
}

function element(tag, text) {
  const el = document.createElement(tag);
  if (text !== undefined) el.textContent = text;
  return el;
}

function showExample(op) {
  const { expression, units, result } = op.example;
  const dialog = element("dialog");
  dialog.id = "node-example";
  dialog.setAttribute("aria-labelledby", "example-title");
  const title = element("h2", op.title);
  title.id = "example-title";
  const close = element("button", "Close");
  close.type = "button";
  close.onclick = () => dialog.close();
  const heading = element("div");
  heading.append(title, close);
  const stages = { any: "Pixel and vertex", pixel: "Pixel only", vertex: "Vertex only" };
  dialog.append(heading, element("small", op.category + " · " + stages[op.stage]));
  for (const [name, ports] of [["Inputs", op.inputs], ["Outputs", op.outputs]]) {
    if (!ports.length) continue;
    const list = element("ul");
    for (const port of ports) {
      const row = element("li");
      row.append(element("span", port.label), element("code", port.type));
      list.append(row);
    }
    dialog.append(element("h3", name), list);
  }
  const code = element("pre");
  code.append(element("code", expression));
  dialog.append(element("p", units), element("h3", "GLSL example"), code);
  if (result !== undefined) dialog.append(element("strong", "Result · " + result));
  if (/\btua\w+\(/.test(expression)) dialog.append(element("small", "Tua supplies the helper function when connected."));
  dialog.addEventListener("close", () => dialog.remove(), { once: true });
  document.body.append(dialog);
  dialog.showModal();
}

function exampleButton(op, compact = false) {
  const button = element("button");
  button.type = "button";
  button.className = "show-example";
  button.title = "View " + op.title + " example";
  button.setAttribute("aria-label", button.title);
  button.append(document.getElementById("palette-example").content.cloneNode(true));
  if (!compact) button.append(button.title);
  button.onclick = () => showExample(op);
  return button;
}

module.exports = { operationFor, exampleButton };
