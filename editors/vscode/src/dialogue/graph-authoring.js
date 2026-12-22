"use strict";

function graphAuthoringHtml(readerHtml, outlineHtml, localized = false) {
  return `<section id="dialogue-graph-tools" class="graph-tools" aria-label="Dialogue section">
    <div class="dialogue-panel-chrome">
    <div class="graph-tool-header"><strong id="graph-panel-title">Dialogue</strong><strong id="graph-selected" hidden></strong><div class="dialogue-panel-actions"><button id="graph-document-tab" type="button" data-graph-tab="document" aria-controls="graph-document-panel" aria-pressed="false" aria-label="Document settings" title="Document settings">Document</button><button id="graph-back-to-map" type="button">Map</button><button id="expand-dialogue" type="button" aria-pressed="false">Expand</button><button id="close-dialogue" type="button" aria-label="Collapse dialogue panel" title="Collapse dialogue panel">×</button></div></div>
    <div class="graph-tool-tabs" role="group" aria-label="Dialogue section tools">
      <button type="button" data-graph-tab="read" aria-pressed="true">Read</button>
      <button type="button" data-graph-tab="write" aria-pressed="false">Write</button>
      <button type="button" data-graph-tab="source" aria-pressed="false">Flow edits</button>
      <button type="button" data-graph-tab="layout" aria-pressed="false">Layout</button>
      <button type="button" data-graph-tab="character" aria-pressed="false">Character</button>
    </div>
      <div id="writing-section-actions" class="writing-section-actions" hidden>
        <details id="writing-step-menu" class="writing-step-menu"><summary aria-label="Add dialogue step">+ Step</summary><div class="writing-step-popover"><input id="writing-step-search" type="search" aria-label="Find a step" placeholder="Find a step…" autocomplete="off"><div id="writing-step-results" class="writing-step-results" role="group" aria-label="Available steps"></div><p id="writing-step-empty" class="meta" hidden>No matching steps.</p></div></details>
        <button id="writing-new-line" type="button" aria-expanded="false" aria-controls="writing-add">+ Line</button>
        <button id="writing-add-choice" type="button" aria-expanded="false" aria-controls="writing-choice-add">+ Choice</button>
        ${localized ? '<span class="writing-authored-mode" title="Write always edits the authored source">Authored text</span>' : ""}
        <details class="writing-section-menu"><summary>More</summary><div><button id="writing-new-section" type="button">New section…</button><button id="writing-copy-section" type="button">Copy section</button><button id="writing-paste-sections" type="button">Paste sections</button><button id="writing-playtest" type="button">Playtest from here</button><button id="writing-recording-export" type="button">Recording export…</button><button id="writing-characters" type="button">Characters…</button><button id="writing-entry-open" type="button">Entry &amp; document…</button><button id="writing-rename-section" type="button">Rename section…</button><button id="writing-duplicate-section" type="button">Duplicate section…</button><button id="writing-remove-section" type="button">Remove section…</button><button id="writing-enable-rich" type="button">Enable rich text…</button></div></details>
        <div id="writing-clipboard" class="writing-clipboard" hidden><span id="writing-clipboard-status" role="status" aria-live="polite"></span><button id="writing-paste-quick" type="button" hidden>Paste sections</button></div>
      </div>
      <div id="graph-edit-status" role="status" aria-live="polite" class="meta"></div>
    </div>
    ${outlineHtml}
    <div id="graph-read-panel"><main id="conversation-reader">${readerHtml}</main></div>
    <div class="graph-tool-section" id="graph-write-panel" hidden>
      <div id="writing-format-home" hidden>
        <div id="writing-format-toolbar" class="writing-format-toolbar" role="group" aria-label="Format dialogue text" hidden>
      <button type="button" data-writing-format="emphasis" aria-label="Emphasis" title="Emphasis" aria-pressed="false" disabled><b>B</b></button>
      <button type="button" data-writing-format="thought" aria-label="Thought / italic" title="Thought / italic" aria-pressed="false" disabled><i>I</i></button>
      <button type="button" data-writing-format="underline" aria-label="Underline" title="Underline" aria-pressed="false" disabled><u>U</u></button>
      <button type="button" data-writing-format="strike" aria-label="Strikethrough" title="Strikethrough" aria-pressed="false" disabled><s>S</s></button>
      <span class="format-divider" aria-hidden="true"></span>
      <button id="writing-effects-toggle" type="button" aria-expanded="false" aria-controls="writing-effects-panel">Effects ▾</button>
      <select id="writing-insert-binding" aria-label="Insert text binding" title="Insert a declared text binding" hidden></select>
      <div id="writing-effects-panel" class="writing-effects-panel" hidden>
        <div class="writing-effect-presets">
          <button type="button" data-writing-format="highlight" aria-pressed="false">Highlight</button>
          <button type="button" data-writing-format="whisper" aria-pressed="false">Whisper</button>
          <button type="button" data-writing-format="wave">Wave</button>
          <button type="button" data-writing-format="shake">Shake</button>
          <button type="button" data-writing-format="warning">Warning</button>
          <button type="button" data-writing-format="success">Success</button>
          <button type="button" data-writing-format="radio">Radio</button>
        </div>
        <label>More effects <select id="writing-effect-kind">
          <option value="style">Custom style</option><option value="speed">Reveal speed</option>
          <option value="pause">Pause at cursor</option><option value="pronounce">Pronunciation</option>
        </select></label>
        <label><span id="writing-effect-label">Style name</span><input id="writing-effect-value" placeholder="my_style" maxlength="128"></label>
        <button id="writing-effect-apply" type="button">Apply effect</button>
      </div>
      <span id="writing-format-status" role="status"></span>
    </div>
    <div id="writing-draft-preview" class="writing-draft-preview" hidden>
      <div class="writing-preview-heading"><span>Live preview</span><button id="writing-preview-replay" type="button" hidden>Replay motion</button></div>
      <div id="writing-preview-text" class="writing-preview-text"></div>
      <p id="writing-preview-issue" class="meta" role="status"></p>
    </div>
      </div>
      <div id="writing-control-editor" class="writing-choice-editor writing-control-editor" hidden>
        <div class="writing-routes-heading"><strong id="writing-control-title">New section</strong><button id="writing-control-cancel" type="button">Cancel</button></div>
        <div class="writing-control-identity">
          <label id="writing-control-label-field">Section label <input id="writing-control-label" maxlength="128" placeholder="next_section"></label>
          <label>Section type <select id="writing-control-kind"></select></label>
        </div>
        <p id="writing-control-availability" class="meta"></p>
        <label id="writing-control-speaker-field">Speaker <select id="writing-control-speaker"></select></label>
        <label id="writing-control-text-field">Opening line <textarea id="writing-control-text" data-field-kind="line" rows="2" placeholder="Write a line…"></textarea></label>
        <label id="writing-control-duration-field" hidden>Wait (seconds) <input id="writing-control-duration" type="number" min="0" max="86400" step="any" value="0.5"></label>
        <div id="writing-control-condition-fields" class="writing-control-fields" hidden>
          <label>Condition <input id="writing-control-condition" maxlength="8192" placeholder="context.ready"></label>
          <label id="writing-control-path-field">Insert context field <select id="writing-control-path"></select></label>
        </div>
        <div id="writing-control-action-fields" class="writing-control-fields" hidden>
          <label>Host action <select id="writing-control-action"></select></label>
          <button id="writing-control-action-source" class="writing-contract-source" type="button" hidden>Open action definition…</button>
          <label>Payload (JSON) <textarea id="writing-control-payload" rows="3" spellcheck="false" maxlength="65536"></textarea></label>
          <label>Stable action ID <input id="writing-control-id" placeholder="Generated when created" maxlength="256"></label>
        </div>
        <label id="writing-control-target-field" hidden>Destination <select id="writing-control-target"></select></label>
        <div id="writing-control-outcomes" class="writing-control-fields" hidden>
          <strong class="writing-control-subheading">Destinations</strong>
          <label><span id="writing-control-yes-label">If true</span><select id="writing-control-yes"></select></label>
          <label><span id="writing-control-no-label">If false</span><select id="writing-control-no"></select></label>
        </div>
        <p class="meta" id="writing-control-error" role="status"></p>
        <div class="writing-choice-actions"><button id="writing-control-review" type="button" class="writing-save">Review section</button></div>
      </div>
      <div id="writing-lines-heading" class="writing-group-heading"><h3>Dialogue</h3><span id="writing-line-count" class="meta"></span></div>
      <div id="writing-line-selection" class="writing-line-selection" role="group" aria-label="Selected lines" hidden><span id="writing-selected-count" aria-live="polite"></span><button id="writing-copy-lines" type="button">Copy selected</button><button id="writing-clear-lines" type="button">Clear</button></div>
      <div id="writing-lines" class="writing-lines"></div>
      <p id="writing-empty" class="meta" hidden>This section controls flow.</p>
      <p id="writing-limit" class="meta" hidden>Showing the first 100 lines. Open source to edit the full section.</p>
      <div id="writing-add" class="writing-add" hidden>
        <div class="writing-composer-heading"><strong>New line</strong><button id="writing-line-cancel" type="button">Cancel</button></div>
        <label>Speaker <select id="writing-speaker"></select></label>
        <textarea id="writing-text" data-field-kind="line" rows="2" aria-label="New line" placeholder="Write a line of dialogue…"></textarea>
        <div id="writing-new-presentation"></div>
        <div class="writing-insert-actions"><label>Insert before <select id="writing-before"></select></label><button id="writing-insert" type="button">Review line</button></div>
      </div>
      <div id="writing-routes-section" class="writing-routes-section" hidden>
        <div class="writing-group-heading"><h3 id="writing-routes-title">Choices</h3><span id="writing-choice-count" class="meta"></span></div>
        <div id="writing-routes"></div>
        <p id="writing-route-limit" class="meta" hidden>Showing a limited number of connections. Open source to reorder additional choices.</p>
        <div id="writing-choice-add" class="writing-choice-editor writing-new-choice" hidden>
          <div class="writing-composer-heading"><strong>New choice</strong><button id="writing-choice-cancel" type="button">Cancel</button></div>
          <label>Choice text <textarea id="writing-choice-text" data-field-kind="choice" rows="1" placeholder="Write a reply…"></textarea></label>
          <label>Destination <select id="writing-choice-target"></select></label>
          <div id="writing-choice-new-section" class="writing-choice-new-section" hidden>
            <label>Section label <input id="writing-choice-label" maxlength="128" placeholder="next_section"></label>
            <label>Opening line <textarea id="writing-choice-opening" data-field-kind="line" rows="1"></textarea></label>
          </div>
          <div class="writing-choice-actions"><button id="writing-choice-insert" class="writing-save" type="button">Review choice</button></div>
        </div>
      </div>
    </div>
    <div class="graph-tool-section" id="graph-document-panel" hidden>
      <section class="writing-entry-settings" id="writing-entry-settings" aria-label="Document identity and entry">
        <div class="writing-document-group">
          <div class="writing-routes-heading"><h3>Identity</h3><button id="writing-project-setup" type="button" aria-label="Open project dialogue setup">Project setup…</button></div>
          <div id="writing-document-create" class="writing-control-fields">
            <label>Document ID <input id="writing-document-id" maxlength="128" placeholder="story.harbor"></label>
            <button type="button" id="writing-document-review">Review document ID</button>
          </div>
          <div id="writing-document-existing" class="writing-routes-heading" hidden><span id="writing-document-name"></span><button type="button" id="writing-document-rename">Rename ID…</button></div>
        </div>
        <div class="writing-document-group">
          <h3>Selected section entry</h3>
          <div class="writing-entry-row"><div><strong id="writing-entry-name"></strong><small id="writing-entry-status" class="meta"></small></div><button type="button" id="writing-entry-toggle"></button></div>
          <p class="meta" id="writing-entry-hint"></p>
        </div>
      </section>
      <div id="writing-document-settings" class="writing-document-settings" hidden></div>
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
      <div class="graph-layout-heading"><strong id="graph-layout-scope">Section layout</strong><span id="graph-layout-mixed" class="meta" hidden>Mixed values</span></div>
      <div class="graph-organization">
        <label>Group <input id="graph-group" maxlength="80" placeholder="Group name"></label>
        <label>Card color <input id="graph-color" type="color" value="#5489ac"><small id="graph-color-state" class="meta"></small></label>
      </div>
      <div class="graph-tool-actions"><button id="graph-clear-color" type="button">Default color</button><button id="graph-save-decoration" type="button">Apply layout</button></div>
      <button id="graph-reset-layout" type="button">Automatic layout</button>
      <p class="meta">Drag cards to arrange them. Layout, groups and card colors are saved for this workspace.</p>
    </div>
    <div class="graph-tool-section" id="graph-character-panel" hidden>
      <section class="cast-manager">
        <div class="writing-routes-heading"><strong>Characters</strong><small id="cast-speaker-count" class="meta"></small></div>
        <div class="cast-imported" id="cast-imported"></div>
        <div class="cast-actions">
          <button id="cast-browse" type="button" aria-expanded="false">Browse project casts</button>
          <button id="cast-local-new" type="button">+ Local speaker</button>
          <button id="cast-shared-new" type="button">New shared cast…</button>
        </div>
        <div id="cast-local-form" class="writing-choice-editor" hidden>
          <label>Speaker ID <input id="cast-local-id" maxlength="128" placeholder="Guide"></label>
          <label>Display name <input id="cast-local-name" maxlength="256" placeholder="Mara"></label>
          <div class="writing-choice-actions"><button id="cast-local-cancel" type="button">Cancel</button><button id="cast-local-review" type="button" class="writing-save">Review speaker</button></div>
        </div>
        <div id="cast-library" class="writing-control-fields" hidden>
          <label>Find a cast or character <input id="cast-search" type="search" placeholder="Search discovered casts"></label>
          <div id="cast-library-results" class="cast-library-results"></div>
          <p id="cast-library-status" class="meta" role="status"></p>
          <div class="cast-actions"><button id="cast-library-refresh" type="button">Refresh</button><button id="cast-library-more" type="button">Scan more modules</button></div>
        </div>
        <div id="cast-import-form" class="writing-choice-editor" hidden>
          <div class="writing-routes-heading"><strong id="cast-import-module"></strong></div>
          <label>Cast alias <input id="cast-import-alias" maxlength="128" placeholder="Cast"></label>
          <div class="writing-choice-actions"><button id="cast-import-cancel" type="button">Cancel</button><button id="cast-import-review" type="button" class="writing-save">Review import</button></div>
        </div>
      </section>
      <h3 class="cast-color-heading">Character color</h3>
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
      <div id="graph-proposal" hidden>
        <h3>Proposed source change</h3>
        <div class="graph-proposal-grid"><div><strong>Current source</strong><pre id="graph-before"></pre></div><div><strong>Proposed source</strong><pre id="graph-after"></pre></div></div>
        <div class="graph-proposal-actions"><button id="graph-cancel" type="button">Cancel</button><button id="graph-apply" type="button">Apply source edit</button></div>
      </div>
  </section>`;
}

const AUTHORING_STYLES = `
.graph-tools { min-width: 0; padding: 0 0 16px; background: var(--dialogue-bg); }
.dialogue-panel-chrome { position: sticky; top: 0; z-index: 4; background: var(--dialogue-bg); }
.graph-tool-header { display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 6px; padding: 10px 16px 8px; }
.graph-tool-header strong { font-size: 16px; font-weight: 650; overflow-wrap: anywhere; }
.graph-tool-header button { font-size: 11px; padding: 4px 7px; background: transparent; }
.dialogue-panel-actions { display: flex; gap: 2px; align-items: center; }
#graph-document-tab[aria-pressed=true] { background: var(--dialogue-raised); color: var(--dialogue-link); border-color: var(--vscode-contrastActiveBorder,transparent); }
#close-dialogue { font-size: 17px; line-height: 1; min-width: 26px; }
#graph-read-panel main { padding: 18px 16px 24px; overflow: visible; }
.graph-tools > .section-list { margin: 12px 16px 0; }
.graph-tool-tabs { display: flex; flex-wrap: nowrap; overflow-x: auto; scrollbar-width: thin; gap: 2px; padding: 0 12px; border-bottom: 1px solid var(--dialogue-rule); }
.graph-tool-tabs button { flex: 1 0 auto; padding: 8px 6px; white-space: nowrap; background: transparent; border-color: transparent; border-radius: 4px 4px 0 0; color: var(--dialogue-muted); font-weight: 500; }
.graph-tool-tabs button[aria-pressed=true] { color: var(--dialogue-text); font-weight: 650; box-shadow: inset 0 -2px var(--dialogue-accent); }
.graph-tool-tabs button:hover:not(:disabled) { color: var(--dialogue-text); background: var(--dialogue-paper); border-color: transparent; }
.writing-format-toolbar { display: flex; flex-wrap: wrap; gap: 2px; align-items: center; padding: 4px; background: var(--dialogue-paper); border: 1px solid var(--dialogue-rule); border-radius: 5px; }
.writing-format-toolbar button { min-width: 28px; padding: 4px 7px; background: transparent; font-size: 12px; }
.writing-format-toolbar button:hover:not(:disabled) { background: var(--dialogue-raised); }
.writing-format-toolbar .format-divider { width: 1px; height: 18px; background: var(--dialogue-rule); margin: 0 4px; }
.writing-format-toolbar #writing-insert-binding { width: auto; min-width: 0; max-width: 100%; padding: 4px 6px; font-size: 12px; }
#writing-format-status { font-size: 11px; flex-basis: 100%; color: var(--dialogue-muted); overflow-wrap: anywhere; }
#writing-format-status:empty, #writing-preview-issue:empty { display: none; }
.writing-format-toolbar button[aria-pressed=true], #writing-effects-toggle[aria-expanded=true] { background: var(--dialogue-raised); color: var(--dialogue-link); }
.writing-effects-panel { flex-basis: 100%; display: grid; gap: 8px; min-width: 0; padding: 8px 4px 4px; border-top: 1px solid var(--dialogue-rule); }
.writing-effect-presets { display: flex; flex-wrap: wrap; gap: 4px; }
.writing-effects-panel #writing-effect-apply { justify-self: end; background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
.writing-draft-preview { padding: 8px 10px; display: grid; gap: 5px; min-width: 0; border: 1px solid var(--dialogue-rule); border-radius: 5px; background: var(--dialogue-bg); }
.writing-preview-heading { display: flex; justify-content: space-between; align-items: center; font-size: 11px; color: var(--dialogue-muted); gap: 6px; }
.writing-preview-heading button { font-size: 11px; background: transparent; color: var(--dialogue-link); padding: 2px 4px; }
.writing-preview-text { font-size: 14px; line-height: 1.65; white-space: pre-wrap; overflow-wrap: anywhere; min-height: 1.65em; }
.writing-preview-text .draft-wave, .writing-preview-text .draft-shake { display: inline-block; text-decoration: underline dotted; text-underline-offset: 3px; }
.draft-motion .draft-wave { animation: dialogue-draft-wave .65s ease-in-out 2; }
.draft-motion .draft-shake { animation: dialogue-draft-shake .2s ease-in-out 4; }
@keyframes dialogue-draft-wave { 0%, 100% { transform: translateY(0); } 50% { transform: translateY(-3px); } }
@keyframes dialogue-draft-shake { 0%, 100% { transform: translateX(0); } 25% { transform: translateX(-2px); } 75% { transform: translateX(2px); } }
@media (prefers-reduced-motion: reduce) { .draft-motion .draft-wave, .draft-motion .draft-shake { animation: none; } }
.writing-line > .writing-format-toolbar, .writing-line > .writing-draft-preview, .writing-line > .writing-presentation, .writing-line > .writing-voice { grid-column: 2; }
.writing-presentation { container-type: inline-size; min-width: 0; border-top: 1px solid var(--dialogue-rule); }
.writing-presentation > summary { display: flex; align-items: center; min-height: 30px; gap: 8px; padding: 5px 2px; cursor: pointer; font-size: 12px; font-weight: 550; color: var(--dialogue-text); list-style: none; }
.writing-presentation > summary::-webkit-details-marker { display: none; }
.writing-presentation > summary::before { content: ""; width: 6px; height: 6px; flex: none; border-right: 1px solid currentColor; border-bottom: 1px solid currentColor; transform: rotate(-45deg); color: var(--dialogue-muted); margin: 0 3px 0 1px; }
.writing-presentation[open] > summary::before { transform: rotate(45deg); translate: 0 -2px; }
.writing-presentation > summary:hover { color: var(--dialogue-link); }
.writing-presentation > summary .meta { margin-left: auto; font-size: 11px; font-weight: 400; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 48%; min-width: 0; }
.writing-presentation-fields { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); align-items: start; gap: 10px; margin: 4px 0 10px; min-width: 0; }
.writing-character-card { grid-column: 1/-1; display: grid; grid-template-columns: 56px minmax(0,1fr); align-items: center; gap: 10px; padding: 6px 0; min-width: 0; }
.writing-character-card img, .writing-character-card .writing-avatar { width: 56px; height: 56px; object-fit: contain; border-radius: 6px; grid-column: 1; grid-row: 1; background-color: var(--dialogue-bg); border: 1px solid var(--dialogue-rule); }
.writing-character-card-copy { display: grid; gap: 4px; font-size: 12px; min-width: 0; overflow-wrap: anywhere; }
.writing-character-card-copy strong { font-size: 14px; font-weight: 650; }
.writing-character-identity { display: flex; flex-wrap: wrap; align-items: center; gap: 5px 10px; }
.writing-character-color:not(:empty)::before { content: ""; display: inline-block; width: 9px; height: 9px; border-radius: 50%; background: var(--character-color); margin-right: 5px; }
.writing-line-heading small { max-width: 38%; overflow: hidden; text-overflow: ellipsis; }
.writing-presentation-issue { color: var(--vscode-errorForeground); font-size: 12px; }
.writing-presentation-issue:empty, .writing-presentation .meta:empty, #writing-new-presentation:empty { display: none; }
#writing-new-presentation { display: grid; gap: 2px; }
.writing-voice-fields, .writing-recording-fields { display: grid; gap: 10px; min-width: 0; }
.writing-voice-fields { margin: 4px 0 10px; }
.writing-voice-cue { display: grid; grid-template-columns: minmax(0,1fr) auto; gap: 6px; align-items: end; }
.writing-voice-cue .writing-voice-search { display: inline-flex; align-items: center; justify-content: center; gap: 5px; min-height: 30px; padding: 5px 8px; background: var(--dialogue-raised); border: 1px solid var(--dialogue-rule); color: var(--dialogue-text); font-size: 12px; }
.writing-voice-search svg, .writing-icon-button svg, .writing-audio-play svg { flex: none; width: 14px; height: 14px; }
.writing-cue-results { display: grid; gap: 4px; padding: 8px; border: 1px solid var(--dialogue-rule); background: var(--dialogue-bg); border-radius: 5px; }
.writing-cue-heading { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
.writing-cue-heading strong { font-size: 12px; }
.writing-cue-options { display: grid; gap: 2px; max-height: 180px; overflow: auto; }
.writing-cue-options button { min-width: 0; text-align: left; padding: 6px 8px; background: transparent; border-color: transparent; display: grid; gap: 2px; overflow-wrap: anywhere; }
.writing-cue-options button:hover:not(:disabled), .writing-cue-options button[aria-pressed=true] { background: var(--dialogue-raised); color: var(--dialogue-text); }
.writing-cue-options button strong { font-size: 12px; font-weight: 550; }
.writing-cue-options button small { font-size: 11px; color: var(--dialogue-muted); margin: 0; }
.writing-voice-settings { display: grid; gap: 8px 10px; grid-template-columns: repeat(2,minmax(0,1fr)); }
.writing-voice-settings .writing-voice-mix { display: flex; align-items: center; grid-column: 1/-1; gap: 6px; min-height: 24px; color: var(--dialogue-text); }
.writing-voice-settings .writing-voice-mix input { width: 14px; height: 14px; flex: none; padding: 0; margin: 0 3px 0 0; accent-color: var(--dialogue-accent); }
.writing-recording-fields { border-top: 1px solid var(--dialogue-rule); padding-top: 10px; gap: 6px; }
.writing-recording-heading { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
.writing-recording-heading strong { font-size: 12px; }
.writing-recording-heading .meta { margin-left: auto; font-size: 11px; }
.writing-recording-path { min-width: 0; color: var(--dialogue-muted); font-size: 11px; overflow-wrap: anywhere; }
.writing-voice-actions { display: flex; flex-wrap: wrap; justify-content: flex-start; align-items: center; gap: 6px; }
.writing-voice-actions button { font-size: 11px; min-height: 26px; padding: 4px 6px; background: transparent; color: var(--dialogue-link); }
.writing-voice-actions .writing-reuse { background: var(--dialogue-raised); border: 1px solid var(--dialogue-rule); color: var(--dialogue-text); }
.writing-icon-button { display: grid; place-items: center; min-width: 26px; min-height: 26px; padding: 4px; color: var(--dialogue-muted); background: transparent; border-color: transparent; }
.writing-icon-button:hover:not(:disabled) { background: var(--dialogue-raised); color: var(--dialogue-text); }
.writing-audio-transport { display: grid; align-items: center; grid-template-columns: 30px minmax(0,1fr) auto; gap: 6px 8px; padding: 8px; background: var(--dialogue-bg); border: 1px solid var(--dialogue-rule); border-radius: 5px; min-width: 0; }
.writing-audio-transport .writing-audio-load { grid-column: 1/-1; display: flex; align-items: center; justify-content: center; gap: 7px; background: var(--dialogue-raised); border-color: var(--dialogue-rule); font-size: 12px; padding: 7px; color: var(--dialogue-text); }
.writing-audio-transport .writing-audio-load svg { width: 14px; height: 14px; }
.writing-audio-transport audio { display: none; }
.writing-audio-transport audio[hidden] ~ .writing-audio-play, .writing-audio-transport audio[hidden] ~ .writing-audio-position, .writing-audio-transport audio[hidden] ~ .writing-audio-volume { display: none; }
.writing-audio-transport audio:not([hidden]) ~ .writing-audio-load { display: none; }
.writing-audio-play { display: grid; place-items: center; width: 30px; height: 30px; padding: 5px; background: var(--vscode-button-background); color: var(--vscode-button-foreground); border-radius: 4px; }
.writing-audio-play svg { width: 15px; height: 15px; }
.writing-audio-position { display: grid; align-items: center; min-width: 0; gap: 3px; }
.writing-audio-position .writing-audio-time { display: flex; justify-content: space-between; color: var(--dialogue-muted); font-size: 11px; font-variant-numeric: tabular-nums; }
.writing-audio-transport input[type=range] { appearance: none; width: 100%; min-width: 0; min-height: 16px; margin: 0; padding: 0; border: 0; background: transparent; cursor: pointer; }
.writing-audio-transport input[type=range]::-webkit-slider-runnable-track { height: 4px; border-radius: 4px; background: linear-gradient(to right,var(--dialogue-accent) var(--audio-progress,0%),var(--dialogue-rule) var(--audio-progress,0%)); }
.writing-audio-transport input[type=range]::-webkit-slider-thumb { appearance: none; width: 12px; height: 12px; margin-top: -4px; border-radius: 50%; background: var(--dialogue-accent); }
.writing-audio-transport input[type=range]:focus-visible::-webkit-slider-thumb { outline: 2px solid var(--vscode-focusBorder); outline-offset: 2px; }
.writing-audio-volume { position: relative; align-self: center; }
.writing-audio-volume > summary { display: grid; place-items: center; width: 26px; height: 26px; list-style: none; color: var(--dialogue-muted); cursor: pointer; border-radius: 4px; }
.writing-audio-volume > summary::-webkit-details-marker { display: none; }
.writing-audio-volume > summary:hover, .writing-audio-volume[open] > summary { color: var(--dialogue-text); background: var(--dialogue-raised); }
.writing-audio-volume svg { width: 15px; height: 15px; }
.writing-audio-volume > label { position: absolute; top: 100%; right: 0; z-index: 2; width: 120px; padding: 8px; border: 1px solid var(--dialogue-rule); border-radius: 5px; background: var(--dialogue-bg); }
.writing-recording-fields .meta, .writing-voice-fields .meta, .writing-presentation-fields .meta { overflow-wrap: anywhere; }
.writing-voice-fields .meta:empty, .writing-recording-path:empty { display: none; }
.writing-presentation-fields > .writing-presentation-issue { grid-column: 1/-1; }
.writing-delivery-options { grid-column: 1/-1; display: grid; gap: 8px; border-top: 1px solid var(--dialogue-rule); padding-top: 10px; }
.writing-delivery-options > strong { font-size: 12px; }
.writing-delivery-options > summary { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 4px 0; min-height: 28px; cursor: pointer; font-weight: 550; font-size: 12px; list-style: none; }
.writing-delivery-options > summary::-webkit-details-marker { display: none; }
.writing-delivery-options > summary::after { content: ""; width: 6px; height: 6px; border-right: 1px solid currentColor; border-bottom: 1px solid currentColor; transform: rotate(45deg); margin-right: 4px; }
.writing-delivery-options[open] > summary::after { transform: rotate(225deg); }
.writing-delivery-options[open] > .writing-delivery-fields { margin-top: 8px; }
.writing-delivery-fields { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); gap: 8px 10px; }
.writing-delivery-fields .writing-full-field { grid-column: 1/-1; }
.writing-delivery-options .writing-delivery-toggle { display: flex; align-items: center; gap: 6px; color: var(--dialogue-text); }
.writing-delivery-options .writing-delivery-toggle input { flex: none; width: 14px; height: 14px; padding: 0; margin: 0 3px 0 0; accent-color: var(--dialogue-accent); }
.writing-presentation-fields [aria-invalid=true], .writing-document-settings [aria-invalid=true] { border-color: var(--vscode-inputValidation-errorBorder, var(--vscode-errorForeground)); }
@container (max-width: 285px) { .writing-voice-settings, .writing-presentation-fields { grid-template-columns: minmax(0,1fr); } }
@container (max-width: 215px) { .writing-voice-cue, .writing-delivery-fields { grid-template-columns: minmax(0,1fr); } }

#graph-toggle-tools[aria-expanded=true] { color: var(--dialogue-link); background: var(--dialogue-raised); }
.graph-tool-actions { display: flex; flex-wrap: wrap; gap: 6px; }
.graph-tool-actions button { flex: 1; }
.graph-tool-section { min-width: 0; display: grid; align-content: start; gap: 12px; padding: 14px 16px; }
.graph-tool-section h3, #graph-proposal h3 { font-size: 13px; margin: 0; }
.graph-character-tools { display: grid; gap: 8px; }
.cast-manager { display: grid; gap: 10px; padding-bottom: 12px; margin-bottom: 12px; border-bottom: 1px solid var(--dialogue-rule); }
.cast-manager .meta { margin: 0; }
.cast-imported { display: grid; gap: 6px; }
.cast-imported p { font-size: 12px; margin: 0; overflow-wrap: anywhere; }
.cast-actions { display: flex; flex-wrap: wrap; gap: 6px; }
.cast-library-results { display: grid; gap: 5px; max-height: 320px; overflow: auto; }
.cast-library-results button { display: grid; gap: 3px; text-align: left; padding: 8px; border: 1px solid var(--dialogue-rule); background: var(--dialogue-paper); overflow-wrap: anywhere; }
.cast-library-results button strong { font-size: 12px; }
.cast-library-results button small { margin: 0; }
.cast-library-results button[aria-pressed="true"] { border-color: var(--vscode-focusBorder); }
.cast-members { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 10px; }
.cast-member { display: inline-flex; align-items: center; gap: 4px; min-width: 0; font-size: 11px; color: var(--vscode-foreground); }
.cast-member-dot { width: 8px; height: 8px; flex: none; border-radius: 50%; background: var(--cast-color); }
.cast-member-id { color: var(--dialogue-muted); }
.cast-color-heading { margin: 0 0 8px; font-size: 12px; font-weight: 600; }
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
.writing-section-actions { justify-content: flex-start; padding: 8px 12px; border-bottom: 1px solid var(--dialogue-rule); }
.writing-section-actions { position: relative; }
.writing-step-menu > summary { display: flex; align-items: center; min-height: 28px; padding: 4px 8px; border: 1px solid var(--vscode-contrastBorder,transparent); border-radius: 4px; color: var(--vscode-button-foreground); background: var(--vscode-button-background); font-size: 12px; font-weight: 550; cursor: pointer; list-style: none; }
.writing-step-menu > summary::-webkit-details-marker { display: none; }
.writing-step-menu[open] > summary, .writing-step-menu > summary:hover { background: var(--vscode-button-hoverBackground,var(--vscode-button-background)); }
.writing-step-popover { position: fixed; display: flex; flex-direction: column; gap: 6px; padding: 8px; border: 1px solid var(--vscode-widget-border,var(--dialogue-rule)); border-radius: 6px; background: var(--dialogue-bg); z-index: 8; box-shadow: 0 6px 20px var(--vscode-widget-shadow); overflow: hidden; }
.writing-step-popover input { width: 100%; min-width: 0; flex: none; padding: 7px 8px; border-radius: 4px; border: 1px solid var(--dialogue-rule); background: var(--vscode-input-background); color: var(--vscode-input-foreground); }
.writing-step-results { display: grid; align-content: start; gap: 1px; min-height: 0; overflow-y: auto; overscroll-behavior: contain; scrollbar-width: thin; }
.writing-step-group { padding: 7px 7px 3px; font-size: 11px; font-weight: 600; color: var(--dialogue-muted); border-top: 1px solid var(--dialogue-rule); }
.writing-step-group:first-child { border-top: 0; padding-top: 2px; }
.writing-step-results button { display: grid; gap: 2px; align-items: start; text-align: left; white-space: normal; min-width: 0; padding: 3px 7px; line-height: 1.25; background: transparent; border: 1px solid transparent; border-radius: 4px; }
.writing-step-results button strong { font-size: 12px; font-weight: 600; }
.writing-step-results button small { margin: 0; font-size: 11px; line-height: 1.25; overflow-wrap: anywhere; color: var(--dialogue-muted); }
.writing-step-results button:hover:not(:disabled), .writing-step-results button:focus-visible { background: var(--vscode-list-hoverBackground,var(--dialogue-raised)); }
.writing-step-results button:focus-visible { outline: 1px solid var(--vscode-focusBorder); outline-offset: -1px; }
.writing-step-results button:disabled strong, .writing-step-results button:disabled small { color: var(--vscode-disabledForeground); }
.writing-step-popover p { margin: 0; padding: 6px; }
.writing-section-menu, .writing-item-menu { position: relative; margin-left: auto; font-size: 12px; flex: none; }
.writing-section-menu summary { cursor: pointer; padding: 4px 6px; }
.writing-section-menu > div, .writing-item-menu > div { position: absolute; z-index: 3; right: 0; top: 100%; min-width: 164px; display: grid; padding: 4px; background: var(--dialogue-bg); border: 1px solid var(--dialogue-rule); box-shadow: 0 4px 12px var(--vscode-widget-shadow); border-radius: 5px; }
.writing-section-menu button, .writing-item-menu button { text-align: left; background: transparent; font-size: 12px; padding: 6px 8px; }
.writing-item-menu { align-self: start; }
.writing-item-menu summary { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 4px; cursor: pointer; color: var(--dialogue-muted); list-style: none; }
.writing-item-menu summary::-webkit-details-marker { display: none; }
.writing-item-menu summary:hover, .writing-item-menu[open] summary { background: var(--dialogue-raised); color: var(--dialogue-text); }
.writing-item-menu > div { z-index: 2; }
.writing-item-menu button:disabled { color: var(--vscode-disabledForeground); }
.writing-group-heading { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; padding: 4px 0 2px; border-bottom: 1px solid var(--dialogue-rule); }
.writing-group-heading h3 { font-size: 13px; font-weight: 650; }
.writing-group-heading .meta { font-size: 11px; }
#graph-write-panel { gap: 8px; padding: 12px 16px 24px; }
.dialogue-only #graph-write-panel { max-width: 760px; margin-inline: auto; }
.writing-composer-heading { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
.writing-composer-heading button { background: transparent; color: var(--dialogue-muted); font-size: 12px; }

.writing-section-actions > button, .writing-section-menu button { background: transparent; padding: 4px 7px; font-size: 12px; }
#writing-new-line:not(:disabled) { background: var(--dialogue-raised); font-weight: 600; }
#writing-new-line:hover:not(:disabled) { background: var(--vscode-toolbar-hoverBackground,var(--dialogue-raised)); }
.writing-lines { display: grid; gap: 0; }
.writing-line { display: grid; grid-template-columns: 28px minmax(0,1fr); gap: 5px 8px; padding: 8px 0; border-bottom: 1px solid var(--dialogue-rule); min-width: 0; }
.writing-line:first-child { padding-top: 4px; }
.writing-line-summary { grid-column: 2; text-align: left; background: transparent; border: 1px solid transparent; color: var(--dialogue-text); padding: 4px 6px; font-size: 14px; line-height: 1.55; white-space: pre-wrap; overflow-wrap: anywhere; min-width: 0; }
.writing-line-summary:hover:not(:disabled) { background: var(--dialogue-paper); border-color: var(--dialogue-rule); }
.writing-line.is-editing { padding-block: 10px; }
.writing-line.copy-selected { background: var(--vscode-list-inactiveSelectionBackground,var(--dialogue-raised)); outline: 1px solid var(--vscode-focusBorder); outline-offset: -1px; border-radius: 4px; }
.writing-clipboard { flex-basis:100%; display:flex; align-items:center; justify-content:space-between; gap:6px; min-width:0; padding-top:4px; color:var(--dialogue-muted); font-size:11px; }
.writing-clipboard button { padding:3px 7px; font-size:11px; color:var(--dialogue-link); background:transparent; }
.writing-clipboard[data-error=true] { color:var(--vscode-errorForeground); }
.writing-authored-mode { color:var(--dialogue-muted); font-size:11px; white-space:nowrap; }
.writing-line-selection { display:flex; align-items:center; flex-wrap:wrap; gap:5px; padding:5px 8px; border:1px solid var(--dialogue-rule); border-radius:4px; background:var(--dialogue-paper); }
.writing-line-selection > span { flex:1 1 auto; font-size:12px; font-weight:550; }
.writing-line-selection button { font-size:11px; padding:4px 7px; }
.writing-line-selection #writing-copy-lines:not(:disabled) { color:var(--vscode-button-foreground); background:var(--vscode-button-background); }
.graph-layout-heading { display:flex; align-items:baseline; justify-content:space-between; flex-wrap:wrap; gap:5px; }
#graph-color-state { margin:0; font-size:11px; }
.writing-line.is-editing textarea { background: var(--vscode-input-background); border-color: var(--dialogue-rule); }
.writing-line-heading small { flex: none; }
.writing-line-heading small:empty { display: none; }

.writing-avatar {
  grid-column: 1; grid-row: 1; align-self: center; display: grid; place-items: center; width: 28px; height: 28px;
  border-radius: 6px; background: color-mix(in srgb, var(--dialogue-bg) 80%, var(--speaker-accent,var(--dialogue-muted)));
  color: color-mix(in srgb, var(--dialogue-text) 52%, var(--speaker-accent,var(--dialogue-muted)));
  font-size: 11px; font-weight: 650;
}
.narration-avatar { background: var(--dialogue-paper); color: var(--dialogue-muted); }
.writing-line-heading { grid-column: 2; display: flex; align-items: center; justify-content: space-between; min-width: 0; gap: 4px; }
.writing-line-heading label { flex: 1; min-width: 0; }
.writing-line-heading select {
  background: transparent; border-color: transparent; padding: 4px 5px; font-weight: 600; font-size: 13px;
}
.writing-line-heading select:hover, .writing-line-heading select:focus-visible { background: var(--vscode-input-background); border-color: var(--dialogue-rule); }
.writing-line-heading small { margin: 0; color: var(--dialogue-muted); font-size: 11px; white-space: nowrap; }
.writing-line textarea, .writing-add textarea {
  font: 13px/1.55 var(--vscode-font-family); field-sizing: content; resize: vertical; min-height: 38px; max-height: 260px;
  overflow-wrap: anywhere; padding: 8px; background: var(--dialogue-paper); border-color: transparent;
}
.writing-line textarea { grid-column: 2; }
.writing-line textarea:hover, .writing-line textarea:focus-visible, .writing-line.has-draft textarea { border-color: var(--dialogue-rule); background: var(--vscode-input-background); }
.writing-line textarea:focus-visible { outline-offset: 0; outline-width: 1px; }
.writing-row-actions { grid-column: 2; justify-content: flex-end; gap: 2px; }
.writing-row-actions button { padding: 4px 6px; font-size: 11px; background: transparent; color: var(--dialogue-muted); }
.writing-row-actions button:hover:not(:disabled) { color: var(--dialogue-text); }
.writing-row-actions button:disabled { display: none; }
.writing-row-actions .writing-save:not(:disabled), .writing-add #writing-insert {
  background: var(--vscode-button-background); color: var(--vscode-button-foreground); font-weight: 550;
}
.writing-row-actions .writing-save { margin-right: auto; }
.writing-row-actions .writing-save:disabled, .writing-row-actions .writing-reset:disabled { display: none; }
.writing-conflict { grid-column: 2; font-size: 11px; color: var(--vscode-editorWarning-foreground,var(--dialogue-muted)); }
.writing-add { display: grid; gap: 8px; padding: 12px; background: var(--dialogue-paper); border-radius: 6px; min-width: 0; }
.writing-add, .writing-new-choice { border: 1px solid var(--dialogue-rule); padding: 12px; margin: 4px 0 8px; }
.writing-add textarea { background: var(--vscode-input-background); border-color: var(--dialogue-rule); }
.writing-insert-actions { display: flex; flex-wrap: wrap; align-items: end; gap: 8px; }
.writing-insert-actions label { flex: 1; min-width: 100px; }
.writing-insert-actions button { min-height: 30px; }
.writing-routes-section { display: grid; gap: 4px; margin-top: 10px; }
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
.writing-choice-header { display: grid; grid-template-columns: minmax(0,1fr) auto; align-items: start; gap: 4px; }
.writing-choice-header .writing-item-menu { margin-top: 4px; }
.writing-choice .writing-route { border: 1px solid transparent; border-radius: 4px; padding: 7px 6px; font-size: 13px; }
.writing-choice .writing-route:hover:not(:disabled) { background: var(--dialogue-paper); border-color: var(--dialogue-rule); }
.writing-route-label { line-height: 1.5; }
.writing-choice-actions .writing-save { margin-right: auto; }
.writing-choice .writing-route[aria-expanded=true] { grid-template-columns: minmax(0,1fr) auto; align-items: center; padding-block: 5px; color: var(--dialogue-muted); }
.writing-choice-actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 3px; align-items: center; }
.writing-choice-actions button { background: transparent; color: var(--dialogue-muted); font-size: 11px; padding: 4px 7px; }
.writing-choice-actions .writing-save:not(:disabled) { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
.writing-choice-actions button:disabled { color: var(--vscode-disabledForeground); }
.writing-choice-meta { margin: 0; font-size: 11px; color: var(--dialogue-muted); }
.writing-choice-editor, .writing-choice-new-section { display: grid; min-width: 0; gap: 8px; padding: 10px; background: var(--dialogue-paper); border-radius: 4px; }
.writing-choice-new-section { padding: 0; }
#graph-document-panel { gap: 12px; }
.dialogue-only #graph-document-panel { max-width: 760px; margin-inline: auto; }
.writing-entry-settings, .writing-document-settings { display: grid; gap: 12px; min-width: 0; }
.writing-entry-settings .writing-document-group { padding: 0 0 12px; border-bottom: 1px solid var(--dialogue-rule); }
.writing-entry-settings #writing-document-name { font-weight: 550; overflow-wrap: anywhere; min-width: 0; }
.writing-entry-row { display: flex; gap: 10px; justify-content: space-between; align-items: center; flex-wrap: wrap; }
.writing-entry-row > div { display: grid; gap: 3px; min-width: 0; overflow-wrap: anywhere; }
.writing-document-group { display: grid; gap: 8px; min-width: 0; }
.writing-document-group > h3 { margin: 0; font-size: 13px; font-weight: 650; }
.writing-document-group > .meta { margin: 0; }
.writing-document-disclosure { min-width: 0; border-bottom: 1px solid var(--dialogue-rule); }
.writing-document-disclosure > summary, .writing-document-row > summary { display: flex; align-items: center; gap: 8px; list-style: none; min-height: 30px; padding: 6px 2px; cursor: pointer; }
.writing-document-disclosure > summary::-webkit-details-marker, .writing-document-row > summary::-webkit-details-marker { display: none; }
.writing-document-disclosure > summary::before, .writing-document-row > summary::before { content: ""; width: 6px; height: 6px; flex: none; border-right: 1px solid currentColor; border-bottom: 1px solid currentColor; transform: rotate(-45deg); color: var(--dialogue-muted); margin: 0 3px 0 1px; }
.writing-document-disclosure[open] > summary::before, .writing-document-row[open] > summary::before { transform: rotate(45deg); translate: 0 -2px; }
.writing-document-disclosure > summary strong { font-size: 13px; font-weight: 600; }
.writing-document-disclosure > summary .meta { margin-left: auto; min-width: 0; overflow-wrap: anywhere; text-align: right; font-size: 11px; }
.writing-document-disclosure > summary:hover, .writing-document-row > summary:hover { color: var(--dialogue-link); }
.writing-document-disclosure > .writing-document-group { padding: 6px 0 12px; gap: 10px; }
.writing-document-row { display: grid; gap: 6px; min-width: 0; }
.writing-document-row + .writing-document-row { padding-top: 8px; border-top: 1px solid var(--dialogue-rule); }
.writing-document-row summary { cursor: pointer; overflow-wrap: anywhere; font-size: 12px; }
.writing-document-row[open] > .writing-control-fields { margin: 2px 0 8px; }
.writing-document-row .writing-conflict { grid-column: auto; overflow-wrap: anywhere; }
.writing-document-actions { display: flex; flex-wrap: wrap; justify-content: flex-end; align-items: center; gap: 6px; }
.writing-document-actions button { font-size: 12px; }
.writing-document-actions button:disabled { color: var(--vscode-disabledForeground); }
.writing-document-actions .writing-save:not(:disabled) { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
.writing-document-row > label { min-width: 0; }
.writing-module-field { display: grid; grid-template-columns: minmax(0,1fr) auto; align-items: end; gap: 6px; }
.writing-module-field .writing-save { min-height: 30px; background: var(--dialogue-raised); color: var(--dialogue-text); }
.writing-module-field .writing-save:not(:disabled) { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
.writing-module-field .writing-save:disabled { color: var(--vscode-disabledForeground); }
.writing-module-secondary { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; justify-content: space-between; min-width: 0; }
.writing-module-secondary > .meta { flex: 1 1 90px; overflow-wrap: anywhere; }
.writing-module-secondary .writing-document-actions { margin-left: auto; }
.writing-document-row textarea { field-sizing: content; min-height: 30px; max-height: 120px; resize: vertical; font-family: var(--vscode-font-family); }
.writing-choice-rules { border-top: 1px solid var(--dialogue-rule); padding-top: 8px; }
.writing-choice-rules > summary, .writing-condition-builder > summary { cursor: pointer; font-size: 12px; color: var(--vscode-foreground); }
.writing-choice-rule-fields, .writing-condition-builder-fields { display: grid; min-width: 0; gap: 8px; margin-top: 8px; }
.writing-condition-builder-fields { padding: 8px; background: var(--dialogue-bg); border: 1px solid var(--dialogue-rule); border-radius: 4px; }
.writing-condition-builder-fields button { justify-self: end; }
.writing-choice-rules input { font-family: var(--vscode-editor-font-family); }
.writing-control-fields, .writing-control-editor { display: grid; gap: 10px; min-width: 0; }
.writing-control-editor { border: 1px solid var(--dialogue-rule); padding: 12px; container-type: inline-size; }
.writing-control-editor > .writing-routes-heading { padding: 0 0 8px; border-bottom: 1px solid var(--dialogue-rule); }
.writing-control-editor > .writing-routes-heading strong { font-size: 14px; font-weight: 600; }
.writing-control-identity { display: grid; gap: 10px; }
.writing-control-subheading { font-size: 12px; font-weight: 600; grid-column: 1/-1; }
#writing-control-outcomes { border-top: 1px solid var(--dialogue-rule); padding-top: 10px; }
#writing-control-outcomes label { min-width: 0; }
#writing-control-editor > .writing-choice-actions { margin-top: 4px; padding-top: 10px; border-top: 1px solid var(--dialogue-rule); }
#writing-control-editor > .writing-choice-actions .writing-save { margin: 0; min-height: 30px; padding-inline: 12px; font-size: 12px; border-color: var(--vscode-contrastBorder,transparent); }
@container (min-width: 300px) { #writing-control-outcomes { grid-template-columns: repeat(2,minmax(0,1fr)); } }
@container (min-width: 390px) { .writing-control-identity { grid-template-columns: repeat(2,minmax(0,1fr)); } }
#writing-control-error:empty, #writing-control-availability:empty { display: none; }
#writing-control-error { color: var(--vscode-errorForeground); }
#writing-control-payload { font-family: var(--vscode-editor-font-family); }
.dialogue-payload-editor { display: grid; gap: 9px; min-width: 0; border-top: 1px solid var(--dialogue-rule); padding-top: 10px; }
.dialogue-payload-heading { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 6px; }
.dialogue-payload-title { font-size: 12px; font-weight: 600; }
.dialogue-payload-modes { display: inline-flex; align-items: center; padding: 2px; gap: 2px; background: var(--dialogue-bg); border: 1px solid var(--dialogue-rule); border-radius: 4px; }
.dialogue-payload-modes button { min-height: 24px; padding: 3px 9px; font-size: 11px; color: var(--dialogue-muted); background: transparent; border-radius: 3px; }
.dialogue-payload-modes button[aria-pressed=true] { color: var(--dialogue-text); background: var(--dialogue-raised); box-shadow: 0 0 0 1px var(--dialogue-rule); }
.dialogue-payload-fields { display: grid; gap: 9px; min-width: 0; }
.dialogue-payload-row { display: grid; gap: 4px; min-width: 0; }
.dialogue-payload-row.is-optional { grid-template-columns: minmax(0,1fr) auto; align-items: end; }
.dialogue-payload-row.is-optional > button { min-height: 29px; padding: 3px 6px; background: transparent; font-size: 11px; color: var(--dialogue-muted); }
.dialogue-payload-row.is-optional > button:disabled { color: var(--vscode-disabledForeground); }
.dialogue-payload-field-label { display: flex; align-items: baseline; justify-content: space-between; flex-wrap: wrap; gap: 3px; font-size: 12px; color: var(--dialogue-text); overflow-wrap: anywhere; }
.dialogue-payload-field-label small { margin: 0; font-size: 11px; max-width: 100%; overflow-wrap: anywhere; }
.dialogue-payload-record { padding: 0 0 0 9px; border-inline-start: 1px solid var(--dialogue-rule); }
.dialogue-payload-record > summary { cursor: pointer; padding: 4px 0; min-height: 26px; font-size: 12px; font-weight: 550; overflow-wrap: anywhere; }
.dialogue-payload-record > summary .meta { float: right; font-weight: 400; font-size: 11px; margin: 0 0 0 4px; }
.dialogue-payload-record[open] > .dialogue-payload-fields { margin-top: 4px; }
.dialogue-payload-record .dialogue-payload-fields > button { justify-self: start; font-size: 11px; }
.dialogue-payload-json { display: grid; min-width: 0; }
.dialogue-payload-json textarea { display: block; width: 100%; font-family: var(--vscode-editor-font-family); field-sizing: content; min-height: 100px; max-height: 280px; resize: vertical; tab-size: 2; }
.dialogue-payload-value { min-width: 0; width: 100%; text-overflow: ellipsis; white-space: nowrap; overflow: hidden; text-align: left; padding: 6px 8px; background: var(--vscode-input-background); color: var(--dialogue-link); font: 12px var(--vscode-editor-font-family); border: 1px solid var(--dialogue-rule); }
.dialogue-payload-editor .writing-presentation-issue { overflow-wrap: anywhere; margin: 0; }
.dialogue-payload-editor .writing-presentation-issue.is-incomplete { color: var(--dialogue-muted); }
.dialogue-payload-editor .writing-presentation-issue:empty { display: none; }
.writing-control-editor [aria-invalid=true], .writing-notification-form [aria-invalid=true], .dialogue-payload-json textarea[aria-invalid=true] { border-color: var(--vscode-inputValidation-errorBorder,var(--vscode-errorForeground)); }
.writing-notifications { min-width: 0; }
.writing-line > .writing-notifications { grid-column: 2; }
.writing-notification-list { display: grid; gap: 0; min-width: 0; }
.writing-notification-row { display: grid; grid-template-columns: minmax(0,1fr) auto; align-items: start; gap: 6px; min-width: 0; padding: 9px 0; border-bottom: 1px solid var(--dialogue-rule); }
.writing-notification-row.is-editing { border-bottom-color: var(--vscode-focusBorder,var(--dialogue-rule)); }
.writing-notification-main { display: grid; gap: 4px; min-width: 0; overflow-wrap: anywhere; }
.writing-notification-name { display: flex; align-items: baseline; flex-wrap: wrap; gap: 3px 8px; }
.writing-notification-main strong { font-size: 12px; font-weight: 600; }
.writing-notification-kind, .writing-notification-main small { margin: 0; color: var(--dialogue-muted); font-size: 11px; }
.writing-notification-id { color: var(--dialogue-muted); background: transparent; padding: 0; font: 11px var(--vscode-editor-font-family); overflow-wrap: anywhere; }
.writing-notification-actions { display: flex; align-items: center; gap: 3px; flex: none; }
.writing-notification-actions > button { padding: 4px 6px; font-size: 12px; background: transparent; color: var(--dialogue-link); }
.writing-notification-actions > button:disabled { color: var(--vscode-disabledForeground); }
.writing-notification-add { justify-self: start; padding: 5px 8px; min-height: 28px; }
.writing-notification-form { display: grid; gap: 10px; min-width: 0; padding: 10px 0; border-block: 1px solid var(--dialogue-rule); }
.writing-notification-form > .writing-composer-heading { padding-bottom: 4px; }
.writing-notification-form > .writing-save { justify-self: end; min-height: 30px; padding-inline: 12px; border-color: var(--vscode-contrastBorder,transparent); }
.writing-notification-form > .writing-save:not(:disabled) { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
.writing-contract-source { justify-self: start; min-height: 24px; padding: 2px 0; background: transparent; color: var(--dialogue-link); font-size: 12px; }
.writing-notification-form .writing-presentation-issue:empty { display: none; }
.writing-notification-form-fields { display: grid; grid-template-columns: minmax(0,2fr) minmax(0,1fr); gap: 8px; }
@container (max-width: 240px) { .writing-notification-form-fields { grid-template-columns: minmax(0,1fr); } }
#graph-write-panel { container: writing-panel / inline-size; }
@container writing-panel (max-width: 310px) { .writing-line > .writing-notifications { grid-column: 1/-1; } }
.writing-choice-editor textarea { font: 13px/1.5 var(--vscode-font-family); field-sizing: content; min-height: 34px; max-height: 160px; resize: vertical; }
.graph-organization { display: grid; grid-template-columns: minmax(0,1fr) 90px; gap: 8px; }
#graph-edit-status { white-space: pre-wrap; overflow-wrap: anywhere; margin: 0; padding: 8px 16px; font-size: 12px; border-bottom: 1px solid var(--dialogue-rule); background: var(--dialogue-paper); max-height: 100px; overflow-y: auto; }
#graph-edit-status[data-tone=error] { color: var(--vscode-errorForeground); }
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
function installGraphAuthoring(uri, sections, routes, nodes, initialLayout, projectEntries, authoringSpeakers, authoringCasts, richText, contracts, documentId, settings, createPayloadEditor, onLayoutChange, appliedSection) {
  const $ = id => document.getElementById(id);
  let selected = 0;
  let selectedCardKeys = [];
  let clipboardKind;
  const lineSelections = new Map();
  let rows = new Map(initialLayout.map(row => [row.key, row]));
  let proposal;
  let layoutGroupChanged = false;
  let layoutColorChanged = false;
  let pending = false;
  let discardResponse = false;
  let fresh = true;
  let initialized = false;
  let formatField;
  let formatPending;
  let formatSerial = 0;
  const storedComposers = new Map(vscode.getState()?.dialogueWritingComposers || []);
  const previousComposer = vscode.getState()?.dialogueWritingComposer;
  if (previousComposer?.uri && !storedComposers.has(previousComposer.uri)) storedComposers.set(previousComposer.uri, previousComposer);
  const savedComposer = storedComposers.get(uri);
  let choiceComposerSection = savedComposer?.uri === uri && savedComposer.kind === "choice" ? savedComposer.section : undefined;
  let lineComposerSection = savedComposer?.uri === uri && savedComposer.kind === "line" ? savedComposer.section : undefined;
  let activeLineEditor;
  let activeLineId;
  const lineEventEditors = new Map();
  let newLinePresentation;
  let portraitRequest = 0;
  let pendingPortrait;
  let voiceRequest = 0;
  let voiceEditorSerial = 0;
  let pendingVoiceLibrary;
  let pendingVoiceRecording;
  function cancelPendingVoiceRequests() {
    pendingVoiceLibrary?.cancel();
    pendingVoiceRecording?.cancel();
    pendingVoiceLibrary = pendingVoiceRecording = undefined;
  }
  let activeVoiceAudio;
  let creatingSection = false;
  const savedLibrary = vscode.getState()?.dialogueCastBrowser;
  const library = { open: savedLibrary?.uri === uri && savedLibrary.open === true, request: 0, busy: false, casts: [], next: 0, scanned: 0, total: 0, unavailable: 0 };
  const formatButtons = [...document.querySelectorAll("[data-writing-format]")];
  const prior = vscode.getState()?.dialogueGraphTools;
  let toolsOpen = false;
  let activeTab = prior?.uri === uri && prior.workspace === true && ["read", "write", "source", "layout", "character", "document"].includes(prior.tab) ? prior.tab : "read";
  let proposalOrigin;
  const storedDocuments = new Map(vscode.getState()?.dialogueWritingDocuments || []);
  const previousDrafts = vscode.getState()?.dialogueWritingDrafts;
  if (previousDrafts?.uri && !storedDocuments.has(previousDrafts.uri)) storedDocuments.set(previousDrafts.uri, previousDrafts.rows);
  const drafts = new Map(storedDocuments.get(uri) || []);
  creatingSection = drafts.has("section:new");
  const toolbar = $("writing-format-toolbar");
  const bindingSelect = $("writing-insert-binding");
  const bindings = settings?.bindings || [];
  for (const [value, label] of [["", "Insert binding…"], ...bindings.map(binding => [binding.name, "%{" + binding.name + "}"])]) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = label;
    bindingSelect.append(option);
  }
  const preview = $("writing-draft-preview");
  const effects = $("writing-effects-panel");
  let previewTimer;
  let previewPending;
  let previewSerial = 0;
  let previewRuns = [];
  let animateNext = false;

  function fieldKind(field) { return field.dataset.fieldKind || "line"; }
  function activeWritingField() {
    return (richText || bindings.length > 0) && activeTab === "write" && formatField?.isConnected && !formatField.closest("[hidden]");
  }
  function updateFormatToolbar() {
    $("writing-section-actions").inert = !fresh || pending || $("graph-write-panel").inert;
    $("writing-enable-rich").hidden = richText;
    $("writing-enable-rich").disabled = !fresh || pending;
    const visible = activeWritingField();
    toolbar.hidden = !visible;
    preview.hidden = !visible || !richText;
    const enabled = visible && fresh && !pending && !$("graph-write-panel").inert && !formatPending;
    const selected = enabled && formatField.selectionStart < formatField.selectionEnd;
    for (const button of formatButtons) { button.disabled = !selected || !richText; button.hidden = !richText; }
    toolbar.querySelector(".format-divider").hidden = !richText;
    $("writing-effects-toggle").hidden = !richText;
    bindingSelect.hidden = !bindings.length;
    bindingSelect.disabled = !enabled;
    $("writing-effects-toggle").disabled = !enabled;
    const timing = visible && fieldKind(formatField) === "line";
    for (const option of $("writing-effect-kind").options) {
      option.disabled = !timing && ["speed", "pause"].includes(option.value);
    }
    if ($("writing-effect-kind").selectedOptions[0]?.disabled) {
      $("writing-effect-kind").value = "style";
      updateEffectInput();
    }
    $("writing-effect-apply").disabled = !enabled || (!selected && $("writing-effect-kind").value !== "pause");
  }
  function setEffectsOpen(open) {
    effects.hidden = !open;
    $("writing-effects-toggle").setAttribute("aria-expanded", String(open));
  }
  function resetFormatSelection() {
    clearTimeout(previewTimer);
    previewPending = undefined;
    previewRuns = [];
    animateNext = false;
    formatField = undefined;
    formatPending = undefined;
    $("writing-format-status").textContent = "";
    $("writing-format-home").append(toolbar, preview);
    setEffectsOpen(false);
    updateFormatToolbar();
  }
  function isWritingText(element) {
    return element?.matches("#writing-control-text, #writing-text, .writing-line > textarea, #writing-choice-text, #writing-choice-opening, .writing-choice-editor textarea[data-field-kind]");
  }
  function renderDraftRuns(runs, animate = false) {
    const target = $("writing-preview-text");
    target.replaceChildren();
    target.classList.toggle("draft-motion", animate);
    let motion = false;
    for (const run of runs) {
      if (run.annotation) {
        const annotation = document.createElement("span");
        annotation.className = "rich-annotation";
        annotation.textContent = run.annotation;
        target.append(annotation);
        continue;
      }
      let fragment = document.createTextNode(run.text);
      for (const mark of [...run.marks].reverse()) {
        const wrapper = document.createElement(mark === "em" ? "strong" : "span");
        if (mark.startsWith("style:")) {
          const name = mark.slice(6);
          wrapper.className = "rich-style";
          if (["highlight", "underline", "strike", "thought", "whisper", "warning", "success", "radio"].includes(name)) wrapper.classList.add("rich-" + name);
          if (["wave", "shake"].includes(name)) {
            wrapper.classList.add("draft-" + name);
            motion = true;
          }
          wrapper.title = "Style: " + name;
        } else if (mark !== "em") {
          wrapper.className = "rich-metadata";
          wrapper.title = mark;
        }
        wrapper.append(fragment);
        fragment = wrapper;
      }
      target.append(fragment);
    }
    $("writing-preview-replay").hidden = !motion;
    if (!runs.length) target.textContent = "Start writing to see formatted text.";
  }
  function scheduleDraftPreview() {
    if (!richText || !activeWritingField() || !fresh || pending) return;
    const field = formatField;
    const text = field.value;
    const start = field.selectionStart;
    const end = field.selectionEnd;
    if (previewPending?.field === field && previewPending.text === text && previewPending.start === start && previewPending.end === end) return;
    if (previewPending?.field !== field || previewPending.text !== text) {
      $("writing-preview-text").textContent = text || "Start writing to see formatted text.";
      $("writing-preview-issue").textContent = "";
      $("writing-preview-replay").hidden = true;
      previewRuns = [];
    }
    for (const button of formatButtons) if (button.hasAttribute("aria-pressed")) button.setAttribute("aria-pressed", "false");
    clearTimeout(previewTimer);
    const request = ++previewSerial;
    previewPending = { request, field, text, start, end };
    if (!text.trim()) return;
    previewTimer = setTimeout(() => {
      if (activeWritingField() && fresh && !pending && previewPending?.request === request) {
        vscode.postMessage({ command: "dialogueFormatDraft", preview: true, uri, request, text, start, end, field: fieldKind(field) });
      }
    }, 70);
  }
  function trackFormatSelection(event) {
    if (!isWritingText(event.target) || (!richText && !bindings.length)) return;
    if (formatField !== event.target) {
      formatField = event.target;
      formatPending = undefined;
      previewPending = undefined;
      animateNext = false;
      $("writing-format-status").textContent = "";
      setEffectsOpen(false);
      const anchor = formatField.closest("label") || formatField;
      anchor.before(toolbar);
      anchor.after(preview);
    }
    updateFormatToolbar();
    scheduleDraftPreview();
  }
  $("graph-write-panel").addEventListener("focusin", trackFormatSelection);
  $("graph-write-panel").addEventListener("select", trackFormatSelection);
  $("graph-write-panel").addEventListener("keyup", trackFormatSelection);
  $("graph-write-panel").addEventListener("pointerup", trackFormatSelection);
  document.addEventListener("selectionchange", () => {
    if (isWritingText(document.activeElement)) trackFormatSelection({ target: document.activeElement });
  });
  $("graph-write-panel").addEventListener("input", event => {
    if (!isWritingText(event.target)) return;
    formatPending = undefined;
    $("writing-format-status").textContent = "";
    trackFormatSelection(event);
  });
  function applyFormat(format, value) {
    if (!activeWritingField() || formatPending) return;
    const field = formatField;
    const request = ++formatSerial;
    const text = field.value;
    const start = field.selectionStart;
    const end = field.selectionEnd;
    formatPending = { request, field, text, start, end, format, value };
    $("writing-format-status").textContent = "Formatting…";
    updateFormatToolbar();
    vscode.postMessage({ command: "dialogueFormatDraft", uri, request, text, start, end, field: fieldKind(field), format, value });
  }
  bindingSelect.onchange = () => {
    const name = bindingSelect.value;
    bindingSelect.value = "";
    if (name) applyFormat("placeholder", name);
  };
  for (const button of formatButtons) {
    button.addEventListener("mousedown", event => event.preventDefault());
    button.addEventListener("click", () => {
      if (button.disabled) return;
      const format = button.dataset.writingFormat;
      if (["wave", "shake", "warning", "success", "radio"].includes(format)) applyFormat("style", format);
      else applyFormat(format);
    });
  }
  $("writing-effects-toggle").onclick = () => setEffectsOpen(effects.hidden);
  function updateEffectInput() {
    const settings = {
      style: ["Style name", "my_style", ""],
      speed: ["Graphemes per second", "30", "30"],
      pause: ["Seconds", "0.25", "0.25"],
      pronounce: ["Pronunciation hint", "uh-LEE-uh", ""],
    };
    const [label, placeholder, value] = settings[$("writing-effect-kind").value];
    $("writing-effect-label").textContent = label;
    $("writing-effect-value").placeholder = placeholder;
    $("writing-effect-value").value = value;
  }
  $("writing-effect-kind").onchange = () => { updateEffectInput(); updateFormatToolbar(); };
  $("writing-effect-apply").onclick = () => applyFormat($("writing-effect-kind").value, $("writing-effect-value").value);
  $("writing-preview-replay").onclick = () => renderDraftRuns(previewRuns, true);
  $("writing-section-actions").querySelector(".writing-section-menu > div").addEventListener("click", event => {
    if (event.target.closest("button")) $("writing-section-actions").querySelector(".writing-section-menu").open = false;
  });
  $("writing-enable-rich").onclick = () => {
    $("writing-enable-rich").closest("details").open = false;
    proposeEdit({ kind: "enableRichText" });
  };
  function saveComposer(kind, sectionLabel) {
    if (kind) storedComposers.set(uri, { uri, kind, section: sectionLabel });
    else storedComposers.delete(uri);
    vscode.setState({ ...vscode.getState(), dialogueWritingComposer: undefined, dialogueWritingComposers: [...storedComposers] });
  }
  function updateComposerLabels() {
    $("writing-new-line").textContent = $("writing-add").hidden && drafts.has("new:" + section()?.label) ? "Line draft" : "+ Line";
    $("writing-add-choice").textContent = $("writing-choice-add").hidden && drafts.has(newChoiceKey()) ? "Choice draft" : "+ Choice";
  }
  function saveDrafts() {
    if (drafts.size) storedDocuments.set(uri, [...drafts]);
    else storedDocuments.delete(uri);
    vscode.setState({ ...vscode.getState(), dialogueWritingDrafts: undefined, dialogueWritingDocuments: [...storedDocuments] });
  }
  function saveTools() {
    vscode.setState({ ...vscode.getState(), dialogueGraphTools: { uri, workspace: true, tab: activeTab } });
  }
  function selectToolTab(tab) {
    const changed = activeTab !== tab;
    activeTab = tab;
    $("graph-panel-title").textContent = tab === "document" ? "Settings" : "Dialogue";
    $("graph-panel-title").hidden = tab !== "read" && tab !== "document";
    $("graph-selected").hidden = tab === "read" || tab === "document";
    $("writing-section-actions").hidden = tab !== "write";
    for (const button of document.querySelectorAll("[data-graph-tab]")) {
      const selected = button.dataset.graphTab === tab;
      button.setAttribute("aria-pressed", String(selected));
      $("graph-" + button.dataset.graphTab + "-panel").hidden = !selected;
    }
    saveTools();
    if (initialized && toolsOpen && tab === "write") renderWriting();
    if (initialized && tab === "document") renderEntrySettings();
    if (changed && tab === "document") $("dialogue-panel").scrollTop = 0;
    if (initialized && tab !== "character" && library.busy) cancelCastPage();
    if (initialized && tab === "character") {
      renderCastManager();
      if (toolsOpen && library.open && library.next === 0 && !library.busy) requestCastPage(true);
    }
    if (tab !== "write") {
      resetFormatSelection();
      stopVoiceAudio();
    }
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
    if (changed && initialized && toolsOpen && activeTab === "document") renderEntrySettings();
    if (changed && initialized && !toolsOpen && library.busy) cancelCastPage();
    if (!toolsOpen) stopVoiceAudio();
    if (changed && initialized && toolsOpen && activeTab === "character" && library.open && library.next === 0 && !library.busy) requestCastPage(true);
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
    if (row?.querySelector(".writing-line-summary")?.hidden === false) row.querySelector(".writing-line-summary").click();
    else row?.querySelector("textarea")?.focus();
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
  function setEditPanelsInert(inert) {
    for (const id of ["graph-write-panel", "graph-character-panel", "graph-document-panel"]) $(id).inert = inert;
  }
  function setProposalStatus(message, tone = "") {
    const status = $("graph-edit-status");
    status.textContent = message;
    status.dataset.tone = tone;
  }
  function restoreProposalFocus() {
    if (proposalOrigin?.isConnected && !proposalOrigin.closest("[hidden], [inert]")) proposalOrigin.focus({ preventScroll: true });
    proposalOrigin = undefined;
  }
  function clearProposal() {
    if (pending) discardResponse = true;
    proposal = undefined;
    $("graph-proposal").hidden = true;
    $("graph-apply").disabled = true;
    setEditPanelsInert(!fresh || pending);
    if (!pending) setProposalStatus("");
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
    proposalOrigin = document.activeElement;
    pending = true;
    discardResponse = false;
    updateProposeEnabled();
    setEditPanelsInert(true);
    setProposalStatus("Validating source edit…");
    vscode.postMessage({ command: "dialogueGraphPropose", uri, edit });
  }
  function copyContent(kind, ids, label) {
    if (!fresh || pending || !ids.length) return;
    vscode.postMessage({ command: "dialogueCopy", uri, kind, items: ids, section: label });
  }
  function pasteContent(kind, before) {
    if (!fresh || pending) return;
    if (clipboardKind !== kind) { setProposalStatus("Copy compatible dialogue content first.", "error"); return; }
    openPanel(true);
    selectToolTab("write");
    proposeEdit({ kind: "pasteClipboard", content: kind, section: section()?.label, before });
  }
  function openLocalization(id) {
    if (fresh) vscode.postMessage({ command: "dialogueLocalization", uri, id });
  }
  $("writing-copy-section").onclick = () => { if (section()) copyContent("sections", [section().label]); };
  $("writing-paste-sections").onclick = () => pasteContent("sections");
  $("writing-paste-quick").onclick = () => pasteContent("sections");
  $("writing-copy-lines").onclick = () => copyContent("lines", [...selectedLines()], section()?.label);
  $("writing-clear-lines").onclick = () => { selectedLines().clear(); updateLineSelection(); };
  $("writing-recording-export").onclick = () => { if (fresh) vscode.postMessage({command:"dialogueRecordingExport",uri}); };
  $("writing-playtest").onclick = () => { if (fresh && section()) vscode.postMessage({command:"playtest",uri,section:section().label}); };
  function selectedLines() {
    const label = section()?.label;
    if (!lineSelections.has(label)) lineSelections.set(label, new Set());
    return lineSelections.get(label);
  }
  function updateLineSelection() {
    const selection = selectedLines();
    const lines = section()?.lines || [];
    for (const id of selection) if (!lines.some(line => line.id === id)) selection.delete(id);
    $("writing-line-count").textContent = lines.length + (lines.length === 1 ? " line" : " lines");
    $("writing-line-selection").hidden = !selection.size;
    $("writing-selected-count").textContent = selection.size + (selection.size === 1 ? " line selected" : " lines selected");
    $("writing-copy-lines").disabled = !fresh || pending || !selection.size;
    $("writing-lines").querySelectorAll("[data-line-id]").forEach(row => {
      const chosen = selection.has(row.dataset.lineId);
      row.classList.toggle("copy-selected", chosen);
      row.querySelector(".writing-line-summary")?.setAttribute("aria-pressed", String(chosen));
      const toggle = row.querySelector("[data-select-line]");
      if (toggle) { toggle.textContent = chosen ? "Deselect line" : "Select line"; toggle.setAttribute("aria-pressed", String(chosen)); }
      const copy = row.querySelector("[data-copy-line]");
      if (copy) copy.textContent = chosen && selection.size > 1 ? "Copy " + selection.size + " selected lines" : "Copy line";
      const paste = row.querySelector("[data-paste-line]");
      if (paste) paste.disabled = clipboardKind !== "lines" || !fresh || pending;
    });
  }
  function toggleLineSelection(id) {
    const selection = selectedLines();
    if (selection.has(id)) selection.delete(id); else selection.add(id);
    updateLineSelection();
  }
  function copyLines(id) {
    const selection = selectedLines();
    copyContent("lines", selection.has(id) ? [...selection] : [id], section()?.label);
  }
  $("writing-lines").addEventListener("keydown", event => {
    const row = event.target.closest("[data-line-id]");
    if (!row || event.target.matches("input, textarea, select") || event.target.isContentEditable) return;
    if (event.key === "Escape") { selectedLines().clear(); updateLineSelection(); return; }
    if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
    const key = event.key.toLowerCase();
    if (!["a","c","v"].includes(key)) return;
    event.preventDefault();
    if (key === "a") { for (const line of section()?.lines || []) selectedLines().add(line.id); updateLineSelection(); }
    else if (key === "c") copyLines(row.dataset.lineId);
    else pasteContent("lines", row.dataset.lineId);
  });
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
  function stopVoiceAudio() {
    if (!activeVoiceAudio) return;
    activeVoiceAudio.pause();
    activeVoiceAudio.removeAttribute("src");
    activeVoiceAudio.load();
    activeVoiceAudio.hidden = true;
    activeVoiceAudio = undefined;
  }
  function writingIcon(name) {
    const paths = {
      search: '<circle cx="7" cy="7" r="4.25"/><path d="m10.2 10.2 3.1 3.1"/>',
      close: '<path d="m4 4 8 8M12 4l-8 8"/>',
      refresh: '<path d="M13.5 7a5.5 5.5 0 1 0-1.5 4.6M13.5 3.5V7H10"/>',
      play: '<path d="m5.5 3.5 7 4.5-7 4.5Z" fill="currentColor" stroke="none"/>',
      pause: '<path d="M5 3.5h2v9H5zM9 3.5h2v9H9z" fill="currentColor" stroke="none"/>',
      volume: '<path d="M3 6h2l3-3v10l-3-3H3zM11 5.5a4 4 0 0 1 0 5M13 3.5a6.5 6.5 0 0 1 0 9"/>',
    };
    return '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + paths[name] + '</svg>';
  }
  function createVoiceEditor(initial, lineId, authoredVoice, onChange) {
    const element = document.createElement("details");
    element.className = "writing-presentation writing-voice";
    const summary = document.createElement("summary");
    summary.textContent = "Recorded voice";
    const tag = document.createElement("span");
    tag.className = "meta";
    summary.append(tag);
    const fields = document.createElement("div");
    fields.className = "writing-voice-fields";
    const cue = document.createElement("input");
    cue.maxLength = 256;
    cue.placeholder = "e.g. harbor.greeting";
    cue.setAttribute("aria-label", "Voice cue");
    const id = ++voiceEditorSerial;
    const cueList = document.createElement("datalist");
    cueList.id = "writing-voice-cues-" + id;
    cue.setAttribute("list", cueList.id);
    const search = writingButton("Find cues", "Find authored and typed audio cues", () => {
      cueResults.hidden = false;
      search.setAttribute("aria-expanded", "true");
      requestLibrary(true, cue.value);
    });
    search.className = "writing-voice-search";
    search.innerHTML = writingIcon("search") + "<span>Find cues</span>";
    search.setAttribute("aria-expanded", "false");
    const cueResults = document.createElement("div");
    cueResults.id = "writing-cue-results-" + id;
    cueResults.className = "writing-cue-results";
    cueResults.hidden = true;
    search.setAttribute("aria-controls", cueResults.id);
    const cueHeading = document.createElement("div");
    cueHeading.className = "writing-cue-heading";
    const cueTitle = document.createElement("strong");
    cueTitle.textContent = "Project cues";
    const closeResults = writingButton("", "Close project cue results", () => {
      cueResults.hidden = true;
      search.setAttribute("aria-expanded", "false");
      cue.focus();
    });
    closeResults.className = "writing-icon-button";
    closeResults.innerHTML = writingIcon("close");
    cueHeading.append(cueTitle, closeResults);
    const cueOptions = document.createElement("div");
    cueOptions.className = "writing-cue-options";
    cueOptions.setAttribute("role", "group");
    cueOptions.setAttribute("aria-label", "Matching project cues");
    const cueHint = document.createElement("p");
    cueHint.className = "meta";
    cueResults.append(cueHeading, cueOptions, cueHint);
    const cueRow = document.createElement("div");
    cueRow.className = "writing-voice-cue";
    cueRow.append(labeledControl("Voice cue", cue), search);
    const locale = document.createElement("input");
    locale.maxLength = 64;
    locale.setAttribute("aria-label", "Source recording locale");
    const localeList = document.createElement("datalist");
    localeList.id = "writing-voice-locales-" + id;
    locale.setAttribute("list", localeList.id);
    const fallback = document.createElement("select");
    fallback.setAttribute("aria-label", "Voice fallback");
    setOptions(fallback, [{ value: "silent", label: "Stay silent" }, { value: "source", label: "Try source recording" }]);
    const mix = document.createElement("input");
    mix.type = "checkbox";
    mix.setAttribute("aria-label", "Mix recorded voice with chatter");
    const mixLabel = labeledControl("Mix with chatter", mix);
    mixLabel.prepend(mix);
    mixLabel.className = "writing-voice-mix";
    const settings = document.createElement("div");
    settings.className = "writing-voice-settings";
    settings.append(labeledControl("Source locale", locale), labeledControl("Missing recording", fallback), mixLabel);
    const notice = document.createElement("p");
    notice.className = "meta";
    notice.setAttribute("role", "status");
    const warning = document.createElement("p");
    warning.className = "writing-presentation-issue";
    warning.setAttribute("role", "status");
    const recordingFields = document.createElement("div");
    recordingFields.className = "writing-recording-fields";
    const recording = document.createElement("select");
    recording.setAttribute("aria-label", "Associated recording");
    const recordingHeading = document.createElement("div");
    recordingHeading.className = "writing-recording-heading";
    const recordingTitle = document.createElement("strong");
    recordingTitle.textContent = "Recordings";
    const recordingCount = document.createElement("span");
    recordingCount.className = "meta";
    const pathLabel = document.createElement("p");
    pathLabel.className = "writing-recording-path";
    const recordingStatus = document.createElement("p");
    recordingStatus.className = "meta";
    recordingStatus.setAttribute("role", "status");
    const buttons = document.createElement("div");
    buttons.className = "writing-voice-actions";
    const audition = writingButton("Load audition", "Load the selected recording for playback", () => recordingAction(false));
    audition.className = "writing-audio-load";
    audition.innerHTML = writingIcon("play") + "<span>Load audio preview</span>";
    const reuse = writingButton("Reuse on this line", "Reuse this locale recording association on the saved line", () => recordingAction(true));
    reuse.className = "writing-reuse";
    const refreshRecordingsButton = writingButton("", "Reload locale recording associations", () => requestLibrary(false, cue.value));
    refreshRecordingsButton.className = "writing-icon-button";
    refreshRecordingsButton.innerHTML = writingIcon("refresh");
    recordingHeading.append(recordingTitle, recordingCount, refreshRecordingsButton);
    const localization = writingButton("Localization…", "Open Localization Explorer to associate recordings", () => {
      if (lineId) openLocalization(lineId);
      else vscode.postMessage({ command: "dialogueVoiceLocalization", uri });
    });
    buttons.append(reuse, localization);
    const transport = document.createElement("div");
    transport.className = "writing-audio-transport";
    const audio = document.createElement("audio");
    audio.preload = "metadata";
    audio.hidden = true;
    audio.setAttribute("aria-hidden", "true");
    const play = writingButton("", "Play voice recording", async () => {
      try {
        if (audio.paused) {
          if (audio.ended) audio.currentTime = 0;
          await audio.play();
        } else audio.pause();
      } catch {
        recordingStatus.textContent = "Playback could not start. Try loading the preview again.";
      }
    }, true);
    play.className = "writing-audio-play";
    play.innerHTML = writingIcon("play");
    const position = document.createElement("div");
    position.className = "writing-audio-position";
    const seek = document.createElement("input");
    seek.type = "range";
    seek.min = "0";
    seek.max = "1";
    seek.step = "0.001";
    seek.value = "0";
    seek.disabled = true;
    seek.setAttribute("aria-label", "Voice recording position");
    const time = document.createElement("div");
    time.className = "writing-audio-time";
    const elapsed = document.createElement("span");
    const duration = document.createElement("span");
    time.append(elapsed, duration);
    position.append(seek, time);
    const volumeMenu = document.createElement("details");
    volumeMenu.className = "writing-audio-volume";
    const volumeTrigger = document.createElement("summary");
    volumeTrigger.setAttribute("aria-label", "Audition volume");
    volumeTrigger.title = "Audition volume";
    volumeTrigger.innerHTML = writingIcon("volume");
    const volume = document.createElement("input");
    volume.type = "range";
    volume.min = "0";
    volume.max = "1";
    volume.step = "0.05";
    volume.value = "1";
    volume.style.setProperty("--audio-progress", "100%");
    volume.setAttribute("aria-label", "Voice recording volume");
    volumeMenu.append(volumeTrigger, labeledControl("Volume", volume));
    function formatTime(seconds) {
      const decimals = audio.duration < 1 ? 2 : audio.duration < 60 ? 1 : 0;
      const raw = Number.isFinite(seconds) ? Math.max(0, seconds) : 0;
      const precision = 10 ** decimals;
      const total = Math.floor(raw * precision) / precision;
      const minutes = Math.floor(total / 60);
      const remainder = total - minutes * 60;
      return minutes + ":" + remainder.toFixed(decimals).padStart(decimals ? 3 + decimals : 2, "0");
    }
    function updateTransport() {
      const ready = Number.isFinite(audio.duration) && audio.duration > 0;
      play.disabled = seek.disabled = !ready;
      seek.max = String(ready ? audio.duration : 1);
      seek.value = String(ready ? Math.min(audio.currentTime, audio.duration) : 0);
      seek.style.setProperty("--audio-progress", (ready ? 100 * Number(seek.value) / audio.duration : 0) + "%");
      elapsed.textContent = formatTime(audio.currentTime);
      duration.textContent = ready ? formatTime(audio.duration) : "—";
      seek.setAttribute("aria-valuetext", elapsed.textContent + " of " + duration.textContent);
      const playing = !audio.paused && !audio.ended;
      play.innerHTML = writingIcon(playing ? "pause" : "play");
      play.setAttribute("aria-label", playing ? "Pause voice recording" : "Play voice recording");
      play.title = playing ? "Pause" : "Play";
    }
    seek.oninput = () => {
      if (!seek.disabled) audio.currentTime = Number(seek.value);
      updateTransport();
    };
    volume.oninput = () => {
      audio.volume = Number(volume.value);
      volume.style.setProperty("--audio-progress", (audio.volume * 100) + "%");
    };
    for (const event of ["loadedmetadata", "timeupdate", "play", "pause", "ended", "emptied"]) audio.addEventListener(event, updateTransport);
    audio.addEventListener("error", () => {
      if (audio.getAttribute("src")) {
        recordingStatus.textContent = "This audio format could not be played by the editor.";
        stopAudio();
      }
    });
    audio.addEventListener("play", () => {
      if (activeVoiceAudio !== audio) stopVoiceAudio();
      activeVoiceAudio = audio;
    });
    updateTransport();
    transport.append(audio, audition, play, position, volumeMenu);
    recordingFields.append(recordingHeading, recording, pathLabel, transport, buttons, recordingStatus);
    fields.append(cueRow, cueList, cueResults, localeList, settings, warning, notice, recordingFields);
    element.append(summary, fields);

    let page;
    let libraryRequest;
    let busy = false;
    let associationNotice = "";
    let keepMix = false;
    let selected = [];
    let recordingKey = "";
    let loadingRecording = false;
    function value() {
      if (!cue.value) return null;
      return { cue: cue.value, sourceLocale: locale.value, fallback: fallback.value,
        ...(mix.checked || keepMix ? { mixSpeech: mix.checked } : {}) };
    }
    function issue() {
      const voice = value();
      if (!voice) return "";
      const valid = (text, limit) => text && new TextEncoder().encode(text).length <= limit && !/[\x00-\x1f\x7f]/.test(text);
      if (!valid(voice.cue, 256)) return "Enter a cue ID of at most 256 bytes.";
      if (!valid(voice.sourceLocale, 64)) return "Enter a source recording locale of at most 64 bytes.";
      return "";
    }
    function reset(next) {
      cue.value = next?.cue || "";
      locale.value = next?.sourceLocale || page?.defaultLocale || "en";
      fallback.value = next?.fallback === "source" ? "source" : "silent";
      mix.checked = next?.mixSpeech === true;
      keepMix = !!next && Object.hasOwn(next, "mixSpeech");
      refresh();
    }
    function stopAudio() {
      volumeMenu.open = false;
      if (activeVoiceAudio === audio) stopVoiceAudio();
      else if (audio.getAttribute("src")) {
        audio.pause();
        audio.removeAttribute("src");
        audio.load();
        audio.hidden = true;
      }
    }
    function selectedRecording() { return selected[Number(recording.value)]; }
    function itemKey(item) {
      return item ? JSON.stringify([item.kind, item.cue, item.id, item.locale, item.path]) : "";
    }
    function updateRecordingActions() {
      const item = selectedRecording();
      const key = itemKey(item);
      if (recordingKey !== key) {
        stopAudio();
        loadingRecording = false;
        recordingKey = key;
      }
      audition.disabled = !item || loadingRecording || busy;
      reuse.hidden = !item || item.kind !== "recording" || item.id === lineId || !lineId;
      reuse.disabled = reuse.hidden || loadingRecording || busy || authoredVoice?.cue !== cue.value || !page?.locales?.includes(item.locale);
      pathLabel.textContent = item ? item.path : "";
      pathLabel.title = item?.path || "";
      recordingCount.textContent = selected.length ? selected.length + (selected.length === 1 ? " match" : " matches") : "";
      recordingStatus.textContent = item?.kind === "recording" && !lineId
        ? "Apply the new line to reuse this recording association."
        : !reuse.hidden && reuse.disabled ? "Apply this cue and choose a configured locale to reuse its recording." : "";
    }
    function refreshRecordings() {
      const current = selectedRecording();
      selected = [];
      if (cue.value && page) {
        for (const [index, item] of (page.recordings || []).entries()) {
          if (item.cue === cue.value) selected.push({ ...item, kind: "recording", index });
        }
        selected.sort((a, b) => Number(b.id === lineId) - Number(a.id === lineId) || a.locale.localeCompare(b.locale));
        for (const [index, item] of (page.audio || []).entries()) {
          if (item.cue === cue.value && item.asset) selected.push({ kind: "audio", index, path: item.asset, cue: item.cue });
        }
      }
      setOptions(recording, selected.length ? selected.map((item, index) => ({
        value: index,
        label: item.kind === "audio" ? "Audio system · " + item.cue : item.locale + " · " +
          (item.id === lineId ? "This line" : item.id),
      })) : [{ value: "", label: "No mapped recording" }]);
      const key = itemKey(current);
      const index = selected.findIndex(item => itemKey(item) === key);
      const preferred = selected.findIndex(item => item.kind === "recording" && item.locale === locale.value);
      if (index >= 0 || preferred >= 0) recording.value = String(index >= 0 ? index : preferred);
      recording.disabled = !selected.length;
      updateRecordingActions();
    }
    function renderCueResults(suggestions) {
      if (cueResults.hidden) return;
      const matches = [...suggestions].filter(([name]) => name.toLowerCase().includes(cue.value.toLowerCase()));
      cueOptions.replaceChildren();
      for (const [name, kind] of matches.slice(0, 12)) {
        const item = writingButton("", "Select cue " + name, () => {
          const authored = page?.authored?.find(candidate => candidate.cue === name);
          if (!cue.value && authored?.sourceLocales?.length === 1) locale.value = authored.sourceLocales[0];
          cue.value = name;
          cueResults.hidden = true;
          search.setAttribute("aria-expanded", "false");
          refresh();
          onChange();
          cue.focus();
        });
        item.setAttribute("aria-pressed", String(cue.value === name));
        const title = document.createElement("strong");
        title.textContent = name;
        const context = document.createElement("small");
        context.textContent = [kind, ...(page?.authored?.find(candidate => candidate.cue === name)?.sourceLocales || [])].join(" · ");
        item.append(title, context);
        cueOptions.append(item);
      }
      cueHint.textContent = busy ? "Searching project cues…" : !matches.length ? "No matching project cues. You can enter a cue manually." : matches.length > 12 ? "Type a narrower cue prefix to refine these results." : "";
    }
    function refresh() {
      tag.textContent = cue.value;
      tag.title = cue.value;
      settings.hidden = !cue.value;
      recordingFields.hidden = !cue.value;
      warning.textContent = issue();
      if (!element.open) return;
      const suggestions = new Map();
      for (const item of page?.authored || []) suggestions.set(item.cue, "Authored voice cue");
      for (const item of page?.audio || []) if (!suggestions.has(item.cue)) suggestions.set(item.cue, "Audio system cue");
      setOptions(cueList, [...suggestions].map(([value, label]) => ({ value, label })));
      renderCueResults(suggestions);
      const cueLocales = page?.authored?.find(item => item.cue === cue.value)?.sourceLocales || [];
      const locales = new Set([page?.defaultLocale || "en", ...(page?.locales || []), ...cueLocales]);
      setOptions(localeList, [...locales].map(value => ({ value, label: value })));
      refreshRecordings();
    }
    function requestLibrary(includeAudio, prefix = "") {
      if (!element.isConnected || element.closest("[hidden]")) return;
      cancelPendingVoiceRequests();
      const request = ++voiceRequest;
      libraryRequest = request;
      busy = true;
      search.disabled = true;
      updateRecordingActions();
      notice.textContent = includeAudio ? "Finding typed audio cues…" : "Loading project voice cues…";
      if (!cueResults.hidden) cueHint.textContent = "Searching project cues…";
      pendingVoiceLibrary = { request, element, cancel: () => {
        busy = false;
        search.disabled = false;
        libraryRequest = undefined;
        page = undefined;
        notice.textContent = "Refresh recordings to reload project cues.";
        refresh();
      }, receive: data => {
        busy = false;
        search.disabled = false;
        if (data.error) {
          page = undefined;
          libraryRequest = undefined;
          refresh();
          notice.textContent = data.error;
          cueHint.textContent = data.error;
          return;
        }
        page = data.page;
        if (!cue.value) locale.value = page.defaultLocale || "en";
        notice.textContent = [associationNotice, page.recordingError, page.audioError, page.authoredTruncated || page.audioTruncated || page.recordingsTruncated ? "Results are limited. Enter a cue prefix and find cues again." : ""].filter(Boolean).join(" ");
        associationNotice = "";
        refresh();
      } };
      vscode.postMessage({ command: "dialogueVoiceLibrary", uri, request, prefix, includeAudio, lineId });
    }
    function recordingAction(reusing) {
      const item = selectedRecording();
      if (!item || !libraryRequest || busy) return;
      pendingVoiceRecording?.cancel();
      stopAudio();
      const request = ++voiceRequest;
      loadingRecording = true;
      audition.disabled = true;
      reuse.disabled = true;
      recordingStatus.textContent = reusing ? "Applying recording association…" : "Loading local audio…";
      pendingVoiceRecording = { request, element, cancel: () => {
        loadingRecording = false;
        updateRecordingActions();
      }, receive: data => {
        if (itemKey(selectedRecording()) !== itemKey(item)) return;
        loadingRecording = false;
        audition.disabled = false;
        reuse.disabled = reuse.hidden || authoredVoice?.cue !== cue.value || !page?.locales?.includes(item.locale);
        if (data.error) {
          recordingStatus.textContent = data.error;
        } else if (data.reused) {
          associationNotice = "Recording reused. Save dialogue-localization.json to keep it.";
          requestLibrary(false, cue.value);
        } else if (typeof data.audioUri === "string" && /^data:audio\/(wav|mpeg|ogg|flac|mp4);base64,/.test(data.audioUri)) {
          stopVoiceAudio();
          activeVoiceAudio = audio;
          audio.src = data.audioUri;
          audio.hidden = false;
          updateTransport();
          recordingStatus.textContent = "";
        }
      } };
      vscode.postMessage({ command: reusing ? "dialogueVoiceReuse" : "dialogueVoiceAudition", uri, request,
        libraryRequest, kind: item.kind, index: item.index, cue: item.cue, lineId });
    }
    element.addEventListener("toggle", () => {
      if (element.open) {
        refresh();
        requestLibrary(false);
      } else {
        stopAudio();
        busy = false;
        loadingRecording = false;
        cueResults.hidden = true;
        search.setAttribute("aria-expanded", "false");
        search.disabled = false;
      }
    });
    recording.onchange = updateRecordingActions;
    for (const input of [cue, locale, fallback, mix]) {
      input.oninput = () => {
        if (input === mix) keepMix = true;
        refresh();
        onChange();
      };
    }
    reset(initial);
    return { element, value, issue, reset, stopAudio };
  }

  function normalizedPresentation(presentation) {
    return { expression: presentation?.expression ?? null, speech: presentation?.speech ?? null,
      ...(presentation && Object.hasOwn(presentation, "voice") ? { voice: presentation.voice ?? null } : {}),
      ...(presentation && Object.hasOwn(presentation, "timing") ? { timing: presentation.timing ?? null } : {}) };
  }
  function samePresentation(left, right) {
    const a = normalizedPresentation(left);
    const b = normalizedPresentation(right);
    function sameRecord(x, y) {
      if (x === y) return true;
      if (!x || !y || typeof x !== "object" || typeof y !== "object") return false;
      return Object.keys(x).length === Object.keys(y).length && Object.keys(x).every(key => Object.hasOwn(y, key) && x[key] === y[key]);
    }
    return a.expression === b.expression && sameRecord(a.speech, b.speech) &&
      sameRecord(a.voice ?? null, b.voice ?? null) && sameRecord(a.timing ?? null, b.timing ?? null);
  }
  function createPresentationEditor(speaker, initial, onChange, lineId, authoredVoice) {
    let value = normalizedPresentation(initial);
    const voiceEditor = Object.hasOwn(value, "voice") ? createVoiceEditor(value.voice, lineId, authoredVoice, onChange) : undefined;
    let custom = typeof value.speech === "object" && value.speech ? value.speech : undefined;
    let lastTiming = value.timing;
    let lastPortraitKey;
    let lastOptionsKey;
    const element = document.createElement("details");
    element.className = "writing-presentation";
    const summary = document.createElement("summary");
    summary.textContent = "Character & delivery";
    const tag = document.createElement("span");
    tag.className = "meta";
    summary.append(tag);
    const fields = document.createElement("div");
    fields.className = "writing-presentation-fields";
    const card = document.createElement("div");
    card.className = "writing-character-card";
    const face = document.createElement("span");
    face.setAttribute("aria-hidden", "true");
    const portrait = document.createElement("img");
    portrait.hidden = true;
    const copy = document.createElement("div");
    copy.className = "writing-character-card-copy";
    const name = document.createElement("strong");
    const color = document.createElement("span");
    color.className = "meta writing-character-color";
    const portraitId = document.createElement("span");
    portraitId.className = "meta";
    const portraitStatus = document.createElement("span");
    portraitStatus.className = "meta";
    const identity = document.createElement("div");
    identity.className = "writing-character-identity";
    identity.append(name, color);
    copy.append(identity, portraitId, portraitStatus);
    card.append(face, portrait, copy);
    const expression = document.createElement("select");
    expression.setAttribute("aria-label", "Character expression");
    const speech = document.createElement("select");
    speech.setAttribute("aria-label", "Character chatter");
    const profileSummary = document.createElement("small");
    profileSummary.className = "meta";
    const warning = document.createElement("p");
    warning.className = "writing-presentation-issue";
    warning.setAttribute("role", "status");
    warning.id = "writing-delivery-issue-" + (++voiceEditorSerial);
    const speechLabel = labeledControl("Chatter", speech);
    speechLabel.append(profileSummary);
    const customGroup = document.createElement("details");
    customGroup.className = "writing-delivery-options";
    const customTitle = document.createElement("summary");
    customTitle.textContent = "Chatter profile parameters";
    const customFields = document.createElement("div");
    customFields.className = "writing-delivery-fields";
    const sampleSet = document.createElement("input");
    sampleSet.setAttribute("aria-label", "Chatter sample set");
    sampleSet.placeholder = "e.g. guide.chatter";
    const sampleLabel = labeledControl("Sample set", sampleSet);
    sampleLabel.className = "writing-full-field";
    customFields.append(sampleLabel);
    const profileNumbers = {};
    for (const [key, label, min, max] of [["pitchMin", "Minimum pitch", 0.25, 4], ["pitchMax", "Maximum pitch", 0.25, 4], ["variation", "Variation", 0, 1], ["gain", "Gain", 0, 1], ["minCueInterval", "Cue interval (s)", 0, 60]]) {
      const input = document.createElement("input");
      input.type = "number";
      input.min = min;
      input.max = max;
      input.step = "any";
      input.setAttribute("aria-label", label);
      profileNumbers[key] = input;
      customFields.append(labeledControl(label, input));
    }
    const cadence = document.createElement("select");
    setOptions(cadence, [{ value: "character", label: "Character" }, { value: "word", label: "Word" }]);
    customFields.append(labeledControl("Cadence", cadence));
    const rangeHint = document.createElement("small");
    rangeHint.className = "meta writing-full-field";
    rangeHint.textContent = "Pitch 0.25–4 · Variation and gain 0–1 · Interval 0–60 s";
    customFields.append(rangeHint);
    customGroup.append(customTitle, customFields);
    const timingGroup = document.createElement("div");
    timingGroup.className = "writing-delivery-options";
    const timingEnabled = document.createElement("input");
    timingEnabled.type = "checkbox";
    timingEnabled.setAttribute("aria-label", "Set line timing hints");
    const timingLabel = document.createElement("label");
    timingLabel.className = "writing-delivery-toggle";
    timingLabel.append(timingEnabled, "Set line timing hints");
    const timingFields = document.createElement("div");
    timingFields.className = "writing-delivery-fields";
    const hold = document.createElement("input");
    const fade = document.createElement("input");
    for (const [input, label] of [[hold, "Hold (s)"], [fade, "Fade (s)"]]) {
      input.type = "number";
      input.min = "0";
      input.step = "any";
      input.setAttribute("aria-label", label);
      timingFields.append(labeledControl(label, input));
    }
    const timingHint = document.createElement("small");
    timingHint.className = "meta";
    timingHint.textContent = "Optional hints in seconds for your game’s renderer.";
    timingGroup.append(timingLabel, timingFields, timingHint);
    timingGroup.hidden = !Object.hasOwn(value, "timing");
    for (const control of [expression, speech, sampleSet, ...Object.values(profileNumbers), cadence, hold, fade]) control.setAttribute("aria-describedby", warning.id);
    fields.append(card, labeledControl("Expression", expression), speechLabel, timingGroup, customGroup, warning);
    element.append(summary, fields);

    function character() { return speakerDetails.get(speaker.value); }
    function selectedExpression() {
      return character()?.expressions?.find(item => item.name === value.expression);
    }
    function invalidSampleSet(profile) {
      return !profile.sampleSet || new TextEncoder().encode(profile.sampleSet).length > 256 || /[\x00-\x1f\x7f]/.test(profile.sampleSet);
    }
    function invalidProfileNumber(profile, key, input) {
      return !Number.isFinite(profile[key]) || profile[key] < Number(input.min) || profile[key] > Number(input.max);
    }
    function issue() {
      const problems = [];
      if (value.expression && !selectedExpression()) problems.push("Choose an expression declared by this speaker, or use the default.");
      if (value.speech === "character" && !character()?.speechProfile?.compatible) problems.push("Choose a typed character profile, silence or no preference.");
      if (value.speech && typeof value.speech === "object") {
        const profile = value.speech;
        if (invalidSampleSet(profile)) problems.push("Enter a valid sample set ID.");
        if (Object.entries(profileNumbers).some(([key, input]) => invalidProfileNumber(profile, key, input))) problems.push("Use the supported numeric ranges for chatter.");
        if (profile.pitchMin > profile.pitchMax) problems.push("Minimum pitch must not exceed maximum pitch.");
      }
      if (value.timing && ![value.timing.hold, value.timing.fade].every(seconds => Number.isFinite(seconds) && seconds >= 0)) problems.push("Enter finite nonnegative hold and fade durations.");
      return problems.join(" ");
    }
    function refreshValidity() {
      const profile = value.speech && typeof value.speech === "object" ? value.speech : undefined;
      const invalidSample = !!profile && invalidSampleSet(profile);
      sampleSet.setAttribute("aria-invalid", String(invalidSample));
      for (const [key, input] of Object.entries(profileNumbers)) {
        const invalid = !!profile && (invalidProfileNumber(profile, key, input) || ((key === "pitchMin" || key === "pitchMax") && profile.pitchMin > profile.pitchMax));
        input.setAttribute("aria-invalid", String(invalid));
      }
      expression.setAttribute("aria-invalid", String(!!value.expression && !selectedExpression()));
      speech.setAttribute("aria-invalid", String(value.speech === "character" && !character()?.speechProfile?.compatible));
      for (const [key, input] of [["hold", hold], ["fade", fade]]) input.setAttribute("aria-invalid", String(!!value.timing && (!Number.isFinite(value.timing[key]) || value.timing[key] < 0)));
      if (profile && (invalidSample || Object.values(profileNumbers).some(input => input.getAttribute("aria-invalid") === "true"))) customGroup.open = true;
    }
    function refresh() {
      const details = character();
      const currentExpression = selectedExpression();
      const mode = value.speech && typeof value.speech === "object" ? "custom" : value.speech || "";
      const timingText = value.timing && Number.isFinite(value.timing.hold) && Number.isFinite(value.timing.fade) ? `${value.timing.hold}s hold / ${value.timing.fade}s fade` : value.timing ? "Timing" : "";
      tag.textContent = [value.expression, mode === "character" ? "Character chatter" : mode === "off" ? "Silent" : mode === "custom" ? "Speech override" : "", timingText].filter(Boolean).join(" · ");
      tag.title = tag.textContent;
      warning.textContent = issue();
      if (!element.open || element.closest("[hidden]")) return;
      const optionsKey = JSON.stringify([speaker.value, currentExpression ? null : value.expression, value.speech === "character" && !details?.speechProfile?.compatible]);
      if (lastOptionsKey !== optionsKey) {
        lastOptionsKey = optionsKey;
        const expressionOptions = [{ value: "", label: "Default portrait" },
          ...(details?.expressions || []).map(item => ({ value: item.name, label: item.name }))];
        if (value.expression && !currentExpression) expressionOptions.push({ value: value.expression, label: value.expression + " (unavailable)" });
        const speechOptions = [{ value: "", label: "No preference" }, { value: "off", label: "Silent" }];
        if (details?.speechProfile?.compatible || value.speech === "character") {
          speechOptions.push({ value: "character", label: details?.speechProfile?.compatible ? "Character profile" : "Character profile (unavailable)" });
        }
        speechOptions.push({ value: "custom", label: "Custom profile" });
        setOptions(expression, expressionOptions);
        setOptions(speech, speechOptions);
      }
      expression.value = value.expression || "";
      speech.value = mode;
      customGroup.hidden = mode !== "custom";
      refreshValidity();
      timingEnabled.checked = !!value.timing;
      timingFields.hidden = !value.timing;
      if (value.timing) {
        if (document.activeElement !== hold) hold.value = value.timing.hold ?? "";
        if (document.activeElement !== fade) fade.value = value.timing.fade ?? "";
      }
      if (mode === "custom") {
        if (document.activeElement !== sampleSet) sampleSet.value = value.speech.sampleSet || "";
        for (const [key, input] of Object.entries(profileNumbers)) if (document.activeElement !== input) input.value = value.speech[key] ?? "";
        cadence.value = value.speech.cadence;
      }
      const profile = mode === "custom" ? value.speech : mode === "character" ? details?.speechProfile : undefined;
      profileSummary.textContent = profile?.sampleSet || profile?.cadence
        ? [profile.sampleSet, profile.cadence].filter(Boolean).join(" · ")
        : profile?.compatible ? "Shared typed speech profile" : profile ? "Shared profile is not compatible" : "";
      const asset = value.expression ? currentExpression?.portrait : details?.portrait;
      const key = JSON.stringify([speaker.value, value.expression, asset]);
      if (lastPortraitKey === key) return;
      lastPortraitKey = key;
      setWritingIdentity(face, speaker.value);
      name.textContent = details?.name || speaker.value || "Narration";
      const accent = /^#[0-9a-f]{6}$/i.test(details?.color || "") ? details.color : "";
      color.textContent = accent;
      color.style.setProperty("--character-color", accent || "transparent");
      portraitId.textContent = [asset, currentExpression?.animation].filter(Boolean).join(" · ") || "No resolved portrait";
      portrait.alt = name.textContent + (value.expression ? " · " + value.expression : "");
      portrait.dataset.request = "";
      portrait.hidden = true;
      face.hidden = false;
      portrait.removeAttribute("src");
      portraitStatus.textContent = asset ? "Loading portrait…" : "";
      if (!asset) return;
      const request = ++portraitRequest;
      portrait.dataset.request = String(request);
      pendingPortrait = { request, key, image: portrait, fallback: face, status: portraitStatus, element };
      vscode.postMessage({ command: "dialogueCharacterPortrait", uri, request, speaker: speaker.value, expression: value.expression || "" });
    }
    element.addEventListener("toggle", () => {
      if (element.open) {
        lastPortraitKey = undefined;
        refresh();
      }
    });
    expression.onchange = () => {
      value.expression = expression.value || null;
      refresh();
      onChange();
    };
    speech.onchange = () => {
      if (speech.value === "custom") custom ||= { sampleSet: "", pitchMin: 1, pitchMax: 1, variation: 0, gain: 1, minCueInterval: 0, cadence: "character" };
      value.speech = speech.value === "custom" ? custom : speech.value || null;
      if (speech.value === "custom") customGroup.open = true;
      refresh();
      onChange();
    };
    for (const control of [sampleSet, ...Object.values(profileNumbers), cadence]) control.oninput = () => {
      custom = { sampleSet: sampleSet.value, ...Object.fromEntries(Object.entries(profileNumbers).map(([key, input]) => [key, Number.isFinite(input.valueAsNumber) ? input.valueAsNumber : null])), cadence: cadence.value };
      value.speech = custom;
      refresh();
      onChange();
    };
    timingEnabled.onchange = () => {
      if (value.timing) lastTiming = value.timing;
      value.timing = timingEnabled.checked ? lastTiming || { hold: 0, fade: 0 } : null;
      refresh();
      onChange();
    };
    for (const input of [hold, fade]) input.oninput = () => {
      value.timing = { hold: Number.isFinite(hold.valueAsNumber) ? hold.valueAsNumber : null, fade: Number.isFinite(fade.valueAsNumber) ? fade.valueAsNumber : null };
      refresh();
      onChange();
    };
    refresh();
    return {
      element, voiceEditor,
      value: () => normalizedPresentation({ ...value, ...(voiceEditor ? { voice: voiceEditor.value() } : {}) }),
      issue: () => issue() || voiceEditor?.issue(), refresh,
      reset: next => {
        voiceEditor?.reset(next?.voice);
        value = normalizedPresentation(next);
        custom = value.speech && typeof value.speech === "object" ? value.speech : undefined;
        lastTiming = value.timing;
        customGroup.open = false;
        lastPortraitKey = undefined;
        refresh();
      },
    };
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
  function itemMenu(label, actions) {
    const menu = document.createElement("details");
    menu.className = "writing-item-menu";
    const trigger = document.createElement("summary");
    trigger.setAttribute("aria-label", label);
    trigger.title = label;
    trigger.innerHTML = '<svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><circle cx="3" cy="8" r="1.2" fill="currentColor"/><circle cx="8" cy="8" r="1.2" fill="currentColor"/><circle cx="13" cy="8" r="1.2" fill="currentColor"/></svg>';
    const list = document.createElement("div");
    list.append(...actions);
    menu.append(trigger, list);
    list.addEventListener("click", event => {
      if (event.target.closest("button")) {
        const returnFocus = menu.contains(document.activeElement) || document.activeElement === document.body;
        menu.open = false;
        if (returnFocus) trigger.focus({preventScroll:true});
      }
    });
    return menu;
  }
  document.addEventListener("pointerdown", event => {
    for (const menu of document.querySelectorAll(".writing-item-menu[open], .writing-section-menu[open], .writing-step-menu[open]")) {
      if (!menu.contains(event.target)) menu.open = false;
    }
  });
  document.addEventListener("keydown", event => {
    if (event.key !== "Escape") return;
    const menu = event.target.closest(".writing-item-menu[open], .writing-section-menu[open], .writing-step-menu[open]");
    if (menu) {
      menu.open = false;
      menu.querySelector("summary").focus();
    }
  });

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
      if (editor.hidden && editor.contains(formatField)) resetFormatSelection();
      summary.setAttribute("aria-expanded", String(!editor.hidden));
      refreshSummary();
      if (!editor.hidden) {
        activeLineEditor?.(false);
        text.focus();
      }
      updateFormatToolbar();
    });
    if (route.fontClass) summary.querySelector(".writing-route-label").classList.add(route.fontClass);
    summary.setAttribute("aria-controls", editor.id);
    summary.setAttribute("aria-expanded", String(!editor.hidden));
    const changed = () => text.value !== original || destination.value !== route.target || !sameRules(ruleValues());
    function refreshSummary() {
      const label = summary.querySelector(".writing-route-label");
      if (editor.hidden && !changed() && route.richHtml) label.innerHTML = route.richHtml;
      else label.textContent = editor.hidden ? (changed() ? text.value : route.label) : "Choice " + (index + 1);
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
    actions.append(review, reset);
    const menu = itemMenu("Actions for choice " + (index + 1), [
      writingButton("Localization…", "Localize choice " + (index + 1), () => openLocalization(route.id)),
      ...(route.reasonId ? [writingButton("Localize explanation…", "Localize disabled explanation", () => openLocalization(route.reasonId))] : []),
      writingButton("Edit choice", "Edit choice " + (index + 1), () => {
        if (editor.hidden) summary.click();
        else text.focus();
      }),
      writingButton("Move up", "Move choice up", () => proposeEdit({ kind: "moveChoice", route: route.index, before: siblings[index - 1].id }), limited || index === 0),
      writingButton("Move down", "Move choice down", () => proposeEdit({ kind: "moveChoice", route: route.index, before: siblings[index + 2]?.id ?? null }), limited || index === siblings.length - 1),
      duplicate,
      writingButton("Remove…", "Remove choice " + (index + 1), () => proposeEdit({ kind: "removeRoute", route: route.index })),
    ]);
    const header = document.createElement("div");
    header.className = "writing-choice-header";
    header.append(summary, menu);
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
      review.hidden = reset.hidden = actions.hidden = !changed();
      duplicate.disabled = changed();
      refreshSummary();
      clearProposal();
    }
    text.addEventListener("input", update);
    destination.addEventListener("change", update);
    review.hidden = reset.hidden = actions.hidden = !changed();
    row.append(header, editor, actions);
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
    updateComposerLabels();
    updateChoiceComposer();
    clearProposal();
  }
  function renderChoiceComposer() {
    const draft = drafts.get(newChoiceKey());
    const visible = !$("writing-add-choice").hidden && choiceComposerSection === section()?.label;
    $("writing-choice-add").hidden = !visible;
    $("writing-add-choice").setAttribute("aria-expanded", String(visible));
    updateComposerLabels();
    $("writing-choice-text").value = draft?.text ?? "";
    choiceTargets($("writing-choice-target"), draft?.target ?? sections[selected + 1]?.label ?? "", true);
    $("writing-choice-label").value = draft?.label ?? "";
    $("writing-choice-opening").value = draft?.sectionText ?? "Welcome.";
    updateChoiceComposer();
  }
  function openChoiceComposer(target) {
    activeLineEditor?.(false);
    lineComposerSection = undefined;
    setLineComposerVisible(false);
    choiceComposerSection = section()?.label;
    saveComposer("choice", choiceComposerSection);
    renderChoiceComposer();
    if (target !== undefined) {
      $("writing-choice-target").value = target;
      saveChoiceComposer();
    }
    $("writing-choice-add").scrollIntoView({ block: "nearest" });
    $("writing-choice-text").focus();
  }
  function controlDraftKey() { return creatingSection ? "section:new" : "control:" + section()?.label; }
  function controlSourceKey() {
    const { range, ...control } = section()?.control || {};
    return JSON.stringify(control);
  }
  function controlDefaults() {
    const step = creatingSection ? undefined : section()?.control;
    const sectionsDefault = sections[selected]?.label || sections[0]?.label || "";
    const other = sections.find(entry => entry.label !== sectionsDefault)?.label || sectionsDefault;
    return {
      label: "", kind: step?.kind || "dialogue", speaker: "", text: "Welcome.", duration: step?.duration ?? "0.5", condition: step?.condition || "true",
      name: step?.name || contracts.actions?.[0]?.name || "", id: step?.id || "", payload: JSON.stringify(step?.payload || {}, null, 2),
      target: step?.target || sectionsDefault, yes: step?.yes || step?.success || sectionsDefault, no: step?.no || step?.failure || other,
    };
  }
  function controlValues() {
    return Object.fromEntries(["label", "kind", "speaker", "text", "duration", "condition", "name", "id", "payload", "target", "yes", "no"].map(field => [field, $("writing-control-" + (field === "name" ? "action" : field)).value]));
  }
  function updateControlFields() {
    const values = controlValues();
    const kind = values.kind;
    const kindLabel = { dialogue: "dialogue section", wait: "wait", branch: "branch", action: "host action" }[kind] || "section";
    $("writing-control-title").textContent = (creatingSection ? "New " : "Edit ") + kindLabel;
    $("writing-control-text-field").hidden = kind !== "dialogue";
    $("writing-control-speaker-field").hidden = kind !== "dialogue";
    $("writing-control-duration-field").hidden = kind !== "wait";
    $("writing-control-condition-fields").hidden = kind !== "branch";
    $("writing-control-action-fields").hidden = kind !== "action";
    $("writing-control-target-field").hidden = kind !== "wait";
    $("writing-control-outcomes").hidden = !["branch", "action"].includes(kind);
    $("writing-control-yes-label").textContent = kind === "action" ? "On success" : "If true";
    $("writing-control-no-label").textContent = kind === "action" ? "On failure" : "If false";
    const action = contracts.actions?.find(action => action.name === values.name);
    if (kind === "action") controlPayloadEditor.setContract(action);
    const actionSource = $("writing-control-action-source");
    actionSource.hidden = !action?.location && (creatingSection || !section()?.control?.range);
    actionSource.textContent = action?.location ? "Open action definition…" : "Open action source…";
    $("writing-control-availability").textContent = kind === "branch" && !contracts.hasContext ? "Add a typed context in source or Dialogue Setup to author conditions." :
      kind === "action" && !contracts.hasActions ? "Declare a document identity and host actions to author this step." :
      kind === "action" && !action ? "Choose an action from the imported registry." : "";
    const label = values.label.trim();
    const duplicateLabel = creatingSection && sections.some(section => section.label === label);
    const invalidLabel = creatingSection && !!label && (!/^[A-Za-z_][A-Za-z0-9_.-]*$/.test(label) || ["else", "endif"].includes(label) || duplicateLabel);
    const invalidDuration = kind === "wait" && (!Number.isFinite($("writing-control-duration").valueAsNumber) || !$("writing-control-duration").validity.valid);
    const invalidId = kind === "action" && !!values.id.trim() && !/^[A-Za-z_][A-Za-z0-9_.-]*$/.test(values.id.trim());
    $("writing-control-label").setAttribute("aria-invalid", String(invalidLabel));
    $("writing-control-duration").setAttribute("aria-invalid", String(invalidDuration));
    $("writing-control-id").setAttribute("aria-invalid", String(invalidId));
    if (invalidLabel || invalidDuration || invalidId) $("writing-control-availability").textContent = duplicateLabel ? "A section with this label already exists." : invalidLabel ? "Use a valid section label." : invalidDuration ? "Enter a wait between 0 and 86400 seconds." : "Use a valid stable action ID.";
    $("writing-control-review").disabled = (creatingSection && !values.label.trim()) || invalidLabel || invalidDuration || invalidId ||
      (kind === "dialogue" && !values.text.trim()) ||
      (kind === "branch" && (!contracts.hasContext || !values.condition.trim())) || (kind === "action" && (!contracts.hasActions || !action || !!controlPayloadEditor.problem()));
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
    const values = { ...defaults, ...drafts.get(controlDraftKey()) };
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
    for (const field of ["label", "text", "duration", "condition", "id", "payload"]) $("writing-control-" + field).value = values[field];
    writingOptions($("writing-control-speaker"), values.speaker);
    const actions = (contracts.actions || []).map(action => ({ value: action.name, label: action.name }));
    if (values.name && !actions.some(action => action.value === values.name)) actions.push({ value: values.name, label: values.name + " (unresolved)" });
    setOptions($("writing-control-action"), actions);
    $("writing-control-action").value = values.name;
    controlPayloadEditor.setContract(contracts.actions?.find(action => action.name === values.name), true);
    const fields = (contracts.contextFields || []).map(field => ({ value: field.path, label: field.path + " · " + field.type }));
    $("writing-control-path-field").hidden = !fields.length;
    setOptions($("writing-control-path"), [{ value: "", label: "Choose a field…" }, ...fields]);
    for (const field of ["target", "yes", "no"]) choiceTargets($("writing-control-" + field), values[field]);
    showControlDraftStatus();
    updateControlFields();
  }
  function showControlDraftStatus() {
    const draft = drafts.get(controlDraftKey());
    $("writing-control-error").textContent = !creatingSection && draft?.original && draft.original !== controlSourceKey()
      ? "Source changed while editing this step. Review the draft or reset it." : "";
  }
  function saveControlDraft() {
    const key = controlDraftKey();
    const values = controlValues();
    if (!creatingSection) values.original = drafts.get(key)?.original || controlSourceKey();
    drafts.set(key, values);
    saveDrafts();
    clearProposal();
    showControlDraftStatus();
    updateControlFields();
  }
  function revealWritingForm(form, field) {
    const chrome = document.querySelector(".dialogue-panel-chrome");
    form.style.scrollMarginTop = (chrome.getBoundingClientRect().height + 8) + "px";
    form.scrollIntoView({ block: "start" });
    field?.focus({ preventScroll: true });
  }
  function openSectionComposer(kind) {
    activeLineEditor?.(false);
    clearProposal();
    creatingSection = true;
    renderControlEditor();
    if (kind) {
      $("writing-control-kind").value = kind;
      saveControlDraft();
    }
    revealWritingForm($("writing-control-editor"), $("writing-control-label"));
  }
  $("writing-new-section").onclick = () => openSectionComposer();
  $("writing-control-cancel").onclick = () => {
    drafts.delete(controlDraftKey());
    saveDrafts();
    creatingSection = false;
    clearProposal();
    renderControlEditor();
  };
  const controlPayloadEditor = createPayloadEditor($("writing-control-payload"), saveControlDraft);
  const branchCondition = $("writing-control-condition");
  const branchLabel = branchCondition.closest("label");
  branchLabel.replaceWith(conditionEditor("Branch condition", branchCondition, saveControlDraft));
  branchCondition.placeholder = "context.ready";
  for (const field of ["label", "kind", "speaker", "text", "duration", "action", "id", "target", "yes", "no"]) {
    $("writing-control-" + field).addEventListener("input", saveControlDraft);
  }
  $("writing-control-action-source").onclick = () => {
    if (!fresh) return;
    const name = $("writing-control-action").value;
    const action = contracts.actions?.find(action => action.name === name);
    if (action?.location) vscode.postMessage({ command: "dialogueContractSource", uri, registry: "actions", name });
    else if (section()?.control?.range) vscode.postMessage({ command: "openLocation", uri, range: section().control.range });
  };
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
      proposeEdit({ kind: "addSection", label: values.label.trim(), speaker: values.speaker || null, text: values.text });
      return;
    }
    let step;
    if (values.kind === "wait") step = { kind: "wait", duration: values.duration, target: values.target };
    else if (values.kind === "branch") step = { kind: "branch", condition: values.condition, yes: values.yes, no: values.no };
    else if (values.kind === "action") {
      const problem = controlPayloadEditor.problem();
      if (problem) { $("writing-control-error").textContent = problem; return; }
      step = { kind: "action", name: values.name, id: values.id.trim() || null, success: values.yes, failure: values.no, payload: values.payload };
    }
    if (!step) return;
    proposeEdit(creatingSection ? { kind: "addControlSection", label: values.label.trim(), step } : { kind: "editControlSection", section: section().label, step });
  };

  function createNotificationEditor(line, owner) {
    if (line.eventCount === undefined) return undefined;
    const key = "notifications:" + line.id;
    const element = document.createElement("details");
    element.className = "writing-presentation writing-notifications";
    const summary = document.createElement("summary");
    summary.textContent = "Notifications";
    const count = document.createElement("span");
    count.className = "meta";
    summary.append(count);
    const content = document.createElement("div");
    content.className = "writing-voice-fields";
    element.append(summary, content);
    let draft = drafts.get(key);
    let rendered = false;
    const events = line.events || [];
    const typedAvailable = !!contracts.hasEvents && !!contracts.events?.length;
    const signature = event => JSON.stringify([event.kind, event.name, event.id, event.anchor, event.delay, event.payload]);
    const source = range => {
      if (fresh && range) vscode.postMessage({ command: "openLocation", uri, range });
    };
    function updateCount() {
      count.textContent = (line.eventCount ? line.eventCount + (line.eventCount === 1 ? " event" : " events") : "") + (draft ? (line.eventCount ? " · Draft" : "Draft") : "");
    }
    function saveDraft(next) {
      draft = next;
      if (draft) drafts.set(key, draft);
      else drafts.delete(key);
      saveDrafts();
      updateCount();
      clearProposal();
    }
    function start(index) {
      if (draft) return;
      const event = events[index];
      saveDraft({
        index: index ?? null,
        original: event ? signature(event) : null,
        originalId: event?.id || null,
        kind: event?.kind || (typedAvailable ? "typed" : "legacy"),
        name: event?.kind === "legacy" ? event.name : "",
        typedName: event?.kind === "typed" ? event.name : contracts.events?.[0]?.name || "",
        id: event?.id || "",
        anchor: event?.anchor || "shown",
        delay: event?.delay ?? "0",
        legacyPayload: event?.kind === "legacy" ? event.payload : "",
        typedPayload: JSON.stringify(event?.kind === "typed" ? event.payload : {}, null, 2),
      });
      render();
      const form = content.querySelector(".writing-notification-form");
      if (form) revealWritingForm(form, form.querySelector("select"));
    }
    function render() {
      rendered = true;
      content.replaceChildren();
      if (line.events === null) {
        const hint = document.createElement("p");
        hint.className = "meta";
        hint.textContent = "This preview has reached its notification detail limit.";
        content.append(hint, writingButton("Open line source…", "Open line source for notifications", () => source(line.range)));
        return;
      }
      const list = document.createElement("div");
      list.className = "writing-notification-list";
      for (const [index, event] of events.entries()) {
        const row = document.createElement("div");
        row.className = "writing-notification-row";
        const main = document.createElement("div");
        main.className = "writing-notification-main";
        const name = document.createElement("strong");
        name.textContent = event.name;
        const timing = document.createElement("small");
        timing.className = "meta";
        timing.textContent = (event.anchor === "shown" ? "On line shown" : "On text reveal") + (Number(event.delay) ? " + " + event.delay + "s" : "");
        const type = document.createElement("span");
        type.className = "writing-notification-kind";
        type.textContent = event.kind === "typed" ? "Typed" : "Named";
        const nameGroup = document.createElement("div");
        nameGroup.className = "writing-notification-name";
        nameGroup.append(name, type);
        main.append(nameGroup, timing);
        if (event.id) {
          const identity = document.createElement("code");
          identity.className = "writing-notification-id";
          identity.textContent = event.id;
          identity.title = "Stable event ID: " + event.id;
          main.append(identity);
        }
        const actions = document.createElement("div");
        actions.className = "writing-notification-actions";
        const title = event.name + " notification " + (index + 1);
        const operation = (kind, extra = {}) => proposeEdit({ kind, section: owner, id: line.id, index, ...extra });
        actions.append(writingButton("Edit", "Edit " + title, () => start(index), !!draft), itemMenu("Actions for " + title, [
          writingButton("Move up", "Move up " + title, () => operation("moveEvent", { direction: "up" }), !!draft || index === 0),
          writingButton("Move down", "Move down " + title, () => operation("moveEvent", { direction: "down" }), !!draft || index === events.length - 1),
          writingButton("Duplicate", "Duplicate " + title, () => operation("duplicateEvent"), !!draft || events.length >= 64),
          writingButton("Remove…", "Remove " + title, () => operation("removeEvent"), !!draft),
          writingButton("Open source", "Open source for " + title, () => source(event.range)),
        ]));
        row.append(main, actions);
        list.append(row);
      }
      if (events.length) content.append(list);
      else if (!draft) {
        const hint = document.createElement("p");
        hint.className = "meta";
        hint.textContent = "Schedule a notification when this line is shown or fully revealed.";
        content.append(hint);
      }
      const add = writingButton("+ Notification", "Add notification to " + line.id, () => start(), events.length >= 64);
      add.className = "writing-notification-add";
      if (!draft) { content.append(add); return; }
      let index = draft.index;
      if (index !== null && (!events[index] || signature(events[index]) !== draft.original)) {
        const found = events.findIndex(event => draft.originalId ? event.id === draft.originalId : signature(event) === draft.original);
        index = found < 0 ? undefined : found;
      }
      const conflict = draft.index !== null && (index === undefined || signature(events[index]) !== draft.original);
      const form = document.createElement("div");
      form.className = "writing-notification-form";
      const heading = document.createElement("div");
      heading.className = "writing-composer-heading";
      const title = document.createElement("strong");
      title.textContent = draft.index === null ? "New notification" : "Edit notification";
      heading.append(title, writingButton("Cancel", "Discard notification draft", () => {
        saveDraft(undefined);
        render();
        const row = index === undefined || index === null ? undefined : content.querySelectorAll(".writing-notification-row")[index];
        (row?.querySelector("button") || content.querySelector(".writing-notification-add"))?.focus();
      }));
      const kind = document.createElement("select");
      kind.setAttribute("aria-label", "Notification kind");
      setOptions(kind, [{ value: "legacy", label: "Legacy named event" }, { value: "typed", label: "Typed registry event", disabled: !typedAvailable && draft.kind !== "typed" }]);
      kind.value = draft.kind;
      const name = document.createElement("input");
      name.setAttribute("aria-label", "Notification name");
      name.placeholder = "e.g. portrait.pulse";
      name.value = draft.name;
      const typedName = document.createElement("select");
      typedName.setAttribute("aria-label", "Typed event definition");
      const options = (contracts.events || []).map(event => ({ value: event.name, label: event.name }));
      if (draft.typedName && !options.some(item => item.value === draft.typedName)) options.push({ value: draft.typedName, label: draft.typedName + " (unresolved)" });
      setOptions(typedName, options);
      typedName.value = draft.typedName;
      const nameLabel = labeledControl("Event name", name);
      const typedLabel = labeledControl("Event definition", typedName);
      const contractSource = writingButton("Open event definition…", "Open event definition", () => vscode.postMessage({ command: "dialogueContractSource", uri, registry: "events", name: typedName.value }));
      contractSource.className = "writing-contract-source";
      const stable = document.createElement("input");
      stable.setAttribute("aria-label", "Stable notification ID");
      stable.placeholder = "Optional for named events";
      stable.value = draft.id;
      stable.disabled = !documentId;
      const anchor = document.createElement("select");
      anchor.setAttribute("aria-label", "Notification anchor");
      setOptions(anchor, [{ value: "shown", label: "Line shown" }, { value: "revealed", label: "Text fully revealed" }]);
      anchor.value = draft.anchor;
      const delay = document.createElement("input");
      delay.type = "number";
      delay.min = "0";
      delay.step = "any";
      delay.value = draft.delay;
      delay.setAttribute("aria-label", "Notification delay (seconds)");
      const timing = document.createElement("div");
      timing.className = "writing-notification-form-fields";
      timing.append(labeledControl("When", anchor), labeledControl("After (s)", delay));
      const legacy = document.createElement("textarea");
      legacy.rows = 1;
      legacy.setAttribute("aria-label", "Legacy event payload");
      legacy.value = draft.legacyPayload;
      const legacyLabel = labeledControl("String payload", legacy);
      const raw = document.createElement("textarea");
      raw.rows = 3;
      raw.spellcheck = false;
      raw.setAttribute("aria-label", "Typed event payload (JSON)");
      raw.value = draft.typedPayload;
      labeledControl("Payload (JSON)", raw);
      const payloadEditor = createPayloadEditor(raw, update);
      const hint = document.createElement("p");
      hint.className = "meta";
      const issue = document.createElement("p");
      issue.className = "writing-presentation-issue";
      issue.setAttribute("role", "status");
      const review = writingButton("Review notification", "Review notification", () => {
        const event = { kind: kind.value, name: kind.value === "typed" ? typedName.value : name.value.trim(), id: documentId ? stable.value.trim() || null : null, anchor: anchor.value, delay: delay.value, payload: kind.value === "typed" ? raw.value : legacy.value };
        if (draft.index === null) proposeEdit({ kind: "addEvent", section: owner, id: line.id, event });
        else if (index !== undefined) proposeEdit({ kind: "editEvent", section: owner, id: line.id, index, event });
      });
      review.className = "writing-save";
      function refresh() {
        const typed = kind.value === "typed";
        const contract = contracts.events?.find(item => item.name === typedName.value);
        nameLabel.hidden = typed;
        typedLabel.hidden = !typed;
        contractSource.hidden = !typed || !contract?.location;
        legacyLabel.hidden = typed;
        payloadEditor.element.hidden = !typed;
        if (typed) payloadEditor.setContract(contract);
        stable.placeholder = !documentId ? "Requires document ID" : typed ? "Generated when created" : "Optional for named events";
        hint.textContent = !documentId ? "Assign a document ID in Document settings to use stable IDs and typed notifications." : "Fires without interrupting dialogue.";
        const validId = !documentId || !stable.value.trim() || /^[A-Za-z_][A-Za-z0-9_.-]*$/.test(stable.value.trim());
        const validName = typed ? typedAvailable && !!contract : /^[A-Za-z_][A-Za-z0-9_.-]*$/.test(name.value.trim());
        const validDelay = Number.isFinite(delay.valueAsNumber) && delay.valueAsNumber >= 0;
        review.disabled = !validName || !validId || !validDelay || (typed && !!payloadEditor.problem()) || (draft.index !== null && index === undefined);
        issue.textContent = index === undefined && conflict ? "The original notification changed or was removed. Cancel this draft before starting another." : conflict ? "Source changed while editing. Review the current notification before applying your draft." : !validDelay ? "Enter a finite nonnegative delay." : !validId ? "Use a valid stable ID." : typed && !validName ? "Choose a checked event definition and ensure the document has a stable ID." : !typed && name.value && !validName ? "Use a valid event name." : "";
        name.setAttribute("aria-invalid", String(!typed && !!name.value && !validName));
        stable.setAttribute("aria-invalid", String(!validId));
        delay.setAttribute("aria-invalid", String(!validDelay));
      }
      function update() {
        saveDraft({ ...draft, kind: kind.value, name: name.value, typedName: typedName.value, id: stable.value, anchor: anchor.value, delay: delay.value, legacyPayload: legacy.value, typedPayload: raw.value });
        refresh();
      }
      for (const input of [kind, name, typedName, stable, anchor, delay, legacy]) input.oninput = update;
      const identity = labeledControl("Stable event ID", stable);
      form.append(heading, labeledControl("Notification type", kind), nameLabel, typedLabel, contractSource, timing, legacyLabel, payloadEditor.element, identity, hint, issue, review);
      const editedRow = index === undefined || index === null ? undefined : list.children[index];
      if (editedRow) {
        editedRow.classList.add("is-editing");
        editedRow.after(form);
      }
      else content.append(form);
      refresh();
    }
    element.addEventListener("toggle", () => {
      if (!element.isConnected) return;
      if (element.open) {
        if (!rendered) render();
        vscode.setState({ ...vscode.getState(), dialogueNotificationEditor: { uri, lineId: line.id } });
      } else if (vscode.getState()?.dialogueNotificationEditor?.lineId === line.id) {
        vscode.setState({ ...vscode.getState(), dialogueNotificationEditor: undefined });
      }
    });
    updateCount();
    function open() {
      element.open = true;
      if (!rendered) render();
    }
    return { element, open, openAdd() {
      open();
      if (!draft && events.length < 64 && line.events !== null) start();
      else (content.querySelector(".writing-notification-form") || element).scrollIntoView({ block: "nearest" });
    } };
  }
  function defaultCastAlias() {
    const used = new Set(authoringCasts.map(cast => cast.alias));
    let alias = "Cast";
    for (let index = 2; used.has(alias); index++) alias = "Cast" + index;
    return alias;
  }
  function renderCastManager() {
    $("cast-speaker-count").textContent = authoringSpeakers.length + " available";
    const imported = $("cast-imported");
    imported.replaceChildren();
    for (const cast of authoringCasts) {
      const row = document.createElement("p");
      row.textContent = cast.alias + " · " + cast.module;
      const names = authoringSpeakers.filter(speaker => speaker.alias === cast.alias || (!speaker.local && speaker.id.startsWith(cast.alias + ".")));
      if (names.length) {
        const detail = document.createElement("small");
        detail.textContent = names.slice(0, 6).map(speaker => speaker.name || speaker.id).join(", ") + (names.length > 6 ? " + " + (names.length - 6) + " more" : "");
        row.append(detail);
      }
      imported.append(row);
    }
    const localCount = authoringSpeakers.filter(speaker => speaker.local || !authoringCasts.some(cast => speaker.alias === cast.alias || speaker.id.startsWith(cast.alias + "."))).length;
    if (localCount) {
      const row = document.createElement("p");
      row.textContent = localCount + " local speaker" + (localCount === 1 ? "" : "s");
      imported.append(row);
    }
    let local = drafts.get("cast:local");
    if (local && authoringSpeakers.some(speaker => speaker.local && speaker.id === local.id.trim() && speaker.name === local.name.trim())) {
      drafts.delete("cast:local");
      saveDrafts();
      local = undefined;
    }
    $("cast-local-form").hidden = !local;
    $("cast-local-id").value = local?.id || "";
    $("cast-local-name").value = local?.name || "";
    $("cast-local-review").disabled = !local?.id.trim() || !local?.name.trim();
    let cast = drafts.get("cast:import");
    if (cast && authoringCasts.some(item => item.module === cast.module && item.alias === cast.alias.trim())) {
      drafts.delete("cast:import");
      saveDrafts();
      cast = undefined;
    }
    $("cast-import-form").hidden = !cast;
    $("cast-import-module").textContent = cast?.module || "";
    $("cast-import-alias").value = cast?.alias || "";
    $("cast-import-review").disabled = !cast?.alias.trim();
    renderCastLibrary();
  }
  function renderCastLibrary() {
    $("cast-library").hidden = !library.open;
    $("cast-browse").setAttribute("aria-expanded", String(library.open));
    $("cast-browse").textContent = library.open ? "Close cast browser" : "Browse project casts";
    const search = $("cast-search").value.trim().toLowerCase();
    const results = $("cast-library-results");
    results.replaceChildren();
    for (const cast of library.casts) {
      const searchable = [cast.module, cast.alias, ...cast.characters.flatMap(character => [character.member, character.name])].filter(Boolean).join(" ").toLowerCase();
      if (search && !searchable.includes(search)) continue;
      const item = document.createElement("button");
      item.type = "button";
      item.dataset.castModule = cast.module;
      item.setAttribute("aria-pressed", String(drafts.get("cast:import")?.module === cast.module));
      const heading = document.createElement("strong");
      heading.textContent = cast.module;
      const members = document.createElement("span");
      members.className = "cast-members";
      const matching = search ? cast.characters.filter(character => [character.name, character.member].filter(Boolean).some(value => value.toLowerCase().includes(search))) : [];
      const visible = (matching.length ? matching : cast.characters).slice(0, 9);
      for (const character of visible) {
        const member = document.createElement("span");
        member.className = "cast-member";
        if (/^#[0-9a-f]{6}$/i.test(character.color || "")) {
          const dot = document.createElement("span");
          dot.className = "cast-member-dot";
          dot.setAttribute("aria-hidden", "true");
          dot.style.setProperty("--cast-color", character.color);
          member.append(dot);
        }
        member.append(document.createTextNode(character.name || character.member));
        if (character.name && character.name !== character.member) {
          const id = document.createElement("span");
          id.className = "cast-member-id";
          id.textContent = "· " + character.member;
          member.append(id);
        }
        members.append(member);
      }
      if (cast.characterCount > visible.length) {
        const more = document.createElement("small");
        more.textContent = "+ " + (cast.characterCount - visible.length) + " more";
        members.append(more);
      }
      const action = document.createElement("small");
      action.textContent = cast.alias ? "Imported as " + cast.alias : "Import cast";
      item.append(heading, members, action);
      item.onclick = () => {
        if (cast.alias) {
          setProposalStatus("Already available in the speaker picker as " + cast.alias + ".");
          return;
        }
        drafts.set("cast:import", { module: cast.module, alias: defaultCastAlias() });
        saveDrafts();
        clearProposal();
        renderCastManager();
        $("cast-import-alias").focus();
      };
      results.append(item);
    }
    $("cast-library-more").hidden = library.next === null;
    $("cast-library-more").disabled = library.busy || !fresh;
    $("cast-library-refresh").disabled = library.busy || !fresh;
    const count = library.casts.length;
    $("cast-library-status").textContent = library.error || (library.busy ? "Checking project modules…" :
      count + (count === 1 ? " compatible cast" : " compatible casts") + " · " + library.scanned + " of " + library.total + " modules checked" +
      (library.unavailable ? " · " + library.unavailable + " unavailable" : "") +
      (search && !results.children.length ? " · No matches in scanned casts" : ""));
  }
  function requestCastPage(reset = false) {
    if (!fresh || !toolsOpen || activeTab !== "character" || library.busy) return;
    if (reset) Object.assign(library, { casts: [], next: 0, scanned: 0, total: 0, unavailable: 0, revision: undefined, error: undefined });
    if (library.next === null) return;
    library.busy = true;
    library.error = undefined;
    library.request++;
    renderCastLibrary();
    vscode.postMessage({ command: "dialogueCastLibrary", uri, request: library.request, offset: library.next });
  }
  function cancelCastPage() {
    if (!library.busy) return;
    library.busy = false;
    library.request++;
    vscode.postMessage({ command: "dialogueCastCancel", uri });
    renderCastLibrary();
  }
  $("writing-characters").onclick = () => selectToolTab("character");
  $("cast-browse").onclick = () => {
    library.open = !library.open;
    if (!library.open) cancelCastPage();
    vscode.setState({ ...vscode.getState(), dialogueCastBrowser: { uri, open: library.open } });
    renderCastLibrary();
    if (library.open && !library.casts.length && library.next !== null) requestCastPage(true);
  };
  $("cast-search").oninput = renderCastLibrary;
  $("cast-library-more").onclick = () => requestCastPage();
  $("cast-library-refresh").onclick = () => requestCastPage(true);
  $("cast-shared-new").onclick = () => { if (fresh) vscode.postMessage({ command: "dialogueCreateCast", uri }); };
  $("cast-local-new").onclick = () => {
    drafts.set("cast:local", { id: "", name: "" });
    saveDrafts();
    renderCastManager();
    $("cast-local-id").focus();
  };
  function saveLocalSpeaker() {
    drafts.set("cast:local", { id: $("cast-local-id").value, name: $("cast-local-name").value });
    saveDrafts();
    $("cast-local-review").disabled = !$("cast-local-id").value.trim() || !$("cast-local-name").value.trim();
    clearProposal();
  }
  $("cast-local-id").oninput = $("cast-local-name").oninput = saveLocalSpeaker;
  $("cast-local-cancel").onclick = () => { drafts.delete("cast:local"); saveDrafts(); clearProposal(); renderCastManager(); };
  $("cast-local-review").onclick = () => proposeEdit({ kind: "addLocalSpeaker", id: $("cast-local-id").value.trim(), name: $("cast-local-name").value.trim() });
  $("cast-import-alias").oninput = () => {
    const draft = drafts.get("cast:import");
    if (!draft) return;
    drafts.set("cast:import", { ...draft, alias: $("cast-import-alias").value });
    saveDrafts();
    $("cast-import-review").disabled = !$("cast-import-alias").value.trim();
    clearProposal();
  };
  $("cast-import-cancel").onclick = () => { drafts.delete("cast:import"); saveDrafts(); clearProposal(); renderCastManager(); };
  $("cast-import-review").onclick = () => {
    const draft = drafts.get("cast:import");
    if (draft) proposeEdit({ kind: "importCast", module: draft.module, alias: draft.alias.trim() });
  };
  const savedDisclosures = vscode.getState()?.dialogueDocumentDisclosures;
  const documentDisclosures = new Map(savedDisclosures?.uri === uri ? savedDisclosures.rows : []);
  function rememberDocumentDisclosure(detail, key, open = false) {
    detail.open = documentDisclosures.get(key) ?? open;
    detail.addEventListener("toggle", () => {
      documentDisclosures.set(key, detail.open);
      vscode.setState({ ...vscode.getState(), dialogueDocumentDisclosures: { uri, rows: [...documentDisclosures] } });
    });
  }
  function renderDocumentSettings() {
    const container = $("writing-document-settings");
    if (!settings || container.childElementCount || activeTab !== "document") return;
    container.hidden = false;
    const defaults = settings.defaults || {};
    const groupSummaries = new Map();
    function updateDraftSummaries() {
      for (const [key, { meta, value }] of groupSummaries) {
        const count = [...drafts.keys()].filter(id => id.startsWith("header:" + key + ":")).length;
        meta.textContent = value + (count ? ` · ${count} ${count === 1 ? "draft" : "drafts"}` : "");
      }
    }
    function group(title, hint, value, key) {
      const detail = document.createElement("details");
      detail.className = "writing-document-disclosure";
      const summary = document.createElement("summary");
      const heading = document.createElement("strong");
      heading.textContent = title;
      const meta = document.createElement("span");
      meta.className = "meta";
      meta.textContent = value;
      groupSummaries.set(key, { meta, value });
      summary.append(heading, meta);
      const block = document.createElement("div");
      block.className = "writing-document-group";
      if (hint) {
        const description = document.createElement("p");
        description.className = "meta";
        description.textContent = hint;
        block.append(description);
      }
      detail.append(summary, block);
      rememberDocumentDisclosure(detail, "group:" + key, [...drafts.keys()].some(id => id.startsWith("header:" + key)));
      container.append(detail);
      return block;
    }
    function actions(review, remove) {
      const row = document.createElement("div");
      row.className = "writing-document-actions";
      review.className = "writing-save";
      row.append(...(remove ? [remove, review] : [review]));
      return row;
    }
    function disclosure(label, key, open = false) {
      const detail = document.createElement("details");
      detail.className = "writing-document-row";
      const summary = document.createElement("summary");
      summary.textContent = label;
      const content = document.createElement("div");
      content.className = "writing-control-fields";
      detail.append(summary, content);
      rememberDocumentDisclosure(detail, key, open);
      return { detail, content };
    }
    function moduleRow(label, original, starter, command) {
      const row = document.createElement("div");
      row.className = "writing-document-row";
      const key = "header:" + command.kind + ":" + (command.contract || command.alias || command.id);
      const saved = drafts.get(key);
      let baseline = saved ? saved.original : original;
      const property = command.kind === "setLocalSpeaker" ? "name" : "module";
      const input = document.createElement(property === "name" ? "textarea" : "input");
      if (property === "name") input.rows = 1;
      input.value = saved?.value ?? original ?? "";
      input.setAttribute("aria-label", label);
      input.placeholder = property === "name" ? "Display name" : "No module";
      const submittedValue = () => input.value.trim() ? (property === "name" ? input.value : input.value.trim()) : null;
      const submit = value => proposeEdit({ ...command, [property]: value });
      const review = writingButton("Review", "Review " + label, () => submit(submittedValue()));
      const remove = original ? writingButton("Remove…", "Remove " + label, () => submit(null)) : undefined;
      const useStarter = starter && starter !== original ? writingButton("Use project value", "Use project " + label, () => { input.value = starter; changed(); }) : undefined;
      const rowActions = document.createElement("div");
      rowActions.className = "writing-document-actions";
      const issue = document.createElement("small");
      issue.className = "writing-presentation-issue";
      issue.setAttribute("role", "status");
      issue.id = "writing-" + key.replaceAll(":", "-");
      input.setAttribute("aria-describedby", issue.id);
      const conflict = document.createElement("small");
      conflict.className = "writing-conflict";
      conflict.textContent = "Source changed while editing. Current value: " + (original || "None");
      const reset = writingButton("Reset draft", "Reset " + label + " draft", () => {
        baseline = original;
        input.value = original || "";
        changed();
        input.focus();
      });
      function refreshDraft() {
        const dirty = submittedValue() !== (original || null);
        let problem = "";
        if (dirty && !submittedValue()) problem = "Enter a value or choose Remove.";
        else if (dirty && property === "module" && !/^[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*$/.test(submittedValue())) problem = "Use an extensionless project module name.";
        else if (dirty && property === "name" && /[\r\n]/.test(submittedValue())) problem = "Use a one-line display name.";
        issue.textContent = problem;
        const invalid = !!problem;
        input.setAttribute("aria-invalid", String(!!invalid));
        review.disabled = !dirty || invalid;
        reset.hidden = !dirty;
        rowActions.hidden = !dirty && !remove && !useStarter;
        if (useStarter) useStarter.disabled = submittedValue() === starter;
        conflict.hidden = !dirty || baseline === original;
        return dirty;
      }
      function changed() {
        if (refreshDraft()) drafts.set(key, { original: baseline, value: input.value });
        else drafts.delete(key);
        saveDrafts();
        updateDraftSummaries();
        clearProposal();
      }
      input.oninput = changed;
      refreshDraft();
      const field = document.createElement("div");
      field.className = "writing-module-field";
      review.className = "writing-save";
      field.append(labeledControl(label, input), review);
      row.append(field, conflict, issue);
      const secondary = document.createElement("div");
      secondary.className = "writing-module-secondary";
      if (starter !== undefined) {
        const meta = document.createElement("small");
        meta.className = "meta";
        meta.textContent = "Project starter: " + (starter || "None");
        secondary.append(meta);
        if (useStarter) rowActions.append(useStarter);
      }
      rowActions.append(reset);
      if (remove) rowActions.append(remove);
      secondary.append(rowActions);
      row.append(secondary);
      return row;
    }
    const mode = group("Text mode", "Project starter: " + (defaults.richText ? "Rich text" : "Plain text"), richText ? "Rich text" : "Plain text", "mode");
    mode.append(writingButton(richText ? "Review plain text" : "Enable rich text…", richText ? "Disable rich text" : "Enable rich text", () => proposeEdit({ kind: richText ? "disableRichText" : "enableRichText" })));
    const modules = group("Typed modules", "Project starter values apply when creating dialogues. Each existing file owns its imports.", [settings.context, settings.actions, settings.events].filter(Boolean).length + " of 3", "setContractModule");
    for (const [contract, label] of [["context", "Context module"], ["actions", "Actions module"], ["events", "Events module"]]) {
      modules.append(moduleRow(label, settings[contract], defaults[contract], { kind: "setContractModule", contract }));
    }
    const castGroup = group("Shared casts", "Project starter: " + (defaults.characters ? defaults.characterAlias + " · " + defaults.characters : "None"), authoringCasts.length + " imported", "setCastModule");
    for (const cast of authoringCasts) {
      const item = disclosure(cast.alias + " · " + cast.module, "cast:" + cast.alias, drafts.has("header:setCastModule:" + cast.alias));
      item.content.append(moduleRow("Cast module " + cast.alias, cast.module, undefined, { kind: "setCastModule", alias: cast.alias }));
      castGroup.append(item.detail);
    }
    castGroup.append(writingButton("Browse characters…", "Browse and import shared characters", () => {
      selectToolTab("character");
      openPanel();
    }));
    const locals = authoringSpeakers.filter(speaker => speaker.local);
    if (locals.length) {
      const localGroup = group("Local speakers", "", String(locals.length), "setLocalSpeaker");
      for (const speaker of locals) {
        const item = disclosure(speaker.name + " · " + speaker.id, "speaker:" + speaker.id, drafts.has("header:setLocalSpeaker:" + speaker.id));
        item.content.append(moduleRow("Local speaker " + speaker.id, speaker.name, undefined, { kind: "setLocalSpeaker", id: speaker.id }));
        localGroup.append(item.detail);
      }
    }
    const bindings = group("Text bindings", "Use named placeholders such as %{name} in dialogue text. Optional fields need a typed default.", String(settings.bindings?.length || 0), "binding");
    const contextFields = contracts.contextFields || [];
    function sameBinding(a, b) { return a.name === b.name && a.path === b.path && a.fallback === b.fallback; }
    function bindingEditor(binding) {
      const original = binding || { name: "", path: "", fallback: null };
      const key = "header:binding:" + original.name;
      const saved = drafts.get(key);
      let baseline = saved?.original ?? original;
      const draft = saved?.value ?? original;
      const item = disclosure(binding ? "%{" + binding.name + "} · " + binding.path : "Add binding", "binding:" + original.name, !!saved);
      function populate() {
        if (item.content.childElementCount) return;
        const name = document.createElement("input");
        name.placeholder = "name";
        name.value = draft.name;
        name.readOnly = !!binding;
        name.setAttribute("aria-label", binding ? "Binding name " + binding.name : "New binding name");
        const path = document.createElement("select");
        path.setAttribute("aria-label", binding ? "Binding field " + binding.name : "New binding field");
        const options = [{ value: "", label: "Choose a typed field…" }, ...contextFields.map(field => ({ value: field.path, label: field.path + " · " + field.type + (field.optional ? " (optional)" : "") }))];
        for (const value of [original.path, draft.path]) {
          if (value && !options.some(option => option.value === value)) options.push({ value, label: value + " (unavailable)" });
        }
        setOptions(path, options);
        path.value = draft.path;
        const kind = document.createElement("select");
        setOptions(kind, [{ value: "none", label: "No default" }, { value: "string", label: "Text" }, { value: "number", label: "Number" }, { value: "boolean", label: "Boolean" }]);
        kind.setAttribute("aria-label", binding ? "Binding default type " + binding.name : "New binding default type");
        kind.value = draft.kind || (draft.fallback === null ? "none" : typeof draft.fallback);
        let fallback;
        let fallbackRaw = "", fallbackDisplay = "";
        const fallbackLabel = document.createElement("label");
        const fieldHint = document.createElement("small");
        fieldHint.className = "meta";
        const issue = document.createElement("p");
        issue.className = "writing-presentation-issue";
        issue.setAttribute("role", "status");
        issue.id = "writing-binding-issue-" + (binding ? "existing-" + binding.name : "new");
        const conflict = document.createElement("small");
        conflict.className = "writing-conflict";
        conflict.textContent = "Source binding changed while editing. Review your draft or reset it to the current source.";
        let touched = !!binding || !!saved;
        function mountFallback(raw) {
          if (kind.value === "boolean") {
            fallback = document.createElement("select");
            setOptions(fallback, [{ value: "", label: "Choose a value…" }, { value: "true", label: "True" }, { value: "false", label: "False" }]);
          } else if (kind.value === "number") {
            fallback = document.createElement("input");
            fallback.type = "number";
            fallback.step = "any";
          } else {
            fallback = document.createElement("textarea");
            fallback.rows = 1;
          }
          fallback.setAttribute("aria-label", binding ? "Binding default " + binding.name : "New binding default");
          fallback.setAttribute("aria-describedby", issue.id);
          fallback.value = raw;
          fallbackRaw = raw;
          fallbackDisplay = fallback.value;
          fallback.oninput = () => {
            fallbackRaw = fallbackDisplay = fallback.value;
            update();
          };
          fallbackLabel.replaceChildren("Default value", fallback);
        }
        mountFallback(draft.raw ?? (draft.fallback === null ? "" : String(draft.fallback)));
        function read() {
          const field = contextFields.find(field => field.path === path.value);
          const type = kind.value;
          const raw = fallback.value === fallbackDisplay ? fallbackRaw : fallback.value;
          const value = type === "none" ? null : type === "number" ? Number(raw) : type === "boolean" ? raw === "true" : raw;
          const scalarType = field?.type?.replace(/\?$/, "");
          let problem = "", invalid;
          if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(name.value)) { problem = "Use a simple binding name."; invalid = name; }
          else if (!binding && settings.bindings?.some(item => item.name === name.value)) { problem = "This binding already exists."; invalid = name; }
          else if (!field) { problem = "Choose a checked context or locals field."; invalid = path; }
          else if (field.optional && type === "none") { problem = "This optional field needs a default."; invalid = kind; }
          else if (type !== "none" && ["string", "number", "boolean"].includes(scalarType) && type !== scalarType) { problem = "Choose a " + (scalarType === "string" ? "text" : scalarType) + " default for this field."; invalid = kind; }
          else if (type === "number" && (!raw.trim() || !Number.isFinite(value))) { problem = "Enter a finite number."; invalid = fallback; }
          else if (type === "boolean" && !["true", "false"].includes(raw)) { problem = "Choose true or false."; invalid = fallback; }
          return { value: { name: name.value, path: path.value, fallback: value }, problem, invalid, field, raw };
        }
        const review = writingButton("Review binding", binding ? "Review binding " + binding.name : "Review new binding", () => proposeEdit({ kind: "setBinding", ...read().value }));
        const remove = binding ? writingButton("Remove…", "Remove binding " + binding.name, () => proposeEdit({ kind: "setBinding", name: binding.name, path: null })) : undefined;
        const reset = writingButton("Reset draft", binding ? "Reset binding " + binding.name + " draft" : "Reset new binding draft", () => {
          baseline = original;
          name.value = original.name;
          path.value = original.path;
          kind.value = original.fallback === null ? "none" : typeof original.fallback;
          mountFallback(original.fallback === null ? "" : String(original.fallback));
          touched = !!binding;
          drafts.delete(key);
          saveDrafts();
          updateDraftSummaries();
          clearProposal();
          update(false);
          (binding ? path : name).focus();
        });
        for (const input of [name, path, kind]) input.setAttribute("aria-describedby", issue.id);
        function update(save = true) {
          if (save) touched = true;
          const { value, problem, invalid, field, raw } = read();
          fallbackLabel.hidden = kind.value === "none";
          const changed = !sameBinding(value, original);
          issue.textContent = touched ? problem : "";
          fieldHint.textContent = field ? (field.optional ? "Optional field · Default required" : "Required field · Default optional") : "Select a scalar field from your context module.";
          for (const control of [name, path, kind, fallback]) control.setAttribute("aria-invalid", String(touched && control === invalid));
          review.disabled = !changed || !!problem;
          reset.hidden = !changed && !problem || !touched;
          conflict.hidden = sameBinding(baseline, original);
          if (save) {
            if (changed || problem) drafts.set(key, { original: baseline, value: { ...value, kind: kind.value, raw } });
            else drafts.delete(key);
            saveDrafts();
            updateDraftSummaries();
            clearProposal();
          }
        }
        name.oninput = path.oninput = () => update();
        kind.oninput = () => { mountFallback(fallback.value); update(); };
        const rowActions = actions(review, remove);
        rowActions.prepend(reset);
        if (!binding) item.content.append(labeledControl("Placeholder", name));
        item.content.append(labeledControl("Field", path), fieldHint, labeledControl("Default type", kind), fallbackLabel, conflict, issue, rowActions);
        update(false);
      }
      item.detail.addEventListener("toggle", () => { if (item.detail.open) populate(); });
      if (item.detail.open) populate();
      return item.detail;
    }
    for (const binding of settings.bindings || []) bindings.append(bindingEditor(binding));
    if (contextFields.length) bindings.append(bindingEditor());
    else {
      const hint = document.createElement("p");
      hint.className = "meta";
      hint.textContent = "Import a typed context module to add bindings.";
      bindings.append(hint);
    }
    updateDraftSummaries();
  }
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
    renderDocumentSettings();
  }
  $("writing-document-id").oninput = () => {
    drafts.set("document:id", $("writing-document-id").value);
    saveDrafts();
    $("writing-document-review").disabled = !$("writing-document-id").value.trim();
    clearProposal();
  };
  $("writing-document-review").onclick = () => proposeEdit({ kind: "setDocumentId", id: $("writing-document-id").value.trim() });
  $("writing-project-setup").onclick = () => vscode.postMessage({ command: "dialogueOpenSetup", uri });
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
    stopVoiceAudio();
    cancelPendingVoiceRequests();
    activeLineEditor = undefined;
    activeLineId = undefined;
    lineEventEditors.clear();
    const selectedNotification = vscode.getState()?.dialogueNotificationEditor;
    pendingPortrait = undefined;
    const lines = section()?.lines || [];
    const container = $("writing-lines");
    container.replaceChildren();
    $("writing-empty").hidden = !!lines.length || !!section()?.control;
    renderControlEditor();
    renderEntrySettings();
    $("writing-limit").hidden = !section()?.limited;
    const canAddLine = !!lines.length && !section()?.limited;
    $("writing-new-line").disabled = !canAddLine;
    $("writing-lines-heading").hidden = !lines.length;
    $("writing-line-count").textContent = lines.length + (lines.length === 1 ? " line" : " lines");
    setLineComposerVisible(canAddLine && lineComposerSection === section()?.label);
    $("writing-rename-section").disabled = !section();
    $("writing-duplicate-section").disabled = !section();
    $("writing-remove-section").disabled = !section() || sections.length === 1;
    const outgoing = routes.filter(route => route.section === selected);
    $("writing-routes-section").hidden = !!section()?.control || (!outgoing.length && !lines.length);
    $("writing-routes-title").textContent = lines.length ? "Choices" : "Outgoing flow";
    $("writing-add-choice").hidden = !lines.length || section()?.limited;
    $("writing-route-limit").hidden = !section()?.routeLimited;
    const choices = outgoing.filter(route => route.kind === "choice" && route.id);
    $("writing-choice-count").textContent = choices.length ? choices.length + (choices.length === 1 ? " choice" : " choices") : "";
    $("writing-routes").replaceChildren(...outgoing.map(route => choices.includes(route)
      ? renderChoice(route, choices.filter(choice => choice.line === route.line))
      : routeButton(route, () => openRoute(route))));
    renderChoiceComposer();
    writingOptions($("writing-speaker"), "");
    setOptions($("writing-before"), lines.map((line, index) => ({ value: line.id, label: (index + 1) + ". " + line.text.slice(0, 60) })));
    $("writing-before").value = lines.at(-1)?.id || "";
    const addKey = "new:" + section()?.label;
    $("writing-text").value = drafts.get(addKey)?.text || "";
    $("writing-insert").disabled = !$("writing-text").value.trim();
    if (drafts.has(addKey)) {
      $("writing-speaker").value = drafts.get(addKey).speaker;
      if (lines.some(line => line.id === drafts.get(addKey).before)) $("writing-before").value = drafts.get(addKey).before;
    }
    const newPresentation = { ...(lines.some(line => Object.hasOwn(line.presentation || {}, "voice")) ? { voice: null } : {}), ...(lines.some(line => Object.hasOwn(line.presentation || {}, "timing")) ? { timing: null } : {}), ...drafts.get(addKey)?.presentation };
    newLinePresentation = lines.some(line => line.presentation !== undefined)
      ? createPresentationEditor($("writing-speaker"), newPresentation, saveNewLine)
      : undefined;
    $("writing-new-presentation").replaceChildren(...(newLinePresentation ? [newLinePresentation.element, ...(newLinePresentation.voiceEditor ? [newLinePresentation.voiceEditor.element] : [])] : []));
    $("writing-insert").disabled ||= !!newLinePresentation?.issue();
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
      heading.append(speakerLabel, role);
      const avatar = document.createElement("span");
      avatar.setAttribute("aria-hidden", "true");
      const text = document.createElement("textarea");
      const original = line.authored ?? line.text;
      text.rows = 1;
      text.value = original;
      text.setAttribute("aria-label", "Dialogue line " + (index + 1));
      let draft = drafts.get(line.id);
      const originalPresentation = normalizedPresentation(line.presentation);
      if (draft?.text === original && draft.speaker === (line.speaker || "") &&
          samePresentation({ ...originalPresentation, ...draft.presentation }, originalPresentation)) {
        drafts.delete(line.id);
        saveDrafts();
        draft = undefined;
      }
      if (draft) {
        text.value = draft.text;
        writingOptions(speaker, draft.speaker);
      }
      setWritingIdentity(avatar, speaker.value);
      const presentation = line.presentation !== undefined ? createPresentationEditor(speaker, { ...originalPresentation, ...draft?.presentation }, () => update(), line.id, originalPresentation.voice) : undefined;
      const notifications = createNotificationEditor(line, section().label);
      const changed = () => text.value !== original || speaker.value !== (line.speaker || "") ||
        (presentation && !samePresentation(presentation.value(), originalPresentation));
      const edit = kind => ({ kind, section: section().label, id: line.id });
      const summary = writingButton("", "Edit dialogue line " + (index + 1), () => {
        setEditing(true);
        text.focus();
      });
      summary.className = "writing-line-summary";
      summary.addEventListener("click", event => {
        if (!(event.metaKey || event.ctrlKey || event.shiftKey)) return;
        event.preventDefault(); event.stopImmediatePropagation();
        toggleLineSelection(line.id);
      }, true);
      if (line.fontClass) summary.classList.add(line.fontClass);
      const actions = document.createElement("div");
      actions.className = "writing-row-actions";
      const save = writingButton("Review edit", "Review line " + (index + 1) + " edit", () => proposeEdit({
        ...edit("writeLine"), text: text.value, speaker: speaker.value || null,
        ...(presentation ? { presentation: presentation.value() } : {}),
      }), !changed() || !!presentation?.issue());
      save.className = "writing-save";
      const reset = writingButton("Reset", "Reset line draft", () => {
        draft = undefined;
        row.querySelector(".writing-conflict")?.remove();
        text.value = original;
        speaker.value = line.speaker || "";
        presentation?.reset(originalPresentation);
        update();
        if (formatField === text) scheduleDraftPreview();
      }, !changed());
      reset.className = "writing-reset";
      const duplicate = writingButton("Duplicate", "Duplicate authored line before this line, keeping its metadata", () => proposeEdit(edit("duplicateLine")), changed());
      function refreshLineSummary() {
        if (!changed() && line.richHtml) summary.innerHTML = line.richHtml;
        else summary.textContent = changed() ? text.value : line.text;
        summary.classList.toggle("has-draft", changed());
        summary.setAttribute("aria-label", "Edit dialogue line " + (index + 1) + ": " + (changed() ? text.value : line.text));
        role.textContent = changed() ? "Draft" : [originalPresentation.expression, line.eventCount ? line.eventCount + (line.eventCount === 1 ? " event" : " events") : "", line.end ? "End" : line.choiceCount ? line.choiceCount + (line.choiceCount === 1 ? " choice" : " choices") : ""].filter(Boolean).join(" · ");
        role.title = role.textContent;
      }
      const update = () => {
        if (changed()) drafts.set(line.id, { text: text.value, speaker: speaker.value, original: draft?.original ?? original, originalSpeaker: draft?.originalSpeaker ?? (line.speaker || ""),
          presentation: presentation?.value(), originalPresentation: draft?.originalPresentation ?? originalPresentation });
        else drafts.delete(line.id);
        saveDrafts();
        save.disabled = !changed() || !!presentation?.issue();
        reset.disabled = !changed();
        duplicate.disabled = changed();
        setWritingIdentity(avatar, speaker.value);
        row.classList.toggle("has-draft", changed());
        refreshLineSummary();
        clearProposal();
      };
      function setEditing(open) {
        if (open && activeLineEditor !== setEditing) {
          activeLineEditor?.(false);
          activeLineEditor = setEditing;
          activeLineId = line.id;
        } else if (!open && activeLineEditor === setEditing) {
          activeLineEditor = undefined;
          activeLineId = undefined;
        }
        if (!open && formatField === text) resetFormatSelection();
        text.hidden = actions.hidden = !open;
        if (presentation) {
          presentation.element.hidden = !open;
          if (!open) presentation.element.open = false;
          if (presentation.voiceEditor) {
            presentation.voiceEditor.element.hidden = !open;
            if (!open) {
              presentation.voiceEditor.element.open = false;
              presentation.voiceEditor.stopAudio();
            }
            if (open && presentation.voiceEditor.issue()) presentation.voiceEditor.element.open = true;
          }
          if (open && presentation.issue() && !presentation.voiceEditor?.issue()) presentation.element.open = true;
          if (open) presentation.refresh();
        }
        if (notifications) {
          notifications.element.hidden = !open;
          if (!open) notifications.element.open = false;
        }
        summary.hidden = open;
        row.classList.toggle("is-editing", open);
      }
      text.oninput = () => { setEditing(true); update(); };
      text.onkeydown = event => { if (event.key === "Enter" && !event.isComposing) { event.preventDefault(); if (changed()) save.click(); } };
      speaker.onchange = () => {
        setEditing(true);
        presentation?.refresh();
        update();
      };
      const final = index === lines.length - 1 || section()?.limited;
      const close = writingButton("Close", "Close line editor (keep draft)", () => {
        setEditing(false);
        summary.focus();
      });
      close.className = "writing-close-editor";
      actions.append(save, reset, close);
      const selectLine = writingButton("Select line", "Toggle line " + (index + 1) + " selection", () => toggleLineSelection(line.id));
      selectLine.dataset.selectLine = "";
      const copyLine = writingButton("Copy line", "Copy dialogue line " + (index + 1), () => copyLines(line.id));
      copyLine.dataset.copyLine = "";
      copyLine.title = "Copy authored source, including applied delivery and notifications";
      const pasteLine = writingButton("Paste before…", "Paste lines before line " + (index + 1), () => pasteContent("lines", line.id));
      pasteLine.dataset.pasteLine = "";
      const menuActions = [
        selectLine, copyLine, pasteLine,
        writingButton("Localization…", "Localize dialogue line " + (index + 1), () => openLocalization(line.id)),
        writingButton("Edit line", "Edit line " + (index + 1), () => {
          setEditing(true);
          text.focus();
        }),
        writingButton("Move up", "Move line up", () => proposeEdit({ ...edit("moveLine"), before: lines[index - 1].id }), final || index === 0),
        writingButton("Move down", "Move line down", () => proposeEdit({ ...edit("moveLine"), before: lines[index + 2].id }), final || index >= lines.length - 2),
        duplicate,
        writingButton("Remove…", "Remove line " + (index + 1), () => proposeEdit(edit("removeLine")), final),
      ];
      if (notifications) {
        const openEvent = () => { setEditing(true); notifications.openAdd(); };
        lineEventEditors.set(line.id, openEvent);
        menuActions.unshift(writingButton("Add notification…", "Add notification to line " + (index + 1), openEvent, line.events === null || line.eventCount >= 64));
      }
      if (line.range) menuActions.push(writingButton("Open line source", "Open source for dialogue line " + (index + 1), () => {
        if (fresh) vscode.postMessage({ command: "openLocation", uri, range: line.range });
      }));
      if (index === lines.length - 1 && !section()?.limited && line.choiceCount) {
        menuActions.push(writingButton("End here…", "Remove outgoing choices and end after this line",
          () => proposeEdit({ kind: "endSection", section: section().label })));
      }
      const lineMenu = itemMenu("Actions for dialogue line " + (index + 1), menuActions);
      heading.append(lineMenu);
      row.addEventListener("contextmenu", event => {
        if (event.target.closest("input, textarea, select, .writing-presentation, .writing-notifications, .writing-voice")) return;
        event.preventDefault(); lineMenu.open = true;
        lineMenu.querySelector("summary").focus({preventScroll:true});
      });
      row.classList.toggle("has-draft", changed());
      row.append(avatar, heading, summary, text);
      if (presentation) {
        row.append(presentation.element);
        if (presentation.voiceEditor) row.append(presentation.voiceEditor.element);
      }
      if (notifications) row.append(notifications.element);
      row.append(actions);
      refreshLineSummary();
      setEditing(false);
      if (draft && (draft.original !== original || draft.originalSpeaker !== (line.speaker || "") ||
          (draft.originalPresentation && !samePresentation(draft.originalPresentation, originalPresentation)))) {
        const conflict = document.createElement("small");
        conflict.className = "writing-conflict";
        conflict.textContent = "Source changed while editing. Review your draft or reset it.";
        row.append(conflict);
      }
      container.append(row);
      if (notifications && selectedNotification?.uri === uri && selectedNotification.lineId === line.id) {
        setEditing(true);
        notifications.open();
      }
    }
    updateLineSelection();
  }
  function setLineComposerVisible(visible) {
    $("writing-add").hidden = !visible;
    $("writing-new-line").setAttribute("aria-expanded", String(visible));
    updateComposerLabels();
    if (!visible && formatField === $("writing-text")) resetFormatSelection();
    if (!visible && newLinePresentation?.voiceEditor) {
      newLinePresentation.voiceEditor.element.open = false;
      newLinePresentation.voiceEditor.stopAudio();
    }
  }
  $("writing-new-line").onclick = () => {
    activeLineEditor?.(false);
    choiceComposerSection = undefined;
    $("writing-choice-add").hidden = true;
    $("writing-add-choice").setAttribute("aria-expanded", "false");
    lineComposerSection = section()?.label;
    saveComposer("line", lineComposerSection);
    setLineComposerVisible(true);
    $("writing-add").scrollIntoView({ block: "nearest" });
    $("writing-text").focus();
  };
  const stepMenu = $("writing-step-menu");
  const stepSearch = $("writing-step-search");
  function positionStepMenu() {
    if (!stepMenu.open) return;
    const trigger = stepMenu.querySelector("summary").getBoundingClientRect();
    const toolbar = $("writing-section-actions").getBoundingClientRect();
    const popover = stepMenu.querySelector(".writing-step-popover");
    if (toolbar.bottom <= 0 || toolbar.top >= window.innerHeight || toolbar.width < 16) {
      stepMenu.open = false;
      return;
    }
    const below = window.innerHeight - toolbar.bottom - 8;
    const above = toolbar.top - 8;
    const placeAbove = below < 420 && above > below;
    const width = Math.min(390, toolbar.width - 16, window.innerWidth - 16);
    const left = Math.max(8, Math.min(trigger.left, window.innerWidth - width - 8));
    popover.style.width = width + "px";
    popover.style.left = left + "px";
    popover.style.top = placeAbove ? "auto" : toolbar.bottom + "px";
    popover.style.bottom = placeAbove ? window.innerHeight - toolbar.top + "px" : "auto";
    popover.style.maxHeight = Math.max(100, Math.min(510, placeAbove ? above : below)) + "px";
  }
  function renderStepMenu() {
    const current = section();
    const lines = current?.lines || [];
    const lineIndex = activeLineId ? lines.findIndex(line => line.id === activeLineId) : lines.length - 1;
    const line = lines[lineIndex];
    const canWrite = lines.length > 0 && !current?.limited;
    const steps = [
      { group: "In this section", name: "Dialogue line", description: "Add a spoken line before an utterance.", disabled: !canWrite || !speakerCandidates.size, unavailable: !canWrite ? "Select a dialogue section." : "Declare a speaker in Characters first.", action() { $("writing-new-line").click(); $("writing-speaker").focus(); } },
      { group: "In this section", name: "Narration", description: "Add a line without a speaker.", disabled: !canWrite, unavailable: "Select a dialogue section.", action() { $("writing-new-line").click(); $("writing-speaker").value = ""; saveNewLine(); } },
      { group: "In this section", name: "Choice", description: "Add a reply and choose its destination.", disabled: $("writing-add-choice").disabled || $("writing-add-choice").hidden, unavailable: "Select a dialogue section with room for choices.", action: () => openChoiceComposer() },
      { group: "In this section", name: "Notification", description: line ? "Attach a timed event to line " + (lineIndex + 1) + "." : "Attach a timed event to an utterance.", disabled: !line || !lineEventEditors.has(line.id) || line.events === null || line.eventCount >= 64, unavailable: "Select an authored line with room for another event.", action: () => lineEventEditors.get(line?.id)?.() },
      { group: "New section", name: "Dialogue section", description: "Create a section with an opening line and ending.", action: () => openSectionComposer("dialogue") },
      { group: "New section", name: "Wait", description: "Wait, then follow a destination.", action: () => openSectionComposer("wait") },
      { group: "New section", name: "Conditional branch", description: "Choose a true or false destination.", disabled: !contracts.hasContext, unavailable: "Import a typed context in Document settings.", action: () => openSectionComposer("branch") },
      { group: "New section", name: "Host action", description: "Wait for a host action's success or failure.", disabled: !contracts.hasActions || !contracts.actions?.length, unavailable: "Assign a document ID and import an action registry.", action: () => openSectionComposer("action") },
    ];
    const query = stepSearch.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const results = $("writing-step-results");
    results.replaceChildren();
    let group;
    for (const step of steps.filter(step => query.every(word => (step.name + " " + step.description).toLowerCase().includes(word)))) {
      if (step.group !== group) {
        group = step.group;
        const heading = document.createElement("div");
        heading.className = "writing-step-group";
        heading.textContent = group;
        results.append(heading);
      }
      const item = writingButton("", "Add " + step.name.toLowerCase(), () => {
        stepMenu.open = false;
        step.action();
      }, !!step.disabled);
      const name = document.createElement("strong");
      name.textContent = step.name;
      const description = document.createElement("small");
      description.textContent = step.disabled ? step.unavailable : step.description;
      item.append(name, description);
      results.append(item);
    }
    $("writing-step-empty").hidden = !!results.childElementCount;
    results.scrollTop = 0;
  }
  stepMenu.addEventListener("toggle", () => {
    if (!stepMenu.open) return;
    stepSearch.value = "";
    renderStepMenu();
    positionStepMenu();
    stepSearch.focus({ preventScroll: true });
  });
  window.addEventListener("resize", positionStepMenu);
  window.addEventListener("scroll", positionStepMenu, { passive: true });
  $("dialogue-panel").addEventListener("scroll", positionStepMenu, { passive: true });
  stepSearch.oninput = renderStepMenu;
  stepMenu.addEventListener("keydown", event => {
    const buttons = [...$("writing-step-results").querySelectorAll("button:not(:disabled)")];
    const index = buttons.indexOf(document.activeElement);
    if (event.key === "Enter" && event.target === stepSearch && buttons.length) {
      event.preventDefault();
      buttons[0].click();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (!buttons.length) return;
      event.preventDefault();
      const next = event.key === "ArrowDown" ? index + 1 : index === -1 ? buttons.length - 1 : index - 1;
      if (next < 0) stepSearch.focus();
      else buttons[Math.min(next, buttons.length - 1)].focus();
    }
  });
  $("writing-line-cancel").onclick = () => {
    drafts.delete("new:" + section()?.label);
    saveDrafts();
    lineComposerSection = undefined;
    saveComposer(undefined, undefined);
    $("writing-text").value = "";
    $("writing-insert").disabled = true;
    writingOptions($("writing-speaker"), "");
    newLinePresentation?.reset();
    if (newLinePresentation) newLinePresentation.element.open = false;
    $("writing-before").value = section()?.lines.at(-1)?.id || "";
    setLineComposerVisible(false);
    clearProposal();
    $("writing-new-line").focus();
  };
  $("writing-entry-open").onclick = () => {
    $("writing-entry-open").closest("details").open = false;
    selectToolTab("document");
    $("graph-document-tab").focus();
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
      saveComposer(undefined, undefined);
      $("writing-choice-add").hidden = true;
      $("writing-add-choice").setAttribute("aria-expanded", "false");
      updateComposerLabels();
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
    saveComposer(undefined, undefined);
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
    if (lineComposerSection !== section()?.label) {
      lineComposerSection = section()?.label;
      saveComposer("line", lineComposerSection);
    }
    setLineComposerVisible(true);
    $("writing-insert").disabled = !$("writing-text").value.trim() || !!newLinePresentation?.issue();
    drafts.set("new:" + section()?.label, { text: $("writing-text").value, speaker: $("writing-speaker").value, before: $("writing-before").value, presentation: newLinePresentation?.value() });
    saveDrafts();
    clearProposal();
  }
  for (const id of ["writing-text", "writing-before"]) $(id).oninput = saveNewLine;
  $("writing-speaker").oninput = () => {
    if (newLinePresentation?.issue()) newLinePresentation.element.open = true;
    newLinePresentation?.refresh();
    saveNewLine();
  };
  $("writing-text").onkeydown = event => { if (event.key === "Enter" && !event.isComposing) { event.preventDefault(); $("writing-insert").click(); } };
  $("writing-insert").onclick = () => proposeEdit({ kind: "addLine", section: section().label,
    before: $("writing-before").value, speaker: $("writing-speaker").value || null, text: $("writing-text").value,
    ...(newLinePresentation ? { presentation: newLinePresentation.value() } : {}) });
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
    refreshLayoutControls();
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
    if (activeTab === "document") renderEntrySettings();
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
  function layoutKeys() { return selectedCardKeys.length ? selectedCardKeys : [currentNode()?.data.key].filter(Boolean); }
  function refreshLayoutControls() {
    const keys = layoutKeys();
    const groups = new Set(keys.map(key => rows.get(key)?.group || ""));
    const colors = new Set(keys.map(key => rows.get(key)?.color || ""));
    $("graph-layout-scope").textContent = keys.length > 1 ? keys.length + " selected sections" : "Section layout";
    $("graph-layout-mixed").hidden = groups.size <= 1 && colors.size <= 1;
    $("graph-group").value = groups.size === 1 ? [...groups][0] : "";
    $("graph-group").placeholder = groups.size > 1 ? "Mixed groups" : "Group name";
    const color = colors.size === 1 ? [...colors][0] : "";
    $("graph-color").value = color || "#5489ac";
    $("graph-color-state").textContent = colors.size > 1 ? "Mixed colors" : color ? color : "Default";
    $("graph-save-decoration").textContent = keys.length > 1 ? "Apply to " + keys.length + " sections" : "Apply layout";
    layoutGroupChanged = layoutColorChanged = false;
    $("graph-save-decoration").disabled = true;
    $("graph-clear-color").disabled = !keys.length || (colors.size === 1 && !color);
  }
  $("graph-group").addEventListener("input", () => { layoutGroupChanged = true; $("graph-save-decoration").disabled = !layoutKeys().length; });
  function changeLayoutColor() {
    layoutColorChanged = true;
    $("graph-color-state").textContent = $("graph-color").value;
    $("graph-save-decoration").disabled = !layoutKeys().length;
  }
  $("graph-color").addEventListener("input", changeLayoutColor);
  $("graph-color").addEventListener("change", changeLayoutColor);
  $("graph-clear-color").addEventListener("click", () => {
    const keys = layoutKeys();
    for (const key of keys) patchRow(key, { color: undefined });
    const groupDraft = layoutGroupChanged ? $("graph-group").value : undefined;
    saveLayout();
    refreshLayoutControls();
    if (groupDraft !== undefined) { $("graph-group").value = groupDraft; layoutGroupChanged = true; $("graph-save-decoration").disabled = false; }
  });
  $("graph-save-decoration").addEventListener("click", () => {
    const patch = {};
    if (layoutGroupChanged) patch.group = $("graph-group").value.trim() || undefined;
    if (layoutColorChanged) patch.color = $("graph-color").value;
    for (const key of layoutKeys()) patchRow(key, patch);
    saveLayout();
    refreshLayoutControls();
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
    setEditPanelsInert(true);
    setProposalStatus("Applying source edit…");
    vscode.postMessage({ command: "dialogueGraphApply", uri, proposal });
    updateFormatToolbar();
  });
  $("graph-cancel").addEventListener("click", () => { clearProposal(); restoreProposalFocus(); });
  document.addEventListener("dialogue-preview-freshness", event => {
    if (fresh === event.detail) return;
    fresh = event.detail;
    if (!fresh) {
      resetFormatSelection();
      stopVoiceAudio();
      cancelPendingVoiceRequests();
      library.busy = false;
      library.request++;
      library.error = undefined;
      library.next = 0;
      library.casts = [];
      pending = false;
      clearProposal();
      $("graph-propose").disabled = true;
      $("graph-apply-character-color").disabled = true;
      setProposalStatus("Updating dialogue source…");
    } else {
      setEditPanelsInert(pending);
      $("graph-apply-character-color").disabled = false;
      if (toolsOpen && library.open && activeTab === "character") requestCastPage(true);
      setProposalStatus("");
      updateProposeEnabled();
    }
  });
  window.addEventListener("message", ({ data }) => {
    if (data.type === "dialogueClipboard" && data.uri === uri) {
      clipboardKind = data.kind;
      $("writing-paste-sections").disabled = clipboardKind !== "sections";
      $("writing-paste-quick").hidden = clipboardKind !== "sections";
      $("writing-clipboard-status").textContent = data.error || data.unavailable || (data.count ? data.count + (data.kind === "sections" ? " section" : " line") + (data.count === 1 ? "" : "s") + " available to paste" + (data.kind === "lines" ? " before a line" : "") : "");
      $("writing-clipboard").hidden = !$("writing-clipboard-status").textContent;
      $("writing-clipboard").dataset.error = String(!!data.error);
      if (data.error) setProposalStatus(data.error, "error");
      updateLineSelection();
      return;
    }
    if (data.type === "dialogueVoiceLibrary" && data.uri === uri) {
      const request = pendingVoiceLibrary;
      if (request?.request !== data.request) return;
      pendingVoiceLibrary = undefined;
      if (request.element.isConnected && request.element.open && !request.element.closest("[hidden]")) request.receive(data);
      return;
    }
    if (data.type === "dialogueVoiceRecording" && data.uri === uri) {
      const request = pendingVoiceRecording;
      if (request?.request !== data.request) return;
      pendingVoiceRecording = undefined;
      if (request.element.isConnected && request.element.open && !request.element.closest("[hidden]")) request.receive(data);
      return;
    }
    if (data.type === "dialogueCharacterPortrait" && data.uri === uri) {
      const target = pendingPortrait;
      if (!target || target.request !== data.request || !target.element.isConnected || target.element.closest("[hidden]")) return;
      pendingPortrait = undefined;
      target.status.textContent = data.portraitIssue || "";
      if (target.image.dataset.request !== String(data.request)) return;
      if (typeof data.portraitUri === "string" && /^data:image\/(png|jpeg|webp);base64,/.test(data.portraitUri)) {
        target.image.onerror = () => {
          if (target.image.dataset.request !== String(data.request)) return;
          target.image.hidden = true;
          target.fallback.hidden = false;
          target.status.textContent = "Portrait unavailable";
        };
        target.image.onload = () => {
          if (target.image.dataset.request !== String(data.request)) return;
          target.image.hidden = false;
          target.fallback.hidden = true;
        };
        target.image.src = data.portraitUri;
      }
      return;
    }
    if (data.type === "dialogueDraftPreview" && data.uri === uri) {
      const request = previewPending;
      if (!request || request.request !== data.request || !activeWritingField() ||
          request.field !== formatField || request.text !== formatField.value ||
          request.start !== formatField.selectionStart || request.end !== formatField.selectionEnd) return;
      $("writing-preview-issue").textContent = data.error || "";
      if (!data.error && Array.isArray(data.runs)) {
        previewRuns = data.runs;
        renderDraftRuns(previewRuns, animateNext);
        animateNext = false;
        for (const button of formatButtons) {
          if (button.hasAttribute("aria-pressed")) button.setAttribute("aria-pressed", String(data.activeFormats?.includes(button.dataset.writingFormat) || false));
        }
      }
      return;
    }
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
        field.setRangeText(data.text, data.start, data.end, ["pause", "placeholder"].includes(request.format) ? "end" : "select");
        animateNext = request.format === "style" && ["wave", "shake"].includes(request.value);
        setEffectsOpen(false);
        field.dispatchEvent(new Event("input", { bubbles: true }));
      }
      updateFormatToolbar();
      return;
    }
    if (data.type === "dialogueCastLibrary" && data.uri === uri) {
      if (data.request !== library.request) return;
      library.busy = false;
      if (data.error) {
        library.error = data.error;
      } else {
        const page = data.page;
        if (library.revision !== undefined && library.revision !== page.analysisRevision) {
          requestCastPage(true);
          return;
        }
        library.revision = page.analysisRevision;
        library.casts.push(...page.casts);
        library.total = page.total;
        library.scanned = page.scanned;
        library.next = page.nextOffset;
        library.unavailable += page.unavailable || 0;
      }
      renderCastLibrary();
      return;
    }
    if (data.type === "dialogueColorStatus") {
      $("graph-character-status").textContent = data.error || "Character color applied.";
      $("graph-apply-character-color").disabled = !fresh;
      return;
    }
    if (data.type === "dialogueGraphApplied") {
      const edit = data.edit;
      if (["setContractModule", "setCastModule", "setLocalSpeaker"].includes(edit?.kind)) {
        if (drafts.delete("header:" + edit.kind + ":" + (edit.contract || edit.alias || edit.id))) saveDrafts();
      }
      if (edit?.kind === "setBinding") {
        const existing = settings?.bindings?.some(binding => binding.name === edit.name);
        if (drafts.delete("header:binding:" + (existing ? edit.name : ""))) saveDrafts();
      }
      if (edit?.kind === "importCast" && drafts.delete("cast:import")) saveDrafts();
      if (edit?.kind === "addLocalSpeaker" && drafts.delete("cast:local")) saveDrafts();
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
      if (["addEvent", "editEvent", "removeEvent", "moveEvent", "duplicateEvent"].includes(edit?.kind)) {
        if (drafts.delete("notifications:" + edit.id)) saveDrafts();
      }
      if (edit?.kind === "addLine") {
        const key = "new:" + edit.section;
        const draft = drafts.get(key);
        if (draft?.text === edit.text && draft.speaker === (edit.speaker || "") && draft.before === edit.before &&
            samePresentation(draft.presentation, edit.presentation)) {
          drafts.delete(key);
          saveDrafts();
          if (section()?.label === edit.section) {
            lineComposerSection = undefined;
            saveComposer(undefined, undefined);
            $("writing-text").value = "";
            $("writing-insert").disabled = true;
            setLineComposerVisible(false);
          }
        }
      }
      if (edit?.kind === "removeLine") {
        const removed = drafts.delete(edit.id);
        if (drafts.delete("notifications:" + edit.id) || removed) saveDrafts();
      }
      if (edit?.kind === "addChoice" || edit?.kind === "addConnectedChoice") {
        const key = "choice-new:" + edit.section;
        const draft = drafts.get(key);
        const matches = edit.kind === "addChoice" ? draft?.target === edit.target :
          draft?.target === "" && draft.label.trim() === edit.label && draft.sectionText === edit.sectionText;
        if (draft?.text === edit.text && matches) {
          drafts.delete(key);
          saveDrafts();
          choiceComposerSection = undefined;
          saveComposer(undefined, undefined);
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
    setEditPanelsInert(!fresh);
    updateProposeEnabled();
    if (discardResponse) {
      discardResponse = false;
      setProposalStatus("Selection changed. Review the edit again.");
      return;
    }
    setProposalStatus(data.error || (data.reviewCount ? "Review the source change. Translation review will retain its previous source." : "Review the source change, then apply it."), data.error ? "error" : "");
    if (!data.id || !fresh) {
      restoreProposalFocus();
      return;
    }
    proposal = data.id;
    $("graph-before").textContent = data.before;
    $("graph-after").textContent = data.after;
    $("graph-proposal").hidden = false;
    $("graph-apply").disabled = false;
    $("graph-proposal").scrollIntoView({ block: "nearest" });
    $("graph-apply").focus({ preventScroll: true });
  });
  initialized = true;
  // The host can replace the webview before the old view processes the
  // applied-edit message. Finish the matching section draft before the
  // reader restores its selection in the newly rendered document.
  if (appliedSection && drafts.get("section:new")?.label?.trim() === appliedSection &&
      sections.some(entry => entry.label === appliedSection)) {
    drafts.delete("section:new");
    saveDrafts();
    creatingSection = false;
    vscode.setState({ ...vscode.getState(), dialoguePendingSection: { uri, label: appliedSection } });
  }
  renderCastManager();
  select(0);
  return {
    select,
    selectCards(keys) {
      if (keys.length === selectedCardKeys.length && keys.every(key => selectedCardKeys.includes(key))) return;
      selectedCardKeys = keys;
      refreshLayoutControls();
    },
    copySections(labels) { copyContent("sections", labels); },
    pasteSections() { pasteContent("sections"); },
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
    moveCards(positions) {
      for (const { key, x, y } of positions) patchRow(key, { x, y });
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
