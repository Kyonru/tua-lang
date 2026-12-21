"use strict";

const { installMockJsonEditor, MOCK_JSON_STYLES } = require("./mock-json");
const { webviewDocument, escapeHtml, jsonForHtml } = require("../shared/webview");

function playtestHtml(webview, title, resources = []) {
  const fonts = resources.map((resource, index) => ({ ...resource, name: "TuaPlaytestFont" + index }));
  const fontStyles = fonts.map(font => `@font-face { font-family: ${font.name}; src: url(${JSON.stringify(font.uri).replace(/</g, "\\3c ")}); font-display: swap; }`).join("\n");
  return webviewDocument(webview, {
    title: "Dialogue Playtest",
    fontSources: webview.cspSource,
    body: `
      <div class="chrome"><header class="header">
        <div class="heading"><h1>Dialogue playtest</h1><p class="muted file-path">${escapeHtml(title)}</p></div>
        <div class="actions session-actions"><button id="reload" class="subtle" title="Reload project setup">Reload</button><button id="stop" disabled>Cancel</button><button class="primary" id="start" disabled>Start session</button></div>
      </header>
      <div class="session-bar"><div class="status-group"><span class="status-dot" aria-hidden="true"></span><span id="session-status" role="status" aria-live="polite">Preparing playtest…</span></div><span class="simulation" title="Game code, host effects and audio are simulated">Simulated host</span></div>
      <nav class="tabs" aria-label="Playtest views">
        <button type="button" data-pane="play" aria-pressed="false">Conversation</button>
        <button type="button" data-pane="setup" aria-pressed="true">Setup</button>
        <button type="button" data-pane="live" aria-pressed="false" id="live-tab" hidden>Live state</button>
        <button type="button" data-pane="effects" aria-pressed="false">Effects <span id="effects-count" class="count"></span></button>
      </nav></div>
      <main class="workspace">
        <section class="conversation pane" id="pane-play" hidden aria-label="Conversation">
          <div class="stage">
            <div class="section-bar"><div><h2 id="state">Ready</h2><div id="document-id" class="meta"></div></div><button class="subtle" id="source" hidden>Open source ↗</button></div>
            <div class="empty" id="empty-stage"><h3 id="empty-stage-title">Start a conversation</h3><p id="empty-stage-description">Choose the entry, locale and mock values in Setup, then start the session.</p><button id="empty-stage-setup" data-pane="setup">Open setup</button></div>
            <div id="line" hidden><div class="speaker-heading"><span id="speaker-avatar" aria-hidden="true"></span><div id="speaker" class="speaker"></div></div><div id="text" class="line-text"></div><p id="text-id" class="meta"></p></div>
            <div id="choices" hidden aria-label="Available choices"></div>
            <div id="wait" hidden><h3>Timed wait</h3><progress id="wait-progress" max="1" value="0"></progress><p id="wait-time" class="meta"></p><button id="finish-wait" class="primary" data-step>Finish wait</button></div>
            <div id="action" hidden><div class="action-head"><h3 id="action-name"></h3><span id="action-status" class="meta"></span></div>
              <p class="muted">Simulate the host result.</p>
              <div class="actions"><button id="success" data-step class="primary">Success</button><button id="failure" data-step>Failure</button><button id="pending" data-step>Start pending</button><button id="reject" data-step hidden>Reject</button><button id="cancel-action" data-step hidden>Cancel action</button></div>
              <details id="payload-details" hidden><summary>Action payload</summary><pre id="action-payload"></pre></details>
            </div>
            <div id="fault" class="error" hidden></div>
            <div class="actions progression" id="progression"><button id="advance" class="primary" data-step disabled>Advance →</button><button id="reveal" data-step disabled>Reveal line</button><span class="spacer"></span><button id="suspend" class="subtle" data-step disabled>Pause</button><button id="resume" data-step disabled hidden>Resume</button></div>
            <details id="time-panel" class="disclosure"><summary>Simulated time</summary><div class="time-controls"><label>Seconds <input id="seconds" type="number" min="0" max="86400" step="0.25" value="0.25"></label><label class="check"><input id="revealed" type="checkbox"> Fully revealed</label><button id="tick" data-step disabled>Tick</button></div></details>
            <details id="voice" class="disclosure" hidden><summary>Voice and speech cues</summary><div id="voice-cue"></div></details>
          </div>
          <section class="transcript"><div class="section-bar"><h2>Transcript</h2><span id="history-count" class="meta"></span></div><p class="muted" id="history-empty">Your visited dialogue and choices will appear here.</p><ol id="history"></ol></section>
        </section>
        <section class="pane configuration" id="pane-setup">
          <div class="section-bar"><h2>Session setup</h2></div>
          <p class="muted">Choose where to start and supply the state for this independent session.</p>
          <div class="fields"><label>Entry <select id="entry"></select></label><label>Locale <div class="input-action"><input id="locale" list="locales" maxlength="128"><datalist id="locales"></datalist><button id="apply-locale" data-step disabled>Apply</button></div></label></div>
          <div class="section-bar field-heading"><label for="mock">Starting context, locals and arguments</label><div class="actions"><button id="format-mock" class="subtle">Format JSON</button><button id="reset-mock" class="subtle">Reset defaults</button></div></div>
          <textarea id="mock" maxlength="65536" spellcheck="false" rows="10" aria-describedby="mock-json-error"></textarea><p id="mock-json-error" class="error" role="status"></p>
          <p class="muted">Required fields use neutral typed values. Null means nil. Replace the values to match the scene you want to test.</p>
          <div id="warnings" class="muted"></div>
        </section>
        <section class="pane configuration" id="pane-live" hidden>
          <div id="live"><div class="section-bar"><h2>Live mock state</h2></div><p class="muted">Edit the current session's values to exercise conditions and bindings.</p>
            <div class="record"><div class="section-bar field-heading"><label for="context">Context</label><button id="format-context" class="subtle">Format JSON</button></div><textarea id="context" rows="7" spellcheck="false" aria-describedby="context-json-error"></textarea><p id="context-json-error" class="error json-error" role="status"></p><button id="apply-context" data-step>Apply context</button></div>
            <div class="record"><div class="section-bar field-heading"><label for="locals">Locals</label><button id="format-locals" class="subtle">Format JSON</button></div><textarea id="locals" rows="7" spellcheck="false" aria-describedby="locals-json-error"></textarea><p id="locals-json-error" class="error json-error" role="status"></p><button id="apply-locals" data-step>Apply locals</button></div>
          </div>
        </section>
        <section class="pane configuration" id="pane-effects" hidden><div class="section-bar"><h2>Simulated effects</h2><span id="event-count" class="meta"></span></div><p class="muted">Events and action outcomes appear in delivery order.</p><div id="effects"><p class="muted">No effects yet.</p></div></section>
      </main>`,
    styles: fontStyles + `
      :root {
        color-scheme: light dark;
        --surface: var(--vscode-editor-background);
        --rule: var(--vscode-panel-border, var(--vscode-contrastBorder));
        --quiet: var(--vscode-descriptionForeground);
        --accent: var(--vscode-textLink-foreground);
        --tint: color-mix(in srgb, var(--vscode-foreground) 4%, var(--surface));
      }
      * { box-sizing: border-box; }
      [hidden] { display: none !important; }
      body { padding: 0; margin: 0; background: var(--surface); color: var(--vscode-foreground); font: var(--vscode-font-size) var(--vscode-font-family); line-height: 1.5; }
      h1, h2, h3, p { margin: 0; }
      h1 { font-size: 18px; font-weight: 600; letter-spacing: -.015em; }
      h2 { font-size: 14px; font-weight: 600; }
      h3 { font-size: 13px; font-weight: 600; }
      .header, .section-bar, .action-head, .session-bar { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
      .chrome { position: sticky; top: 0; z-index: 2; background: var(--surface); }
      .header { padding: 18px 20px 12px; flex-wrap: wrap; }
      .heading { min-width: 0; flex: 1 1 180px; }
      .file-path { font-size: 11px; overflow-wrap: anywhere; margin-top: 2px; }
      .muted, .meta { color: var(--quiet); }
      .meta { font-size: 11px; font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
      .session-bar { padding: 8px 20px; background: var(--tint); border-block: 1px solid var(--rule); font-size: 11px; color: var(--quiet); }
      .status-group { display: flex; gap: 7px; align-items: center; min-width: 0; overflow-wrap: anywhere; }
      .status-dot { flex: none; width: 7px; height: 7px; border-radius: 50%; background: var(--quiet); }
      body[data-status="active"] .status-dot { background: var(--vscode-testing-iconPassed, var(--accent)); }
      body[data-status="error"] .status-dot { background: var(--vscode-errorForeground); }
      .simulation { flex: none; font-size: 10px; }
      .tabs { display: flex; border-bottom: 1px solid var(--rule); padding: 0 20px; gap: 18px; overflow-x: auto; scroll-padding-inline: 20px; }
      .tabs button { flex: none; border: 0; border-bottom: 2px solid transparent; border-radius: 0; padding: 12px 2px 9px; color: var(--quiet); background: transparent; }
      .tabs button[aria-pressed="true"] { color: var(--vscode-foreground); border-bottom-color: var(--accent); font-weight: 600; }
      .tabs button:hover:not(:disabled) { color: var(--vscode-foreground); background: transparent; }
      .count { font-size: 10px; margin-left: 3px; font-variant-numeric: tabular-nums; }
      .workspace { padding: 22px 20px 28px; max-width: 1230px; margin: auto; }
      .pane { min-width: 0; }
      .conversation { display: grid; gap: 28px; grid-template-columns: minmax(0, 1fr); align-items: start; }
      .stage { display: grid; gap: 14px; min-width: 0; }
      .stage > .section-bar { min-height: 30px; }
      .empty { padding: 28px 16px; text-align: center; background: var(--tint); border: 1px solid var(--rule); border-radius: 7px; display: grid; justify-items: center; gap: 9px; }
      .empty p { color: var(--quiet); max-width: 38ch; }
      .actions { display: flex; align-items: center; gap: 7px; flex-wrap: wrap; }
      button, input, textarea, select { box-sizing: border-box; min-width: 0; color: var(--vscode-input-foreground); background: var(--vscode-input-background); border: 1px solid var(--vscode-input-border, var(--rule)); border-radius: 4px; padding: 7px 10px; font: inherit; }
      button { cursor: pointer; background: var(--vscode-button-secondaryBackground); color: var(--vscode-button-secondaryForeground); border-color: transparent; font-weight: 500; line-height: 1.35; }
      button:hover:not(:disabled) { background: var(--vscode-button-secondaryHoverBackground); }
      button.primary { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
      button.primary:hover:not(:disabled) { background: var(--vscode-button-hoverBackground); }
      button.subtle { background: transparent; color: var(--quiet); }
      button.subtle:hover:not(:disabled) { color: var(--vscode-foreground); background: var(--tint); }
      button:disabled { opacity: .5; cursor: default; }
      :is(button,input,textarea,select,summary):focus-visible { outline: 2px solid var(--vscode-focusBorder); outline-offset: 2px; }
      label { display: grid; gap: 6px; min-width: 0; font-size: 12px; font-weight: 600; }
      textarea { width: 100%; font: var(--vscode-editor-font-size) var(--vscode-editor-font-family); resize: vertical; line-height: 1.55; tab-size: 2; }
      input, select { height: 32px; }
      #line { padding: 20px; background: color-mix(in srgb, var(--speaker-color, var(--accent)) 6%, var(--surface)); border: 1px solid color-mix(in srgb, var(--speaker-color, var(--accent)) 24%, var(--rule)); border-radius: 8px; }
      .speaker-heading { display: flex; align-items: center; gap: 10px; margin-bottom: 13px; }
      #speaker-avatar { display: grid; place-items: center; flex: none; width: 30px; height: 30px; font-size: 11px; font-weight: 700; border-radius: 50%; background: color-mix(in srgb, var(--speaker-color, var(--accent)) 22%, var(--surface)); color: var(--vscode-foreground); }
      .speaker { font-size: 13px; font-weight: 600; overflow-wrap: anywhere; }
      .line-text { font-family: Georgia, "Times New Roman", serif; font-size: 17px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; }
      #text-id { margin-top: 14px; }
      #choices { display: grid; gap: 8px; }
      .choice { display: grid; grid-template-columns: 1fr auto; align-items: center; text-align: left; gap: 4px 12px; padding: 12px; border: 1px solid var(--rule); background: var(--surface); color: var(--vscode-foreground); }
      .choice::after { content: '→'; color: var(--accent); grid-column: 2; grid-row: 1; }
      .choice:hover:not(:disabled) { background: var(--tint); border-color: var(--vscode-focusBorder); }
      .choice span { overflow-wrap: anywhere; }
      .choice small { grid-column: 1 / -1; color: var(--quiet); }
      .choice:disabled { opacity: 1; color: var(--vscode-disabledForeground, var(--quiet)); }
      .choice:disabled::after { content: '×'; color: var(--quiet); }
      #action, #wait { display: grid; gap: 10px; padding: 16px; background: var(--tint); border: 1px solid var(--rule); border-radius: 7px; }
      #wait button { justify-self: start; }
      progress { width: 100%; height: 5px; accent-color: var(--vscode-progressBar-background); }
      .progression { padding: 3px 0; }
      .progression .primary { min-width: 104px; }
      .spacer { flex: 1; }
      .disclosure { min-width: 0; border-top: 1px solid var(--rule); padding-top: 8px; }
      summary { cursor: pointer; font-weight: 600; padding: 3px 0; color: var(--quiet); }
      .time-controls { display: flex; align-items: end; gap: 12px; flex-wrap: wrap; padding: 10px 0 2px; }
      .time-controls input[type=number] { width: 84px; font-variant-numeric: tabular-nums; }
      .check { display: flex; align-items: center; gap: 5px; font-weight: 400; }
      .check input { height: auto; accent-color: var(--vscode-button-background); }
      .transcript { min-width: 0; border-top: 1px solid var(--rule); padding-top: 18px; }
      .transcript ol { padding: 0; margin: 12px 0 0; list-style: none; max-height: 460px; overflow: auto; }
      .transcript li { position: relative; padding: 12px 0; border-bottom: 1px solid var(--rule); overflow-wrap: anywhere; }
      .transcript li:first-child { padding-top: 0; }
      .history-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; font-size: 12px; font-weight: 600; }
      .history-choice { color: var(--accent); }
      .transcript p { margin-top: 5px; }
      .history-head button { background: transparent; color: var(--quiet); padding: 3px 5px; font-size: 11px; }
      .configuration { max-width: 760px; display: grid; gap: 14px; margin: 0 auto; }
      .fields { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px; }
      .input-action { display: flex; align-items: center; gap: 6px; }
      .input-action input { width: 100%; }
      .field-heading { margin-top: 8px; flex-wrap: wrap; }
      #mock-json-error:empty, .json-error:empty { display: none; }
      textarea[aria-invalid=true] { border-color: var(--vscode-errorForeground); }
      #live { display: grid; gap: 14px; }
      .record { display: grid; gap: 8px; }
      .record button { justify-self: start; }
      pre { margin: 6px 0; white-space: pre-wrap; overflow-wrap: anywhere; font: 11px / 1.5 var(--vscode-editor-font-family); background: var(--vscode-textCodeBlock-background); padding: 10px; border-radius: 4px; }
      #effects { display: grid; gap: 0; }
      .effect { padding: 12px 0; border-bottom: 1px solid var(--rule); overflow-wrap: anywhere; }
      .effect strong { display: block; font-size: 12px; }
      .cue-details { display: grid; grid-template-columns: minmax(72px, auto) minmax(0, 1fr); gap: 5px 14px; margin: 8px 0 4px; font-size: 12px; }
      .cue-details dt { color: var(--quiet); }
      .cue-details dd { margin: 0; overflow-wrap: anywhere; }
      #voice-cue h3 { margin-top: 10px; }
      .effect small { color: var(--quiet); }
      #warnings p { margin-top: 6px; }
      .error { color: var(--vscode-errorForeground); white-space: pre-wrap; overflow-wrap: anywhere; }
      @media (min-width: 850px) { .conversation { grid-template-columns: minmax(0, 1fr) minmax(240px, .62fr); gap: 28px; } .transcript { border-top: 0; border-inline-start: 1px solid var(--rule); padding: 0 0 0 24px; } }
      @media (max-width: 420px) { .header { padding: 12px 14px; } .session-bar, .tabs { padding-inline: 14px; } .tabs { gap: 14px; } .workspace { padding: 16px 14px; } .fields { grid-template-columns: 1fr; } #line { padding: 16px; } }
    ` + MOCK_JSON_STYLES,
    script: `(${initializePlaytest.toString()})(vscode, ${jsonForHtml(fonts)}, ${installMockJsonEditor.toString()});`,
  });
}

function initializePlaytest(vscode, fonts, installJsonEditor) {
  const $ = id => document.getElementById(id);
  const list = value => Array.isArray(value) ? value : [];
  const el = (tag, text, className) => {
    const node = document.createElement(tag);
    if (text !== undefined) node.textContent = text;
    if (className) node.className = className;
    return node;
  };
  const loadedFonts = new Map(fonts.map(font => [font.font, font.name]));
  let previousLine;
  function fontText(element, text, font, presentation) {
    element.style.fontFamily = loadedFonts.has(font) ? loadedFonts.get(font) + ", Georgia, serif" : "";
    const runs = list(presentation?.runs).filter(run => run.font && Number.isInteger(run.startByte) && Number.isInteger(run.endByte));
    if (!runs.length || presentation.text !== text) {
      element.textContent = text;
      return;
    }
    const bytes = new TextEncoder().encode(text);
    const decoder = new TextDecoder();
    let cursor = 0;
    const fragments = [];
    for (const run of runs) {
      const start = run.startByte - 1;
      const end = run.endByte;
      if (start < cursor || end <= start || end > bytes.length) continue;
      if (start > cursor) fragments.push(document.createTextNode(decoder.decode(bytes.subarray(cursor, start))));
      const span = el("span", decoder.decode(bytes.subarray(start, end)));
      if (loadedFonts.has(run.font)) span.style.fontFamily = loadedFonts.get(run.font) + ", Georgia, serif";
      if (run.emphasis) span.style.fontWeight = "bold";
      if (list(run.styles).includes("thought")) span.style.fontStyle = "italic";
      fragments.push(span);
      cursor = end;
    }
    if (cursor < bytes.length) fragments.push(document.createTextNode(decoder.decode(bytes.subarray(cursor))));
    element.replaceChildren(...fragments);
  }
  const mockEditor = installJsonEditor($("mock"), $("format-mock"), $("mock-json-error"));
  const recordEditors = Object.fromEntries(["context", "locals"].map(kind => [kind, installJsonEditor($(kind), $("format-" + kind), $(kind + "-json-error"))]));
  let busy = true;
  let stale = false;
  let current;
  let description;
  let count = 0;
  let described = false;
  let sessionEntry;
  let requestedEntry;
  const status = (message, tone = "neutral") => {
    $("session-status").textContent = message;
    document.body.dataset.status = tone;
  };
  const paneButtons = [...document.querySelectorAll(".tabs [data-pane]")];
  function selectPane(pane) {
    for (const button of paneButtons) {
      const selected = button.dataset.pane === pane;
      button.setAttribute("aria-pressed", String(selected));
      $("pane-" + button.dataset.pane).hidden = !selected;
    }
  }
  document.querySelectorAll("[data-pane]").forEach(button => {
    button.addEventListener("click", () => selectPane(button.dataset.pane));
  });
  const step = value => {
    if (busy || stale || !current) return;
    busy = true;
    controls();
    vscode.postMessage({ command: "step", step: value });
  };
  function controls() {
    const snapshot = current?.snapshot;
    const live = !!snapshot && !busy && !stale;
    const state = snapshot?.state;
    const suspended = snapshot?.suspended;
    const active = ["waiting","awaiting_advance","awaiting_choice","awaiting_action"].includes(state);
    $("start").disabled = busy || !description;
    $("start").textContent = current ? "Restart" : "Start session";
    $("empty-stage").hidden = !!current;
    $("empty-stage-title").textContent = busy ? "Preparing playtest…" : "Start a conversation";
    $("empty-stage-description").textContent = busy ? (requestedEntry ? "Starting from " + requestedEntry : "Loading dialogue entries.") : "Choose the entry, locale and mock values in Setup, then start the session.";
    $("empty-stage-setup").hidden = busy;
    $("progression").hidden = !active;
    $("time-panel").hidden = !["awaiting_advance", "waiting"].includes(state);
    $("advance").hidden = state !== "awaiting_advance";
    $("reveal").hidden = state !== "awaiting_advance";
    $("reset-mock").disabled = busy || !description;
    $("format-mock").disabled = busy || !description;
    $("advance").disabled = !live || suspended || state !== "awaiting_advance";
    $("reveal").disabled = !live || suspended || state !== "awaiting_advance";
    $("tick").disabled = !live || suspended || !["awaiting_advance","waiting"].includes(state);
    $("finish-wait").disabled = !live || suspended || state !== "waiting";
    $("suspend").disabled = !live || suspended || !active;
    $("suspend").hidden = !!suspended;
    $("resume").disabled = !live || !suspended;
    $("resume").hidden = !suspended;
    $("stop").disabled = !live || !active;
    $("apply-locale").disabled = !live;
    $("apply-context").disabled = !live || !description?.hasContext;
    $("apply-locals").disabled = !live || !description?.hasContext;
    for (const control of $("choices").querySelectorAll("button")) control.disabled = !live || suspended || control.dataset.enabled !== "true";
    for (const id of ["success","failure","pending","reject","cancel-action"]) $(id).disabled = !live || suspended || state !== "awaiting_action";
    $("source").disabled = busy || stale;
  }
  function configure(next) {
    const pristine = !described || ($("mock").value === description?.defaultMock && next.defaultMock !== description?.defaultMock);
    description = next;
    const old = $("entry").value;
    $("entry").replaceChildren(...description.entries.map(entry => {
      const option = el("option",entry);
      option.value = entry;
      return option;
    }));
    if (description.entries.includes(old)) $("entry").value = old;
    $("locales").replaceChildren(...description.locales.map(locale => { const option = el("option"); option.value = locale; return option; }));
    if (pristine) mockEditor.reset(description.defaultMock);
    if (!described) {
      $("locale").value = description.defaultLocale;
      described = true;
    }
    $("live-tab").hidden = !description.hasContext;
    $("warnings").replaceChildren(...description.warnings.map(warning => el("p",warning)));
  }
  function render(result) {
    if (result.stepCount === 0) {
      previousLine = undefined;
      sessionEntry = requestedEntry;
    }
    current = result.playtest;
    count = result.stepCount;
    const snapshot = current.snapshot;
    const node = snapshot.node;
    const state = snapshot.state;
    $("document-id").textContent = [snapshot.documentId || "Starting document", sessionEntry && "Started at " + sessionEntry].filter(Boolean).join(" · ");
    $("state").textContent = ({ awaiting_advance:"Dialogue line", awaiting_choice:"Make a choice", awaiting_action:"Host action", waiting:"Timed wait", completed:"Conversation complete", cancelled:"Session cancelled", faulted:"Playtest stopped" })[state] || state;
    $("source").hidden = !result.activeSource;
    const previous = list(current.transcript?.entries).filter(row => row.kind !== "choice").at(-1);
    if (state === "awaiting_advance") previousLine = node;
    const displayed = state === "awaiting_choice" ? (previousLine?.textId === previous?.textId ? previousLine : previous) : node;
    $("line").hidden = !displayed || !["awaiting_advance", "awaiting_choice"].includes(state);
    const speaker = displayed?.speaker || "Narration";
    $("speaker").textContent = speaker;
    $("speaker-avatar").textContent = speaker.trim().split(/\s+/).slice(0, 2).map(part => Array.from(part)[0] || "").join("").toUpperCase();
    $("line").style.setProperty("--speaker-color",/^#[0-9a-f]{6}$/i.test(current.speakerColor || "") ? current.speakerColor : "var(--vscode-textLink-foreground)");
    fontText($("text"), displayed?.text || "", displayed?.font, displayed?.presentation);
    $("text-id").textContent = displayed?.textId || "";
    $("wait").hidden = state !== "waiting";
    if (snapshot.wait) {
      $("wait-progress").max = Math.max(snapshot.wait.duration,0.001);
      $("wait-progress").value = snapshot.wait.elapsed;
      $("wait-time").textContent = snapshot.wait.remaining.toFixed(2)+" seconds remaining";
    }
    $("choices").hidden = state !== "awaiting_choice";
    $("choices").replaceChildren(...list(node?.options).map(option => {
      const button = el("button",undefined,"choice");
      button.dataset.enabled = String(option.enabled !== false);
      const text = el("span");
      fontText(text, option.text, option.font, option.presentation);
      button.append(text);
      if (option.reason) {
        const reason = el("small");
        fontText(reason, option.reason, option.font, option.reasonPresentation);
        button.append(reason);
      }
      button.addEventListener("click",()=>step({kind:"choose",id:option.id}));
      return button;
    }));
    $("action").hidden = state !== "awaiting_action";
    const action = snapshot.action;
    if (action) {
      $("action-name").textContent = action.name;
      $("action-status").textContent = action.status === "pending" ? "Simulated pending" : "Ready";
      $("payload-details").hidden = current.actionPayload === undefined;
      $("action-payload").textContent = JSON.stringify(current.actionPayload,null,2);
      const pending = action.status === "pending";
      $("pending").hidden = pending;
      $("reject").hidden = !pending;
      $("cancel-action").hidden = !pending;
    }
    $("fault").hidden = !snapshot.issue;
    $("fault").textContent = snapshot.issue?.message || snapshot.issue?.code || "";
    $("voice").hidden = !node?.voice && !node?.speech;
    $("voice-cue").replaceChildren(...[["Voice cue", node?.voice], ["Speech profile", node?.speech]]
      .filter(([, value]) => value).flatMap(([label, value]) => {
        const details = el("dl", undefined, "cue-details");
        for (const [key, field] of Object.entries(value)) {
          const name = key.replace(/([A-Z])/g, " $1");
          details.append(el("dt", name[0].toUpperCase() + name.slice(1)), el("dd", typeof field === "object" ? JSON.stringify(field) : String(field)));
        }
        return [el("h3", label), details];
      }));
    recordEditors.context.reset(JSON.stringify(current.context,null,2));
    recordEditors.locals.reset(JSON.stringify(current.locals,null,2));
    $("locale").value = snapshot.locale || $("locale").value;
    const history = list(current.transcript?.entries);
    $("history-empty").hidden = history.length > 0;
    $("history-count").textContent = history.length+(history.length === 1 ? " entry" : " entries")+(current.transcript?.dropped ? " · "+current.transcript.dropped+" dropped" : "");
    $("history").replaceChildren(...history.map(row => {
      const item = el("li");
      const header = el("div",undefined,"history-head"+(row.kind==="choice"?" history-choice":""));
      header.append(el("span",row.kind==="choice"?"Choice":row.speaker||"Narration"));
      if (result.transcriptSources?.[row.textId]) {
        const button = el("button","Source");
        button.addEventListener("click",()=>vscode.postMessage({command:"transcriptSource",id:row.textId}));
        header.append(button);
      }
      item.append(header,el("p",row.text));
      return item;
    }));
    $("history").scrollTop = $("history").scrollHeight;
    $("event-count").textContent = current.eventCount+(current.eventCount === 1 ? " event" : " events");
    $("effects-count").textContent = String(list(current.events).length + list(current.actions).length);
    $("effects").replaceChildren(...[
      ...list(current.events).map(event => ({ label:"Event · "+event.name, detail:event.documentId||"", value:event.payload, sequence:event.sequence })),
      ...list(current.actions).map(action => ({ label:"Mock action · "+(action.name||"Settlement"), detail:action.outcome, value:action.payload, sequence:action.sequence })),
    ].sort((left,right)=>left.sequence-right.sequence).map(effect => {
      const card=el("div",undefined,"effect");
      card.append(el("strong",effect.label),el("small",effect.detail));
      if (effect.value !== undefined) card.append(el("pre",JSON.stringify(effect.value,null,2)));
      return card;
    }));
    if (!$("effects").children.length) $("effects").append(el("p","No effects yet.","muted"));
    status((snapshot.suspended?"Paused · ":"")+(snapshot.locale ? snapshot.locale+" · " : "")+count+" / "+description.stepLimit+" steps"+(current.accepted===false?" · Runtime did not advance":""), snapshot.issue ? "error" : "active");
    controls();
  }
  function start() {
    if (busy || !description) return;
    if (!mockEditor.format()) return;
    busy = true;
    stale = false;
    requestedEntry = $("entry").value;
    controls();
    selectPane("play");
    status("Starting session…");
    vscode.postMessage({command:"start",entry:$("entry").value,locale:$("locale").value,mock:$("mock").value});
  }
  function applyRecord(kind) {
    if (!recordEditors[kind].format()) return;
    try {
      const value = JSON.parse($(kind).value);
      step({kind,value});
    } catch (error) { status(error.message); }
  }
  $("reset-mock").addEventListener("click",()=>{if(description)mockEditor.reset(description.defaultMock)});
  $("reload").addEventListener("click",()=>{busy=true;controls();vscode.postMessage({command:"reload"})});
  $("start").addEventListener("click",start);
  $("advance").addEventListener("click",()=>step({kind:"advance"}));
  $("reveal").addEventListener("click",()=>step({kind:"tick",seconds:0,revealed:true}));
  $("tick").addEventListener("click",()=>step({kind:"tick",seconds:Number($("seconds").value),revealed:$("revealed").checked}));
  $("finish-wait").addEventListener("click",()=>step({kind:"tick",seconds:current.snapshot.wait.remaining,revealed:false}));
  $("apply-locale").addEventListener("click",()=>step({kind:"locale",locale:$("locale").value}));
  $("apply-context").addEventListener("click",()=>applyRecord("context"));
  $("apply-locals").addEventListener("click",()=>applyRecord("locals"));
  $("suspend").addEventListener("click",()=>step({kind:"suspend"}));
  $("resume").addEventListener("click",()=>step({kind:"resume"}));
  $("stop").addEventListener("click",()=>step({kind:"cancel"}));
  for (const [id,outcome] of [["success","success"],["failure","failure"],["pending","pending"],["reject","reject"],["cancel-action","cancel"]]) {
    $(id).addEventListener("click",()=>step({kind:"action",outcome}));
  }
  $("source").addEventListener("click",()=>vscode.postMessage({command:"source"}));
  window.addEventListener("message",event=>{
    const message=event.data;
    if(message.command==="loading"){busy=true;controls();return}
    if(message.command==="stale"){busy=false;stale=true;status(message.message,"error");controls();return}
    if(message.command==="error"){busy=false;status(message.message,"error");if(!current)selectPane("setup");controls();return}
    if(message.command==="description"){
      busy=false;stale=false;current=undefined;
      previousLine = undefined;
      sessionEntry = undefined;
      requestedEntry = message.initial?.entry;
      configure(message.description);
      if (message.initial) {
        $("entry").value = message.initial.entry;
        if (message.initial.locale) $("locale").value = message.initial.locale;
        if (typeof message.initial.mock === "string") mockEditor.reset(message.initial.mock);
      }
      $("state").textContent="Ready";
      for(const id of ["line","wait","choices","action","voice","fault","source"]) $(id).hidden=true;
      $("document-id").textContent="";
      $("history").replaceChildren();$("effects").replaceChildren(el("p","No effects yet.","muted"));
      $("history-count").textContent="";$("event-count").textContent="";$("effects-count").textContent="";
      $("history-empty").hidden=false;
      selectPane(message.initial ? "play" : "setup");
      if (message.initial) { busy=true; status("Starting playtest…"); }
      else status("Ready to start");
      controls();return
    }
    if(message.command==="state"){busy=false;stale=false;configure(message.state.description);render(message.state)}
  });
  vscode.postMessage({command:"ready"});
}

module.exports = { playtestHtml };
