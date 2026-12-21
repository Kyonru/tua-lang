"use strict";

const { compatible } = require("./connections");

// Use stable reads from core, including inputs in compact cards. A visually
// folded alias need not be a direct GLSL read of the displayed producer.
function batches(output, sockets, nodes) {
  const authored = [];
  const drafts = [];
  for (const input of sockets.inputs.values()) {
    if (input.preview) continue;
    const node = input.node;
    if (node.op) {
      const link = node.links[input.port.id];
      if (link?.from === output.node.id && link.output === output.port.id) drafts.push(input);
    } else {
      const [producer, channel] = node.socket?.flow || [node.uniformSource, "out"];
      if (nodes[producer]?.id === output.node.id && channel === output.port.id) authored.push(input);
    }
  }
  return [authored, drafts].filter(inputs => inputs.length).map(inputs => {
    const draft = !!inputs[0].node.op;
    const choices = [...sockets.outputs.values()].filter(candidate => !candidate.preview
      && candidate.port.type === output.port.type
      && (candidate.node.id !== output.node.id || candidate.port.id !== output.port.id)
      && (draft || candidate.node.socket?.local != null || candidate.node.uniform
        || candidate.node.kind === "parameter_declaration"));
    const name = candidate => {
      const local = nodes[candidate.node.socket?.local]?.label;
      return local ? local + " · " + candidate.name : candidate.name;
    };
    return { draft, inputs, choices, name, output };
  });
}

function transferDialog({ draft, inputs, choices, name, output }, { element, button, dialog, open }, apply) {
  open("Transfer consumers");
  dialog.append(element("p", "From " + name(output)));
  const select = element("select", "");
  select.setAttribute("aria-label", "New output");
  for (const [i, choice] of choices.entries()) select.add(new Option(name(choice), String(i)));
  const list = element("section", "");
  list.className = "transfer-inputs";
  const boxes = inputs.map(input => {
    const label = element("label", "");
    const box = element("input", "");
    box.type = "checkbox";
    box.checked = true;
    label.append(box, element("span", input.name));
    list.append(label);
    return box;
  });
  const status = element("p", "");
  status.setAttribute("role", "status");
  const confirm = button("Transfer", () => {
    const next = choices[select.selectedIndex];
    apply(draft ? "transferDrafts" : "transferConsumers", {
      id: output.node.id,
      transfer: { output: output.port.id, from: next.node.id, channel: next.port.id,
        inputs: inputs.filter((_, i) => boxes[i].checked).map(input => input.id) },
    });
  });
  confirm.className = "confirm-transfer primary";
  function refresh() {
    const choice = choices[select.selectedIndex];
    const count = boxes.filter(box => box.checked).length;
    const failed = choice && inputs.find((input, i) => boxes[i].checked && !compatible(choice, input));
    confirm.disabled = !choice || !count || !!failed || count > 64;
    status.textContent = !choice ? "Add another compatible output first."
      : failed ? "Cannot connect " + failed.name + ". Check scope, type and cycles."
      : count > 64 ? "Choose at most 64 inputs." : count + " of " + inputs.length + (draft ? " draft inputs" : " shader inputs");
  }
  list.onchange = select.onchange = refresh;
  refresh();
  dialog.append(select, list, status, button("Cancel", () => {}), confirm);
  select.focus();
}

module.exports = { batches, transferDialog };
