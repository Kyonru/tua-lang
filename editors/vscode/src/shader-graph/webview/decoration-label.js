"use strict";

function askLabel(title, initial, accept) {
  const dialog = document.createElement("dialog");
  dialog.className = "decoration-label";
  const form = document.createElement("form");
  form.method = "dialog";
  const label = document.createElement("label");
  label.textContent = title;
  const input = document.createElement("input");
  input.required = true;
  input.maxLength = 80;
  input.pattern = ".*\\S.*";
  input.value = initial;
  label.append(input);
  const cancel = document.createElement("button");
  cancel.type = "button";
  cancel.textContent = "Cancel";
  cancel.onclick = () => dialog.close();
  const save = document.createElement("button");
  save.value = "save";
  save.textContent = "Save";
  form.append(label, cancel, save);
  dialog.append(form);
  dialog.onclose = () => {
    dialog.remove();
    if (dialog.returnValue === "save") accept(input.value.trim());
  };
  document.body.append(dialog);
  dialog.showModal();
  input.select();
}

module.exports = { askLabel };
