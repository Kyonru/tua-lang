"use strict";

function graphAuthoringHtml() {
  return `<section id="dialogue-graph-tools" class="graph-tools" hidden aria-label="Graph editing tools">
    <div class="graph-tool-header"><strong>Edit and organize graph</strong><button id="graph-back-to-map" type="button">Back to map</button></div>
    <div class="graph-tool-selection">Selected section <strong id="graph-selected"></strong></div>
    <div class="graph-tool-tabs" role="group" aria-label="Graph editing section">
      <button type="button" data-graph-tab="source" aria-pressed="true">Source</button>
      <button type="button" data-graph-tab="layout" aria-pressed="false">Layout</button>
      <button type="button" data-graph-tab="character" aria-pressed="false">Character</button>
    </div>
    <div class="graph-tool-section" id="graph-source-panel">
      <label>Action <select id="graph-operation">
        <option value="addSection">New section</option><option value="renameSection">Rename section</option>
        <option value="editLine">Edit line</option><option value="removeSection">Remove section</option>
        <option value="addChoice">Add choice connection</option><option value="editRoute">Edit connection</option>
        <option value="removeRoute">Remove connection</option>
      </select></label>
      <label id="graph-label-field">Section label <input id="graph-label" maxlength="128"></label>
      <label id="graph-line-field" hidden>Line <select id="graph-line"></select></label>
      <label id="graph-route-field" hidden>Connection <select id="graph-route"></select></label>
      <label id="graph-text-field">Text <input id="graph-text" maxlength="4096"></label>
      <label id="graph-target-field" hidden>Destination <select id="graph-target"></select></label>
      <button id="graph-propose" type="button">Preview source edit</button>
      <div id="graph-edit-status" role="status" aria-live="polite" class="meta"></div>
      <div id="graph-proposal" hidden>
        <h3>Proposed source change</h3>
        <div class="graph-proposal-grid"><div><strong>Current source</strong><pre id="graph-before"></pre></div><div><strong>Proposed source</strong><pre id="graph-after"></pre></div></div>
        <div class="graph-proposal-actions"><button id="graph-cancel" type="button">Cancel</button><button id="graph-apply" type="button">Apply source edit</button></div>
      </div>
    </div>
    <div class="graph-tool-section" id="graph-layout-panel" hidden>
      <div class="graph-organization">
        <label>Group <input id="graph-group" maxlength="80" placeholder="Group name"></label>
        <label>Card color <input id="graph-color" type="color" value="#5489ac"></label>
      </div>
      <div class="graph-tool-actions"><button id="graph-clear-color" type="button">Default color</button><button id="graph-save-decoration" type="button">Apply layout</button></div>
      <button id="graph-reset-layout" type="button">Automatic layout</button>
      <p class="meta">Drag cards to arrange them. Layout, groups and card colors are saved for this workspace.</p>
    </div>
    <div class="graph-tool-section" id="graph-character-panel" hidden>
      <div id="graph-character-tools" class="graph-character-tools" hidden>
        <div class="graph-organization">
          <label>Character <select id="graph-character"></select></label>
          <label>Accent <input id="graph-character-color" type="color" value="#5489ac"></label>
        </div>
        <button id="graph-apply-character-color" type="button">Apply character color</button>
        <div id="graph-character-status" role="status" class="meta"></div>
      </div>
      <p id="graph-character-empty" class="meta">Select a section with a character from an editable shared module.</p>
    </div>
  </section>`;
}

const AUTHORING_STYLES = `
.graph-tools { border: 1px solid var(--dialogue-rule); border-radius: 8px; margin: 10px 0; padding: 10px; background: var(--dialogue-paper); }
.graph-tool-header { display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 6px; }
.graph-tool-header button { font-size: 11px; padding: 3px 7px; }
.graph-tool-selection { color: var(--dialogue-muted); font-size: 12px; margin: 8px 0; }
.graph-tool-tabs { display: flex; flex-wrap: wrap; gap: 4px; margin: 8px 0 12px; }
.graph-tool-tabs button { flex: 1; padding: 4px 7px; }
.graph-tool-tabs button[aria-pressed=true], #graph-toggle-tools[aria-expanded=true] { border-color: var(--dialogue-accent); background: var(--dialogue-raised); }
.graph-tool-actions { display: flex; flex-wrap: wrap; gap: 6px; }
.graph-tool-actions button { flex: 1; }
.graph-tool-section { min-width: 0; display: grid; align-content: start; gap: 8px; }
.graph-tool-section h3, #graph-proposal h3 { font-size: 13px; margin: 0; }
#graph-selected { color: var(--dialogue-link); overflow-wrap: anywhere; }
.graph-character-tools { display: grid; gap: 8px; }
.graph-tool-section label { display: grid; gap: 3px; font-size: 12px; min-width: 0; }
.graph-tool-section input, .graph-tool-section select { color: var(--vscode-input-foreground); background: var(--vscode-input-background); border: 1px solid var(--vscode-input-border,var(--dialogue-rule)); border-radius: 4px; min-width: 0; padding: 5px; width: 100%; }
.graph-tool-section input[type=color] { min-height: 32px; padding: 3px; }
.graph-tool-section p { margin: 0; }
.graph-organization { display: grid; grid-template-columns: 1fr 90px; gap: 6px; }
#graph-edit-status { white-space: pre-wrap; overflow-wrap: anywhere; margin-top: 8px; }
#graph-proposal { margin-top: 10px; border-top: 1px solid var(--dialogue-rule); padding-top: 10px; }
.graph-proposal-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
.graph-proposal-grid > div { min-width: 0; }
.graph-proposal-grid pre { white-space: pre-wrap; overflow-wrap: anywhere; max-height: 220px; overflow: auto; margin: 4px 0; background: var(--vscode-textCodeBlock-background); padding: 8px; }
.graph-proposal-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 8px; }
#graph-apply { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
.dialogue-node .node-header { background: color-mix(in srgb, var(--dialogue-raised) 84%, var(--node-color, var(--dialogue-raised))); }
#graph-toggle-tools { padding: 5px 9px; }
@media (min-width: 920px) {
  .graph-workspace:has(.graph-tools:not([hidden])) { display: grid; grid-template-columns: minmax(0,1fr) minmax(280px, 340px); gap: 12px; align-items: start; }
  .graph-workspace:has(.graph-tools:not([hidden])) .graph-tools { margin: 0; max-height: clamp(360px, calc(100vh - 310px), 780px); overflow: auto; }
  .graph-workspace .graph-proposal-grid { grid-template-columns: 1fr; }
  #graph-back-to-map { display: none; }
}
@media (max-width: 680px) { .graph-proposal-grid { grid-template-columns: 1fr; } }
`;

// Executed inside the preview document. Graph edits are proposals owned by the host.
function installGraphAuthoring(uri, sections, routes, nodes, initialLayout, projectEntries, onLayoutChange) {
  const $ = id => document.getElementById(id);
  let selected = 0;
  let rows = new Map(initialLayout.map(row => [row.key, row]));
  let proposal;
  let colorCleared = false;
  let pending = false;
  let fresh = true;
  const prior = vscode.getState()?.dialogueGraphTools;
  let toolsOpen = prior?.uri === uri && prior.open === true;
  let activeTab = prior?.uri === uri && ["source", "layout", "character"].includes(prior.tab) ? prior.tab : "source";
  function saveTools() {
    vscode.setState({ ...vscode.getState(), dialogueGraphTools: { uri, open: toolsOpen, tab: activeTab } });
  }
  function selectToolTab(tab) {
    activeTab = tab;
    for (const button of document.querySelectorAll("[data-graph-tab]")) {
      const selected = button.dataset.graphTab === tab;
      button.setAttribute("aria-pressed", String(selected));
      $("graph-" + button.dataset.graphTab + "-panel").hidden = !selected;
    }
    saveTools();
  }
  function toggleTools(open, scroll = false) {
    toolsOpen = open;
    $("dialogue-graph-tools").hidden = !open;
    $("graph-toggle-tools").setAttribute("aria-expanded", String(open));
    saveTools();
    if (scroll && open && innerWidth < 920) $("dialogue-graph-tools").scrollIntoView({ block: "start" });
    if (scroll && !open) $("dialogue-graph-scroll").scrollIntoView({ block: "nearest" });
  }
  $("graph-toggle-tools").addEventListener("click", () => toggleTools(!toolsOpen, true));
  $("graph-back-to-map").addEventListener("click", () => $("dialogue-graph-scroll").scrollIntoView({ block: "start" }));
  document.querySelectorAll("[data-graph-tab]").forEach(button => button.addEventListener("click", () => selectToolTab(button.dataset.graphTab)));
  selectToolTab(activeTab);
  toggleTools(toolsOpen);
  const setOptions = (select, options) => {
    select.replaceChildren(...options.map(item => {
      const option = document.createElement("option");
      option.value = String(item.value);
      option.textContent = item.label;
      return option;
    }));
  };
  const currentNode = () => nodes.find(node => node.data.index === selected);
  const section = () => sections[selected];
  function saveLayout() {
    const layout = [...rows.values()];
    onLayoutChange(layout);
    vscode.postMessage({ command: "dialogueLayout", uri, layout });
  }
  function patchRow(key, patch) {
    if (!key) return;
    const row = { ...rows.get(key), key, ...patch };
    rows.set(key, row);
  }
  function clearProposal() {
    proposal = undefined;
    $("graph-proposal").hidden = true;
    $("graph-apply").disabled = true;
  }
  function updateProposeEnabled() {
    const kind = $("graph-operation").value;
    const isRoute = kind === "editRoute" || kind === "removeRoute";
    $("graph-propose").disabled = !fresh || pending || (kind === "editLine" && !section()?.lines?.length) ||
      (isRoute && !$("graph-route").options.length) || (kind !== "addSection" && !section());
  }
  function configureOperation() {
    const kind = $("graph-operation").value;
    const isRoute = kind === "editRoute" || kind === "removeRoute";
    $("graph-label-field").hidden = kind !== "addSection" && kind !== "renameSection";
    $("graph-line-field").hidden = kind !== "editLine";
    $("graph-route-field").hidden = !isRoute;
    $("graph-target-field").hidden = kind !== "addChoice" && kind !== "editRoute";
    $("graph-text-field").hidden = !["addSection", "editLine", "addChoice", "editRoute"].includes(kind);
    if (kind === "renameSection") $("graph-label").value = section()?.label || "";
    if (kind === "addSection") { $("graph-label").value = ""; $("graph-text").value = "Welcome."; }
    if (kind === "addChoice") $("graph-text").value = "Continue";
    if (kind === "editLine") loadLine();
    if (isRoute) loadRoute();
    updateProposeEnabled();
    clearProposal();
  }
  function loadLine() {
    const line = section()?.lines?.find(line => line.id === $("graph-line").value);
    $("graph-text").value = line?.authored ?? line?.text ?? "";
  }
  function loadRoute() {
    const route = routes.find(route => route.index === Number($("graph-route").value));
    if (!route) return;
    $("graph-target").value = route.target;
    if ($("graph-operation").value === "editRoute") {
      $("graph-text-field").hidden = route.kind !== "choice";
      $("graph-text").value = route.text ?? "";
    }
  }
  function loadCharacter() {
    const line = section()?.lines?.find(line => line.speaker === $("graph-character").value);
    $("graph-character-color").value = line?.character?.color || "#5489ac";
  }
  function select(index) {
    selected = index;
    const node = currentNode();
    $("graph-selected").textContent = section()?.label || "";
    const row = rows.get(node?.data.key);
    $("graph-group").value = row?.group || "";
    $("graph-color").value = row?.color || "#5489ac";
    colorCleared = !row?.color;
    $("graph-save-decoration").disabled = !node;
    $("graph-clear-color").disabled = !node;
    const characters = new Map();
    for (const line of section()?.lines || []) {
      if (line.speaker && line.character?.editableColor) characters.set(line.speaker, line.character.name || line.speaker);
    }
    setOptions($("graph-character"), [...characters].map(([value, label]) => ({ value, label })));
    $("graph-character-tools").hidden = !characters.size;
    $("graph-character-empty").hidden = !!characters.size;
    loadCharacter();
    setOptions($("graph-line"), (section()?.lines || []).map(line => ({ value: line.id, label: (line.speaker ? line.speaker + ": " : "") + line.text.slice(0, 70) })));
    setOptions($("graph-route"), routes.filter(route => route.section === index).map(route => ({
      value: route.index, label: (route.text || route.kind) + " → " + route.target,
    })));
    configureOperation();
  }
  setOptions($("graph-target"), [...sections.map(section => ({ value: section.label, label: section.label })), ...projectEntries.map(target => ({ value: target, label: target }))]);
  $("graph-character").addEventListener("change", loadCharacter);
  $("graph-apply-character-color").addEventListener("click", () => {
    if (!fresh) return;
    $("graph-apply-character-color").disabled = true;
    $("graph-character-status").textContent = "Updating character module…";
    vscode.postMessage({ command: "dialogueColorApply", uri, speaker: $("graph-character").value, color: $("graph-character-color").value });
  });
  $("graph-operation").addEventListener("change", configureOperation);
  $("graph-line").addEventListener("change", loadLine);
  $("graph-route").addEventListener("change", () => { loadRoute(); clearProposal(); });
  $("graph-line").addEventListener("change", clearProposal);
  for (const id of ["graph-label", "graph-text", "graph-target"]) $(id).addEventListener("input", clearProposal);
  $("graph-color").addEventListener("input", () => { colorCleared = false; });
  $("graph-clear-color").addEventListener("click", () => {
    colorCleared = true;
    $("graph-color").value = "#5489ac";
    patchRow(currentNode()?.data.key, { color: undefined });
    saveLayout();
  });
  $("graph-save-decoration").addEventListener("click", () => {
    patchRow(currentNode()?.data.key, { group: $("graph-group").value.trim() || undefined, color: colorCleared ? undefined : $("graph-color").value });
    saveLayout();
  });
  $("graph-reset-layout").addEventListener("click", () => {
    for (const row of rows.values()) { delete row.x; delete row.y; }
    saveLayout();
  });
  $("graph-propose").addEventListener("click", () => {
    if (!fresh) return;
    const kind = $("graph-operation").value;
    const edit = { kind };
    if (["renameSection", "editLine", "removeSection", "addChoice"].includes(kind)) edit.section = section()?.label;
    if (kind === "addSection" || kind === "renameSection") edit.label = $("graph-label").value.trim();
    if (kind === "editLine") edit.id = $("graph-line").value;
    if (kind === "editRoute" || kind === "removeRoute") edit.route = Number($("graph-route").value);
    if (kind === "addChoice" || kind === "editRoute") edit.target = $("graph-target").value;
    if (!$("graph-text-field").hidden) edit.text = $("graph-text").value;
    pending = true;
    $("graph-propose").disabled = true;
    clearProposal();
    $("graph-edit-status").textContent = "Validating source edit…";
    vscode.postMessage({ command: "dialogueGraphPropose", uri, edit });
  });
  $("graph-apply").addEventListener("click", () => {
    if (!fresh || !proposal) return;
    $("graph-apply").disabled = true;
    vscode.postMessage({ command: "dialogueGraphApply", uri, proposal });
  });
  $("graph-cancel").addEventListener("click", () => { clearProposal(); $("graph-edit-status").textContent = ""; });
  document.addEventListener("dialogue-preview-freshness", event => {
    fresh = event.detail;
    if (!fresh) {
      pending = false;
      clearProposal();
      $("graph-propose").disabled = true;
      $("graph-apply-character-color").disabled = true;
      $("graph-edit-status").textContent = "Updating dialogue source…";
    } else {
      $("graph-apply-character-color").disabled = false;
      $("graph-edit-status").textContent = "";
      updateProposeEnabled();
    }
  });
  window.addEventListener("message", ({ data }) => {
    if (data.type === "dialogueColorStatus") {
      $("graph-character-status").textContent = data.error || "Character color applied.";
      $("graph-apply-character-color").disabled = !fresh;
      return;
    }
    if (data.type !== "dialogueGraphProposal") return;
    pending = false;
    $("graph-propose").disabled = !fresh;
    $("graph-edit-status").textContent = data.error || "Review the source change, then apply it.";
    if (!data.id || !fresh) return;
    proposal = data.id;
    $("graph-before").textContent = data.before;
    $("graph-after").textContent = data.after;
    $("graph-proposal").hidden = false;
    $("graph-apply").disabled = false;
    $("graph-proposal").scrollIntoView({ block: "nearest" });
  });
  select(0);
  return {
    select,
    move(node) {
      patchRow(node.data.key, node.position);
      saveLayout();
    },
    connect(from, to) {
      const source = nodes.find(node => node.id === from);
      const target = nodes.find(node => node.id === to);
      if (!source || !target) return;
      document.dispatchEvent(new CustomEvent("dialogue-graph-select", { detail: source.data.index }));
      select(source.data.index);
      selectToolTab("source");
      toggleTools(true, true);
      $("graph-operation").value = "addChoice";
      configureOperation();
      $("graph-target").value = target.data.label;
      $("graph-text").focus();
    },
  };
}

module.exports = { graphAuthoringHtml, AUTHORING_STYLES, installGraphAuthoring };
