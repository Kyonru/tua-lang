"use strict";

function graphAuthoringHtml() {
  return `<section id="dialogue-graph-tools" class="graph-tools" hidden aria-label="Graph editing tools">
    <div class="graph-tool-header"><strong>Section editor</strong><button id="graph-back-to-map" type="button">Back to map</button></div>
    <div class="graph-tool-selection">Selected section <strong id="graph-selected"></strong></div>
    <div class="graph-tool-tabs" role="group" aria-label="Graph editing section">
      <button type="button" data-graph-tab="write" aria-pressed="true">Write</button>
      <button type="button" data-graph-tab="source" aria-pressed="false">Source</button>
      <button type="button" data-graph-tab="layout" aria-pressed="false">Layout</button>
      <button type="button" data-graph-tab="character" aria-pressed="false">Character</button>
    </div>
    <div class="graph-tool-section" id="graph-write-panel">
      <div class="writing-section-actions"><button id="writing-new-section" type="button">+ Section</button><button id="writing-rename-section" type="button">Rename</button><button id="writing-remove-section" type="button">Remove…</button></div>
      <div id="writing-lines" class="writing-lines"></div>
      <p id="writing-empty" class="meta" hidden>This section controls flow. Open its source to edit the step.</p>
      <p id="writing-limit" class="meta" hidden>Showing the first 100 lines. Open source to edit the full section.</p>
      <div id="writing-add" class="writing-add">
        <label>Speaker <select id="writing-speaker"></select></label>
        <label>New line <textarea id="writing-text" rows="2" placeholder="Write a line of dialogue"></textarea></label>
        <label>Insert before <select id="writing-before"></select></label>
        <button id="writing-insert" type="button">Add line</button>
      </div>
    </div>
    <div class="graph-tool-section" id="graph-source-panel" hidden>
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
      <div id="graph-edit-status" role="status" aria-live="polite" class="meta"></div>
      <div id="graph-proposal" hidden>
        <h3>Proposed source change</h3>
        <div class="graph-proposal-grid"><div><strong>Current source</strong><pre id="graph-before"></pre></div><div><strong>Proposed source</strong><pre id="graph-after"></pre></div></div>
        <div class="graph-proposal-actions"><button id="graph-cancel" type="button">Cancel</button><button id="graph-apply" type="button">Apply source edit</button></div>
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
.graph-tool-section input, .graph-tool-section select, .graph-tool-section textarea { color: var(--vscode-input-foreground); background: var(--vscode-input-background); border: 1px solid var(--vscode-input-border,var(--dialogue-rule)); border-radius: 4px; min-width: 0; padding: 5px; width: 100%; }
.graph-tool-section input[type=color] { min-height: 32px; padding: 3px; }
.graph-tool-section p { margin: 0; }
.writing-section-actions, .writing-row-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 5px; }
.writing-section-actions { margin-bottom: 4px; }
.writing-lines { display: grid; gap: 8px; }
.writing-line, .writing-add { display: grid; gap: 7px; padding: 10px; border: 1px solid var(--dialogue-rule); border-radius: 5px; min-width: 0; }
.writing-line-heading { display: flex; align-items: center; gap: 8px; justify-content: space-between; }
.writing-line-heading label { flex: 1; }
.writing-line-heading small { color: var(--dialogue-muted); font-size: 11px; }
.writing-line textarea, .writing-add textarea { font: inherit; line-height: 1.5; resize: vertical; min-height: 48px; }
.writing-row-actions button { padding: 3px 7px; font-size: 11px; }
.writing-row-actions button:first-child { margin-right: auto; }
.writing-add { background: var(--dialogue-raised); }
.writing-add #writing-insert, .writing-row-actions .writing-save { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
.writing-conflict { font-size: 11px; color: var(--vscode-editorWarning-foreground,var(--dialogue-muted)); }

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
  .graph-workspace:has(.graph-tools:not([hidden])) { display: grid; grid-template-columns: minmax(0,1fr) minmax(320px, 380px); gap: 12px; align-items: start; }
  .graph-workspace:has(.graph-tools:not([hidden])) .graph-tools { margin: 0; max-height: clamp(360px, calc(100vh - 310px), 780px); overflow: auto; }
  .graph-workspace .graph-proposal-grid { grid-template-columns: 1fr; }
  #graph-back-to-map { display: none; }
}
@media (max-width: 680px) { .graph-proposal-grid { grid-template-columns: 1fr; } }
`;

// Executed inside the preview document. Graph edits are proposals owned by the host.
function installGraphAuthoring(uri, sections, routes, nodes, initialLayout, projectEntries, authoringSpeakers, onLayoutChange) {
  const $ = id => document.getElementById(id);
  let selected = 0;
  let rows = new Map(initialLayout.map(row => [row.key, row]));
  let proposal;
  let colorCleared = false;
  let pending = false;
  let discardResponse = false;
  let fresh = true;
  let initialized = false;
  const prior = vscode.getState()?.dialogueGraphTools;
  let toolsOpen = prior?.uri === uri && prior.open === true;
  let activeTab = prior?.uri === uri && ["write", "source", "layout", "character"].includes(prior.tab) ? prior.tab : "write";
  const storedDrafts = vscode.getState()?.dialogueWritingDrafts;
  const drafts = new Map(storedDrafts?.uri === uri ? storedDrafts.rows : []);
  function saveDrafts() {
    vscode.setState({ ...vscode.getState(), dialogueWritingDrafts: { uri, rows: [...drafts] } });
  }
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
    if (initialized && toolsOpen && tab === "write") renderWriting();
  }
  function toggleTools(open, scroll = false) {
    toolsOpen = open;
    $("dialogue-graph-tools").hidden = !open;
    $("graph-toggle-tools").setAttribute("aria-expanded", String(open));
    saveTools();
    if (initialized && open && activeTab === "write") renderWriting();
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
  const speakerCandidates = new Map(authoringSpeakers.map(item => [item.id, item.name ? item.name + " · " + item.id : item.id]));
  for (const entry of sections) for (const line of entry.lines) {
    if (line.speaker && !speakerCandidates.has(line.speaker)) speakerCandidates.set(line.speaker, line.character?.name || line.speaker);
  }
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
    if (pending) discardResponse = true;
    proposal = undefined;
    $("graph-proposal").hidden = true;
    $("graph-apply").disabled = true;
    $("graph-write-panel").inert = !fresh || pending;
  }
  function updateProposeEnabled() {
    const kind = $("graph-operation").value;
    const isRoute = kind === "editRoute" || kind === "removeRoute";
    $("graph-propose").disabled = !fresh || pending || (kind === "editLine" && !section()?.lines?.length) ||
      (isRoute && !$("graph-route").options.length) || (kind !== "addSection" && !section());
  }
  function proposeEdit(edit) {
    if (!fresh || pending) return;
    clearProposal();
    pending = true;
    discardResponse = false;
    updateProposeEnabled();
    $("graph-write-panel").inert = true;
    $("graph-edit-status").textContent = "Validating source edit…";
    vscode.postMessage({ command: "dialogueGraphPropose", uri, edit });
  }
  function writingOptions(select, speaker) {
    const candidates = new Map(speakerCandidates);
    if (speaker && !candidates.has(speaker)) candidates.set(speaker, speaker);
    setOptions(select, [{ value: "", label: "Narration" }, ...[...candidates].map(([value, label]) => ({ value, label }))]);
    select.value = speaker || "";
  }
  function writingButton(label, title, handler, disabled = false) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = label;
    button.title = title;
    button.setAttribute("aria-label", title);
    button.disabled = disabled;
    button.onclick = handler;
    return button;
  }
  function openSourceOperation(kind) {
    selectToolTab("source");
    $("graph-operation").value = kind;
    configureOperation();
    if (kind === "addSection" || kind === "renameSection") $("graph-label").focus();
  }
  function renderWriting() {
    const lines = section()?.lines || [];
    const container = $("writing-lines");
    container.replaceChildren();
    $("writing-empty").hidden = !!lines.length;
    $("writing-limit").hidden = !section()?.limited;
    $("writing-add").hidden = !lines.length || section()?.limited;
    $("writing-rename-section").disabled = !section();
    $("writing-remove-section").disabled = !section() || sections.length === 1;
    writingOptions($("writing-speaker"), "");
    setOptions($("writing-before"), lines.map((line, index) => ({ value: line.id, label: (index + 1) + ". " + line.text.slice(0, 60) })));
    $("writing-before").value = lines.at(-1)?.id || "";
    const addKey = "new:" + section()?.label;
    $("writing-text").value = drafts.get(addKey)?.text || "";
    if (drafts.has(addKey)) {
      $("writing-speaker").value = drafts.get(addKey).speaker;
      if (lines.some(line => line.id === drafts.get(addKey).before)) $("writing-before").value = drafts.get(addKey).before;
    }
    for (const [index, line] of lines.entries()) {
      const row = document.createElement("div");
      row.className = "writing-line";
      row.dataset.lineId = line.id;
      const heading = document.createElement("div");
      heading.className = "writing-line-heading";
      const speakerLabel = document.createElement("label");
      speakerLabel.textContent = "Speaker";
      const speaker = document.createElement("select");
      writingOptions(speaker, line.speaker);
      speakerLabel.append(speaker);
      const role = document.createElement("small");
      role.textContent = line.end ? "End" : line.choiceCount ? "Choices" : "";
      heading.append(speakerLabel, role);
      const text = document.createElement("textarea");
      const original = line.authored ?? line.text;
      text.rows = 3;
      text.value = original;
      text.setAttribute("aria-label", "Dialogue line " + (index + 1));
      let draft = drafts.get(line.id);
      if (draft?.text === original && draft.speaker === (line.speaker || "")) {
        drafts.delete(line.id);
        saveDrafts();
        draft = undefined;
      }
      if (draft) {
        text.value = draft.text;
        writingOptions(speaker, draft.speaker);
      }
      const changed = () => text.value !== original || speaker.value !== (line.speaker || "");
      const edit = kind => ({ kind, section: section().label, id: line.id });
      const actions = document.createElement("div");
      actions.className = "writing-row-actions";
      const save = writingButton("Review edit", "Review line " + (index + 1) + " edit", () => proposeEdit({
        ...edit("writeLine"), text: text.value, speaker: speaker.value || null,
      }), !changed());
      save.className = "writing-save";
      const reset = writingButton("Reset", "Reset line draft", () => {
        draft = undefined;
        row.querySelector(".writing-conflict")?.remove();
        text.value = original;
        speaker.value = line.speaker || "";
        update();
      }, !changed());
      const update = () => {
        if (changed()) drafts.set(line.id, { text: text.value, speaker: speaker.value, original: draft?.original ?? original, originalSpeaker: draft?.originalSpeaker ?? (line.speaker || "") });
        else drafts.delete(line.id);
        saveDrafts();
        save.disabled = !changed();
        reset.disabled = !changed();
        clearProposal();
      };
      text.oninput = update;
      text.onkeydown = event => { if (event.key === "Enter" && !event.isComposing) { event.preventDefault(); if (changed()) save.click(); } };
      speaker.onchange = update;
      const final = index === lines.length - 1 || section()?.limited;
      actions.append(save, reset,
        writingButton("↑", "Move line up", () => proposeEdit({ ...edit("moveLine"), before: lines[index - 1].id }), final || index === 0),
        writingButton("↓", "Move line down", () => proposeEdit({ ...edit("moveLine"), before: lines[index + 2].id }), final || index >= lines.length - 2),
        writingButton("Remove", "Remove line " + (index + 1), () => proposeEdit(edit("removeLine")), final));
      row.append(heading, text, actions);
      if (draft && (draft.original !== original || draft.originalSpeaker !== (line.speaker || ""))) {
        const conflict = document.createElement("small");
        conflict.className = "writing-conflict";
        conflict.textContent = "Source changed while editing. Review your draft or reset it.";
        row.append(conflict);
      }
      container.append(row);
    }
  }
  $("writing-new-section").onclick = () => openSourceOperation("addSection");
  $("writing-rename-section").onclick = () => openSourceOperation("renameSection");
  $("writing-remove-section").onclick = () => openSourceOperation("removeSection");
  function saveNewLine() {
    drafts.set("new:" + section()?.label, { text: $("writing-text").value, speaker: $("writing-speaker").value, before: $("writing-before").value });
    saveDrafts();
    clearProposal();
  }
  for (const id of ["writing-text", "writing-speaker", "writing-before"]) $(id).oninput = saveNewLine;
  $("writing-text").onkeydown = event => { if (event.key === "Enter" && !event.isComposing) { event.preventDefault(); $("writing-insert").click(); } };
  $("writing-insert").onclick = () => proposeEdit({ kind: "addLine", section: section().label,
    before: $("writing-before").value, speaker: $("writing-speaker").value || null, text: $("writing-text").value });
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
    if (toolsOpen && activeTab === "write") renderWriting();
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
    for (const [key, row] of rows) {
      if (key.startsWith("route:")) rows.delete(key);
      else { delete row.x; delete row.y; }
    }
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
    proposeEdit(edit);
  });
  $("graph-apply").addEventListener("click", () => {
    if (!fresh || !proposal) return;
    $("graph-apply").disabled = true;
    $("graph-write-panel").inert = true;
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
    if (data.type === "dialogueGraphApplied") {
      const edit = data.edit;
      if (edit?.kind === "addLine") {
        const key = "new:" + edit.section;
        const draft = drafts.get(key);
        if (draft?.text === edit.text && draft.speaker === (edit.speaker || "") && draft.before === edit.before) {
          drafts.delete(key);
          saveDrafts();
          if (section()?.label === edit.section) $("writing-text").value = "";
        }
      }
      if (edit?.kind === "removeLine" && drafts.delete(edit.id)) saveDrafts();
      return;
    }
    if (data.type !== "dialogueGraphProposal") return;
    pending = false;
    $("graph-write-panel").inert = !fresh;
    updateProposeEnabled();
    if (discardResponse) {
      discardResponse = false;
      $("graph-edit-status").textContent = "Selection changed. Review the edit again.";
      return;
    }
    $("graph-edit-status").textContent = data.error || "Review the source change, then apply it.";
    if (!data.id || !fresh) return;
    proposal = data.id;
    $("graph-before").textContent = data.before;
    $("graph-after").textContent = data.after;
    $("graph-proposal").hidden = false;
    $("graph-apply").disabled = false;
    $("graph-proposal").scrollIntoView({ block: "nearest" });
  });
  initialized = true;
  select(0);
  return {
    select,
    route(key, routing) {
      if (!key) return;
      if (routing) patchRow(key, { routing });
      else rows.delete(key);
      saveLayout();
    },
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
