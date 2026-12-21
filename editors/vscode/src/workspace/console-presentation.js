"use strict";

const { webviewDocument } = require("../shared/webview");

function consoleHtml(webview) {
  return webviewDocument(webview, {
    title: "Tua Game Console",
    body: `
      <header class="toolbar">
        <label class="session-control"><span class="sr-only">Session</span><select id="session"><option value="">All sessions</option></select></label>
        <label class="scope-control"><span class="sr-only">Scope</span><select id="scope"><option value="">All scopes</option></select></label>
        <input id="search" type="search" placeholder="Search messages or fields" aria-label="Search messages or fields">
        <button id="open-log" type="button" title="Open a saved log in Game Console">Open log…</button>
        <button id="restart" type="button" title="Restart selected run" hidden>Restart</button>
        <button id="stop" type="button" disabled>Stop</button>
      </header>
      <div class="filterbar">
        <div id="levels" role="group" aria-label="Severity filters"></div>
        <div class="tools"><button id="collapse" aria-pressed="true" title="Collapse consecutive duplicates">Collapse</button>
          <button id="follow" aria-pressed="true" title="Follow new output">Follow</button>
          <button id="clear" title="Clear displayed session">Clear</button>
          <details class="more"><summary aria-label="More console actions">⋯</summary><div>
            <button id="copy-all">Copy filtered output</button><button id="export">Export filtered log…</button>
            <button id="export-session" disabled>Export selected session…</button>
            <button id="export-selected" disabled>Export selected message…</button>
          </div></details>
        </div>
      </div>
      <div id="saved-log-banner" class="saved-log-banner" hidden>
        <span id="saved-log-description"></span><button id="open-original">Open original</button>
      </div>
      <div id="statusline" class="statusline" hidden><span id="status"></span><button id="new-messages" hidden>New messages ↓</button></div>
      <p id="announcement" class="sr-only" role="status" aria-atomic="true"></p>
      <main id="layout" class="layout">
        <section class="stream" aria-label="Game output">
          <div class="columns" aria-hidden="true"><span>Time</span><span>Level</span><span>Scope</span><span>Message</span><span>Source</span></div>
          <p id="list-help" class="sr-only">Use arrow keys to select messages, Home and End to jump, Enter to open source, Space to focus details, or type to search. Escape closes details.</p>
          <div id="list" tabindex="0" role="listbox" aria-label="Game messages" aria-describedby="list-help"><div id="space" aria-hidden="true"></div><div id="rows" role="presentation"></div></div>
          <div id="empty" class="empty">Run a Tua project to see its output.</div>
        </section>
        <div id="split" role="separator" aria-label="Message details width" aria-orientation="vertical" aria-controls="detail" aria-valuemin="25" aria-valuemax="65" aria-valuenow="40" tabindex="0" hidden></div>
        <aside id="detail" class="detail" aria-labelledby="detail-title" hidden>
          <div class="detail-header"><h2 id="detail-title">Message</h2><button id="close-detail" aria-label="Close details">×</button></div>
          <div class="detail-actions"><button id="open-source" class="primary">Open source</button><button id="copy">Copy</button><button id="debug">Debug view</button></div>
          <p id="detail-meta"></p>
          <pre id="message-text" class="message-text"></pre>
          <section id="event-fields" hidden>
            <div class="field-header"><h3>Fields</h3><button id="copy-fields">Copy fields</button></div>
            <p id="event-issues" role="status" hidden></p>
            <table id="fields-table" aria-label="Event fields"><thead><tr><th scope="col">Field</th><th scope="col">Value</th></tr></thead><tbody id="fields-body"></tbody></table>
            <p id="fields-empty" hidden>No fields recorded.</p>
          </section>
          <section id="explanation" hidden><h3>What happened?</h3><p id="cause"></p><p id="failure-evidence" hidden></p><p id="action"></p><div class="detail-actions"><button id="fix">Show code actions</button><button id="problems">Problems</button><button id="api-reference" hidden>LÖVE API reference</button><button id="copy-context">Copy error context</button></div><ul id="diagnostics"></ul></section>
          <section id="source-context" hidden><h3>Source</h3><p id="source-note"></p><div id="source-lines" class="source-lines"></div></section>
          <section id="stack" hidden><h3>Call stack</h3><ol id="frames"></ol></section>
          <details id="raw-details"><summary>Raw output</summary><pre id="raw"></pre></details>
        </aside>
      </main>
    `,
    styles: `
      :root { color-scheme: light dark; --rule: var(--vscode-panel-border); --muted: var(--vscode-descriptionForeground); --bg: var(--vscode-editor-background); --row-height: 27px; --detail-width: 40%; }
      * { box-sizing: border-box; }
      [hidden] { display: none !important; }
      body { margin:0; height:100vh; min-width:0; overflow:hidden; display:flex; flex-direction:column; color:var(--vscode-foreground); background:var(--bg); font:var(--vscode-font-size) var(--vscode-font-family); }
      button,input,select { font:inherit; min-width:0; border:1px solid var(--vscode-input-border, transparent); border-radius:3px; color:var(--vscode-input-foreground); background:var(--vscode-input-background); }
      button { cursor:pointer; padding:4px 8px; background:transparent; color:var(--vscode-foreground); border-color:transparent; white-space:nowrap; }
      button:hover:not(:disabled),summary:hover { background:var(--vscode-toolbar-hoverBackground,var(--vscode-list-hoverBackground)); }
      button:disabled { color:var(--vscode-disabledForeground); cursor:default; }
      button:focus-visible, input:focus-visible, select:focus-visible, summary:focus-visible, [tabindex]:focus-visible { outline:1px solid var(--vscode-focusBorder); outline-offset:-1px; }
      button.primary { background:var(--vscode-button-background); color:var(--vscode-button-foreground); }
      button.primary:hover { background:var(--vscode-button-hoverBackground); }
      .sr-only { position:absolute; width:1px; height:1px; overflow:hidden; clip-path:inset(50%); }
      .toolbar,.filterbar { display:flex; align-items:center; flex-wrap:wrap; gap:6px; padding:6px 10px; border-bottom:1px solid var(--rule); }
      .toolbar { min-height:38px; }
      .toolbar select,.toolbar input { height:26px; padding:3px 6px; width:100%; }
      .session-control { flex:1 1 160px; max-width:300px; min-width:110px; }
      .scope-control { flex:0 1 126px; min-width:90px; }
      #search { flex:2 1 140px; width:auto; }
      #stop { color:var(--vscode-errorForeground); }
      #open-log { color:var(--vscode-textLink-foreground); }
      .saved-log-banner { display:flex; align-items:center; justify-content:space-between; gap:8px; padding:3px 10px; border-bottom:1px solid var(--rule); color:var(--muted); font-size:11px; }
      #saved-log-description { min-width:0; overflow-wrap:anywhere; line-height:1.4; }
      #open-original { color:var(--vscode-textLink-foreground); }
      #levels,.tools,.detail-actions { display:flex; align-items:center; gap:3px; flex-wrap:wrap; }
      .tools { margin-left:auto; }
      #levels button { font-size:11px; border:1px solid transparent; color:var(--muted); }
      #levels button[aria-pressed=true],.tools button[aria-pressed=true] { background:var(--vscode-list-inactiveSelectionBackground,var(--vscode-toolbar-hoverBackground)); color:var(--vscode-foreground); border-color:var(--rule); }
      #levels button[data-level=error] { color:var(--vscode-errorForeground); }
      #levels button[data-level=warn] { color:var(--vscode-editorWarning-foreground); }
      .more { position:relative; }
      .more summary { cursor:pointer; padding:4px 8px; list-style:none; border-radius:3px; }
      .more summary::-webkit-details-marker { display:none; }
      .more>div { position:absolute; right:0; top:100%; z-index:5; display:grid; background:var(--vscode-editorWidget-background,var(--bg)); border:1px solid var(--rule); padding:3px; box-shadow:0 3px 10px var(--vscode-widget-shadow); }
      .statusline { display:flex; justify-content:space-between; align-items:center; min-height:23px; padding:2px 10px; color:var(--muted); font-size:11px; border-bottom:1px solid var(--rule); }
      #new-messages { color:var(--vscode-textLink-foreground); }
      .layout { flex:1; display:grid; min-height:0; grid-template-columns:minmax(0,1fr); }
      .layout.details { grid-template-columns:minmax(0,1fr) 5px minmax(245px,var(--detail-width)); }
      .stream { position:relative; min-width:0; min-height:0; display:flex; flex-direction:column; container-type:inline-size; }
      .columns,.row { display:grid; grid-template-columns:88px 56px minmax(55px,92px) minmax(80px,1fr) minmax(72px,120px); gap:8px; align-items:center; padding:0 10px; }
      .columns { height:24px; flex:none; font-size:11px; color:var(--muted); border-bottom:1px solid var(--rule); }
      #list { flex:1; min-height:0; overflow:auto; position:relative; }
      #space { width:1px; }
      #rows { position:absolute; inset:0 0 auto; }
      .row { height:var(--row-height); font:12px var(--vscode-editor-font-family,monospace); cursor:default; border-bottom:1px solid color-mix(in srgb,var(--rule) 45%,transparent); }
      .row:hover { background:var(--vscode-list-hoverBackground); }
      #list:focus-visible .row.cursor { outline:1px solid var(--vscode-focusBorder); outline-offset:-1px; }
      .row[aria-selected=true] { background:var(--vscode-list-activeSelectionBackground); color:var(--vscode-list-activeSelectionForeground,var(--vscode-foreground)); }
      .row>span,.row>button { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; text-align:left; }
      .row .scope-prefix { display:none; color:var(--muted); }
      .row .time,.row .scope { color:var(--muted); }
      .row[aria-selected=true] .time,.row[aria-selected=true] .scope,.row[aria-selected=true] .scope-prefix,.row[aria-selected=true] .source { color:inherit; }
      .row .error { color:var(--vscode-errorForeground); font-weight:600; }
      .row .warn { color:var(--vscode-editorWarning-foreground); font-weight:600; }
      .row .debug,.row .trace { color:var(--vscode-descriptionForeground); }
      .row[aria-selected=true] .level { color:inherit; }
      .row .source { color:var(--vscode-textLink-foreground); padding:2px 0; font:inherit; }
      .row .source[data-available=false] { color:var(--muted); }
      .row .source[data-available=true] { cursor:pointer; }
      .row .source[data-available=true]:hover { text-decoration:underline; }
      .message { display:flex; align-items:center; min-width:0; }
      .message-body { min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
      .repeat { flex:none; font-size:11px; color:inherit; margin-left:5px; }
      .empty { position:absolute; top:42px; left:0; right:0; padding:24px; text-align:center; color:var(--muted); pointer-events:none; }
      #split { cursor:col-resize; background:var(--rule); touch-action:none; }
      #split:hover,#split:focus { background:var(--vscode-focusBorder); }
      .detail { min-width:0; min-height:0; overflow:auto; padding:12px; background:var(--vscode-sideBar-background,var(--bg)); }
      .detail-header { display:flex; align-items:center; justify-content:space-between; }
      h2,h3,p { margin:0; }
      h2 { font-size:14px; font-weight:600; }
      h3 { font-size:12px; margin:12px 0 7px; font-weight:600; }
      #detail-meta,#source-note { color:var(--muted); font-size:11px; margin:8px 0; overflow-wrap:anywhere; }
      pre { font:12px/1.5 var(--vscode-editor-font-family,monospace); white-space:pre-wrap; overflow-wrap:anywhere; user-select:text; margin:7px 0; }
      .field-header { display:flex; align-items:baseline; justify-content:space-between; gap:8px; }
      .field-header button { color:var(--vscode-textLink-foreground); }
      #event-issues { color:var(--vscode-editorWarning-foreground,var(--muted)); font-size:11px; line-height:1.5; margin:4px 0 8px; }
      #fields-empty { color:var(--muted); padding:7px 0; }
      #fields-table { width:100%; border-collapse:collapse; table-layout:fixed; border:1px solid var(--rule); background:var(--bg); text-align:left; }
      #fields-table th { color:var(--muted); font-size:11px; font-weight:500; background:var(--vscode-sideBar-background,var(--bg)); }
      #fields-table th,#fields-table td { border-bottom:1px solid var(--rule); padding:6px 8px; overflow-wrap:anywhere; vertical-align:top; }
      #fields-table th:first-child { width:44%; }
      #fields-table td { font:12px/1.45 var(--vscode-editor-font-family,monospace); user-select:text; }
      .field-type { display:block; color:var(--muted); font:10px var(--vscode-font-family); margin-top:2px; }
      .field-value { white-space:pre-wrap; }
      .field-value[data-type="string"] { color:var(--vscode-debugTokenExpression-string,var(--vscode-foreground)); }
      .field-value[data-type="number"] { color:var(--vscode-debugTokenExpression-number,var(--vscode-foreground)); }
      .field-value[data-type="boolean"] { color:var(--vscode-debugTokenExpression-boolean,var(--vscode-foreground)); }
      .field-value[data-type="null"] { color:var(--muted); }
      .message-text,.source-lines { padding:9px; background:var(--vscode-editor-background); border:1px solid var(--rule); border-radius:4px; }
      .source-lines { font:12px/1.5 var(--vscode-editor-font-family,monospace); overflow:auto; }
      .source-row { display:flex; gap:10px; white-space:pre; }
      .source-row span:first-child { min-width:3ch; text-align:right; color:var(--muted); }
      .source-row.active { background:var(--vscode-editor-lineHighlightBackground,var(--vscode-list-hoverBackground)); }
      #frames { margin:0; padding:0; list-style:none; }
      #frames li { border-bottom:1px solid var(--rule); padding:5px 0; overflow-wrap:anywhere; font:11px/1.5 var(--vscode-editor-font-family,monospace); }
      #frames button { color:var(--vscode-textLink-foreground); padding:2px 0; display:block; text-align:left; white-space:normal; }
      #cause,#action,#failure-evidence { line-height:1.5; margin:6px 0; }
      #failure-evidence { color:var(--muted); font-size:11px; }
      #diagnostics { padding-left:18px; overflow-wrap:anywhere; }
      #raw-details { margin-top:12px; color:var(--muted); }
      #raw-details pre { color:var(--vscode-foreground); }
      @container (max-width:610px) {
        .columns,.row { grid-template-columns:76px 52px minmax(90px,1fr) minmax(66px,95px); gap:5px; padding-inline:6px; }
        .columns span:nth-child(3), .row .scope { display:none; }
        .row .scope-prefix { display:inline; }
      }
      @container (max-width:380px) {
        .columns,.row { grid-template-columns:44px minmax(90px,1fr) minmax(56px,80px); font-size:11px; }
        .columns span:first-child, .row .time { display:none; }
      }
      @media(max-width:750px) {
        .layout.details { grid-template-columns:minmax(0,1fr); grid-template-rows:minmax(0,0.8fr) minmax(0,1.2fr); }
        #split { display:none; }
        .detail { border-top:1px solid var(--rule); }
      }

    `,
    script: `(${initializeConsole.toString()})(vscode);`,
  });
}

function initializeConsole(vscode) {
  const $ = id => document.getElementById(id);
  const records = new Map();
  let rows = [], selected, cursorId, filters = {}, target, follow = true, unread = 0, searchTimer, renderFrame;
  let filterSignature, lastEviction = 0, restoringFocus = false;
  const levels = ["trace", "debug", "info", "warn", "error"];
  const labels = { trace: "Trace", debug: "Debug", info: "Info", warn: "Warn", error: "Error" };
  const height = 27;
  const send = (type, data = {}) => vscode.postMessage({ type, ...data });
  function element(tag, text, className) {
    const node = document.createElement(tag);
    if (text != null) node.textContent = text;
    if (className) node.className = className;
    return node;
  }
  function options(select, items, value) {
    const signature = JSON.stringify(items);
    if (select.dataset.signature !== signature) {
      select.dataset.signature = signature;
      select.replaceChildren(...items.map(item => {
        const option = element("option", item.label);
        option.value = item.id;
        return option;
      }));
    }
    select.value = value || "";
    select.title = select.selectedOptions[0]?.textContent || "";
  }
  function updateFilters(pin = false) {
    clearTimeout(searchTimer);
    searchTimer = undefined;
    filters.search = $("search").value;
    send("filter", { filters, pin });
  }
  function setFollow(value) {
    follow = value;
    $("follow").setAttribute("aria-pressed", String(value));
    if (value) { unread = 0; $("list").scrollTop = $("list").scrollHeight; }
    $("new-messages").hidden = unread === 0;
    $("statusline").hidden = unread === 0 && !$("status").dataset.dropped;
    $("new-messages").textContent = unread + " new messages ↓";
  }
  function select(id, scroll = false) {
    if (!records.has(id)) return;
    selected = id;
    cursorId = id;
    $("export-selected").disabled = false;
    $("detail").hidden = false;
    $("split").hidden = false;
    $("layout").classList.add("details");
    if (scroll) {
      const y = rows.findIndex(row => row.id === id) * height;
      if (y < $("list").scrollTop) $("list").scrollTop = y;
      else if (y + height > $("list").scrollTop + $("list").clientHeight) $("list").scrollTop = y + height - $("list").clientHeight;
    }
    $("message-text").textContent = records.get(id).rawText || records.get(id).text;
    $("detail-title").textContent = records.get(id).failure === "test" ? "Test failure" : records.get(id).failure ? "Runtime failure" : records.get(id).event ? "Event" : "Message";
    for (const section of ["source-context", "stack", "explanation", "raw-details", "event-fields"]) $(section).hidden = true;
    $("open-source").disabled = true;
    $("debug").hidden = true;
    send("select", { id });
    render();
  }
  function render() {
    if (renderFrame !== undefined) return;
    renderFrame = requestAnimationFrame(() => {
      renderFrame = undefined;
      const start = Math.max(0, Math.floor($("list").scrollTop / height) - 6);
      const end = Math.min(rows.length, start + Math.ceil($("list").clientHeight / height) + 13);
      $("space").style.height = rows.length * height + "px";
      $("rows").style.transform = `translateY(${start * height}px)`;
      $("rows").replaceChildren(...rows.slice(start, end).map((row, index) => {
        const item = element("div", null, "row");
        item.id = "record-" + row.id;
        item.setAttribute("role", "option");
        item.setAttribute("aria-selected", String(row.id === selected));
        item.classList.toggle("cursor", row.id === cursorId);
        item.setAttribute("aria-posinset", String(start + index + 1));
        item.setAttribute("aria-setsize", String(rows.length));
        item.setAttribute("aria-label", [row.text.slice(0, 200), row.severity, row.module, row.source,
          row.count > 1 ? row.count + " occurrences" : "", row.session].filter(Boolean).join(" · "));
        item.title = row.text;
        const timestamp = row.time == null ? undefined : new Date(row.time);
        const time = element("span", timestamp ? timestamp.toLocaleTimeString([], { hour12: false }) : "—", "time");
        time.title = timestamp ? timestamp.toLocaleString() + "." + String(row.time % 1000).padStart(3, "0") : "Timestamp unavailable";
        const level = element("span", row.severity.toUpperCase(), "level " + row.severity);
        const scope = element("span", row.module, "scope");
        const message = element("span", null, "message");
        const body = element("span", null, "message-body");
        if (row.module !== "game") body.append(element("span", "[" + row.module + "] ", "scope-prefix"));
        body.append(document.createTextNode(row.text));
        message.append(body);
        if (row.count > 1) message.append(element("span", "×" + row.count, "repeat"));
        // A listbox option has no nested keyboard controls. Enter or the
        // details pane opens source, while the visible path remains clickable.
        const source = element("span", row.source || "—", "source");
        source.dataset.available = String(!!row.source);
        if (row.source) source.addEventListener("click", event => {
          event.stopPropagation();
          send("open", { id: row.id });
        });
        item.append(time, level, scope, message, source);
        item.addEventListener("click", () => { setFollow(false); select(row.id, true); $("list").focus({ preventScroll: true }); });
        return item;
      }));
      if (cursorId && $("record-" + cursorId)) $("list").setAttribute("aria-activedescendant", "record-" + cursorId);
      else $("list").removeAttribute("aria-activedescendant");
    });
  }
  $("list").addEventListener("scroll", () => {
    if (follow && $("list").scrollHeight - $("list").scrollTop - $("list").clientHeight > height * 2) setFollow(false);
    render();
  }, { passive: true });
  new ResizeObserver(render).observe($("list"));
  function focusList() {
    if (!rows.length || restoringFocus) return;
    setFollow(false);
    if (!cursorId || !records.has(cursorId)) select(rows[Math.min(rows.length - 1, Math.floor($("list").scrollTop / height))].id, true);
    else if (!$("record-" + cursorId)) select(cursorId, true);
  }
  $("list").addEventListener("focus", focusList);
  $("list").addEventListener("keydown", event => {
    if (event.key === "Enter" && cursorId) {
      event.preventDefault();
      if (records.get(cursorId)?.source) send("open", { id: cursorId });
      else {
        if (!selected) select(cursorId);
        $("copy").focus();
      }
      return;
    }
    if (event.key === " " && cursorId) {
      event.preventDefault();
      if (!selected) select(cursorId);
      ($("open-source").disabled ? $("copy") : $("open-source")).focus();
      return;
    }
    if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
      event.preventDefault();
      $("search").focus();
      $("search").value = event.key;
      $("search").dispatchEvent(new Event("input"));
      return;
    }
    if (!["ArrowDown", "ArrowUp", "Home", "End", "PageDown", "PageUp"].includes(event.key)) return;
    event.preventDefault();
    setFollow(false);
    const index = rows.findIndex(row => row.id === cursorId);
    const page = Math.max(1, Math.floor($("list").clientHeight / height));
    const offset = { ArrowDown: 1, ArrowUp: -1, PageDown: page, PageUp: -page }[event.key];
    const next = event.key === "Home" ? 0 : event.key === "End" ? rows.length - 1 : Math.max(0, Math.min(rows.length - 1, index + offset));
    if (rows[next]) select(rows[next].id, true);
  });
  $("session").addEventListener("change", () => { filters.session = $("session").value || undefined; updateFilters(true); });
  $("scope").addEventListener("change", () => { filters.module = $("scope").value || undefined; updateFilters(); });
  $("search").addEventListener("input", () => {
    filters.search = $("search").value;
    clearTimeout(searchTimer);
    searchTimer = setTimeout(updateFilters, 160);
  });
  $("collapse").addEventListener("click", () => { filters.collapse = filters.collapse === false; updateFilters(); });
  $("follow").addEventListener("click", () => setFollow(!follow));
  $("new-messages").addEventListener("click", () => setFollow(true));
  $("clear").addEventListener("click", () => send("clear"));
  for (const [id, type] of [["copy-all", "copyAll"], ["export", "export"], ["export-session", "exportSession"], ["export-selected", "exportSelected"]]) {
    $(id).addEventListener("click", () => {
      const more = document.querySelector(".more");
      more.open = false;
      more.querySelector("summary").focus();
      send(type);
    });
  }
  $("open-log").addEventListener("click", () => send("openLog"));
  $("open-original").addEventListener("click", () => send("openOriginal"));
  for (const id of ["stop", "restart"]) $(id).addEventListener("click", () => {
    send(id, { session: target?.id });
    $("session").focus();
  });
  for (const [id, type] of [["open-source", "open"], ["copy", "copy"], ["copy-context", "copyContext"], ["copy-fields", "copyFields"], ["debug", "debug"], ["fix", "fix"], ["problems", "problems"], ["api-reference", "apiReference"]]) {
    $(id).addEventListener("click", () => { if (selected) send(type, { id: selected }); });
  }
  function closeDetail(restoreFocus = false) {
    const focusWasInside = $("detail").contains(document.activeElement) || document.activeElement === $("split");
    selected = undefined;
    if (!records.has(cursorId)) cursorId = rows[0]?.id;
    $("export-selected").disabled = true;
    $("detail").hidden = true;
    $("split").hidden = true;
    $("layout").classList.remove("details");
    send("select", {});
    if (restoreFocus || focusWasInside) {
      restoringFocus = true;
      $("list").focus({ preventScroll: true });
      restoringFocus = false;
    }
    render();
  }
  $("close-detail").addEventListener("click", () => closeDetail(true));
  document.addEventListener("keydown", event => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
      event.preventDefault();
      $("search").focus();
      $("search").select();
    } else if (event.key === "Escape") {
      const more = document.querySelector(".more");
      if (more.open) {
        event.preventDefault();
        more.open = false;
        more.querySelector("summary").focus();
      } else if (document.activeElement === $("search") && $("search").value) {
        event.preventDefault();
        $("search").value = "";
        updateFilters();
      } else if (!$("detail").hidden) {
        event.preventDefault();
        closeDetail(true);
      }
    }
  });
  const splitter = $("split");
  function minimumWidth() {
    return Math.max(25, Math.ceil(245 / Math.max(1, $("layout").clientWidth) * 100));
  }
  function updateSplitter() {
    if (splitter.hidden || splitter.clientWidth === 0) return;
    const percent = Math.round($("detail").clientWidth / $("layout").clientWidth * 100);
    splitter.setAttribute("aria-valuemin", String(minimumWidth()));
    splitter.setAttribute("aria-valuenow", String(percent));
    splitter.setAttribute("aria-valuetext", percent + "% for details");
  }
  function width(value) {
    $("layout").style.setProperty("--detail-width", Math.min(65, Math.max(minimumWidth(), value)) + "%");
    updateSplitter();
  }
  new ResizeObserver(updateSplitter).observe($("detail"));
  splitter.addEventListener("pointerdown", event => { splitter.setPointerCapture(event.pointerId); });
  splitter.addEventListener("pointermove", event => {
    if (!splitter.hasPointerCapture(event.pointerId)) return;
    const bounds = $("layout").getBoundingClientRect();
    width((bounds.right - event.clientX) / bounds.width * 100);
  });
  splitter.addEventListener("keydown", event => {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
    event.preventDefault();
    const current = $("detail").clientWidth / $("layout").clientWidth * 100;
    width(event.key === "Home" ? minimumWidth() : event.key === "End" ? 65 : current + (event.key === "ArrowLeft" ? 4 : -4));
  });
  function renderDetail(data) {
    if (data.id !== selected) return;
    $("detail-title").textContent = data.failure === "exception" ? "Debugger exception" : data.failure === "test" ? "Test failure" : data.failure ? (data.module === "build" ? "Build failure" : "Runtime failure") : data.severity.toUpperCase() + (data.event ? " event" : " message");
    const count = records.get(selected)?.count || 1;
    $("detail-meta").textContent = [data.module, data.sourceLabel, data.sequence ? "#" + data.sequence : "",
      count > 1 ? count + " occurrences" : "", data.truncated ? "Truncated" : ""].filter(Boolean).join(" · ");
    $("message-text").textContent = records.get(selected)?.rawText || data.raw;
    $("event-fields").hidden = !data.event;
    $("event-issues").hidden = !data.issues?.length;
    $("event-issues").textContent = data.issues?.length ? "Record limits: " + data.issues.join(", ") : "";
    $("fields-table").hidden = !data.fields?.length;
    $("fields-empty").hidden = !!data.fields?.length;
    $("fields-body").replaceChildren(...(data.fields || []).map(field => {
      const row = element("tr");
      const name = element("td", field.name);
      name.append(element("span", field.type, "field-type"));
      const value = element("td", field.value, "field-value");
      value.dataset.type = field.type;
      row.append(name, value);
      return row;
    }));
    $("open-source").disabled = !data.canOpen;
    $("open-source").textContent = data.source?.stale || data.imported ? "Open current source" : "Open source";
    $("debug").hidden = !data.debug;
    $("source-context").hidden = !data.source;
    $("source-note").textContent = data.source?.note || data.source?.label || "";
    $("source-lines").replaceChildren(...(data.source?.lines || []).map(line => {
      const node = element("div", null, "source-row" + (line.active ? " active" : ""));
      node.append(element("span", line.number), element("span", line.text)); return node;
    }));
    $("stack").hidden = !data.frames.length;
    $("frames").replaceChildren(...data.frames.map(frame => {
      const item = element("li", frame.text);
      if (frame.canOpen) {
        const link = element("button", frame.source);
        link.addEventListener("click", () => send("open", { id: selected, frame: frame.index }));
        item.append(link);
      }
      return item;
    }));
    $("explanation").hidden = !data.explanation;
    $("cause").textContent = data.explanation?.summary || "";
    $("action").textContent = data.explanation?.action || "";
    $("failure-evidence").hidden = !data.explanation?.evidence;
    $("failure-evidence").textContent = data.explanation?.evidence || "";
    $("api-reference").hidden = !data.explanation?.api;
    $("fix").disabled = !data.canOpen || !data.diagnostics.length || !!data.source?.stale || data.imported;
    $("diagnostics").replaceChildren(...data.diagnostics.map(text => element("li", text)));
    $("raw-details").hidden = false;
    $("raw").textContent = data.raw;
  }
  window.addEventListener("message", ({ data }) => {
    if (data.type === "detail") { renderDetail(data); return; }
    if (data.type !== "records") return;
    const oldSelection = selected;
    if (data.reset) records.clear();
    for (const id of data.removed) records.delete(id);
    for (const row of data.rows) records.set(row.id, row);
    rows = [...records.values()].sort((left, right) => Number(left.id) - Number(right.id));
    if (cursorId && !records.has(cursorId)) cursorId = rows[0]?.id;
    filters = { ...data.filters, ...(searchTimer ? { search: $("search").value } : {}) };
    target = data.target;
    $("saved-log-banner").hidden = !data.savedLog;
    $("saved-log-description").textContent = data.savedLog ? ["Saved log", data.savedLog.notice].filter(Boolean).join(" · ") : "";
    $("saved-log-description").title = data.savedLog?.title || "";
    $("export-session").disabled = !data.filters.session;
    $("export-selected").disabled = !data.selected;
    options($("session"), [{ id: "", label: "All sessions" }, ...data.sessions.map(session => ({ id: session.id, label: session.title + " · " + session.label }))], filters.session);
    options($("scope"), [{ id: "", label: "All scopes" }, ...data.scopes.map(scope => ({ id: scope, label: scope }))], filters.module);
    if (document.activeElement !== $("search")) $("search").value = filters.search || "";
    $("collapse").setAttribute("aria-pressed", String(filters.collapse !== false));
    $("stop").hidden = !!data.savedLog;
    $("stop").disabled = !target?.canStop;
    $("stop").title = target ? "Stop " + target.title : "Select a running session to stop";
    $("restart").hidden = !target?.canRestart;
    for (const level of ["all", ...levels]) {
      const title = level === "all" ? "All " + Object.values(data.counts).reduce((a, b) => a + b, 0) : labels[level] + " " + data.counts[level];
      let button = $("levels").querySelector(`button[data-level="${level}"]`);
      if (!button) {
        button = element("button");
        button.dataset.level = level;
        button.addEventListener("click", () => {
          if (level === "all") filters.severities = undefined;
          else {
            const current = new Set(filters.severities || levels);
            if (!filters.severities) filters.severities = [level];
            else { if (current.has(level)) current.delete(level); else current.add(level); filters.severities = [...current]; }
          }
          updateFilters();
        });
        $("levels").append(button);
      }
      button.textContent = title;
      const active = level === "all" ? !filters.severities : !filters.severities || filters.severities.includes(level);
      button.setAttribute("aria-pressed", String(active));
    }
    $("status").dataset.dropped = data.dropped ? String(data.dropped) : "";
    $("statusline").hidden = !data.dropped && !unread;
    $("status").textContent = rows.length + (rows.length === 1 ? " message" : " messages") + (data.dropped ? " · " + data.dropped + " older messages evicted" : "");
    const signature = JSON.stringify(data.filters);
    if (signature !== filterSignature || data.dropped && !lastEviction) {
      $("announcement").textContent = $("status").textContent;
      filterSignature = signature;
    }
    lastEviction = data.dropped;
    $("empty").hidden = rows.length !== 0;
    $("empty").textContent = data.sessions.length ? "No messages match these filters." : "Run a Tua project or open a saved log.";
    $("space").style.height = rows.length * height + "px";
    if (data.selected && records.has(data.selected) && data.selected !== oldSelection) {
      setFollow(false); select(data.selected, true);
    } else if (oldSelection && !records.has(oldSelection)) closeDetail();
    else if (oldSelection && data.rows.some(row => row.id === oldSelection)) send("select", { id: oldSelection });
    if (document.activeElement === $("list") && !cursorId) focusList();
    if (follow) $("list").scrollTop = $("list").scrollHeight;
    else if (!data.reset) {
      unread += data.rows.filter(row => row.id !== oldSelection).length;
      $("new-messages").hidden = unread === 0;
      $("statusline").hidden = !data.dropped && !unread;
      $("new-messages").textContent = unread + " new messages ↓";
    }
    render();
  });
  send("ready");
}

module.exports = { consoleHtml };
