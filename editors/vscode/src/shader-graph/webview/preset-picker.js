"use strict";

const { presets } = require("../presets");

function createPresetPicker(send, getState) {
  const dialog = document.getElementById("presets");
  const search = document.getElementById("preset-search");
  const category = document.getElementById("preset-category");
  const results = document.getElementById("preset-results");
  const title = document.getElementById("preset-title");
  const detail = document.getElementById("preset-detail");
  const source = document.getElementById("preset-source");
  const apply = document.getElementById("preset-apply");
  const toggle = document.getElementById("show-presets");
  const sample = document.getElementById("preset-sample");
  const warning = document.getElementById("preset-warning");
  let target;
  let version;
  let choice;

  for (const name of [...new Set(presets.map(item => item.category))].sort()) {
    category.add(new Option(name, name));
  }

  function preview() {
    choice = presets.find(item => item.id === results.value);
    title.textContent = choice ? choice.name : "No matching presets";
    detail.textContent = choice ? choice.description : "Try another category or search.";
    source.textContent = choice?.source ?? "";
    source.scrollTop = 0;
    apply.disabled = !choice;
    sample.hidden = !target || choice?.entry !== "effect";
    apply.classList.toggle("primary", sample.hidden);
    warning.textContent = sample.hidden
      ? "Replace the entire shader, including unsaved edits. You can undo this in VS Code."
      : "Apply to Texel keeps your shader and wraps the sample on line " + (target.range.start.line + 1)
        + ". Replace shader overwrites the entire document, including unsaved edits.";
  }

  function filter() {
    const query = search.value.toLowerCase().trim();
    const matches = presets.filter(item => (!category.value || category.value === item.category)
      && (item.name + " " + item.category + " " + Object.keys(item.controls).join(" ")).toLowerCase().includes(query));
    results.replaceChildren(...matches.map(item => new Option(item.name, item.id)));
    results.selectedIndex = matches.length ? 0 : -1;
    preview();
  }

  toggle.onclick = () => {
    const { pending, documentVersion } = getState();
    if (pending || documentVersion < 0) return;
    version = documentVersion;
    const { selected } = getState();
    target = selected?.builtin?.title === "Texel" && selected.builtin.inputs.length === 2 ? selected : undefined;
    search.value = category.value = "";
    filter();
    dialog.showModal();
    search.focus();
  };
  search.oninput = category.onchange = filter;
  search.onkeydown = event => {
    if (event.key === "ArrowDown" || event.key === "Enter") {
      event.preventDefault();
      results.focus();
    }
  };
  results.onchange = preview;
  document.getElementById("preset-cancel").onclick = () => dialog.close();
  function commit(type) {
    const { pending, documentVersion } = getState();
    dialog.close();
    if (choice && version === documentVersion && !pending) send(type, { id: target?.id, preset: choice.id, documentVersion });
  }
  apply.onclick = () => commit("preset");
  sample.onclick = () => commit("sample");
  return () => {
    const { pending, documentVersion } = getState();
    toggle.disabled = pending || documentVersion < 0;
    if (dialog.open && (pending || version !== documentVersion)) dialog.close();
  };
}

module.exports = { createPresetPicker };
