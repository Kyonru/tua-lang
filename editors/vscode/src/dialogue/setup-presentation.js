"use strict";

const { webviewDocument } = require("../shared/webview");

const STYLES = `
:root {
  color-scheme: light dark;
  --setup-bg: var(--vscode-editor-background);
  --setup-text: var(--vscode-foreground);
  --setup-muted: var(--vscode-descriptionForeground);
  --setup-surface: color-mix(in srgb, var(--setup-bg) 95%, var(--setup-text));
  --setup-raised: color-mix(in srgb, var(--setup-bg) 90%, var(--setup-text));
  --setup-rule: var(--vscode-contrastBorder, var(--vscode-panel-border, color-mix(in srgb, var(--setup-bg) 82%, var(--setup-text))));
  --setup-focus: var(--vscode-focusBorder);
  --setup-accent: var(--vscode-textLink-foreground);
  --setup-selection: var(--vscode-list-activeSelectionBackground, var(--setup-raised));
  --setup-selection-text: var(--vscode-list-activeSelectionForeground, var(--setup-text));
}
* { box-sizing: border-box; }
[hidden] { display: none !important; }
body {
  display: flex; flex-direction: column; height: 100vh; margin: 0; padding: 0; overflow: hidden;
  background: var(--setup-bg); color: var(--setup-text);
  font: var(--vscode-font-size, 13px)/1.5 var(--vscode-font-family, sans-serif);
}
body.vscode-light, body.vscode-high-contrast-light { color-scheme: light; }
body.vscode-dark, body.vscode-high-contrast { color-scheme: dark; }
main { flex: 1; min-height: 0; overflow: auto; }
.frame { max-width: 1100px; padding: 24px 32px 40px; margin: auto; }
h1, h2, h3, p { margin: 0; }
h1 { font-size: 25px; line-height: 1.25; font-weight: 650; letter-spacing: -.025em; }
h2 { font-size: 19px; line-height: 1.3; font-weight: 600; letter-spacing: -.01em; }
h3 { font-size: 14px; font-weight: 600; }
p { max-width: 70ch; color: var(--setup-muted); line-height: 1.55; }
header { padding-bottom: 20px; border-bottom: 1px solid var(--setup-rule); }
.header-row { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px 24px; flex-wrap: wrap; }
.header-title { min-width: 0; flex: 1 1 230px; }
.project-path {
  display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 10px;
  margin-top: 8px; color: var(--setup-muted);
}
.path {
  color: var(--setup-text); min-width: 0; overflow-wrap: anywhere;
  font-family: var(--vscode-editor-font-family, monospace); font-size: 12px;
}
#configInfo { margin-top: 8px; }
.settings { display: grid; grid-template-columns: minmax(155px, 190px) minmax(0, 1fr); gap: 28px; margin-top: 24px; }
nav { display: grid; align-content: start; gap: 4px; position: sticky; top: 16px; align-self: start; }
nav button[role=tab] {
  width: 100%; display: block; padding: 9px 12px; border: 1px solid transparent;
  border-radius: 5px; background: transparent; color: var(--setup-muted); text-align: left;
  font-weight: 500; line-height: 1.4; overflow-wrap: anywhere;
}
nav button[role=tab]:hover:not(:disabled) { color: var(--setup-text); background: var(--setup-surface); }
nav button[aria-selected=true] {
  color: var(--setup-selection-text); background: var(--setup-selection);
  border-color: var(--vscode-contrastActiveBorder, transparent); font-weight: 600;
}
.settings-content { min-width: 0; }
.settings-section { min-width: 0; }
.settings-section + .settings-section { margin-top: 24px; padding-top: 20px; border-top: 1px solid var(--setup-rule); }
.section-heading { display: grid; gap: 6px; margin-bottom: 16px; }
.section-heading.with-action { display: flex; align-items: flex-start; justify-content: space-between; flex-wrap: wrap; gap: 12px; }
.section-heading.with-action > div { display: grid; gap: 6px; flex: 1 1 240px; }
.section-heading.with-action button { flex: 0 0 auto; }
.grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px 18px; align-items: start; }
label { display: grid; gap: 7px; min-width: 0; }
.field-title { display: flex; justify-content: space-between; align-items: baseline; gap: 8px; font-weight: 550; }
.origin { color: var(--setup-muted); font-weight: 400; font-size: 11px; white-space: nowrap; }
label small { color: var(--setup-muted); font-size: 12px; line-height: 1.45; font-weight: 400; max-width: 70ch; }
input, select, button { font: inherit; }
input:not([type=checkbox]), select {
  width: 100%; min-width: 0; min-height: 34px; padding: 6px 10px;
  background: var(--vscode-input-background, var(--setup-surface));
  color: var(--vscode-input-foreground, var(--setup-text));
  border: 1px solid var(--vscode-input-border, var(--setup-rule)); border-radius: 5px;
  caret-color: var(--setup-text);
}
input:not([type=checkbox]) { font-family: var(--vscode-editor-font-family, monospace); }
input::placeholder { color: var(--setup-muted); font-style: italic; opacity: 1; }
input:not([type=checkbox]):hover:not(:disabled), select:hover:not(:disabled) { border-color: var(--setup-muted); }
select { cursor: pointer; }
input[type=checkbox] { width: 16px; height: 16px; flex: 0 0 16px; margin: 0; accent-color: var(--vscode-button-background); }
.check {
  display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin: 16px 0;
  min-height: 28px; cursor: pointer;
}
.check .field-title { flex: 1; justify-content: flex-start; align-items: baseline; }
button {
  display: inline-flex; align-items: center; justify-content: center; gap: 6px;
  min-height: 32px; min-width: 0; padding: 6px 12px; border-radius: 5px;
  border: 1px solid var(--vscode-button-border, transparent);
  color: var(--vscode-button-foreground); background: var(--vscode-button-background);
  font-weight: 550; cursor: pointer; text-align: center;
}
button:hover:not(:disabled) { background: var(--vscode-button-hoverBackground); }
button.secondary {
  color: var(--setup-text); background: var(--setup-surface);
  border-color: var(--vscode-button-border, var(--setup-rule));
}
button.secondary:hover:not(:disabled) { background: var(--setup-raised); border-color: var(--setup-focus); }
button.tertiary {
  color: var(--setup-accent); background: transparent; border-color: transparent;
  padding-inline: 7px;
}
button.tertiary:hover:not(:disabled) { background: var(--setup-surface); color: var(--vscode-textLink-activeForeground, var(--setup-accent)); }
button:disabled, input:disabled, select:disabled { color: var(--vscode-disabledForeground, var(--setup-muted)); cursor: default; }
button:disabled { opacity: .65; }
button:focus-visible, input:focus-visible, select:focus-visible, summary:focus-visible, [role=tabpanel]:focus-visible {
  outline: 2px solid var(--setup-focus); outline-offset: 2px;
}
.actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.header-actions { align-self: center; }
.section-actions { margin-top: 16px; }
.note { margin-top: 14px; }
.catalog-heading { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; margin-top: 24px; }
.catalog-list { margin: 10px 0 0; }
.catalog {
  display: grid; grid-template-columns: minmax(72px, 1fr) minmax(110px, 2.3fr) auto;
  align-items: end; gap: 10px; padding: 10px 0; border-bottom: 1px solid var(--setup-rule);
}
.catalog button { min-height: 34px; }
.catalog-empty { margin-top: 12px; padding: 14px; border: 1px dashed var(--setup-rule); border-radius: 6px; }
.companion {
  background: var(--setup-surface); border: 1px solid var(--setup-rule); border-radius: 10px;
  padding: 16px; display: grid; gap: 12px;
}
.companion-heading { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 8px; }
.companion h3 { font-size: 15px; }
#spellState { font-size: 12px; color: var(--setup-muted); }
#spellState[data-installed=true] { color: var(--vscode-testing-iconPassed, var(--setup-text)); }
.spelling-language { margin-top: 24px; }
.spelling-language h3 { margin-bottom: 12px; }
#proposal { margin-top: 24px; border: 1px solid var(--setup-rule); border-radius: 8px; overflow: hidden; }
summary { color: var(--setup-text); background: var(--setup-surface); cursor: pointer; padding: 10px 14px; font-weight: 550; }
pre {
  margin: 0; padding: 14px; white-space: pre-wrap; overflow-wrap: anywhere; max-height: 340px; overflow: auto;
  background: var(--vscode-textCodeBlock-background, var(--setup-bg));
  font: 12px/1.6 var(--vscode-editor-font-family, monospace);
}
.empty { margin-top: 24px; padding: 24px 0; }
.empty h2 { margin-bottom: 8px; }
footer { flex: 0 0 auto; border-top: 1px solid var(--setup-rule); background: var(--setup-surface); }
.footer-inner {
  display: flex; justify-content: space-between; align-items: center; flex-wrap: wrap; gap: 8px 24px;
  max-width: 1100px; margin: auto; padding: 12px 32px;
}
.footer-status { flex: 1 1 220px; min-width: 0; }
#status { color: var(--setup-muted); white-space: pre-wrap; overflow-wrap: anywhere; font-size: 12px; }
#status.error { color: var(--vscode-errorForeground); }
#draftState { font-weight: 550; margin-bottom: 3px; }
#draftState[data-changed=true] { color: var(--setup-accent); }
::selection { background: var(--vscode-editor-selectionBackground); color: var(--setup-text); }
@media (max-width: 720px) {
  .frame { padding: 20px 22px 32px; }
  .settings { grid-template-columns: minmax(0, 1fr); gap: 20px; margin-top: 14px; }
  nav { grid-template-columns: repeat(2, minmax(0, 1fr)); position: sticky; top: 0; z-index: 1; background: var(--setup-bg); padding: 4px 0 8px; border-bottom: 1px solid var(--setup-rule); }
  nav button[role=tab] { padding: 8px 10px; }
  .footer-inner { padding: 12px 22px; }
}
@media (max-width: 480px) {
  .frame { padding: 16px 16px 24px; }
  .grid { grid-template-columns: 1fr; gap: 14px; }
  .catalog { grid-template-columns: minmax(0, 1fr) auto; align-items: end; }
  .catalog label:first-child { grid-column: 1 / -1; }
  .footer-inner { padding: 10px 16px; gap: 8px; }
  .footer-inner .actions { width: 100%; }
  .footer-inner .actions button { flex: 1 1 auto; }
}
`;

const title = label => `<span class="field-title">${label}<span class="origin" hidden></span></span>`;
const field = (label, name, hint = "", placeholder = "") => `<label>${title(label)}<input data-field="${name}" type="text"${placeholder ? ` placeholder="${placeholder}"` : ""}>${hint ? `<small>${hint}</small>` : ""}</label>`;
const check = (label, name) => `<label class="check"><input data-field="${name}" type="checkbox">${title(label)}</label>`;
const button = (label, action, style = "secondary") => `<button type="button" data-action="${action}" class="${style}">${label}</button>`;
const tab = (label, name, selected = false) => `<button type="button" role="tab" id="tab-${name}" aria-controls="panel-${name}" aria-selected="${selected}" tabindex="${selected ? "0" : "-1"}">${label}</button>`;

function installSetup() {
  const $ = id => document.getElementById(id);
  let model;
  let busy = false;
  function fieldValue(input) {
    return input.type === "checkbox" ? input.checked : input.value;
  }
  function readField(object, name) {
    return name.split(".").reduce((value, key) => value[key], object);
  }
  function catalogRow(catalog = { locale: "", path: "" }) {
    const row = document.createElement("div");
    row.className = "catalog";
    row.innerHTML = '<label><span class="field-title">Locale</span><input data-locale placeholder="en"></label><label><span class="field-title">Catalog path</span><input data-path placeholder="locales/en.lua"></label><button type="button" class="secondary">Remove</button>';
    row.querySelector("[data-locale]").value = catalog.locale;
    row.querySelector("[data-path]").value = catalog.path;
    row.querySelector("button").addEventListener("click", () => {
      row.remove();
      updateCatalogState();
      updateDraft();
      $("proposal").hidden = true;
      $("addCatalog").focus();
    });
    $("catalogs").append(row);
    updateCatalogState();
  }
  function values() {
    const current = structuredClone(model.values);
    for (const input of document.querySelectorAll("[data-field]")) {
      const keys = input.dataset.field.split(".");
      const target = keys.length === 1 ? current : current[keys[0]];
      target[keys.at(-1)] = fieldValue(input);
    }
    current.i18n.catalogs = [...$("catalogs").children].map(row => ({
      locale: row.querySelector("[data-locale]").value.trim(),
      path: row.querySelector("[data-path]").value.trim(),
    }));
    return current;
  }
  function updateCatalogState() {
    $("catalogEmpty").hidden = $("catalogs").children.length > 0;
  }
  function updateDraft() {
    if (!model?.values) return;
    const changed = JSON.stringify(values()) !== JSON.stringify(model.values);
    $("draftState").textContent = changed ? "Unsaved project settings"
      : model.exists ? "No unapplied settings" : "New project configuration";
    $("draftState").dataset.changed = String(changed);
    $("draftState").hidden = false;
  }
  const tabs = [...document.querySelectorAll('[role="tab"]')];
  const compactTabs = window.matchMedia("(max-width: 720px)");
  function updateTabOrientation() {
    document.querySelector('[role="tablist"]').setAttribute("aria-orientation", compactTabs.matches ? "horizontal" : "vertical");
  }
  compactTabs.addEventListener("change", updateTabOrientation);
  updateTabOrientation();
  function selectTab(tab, focus = false) {
    for (const item of tabs) {
      const selected = item === tab;
      item.setAttribute("aria-selected", String(selected));
      item.tabIndex = selected ? 0 : -1;
      $(item.getAttribute("aria-controls")).hidden = !selected;
    }
    if (focus) tab.focus();
    $("proposal").hidden = true;
    document.querySelector("main").scrollTop = 0;
  }
  for (const tab of tabs) {
    tab.addEventListener("click", () => selectTab(tab));
    tab.addEventListener("keydown", event => {
      const index = tabs.indexOf(tab);
      let next;
      if (event.key === "ArrowRight" || event.key === "ArrowDown") next = (index + 1) % tabs.length;
      else if (event.key === "ArrowLeft" || event.key === "ArrowUp") next = (index + tabs.length - 1) % tabs.length;
      else if (event.key === "Home") next = 0;
      else if (event.key === "End") next = tabs.length - 1;
      else return;
      event.preventDefault();
      selectTab(tabs[next], true);
    });
  }
  document.addEventListener("input", event => {
    if (event.target.matches("[data-field], [data-locale], [data-path]")) {
      updateDraft();
      $("proposal").hidden = true;
    }
  });
  function updateSpellState(installed) {
    $("spellState").textContent = installed ? "Installed" : "Optional · Not installed";
    $("spellState").dataset.installed = String(installed);
  }
  function setBusy(value) {
    busy = value;
    for (const control of document.querySelectorAll("button,input,select")) control.disabled = value;
  }
  function post(action) {
    if (busy) return;
    if (action === "addCatalog") {
      catalogRow();
      $("catalogs").lastElementChild.querySelector("[data-locale]").focus();
      updateDraft();
      $("proposal").hidden = true;
      return;
    }
    const payload = { action, values: model?.values ? values() : undefined, locales: $("locales").value };
    setBusy(true);
    vscode.postMessage(payload);
  }
  document.addEventListener("click", event => {
    const action = event.target.closest("[data-action]")?.dataset.action;
    if (action) post(action);
  });
  window.addEventListener("message", ({ data }) => {
    if (data.done) setBusy(false);
    if (data.status !== undefined) {
      $("status").textContent = data.status;
      $("status").classList.toggle("error", !!data.error);
    }
    if (data.model) {
      model = data.model;
      $("configPath").textContent = model.label || model.path;
      $("configPath").title = model.path;
      $("configInfo").textContent = model.exists ? "Effective project settings, including defaults for omitted keys." : "No tua.toml found. Apply project settings to create one.";
      $("form").hidden = !model.values;
      $("applyActions").hidden = !model.values;
      $("empty").hidden = !!model.values;
      $("draftState").hidden = !model.values;
      $("emptyTitle").textContent = "Project settings unavailable";
      $("emptyMessage").textContent = "Choose a project, review its configuration, or reload to continue.";
      if (!model.values) return;
      for (const input of document.querySelectorAll("[data-field]")) {
        const value = readField(model.values, input.dataset.field);
        if (input.type === "checkbox") input.checked = value;
        else input.value = value;
        const origin = input.closest("label").querySelector(".origin");
        origin.textContent = model.explicitFields && !model.explicitFields.includes(input.dataset.field) ? "Default" : "";
        origin.hidden = !origin.textContent;
        input.oninput = () => {
          origin.hidden = fieldValue(input) !== value || !origin.textContent;
        };
      }
      $("catalogs").replaceChildren();
      model.values.i18n.catalogs.forEach(catalogRow);
      updateCatalogState();
      setBusy(busy);
      $("locales").value = model.locales;
      updateSpellState(model.spellInstalled);
      updateDraft();
      $("proposal").hidden = true;
    }
    if (data.proposedText !== undefined) {
      $("proposal").hidden = false;
      $("proposalText").textContent = data.proposedText;
      $("proposal").open = true;
      $("proposal").scrollIntoView({ block: "start" });
    }
    if (data.spellInstalled !== undefined) updateSpellState(data.spellInstalled);
  });
  post("ready");
}

function dialogueSetupHtml(webview) {
  return webviewDocument(webview, {
    title: "Dialogue Setup",
    styles: STYLES,
    body: `<main><div class="frame">
      <header>
        <div class="header-row">
          <div class="header-title">
            <h1>Dialogue Setup</h1>
            <div class="project-path"><span>Project</span><span id="configPath" class="path">Loading project…</span></div>
          </div>
          <div class="actions header-actions">
            ${button("Choose project", "chooseProject")}${button("Open tua.toml", "openConfig")}${button("Reload", "reload", "tertiary")}
          </div>
        </div>
        <p id="configInfo"></p>
      </header>
      <div id="empty" class="empty"><h2 id="emptyTitle">Loading project settings…</h2><p id="emptyMessage"></p></div>
      <div id="form" class="settings" hidden>
        <nav role="tablist" aria-label="Dialogue setup sections">
          ${tab("Project &amp; starter", "project", true)}
          ${tab("Localization", "localization")}
          ${tab("Preview &amp; export", "preview")}
          ${tab("Writing tools", "spelling")}
        </nav>
        <div class="settings-content">
          <div role="tabpanel" id="panel-project" aria-labelledby="tab-project" tabindex="0">
            <section id="project" class="settings-section">
              <div class="section-heading"><h2>Project sources</h2><p>All dialogue files under the source directory remain discoverable.</p></div>
              <div class="grid">
                ${field("Source directory", "source", "Relative to the project root.")}
                ${field("Dialogue folder", "dialogue.directory", "Starter files are placed under the source directory.")}
              </div>
            </section>
            <section id="starter" class="settings-section">
              <div class="section-heading with-action">
                <div><h2>New dialogue defaults</h2><p>Use extensionless project module names for shared typed declarations. Empty modules are optional. New dialogues use the saved defaults.</p></div>
                ${button("New dialogue…", "newDialogue")}
              </div>
              <div class="grid">
                ${field("Characters module", "dialogue.characters", "", "e.g. characters")}
                ${field("Character alias", "dialogue.character_alias")}
                ${field("Context module", "dialogue.context", "", "e.g. story")}
                ${field("Actions module", "dialogue.actions", "", "e.g. actions")}
                ${field("Events module", "dialogue.events", "", "e.g. events")}
              </div>
              ${check("Enable rich text in new dialogue", "dialogue.rich_text")}
            </section>
          </div>
          <div role="tabpanel" id="panel-localization" aria-labelledby="tab-localization" tabindex="0" hidden>
            <section id="localization" class="settings-section">
              <div class="section-heading"><h2>Localization</h2><p>Set the default and fallback locales and register translation catalogs.</p></div>
              ${check("Enable localization", "i18n.enabled")}
              <div class="grid">${field("Default locale", "i18n.default_locale")}${field("Fallback locale", "i18n.fallback_locale")}</div>
              <div class="catalog-heading">
                <h3>Translation catalogs</h3>
                <button type="button" class="secondary" data-action="addCatalog" id="addCatalog">Add catalog</button>
              </div>
              <p>Catalog paths are relative to the source directory.</p>
              <div id="catalogs" class="catalog-list"></div>
              <p id="catalogEmpty" class="catalog-empty">No translation catalogs configured.</p>
              <div class="actions section-actions">${button("Localization Explorer", "openLocalization")}</div>
              <p class="note">Apply settings before creating or editing catalogs in the explorer.</p>
            </section>
          </div>
          <div role="tabpanel" id="panel-preview" aria-labelledby="tab-preview" tabindex="0" hidden>
            <section id="preview" class="settings-section">
              <div class="section-heading"><h2>Preview and export</h2></div>
              <div class="grid">
                <label>${title("Initial dialogue layout")}<select data-field="dialogue.preview_view"><option value="flow">Graph and dialogue</option><option value="read">Expanded dialogue</option></select><small>Opening layout for a new dialogue preview.</small></label>
                ${field("Default font", "dialogue.font", "Font asset relative to the project source directory. Use Fonts in Flow for document, character and style overrides.")}
                ${field("Export directory", "dialogue.export_directory", "Relative to the project root.")}
              </div>
              <div class="actions section-actions">${button("Export saved dialogue JSON…", "export")}${button("Editor preview settings", "previewSettings")}</div>
            </section>
          </div>
          <div role="tabpanel" id="panel-spelling" aria-labelledby="tab-spelling" tabindex="0" hidden>
            <section id="spelling" class="settings-section">
              <div class="section-heading"><h2>Writing tools</h2><p>Configure optional multilingual spell checking for dialogue and translation catalogs.</p></div>
              <div class="companion">
                <div class="companion-heading"><h3>Code Spell Checker</h3><p id="spellState"></p></div>
                <div class="actions">${button("Install Code Spell Checker", "installSpell")}${button("Choose language dictionaries…", "installDictionaries")}${button("Browse all dictionaries", "browseDictionaries", "tertiary")}</div>
              </div>
              <div class="spelling-language">
                <h3>Project spelling</h3>
                <label><span class="field-title">Dialogue dictionary locales</span><input id="locales" placeholder="en, fr, pt-BR"><small>Comma-separated active locales. Remove a locale here to stop using its dictionary in dialogue. Translation catalogs use their own locales.</small></label>
                <div class="actions section-actions">${button("Configure project spelling", "configureSpell", "primary")}${button("Open project vocabulary", "openVocabulary")}</div>
                <p class="note">Spell checking uses saved localization settings, a project CSpell fragment and a separate vocabulary file. Existing dictionaries and workspace settings are preserved.</p>
              </div>
            </section>
          </div>
          <details id="proposal" hidden><summary>Proposed tua.toml</summary><pre id="proposalText"></pre></details>
        </div>
      </div>
    </div></main><footer><div class="footer-inner">
      <div class="footer-status"><div id="draftState" hidden></div><div id="status" role="status" aria-live="polite">Loading…</div></div>
      <div class="actions" id="applyActions" hidden>${button("Preview changes", "preview")}${button("Apply project settings", "apply", "primary")}</div>
    </div></footer>`,
    script: `(${installSetup.toString()})();`,
  });
}

module.exports = { dialogueSetupHtml };
