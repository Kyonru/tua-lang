"use strict";

const { dialogueGraph } = require("./graph");
const { installMockJsonEditor, MOCK_JSON_STYLES } = require("./mock-json");
const { graphAuthoringHtml } = require("./graph-authoring");
const { installReader } = require("./reader");
const { richTextHtml, portraitHtml } = require("./media");
const { STYLES } = require("./styles");
const { fontPresentation } = require("./font-presentation");
const { displayUriPath } = require("../shared/locations");
const { escapeHtml, jsonForHtml, webviewDocument } = require("../shared/webview");
const DEFAULT_MOCK = '{\n  "context": {},\n  "locals": {},\n  "args": {}\n}';

function quantity(value, singular, plural = singular + "s") {
  return value + " " + (value === 1 ? singular : plural);
}

function initials(name) {
  return name.trim().split(/[\s._-]+/u).filter(Boolean).slice(0, 2)
    .map(part => Array.from(part)[0]).join("").toUpperCase() || "?";
}

function dialoguePreviewHtml(webview, uri, preview, message, mock = {}, assets, initialView = "flow", layout = [], documentVersion, options = {}) {
  const fonts = fontPresentation(preview?.typography);
  const ranges = [];
  const portraitSources = [];
  const portraitIndices = new Map();
  const registerPortrait = uri => {
    if (!portraitIndices.has(uri)) {
      portraitIndices.set(uri, portraitSources.length);
      portraitSources.push(uri);
    }
    return portraitIndices.get(uri);
  };
  const registerSource = range => ranges.push(range) - 1;
  const link = (label, range, title = label) => {
    const index = registerSource(range);
    return `<button type="button" class="source" data-source="${index}" title="${escapeHtml(title)}" aria-label="${escapeHtml(title)}">${escapeHtml(label)}</button>`;
  };
  const conditionResults = new Map();
  for (const condition of preview?.mock?.conditions || []) {
    const key = `${condition.section}:${condition.line ?? ""}:${condition.choice ?? ""}`;
    if (!conditionResults.has(key)) conditionResults.set(key, []);
    conditionResults.get(key).push(condition);
  }
  const resultsHtml = (section, line = "", choice = "") => {
    const results = conditionResults.get(`${section}:${line}:${choice}`) || [];
    const status = result => result.error ? "Evaluation error" : result.kind === "visibility"
      ? (result.value ? "Visible" : "Hidden by condition") : result.kind === "availability"
        ? (result.value ? "Available" : "Unavailable") : (result.value ? "Condition true" : "Condition false");
    return results.map(result => `<small class="condition-result ${result.error ? "error" : result.value ? "condition-true" : "condition-false"}"><span class="condition-status">${status(result)}</span> <span>Mock ${escapeHtml(result.kind)}: ${result.error ? escapeHtml(result.error) : String(result.value)}</span> ${link("Open condition", result.range)}</small>`).join("");
  };
  const mockTexts = new Map();
  for (const text of preview?.mock?.text?.texts || []) {
    mockTexts.set(`${text.section}:${text.line}:${text.choice ?? ""}:${text.kind}`, text);
  }
  // Keep disclosures and source links outside the clickable choice itself.
  const textParts = (authored, section, line, choice, kind) => {
    const utterance = preview?.sections[section]?.lines[line];
    const option = utterance?.choices?.[choice];
    const authoredRuns = kind === "line" ? utterance?.rich : kind === "choice" ? option?.rich : option?.richReason;
    const authoredHtml = authoredRuns ? richTextHtml(authoredRuns, fonts) : escapeHtml(authored);
    const id = kind === "line" ? utterance?.id : kind === "choice" ? option?.id : option?.reasonId;
    const localization = preview?.localization;
    const translated = id && Object.hasOwn(localization?.fields || {}, id) ? localization.fields[id] : undefined;
    const text = mockTexts.get(`${section}:${line}:${choice ?? ""}:${kind}`);
    const metadata = [];
    const notes = [];
    let body = authoredHtml;
    let original = false;
    if (id) metadata.push(`<span class="text-identity">${escapeHtml(id)}</span>`);
    if (translated) {
      body = `<span class="localized-value">${translated.rich ? richTextHtml(translated.rich, fonts) : escapeHtml(translated.value)}</span>`;
      original = translated.value !== authored;
      metadata.push(`<span>Locale ${escapeHtml(translated.locale)}</span>`);
      if (translated.locale !== localization.locale) notes.push(`Fallback · ${translated.locale}`);
      if (translated.plural) notes.push("Plural · other form");
    } else {
      if (localization?.locale) notes.push("Authored fallback");
      if (typeof text?.value === "string") {
        body = `<span class="mock-value">${text.rich ? richTextHtml(text.rich, fonts) : escapeHtml(text.value)}</span>`;
        original = text.value !== authored;
      } else if (!text && preview?.mock?.text?.truncated) notes.push("Authored text (preview limit)");
    }
    const error = text?.error ? `<small class="error">Mock text: ${escapeHtml(text.error)} · ${link("Open source", text.range)}</small>` : "";
    const noteHtml = notes.map(note => `<small class="locale-note">${escapeHtml(note)}</small>`).join("");
    const font = kind === "line" ? fonts.line(section, line) : fonts.base;
    const withFont = html => font ? `<span class="${font}">${html}</span>` : html;
    const detailsContent = (original ? `<div class="authored">${withFont(authoredHtml)}</div>` : "") + (metadata.length ? `<div class="text-meta">${metadata.join("")}</div>` : "");
    const disclosure = detailsContent ? `<details class="text-details"><summary>${original ? "Authored text" : "Text details"}</summary>${detailsContent}</details>` : "";
    return { body: withFont(body), note: noteHtml + error, detailsContent, extra: noteHtml + error + disclosure };
  };
  const sections = preview?.sections || [];
  const shown = sections.slice(0, 200);
  const speakers = new Map();
  for (const section of shown) {
    for (const line of section.lines.slice(0, 100)) {
      if (line.speaker && !speakers.has(line.speaker)) speakers.set(line.speaker, speakers.size);
    }
  }
  const destinations = new Map();
  sections.forEach((section, index) => {
    const matches = destinations.get(section.label) || [];
    matches.push(index);
    destinations.set(section.label, matches);
  });
  const routes = new Map();
  for (const route of preview?.routes || []) {
    if (!routes.has(route.section)) routes.set(route.section, []);
    routes.get(route.section).push(route);
  }
  const labels = { fallback: "No available choices", wait: "After wait", branchTrue: "Condition true", branchFalse: "Condition false", actionSuccess: "Action succeeds", actionFailure: "Action fails" };
  const sectionType = section => section.action ? "Action" : section.wait != null ? "Wait" : "Dialogue";
  const sectionMeta = (section, index) => [
    sectionType(section), quantity(section.lines.length, "line"), quantity((routes.get(index) || []).length, "route"),
  ].join(" · ");
  const content = shown.map((section, index) => {
    const outgoing = routes.get(index) || [];
    const renderRoute = route => {
      const choice = section.lines[route.line]?.choices?.[route.choice];
      const label = choice ? textParts(choice.text, index, route.line, route.choice, "choice") : { body: escapeHtml(labels[route.kind] || route.kind), note: "", detailsContent: "" };
      const matches = destinations.get(route.target) || [];
      const destination = matches.length === 1 && matches[0] < shown.length ? matches[0] : undefined;
      const external = route.external?.uri;
      const issue = route.external?.error || (matches.length > 1 ? "Ambiguous destination" : matches.length === 0 ? "Missing destination" : "Destination outside preview limit");
      const conditions = choice ? [choice.visibleCondition && "Visibility condition", choice.enabledCondition && "Availability condition"].filter(Boolean).join(" · ") : "";
      const results = conditionResults.get(`${index}:${route.line}:${route.choice}`) || [];
      const conditionLabel = results.some(result => result.error) ? "Evaluation error" : results.some(result => result.value === false && result.kind === "visibility") ? "Hidden by condition" : results.some(result => result.value === false) ? "Unavailable" : results.length ? "Conditions passed" : conditions ? "Conditions" : "";
      const kind = choice ? "choice" : Object.hasOwn(labels, route.kind) ? route.kind : "other";
      const reason = choice?.reason ? textParts(choice.reason, index, route.line, route.choice, "reason") : undefined;
      const navigation = external ? `data-external="${preview.routes.indexOf(route)}"` : destination === undefined ? "disabled" : `data-follow="${destination}"`;
      return `<li class="reply route-${kind}">
        <button class="route-destination" type="button" ${navigation}>
          <span class="choice-index" aria-hidden="true">${choice ? String(route.choice + 1) + "." : "↳"}</span>
          <span class="choice-copy"><span class="reply-text">${label.body}</span><span class="route-target">${escapeHtml(route.target)}${external ? " · other file" : ""}</span></span>
          <span class="route-arrow" aria-hidden="true">${external ? "↗" : "→"}</span>
        </button>
        <div class="reply-meta">${destination === undefined && !external ? `<small class="error">${escapeHtml(issue)}</small>` : ""}
          ${reason ? `<div class="reason">${reason.body}</div>${reason.note}` : ""}${label.note}
          <details class="route-details"><summary>${escapeHtml(conditionLabel || "Route details")}</summary>
            ${conditions && !results.length ? `<small>${escapeHtml(conditions)} (not evaluated)</small>` : ""}
            ${choice ? resultsHtml(index, route.line, route.choice) : ""}
            ${label.detailsContent ? `<div class="route-text-details"><strong>Choice text</strong>${label.detailsContent}</div>` : ""}
            ${reason?.detailsContent ? `<div class="route-text-details"><strong>Disabled reason</strong>${reason.detailsContent}</div>` : ""}
            ${external ? `<button type="button" data-external-flow="${preview.routes.indexOf(route)}">Open Flow</button>` : ""}${link("Source", route.range)}
          </details></div></li>`;
    };
    const routeList = entries => entries.length ? `<div class="route-group"><h3 class="route-heading">${entries.some(route => route.kind === "choice") ? "Choices" : "Routes"}</h3><ol class="replies" aria-label="Outgoing routes">${entries.map(renderRoute).join("")}</ol></div>` : "";
    const shownRoutes = outgoing.slice(0, 200);
    const lines = section.lines.slice(0, 100).map((line, lineIndex) => {
      const speaker = speakers.get(line.speaker);
      const color = /^#[0-9a-f]{6}$/i.test(line.character?.color || "") ? line.character.color : undefined;
      const classes = speaker === undefined ? "narration" : `dialogue-turn speaker-${speaker % 4}${color ? " character-colored" : ""}`;
      const name = line.character?.name || line.speaker || "";
      const portrait = portraitHtml(line.character, registerPortrait, initials(name));
      const text = textParts(line.text, index, lineIndex, null, "line");
      return `<div class="utterance"><div class="${classes}"${color ? ` data-character-color="${color}"` : ""}>
        ${line.speaker ? `<div class="speaker-portrait">${portrait || `<span class="speaker-initials" aria-hidden="true">${escapeHtml(initials(name))}</span>`}</div>` : `<span class="narration-mark" aria-hidden="true">—</span>`}
        <div class="utterance-copy"><div class="speaker-heading">${line.speaker ? `<div class="speaker-identity"><strong class="speaker">${escapeHtml(name)}</strong>${line.character?.expression ? `<span class="speaker-expression">${escapeHtml(line.character.expression)}</span>` : ""}</div>` : `<span class="narration-label">Narration</span>`}<span class="reader-line-actions">${line.id ? `<button type="button" class="source reader-edit-line" data-edit-line="${escapeHtml(line.id)}" title="Edit authored dialogue">Edit</button>` : ""}${link("L" + (line.range.start.line + 1), line.range, "Open source line " + (line.range.start.line + 1))}</span></div>
        <div class="speech">${text.body}</div>${text.extra}${line.end ? '<span class="end-note">End of conversation</span>' : ""}
        ${routeList(shownRoutes.filter(route => route.line === lineIndex))}</div></div></div>`;
    }).join("");
    const remaining = shownRoutes.filter(route => !Number.isInteger(route.line) || route.line < 0 || route.line >= Math.min(section.lines.length, 100));
    const limited = section.lines.length > 100 || outgoing.length > 200;
    return `<section class="conversation-section" data-section="${index}" ${index ? "hidden" : ""}>
      <div class="section-heading"><div class="section-title"><h2 tabindex="-1">${escapeHtml(section.label)}</h2><div class="section-metadata">${index === 0 ? "Entry · " : section.entry ? "Public entry · " : ""}${section.unreachable ? "Unreachable · " : ""}${escapeHtml(sectionMeta(section, index))}</div></div>${link("Open source ↗", section.range)}</div>
      ${resultsHtml(index)}${section.action ? `<p class="stage-direction"><span>Action</span> <code>${escapeHtml(section.action)}</code></p>` : ""}
      ${section.wait != null ? `<p class="stage-direction"><span>Wait</span> ${escapeHtml(section.wait)} seconds</p>` : ""}
      ${lines}${routeList(remaining)}
      ${!section.lines.length && !outgoing.length ? '<p class="meta">No dialogue lines or outgoing routes in this section.</p>' : ""}
      ${limited ? '<p class="meta">Large section: showing the first 100 lines and 200 routes. Open source for the full section.</p>' : ""}</section>`;
  }).join("");
  const graph = message ? { html: "", styles: "", script: "" } : dialogueGraph(preview, link, uri, registerSource, speakers, layout, options.appliedSection);
  const diagnostics = (preview?.diagnostics || []).filter(issue => issue.range).sort((left, right) => left.severity - right.severity || left.range.start.line - right.range.start.line);
  const errors = diagnostics.filter(issue => issue.severity === 1).length;
  const warnings = diagnostics.filter(issue => issue.severity === 2).length;
  const counts = [errors && quantity(errors, "error"), warnings && quantity(warnings, "warning"), diagnostics.length - errors - warnings && quantity(diagnostics.length - errors - warnings, "message")].filter(Boolean).join(" · ");
  const problems = diagnostics.length ? `<details class="authoring-problems"><summary>Problems <span class="meta">${counts}</span></summary><ul aria-label="Dialogue diagnostics">${diagnostics.map(issue => `<li class="${issue.severity === 1 ? "error" : "meta"}">${link((issue.severity === 1 ? "Error" : issue.severity === 2 ? "Warning" : "Message") + " · L" + (issue.range.start.line + 1) + " — " + issue.message, issue.range)}</li>`).join("")}</ul><button type="button" id="dialogue-open-problems">Open Problems panel</button></details>` : "";
  const readerContent = `${message ? `<p role="status">${escapeHtml(message)}</p>${options.issues?.length ? `<ul class="dialogue-route-list flow-issues">${options.issues.map(issue => `<li class="error">${link(issue.message, issue.range)}</li>`).join("")}</ul>` : ""}` : content || '<p>No dialogue sections found.</p>'}${preview?.localization?.truncated ? '<p>Localization preview limit reached. Remaining text uses authored fallback.</p>' : ""}${preview?.mock?.text?.truncated ? '<p>Text preview limit reached (4,096 fields or 1 MiB combined output). Remaining text stays authored.</p>' : ""}${preview?.mock?.truncated ? '<p>Only the first 4,096 conditions were tested.</p>' : ""}${sections.length > 200 ? '<p>Showing the first 200 sections. Open source for the full conversation.</p>' : ""}`;
  const sectionOutline = `<aside class="section-list" id="section-outline" aria-label="Dialogue sections"><div class="outline-heading"><strong>Sections</strong><span id="section-filter-count">${shown.length}</span></div><label class="section-search"><span class="sr-only">Find section</span><input id="section-filter" type="search" placeholder="Find section" autocomplete="off"></label><div class="outline-items">${shown.map((section, index) => `<button class="section-item" type="button" data-select-section="${index}" data-label="${escapeHtml(section.label)}"><span class="section-item-name">${escapeHtml(section.label)}</span><span class="section-item-meta">${escapeHtml(sectionMeta(section, index))}</span></button>`).join("")}<p id="section-filter-empty" hidden>No matching sections.</p></div></aside>`;
  return webviewDocument(webview, {
    title: "Dialogue Preview",
    assets: graph.html && assets ? { ...assets, lazy: true } : undefined,
    imageSources: "data:",
    mediaSources: "data:",
    styles: graph.styles + STYLES + MOCK_JSON_STYLES + fonts.css + `.authoring-problems{min-width:0;font-size:12px}.authoring-problems>summary{padding:5px 8px;color:var(--dialogue-text);font-weight:550;cursor:pointer}.authoring-problems[open]{flex-basis:100%}.authoring-problems ul{max-height:180px;overflow:auto;margin:4px 0;padding:0 10px;list-style:none}.authoring-problems li+li{border-top:1px solid var(--dialogue-rule)}.authoring-problems .source{display:block;white-space:normal;overflow-wrap:anywhere;text-align:left;width:100%;padding:7px 4px}.authoring-problems .error .source{color:var(--vscode-errorForeground)}.authoring-problems #dialogue-open-problems{margin:4px 10px 8px}`,
    fontSources: fonts.css ? webview.cspSource : "",
    body: `<header class="workspace-header" data-document-version="${escapeHtml(documentVersion ?? "")}"><div class="workspace-title"><h1 title="${escapeHtml(displayUriPath(uri))}">${escapeHtml(displayUriPath(uri).split("/").at(-1) || "Dialogue")}</h1><p class="file-path">${escapeHtml(displayUriPath(uri))}</p></div><div class="workspace-actions">${shown.length && !message ? `<span class="workspace-count">${quantity(sections.length, "section")} <span>·</span> ${quantity(preview.routes?.length || 0, "route")}</span>` : ""}<button type="button" id="new-dialogue">New dialogue…</button>${preview?.typography ? `<button type="button" id="dialogue-fonts" title="${escapeHtml(preview.typography.base || "Inherited editor font")}">Fonts…</button>` : ""}<button type="button" id="playtest" ${shown.length && !message ? "" : "disabled"}>Playtest</button><button type="button" id="export-dialogue">Export…</button><button type="button" id="reload" title="Reload preview">↻ <span>Reload</span></button></div></header>
      <div class="workspace-controls">
      ${shown.length && !message ? `<div class="reader-toolbar"><button id="toggle-outline" type="button" aria-expanded="true" aria-controls="section-outline" title="Show or hide sections">☷ <span>Sections</span></button><div class="history-actions"><button id="reader-back" type="button" aria-label="Back" title="Back">← <span>Back</span></button><button id="reader-restart" type="button" aria-label="Restart from section" title="Restart from section">↻ <span>Restart</span></button></div><nav id="reader-history" aria-label="Visited sections"></nav><button id="flow-reader" type="button" aria-pressed="true" aria-controls="dialogue-panel">Dialogue</button><label class="section-picker">Section <select id="section-picker">${shown.map((section, index) => `<option value="${index}">${escapeHtml(section.label)}</option>`).join("")}</select></label></div>` : ""}
      <div class="context-strip">
      ${preview?.localization?.locales?.length ? `<label class="reader-locale">Locale <select id="reader-locale"><option value="" ${!preview.localization.locale ? "selected" : ""}>Authored text</option>${preview.localization.locales.map(locale => `<option value="${escapeHtml(locale)}" ${preview.localization.locale === locale ? "selected" : ""}>${escapeHtml(locale)}</option>`).join("")}</select></label>` : ""}
      ${problems}
      <details class="mock-controls" ${mock.error ? "open" : ""}><summary>Test conditions <span id="mock-status" class="meta">${preview?.mock ? "Applied mock context" : "Authored view"}</span></summary>
      <div class="mock-editor-heading"><label for="mock-context">Mock context (JSON)</label><div class="mock-editor-actions"><button id="format-mock" type="button">Format JSON</button><button id="reset-mock" type="button">Reset template</button></div></div><textarea id="mock-context" maxlength="65536" spellcheck="false" rows="8" aria-describedby="mock-help mock-json-error">${escapeHtml(mock.draft ?? preview?.defaultMock ?? DEFAULT_MOCK)}</textarea>
      <p id="mock-json-error" class="error" role="status"></p><p id="mock-help" class="meta">Fill in the known fields to test a scene. Null means nil. JSON is formatted when you leave the editor. Choose Apply mock context to update the preview.</p>
      <div class="mock-actions"><button id="apply-mock" type="button">Apply mock context</button><button id="clear-mock" type="button">Use authored view</button></div>
      ${mock.error ? `<p class="error" role="alert">${escapeHtml(mock.error)}</p>` : ""}</details>
      <div class="meta preview-note"><details class="preview-help"><summary>Preview limits</summary><p>Emphasis and common named styles use preview styling; other marks are annotated. Portraits show authored local images. Literal catalog text and fallback locales are shown. Plurals show the other form; use Playtest for runtime plural selection. Game shaders and animated effects are not run. Numeric spelling may differ from Lua. Conditions are tested independently against applied JSON; following a branch does not update context.</p></details></div>
      </div>
      </div>
      ${preview?.mock?.text?.bindingError ? `<p class="error">Mock text unavailable: ${escapeHtml(preview.mock.text.bindingError.message)}. Authored text is shown. ${link("Open source", preview.mock.text.bindingError.range)}</p>` : ""}

      ${shown.length && !message ? `<div class="reader-layout flow-view">
        <div id="flow-pane">${graph.html}</div>
        <div id="dialogue-splitter" role="separator" tabindex="0" aria-label="Resize dialogue panel" aria-orientation="vertical" aria-valuemin="28" aria-valuemax="70" aria-valuenow="42"></div>
        <aside id="dialogue-panel" aria-label="Selected dialogue section">
          ${graphAuthoringHtml(readerContent, sectionOutline, Boolean(preview?.localization?.locale))}
        </aside>
      </div>` : `<div class="reader-layout empty-layout"><main id="conversation-reader">${readerContent}</main></div>`}`,
    script: `${graph.script}
      (${installReader.toString()})(${jsonForHtml(uri)}, ${jsonForHtml(shown.map(section => section.label))}, ${jsonForHtml(mock.applied ?? null)}, ${jsonForHtml(Boolean(preview?.mock))}, ${jsonForHtml(initialView)}, ${jsonForHtml(options.initialSection || "")}, ${jsonForHtml(preview?.defaultMock ?? DEFAULT_MOCK)});
      document.querySelectorAll("[data-character-color]").forEach(element => {
        element.style.setProperty("--speaker-accent", element.dataset.characterColor);
      });
      const portraitSources = ${jsonForHtml(portraitSources)};
      document.querySelectorAll("img.portrait").forEach(image => {
        const fallback = () => { image.hidden = true; image.nextElementSibling.hidden = false; };
        image.addEventListener("error", fallback);
        image.src = portraitSources[Number(image.dataset.portrait)];
        if (image.complete && !image.naturalWidth) fallback();
      });
      const ranges = ${jsonForHtml(ranges)};
      const uri = ${jsonForHtml(uri)};
      window.addEventListener("message", ({ data }) => {
        if (data.type !== "dialoguePreviewFreshness" || data.uri !== uri) return;
        const header = document.querySelector(".workspace-header");
        header.dataset.documentVersion = data.version ?? "";
        header.setAttribute("aria-busy", String(data.version === undefined));
        document.querySelectorAll("[data-source], [data-external], [data-external-flow], [data-edit-external-route]").forEach(button => button.disabled = data.version === undefined);
        document.getElementById("playtest").disabled = data.version === undefined || !document.getElementById("section-picker");
        document.dispatchEvent(new CustomEvent("dialogue-preview-freshness", { detail: data.version !== undefined }));
      });
      const input = document.getElementById("mock-context");
      input.addEventListener("input", () => vscode.postMessage({command:"mockDraft", uri, text:input.value}));
      const mockEditor = (${installMockJsonEditor.toString()})(input, document.getElementById("format-mock"), document.getElementById("mock-json-error"));
      document.getElementById("reset-mock").addEventListener("click", () => mockEditor.reset(${jsonForHtml(preview?.defaultMock ?? DEFAULT_MOCK)}));
      document.getElementById("apply-mock").addEventListener("click", () => {
        mockEditor.format();
        vscode.postMessage({command:"applyMock", uri, text:input.value});
      });
      document.getElementById("clear-mock").addEventListener("click", () => vscode.postMessage({command:"clearMock", uri}));
      document.getElementById("reader-locale")?.addEventListener("change", event => vscode.postMessage({command:"locale",uri,locale:event.target.value}));
      document.getElementById("dialogue-fonts")?.addEventListener("click", () => vscode.postMessage({command:"dialogueFonts",uri}));
      document.getElementById("new-dialogue").addEventListener("click", () => vscode.postMessage({command:"newDialogue",uri}));
      const playtestButton = document.getElementById("playtest");
      const selectedLabel = () => ${jsonForHtml(shown.map(section => section.label))}[Number(document.getElementById("section-picker")?.value)];
      const updatePlaytestTitle = () => {
        const label = selectedLabel();
        playtestButton.title = label ? "Playtest from " + label : "Playtest";
      };
      document.addEventListener("dialogue-section-selected", updatePlaytestTitle);
      updatePlaytestTitle();
      playtestButton.addEventListener("click", () => vscode.postMessage({command:"playtest",uri,section: selectedLabel()}));
      document.getElementById("dialogue-open-problems")?.addEventListener("click", () => vscode.postMessage({command:"dialogueProblems",uri}));
      document.getElementById("export-dialogue").addEventListener("click", () => vscode.postMessage({command:"export",uri}));
      document.getElementById("reload").addEventListener("click", () => vscode.postMessage({command:"reload"}));
      document.addEventListener("click", event => {
        const flow = event.target.closest("[data-external-flow]");
        if (flow) return vscode.postMessage({command:"dialogueExternal",uri,index:Number(flow.dataset.externalFlow),flow:true});
        const external = event.target.closest("[data-external]");
        if (external) return vscode.postMessage({command:"dialogueExternal",uri,index:Number(external.dataset.external)});
        const button = event.target.closest("[data-source]");
        if (!button) return;
        vscode.postMessage({command:"openLocation", uri:${jsonForHtml(uri)}, range:ranges[Number(button.dataset.source)]});
      });`,
  });
}

module.exports = { dialoguePreviewHtml, DEFAULT_MOCK };
