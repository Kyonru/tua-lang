"use strict";

const { exampleButton } = require("./operation-example");

const { templates, matchesPreset } = require("../presets");

function createPresetPicker(send, getState, place) {
  const field = name => document.getElementById("preset-" + name);
  const dialog = document.getElementById("presets");
  const toggle = document.getElementById("show-presets");
  const search = field("search");
  const category = field("category");
  const results = field("results");
  const source = field("source");
  const apply = field("apply");
  const sample = field("sample");
  const draft = field("draft");
  const stage = field("stage");
  const warning = field("warning");
  let target;
  let version;
  let choice;
  let reviewing;

  function preview() {
    choice = templates.get(results.value);
    reviewing = undefined;
    field("title").textContent = choice?.name || "No matching presets";
    field("detail").textContent = choice?.description || "Try another category or search.";
    dialog.querySelector(".show-example")?.remove();
    if (choice?.op.example) field("title").append(exampleButton(choice.op));
    source.textContent = choice?.source || "";
    source.scrollTop = 0;
    apply.disabled = !choice;
    apply.textContent = "Replace shader";
    stage.hidden = choice?.op.stage !== "vertex";
    stage.disabled = !stage.hidden && getState().nodes.some(n => n.function?.name === "position");
    stage.textContent = stage.disabled ? "Vertex stage already present" : "Preview vertex insertion";
    draft.hidden = choice?.op.stage !== "pixel";
    sample.hidden = !target || draft.hidden;
    draft.classList.toggle("primary", sample.hidden);
    warning.textContent = !choice ? "" : !stage.hidden
      ? "Insert only the position stage, or replace the entire shader with both stages."
      : sample.hidden ? "A draft stays on the canvas until you connect it. Replace shader rewrites the entire document."
        : "Apply to Texel wraps the sample on line " + (target.range.start.line + 1) + ". Replace shader rewrites the entire document.";
  }

  function filter() {
    const matches = [...templates.values()].filter(item => (!category.value || category.value === item.category)
      && matchesPreset(item, search.value));
    results.replaceChildren(...matches.map(item => new Option(item.name, item.symbol)));
    results.selectedIndex = matches.length ? 0 : -1;
    preview();
  }

  toggle.onclick = () => {
    const { pending, documentVersion, selected } = getState();
    if (pending || documentVersion < 0) return;
    version = documentVersion;
    target = selected?.builtin?.title === "Texel" && selected.builtin.inputs.length === 2 ? selected : undefined;
    const categories = new Set([...templates.values()].map(item => item.category));
    category.replaceChildren(new Option("All categories", ""), ...[...categories].sort().map(name => new Option(name, name)));
    search.value = "";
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
  field("cancel").onclick = () => dialog.close();
  function commit(type) {
    const { pending, documentVersion, dirty } = getState();
    if (!choice || version !== documentVersion || pending) return dialog.close();
    if (type === "preset" && (reviewing === "stage" || (dirty && reviewing !== "replace"))) {
      preview();
      reviewing = "replace";
      warning.textContent = "Replace the entire document, including any unsaved changes? You can undo this in VS Code.";
      apply.textContent = "Confirm replacement";
      return;
    }
    const message = { id: target?.id, preset: choice.op.id, documentVersion, confirmed: reviewing === "replace" };
    if (type === "insertStage" && reviewing !== "stage") return send("previewStage", message);
    dialog.close();
    if (type === "draft") place(choice.op.id, version);
    else send(type, message);
  }
  apply.onclick = () => commit("preset");
  sample.onclick = () => commit("sample");
  draft.onclick = () => commit("draft");
  stage.onclick = () => commit("insertStage");
  return data => {
    const { pending, documentVersion } = getState();
    toggle.disabled = pending || documentVersion < 0 || !templates.size;
    if (dialog.open && (pending || version !== documentVersion)) dialog.close();
    if (dialog.open && data?.presetError && data.documentVersion === version) warning.textContent = data.text;
    if (dialog.open && data?.type === "stagePreview" && data.documentVersion === version && choice?.op.id === data.preset) {
      preview();
      reviewing = "stage";
      source.textContent = data.text;
      warning.textContent = "Append this vertex stage. The existing pixel stage stays unchanged.";
      stage.textContent = "Insert vertex stage";
    }
  };
}

module.exports = { createPresetPicker };
