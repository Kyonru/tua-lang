"use strict";

// Static, offline artwork. Never interpolate shader text into the controls.
const paths = {
  left: "m15 6-6 6 6 6",
  right: "m9 6 6 6-6 6",
  more: "M4 12h2m5 0h2m5 0h2",
  pointer: "M5 3l15 10-7 1-3 7z",
  hand: "M7 12V6a1.5 1.5 0 0 1 3 0v5-7a1.5 1.5 0 0 1 3 0v7-6a1.5 1.5 0 0 1 3 0v7-4a1.5 1.5 0 0 1 3 0v7a7 7 0 0 1-12 5l-4-6a1.6 1.6 0 0 1 2-2l2 2z",
  palette: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM17 14v6M14 17h6",
  check: "m4 12 5 5L20 6",
  info: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zm0 8v5m0-8v.1",
  success: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zm-4 9 3 3 5-6",
  error: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9 9l6 6m0-6-6 6",
  link: "m9 15 6-6m-5-2 2-2a5 5 0 0 1 7 7l-2 2m-3 3-2 2a5 5 0 0 1-7-7l2-2",
  arrow: "M4 12h16m-7-7 7 7-7 7",
  reset: "M3 4v6h6M3 10a9 9 0 1 1 1 7",
  source: "M13 3h8v8m0-8L10 14M9 5H4v15h15v-5",
  warning: "M12 3 2 20h20L12 3zm0 6v5m0 3v.1",
  expand: "m7 8 5-5 5 5M7 16l5 5 5-5",
  collapse: "m7 4 5 5 5-5M7 20l5-5 5 5",
  close: "M5 5l14 14M5 19 19 5",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0zm-2 5 6 6",
  book: "M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14",
  add: "M12 5v14M5 12h14",
  presets: "M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z",
  branch: "M4 3h6v6H4z M14 15h6v6h-6z M7 9v6q0 3 3 3h4",
  down: "m6 9 6 6 6-6",
  syntax: "M8 3H4v18h4M16 3h4v18h-4M9 12h.1m2.9 0h.1m2.9 0h.1",
  inspector: "M3 4h18v16H3z M14 4v16",
  code: "m7 7-5 5 5 5m10-10 5 5-5 5M14 4l-4 16",
  minus: "M5 12h14",
  isolate: "M2 12Q12 -3 22 12Q12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
  frame: "M3 8V3h5m8 0h5v5M3 16v5h5m8 0h5v-5M6 7h4v4H6z M14 13h4v4h-4z M8 11v2q0 2 2 2h4",
  fit: "M3 9V4h5m8 0h5v5M3 15v5h5m8 0h5v-5M8 9h8v6H8z",
  clear: "M3 6h18m-12 0V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7",
};

function icon(key) {
  return `<svg class="tool-icon" aria-hidden="true" viewBox="0 0 24 24" fill="none"
    stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="${paths[key]}"/></svg>`;
}

function tool(id, glyph, title, label = "", attrs = "") {
  return `<button id="${id}" title="${title}" aria-label="${title}" ${attrs}>
    ${icon(glyph)}${label ? `<span>${label}</span>` : ""}</button>`;
}

const toolbar = `<header aria-label="Shader Graph">
  <div class="tools authoring" role="group" aria-label="Add to shader">
    ${tool("show-palette", "palette", "Node palette (Shift+A)", "",
      'aria-expanded="false" aria-controls="palette" aria-keyshortcuts="Shift+A"')}
    ${tool("show-presets", "presets", "Browse presets", "Presets", 'disabled aria-haspopup="dialog"')}
  </div>
  <div class="scope-picker">
    ${icon("branch")}
    <select id="scope" aria-label="Subgraphs"><option>Subgraphs</option></select>
    ${icon("down")}
  </div>
  <div id="status" role="status">Loading shader…</div>
  <div class="tools zoom" role="group" aria-label="Canvas zoom">
    ${tool("zoom-out", "minus", "Zoom out")}
    <button id="zoom-reset" aria-label="Reset zoom" title="Reset zoom">100%</button>
    ${tool("zoom-in", "add", "Zoom in")}
    ${tool("fit", "fit", "Fit graph to view", "Fit")}
  </div>
  <div class="tools views" role="group" aria-label="Shader views">
    ${tool("find-nodes", "search", "Find in Graph (Ctrl/Cmd+F)", "",
      'aria-controls="graph-find" aria-expanded="false" aria-keyshortcuts="Control+f Meta+f"')}
    ${tool("syntax", "syntax", "Show all GLSL syntax", "Syntax", 'aria-pressed="false"')}
    ${tool("details", "inspector", "Inspector", "Inspector", 'aria-pressed="false" aria-controls="inspector"')}
    ${tool("open-text", "code", "Open GLSL source", "GLSL")}
  </div>
  ${tool("clear-shader", "clear", "Clear shader", "", 'disabled aria-haspopup="dialog"')}
</header>`;

const modes = `<section id="graph-find" role="search" aria-label="Find in Graph" hidden>
  <div class="find-bar">
    <input id="find-query" type="text" placeholder="Find in graph…" aria-label="Find in Graph"
      aria-controls="find-results" autocomplete="off" spellcheck="false">
    <span id="find-count" role="status"></span>
    ${tool("find-prev", "left", "Previous match (Shift+Enter)")}
    ${tool("find-next", "right", "Next match (Enter)")}
    ${tool("find-close", "close", "Close and restore view (Escape)")}
  </div>
  <div id="find-results"></div>
  <div class="find-footer">
    <span id="find-help"></span>
    ${tool("find-source", "source", "Open source (Alt+Enter)", "Source")}
  </div>
</section>
<div id="graph-tools" role="group" aria-label="Canvas tools">
  <div id="trace-tools" hidden role="group" aria-label="Trace connections">
    ${tool("trace-prev", "left", "Previous connection ([)", "", 'aria-keyshortcuts="["')}
    <span id="trace-count" title="Dashed wires lead in. Solid wires lead out."></span>
    ${tool("trace-next", "right", "Next connection (])", "", 'aria-keyshortcuts="]"')}
    <div id="trace-detail" hidden>
      <span role="status"></span>
      ${tool("trace-reset", "close", "Show all connections (Escape)")}
    </div>
  </div>
  ${tool("isolate-branch", "isolate", "Isolate branch (I)", "", 'aria-pressed="false" aria-keyshortcuts="I"')}
  ${tool("frame-branch", "frame", "Frame selected branch (F)", "", 'aria-keyshortcuts="F"')}
  ${tool("mode-select", "pointer", "Select (V) · Drag a box around nodes", "", 'aria-pressed="false"')}
  ${tool("mode-pan", "hand", "Pan (H) · Hold Space to pan", "", 'aria-pressed="true"')}
  <span id="selection-count" aria-live="polite"></span>
  ${tool("edit-selection", "more", "Selection actions", "", 'aria-controls="selection-actions"')}
  <div hidden id="selection-actions">
    <button data-key="x">Cut<kbd>Ctrl/Cmd+X</kbd></button>
    <button data-key="c">Copy<kbd>Ctrl/Cmd+C</kbd></button>
    <button data-key="v">Paste<kbd>Ctrl/Cmd+V</kbd></button>
    <button data-key="extract">Extract selection</button>
    <button data-key="d">Duplicate<kbd>Ctrl/Cmd+D</kbd></button>
    <button data-key="delete">Delete<kbd>Del</kbd></button>
    <button data-key="reroute" hidden>Fold wire…</button>
    <button data-key="bend" hidden>Add bend</button>
    <button data-key="frame">Add labeled frame…</button>
    <button data-key="show-previews">Show previews</button>
    <button data-key="hide-previews">Hide previews</button>
    <button data-key="show-all-previews">Show all previews</button>
    <button data-key="hide-all-previews">Hide all previews</button>
    <div class="arrange-selection" hidden>
      <button data-key="arrange">Arrange selection</button>
      <button data-key="align-x">Align left</button>
      <button data-key="align-y">Align top</button>
      <button data-key="space-x">Space horizontally</button>
      <button data-key="space-y">Space vertically</button>
    </div>
  </div>
</div>`;

const palette = `<section id="palette" aria-label="Node palette" hidden>
  <div class="palette-top">
    <h2>Node palette</h2>
    ${tool("expand-all", "expand", "Expand all categories")}
    ${tool("collapse-all", "collapse", "Collapse all categories")}
    ${tool("close-palette", "close", "Close palette (Escape)")}
  </div>
  <label class="palette-search">
    ${icon("search")}
    <input id="search-nodes" type="search" aria-label="Search nodes" placeholder="Search nodes…" spellcheck="false">
  </label>
  <div class="palette-filters" role="group" aria-label="Filter palette">
    <button data-filter="all" aria-pressed="true">All</button>
    <button data-filter="nodes" aria-pressed="false">Nodes</button>
    <button data-filter="effects" aria-pressed="false">Effects</button>
  </div>
  <div id="palette-items"></div>
  <div id="palette-hint"></div>
  <template id="palette-example">${icon("book")}</template>
  <template id="palette-add">${icon("add")}</template>
  <template id="palette-chevron">${icon("down")}</template>
  <template id="palette-branch">${icon("branch")}</template>
  <template id="palette-preview">${icon("code")}</template>
</section>`;

const inspector = `<aside hidden id="inspector" aria-labelledby="inspector-title">
  <div id="panel-grip" role="separator" aria-label="Resize side panel" tabindex="0"></div>
  <div class="inspector-top">
    <h2 id="inspector-title"><button id="inspect-tab" aria-pressed="true">Inspector</button>
      <button id="controls-tab" aria-pressed="false">Controls</button>
      <button id="preview-tab" aria-pressed="false">Preview</button></h2>
    ${tool("close-inspector", "close", "Close inspector")}
  </div>
  <div id="controls-body" hidden></div>
  <div id="preview-body" hidden></div>
  <dialog id="parameter-dialog"></dialog>
  <div id="inspector-body"><p>Loading selection…</p></div>
  ${["source", "code", "reset", "arrow", "warning", "clear", "down", "check", "link", "branch"].map(key =>
    `<template id="inspect-${key}">${icon(key)}</template>`).join("")}
</aside>`;

// Messages float over the bottom of the canvas instead of resizing the toolbar.
// CSS shows the icon that matches the toast's data-kind.
const toast = `<div id="toast" data-open="false" data-kind="info">
  ${["info", "success", "warning", "error"].map(kind => icon(kind).replace("<svg ", `<svg data-icon="${kind}" `)).join("")}
  <span id="toast-text" role="status" aria-live="polite"></span>
  <button id="toast-close" hidden aria-label="Dismiss message" title="Dismiss (Escape)">${icon("close")}</button>
</div>`;

module.exports = { toolbar, palette, inspector, modes, toast };
