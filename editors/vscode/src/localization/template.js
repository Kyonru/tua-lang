"use strict";

function localizationHtml(webview, nonce) {
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Tua Localization</title>
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'nonce-${nonce}'; script-src 'nonce-${nonce}';">
<style nonce="${nonce}">
:root { color-scheme: light dark; --rule: var(--vscode-panel-border); --muted: var(--vscode-descriptionForeground); --surface: var(--vscode-editor-background); --hover: var(--vscode-list-hoverBackground); }
* { box-sizing: border-box; }
[hidden] { display: none !important; }
body { margin: 0; color: var(--vscode-foreground); background: var(--surface); font: var(--vscode-font-size) var(--vscode-font-family); line-height: 1.5; }
header { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; padding: 16px 18px 12px; border-bottom: 1px solid var(--rule); }
h1 { font-size: 19px; letter-spacing: -.02em; margin: 0; font-weight: 650; }
h2 { font-size: 15px; margin: 0; overflow-wrap: anywhere; }
h3 { font-size: 12px; margin: 0 0 5px; }
p { margin: 5px 0; }
.actions, .tools { display: flex; align-items: center; gap: 7px; flex-wrap: wrap; }
.tools { padding: 10px 18px; border-bottom: 1px solid var(--rule); }
.tools input[type=search] { flex: 1 1 120px; }
#filter { max-width: 150px; }
#filter-locale { max-width: 100px; }
input, select, textarea, button { font: inherit; min-width: 0; color: var(--vscode-input-foreground); padding: 6px 8px; border: 1px solid var(--vscode-input-border, var(--rule)); border-radius: 4px; background: var(--vscode-input-background); }
textarea { width: 100%; min-height: 86px; resize: vertical; font-size: 14px; line-height: 1.6; }
button { cursor: pointer; color: var(--vscode-button-secondaryForeground); background: var(--vscode-button-secondaryBackground); border-color: transparent; }
button:hover:not(:disabled) { background: var(--vscode-button-secondaryHoverBackground); }
button.primary { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
button.primary:hover:not(:disabled) { background: var(--vscode-button-hoverBackground); }
button:disabled { opacity: .5; cursor: default; }
:is(button, input, select, textarea, summary):focus-visible { outline: 2px solid var(--vscode-focusBorder); outline-offset: 2px; }
.small, .meta { color: var(--muted); font-size: 11px; overflow-wrap: anywhere; }
.error { color: var(--vscode-errorForeground); overflow-wrap: anywhere; }
.progress { padding: 12px 18px; display: flex; overflow-x: auto; gap: 20px; border-bottom: 1px solid var(--rule); }
.progress-item { min-width: 126px; display: grid; gap: 4px; flex: 1 1 160px; max-width: 260px; }
.progress-label { display: flex; justify-content: space-between; gap: 10px; font-size: 12px; font-weight: 600; }
progress { width: 100%; height: 5px; accent-color: var(--vscode-testing-iconPassed, var(--vscode-progressBar-background)); }
.filter-label { display: flex; align-items: center; gap: 5px; font-size: 12px; }
.filter-label input { accent-color: var(--vscode-button-background); }
.notice { padding: 8px 18px; font-size: 12px; border-bottom: 1px solid var(--rule); }
.layout { display: grid; grid-template-columns: minmax(200px, .75fr) minmax(260px, 1fr); min-height: 0; align-items: start; }
.layout > section { min-width: 0; }
.coverage { padding: 0 0 12px; }
.table-wrap { overflow: auto; max-height: calc(100vh - 220px); }
table { border-collapse: collapse; width: 100%; }
th, td { padding: 8px 10px; text-align: left; border-bottom: 1px solid var(--rule); }
th { position: sticky; top: 0; background: var(--vscode-editorWidget-background, var(--surface)); z-index: 1; font-size: 11px; color: var(--muted); font-weight: 600; white-space: nowrap; }
td:first-child { min-width: 132px; max-width: 245px; }
td button { width: 100%; text-align: left; border: 0; background: transparent; padding: 0; color: inherit; overflow-wrap: anywhere; }
td button:hover:not(:disabled) { background: transparent; text-decoration: underline; }
.key { font-weight: 600; font-size: 12px; }
.source-excerpt { margin-top: 3px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--muted); font-size: 11px; }
tr:hover { background: var(--hover); }
tr[aria-selected="true"] { background: var(--vscode-list-inactiveSelectionBackground); color: var(--vscode-list-inactiveSelectionForeground, var(--vscode-foreground)); }
.status { font-size: 11px; white-space: nowrap; }
.status[data-state="translated"] { color: var(--vscode-testing-iconPassed); }
.status[data-state="missing"] { color: var(--vscode-errorForeground); }
.status[data-state="fallback"], .status[data-state="dynamic"] { color: var(--vscode-editorWarning-foreground); }
.detail { border-left: 1px solid var(--rule); min-height: 100%; padding: 18px; max-height: calc(100vh - 194px); overflow-y: auto; }
.layout.coverage-hidden { grid-template-columns: minmax(0, 1fr); }
.layout.coverage-hidden .coverage { display: none; }
.review-notice { padding: 8px 10px; border: 1px solid var(--vscode-editorWarning-foreground); border-radius: 4px; color: var(--vscode-editorWarning-foreground); }
.layout.coverage-hidden .detail { border-left: 0; max-width: 840px; width: 100%; margin: 0 auto; }
.detail-heading { display: flex; align-items: center; gap: 10px; justify-content: space-between; margin-bottom: 12px; flex-wrap: wrap; }
.detail-heading select { max-width: 132px; }
.source-caption { font-size: 11px; font-weight: 600; color: var(--muted); margin: 2px 0 5px; }
.source-text { font-family: Georgia, Cambria, serif; font-size: 16px; line-height: 1.65; white-space: pre-wrap; overflow-wrap: anywhere; margin: 0 0 8px; }
.section-rule { border-top: 1px solid var(--rule); padding-top: 14px; margin-top: 14px; }
.locale { display: grid; gap: 7px; }
.locale h3 { margin: 0; }
.sample { white-space: pre-wrap; overflow-wrap: anywhere; font-family: Georgia, Cambria, serif; font-size: 15px; line-height: 1.6; }
.field { display: grid; gap: 5px; }
.field label { font-size: 11px; font-weight: 600; color: var(--muted); }
.text-action { padding: 3px 0; background: transparent; color: var(--vscode-textLink-foreground); justify-self: start; }
.text-action:hover:not(:disabled) { background: transparent; text-decoration: underline; }
.preview-controls { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; margin: 12px 0 6px; }
.preview-controls input { width: 100px; }
.preview-controls .count-input { width: 64px; }
.pager { display: flex; align-items: center; gap: 8px; justify-content: center; padding: 12px 10px 0; }
@media (max-width: 560px) { .layout { grid-template-columns: minmax(0,1fr); } .table-wrap { max-height: 23vh; } .detail { border-left: 0; border-top: 1px solid var(--rule); padding: 14px; max-height: none; overflow: visible; } .tools, header, .progress { padding-inline: 12px; } }
</style></head><body>
<header><div><h1>Localization</h1><span id="summary" class="small" aria-live="polite">Loading catalogs…</span></div><div class="actions"><button id="import" type="button">Import</button><button id="export" type="button">Export…</button><button id="refresh" type="button">Refresh</button></div></header>
<div id="progress" class="progress" hidden aria-label="Translation progress"></div>
<div class="tools"><input id="search" type="search" aria-label="Find translation key" placeholder="Find translation key"><select id="filter" aria-label="Translation status"><option value="all">All statuses</option><option value="missing">Missing translations</option><option value="changed">Source changed</option></select><select id="filter-locale" aria-label="Filter locale"><option value="">All locales</option></select><label class="filter-label"><input id="dialogue-only" type="checkbox"> Dialogue only</label><button id="toggle-coverage" type="button" aria-expanded="true" aria-controls="coverage-list">Hide keys</button></div>
<div id="notice" class="notice small" role="status" hidden></div>
<div class="layout" id="layout"><section class="coverage" id="coverage-list" aria-label="Translation coverage"><div class="table-wrap"><table id="table"><thead></thead><tbody></tbody></table></div><div class="pager"><button id="previous" type="button">Previous</button><span id="range" class="small"></span><button id="next" type="button">Next</button></div></section>
<section class="detail" aria-label="Selected translation"><div class="detail-heading"><h2 id="selected">Choose a key</h2><select id="current-locale" aria-label="Current language"></select></div><div id="details" class="small">Select a row to compare source and translated text.</div><details id="preview-panel" class="section-rule"><summary>Preview with sample arguments</summary><div class="preview-controls"><label>Text <input id="sample" aria-label="Sample placeholder value" value="Ada"></label><label>Count <input id="count" class="count-input" type="number" aria-label="Sample count" value="2"></label></div><div id="sample-preview" class="sample"></div><p class="small">Sample substitutions. The player chooses actual plural categories.</p></details></section></div>
<script nonce="${nonce}">const vscode = acquireVsCodeApi(); (${initializeLocalization.toString()})(vscode);</script></body></html>`;
}

function initializeLocalization(vscode) {
  let page, selected, selectedRoot, timer, locale;
  let focusedReview = false;
  const drafts = new Map();
  const pending = new Map();
  let serial = 0;
  const $ = id => document.getElementById(id);
  function element(tag, text, className) { const node = document.createElement(tag); if (text != null) node.textContent = text; if (className) node.className = className; return node; }
  function setStatus(text) { $("summary").textContent = text; }
  function button(label, action, className) { const control = element("button", label, className); control.type = "button"; control.addEventListener("click", action); return control; }
  function sourceButton(label, source) { return button(label, () => vscode.postMessage({ command: "openLocation", uri: source.uri, range: source.range }), "text-action"); }
  const identity = (key, lang, root = page?.root) => JSON.stringify([root, key, lang]);
  const sameValue = (left, right) => left === right || (left && right && typeof left === "object" && typeof right === "object" &&
    Object.keys(left).length === Object.keys(right).length && Object.entries(left).every(([key, value]) => right[key] === value));
  function sample(text) { return String(text).replace(/%%|%\{([^}]+)\}/g, (match, name) => match === "%%" ? "%" : name === "count" ? $("count").value : $("sample").value); }
  function samplePreview(value) {
    const preview = $("sample-preview");
    preview.replaceChildren();
    if (typeof value === "string") preview.append(element("p", sample(value)));
    else if (value) for (const [form, text] of Object.entries(value)) preview.append(element("p", form + ": " + sample(text)));
  }
  function select(key, targetLocale = locale) {
    const target = page.locales.includes(targetLocale) ? targetLocale : page.locales[0];
    const active = document.activeElement;
    const selection = selected === key && selectedRoot === page.root && locale === target && active?.tagName === "TEXTAREA"
      ? { label: active.getAttribute("aria-label"), start: active.selectionStart, end: active.selectionEnd, direction: active.selectionDirection }
      : undefined;
    selected = key;
    selectedRoot = page.root;
    $("selected").textContent = key;
    const row = page.rows.find(item => item.key === key);
    const detail = $("details");
    detail.replaceChildren();
    if (!row) return;
    locale = target;
    $("current-locale").value = locale || "";
    if (row.source) {
      detail.append(element("div", "Dialogue source", "source-caption"), element("p", row.source.preview, "source-text"));
      if (row.dialogue) detail.append(element("p", [row.dialogue.kind, row.dialogue.speaker, row.dialogue.section, row.dialogue.documentId].filter(Boolean).join(" · "), "meta"));
      if (row.sourceChanged) detail.append(element("p", "Source changed. Compare the translation with the authored text, then save to mark it reviewed.", "review-notice"));
      detail.append(sourceButton("Open dialogue source", row.source));
    }
    const cell = row.cells.find(item => item.locale === locale);
    if (cell) {
      const block = element("div", null, "locale section-rule");
      const heading = element("h3", cell.locale + " · " + cell.status); block.append(heading);
      if (cell.resolvedLocale && cell.resolvedLocale !== cell.locale) block.append(element("p", "Fallback from " + cell.resolvedLocale, "meta"));
      if (cell.placeholders?.length) block.append(element("p", "Arguments: " + cell.placeholders.join(", "), "meta"));
      if (cell.editable) {
        const draftId = identity(key, locale);
        const initial = cell.exact ?? (cell.forms?.length ? Object.fromEntries(cell.forms) : cell.preview ?? row.source?.preview ?? "");
        const draft = drafts.get(draftId) || { key, locale, expectedSource: row.source?.preview ?? null, expected: cell.exact ?? null, value: initial };
        const remember = value => { draft.value = value; drafts.set(draftId, draft); samplePreview(value); };
        const inFlight = pending.has(draftId);
        const conflict = drafts.has(draftId) && (!sameValue(draft.expected, cell.exact ?? null) || draft.expectedSource !== (row.source?.preview ?? null));
        if (conflict && !inFlight) block.append(element("p", "Catalog or source changed. Reset the draft before editing the new version.", "error"));
        const renderField = (label, value, update) => {
          const wrap = element("div", null, "field");
          const caption = element("label", label);
          const input = element("textarea"); input.value = value; input.rows = 4; input.setAttribute("aria-label", label); input.addEventListener("input", () => update(input.value));
          wrap.append(caption, input); block.append(wrap);
        };
        if (typeof draft.value === "string") {
          renderField("Translation", draft.value, remember);
          if (draft.expected === null && row.source?.placeholders?.includes("count")) block.append(button("Use plural forms", () => { remember({ other: draft.value }); select(key, locale); }));
        } else {
          for (const [form, text] of Object.entries(draft.value)) renderField(form, text, value => remember({ ...draft.value, [form]: value }));
          const categories = ["zero", "one", "two", "few", "many", "other"].filter(form => !Object.hasOwn(draft.value, form));
          if (categories.length) {
            const add = element("select"); add.setAttribute("aria-label", "Add plural form");
            const placeholder = element("option", "Add plural form…"); placeholder.value = ""; add.append(placeholder);
            for (const category of categories) { const option = element("option", category); option.value = category; add.append(option); }
            add.addEventListener("change", () => { if (add.value) { remember({ ...draft.value, [add.value]: draft.value.other || row.source?.preview || "" }); select(key, locale); } }); block.append(add);
          }
        }
        const actions = element("div", null, "actions");
        const save = button(inFlight ? "Saving…" : "Save translation", () => {
          if (pending.has(draftId) || conflict) return;
          const operation = ++serial;
          const change = { ...draft, value: typeof draft.value === "string" ? draft.value : { ...draft.value } };
          drafts.set(draftId, draft);
          pending.set(draftId, { operation, change });
          save.disabled = true;
          save.textContent = "Saving…";
          reset.disabled = true;
          vscode.postMessage({ type: "save", root: page.root, operation, change });
        }, "primary");
        const reset = button("Reset draft", () => { drafts.delete(draftId); select(key, locale); });
        save.disabled = inFlight || conflict;
        reset.disabled = inFlight;
        actions.append(save, reset);
        block.append(actions);
        samplePreview(draft.value);
      } else {
        if (cell.preview != null) block.append(element("p", cell.preview, "sample"));
        for (const [form, value] of cell.forms || []) block.append(element("p", form + ": " + value, "sample"));
        if (cell.status === "dynamic") block.append(element("p", "Calculated by Lua at game runtime. Open the catalog to edit its source.", "meta"));
        samplePreview(cell.preview ?? Object.fromEntries(cell.forms || []));
      }
      if (cell.uri) block.append(sourceButton(cell.resolvedLocale && cell.resolvedLocale !== cell.locale ? "Open fallback entry" : "Open catalog entry", cell));
      detail.append(block);
    }
    if (row.dialogue?.voice?.cue && locale) {
      const voice = element("div", null, "section-rule");
      voice.append(element("h3", "Voice asset"), element("p", row.dialogue.voice.cue, "meta"));
      const association = page.associations?.[key]?.[locale];
      voice.append(element("p", association?.cue === row.dialogue.voice.cue ? association.path : "No asset associated for " + locale, "small"));
      const voiceActions = element("div", null, "actions");
      voiceActions.append(button("Associate audio…", () => vscode.postMessage({ type: "associate", root: page.root, id: key, locale })));
      if (association) voiceActions.append(button("Clear association", () => vscode.postMessage({ type: "associate", root: page.root, id: key, locale, remove: true })));
      voice.append(voiceActions);
      detail.append(voice);
    }
    if (selection) {
      const field = [...detail.querySelectorAll("textarea")].find(input => input.getAttribute("aria-label") === selection.label);
      if (field) {
        field.focus();
        field.setSelectionRange(selection.start, selection.end, selection.direction);
      }
    }
    for (const tr of $("table").tBodies[0].rows) tr.setAttribute("aria-selected", tr.dataset.key === key);
  }
  function options(select, values, all) {
    const children = [];
    if (all) { const option = element("option", "All locales"); option.value = ""; children.push(option); }
    for (const value of values) { const option = element("option", value); option.value = value; children.push(option); }
    select.replaceChildren(...children);
  }
  function setCoverageVisible(visible) {
    $("layout").classList.toggle("coverage-hidden", !visible);
    $("toggle-coverage").setAttribute("aria-expanded", String(visible));
    $("toggle-coverage").textContent = visible ? "Hide keys" : "Show keys";
    $("progress").hidden = focusedReview || !page?.progress?.length;
  }
  function exitFocusedReview() {
    if (!focusedReview) return;
    focusedReview = false;
    setCoverageVisible(true);
  }
  function render(data, focus) {
    page = data;
    if (focus) {
      $("search").value = focus.key;
      $("filter").value = "all";
      $("dialogue-only").checked = true;
      selected = focus.key;
      locale = focus.locale || locale;
      focusedReview = data.rows.some(row => row.key === focus.key);
      setCoverageVisible(!focusedReview);
    }
    if (!data.enabled) { setStatus("Enable [i18n] in tua.toml to inspect catalogs."); $("table").replaceChildren(); $("details").textContent = "Localization is disabled for this project. Dialogue graph and source recording exports are still available."; $("progress").hidden = true; return; }
    if (data.associationError) notify(data.associationError, true);
    setStatus(data.total + (data.total === 1 ? " key · " : " keys · ") + data.locales.length + (data.locales.length === 1 ? " locale" : " locales"));
    const selectedFilter = focus ? focus.locale : $("filter-locale").value;
    options($("filter-locale"), data.locales, true); $("filter-locale").value = data.locales.includes(selectedFilter) ? selectedFilter : "";
    options($("current-locale"), data.locales, false);
    $("progress").replaceChildren(...(data.progress || []).map(progress => {
      const item = element("div", null, "progress-item"), label = element("div", null, "progress-label");
      label.append(element("span", progress.locale), element("span", `${progress.translated}/${progress.total}`, "meta"));
      const bar = element("progress"); bar.max = Math.max(1, progress.total); bar.value = progress.translated; bar.setAttribute("aria-label", progress.locale + " exact translations");
      item.append(label, bar); if (progress.dynamic) item.append(element("span", `${progress.dynamic} dynamic`, "meta")); return item;
    }));
    $("progress").hidden = focusedReview || !data.progress?.length;
    const head = $("table").tHead || $("table").createTHead(); head.replaceChildren();
    const headings = element("tr"); headings.append(element("th", "Key / source"));
    const visibleLocales = data.locales.includes(selectedFilter) ? [selectedFilter] : data.locales;
    for (const lang of visibleLocales) headings.append(element("th", lang)); head.append(headings);
    const body = $("table").tBodies[0] || $("table").createTBody(); body.replaceChildren();
    for (const row of data.rows) {
      const tr = element("tr"); tr.dataset.key = row.key; tr.setAttribute("aria-selected", row.key === selected);
      const keyCell = element("td"); const keyButton = button(row.key, () => select(row.key), "key"); keyCell.append(keyButton);
      if (row.source?.preview) keyCell.append(element("div", row.source.preview, "source-excerpt"));
      if (row.sourceChanged) keyCell.append(element("div", "Source changed", "error small")); tr.append(keyCell);
      for (const cell of row.cells.filter(cell => visibleLocales.includes(cell.locale))) { const td = element("td"); const state = button(cell.status, () => select(row.key, cell.locale), "status"); state.dataset.state = cell.status; td.append(state); tr.append(td); }
      body.append(tr);
    }
    $("range").textContent = data.total ? (data.offset + 1) + "–" + (data.offset + data.rows.length) + " of " + data.total : "No keys";
    $("previous").disabled = data.offset <= 0; $("next").disabled = data.offset + data.rows.length >= data.total;
    if (selected && data.rows.some(row => row.key === selected)) select(selected);
    else if (data.rows.length) select(data.rows[0].key);
    else { $("selected").textContent = "No matching key"; $("details").textContent = "Change the search or filters."; samplePreview(null); }
  }
  function notify(message, error) { $("notice").hidden = false; $("notice").textContent = message; $("notice").className = "notice " + (error ? "error" : "small"); if (error) setStatus(message); }
  async function rasterize(message) {
    try {
      const image = new Image(); image.src = "data:image/svg+xml;base64," + message.svg; await image.decode();
      if (image.naturalWidth > 8192 || image.naturalHeight > 8192 || image.naturalWidth * image.naturalHeight > 32 * 1024 * 1024) throw new Error("Graph is too large for PNG. Export SVG or select one file.");
      const canvas = document.createElement("canvas"); canvas.width = image.naturalWidth; canvas.height = image.naturalHeight;
      canvas.getContext("2d").drawImage(image, 0, 0);
      vscode.postMessage({ type: "rasterized", id: message.id, data: canvas.toDataURL("image/png").split(",")[1] });
    } catch (error) { vscode.postMessage({ type: "rasterized", id: message.id, error: String(error.message || error) }); }
  }
  window.addEventListener("message", event => {
    const message = event.data;
    if (message?.type === "page") {
      render(message.page, message.focus);
      if (message.focus) vscode.postMessage({ type: "focused", key: message.focus.key });
    }
    else if (message?.type === "error" || message?.type === "notice") notify(message.message, message.type === "error");
    else if (message?.type === "saved" || message?.type === "saveFailed") {
      const draftId = identity(message.key, message.locale, message.root);
      const operation = pending.get(draftId);
      if (operation?.operation !== message.operation) return;
      pending.delete(draftId);
      if (message.type === "saved") {
        const draft = drafts.get(draftId);
        if (draft && sameValue(draft.value, operation.change.value)) drafts.delete(draftId);
        else if (draft) draft.expected = operation.change.value;
        // The server has applied this exact value. A refresh will supply the
        // new source ranges and coverage, but the draft can now be edited.
        if (page?.root === message.root) {
          const cell = page.rows.find(row => row.key === message.key)?.cells.find(cell => cell.locale === message.locale);
          if (cell) cell.exact = operation.change.value;
        }
      }
      if (page?.root === message.root && selected === message.key && locale === message.locale) select(selected);
    }
    else if (message?.type === "rasterize") void rasterize(message);
  });
  $("toggle-coverage").addEventListener("click", () => {
    const visible = $("layout").classList.contains("coverage-hidden");
    if (visible) focusedReview = false;
    setCoverageVisible(visible);
  });
  $("refresh").addEventListener("click", () => vscode.postMessage({ type: "refresh" }));
  $("export").addEventListener("click", () => vscode.postMessage({ type: "export" }));
  $("import").addEventListener("click", () => vscode.postMessage({ type: "import", root: page?.root }));
  $("search").addEventListener("input", event => { exitFocusedReview(); clearTimeout(timer); const value = event.target.value; timer = setTimeout(() => vscode.postMessage({ type: 'search', value }), 180); });
  const applyFilter = () => {
    exitFocusedReview();
    vscode.postMessage({ type: "filter", filter: $("filter").value, locale: $("filter-locale").value, dialogueOnly: $("dialogue-only").checked });
  };
  for (const id of ["filter", "filter-locale", "dialogue-only"]) $(id).addEventListener("change", applyFilter);
  $("current-locale").addEventListener("change", () => { if (page && selected) select(selected, $("current-locale").value); });
  $("previous").addEventListener("click", () => vscode.postMessage({ type: "page", offset: Math.max(0, page.offset - 100) }));
  $("next").addEventListener("click", () => vscode.postMessage({ type: "page", offset: page.offset + 100 }));
  for (const id of ["sample", "count"]) $(id).addEventListener("input", () => { if (selected && page) select(selected); });
  vscode.postMessage({ type: "ready" });
}

module.exports = { localizationHtml };
