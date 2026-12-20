"use strict";

function graphAuthoringHtml(readerHtml, outlineHtml) {
  return `<section id="dialogue-graph-tools" class="graph-tools" aria-label="Dialogue section">
    <div class="dialogue-panel-chrome">
    <div class="graph-tool-header"><strong id="graph-panel-title">Dialogue</strong><strong id="graph-selected" hidden></strong><div class="dialogue-panel-actions"><button id="graph-back-to-map" type="button">Map</button><button id="expand-dialogue" type="button" aria-pressed="false">Expand</button><button id="close-dialogue" type="button" aria-label="Collapse dialogue panel" title="Collapse dialogue panel">×</button></div></div>
    <div class="graph-tool-tabs" role="group" aria-label="Dialogue section tools">
      <button type="button" data-graph-tab="read" aria-pressed="true">Read</button>
      <button type="button" data-graph-tab="write" aria-pressed="false">Write</button>
      <button type="button" data-graph-tab="source" aria-pressed="false">Flow edits</button>
      <button type="button" data-graph-tab="layout" aria-pressed="false">Layout</button>
      <button type="button" data-graph-tab="character" aria-pressed="false">Character</button>
    </div>
    <div id="writing-format-toolbar" class="writing-format-toolbar" role="group" aria-label="Format selected dialogue text" hidden>
      <button type="button" data-writing-format="emphasis" aria-label="Emphasis" title="Emphasis" disabled><b>B</b></button>
      <button type="button" data-writing-format="thought" aria-label="Thought / italic" title="Thought / italic" disabled><i>I</i></button>
      <button type="button" data-writing-format="underline" aria-label="Underline" title="Underline" disabled><u>U</u></button>
      <button type="button" data-writing-format="strike" aria-label="Strikethrough" title="Strikethrough" disabled><s>S</s></button>
      <span class="format-divider" aria-hidden="true"></span>
      <button type="button" data-writing-format="highlight" aria-label="Highlight" title="Highlight" disabled>Highlight</button>
      <button type="button" data-writing-format="whisper" aria-label="Whisper" title="Whisper" disabled>Whisper</button>
      <span id="writing-format-status" role="status"></span>
    </div>
    </div>
    ${outlineHtml}
    <div id="graph-read-panel"><main id="conversation-reader">${readerHtml}</main></div>
    <div class="graph-tool-section" id="graph-write-panel" hidden>
      <div class="writing-section-actions"><button id="writing-new-line" type="button">+ Line</button><div><button id="writing-new-section" type="button">+ Section</button><button id="writing-rename-section" type="button">Rename</button><button id="writing-duplicate-section" type="button">Duplicate…</button><button id="writing-remove-section" type="button">Remove…</button></div></div>
      <details class="writing-entry-settings" id="writing-entry-settings">
        <summary>Entry point <span id="writing-entry-status" class="meta"></span></summary>
        <div class="writing-control-fields">
          <div id="writing-document-create" class="writing-control-fields">
            <label>Document ID <input id="writing-document-id" maxlength="128" placeholder="story.harbor"></label>
            <button type="button" id="writing-document-review">Review document ID</button>
          </div>
          <div id="writing-document-existing" class="writing-routes-heading" hidden><span id="writing-document-name"></span><button type="button" id="writing-document-rename">Rename ID…</button></div>
          <div class="writing-routes-heading"><strong id="writing-entry-name"></strong><button type="button" id="writing-entry-toggle"></button></div>
          <p class="meta" id="writing-entry-hint"></p>
        </div>
      </details>
      <div id="writing-control-editor" class="writing-choice-editor writing-control-editor" hidden>
        <div class="writing-routes-heading"><strong id="writing-control-title">New section</strong><button id="writing-control-cancel" type="button">Cancel</button></div>
        <label id="writing-control-label-field">Section label <input id="writing-control-label" maxlength="128" placeholder="next_section"></label>
        <label>Section type <select id="writing-control-kind"></select></label>
        <p id="writing-control-availability" class="meta"></p>
        <label id="writing-control-text-field">Opening line <textarea id="writing-control-text" data-field-kind="line" rows="2" placeholder="Write a line…"></textarea></label>
        <label id="writing-control-duration-field" hidden>Wait (seconds) <input id="writing-control-duration" type="number" min="0" max="86400" step="any" value="0.5"></label>
        <div id="writing-control-condition-fields" class="writing-control-fields" hidden>
          <label>Condition <input id="writing-control-condition" maxlength="8192" placeholder="context.ready"></label>
          <label id="writing-control-path-field">Insert context field <select id="writing-control-path"></select></label>
        </div>
        <div id="writing-control-action-fields" class="writing-control-fields" hidden>
          <label>Host action <select id="writing-control-action"></select></label>
          <p class="meta" id="writing-control-action-contract"></p>
          <label>Payload (JSON) <textarea id="writing-control-payload" rows="3" spellcheck="false" maxlength="65536"></textarea></label>
        </div>
        <label id="writing-control-target-field" hidden>Destination <select id="writing-control-target"></select></label>
        <div id="writing-control-outcomes" class="writing-control-fields" hidden>
          <label><span id="writing-control-yes-label">If true</span><select id="writing-control-yes"></select></label>
          <label><span id="writing-control-no-label">If false</span><select id="writing-control-no"></select></label>
        </div>
        <p class="meta" id="writing-control-error" role="status"></p>
        <div class="writing-choice-actions"><button id="writing-control-review" type="button" class="writing-save">Review section</button></div>
      </div>
      <div id="writing-lines" class="writing-lines"></div>
      <p id="writing-empty" class="meta" hidden>This section controls flow.</p>
      <p id="writing-limit" class="meta" hidden>Showing the first 100 lines. Open source to edit the full section.</p>
      <div id="writing-routes-section" class="writing-routes-section" hidden>
        <div class="writing-routes-heading"><strong id="writing-routes-title">Choices</strong><button id="writing-add-choice" type="button" aria-expanded="false" aria-controls="writing-choice-add">+ Choice</button></div>
        <div id="writing-routes"></div>
        <p id="writing-route-limit" class="meta" hidden>Showing a limited number of connections. Open source to reorder additional choices.</p>
        <div id="writing-choice-add" class="writing-choice-editor" hidden>
          <label>Choice text <textarea id="writing-choice-text" data-field-kind="choice" rows="1" placeholder="Write a reply…"></textarea></label>
          <label>Destination <select id="writing-choice-target"></select></label>
          <div id="writing-choice-new-section" class="writing-choice-new-section" hidden>
            <label>Section label <input id="writing-choice-label" maxlength="128" placeholder="next_section"></label>
            <label>Opening line <textarea id="writing-choice-opening" rows="1"></textarea></label>
          </div>
          <div class="writing-choice-actions"><button id="writing-choice-cancel" type="button">Cancel</button><button id="writing-choice-insert" class="writing-save" type="button">Review choice</button></div>
        </div>
      </div>
      <div id="writing-add" class="writing-add">
        <strong>New line</strong>
        <label>Speaker <select id="writing-speaker"></select></label>
        <textarea id="writing-text" rows="2" aria-label="New line" placeholder="Write a line of dialogue…"></textarea>
        <div class="writing-insert-actions"><label>Insert before <select id="writing-before"></select></label><button id="writing-insert" type="button">Add line</button></div>
      </div>
    </div>
    <div class="graph-tool-section" id="graph-source-panel" hidden>
      <label>Action <select id="graph-operation">
        <option value="addSection">New section</option><option value="renameSection">Rename section</option>
        <option value="duplicateSection">Duplicate section</option><option value="editLine">Edit line</option><option value="removeSection">Remove section</option>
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
.graph-tools { min-width: 0; padding: 0 0 16px; background: var(--dialogue-bg); }
.dialogue-panel-chrome { position: sticky; top: 0; z-index: 2; background: var(--dialogue-bg); }
.graph-tool-header { display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 6px; padding: 10px 16px 8px; }
.graph-tool-header strong { font-size: 16px; font-weight: 650; overflow-wrap: anywhere; }
.graph-tool-header button { font-size: 11px; padding: 4px 7px; background: transparent; }
.dialogue-panel-actions { display: flex; gap: 2px; align-items: center; }
#close-dialogue { font-size: 17px; line-height: 1; min-width: 26px; }
#graph-read-panel main { padding: 18px 16px 24px; overflow: visible; }
.graph-tools > .section-list { margin: 12px 16px 0; }
.graph-tool-tabs { display: flex; flex-wrap: nowrap; overflow-x: auto; scrollbar-width: thin; gap: 2px; padding: 0 12px; border-bottom: 1px solid var(--dialogue-rule); }
.graph-tool-tabs button { flex: 1 0 auto; padding: 8px 6px; white-space: nowrap; background: transparent; border-color: transparent; border-radius: 4px 4px 0 0; color: var(--dialogue-muted); font-weight: 500; }
.graph-tool-tabs button[aria-pressed=true] { color: var(--dialogue-text); font-weight: 650; box-shadow: inset 0 -2px var(--dialogue-accent); }
.graph-tool-tabs button:hover:not(:disabled) { color: var(--dialogue-text); background: var(--dialogue-paper); border-color: transparent; }
.writing-format-toolbar { display: flex; flex-wrap: wrap; gap: 2px; align-items: center; padding: 5px 16px; border-bottom: 1px solid var(--dialogue-rule); }
.writing-format-toolbar button { min-width: 28px; padding: 4px 7px; background: transparent; font-size: 12px; }
.writing-format-toolbar button:hover:not(:disabled) { background: var(--dialogue-raised); }
.writing-format-toolbar .format-divider { width: 1px; height: 18px; background: var(--dialogue-rule); margin: 0 4px; }
#writing-format-status { font-size: 11px; flex-basis: 100%; color: var(--dialogue-muted); overflow-wrap: anywhere; }
#writing-format-status:empty { display: none; }
#graph-toggle-tools[aria-expanded=true] { color: var(--dialogue-link); background: var(--dialogue-raised); }
.graph-tool-actions { display: flex; flex-wrap: wrap; gap: 6px; }
.graph-tool-actions button { flex: 1; }
.graph-tool-section { min-width: 0; display: grid; align-content: start; gap: 12px; padding: 14px 16px; }
.graph-tool-section h3, #graph-proposal h3 { font-size: 13px; margin: 0; }
.graph-character-tools { display: grid; gap: 8px; }
.graph-tool-section label { display: grid; gap: 4px; font-size: 12px; min-width: 0; color: var(--dialogue-muted); }
.graph-tool-section input, .graph-tool-section select, .graph-tool-section textarea {
  color: var(--vscode-input-foreground); background: var(--vscode-input-background);
  border: 1px solid var(--vscode-input-border,var(--dialogue-rule)); border-radius: 4px;
  min-width: 0; padding: 6px 8px; width: 100%; max-width: none; margin: 0;
}
.graph-tool-section input[type=color] { min-height: 32px; padding: 3px; }
.graph-tool-section p { margin: 0; }
#graph-propose, #graph-apply-character-color { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
.writing-section-actions, .writing-row-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; }
.writing-section-actions { justify-content: space-between; padding-bottom: 8px; border-bottom: 1px solid var(--dialogue-rule); }
.writing-section-actions > div { display: flex; flex-wrap: wrap; gap: 2px; }
.writing-section-actions button { background: transparent; padding: 4px 7px; font-size: 12px; }
#writing-new-line:not(:disabled) { background: var(--dialogue-raised); font-weight: 600; }
#writing-new-line:hover:not(:disabled) { background: var(--vscode-toolbar-hoverBackground,var(--dialogue-raised)); }
.writing-lines { display: grid; gap: 0; }
.writing-line { display: grid; grid-template-columns: 28px minmax(0,1fr); gap: 6px 10px; padding: 11px 0; border-bottom: 1px solid var(--dialogue-rule); min-width: 0; }
.writing-line:first-child { padding-top: 2px; }
.writing-avatar {
  grid-column: 1; grid-row: 1; align-self: center; display: grid; place-items: center; width: 28px; height: 28px;
  border-radius: 6px; background: color-mix(in srgb, var(--dialogue-bg) 80%, var(--speaker-accent,var(--dialogue-muted)));
  color: color-mix(in srgb, var(--dialogue-text) 52%, var(--speaker-accent,var(--dialogue-muted)));
  font-size: 11px; font-weight: 650;
}
.narration-avatar { background: var(--dialogue-paper); color: var(--dialogue-muted); }
.writing-line-heading { grid-column: 2; display: flex; align-items: center; justify-content: space-between; min-width: 0; gap: 8px; }
.writing-line-heading label { flex: 1; }
.writing-line-heading select {
  background: transparent; border-color: transparent; padding: 4px 5px; font-weight: 600; font-size: 13px;
}
.writing-line-heading select:hover, .writing-line-heading select:focus-visible { background: var(--vscode-input-background); border-color: var(--dialogue-rule); }
.writing-line-heading small { margin: 0; color: var(--dialogue-muted); font-size: 11px; white-space: nowrap; }
.writing-line textarea, .writing-add textarea {
  font: 13px/1.55 var(--vscode-font-family); field-sizing: content; resize: vertical; min-height: 54px; max-height: 260px;
  overflow-wrap: anywhere; padding: 8px; background: var(--dialogue-paper); border-color: transparent;
}
.writing-line textarea { grid-column: 2; }
.writing-line textarea:hover, .writing-line textarea:focus-visible, .writing-line.has-draft textarea { border-color: var(--dialogue-rule); background: var(--vscode-input-background); }
.writing-line textarea:focus-visible { outline-offset: 0; outline-width: 1px; }
.writing-row-actions { grid-column: 2; justify-content: flex-end; gap: 2px; }
.writing-row-actions button { padding: 4px 6px; font-size: 11px; background: transparent; color: var(--dialogue-muted); }
.writing-row-actions button:hover:not(:disabled) { color: var(--dialogue-text); }
.writing-row-actions button:disabled { color: var(--vscode-disabledForeground); }
.writing-row-actions .writing-save:not(:disabled), .writing-add #writing-insert {
  background: var(--vscode-button-background); color: var(--vscode-button-foreground); font-weight: 550;
}
.writing-row-actions .writing-save { margin-right: auto; }
.writing-row-actions .writing-save:disabled, .writing-row-actions .writing-reset:disabled { display: none; }
.writing-conflict { grid-column: 2; font-size: 11px; color: var(--vscode-editorWarning-foreground,var(--dialogue-muted)); }
.writing-add { display: grid; gap: 8px; padding: 12px; background: var(--dialogue-paper); border-radius: 6px; min-width: 0; }
.writing-add > strong { font-size: 12px; font-weight: 600; }
.writing-add textarea { background: var(--vscode-input-background); border-color: var(--dialogue-rule); }
.writing-insert-actions { display: flex; flex-wrap: wrap; align-items: end; gap: 8px; }
.writing-insert-actions label { flex: 1; min-width: 100px; }
.writing-insert-actions button { min-height: 30px; }
.writing-routes-section { display: grid; gap: 4px; }
.writing-routes-heading { display:flex; justify-content:space-between; align-items:center; gap:8px; padding: 6px 0; }
.writing-routes-heading button { background: transparent; color: var(--dialogue-link); }
#writing-routes { display:grid; }
.writing-route {
  display: grid; grid-template-columns: minmax(0,1fr); gap: 3px; text-align: left; padding: 8px 10px;
  background: transparent; border-bottom: 1px solid var(--dialogue-rule); border-radius: 0;
}
.writing-route-label { color: var(--dialogue-text); overflow-wrap: anywhere; }
.writing-route-target { font-size: 11px; color: color-mix(in srgb,var(--route-color,var(--dialogue-link)) 60%,var(--dialogue-text)); overflow-wrap:anywhere; }
.writing-choice { display: grid; min-width: 0; gap: 4px; padding: 4px 0; border-bottom: 1px solid var(--dialogue-rule); }
.writing-choice .writing-route { border-bottom: 0; }
.writing-choice .writing-route[aria-expanded=true] { grid-template-columns: minmax(0,1fr) auto; align-items: center; padding-block: 5px; color: var(--dialogue-muted); }
.writing-choice-actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 3px; align-items: center; }
.writing-choice-actions button { background: transparent; color: var(--dialogue-muted); font-size: 11px; padding: 4px 7px; }
.writing-choice-actions .writing-save:not(:disabled) { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
.writing-choice-actions button:disabled { color: var(--vscode-disabledForeground); }
.writing-choice-meta { margin: 0; font-size: 11px; color: var(--dialogue-muted); }
.writing-choice-editor, .writing-choice-new-section { display: grid; min-width: 0; gap: 8px; padding: 10px; background: var(--dialogue-paper); border-radius: 4px; }
.writing-choice-new-section { padding: 0; }
.writing-entry-settings { padding: 8px 0; border-bottom: 1px solid var(--dialogue-rule); }
.writing-entry-settings > summary { cursor: pointer; font-size: 12px; }
.writing-entry-settings > summary .meta { margin-left: 6px; }
.writing-entry-settings > .writing-control-fields { margin-top: 8px; }
.writing-entry-settings button { justify-self: start; }
.writing-choice-rules { border-top: 1px solid var(--dialogue-rule); padding-top: 8px; }
.writing-choice-rules > summary, .writing-condition-builder > summary { cursor: pointer; font-size: 12px; color: var(--vscode-foreground); }
.writing-choice-rule-fields, .writing-condition-builder-fields { display: grid; min-width: 0; gap: 8px; margin-top: 8px; }
.writing-condition-builder-fields { padding: 8px; background: var(--dialogue-bg); border: 1px solid var(--dialogue-rule); border-radius: 4px; }
.writing-condition-builder-fields button { justify-self: end; }
.writing-choice-rules input { font-family: var(--vscode-editor-font-family); }
.writing-control-fields, .writing-control-editor { display: grid; gap: 8px; min-width: 0; }
.writing-control-editor { border: 1px solid var(--dialogue-rule); }
#writing-control-error:empty, #writing-control-availability:empty { display: none; }
#writing-control-error { color: var(--vscode-errorForeground); }
#writing-control-payload { font-family: var(--vscode-editor-font-family); }
.writing-choice-editor textarea { font: 13px/1.5 var(--vscode-font-family); field-sizing: content; min-height: 34px; max-height: 160px; resize: vertical; }
.graph-organization { display: grid; grid-template-columns: minmax(0,1fr) 90px; gap: 8px; }
#graph-edit-status { white-space: pre-wrap; overflow-wrap: anywhere; margin: 0 16px; font-size: 12px; }
#graph-edit-status:empty { display: none; }
#graph-proposal { position: sticky; bottom: 0; z-index: 1; padding: 12px 16px; border-top: 1px solid var(--dialogue-accent); background: var(--dialogue-paper); }
.graph-proposal-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-top: 8px; }
.graph-proposal-grid > div { min-width: 0; font-size: 12px; }
.graph-proposal-grid pre { white-space: pre-wrap; overflow-wrap: anywhere; max-height: 140px; overflow: auto; margin: 4px 0; background: var(--vscode-textCodeBlock-background); padding: 8px; border-radius: 4px; }
.graph-proposal-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 8px; }
#graph-apply { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
.dialogue-node .node-header { background: color-mix(in srgb, var(--dialogue-paper) 80%, var(--node-color, var(--dialogue-paper))); }
#dialogue-panel .graph-proposal-grid { grid-template-columns: 1fr; }
.dialogue-only #dialogue-panel .graph-proposal-grid { grid-template-columns: repeat(2,minmax(0,1fr)); }
@media (min-width: 951px) { #graph-back-to-map { display: none; } }
@media (max-width: 680px) { .dialogue-only #dialogue-panel .graph-proposal-grid { grid-template-columns: 1fr; } }
@media (max-width: 450px) {
  .graph-tool-tabs { padding-inline: 6px; }
  .graph-tool-tabs button { padding-inline: 4px; font-size: 12px; }
}

`;

// Executed inside the preview document. Graph edits are proposals owned by the host.
function installGraphAuthoring(uri, sections, routes, nodes, initialLayout, projectEntries, authoringSpeakers, richText, contracts, documentId, onLayoutChange) {
  const $ = id => document.getElementById(id);
  let selected = 0;
  let rows = new Map(initialLayout.map(row => [row.key, row]));
  let proposal;
  let colorCleared = false;
  let pending = false;
  let discardResponse = false;
  let fresh = true;
  let initialized = false;
  let formatField;
  let formatPending;
  let formatSerial = 0;
  let choiceComposerSection;
  let creatingSection = false;
  const formatButtons = [...document.querySelectorAll("[data-writing-format]")];
  const prior = vscode.getState()?.dialogueGraphTools;
  let toolsOpen = false;
  let activeTab = prior?.uri === uri && prior.workspace === true && ["read", "write", "source", "layout", "character"].includes(prior.tab) ? prior.tab : "read";
  const storedDrafts = vscode.getState()?.dialogueWritingDrafts;
  const drafts = new Map(storedDrafts?.uri === uri ? storedDrafts.rows : []);
  creatingSection = drafts.has("section:new");
  function updateFormatToolbar() {
    const visible = richText && activeTab === "write";
    $("writing-format-toolbar").hidden = !visible;
    const enabled = visible && fresh && !pending && !$("graph-write-panel").inert && !formatPending && formatField?.isConnected &&
      !formatField.closest("[hidden]") &&
      formatField.selectionStart < formatField.selectionEnd;
    for (const button of formatButtons) button.disabled = !enabled;
  }
  function resetFormatSelection() {
    formatField = undefined;
    formatPending = undefined;
    $("writing-format-status").textContent = "";
    updateFormatToolbar();
  }
  function isWritingText(element) {
    return element?.matches("#writing-control-text, #writing-text, .writing-line textarea, #writing-choice-text, #writing-choice-opening, .writing-choice-editor textarea[data-field-kind]");
  }
  function trackFormatSelection(event) {
    if (!isWritingText(event.target)) return;
    if (formatField !== event.target) {
      formatField = event.target;
      formatPending = undefined;
      $("writing-format-status").textContent = "";
    }
    updateFormatToolbar();
  }
  $("graph-write-panel").addEventListener("focusin", trackFormatSelection);
  $("graph-write-panel").addEventListener("select", trackFormatSelection);
  $("graph-write-panel").addEventListener("keyup", trackFormatSelection);
  $("graph-write-panel").addEventListener("pointerup", trackFormatSelection);
  document.addEventListener("selectionchange", () => {
    if (isWritingText(document.activeElement)) trackFormatSelection({ target: document.activeElement });
  });
  $("graph-write-panel").addEventListener("input", event => {
    if (event.target !== formatField) return;
    formatPending = undefined;
    $("writing-format-status").textContent = "";
    updateFormatToolbar();
  });
  for (const button of formatButtons) {
    button.addEventListener("mousedown", event => event.preventDefault());
    button.addEventListener("click", () => {
      if (button.disabled || !formatField?.isConnected) return;
      const field = formatField;
      const request = ++formatSerial;
      const text = field.value;
      const start = field.selectionStart;
      const end = field.selectionEnd;
      formatPending = { request, field, text, start, end };
      $("writing-format-status").textContent = "Formatting selection…";
      updateFormatToolbar();
      vscode.postMessage({ command: "dialogueFormatDraft", uri, request, text, start, end, field: field.dataset.fieldKind || "line", format: button.dataset.writingFormat });
    });
  }
  function saveDrafts() {
    vscode.setState({ ...vscode.getState(), dialogueWritingDrafts: { uri, rows: [...drafts] } });
  }
  function saveTools() {
    vscode.setState({ ...vscode.getState(), dialogueGraphTools: { uri, workspace: true, tab: activeTab } });
  }
  function selectToolTab(tab) {
    activeTab = tab;
    $("graph-panel-title").hidden = tab !== "read";
    $("graph-selected").hidden = tab === "read";
    for (const button of document.querySelectorAll("[data-graph-tab]")) {
      const selected = button.dataset.graphTab === tab;
      button.setAttribute("aria-pressed", String(selected));
      $("graph-" + button.dataset.graphTab + "-panel").hidden = !selected;
    }
    saveTools();
    if (initialized && toolsOpen && tab === "write") renderWriting();
    if (tab !== "write") resetFormatSelection();
    updateFormatToolbar();
    $("graph-toggle-tools").setAttribute("aria-expanded", String(toolsOpen && activeTab === "write"));
  }
  function openPanel(scroll = false) {
    document.dispatchEvent(new CustomEvent("dialogue-panel-open", { detail: scroll }));
  }
  document.addEventListener("dialogue-panel-visibility", event => {
    const changed = toolsOpen !== event.detail;
    toolsOpen = event.detail;
    $("graph-toggle-tools").setAttribute("aria-expanded", String(toolsOpen && activeTab === "write"));
    if (changed && initialized && toolsOpen && activeTab === "write") renderWriting();
  });
  $("graph-toggle-tools").addEventListener("click", () => {
    selectToolTab("write");
    openPanel(true);
  });
  document.querySelectorAll("[data-graph-tab]").forEach(button => button.addEventListener("click", () => selectToolTab(button.dataset.graphTab)));
  document.addEventListener("click", event => {
    const button = event.target.closest("[data-edit-line]");
    if (!button) return;
    selectToolTab("write");
    openPanel();
    const row = [...document.querySelectorAll(".writing-line")].find(item => item.dataset.lineId === button.dataset.editLine);
    row?.querySelector("textarea")?.focus();
  });
  selectToolTab(activeTab);
  const setOptions = (select, options) => {
    select.replaceChildren(...options.map(item => {
      const option = document.createElement("option");
      option.value = String(item.value);
      option.textContent = item.label;
      option.disabled = !!item.disabled;
      return option;
    }));
  };
  const currentNode = () => nodes.find(node => node.data.index === selected);
  const section = () => sections[selected];
  const speakerCandidates = new Map(authoringSpeakers.map(item => [item.id, item.name ? item.name + " · " + item.id : item.id]));
  const speakerDetails = new Map(authoringSpeakers.map(item => [item.id, item]));
  for (const entry of sections) for (const line of entry.lines) {
    if (line.speaker && !speakerCandidates.has(line.speaker)) speakerCandidates.set(line.speaker, line.character?.name || line.speaker);
    if (line.speaker) speakerDetails.set(line.speaker, {
      ...speakerDetails.get(line.speaker),
      name: line.character?.name || speakerDetails.get(line.speaker)?.name || line.speaker,
      color: line.character?.color || speakerDetails.get(line.speaker)?.color,
      speakerColor: line.speakerColor,
    });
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
    updateFormatToolbar();
  }
  function updateProposeEnabled() {
    const kind = $("graph-operation").value;
    const isRoute = kind === "editRoute" || kind === "removeRoute";
    $("graph-propose").disabled = !fresh || pending || (kind === "editLine" && !section()?.lines?.length) ||
      (isRoute && !$("graph-route").options.length) || (kind !== "addSection" && !section());
    updateFormatToolbar();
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
  function setWritingIdentity(badge, speaker) {
    const details = speakerDetails.get(speaker);
    const name = details?.name || speaker;
    badge.className = "writing-avatar" + (speaker ? " speaker-" + ((details?.speakerColor ?? 0) % 4) : " narration-avatar");
    badge.textContent = speaker ? name.trim().split(/\s+/u).slice(0, 2).map(word => Array.from(word)[0]).join("").toUpperCase() : "—";
    badge.title = speaker ? name : "Narration";
    if (/^#[0-9a-f]{6}$/i.test(details?.color || "")) badge.style.setProperty("--speaker-accent", details.color);
    else badge.style.removeProperty("--speaker-accent");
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
    if (["addSection", "renameSection", "duplicateSection"].includes(kind)) $("graph-label").focus();
  }
  function openRoute(route) {
    if (selected !== route.section) {
      document.dispatchEvent(new CustomEvent("dialogue-graph-select", { detail: route.section }));
    }
    openSourceOperation("editRoute");
    $("graph-route").value = String(route.index);
    loadRoute();
    openPanel(true);
    $("graph-target").focus();
  }
  function destinationOptions() {
    return [
      ...sections.map(section => ({ value: section.label, label: section.label })),
      ...projectEntries.map(target => ({ value: target, label: target })),
    ];
  }
  function choiceTargets(select, target, allowNew = false) {
    const options = destinationOptions();
    if (target && !options.some(option => option.value === target)) {
      options.push({ value: target, label: target + " (unresolved)" });
    }
    if (allowNew) options.push({ value: "", label: "New section…" });
    setOptions(select, options);
    select.value = target;
  }
  function routeButton(route, action) {
    const button = writingButton("", "Edit connection to " + route.target, action);
    button.className = "writing-route route-" + (["choice", "fallback", "wait", "branchTrue", "branchFalse", "actionSuccess", "actionFailure"].includes(route.kind) ? route.kind : "other");
    const message = document.createElement("span");
    message.className = "writing-route-label";
    message.textContent = route.label;
    const destination = document.createElement("span");
    destination.className = "writing-route-target";
    destination.textContent = "→ " + route.target;
    button.append(message, destination);
    return button;
  }
  function labeledControl(label, control) {
    const element = document.createElement("label");
    element.textContent = label;
    element.append(control);
    return element;
  }
  function conditionEditor(label, input, onChange) {
    const field = document.createElement("select");
    const comparison = document.createElement("select");
    const value = document.createElement("input");
    const booleanValue = document.createElement("select");
    const combine = document.createElement("select");
    const builder = document.createElement("details");
    builder.className = "writing-condition-builder";
    const heading = document.createElement("summary");
    heading.textContent = "Build condition";
    const fields = document.createElement("div");
    fields.className = "writing-condition-builder-fields";
    const contextFields = contracts.contextFields || [];
    builder.addEventListener("toggle", () => {
      if (!builder.open || field.options.length) return;
      setOptions(field, [{ value: "", label: "Choose a field…" }, ...contextFields.map(item => ({
        value: item.path, label: item.path + " · " + item.type + (item.optional ? " (optional)" : ""),
      }))]);
      field.onchange();
    });
    setOptions(booleanValue, [{ value: "true", label: "True" }, { value: "false", label: "False" }]);
    setOptions(combine, [{ value: "", label: "Replace expression" }, { value: "and", label: "Combine with AND" }, { value: "or", label: "Combine with OR" }]);
    const valueLabel = labeledControl("Value", value);
    const booleanLabel = labeledControl("Value", booleanValue);
    const apply = writingButton("Use condition", "Use " + label.toLowerCase() + " comparison", () => {
      const current = contextFields.find(item => item.path === field.value);
      const operator = comparison.value;
      if (!current) return;
      let literal;
      if (operator === "missing" || operator === "present") literal = "nil";
      else if (current.type === "boolean") literal = booleanValue.value;
      else if (current.type === "number") literal = String(Number(value.value));
      else literal = JSON.stringify(value.value);
      const comparisonOperator = operator === "missing" ? "==" : operator === "present" ? "!=" : operator;
      const expression = field.value + " " + comparisonOperator + " " + literal;
      input.value = combine.value && input.value.trim() ? "(" + input.value.trim() + ") " + combine.value + " (" + expression + ")" : expression;
      onChange();
      builder.open = false;
      input.focus();
    }, true);
    function updateBuilder() {
      const current = contextFields.find(item => item.path === field.value);
      const missing = ["missing", "present"].includes(comparison.value);
      const boolean = current?.type === "boolean";
      valueLabel.hidden = !current || missing || boolean;
      booleanLabel.hidden = !current || missing || !boolean;
      value.type = current?.type === "number" ? "number" : "text";
      value.step = "any";
      apply.disabled = !current || (!missing && current.type === "number" && (!value.value.trim() || !Number.isFinite(Number(value.value))));
    }
    field.onchange = () => {
      const current = contextFields.find(item => item.path === field.value);
      const operators = [
        { value: "==", label: "Equals" }, { value: "!=", label: "Does not equal" },
        ...(current?.type === "number" ? [
          { value: ">", label: "Greater than" }, { value: ">=", label: "At least" },
          { value: "<", label: "Less than" }, { value: "<=", label: "At most" },
        ] : []),
        ...(current?.optional ? [{ value: "missing", label: "Is missing" }, { value: "present", label: "Is present" }] : []),
      ];
      setOptions(comparison, operators);
      value.value = "";
      updateBuilder();
    };
    comparison.onchange = updateBuilder;
    value.oninput = updateBuilder;
    field.onchange();
    input.placeholder = "Always";
    input.maxLength = 8192;
    input.setAttribute("aria-label", label);
    input.oninput = onChange;
    fields.append(labeledControl("Context field", field), labeledControl("Comparison", comparison),
      valueLabel, booleanLabel, labeledControl("Apply to expression", combine), apply);
    builder.append(heading, fields);
    builder.hidden = !contextFields.length;
    const wrapper = document.createElement("div");
    wrapper.className = "writing-control-fields";
    wrapper.append(labeledControl(label, input), builder);
    return wrapper;
  }
  function choiceRuleValues(route) {
    return { visible: route.visible || "", enabled: route.enabled || "", reason: route.reason || "", fallback: route.fallback || "" };
  }
  function renderChoice(route, siblings) {
    const index = siblings.indexOf(route);
    const key = "choice:" + route.id;
    const original = route.text ?? route.label;
    const originalRules = choiceRuleValues(route);
    const sameRules = values => Object.keys(originalRules).every(name => values?.[name] === originalRules[name]);
    let draft = drafts.get(key);
    if (draft?.text === original && draft.target === route.target && (!draft.rules || sameRules(draft.rules))) {
      drafts.delete(key);
      saveDrafts();
      draft = undefined;
    }
    const row = document.createElement("div");
    row.className = "writing-choice";
    row.dataset.choiceId = route.id;
    const editor = document.createElement("div");
    editor.className = "writing-choice-editor";
    editor.id = "choice-editor-" + route.index;
    editor.hidden = !draft;
    const text = document.createElement("textarea");
    text.dataset.fieldKind = "choice";
    text.rows = 1;
    text.value = draft?.text ?? original;
    text.setAttribute("aria-label", "Choice " + (index + 1) + " text");
    const destination = document.createElement("select");
    destination.setAttribute("aria-label", "Destination for choice " + (index + 1));
    choiceTargets(destination, draft?.target ?? route.target);
    const destinationLabel = document.createElement("label");
    destinationLabel.textContent = "Destination";
    destinationLabel.append(destination);
    editor.append(text, destinationLabel);
    const rules = document.createElement("details");
    rules.className = "writing-choice-rules";
    const rulesHeading = document.createElement("summary");
    rulesHeading.textContent = "Conditions and fallback";
    rules.open = !!(route.conditional || route.hasReason || (draft?.rules && !sameRules(draft.rules)));
    const ruleFields = document.createElement("div");
    ruleFields.className = "writing-choice-rule-fields";
    const visible = document.createElement("input");
    const enabled = document.createElement("input");
    const reason = document.createElement("textarea");
    reason.rows = 2;
    reason.dataset.fieldKind = "reason";
    reason.setAttribute("aria-label", "Disabled explanation");
    reason.placeholder = "Optional explanation";
    const fallback = document.createElement("select");
    fallback.setAttribute("aria-label", "Fallback destination");
    const fallbackHint = document.createElement("small");
    fallbackHint.className = "writing-choice-meta";
    fallbackHint.textContent = "Shared by all choices. Used when no visible, enabled reply remains.";
    const controls = { visible, enabled, reason, fallback };
    function restoreRules(values) {
      for (const name of ["visible", "enabled", "reason"]) controls[name].value = values[name];
      const options = [{ value: "", label: "No fallback" }, ...destinationOptions()];
      if (values.fallback && !options.some(option => option.value === values.fallback)) {
        options.push({ value: values.fallback, label: values.fallback + " (unresolved)" });
      }
      setOptions(fallback, options);
      fallback.value = values.fallback;
    }
    const ruleValues = () => Object.fromEntries(Object.entries(controls).map(([name, control]) => [name, control.value]));
    restoreRules(draft?.rules || originalRules);
    if (contracts.hasContext) {
      ruleFields.append(conditionEditor("Visible when", visible, update),
        conditionEditor("Enabled when", enabled, update), labeledControl("Disabled explanation", reason),
        labeledControl("Fallback destination", fallback), fallbackHint);
    } else {
      const hint = document.createElement("p");
      hint.className = "meta";
      hint.textContent = "Add a typed context in Dialogue Setup or source to use conditions and fallback.";
      ruleFields.append(hint);
    }
    reason.oninput = update;
    fallback.onchange = update;
    rules.append(rulesHeading, ruleFields);
    editor.append(rules);
    const summary = routeButton(route, () => {
      editor.hidden = !editor.hidden;
      summary.setAttribute("aria-expanded", String(!editor.hidden));
      refreshSummary();
      if (!editor.hidden) text.focus();
      updateFormatToolbar();
    });
    summary.setAttribute("aria-controls", editor.id);
    summary.setAttribute("aria-expanded", String(!editor.hidden));
    const changed = () => text.value !== original || destination.value !== route.target || !sameRules(ruleValues());
    function refreshSummary() {
      summary.querySelector(".writing-route-label").textContent = editor.hidden
        ? (changed() ? text.value : route.label)
        : "Choice " + (index + 1);
      summary.querySelector(".writing-route-target").textContent = editor.hidden ? "→ " + destination.value : "Collapse";
    }
    const actions = document.createElement("div");
    actions.className = "writing-choice-actions";
    const review = writingButton("Review edit", "Review choice " + (index + 1) + " edit", () => {
      const values = ruleValues();
      const common = { text: text.value, target: destination.value };
      if (sameRules(values)) {
        proposeEdit({ kind: "editRoute", route: route.index, ...common });
      } else {
        const rules = Object.fromEntries(Object.entries(values).map(([name, value]) => [name, value.trim() || null]));
        proposeEdit({ kind: "editChoice", section: section().label, id: route.id, ...common, ...rules });
      }
    }, !changed());
    review.className = "writing-save";
    const reset = writingButton("Reset", "Reset choice draft", () => {
      draft = undefined;
      text.value = original;
      destination.value = route.target;
      restoreRules(originalRules);
      row.querySelector(".writing-conflict")?.remove();
      update();
    }, !changed());
    const duplicate = writingButton("Duplicate", "Duplicate choice " + (index + 1), () =>
      proposeEdit({ kind: "duplicateChoice", route: route.index }), changed());
    const limited = section()?.routeLimited;
    actions.append(review, reset,
      writingButton("↑", "Move choice up", () => proposeEdit({ kind: "moveChoice", route: route.index, before: siblings[index - 1].id }), limited || index === 0),
      writingButton("↓", "Move choice down", () => proposeEdit({ kind: "moveChoice", route: route.index, before: siblings[index + 2]?.id ?? null }), limited || index === siblings.length - 1),
      duplicate,
      writingButton("Remove…", "Remove choice " + (index + 1), () => proposeEdit({ kind: "removeRoute", route: route.index })));
    function update() {
      if (changed()) drafts.set(key, {
        text: text.value, target: destination.value, rules: ruleValues(),
        original: draft?.original ?? original, originalTarget: draft?.originalTarget ?? route.target,
        originalRules: draft?.originalRules ?? originalRules,
      });
      else drafts.delete(key);
      saveDrafts();
      review.disabled = !changed();
      reset.disabled = !changed();
      review.hidden = reset.hidden = !changed();
      duplicate.disabled = changed();
      refreshSummary();
      clearProposal();
    }
    text.addEventListener("input", update);
    destination.addEventListener("change", update);
    review.hidden = reset.hidden = !changed();
    row.append(summary, editor, actions);
    if (route.error) {
      const issue = document.createElement("small");
      issue.className = "error";
      issue.textContent = route.error;
      row.append(issue);
    }
    if (route.conditional || route.hasReason) {
      const meta = document.createElement("small");
      meta.className = "writing-choice-meta";
      meta.textContent = [route.conditional ? "Conditional" : "", route.hasReason ? "Disabled reason" : ""].filter(Boolean).join(" · ");
      row.append(meta);
    }
    if (draft && (draft.original !== original || draft.originalTarget !== route.target ||
        (draft.originalRules && !sameRules(draft.originalRules)))) {
      const conflict = document.createElement("small");
      conflict.className = "writing-conflict";
      conflict.textContent = "Source changed while editing. Review the draft or reset it.";
      row.append(conflict);
    }
    refreshSummary();
    return row;
  }
  function newChoiceKey() {
    return "choice-new:" + section()?.label;
  }
  function composerValues() {
    return {
      text: $("writing-choice-text").value,
      target: $("writing-choice-target").value,
      label: $("writing-choice-label").value,
      sectionText: $("writing-choice-opening").value,
    };
  }
  function updateChoiceComposer() {
    const values = composerValues();
    $("writing-choice-new-section").hidden = !!values.target;
    $("writing-choice-insert").disabled = !values.text.trim() ||
      (!values.target && (!values.label.trim() || !values.sectionText.trim()));
    updateFormatToolbar();
  }
  function saveChoiceComposer() {
    drafts.set(newChoiceKey(), composerValues());
    saveDrafts();
    updateChoiceComposer();
    clearProposal();
  }
  function renderChoiceComposer() {
    const draft = drafts.get(newChoiceKey());
    const visible = !$("writing-add-choice").hidden && (choiceComposerSection === section()?.label || !!draft);
    $("writing-choice-add").hidden = !visible;
    $("writing-add-choice").setAttribute("aria-expanded", String(visible));
    $("writing-choice-text").value = draft?.text ?? "";
    choiceTargets($("writing-choice-target"), draft?.target ?? sections[selected + 1]?.label ?? "", true);
    $("writing-choice-label").value = draft?.label ?? "";
    $("writing-choice-opening").value = draft?.sectionText ?? "Welcome.";
    updateChoiceComposer();
  }
  function openChoiceComposer(target) {
    choiceComposerSection = section()?.label;
    renderChoiceComposer();
    if (target !== undefined) {
      $("writing-choice-target").value = target;
      saveChoiceComposer();
    }
    $("writing-choice-text").focus();
  }
  function controlDraftKey() { return creatingSection ? "section:new" : "control:" + section()?.label; }
  function controlDefaults() {
    const step = creatingSection ? undefined : section()?.control;
    const sectionsDefault = sections[selected]?.label || sections[0]?.label || "";
    const other = sections.find(entry => entry.label !== sectionsDefault)?.label || sectionsDefault;
    return {
      label: "", kind: step?.kind || "dialogue", text: "Welcome.", duration: step?.duration ?? "0.5", condition: step?.condition || "true",
      name: step?.name || contracts.actions?.[0]?.name || "", payload: JSON.stringify(step?.payload || {}, null, 2),
      target: step?.target || sectionsDefault, yes: step?.yes || step?.success || sectionsDefault, no: step?.no || step?.failure || other,
    };
  }
  function controlValues() {
    return Object.fromEntries(["label", "kind", "text", "duration", "condition", "name", "payload", "target", "yes", "no"].map(field => [field, $("writing-control-" + (field === "name" ? "action" : field)).value]));
  }
  function updateControlFields() {
    const values = controlValues();
    const kind = values.kind;
    $("writing-control-text-field").hidden = kind !== "dialogue";
    $("writing-control-duration-field").hidden = kind !== "wait";
    $("writing-control-condition-fields").hidden = kind !== "branch";
    $("writing-control-action-fields").hidden = kind !== "action";
    $("writing-control-target-field").hidden = kind !== "wait";
    $("writing-control-outcomes").hidden = !["branch", "action"].includes(kind);
    $("writing-control-yes-label").textContent = kind === "action" ? "On success" : "If true";
    $("writing-control-no-label").textContent = kind === "action" ? "On failure" : "If false";
    const action = contracts.actions?.find(action => action.name === values.name);
    $("writing-control-action-contract").textContent = action?.fields?.map(field => field.path + ": " + field.type + (field.optional ? " (optional)" : "")).join(" · ") || "";
    $("writing-control-availability").textContent = kind === "branch" && !contracts.hasContext ? "Add a typed context in source or Dialogue Setup to author conditions." :
      kind === "action" && !contracts.hasActions ? "Declare a document identity and host actions to author this step." :
      kind === "action" && !action ? "Choose an action from the imported registry." : "";
    $("writing-control-review").disabled = (creatingSection && !values.label.trim()) ||
      (kind === "dialogue" && !values.text.trim()) || (kind === "wait" && !values.duration) ||
      (kind === "branch" && (!contracts.hasContext || !values.condition.trim())) || (kind === "action" && (!contracts.hasActions || !action));
  }
  function renderControlEditor() {
    const existing = section()?.control;
    const editor = $("writing-control-editor");
    editor.hidden = !creatingSection && !existing;
    if (editor.hidden) return;
    const defaults = controlDefaults();
    const draft = drafts.get(controlDraftKey());
    if (!creatingSection && draft) {
      const { original, ...values } = draft;
      if (JSON.stringify(values) === JSON.stringify(defaults)) {
        drafts.delete(controlDraftKey());
        saveDrafts();
      }
    }
    const values = drafts.get(controlDraftKey()) || defaults;
    $("writing-control-title").textContent = creatingSection ? "New section" : "Flow step";
    $("writing-control-cancel").textContent = creatingSection ? "Cancel" : "Reset";
    $("writing-control-label-field").hidden = !creatingSection;
    $("writing-control-review").textContent = creatingSection ? "Review section" : "Review edit";
    const kinds = [
      ...(creatingSection ? [{ value: "dialogue", label: "Dialogue (ending)" }] : []),
      { value: "wait", label: "Wait" },
      { value: "branch", label: "Conditional branch", disabled: !contracts.hasContext },
      { value: "action", label: "Host action", disabled: !contracts.hasActions || !contracts.actions?.length },
    ];
    setOptions($("writing-control-kind"), kinds);
    $("writing-control-kind").value = values.kind;
    for (const field of ["label", "text", "duration", "condition", "payload"]) $("writing-control-" + field).value = values[field];
    const actions = (contracts.actions || []).map(action => ({ value: action.name, label: action.name }));
    if (values.name && !actions.some(action => action.value === values.name)) actions.push({ value: values.name, label: values.name + " (unresolved)" });
    setOptions($("writing-control-action"), actions);
    $("writing-control-action").value = values.name;
    const fields = (contracts.contextFields || []).map(field => ({ value: field.path, label: field.path + " · " + field.type }));
    $("writing-control-path-field").hidden = !fields.length;
    setOptions($("writing-control-path"), [{ value: "", label: "Choose a field…" }, ...fields]);
    for (const field of ["target", "yes", "no"]) choiceTargets($("writing-control-" + field), values[field]);
    showControlDraftStatus();
    updateControlFields();
  }
  function showControlDraftStatus() {
    const draft = drafts.get(controlDraftKey());
    $("writing-control-error").textContent = !creatingSection && draft?.original && draft.original !== JSON.stringify(section()?.control)
      ? "Source changed while editing this step. Review the draft or reset it." : "";
  }
  function saveControlDraft() {
    const key = controlDraftKey();
    const values = controlValues();
    if (!creatingSection) values.original = drafts.get(key)?.original || JSON.stringify(section()?.control);
    drafts.set(key, values);
    saveDrafts();
    clearProposal();
    showControlDraftStatus();
    updateControlFields();
  }
  $("writing-new-section").onclick = () => {
    clearProposal();
    creatingSection = true;
    renderControlEditor();
    $("writing-control-label").focus();
  };
  $("writing-control-cancel").onclick = () => {
    drafts.delete(controlDraftKey());
    saveDrafts();
    creatingSection = false;
    clearProposal();
    renderControlEditor();
  };
  for (const field of ["label", "kind", "text", "duration", "condition", "action", "payload", "target", "yes", "no"]) {
    $("writing-control-" + field).addEventListener("input", saveControlDraft);
  }
  $("writing-control-path").onchange = () => {
    const picker = $("writing-control-path");
    if (!picker.value) return;
    const condition = $("writing-control-condition");
    condition.setRangeText(picker.value, condition.selectionStart, condition.selectionEnd, "end");
    picker.value = "";
    saveControlDraft();
    condition.focus();
  };
  $("writing-control-review").onclick = () => {
    const values = controlValues();
    if (values.kind === "dialogue") {
      proposeEdit({ kind: "addSection", label: values.label.trim(), text: values.text });
      return;
    }
    let step;
    if (values.kind === "wait") step = { kind: "wait", duration: values.duration, target: values.target };
    else if (values.kind === "branch") step = { kind: "branch", condition: values.condition, yes: values.yes, no: values.no };
    else if (values.kind === "action") {
      let payload;
      try { payload = JSON.parse(values.payload); }
      catch (error) { $("writing-control-error").textContent = "Enter valid JSON: " + error.message; return; }
      if (!payload || typeof payload !== "object" || Array.isArray(payload)) {
        $("writing-control-error").textContent = "The action payload must be a JSON record.";
        return;
      }
      step = { kind: "action", name: values.name, success: values.yes, failure: values.no, payload };
    }
    if (!step) return;
    proposeEdit(creatingSection ? { kind: "addControlSection", label: values.label.trim(), step } : { kind: "editControlSection", section: section().label, step });
  };
  function renderEntrySettings() {
    const current = section();
    if (!current) return;
    $("writing-entry-status").textContent = selected === 0 ? "Default" : current.entry ? "Public" : "Private";
    $("writing-document-create").hidden = !!documentId;
    $("writing-document-existing").hidden = !documentId;
    $("writing-document-name").textContent = documentId || "";
    $("writing-document-id").value = drafts.get("document:id") || "";
    $("writing-document-review").disabled = !$("writing-document-id").value.trim();
    $("writing-entry-name").textContent = current.label;
    $("writing-entry-toggle").textContent = current.entry ? "Make private" : "Make public";
    $("writing-entry-toggle").hidden = selected === 0;
    $("writing-entry-toggle").disabled = selected === 0;
    $("writing-entry-hint").textContent = current.linked ? "Referenced by a qualified route. Redirect incoming connections before making this entry private." :
      !documentId ? "Assign a document ID to connect from other dialogue files." :
      selected === 0 ? "The first section is always a public entry." : current.entry ? documentId + "#" + current.label : "Only public entries can be selected from other dialogues.";
  }
  const entrySettings = $("writing-entry-settings");
  entrySettings.open = vscode.getState()?.dialogueEntrySettings?.uri === uri && vscode.getState()?.dialogueEntrySettings?.open === true;
  entrySettings.addEventListener("toggle", () => vscode.setState({ ...vscode.getState(), dialogueEntrySettings: { uri, open: entrySettings.open } }));
  $("writing-document-id").oninput = () => {
    drafts.set("document:id", $("writing-document-id").value);
    saveDrafts();
    $("writing-document-review").disabled = !$("writing-document-id").value.trim();
    clearProposal();
  };
  $("writing-document-review").onclick = () => proposeEdit({ kind: "setDocumentId", id: $("writing-document-id").value.trim() });
  $("writing-entry-toggle").onclick = () => proposeEdit({ kind: "setEntry", section: section().label, public: !section().entry });
  $("writing-document-rename").onclick = () => {
    if (fresh) vscode.postMessage({ command: "dialogueRename", uri, documentId: true });
  };
  document.addEventListener("click", event => {
    const button = event.target.closest("[data-edit-external-route]");
    if (!button || !fresh) return;
    const route = routes.find(route => route.index === Number(button.dataset.editExternalRoute));
    if (route) openRoute(route);
  });
  function renderWriting() {
    resetFormatSelection();
    const lines = section()?.lines || [];
    const container = $("writing-lines");
    container.replaceChildren();
    $("writing-empty").hidden = !!lines.length || !!section()?.control;
    renderControlEditor();
    renderEntrySettings();
    $("writing-limit").hidden = !section()?.limited;
    $("writing-add").hidden = !lines.length || section()?.limited;
    $("writing-new-line").disabled = $("writing-add").hidden;
    $("writing-rename-section").disabled = !section();
    $("writing-duplicate-section").disabled = !section();
    $("writing-remove-section").disabled = !section() || sections.length === 1;
    const outgoing = routes.filter(route => route.section === selected);
    $("writing-routes-section").hidden = !!section()?.control || (!outgoing.length && !lines.length);
    $("writing-routes-title").textContent = lines.length ? "Choices" : "Outgoing flow";
    $("writing-add-choice").hidden = !lines.length || section()?.limited;
    $("writing-route-limit").hidden = !section()?.routeLimited;
    const choices = outgoing.filter(route => route.kind === "choice" && route.id);
    $("writing-routes").replaceChildren(...outgoing.map(route => choices.includes(route)
      ? renderChoice(route, choices.filter(choice => choice.line === route.line))
      : routeButton(route, () => openRoute(route))));
    renderChoiceComposer();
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
      const speaker = document.createElement("select");
      speaker.setAttribute("aria-label", "Speaker for dialogue line " + (index + 1));
      writingOptions(speaker, line.speaker);
      speakerLabel.append(speaker);
      const role = document.createElement("small");
      role.textContent = line.end ? "End" : line.choiceCount ? line.choiceCount + " " + (line.choiceCount === 1 ? "choice" : "choices") : "";
      heading.append(speakerLabel, role);
      const avatar = document.createElement("span");
      avatar.setAttribute("aria-hidden", "true");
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
      setWritingIdentity(avatar, speaker.value);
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
      reset.className = "writing-reset";
      const duplicate = writingButton("Duplicate", "Duplicate authored line before this line, keeping its metadata", () => proposeEdit(edit("duplicateLine")), changed());
      const update = () => {
        if (changed()) drafts.set(line.id, { text: text.value, speaker: speaker.value, original: draft?.original ?? original, originalSpeaker: draft?.originalSpeaker ?? (line.speaker || "") });
        else drafts.delete(line.id);
        saveDrafts();
        save.disabled = !changed();
        reset.disabled = !changed();
        duplicate.disabled = changed();
        setWritingIdentity(avatar, speaker.value);
        row.classList.toggle("has-draft", changed());
        clearProposal();
      };
      text.oninput = update;
      text.onkeydown = event => { if (event.key === "Enter" && !event.isComposing) { event.preventDefault(); if (changed()) save.click(); } };
      speaker.onchange = update;
      const final = index === lines.length - 1 || section()?.limited;
      actions.append(save, reset,
        writingButton("↑", "Move line up", () => proposeEdit({ ...edit("moveLine"), before: lines[index - 1].id }), final || index === 0),
        writingButton("↓", "Move line down", () => proposeEdit({ ...edit("moveLine"), before: lines[index + 2].id }), final || index >= lines.length - 2),
        duplicate,
        writingButton("Remove", "Remove line " + (index + 1), () => proposeEdit(edit("removeLine")), final));
      if (index === lines.length - 1 && !section()?.limited && line.choiceCount) {
        actions.append(writingButton("End here…", "Remove outgoing choices and end after this line",
          () => proposeEdit({ kind: "endSection", section: section().label })));
      }
      row.classList.toggle("has-draft", changed());
      row.append(avatar, heading, text, actions);
      if (draft && (draft.original !== original || draft.originalSpeaker !== (line.speaker || ""))) {
        const conflict = document.createElement("small");
        conflict.className = "writing-conflict";
        conflict.textContent = "Source changed while editing. Review your draft or reset it.";
        row.append(conflict);
      }
      container.append(row);
    }
  }
  $("writing-new-line").onclick = () => {
    $("writing-add").scrollIntoView({ block: "nearest" });
    $("writing-text").focus();
  };
  $("writing-rename-section").onclick = () => {
    if (section()?.linked && fresh) {
      vscode.postMessage({ command: "dialogueRename", uri, section: section().label });
    } else openSourceOperation("renameSection");
  };
  $("writing-duplicate-section").onclick = () => openSourceOperation("duplicateSection");
  $("writing-remove-section").onclick = () => openSourceOperation("removeSection");
  $("writing-add-choice").onclick = () => {
    if ($("writing-choice-add").hidden) openChoiceComposer();
    else {
      choiceComposerSection = undefined;
      $("writing-choice-add").hidden = true;
      $("writing-add-choice").setAttribute("aria-expanded", "false");
      updateFormatToolbar();
    }
  };
  for (const id of ["writing-choice-text", "writing-choice-target", "writing-choice-label", "writing-choice-opening"]) {
    $(id).addEventListener("input", saveChoiceComposer);
  }
  $("writing-choice-cancel").onclick = () => {
    drafts.delete(newChoiceKey());
    saveDrafts();
    choiceComposerSection = undefined;
    clearProposal();
    renderChoiceComposer();
  };
  $("writing-choice-insert").onclick = () => {
    const values = composerValues();
    const owner = section()?.label;
    if (!owner) return;
    proposeEdit(values.target
      ? { kind: "addChoice", section: owner, target: values.target, text: values.text }
      : { kind: "addConnectedChoice", section: owner, label: values.label.trim(), text: values.text, sectionText: values.sectionText });
  };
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
    $("graph-label-field").hidden = !["addSection", "renameSection", "duplicateSection"].includes(kind);
    $("graph-line-field").hidden = kind !== "editLine";
    $("graph-route-field").hidden = !isRoute;
    $("graph-target-field").hidden = kind !== "addChoice" && kind !== "editRoute";
    $("graph-text-field").hidden = !["addSection", "editLine", "addChoice", "editRoute"].includes(kind);
    if (kind === "renameSection") $("graph-label").value = section()?.label || "";
    if (kind === "duplicateSection") {
      const base = (section()?.label || "section").slice(0, 110) + ".copy";
      let label = base;
      let suffix = 2;
      while (sections.some(section => section.label === label)) label = base + suffix++;
      $("graph-label").value = label;
    }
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
    choiceTargets($("graph-target"), route.target);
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
  setOptions($("graph-target"), destinationOptions());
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
    if (["renameSection", "duplicateSection", "editLine", "removeSection", "addChoice"].includes(kind)) edit.section = section()?.label;
    if (["addSection", "renameSection", "duplicateSection"].includes(kind)) edit.label = $("graph-label").value.trim();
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
    updateFormatToolbar();
  });
  $("graph-cancel").addEventListener("click", () => { clearProposal(); $("graph-edit-status").textContent = ""; });
  document.addEventListener("dialogue-preview-freshness", event => {
    if (fresh === event.detail) return;
    fresh = event.detail;
    if (!fresh) {
      resetFormatSelection();
      pending = false;
      clearProposal();
      $("graph-propose").disabled = true;
      $("graph-apply-character-color").disabled = true;
      $("graph-edit-status").textContent = "Updating dialogue source…";
    } else {
      $("graph-write-panel").inert = pending;
      $("graph-apply-character-color").disabled = false;
      $("graph-edit-status").textContent = "";
      updateProposeEnabled();
    }
  });
  window.addEventListener("message", ({ data }) => {
    if (data.type === "dialogueFormatDraft" && data.uri === uri) {
      const request = formatPending;
      if (!request || request.request !== data.request) return;
      formatPending = undefined;
      const field = request.field;
      if (!fresh || pending || activeTab !== "write" || !field.isConnected || field.closest("[hidden]") ||
          formatField !== field || field.value !== request.text ||
          field.selectionStart !== request.start || field.selectionEnd !== request.end) {
        $("writing-format-status").textContent = "";
        updateFormatToolbar();
        return;
      }
      $("writing-format-status").textContent = data.error || "";
      if (!data.error && typeof data.text === "string" && Number.isInteger(data.start) &&
          Number.isInteger(data.end) && data.start >= 0 && data.end >= data.start && data.end <= field.value.length) {
        field.focus();
        field.setRangeText(data.text, data.start, data.end, "select");
        field.dispatchEvent(new Event("input", { bubbles: true }));
      }
      updateFormatToolbar();
      return;
    }
    if (data.type === "dialogueColorStatus") {
      $("graph-character-status").textContent = data.error || "Character color applied.";
      $("graph-apply-character-color").disabled = !fresh;
      return;
    }
    if (data.type === "dialogueGraphApplied") {
      const edit = data.edit;
      if (edit?.kind === "setDocumentId" && drafts.delete("document:id")) saveDrafts();
      if (edit?.kind === "addControlSection" || (edit?.kind === "addSection" && creatingSection)) {
        drafts.delete("section:new");
        saveDrafts();
        creatingSection = false;
        vscode.setState({ ...vscode.getState(), dialoguePendingSection: { uri, label: edit.label } });
      }
      if (edit?.kind === "editControlSection") {
        drafts.delete("control:" + edit.section);
        saveDrafts();
      }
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
      if (edit?.kind === "addChoice" || edit?.kind === "addConnectedChoice") {
        const key = "choice-new:" + edit.section;
        const draft = drafts.get(key);
        const matches = edit.kind === "addChoice" ? draft?.target === edit.target :
          draft?.target === "" && draft.label.trim() === edit.label && draft.sectionText === edit.sectionText;
        if (draft?.text === edit.text && matches) {
          drafts.delete(key);
          saveDrafts();
          choiceComposerSection = undefined;
          if (section()?.label === edit.section) renderChoiceComposer();
        }
      }
      if (edit?.kind === "editChoice") {
        const key = "choice:" + edit.id;
        const draft = drafts.get(key);
        if (draft?.text === edit.text && draft.target === edit.target &&
            draft.rules && Object.entries(draft.rules).every(([name, value]) => (value.trim() || null) === edit[name])) {
          drafts.delete(key);
          saveDrafts();
        }
      }
      if (edit?.kind === "removeRoute") {
        const route = routes.find(route => route.index === edit.route);
        if (route?.id && drafts.delete("choice:" + route.id)) saveDrafts();
      }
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
    reconnect(index, targetId) {
      if (!fresh || pending) return;
      const route = routes.find(route => route.index === index);
      const target = nodes.find(node => node.id === targetId);
      if (!route || (targetId !== undefined && (!target || target.data.label === route.target))) return;
      openRoute(route);
      if (target) {
        $("graph-target").value = target.data.label;
        proposeEdit({ kind: "editRoute", route: index, target: target.data.label });
      }
    },
    connect(from, to) {
      const source = nodes.find(node => node.id === from);
      const target = nodes.find(node => node.id === to);
      if (!source || !target) return;
      document.dispatchEvent(new CustomEvent("dialogue-graph-select", { detail: source.data.index }));
      select(source.data.index);
      if (section()?.control) {
        selectToolTab("write");
        openPanel(true);
        if (section().control.kind === "wait") {
          $("writing-control-target").value = target.data.label;
          saveControlDraft();
          $("writing-control-target").focus();
        } else {
          $("writing-control-yes").focus();
        }
        return;
      }
      if (section()?.lines.length && !section()?.limited) {
        selectToolTab("write");
        openPanel(true);
        openChoiceComposer(target.data.label);
        return;
      }
      selectToolTab("source");
      openPanel(true);
      $("graph-operation").value = "addChoice";
      configureOperation();
      $("graph-target").value = target.data.label;
      $("graph-text").focus();
    },
  };
}

module.exports = { graphAuthoringHtml, AUTHORING_STYLES, installGraphAuthoring };
