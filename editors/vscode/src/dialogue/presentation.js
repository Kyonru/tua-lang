"use strict";

const { dialogueGraph } = require("./graph");
const { installReader } = require("./reader");
const { richTextHtml, portraitHtml } = require("./media");
const { STYLES } = require("./styles");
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

function dialoguePreviewHtml(webview, uri, preview, message, mock = {}, assets, initialView = "read", layout = []) {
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
  const link = (label, range) => {
    const index = registerSource(range);
    return `<button type="button" class="source" data-source="${index}">${escapeHtml(label)}</button>`;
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
  const textHtml = (authored, section, line, choice, kind) => {
    const utterance = preview?.sections[section]?.lines[line];
    const authoredRuns = kind === "line" ? utterance?.rich : kind === "choice"
      ? utterance?.choices[choice]?.rich : utterance?.choices[choice]?.richReason;
    const authoredHtml = authoredRuns ? richTextHtml(authoredRuns) : escapeHtml(authored);
    const text = mockTexts.get(`${section}:${line}:${choice ?? ""}:${kind}`);
    if (text?.error) {
      return `${authoredHtml}<small class="error">Mock text: ${escapeHtml(text.error)} · ${link("Open source", text.range)}</small>`;
    }
    if (typeof text?.value === "string") {
      const original = text.value !== authored
        ? `<details><summary>Authored text</summary><div class="authored">${escapeHtml(authored)}</div></details>`
        : "";
      return `<span class="mock-value">${text.rich ? richTextHtml(text.rich) : escapeHtml(text.value)}</span>${original}`;
    }
    return authoredHtml + (preview?.mock?.text?.truncated
      ? '<small class="meta">Authored text (preview limit)</small>' : "");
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
      const label = choice ? textHtml(choice.text, index, route.line, route.choice, "choice") : escapeHtml(labels[route.kind] || route.kind);
      const matches = destinations.get(route.target) || [];
      const destination = matches.length === 1 && matches[0] < shown.length ? matches[0] : undefined;
      const external = route.external?.uri;
      const issue = route.external?.error || (matches.length > 1 ? "Ambiguous destination" : matches.length === 0 ? "Missing destination" : "Destination outside preview limit");
      const conditions = choice ? [choice.visibleCondition && "Visibility condition", choice.enabledCondition && "Availability condition"].filter(Boolean).join(" · ") : "";
      // Mock text can contain expandable authored text. Keep it outside the navigation button.
      const kind = choice ? "choice" : Object.hasOwn(labels, route.kind) ? route.kind : "other";
      return `<li class="reply route-${kind}"><div class="reply-top"><span class="reply-kind">${choice ? "Choice" : "Route"}</span>${link("Source", route.range)}</div><div class="reply-text">${label}</div>
        ${destination === undefined && !external ? `<small class="error">${escapeHtml(issue)}</small>` : external ? `<small class="meta">Cross-file entry · open source</small>` : ""}
        ${conditions && !conditionResults.has(`${index}:${route.line}:${route.choice}`) ? `<small class="meta">${conditions} (not evaluated)</small>` : ""}
        ${choice ? resultsHtml(index, route.line, route.choice) : ""}
        ${choice?.reason ? `<div class="reason">${textHtml(choice.reason, index, route.line, route.choice, "reason")}</div>` : ""}
        <div class="reply-actions"><button class="route-destination" type="button" ${external ? `data-external="${preview.routes.indexOf(route)}"` : destination === undefined ? 'disabled' : `data-follow="${destination}"`}><span>${escapeHtml(route.target)}</span><span aria-hidden="true">→</span></button></div></li>`;
    };
    const routeList = entries => entries.length ? `<div class="route-group"><div class="route-heading">${entries.some(route => route.kind === "choice") ? "Choices and routes" : "Routes"} <span>${entries.length}</span></div><ol class="replies" aria-label="Outgoing routes">${entries.map(renderRoute).join("")}</ol></div>` : "";
    const shownRoutes = outgoing.slice(0, 200);
    const lines = section.lines.slice(0, 100).map((line, lineIndex) => {
      const speaker = speakers.get(line.speaker);
      const color = /^#[0-9a-f]{6}$/i.test(line.character?.color || "") ? line.character.color : undefined;
      const classes = speaker === undefined ? "narration" : `bubble side-${speaker % 2} speaker-${speaker % 4}${color ? " character-colored" : ""}`;
      const name = line.character?.name || line.speaker || "";
      const portrait = portraitHtml(line.character, registerPortrait);
      return `<div class="utterance"><div class="${classes}"${color ? ` data-character-color="${color}"` : ""}>
        ${line.speaker ? `<div class="speaker-heading">${portrait || `<span class="speaker-initials" aria-hidden="true">${escapeHtml(initials(name))}</span>`}<div class="speaker-identity"><strong class="speaker">${escapeHtml(name)}</strong>${line.character?.expression ? `<span class="speaker-expression">${escapeHtml(line.character.expression)}</span>` : ""}</div></div>` : `<div class="narration-label">Narration</div>`}
        <div class="speech">${textHtml(line.text, index, lineIndex, null, "line")}</div>
        <div class="line-source">${link("Line " + (line.range.start.line + 1), line.range)}${line.end ? '<span class="meta">Ends conversation</span>' : ""}</div>
        </div>${routeList(shownRoutes.filter(route => route.line === lineIndex))}</div>`;
    }).join("");
    const remaining = shownRoutes.filter(route => !Number.isInteger(route.line) || route.line < 0 || route.line >= Math.min(section.lines.length, 100));
    const limited = section.lines.length > 100 || outgoing.length > 200;
    return `<section class="conversation-section" data-section="${index}" ${index ? "hidden" : ""}>
      <div class="section-heading"><div class="section-title"><div class="section-kicker">${index === 0 ? "Default entry" : escapeHtml(sectionType(section))}</div><h2 tabindex="-1">${escapeHtml(section.label)}</h2><div class="section-metadata">${escapeHtml(sectionMeta(section, index))}</div></div>${link("Open source", section.range)}</div>
      ${resultsHtml(index)}${section.action ? `<p class="stage-direction"><span>Action</span> <code>${escapeHtml(section.action)}</code></p>` : ""}
      ${section.wait != null ? `<p class="stage-direction"><span>Wait</span> ${escapeHtml(section.wait)} seconds</p>` : ""}
      ${lines}${routeList(remaining)}
      ${!section.lines.length && !outgoing.length ? '<p class="meta">No dialogue lines or outgoing routes in this section.</p>' : ""}
      ${limited ? '<p class="meta">Large section: showing the first 100 lines and 200 routes. Open source for the full section.</p>' : ""}</section>`;
  }).join("");
  const graph = message ? { html: "", styles: "", script: "" } : dialogueGraph(preview, link, uri, registerSource, speakers, layout);
  return webviewDocument(webview, {
    title: "Dialogue Preview",
    assets: graph.html && assets ? { ...assets, lazy: true } : undefined,
    imageSources: "data:",
    styles: graph.styles + STYLES,
    body: `<header class="workspace-header"><div class="workspace-title"><h1>Dialogue preview</h1><p class="file-path">${escapeHtml(displayUriPath(uri))}</p></div><div class="workspace-actions">${shown.length && !message ? `<span class="workspace-count">${quantity(sections.length, "section")} <span>·</span> ${quantity(preview.routes?.length || 0, "route")}</span>` : ""}<button type="button" id="reload">Reload</button></div></header>
      <div class="context-strip">
      <details class="mock-controls" ${mock.error ? "open" : ""}><summary>Test conditions <span id="mock-status" class="meta">${preview?.mock ? "Applied mock context" : "Authored view"}</span></summary>
      <label for="mock-context">Mock context (JSON)</label><textarea id="mock-context" maxlength="65536" spellcheck="false" aria-describedby="mock-help">${escapeHtml(mock.draft ?? DEFAULT_MOCK)}</textarea>
      <p id="mock-help" class="meta">Use context and locals objects, plus optional scalar args. Missing fields and null mean nil. Changes apply only when you choose Apply mock context. Input stays in memory and clears when this preview closes.</p>
      <div class="mock-actions"><button id="apply-mock" type="button">Apply mock context</button><button id="clear-mock" type="button">Use authored view</button></div>
      ${mock.error ? `<p class="error" role="alert">${escapeHtml(mock.error)}</p>` : ""}</details>
      <div class="meta preview-note"><span>Authored walkthrough · no game actions or audio run</span><details class="preview-help"><summary>Preview limits</summary><p>Emphasis and common named styles use preview styling; other marks are annotated. Portraits show authored local images. Game shaders, animated effects and localization are not run. Numeric spelling may differ from Lua. Conditions are tested independently against applied JSON; following a branch does not update context.</p></details></div>
      </div>
      ${preview?.mock?.text?.bindingError ? `<p class="error">Mock text unavailable: ${escapeHtml(preview.mock.text.bindingError.message)}. Authored text is shown. ${link("Open source", preview.mock.text.bindingError.range)}</p>` : ""}
      ${shown.length && !message ? `<div class="reader-toolbar"><div class="view-tabs" role="group" aria-label="Preview view"><button id="view-read" type="button" aria-pressed="true">Read</button><button id="view-flow" type="button" aria-pressed="false">Flow</button></div><div class="history-actions"><button id="reader-back" type="button">← Back</button><button id="reader-restart" type="button" title="Restart from section">↻ Restart</button></div><nav id="reader-history" aria-label="Visited sections"></nav><button id="flow-reader" type="button" aria-pressed="false" aria-controls="conversation-reader" hidden>Reader</button><label class="section-picker">Section <select id="section-picker">${shown.map((section, index) => `<option value="${index}">${escapeHtml(section.label)}</option>`).join("")}</select></label></div>` : ""}
      <div class="reader-layout${!shown.length || message ? " empty-layout" : ""}">${shown.length && !message ? `<aside class="section-list" aria-label="Dialogue sections"><div class="outline-heading"><strong>Sections</strong><span id="section-filter-count">${shown.length}</span></div><label class="section-search"><span class="sr-only">Find section</span><input id="section-filter" type="search" placeholder="Find section" autocomplete="off"></label><div class="outline-items">${shown.map((section, index) => `<button class="section-item" type="button" data-select-section="${index}" data-label="${escapeHtml(section.label)}"><span class="section-item-name">${escapeHtml(section.label)}</span><span class="section-item-meta">${escapeHtml(sectionMeta(section, index))}</span></button>`).join("")}<p id="section-filter-empty" hidden>No matching sections.</p></div></aside>` : ""}
      <div id="flow-pane" hidden>${graph.html}</div>
      <main id="conversation-reader">${message ? `<p role="status">${escapeHtml(message)}</p>` : content || '<p>No dialogue sections found.</p>'}${preview?.mock?.text?.truncated ? '<p>Text preview limit reached (4,096 fields or 1 MiB combined output). Remaining text stays authored.</p>' : ""}${preview?.mock?.truncated ? '<p>Only the first 4,096 conditions were tested.</p>' : ""}${sections.length > 200 ? '<p>Showing the first 200 sections. Open source for the full conversation.</p>' : ""}</main></div>`,
    script: `${graph.script}
      (${installReader.toString()})(${jsonForHtml(uri)}, ${jsonForHtml(shown.map(section => section.label))}, ${jsonForHtml(mock.applied ?? null)}, ${jsonForHtml(Boolean(preview?.mock))}, ${jsonForHtml(initialView)});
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
      const input = document.getElementById("mock-context");
      input.addEventListener("input", () => vscode.postMessage({command:"mockDraft", uri, text:input.value}));
      document.getElementById("apply-mock").addEventListener("click", () => vscode.postMessage({command:"applyMock", uri, text:input.value}));
      document.getElementById("clear-mock").addEventListener("click", () => vscode.postMessage({command:"clearMock", uri}));
      document.getElementById("reload").addEventListener("click", () => vscode.postMessage({command:"reload"}));
      document.addEventListener("click", event => {
        const external = event.target.closest("[data-external]");
        if (external) return vscode.postMessage({command:"dialogueExternal",uri,index:Number(external.dataset.external)});
        const button = event.target.closest("[data-source]");
        if (!button) return;
        vscode.postMessage({command:"openLocation", uri:${jsonForHtml(uri)}, range:ranges[Number(button.dataset.source)]});
      });`,
  });
}

module.exports = { dialoguePreviewHtml, DEFAULT_MOCK };
