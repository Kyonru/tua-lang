"use strict";

const STYLES = `
  :root {
    color-scheme: light dark;
    --dialogue-bg: var(--vscode-editor-background);
    --dialogue-text: var(--vscode-foreground);
    --dialogue-muted: var(--vscode-descriptionForeground);
    --dialogue-paper: color-mix(in srgb, var(--dialogue-bg) 95%, var(--dialogue-text));
    --dialogue-canvas: color-mix(in srgb, var(--dialogue-bg) 96%, var(--dialogue-text));
    --dialogue-grid: color-mix(in srgb, var(--dialogue-text) 23%, var(--dialogue-canvas));
    --dialogue-raised: color-mix(in srgb, var(--dialogue-bg) 91%, var(--dialogue-text));
    --dialogue-rule: var(--vscode-panel-border, color-mix(in srgb, var(--dialogue-bg) 76%, var(--dialogue-text)));
    --dialogue-accent: var(--vscode-focusBorder);
    --dialogue-link: var(--vscode-textLink-foreground);
    --dialogue-success: var(--vscode-charts-green, #4ba66a);
    --dialogue-warning: var(--vscode-charts-orange, #d68640);
    --dialogue-route-choice: var(--vscode-charts-blue, #5294e2);
    --dialogue-route-wait: var(--vscode-charts-purple, #b27fe0);
    --dialogue-route-fallback: var(--dialogue-warning);
    --dialogue-route-branchTrue: var(--dialogue-success);
    --dialogue-route-branchFalse: var(--vscode-charts-yellow, #c8a832);
    --dialogue-route-actionSuccess: var(--dialogue-success);
    --dialogue-route-actionFailure: var(--vscode-charts-red, #df6767);
    --dialogue-route-other: var(--dialogue-muted);
    --portrait-size: 44px;
    --turn-gap: 14px;
  }

  * { box-sizing: border-box; }
  [hidden] { display: none !important; }
  body {
    margin: 0; padding: 0; height: 100vh; min-width: 0;
    display: flex; flex-direction: column; overflow: hidden;
    color: var(--dialogue-text); background: var(--dialogue-bg);
    font: var(--vscode-font-size) var(--vscode-font-family);
  }
  button, input, select, textarea { font: inherit; }
  button {
    cursor: pointer; color: var(--dialogue-text); background: var(--dialogue-paper);
    border: 1px solid transparent; border-radius: 4px;
    padding: 5px 9px; min-width: 0;
  }
  button:hover:not(:disabled) { background: var(--dialogue-raised); border-color: var(--dialogue-accent); }
  button:disabled { cursor: default; color: var(--vscode-disabledForeground); background: transparent; }
  button:focus-visible, input:focus-visible, select:focus-visible, textarea:focus-visible,
  summary:focus-visible, h2:focus { outline: 2px solid var(--dialogue-accent); outline-offset: 2px; }
  h1, h2 { margin: 0; overflow-wrap: anywhere; }
  h1 { font-size: 1.18em; font-weight: 650; }
  h2 { font-size: 1.85em; font-weight: 650; letter-spacing: -.025em; line-height: 1.2; }
  p { line-height: 1.6; max-width: 75ch; }
  small, .meta { color: var(--dialogue-muted); }
  small { display: block; margin-top: 6px; }
  summary { cursor: pointer; }
  .source {
    background: transparent; color: var(--dialogue-link); padding: 3px 0;
    border: 0; text-align: left; font-size: .9em; border-radius: 3px;
  }
  .source:hover:not(:disabled) { background: transparent; color: var(--vscode-textLink-activeForeground); text-decoration: underline; }
  .error { color: var(--vscode-errorForeground); }
  .sr-only { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }

  /* Compact workspace chrome, leaving the conversation as the main surface. */
  .workspace-header {
    flex: none; display: flex; justify-content: space-between; align-items: center;
    gap: 12px; padding: 8px 16px; background: var(--dialogue-bg);
    border-bottom: 1px solid var(--dialogue-rule);
  }
  .workspace-title { min-width: 0; }
  .workspace-title h1 { font-size: 14px; font-weight: 650; }
  .file-path { color: var(--dialogue-muted); overflow-wrap: anywhere; margin: 1px 0 0; font-size: .78em; }
  .workspace-actions { display: flex; align-items: center; gap: 5px; flex-wrap: wrap; }
  .workspace-actions button:not(#playtest) { background: transparent; }
  .workspace-actions button:not(#playtest):hover { background: var(--dialogue-raised); }
  #playtest { background: var(--vscode-button-background); color: var(--vscode-button-foreground); border-color: transparent; }
  #playtest:hover { background: var(--vscode-button-hoverBackground); }
  .workspace-count { color: var(--dialogue-muted); font-size: .86em; font-variant-numeric: tabular-nums; }
  .workspace-count > span { margin: 0 3px; }
  .workspace-controls {
    flex: none; display: flex; align-items: center; flex-wrap: wrap; gap: 4px 12px; padding: 4px 12px;
    border-bottom: 1px solid var(--dialogue-rule); background: var(--dialogue-paper);
  }
  .context-strip { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; min-width: 0; }
  .context-strip:has(details[open]) { flex: 1 1 100%; }
  .preview-note {
    flex: 1; display: flex; gap: 8px; justify-content: flex-end; flex-wrap: wrap;
    font-size: .86em; line-height: 1.4;
  }
  .preview-help summary { color: var(--dialogue-link); }
  .preview-help p { margin: 8px 0; }
  .preview-help[open] { flex-basis: 100%; }
  .mock-controls {
    flex: none; min-width: 0; max-width: 100%; margin: 0; padding: 0; border: 1px solid var(--dialogue-rule);
    border-radius: 4px; background: var(--dialogue-bg); overflow: auto; max-height: 34vh;
  }
  .reader-locale { display: inline-flex; align-items: center; gap: 8px; font-size: .9em; font-weight: 600; }
  .reader-locale select { min-width: 100px; }
  .locale-note { display: block; font-size: .75em; color: var(--dialogue-muted); margin-top: 4px; }
  .mock-controls[open] { flex-basis: 100%; max-height: 52vh; }
  .mock-controls > summary { font-size: .9em; font-weight: 600; padding: 5px 8px; }
  #mock-status {
    display: inline-block; margin-left: 7px; color: var(--dialogue-muted); font-weight: 400; font-size: .85em;
  }
  .mock-controls > label, .mock-controls > p, .mock-actions { margin: 8px 12px; }
  .mock-controls label { display: block; font-size: .9em; font-weight: 600; }
  .mock-editor-heading { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 6px; margin: 10px 12px 4px; }
  .mock-editor-actions { display: flex; gap: 4px; flex-wrap: wrap; }
  .mock-editor-actions button { padding: 4px 8px; font-size: 11px; }
  .mock-controls .mock-json-editor { margin: 8px 12px; }
  #mock-context { max-width: none; min-height: 130px; line-height: 1.6; tab-size: 2; }
  #mock-json-error:empty { display: none; }
  #mock-context[aria-invalid=true] { border-color: var(--vscode-errorForeground); }
  textarea {
    display: block; width: calc(100% - 24px); max-width: 75ch; min-height: 85px;
    margin: 8px 12px; padding: 10px; resize: vertical; color: var(--vscode-input-foreground);
    background: var(--vscode-input-background); border: 1px solid var(--dialogue-rule); border-radius: 6px;
    font-family: var(--vscode-editor-font-family);
  }
  .mock-actions, .reader-toolbar, .history-actions, .section-heading {
    display: flex; gap: 8px; align-items: center; flex-wrap: wrap;
  }
  #apply-mock { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
  #apply-mock:hover { background: var(--vscode-button-hoverBackground); }
  .reader-toolbar {
    flex: 1 1 380px; min-width: 0; padding: 0; gap: 4px 8px;
  }
  #toggle-outline, .history-actions button { background: transparent; border-color: transparent; color: var(--dialogue-muted); }
  #toggle-outline[aria-expanded="true"] { color: var(--dialogue-text); }
  #toggle-outline:hover, .history-actions button:hover:not(:disabled) { color: var(--dialogue-text); }
  .section-picker { display: flex; gap: 6px; align-items: center; min-width: 0; }
  select {
    max-width: 200px; min-width: 0; color: var(--vscode-dropdown-foreground); background: var(--vscode-dropdown-background);
    border: 1px solid var(--dialogue-rule); border-radius: 4px; padding: 5px;
  }
  #reader-history { flex: 1; min-width: 65px; display: flex; align-items: center; gap: 4px; overflow-x: auto; }
  #reader-history button { white-space: nowrap; background: transparent; border: 1px solid transparent; padding: 4px 5px; font-size: .85em; color: var(--dialogue-muted); }
  #reader-history button[aria-current="true"] { color: var(--dialogue-text); font-weight: 600; }
  #reader-history button + button::before { content: '›'; margin-right: 7px; color: var(--dialogue-muted); }

  /* Shared conversation workspace with independently scrollable panes. */
  .reader-layout {
    display: grid; grid-template-columns: minmax(0,1fr) 7px minmax(280px,var(--dialogue-panel-width,42%));
    flex: 1; min-height: 0; overflow: hidden;
  }
  .empty-layout, .reader-layout.map-only, .reader-layout.dialogue-only { grid-template-columns: minmax(0, 1fr); }
  .reader-layout.outline-closed .section-list { display: none; }
  .section-list {
    display: flex; flex-direction: column; gap: 10px; min-width: 0; min-height: 0; overflow: hidden;
    background: var(--vscode-sideBar-background, var(--dialogue-paper));
    border: 1px solid var(--dialogue-rule); border-radius:6px; padding: 6px; max-height: 165px; margin-bottom:16px;
  }
  .outline-heading { display: flex; justify-content: space-between; align-items: center; padding: 2px 6px; font-size: .89em; }
  #section-filter-count { color: var(--dialogue-muted); font-variant-numeric: tabular-nums; font-size: .86em; }
  .section-search { display: block; margin: 0 2px; }
  .section-search input {
    width: 100%; min-width: 0; height: 30px; border-radius: 6px; padding: 5px 9px;
    color: var(--vscode-input-foreground); background: var(--vscode-input-background);
    border: 1px solid var(--dialogue-rule);
  }
  .outline-items { display: flex; flex-direction: column; gap: 3px; overflow-y: auto; min-height: 0; padding: 2px; }
  .section-item {
    display: flex; flex-direction: column; align-items: start; gap: 3px; width: 100%;
    text-align: left; overflow-wrap: anywhere; background: transparent;
    border-color: transparent; border-radius: 4px; padding: 8px 9px;
  }
  .section-item-name { font-size: .94em; font-weight: 550; }
  .section-item-meta { font-size: .76em; color: var(--dialogue-muted); }
  .section-item[aria-current="true"] {
    border-color: var(--dialogue-rule);
    background: var(--vscode-list-inactiveSelectionBackground, var(--dialogue-raised));
    color: var(--vscode-list-inactiveSelectionForeground, var(--dialogue-text));
  }
  #section-filter-empty { margin: 8px; color: var(--dialogue-muted); font-size: .86em; }
  main { min-width: 0; min-height: 0; overflow-y: auto; padding: 26px clamp(16px, 3vw, 46px) 48px; }
  .conversation-section { max-width: 780px; margin: 0 auto; }
  .section-heading { margin: 0 0 24px; padding: 0 0 12px; border-bottom: 1px solid var(--dialogue-rule); justify-content: space-between; align-items: end; }
  .section-title { min-width: 0; }
  .section-title h2 { font-size: clamp(22px, 3vw, 30px); line-height: 1.16; letter-spacing: -.025em; }
  .section-metadata { font-size: .85em; color: var(--dialogue-muted); margin-top: 6px; }
  .section-heading > .source { margin-bottom: 1px; }

  /* A continuous screenplay: every speaker and narration shares a left gutter. */
  .utterance { margin: 0 0 22px; }
  .dialogue-turn, .narration {
    display: grid; grid-template-columns: var(--portrait-size) minmax(0, 1fr);
    gap: var(--turn-gap); align-items: start;
  }
  .utterance-copy { min-width: 0; }
  .speaker-0 { --speaker-accent: var(--vscode-charts-green, #71ad87); }
  .speaker-1 { --speaker-accent: var(--vscode-charts-purple, #b18ad8); }
  .speaker-2 { --speaker-accent: var(--vscode-charts-orange, #d59a62); }
  .speaker-3 { --speaker-accent: var(--vscode-charts-blue, #659ce1); }
  .speaker-portrait { width: var(--portrait-size); height: var(--portrait-size); display: grid; place-items: center; margin-top: 2px; }
  .speaker-heading { display: flex; justify-content: space-between; gap: 8px; align-items: baseline; min-width: 0; }
  .speaker-identity { display: flex; align-items: baseline; flex-wrap: wrap; gap: 5px 10px; min-width: 0; }
  .speaker { color: color-mix(in srgb, var(--speaker-accent) 50%, var(--dialogue-text)); font-size: .95em; font-weight: 650; overflow-wrap: anywhere; }
  .character-colored .speaker, .character-colored .speaker-initials,
  .dialogue-node .node-excerpt strong.character-colored { color: color-mix(in srgb, var(--speaker-accent) 30%, var(--dialogue-text)); }
  .speaker-expression { color: var(--dialogue-muted); font-size: .8em; }
  .portrait, .speaker-initials {
    width: var(--portrait-size); height: var(--portrait-size); border-radius: 8px;
    border: 1px solid color-mix(in srgb, var(--speaker-accent) 28%, var(--dialogue-rule));
    background: color-mix(in srgb, var(--dialogue-bg) 94%, var(--speaker-accent));
  }
  .portrait { object-fit: contain; }
  .speaker-initials { display: grid; place-items: center; color: var(--dialogue-text); font-size: .9em; font-weight: 650; }
  .portrait-fallback { cursor: help; }
  .speech, .reply-text { font-family: Georgia, Cambria, var(--vscode-font-family); font-size: 1.3em; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; }
  .speech { margin-top: 6px; max-width: 70ch; }
  .speaker-heading > .source { flex: none; color: var(--dialogue-muted); font-size: .78em; font-variant-numeric: tabular-nums; }
  .narration { color: var(--dialogue-muted); }
  .narration .speech { font-style: italic; color: var(--dialogue-text); }
  .narration-mark { display: grid; place-items: center; height: var(--portrait-size); color: var(--dialogue-muted); }
  .narration-label { font-size: .8em; font-weight: 600; }
  .stage-direction { display: flex; gap: 8px; align-items: baseline; color: var(--dialogue-muted); margin: 0 0 22px; padding: 10px 12px; border-block: 1px solid var(--dialogue-rule); }
  .stage-direction span { font-size: .85em; font-weight: 600; }
  .end-note { display: block; color: var(--dialogue-muted); margin-top: 12px; font-size: .83em; }
  .text-details, .route-details { color: var(--dialogue-muted); font-size: .83em; margin-top: 6px; }
  .text-details summary, .route-details summary { width: fit-content; color: var(--dialogue-muted); }
  .text-details[open], .route-details[open] { padding-bottom: 4px; }
  .authored { margin: 6px 0; font-family: Georgia, Cambria, var(--vscode-font-family); font-size: 1.1em; line-height: 1.6; color: var(--dialogue-text); }
  .text-meta { display: flex; flex-wrap: wrap; gap: 4px 12px; margin-top: 5px; }
  .text-identity { font-family: var(--vscode-editor-font-family); overflow-wrap: anywhere; }

  .route-choice { --route-color: var(--dialogue-route-choice); }
  .route-wait { --route-color: var(--dialogue-route-wait); }
  .route-fallback { --route-color: var(--dialogue-route-fallback); }
  .route-branchTrue { --route-color: var(--dialogue-route-branchTrue); }
  .route-branchFalse { --route-color: var(--dialogue-route-branchFalse); }
  .route-actionSuccess { --route-color: var(--dialogue-route-actionSuccess); }
  .route-actionFailure { --route-color: var(--dialogue-route-actionFailure); }
  .route-other { --route-color: var(--dialogue-route-other); }
  .route-group { margin: 20px 0 6px; }
  .route-heading { color: var(--dialogue-muted); font-size: .85em; font-weight: 650; margin: 0 0 7px; }
  .replies { list-style: none; padding: 0; margin: 0; display: grid; gap: 0; }
  .reply { min-width: 0; overflow-wrap: anywhere; border-top: 1px solid var(--dialogue-rule); padding: 8px 0 10px; }
  .reply:last-child { border-bottom: 1px solid var(--dialogue-rule); }
  .route-destination {
    width: 100%; display: grid; grid-template-columns: 24px minmax(0, 1fr) 20px;
    gap: 8px; align-items: start; text-align: left; background: transparent;
    border: 1px solid transparent; border-radius: 5px; padding: 8px 5px; color: var(--dialogue-text);
  }
  .route-destination:hover:not(:disabled), .route-destination:focus-visible { background: var(--dialogue-paper); border-color: var(--dialogue-rule); }
  .choice-index { font-weight: 600; color: color-mix(in srgb, var(--route-color) 50%, var(--dialogue-text)); font-variant-numeric: tabular-nums; padding-top: 3px; }
  .choice-copy { min-width: 0; display: grid; gap: 3px; }
  .reply-text { color: var(--dialogue-text); font-size: 1.16em; line-height: 1.5; }
  .route-target { color: var(--dialogue-muted); font-size: .8em; overflow-wrap: anywhere; }
  .route-arrow { color: var(--dialogue-link); font-size: 1.1em; padding-top: 2px; }
  .route-destination:disabled .route-arrow { color: var(--dialogue-muted); }
  .reply-meta { margin: 0 5px 0 38px; }
  .reply-meta:empty { display: none; }
  .route-text-details { margin: 8px 0 10px; }
  .route-text-details strong { font-size: .95em; color: var(--dialogue-text); }
  .condition-result { display: flex; flex-wrap: wrap; align-items: baseline; gap: 7px; font-size: .95em; color: var(--dialogue-muted); }
  .condition-status { color: var(--dialogue-text); font-weight: 650; }
  .condition-true .condition-status { color: var(--dialogue-success); }
  .condition-false .condition-status { color: var(--dialogue-warning); }
  .condition-result.error .condition-status, .condition-result.error { color: var(--vscode-errorForeground); }
  .reason { font-family: Georgia, Cambria, var(--vscode-font-family); font-size: 1em; font-style: italic; color: var(--dialogue-muted); margin-top: 2px; }

  .rich-highlight { background: var(--vscode-editor-findMatchHighlightBackground); }
  .rich-underline { text-decoration: underline; }
  .rich-strike { text-decoration: line-through; }
  .rich-thought { font-style: italic; }
  .rich-whisper { color: var(--dialogue-muted); }
  .rich-warning { text-decoration: underline wavy var(--vscode-editorWarning-foreground); }
  .rich-success { text-decoration: underline var(--dialogue-success); }
  .rich-radio { font-family: var(--vscode-editor-font-family); }
  .rich-metadata, .rich-style:not([class*="rich-style rich-"]) { text-decoration: underline dotted; text-underline-offset: 3px; }
  .rich-annotation {
    display: inline-block; margin-inline: 4px; padding: 1px 5px; border-radius: 4px;
    font: .73em var(--vscode-font-family); color: var(--dialogue-muted);
    border: 1px solid var(--dialogue-rule); background: var(--dialogue-bg);
  }
  .authored, .mock-value { white-space: pre-wrap; overflow-wrap: anywhere; }
  code { font-family: var(--vscode-editor-font-family); }

  #flow-reader[aria-pressed="true"] { background: var(--vscode-list-inactiveSelectionBackground, var(--dialogue-raised)); color: var(--dialogue-text); }
  #dialogue-panel { min-width: 0; min-height: 0; overflow-y: auto; background: var(--dialogue-bg); }
  @media (min-width: 951px) {
    .reader-layout:not(.map-only):not(.dialogue-only) #dialogue-panel { grid-column: 3; }
    .reader-layout:not(.map-only):not(.dialogue-only) #flow-pane { grid-column: 1; }
    #flow-pane { container-type: size; }
  }
  #dialogue-splitter { cursor: col-resize; touch-action: none; background: var(--dialogue-rule); border-inline: 2px solid var(--dialogue-bg); display:flex; align-items:center; justify-content:center; }
  #dialogue-splitter::before { content:""; width:3px; height:34px; border-radius:2px; background:var(--dialogue-muted); }
  #dialogue-splitter:hover, #dialogue-splitter:focus-visible, .resizing-dialogue #dialogue-splitter { background: var(--dialogue-accent); }
  #dialogue-splitter:focus-visible { outline: 1px solid var(--dialogue-accent); outline-offset: -1px; }
  .resizing-dialogue { user-select: none; cursor: col-resize; }
  .dialogue-only #dialogue-panel .graph-tools { max-width: 1000px; margin: 0 auto; padding: 12px 0 16px; }
  .reader-line-actions { display: flex; align-items: center; flex-shrink: 0; gap: 8px; }
  .reader-edit-line { font-size: .8em; }
  #flow-pane { min-width: 0; min-height: 0; overflow-y: auto; padding: 0; background: var(--dialogue-canvas); }
  .dialogue-map { margin: 0; }
  .dialogue-map > summary { display: none; }
  .dialogue-map .map-header {
    display: grid; gap: 6px; padding: 7px 12px;
    background: var(--dialogue-paper); border-bottom: 1px solid var(--dialogue-rule);
  }
  .dialogue-map .map-title { font-weight: 650; display: flex; align-items: baseline; gap: 8px; }
  .dialogue-map .map-meta { font-size: .78em; font-weight: 400; color: var(--dialogue-muted); }
  .dialogue-map .dialogue-zoom { margin: 0; gap: 3px; }
  .dialogue-map .dialogue-zoom button { padding: 5px 7px; background: transparent; white-space: nowrap; }
  .dialogue-map .dialogue-zoom button:hover:not(:disabled) { background: var(--dialogue-raised); }
  .zoom-controls { display: flex; align-items: center; gap: 1px; background: var(--dialogue-bg); border-radius: 4px; }
  .zoom-controls output { text-align: center; font-size: .85em; color: var(--dialogue-muted); }
  .zoom-controls button { min-width: 26px; font-size: 15px; line-height: 18px; }
  #dialogue-reset-route:disabled { display: none; }
  #dialogue-graph-scroll {
    height: max(280px, calc(100cqh - var(--map-header-height, 100px))); min-height: 280px;
    border: 0; background: var(--dialogue-canvas);
  }
  .dialogue-editable .react-flow { background: transparent; }
  .map-sources { margin: 0; padding: 0 12px 6px; background: var(--dialogue-paper); border-top: 1px solid var(--dialogue-rule); }
  .map-sources summary { padding: 8px 0 2px; font-size: .86em; font-weight: 550; color: var(--dialogue-text); }
  .map-sources summary .meta { margin-left: 6px; font-variant-numeric: tabular-nums; }
  .map-empty { padding-block: 8px; font-size: .86em; }
  .dialogue-node {
    border: 1px solid var(--dialogue-rule); border-radius: 7px; background: var(--dialogue-bg);
    display: flex; flex-direction: column; overflow: hidden; font-size: 12px; line-height: 16px;
  }
  .dialogue-node[data-active="true"] { border-color: var(--dialogue-accent); box-shadow: 0 0 0 1px var(--dialogue-accent); }
  .node-header {
    display: flex; flex: none; height: 41px; align-items: center; gap: 8px; padding: 0 11px;
    background: var(--dialogue-paper); border-bottom: 1px solid var(--dialogue-rule);
  }
  .dialogue-node[data-active="true"] .node-header { background: color-mix(in srgb, var(--dialogue-raised) 84%, var(--node-color, var(--dialogue-accent))); }
  .node-header button[data-select-section] {
    display: block; flex: 1; padding: 3px 0; background: transparent; border: 0;
    text-align: left; font-weight: 650; overflow: hidden; white-space: nowrap; text-overflow: ellipsis;
    font-size: 14px;
  }
  .node-header [aria-current="true"] { color: var(--dialogue-link); }
  .flow-issues .error .source { color: var(--vscode-errorForeground); }
  .node-kind.node-warning { color: var(--vscode-editorWarning-foreground, var(--dialogue-muted)); }
  .node-kind.node-entry { color: var(--dialogue-link); }
  .node-route.unresolved-route { color: var(--vscode-errorForeground); }
  .node-kind { font-size: 10px; font-weight: 600; color: var(--node-type-color,var(--dialogue-muted)); white-space: nowrap; }
  .dialogue-node[data-kind="Branch"] { --node-type-color: var(--dialogue-route-branchTrue); }
  .dialogue-node[data-kind="Wait"] { --node-type-color: var(--dialogue-route-wait); }
  .dialogue-node[data-kind="Action"] { --node-type-color: var(--dialogue-route-actionFailure); }
  .dialogue-node[data-kind="Entry"], .dialogue-node[data-kind="End"] { --node-type-color: var(--dialogue-link); }
  .node-excerpts { flex: none; padding: 0 11px; }
  .dialogue-node .node-excerpt {
    height: 36px; padding: 3px 0; color: var(--dialogue-text); overflow: hidden;
    display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; overflow-wrap: anywhere;
  }
  .dialogue-node .node-excerpt > strong { color: color-mix(in srgb, var(--speaker-accent,var(--dialogue-muted)) 60%, var(--dialogue-text)); font-weight: 600; }
  .dialogue-node .node-route {
    display: flex; flex: none; height: 36px; width: 100%; align-items: center; gap: 8px;
    border: 0; border-top: 1px solid var(--dialogue-rule); border-radius: 0;
    padding: 2px 10px; background: transparent; text-align: left;
  }
  .dialogue-node .node-route:hover, .dialogue-node .node-route:focus-visible {
    background: color-mix(in srgb, var(--dialogue-raised) 90%, var(--route-color));
  }
  .dialogue-node .node-route:focus-visible { outline-offset: -2px; }
  .node-route-number {
    display: grid; place-items: center; flex: none; min-width: 19px; height: 19px;
    color: var(--dialogue-text); border: 1px solid var(--route-color); border-radius: 50%; font-size: 10px;
  }
  .node-route-text { display: flex; flex-direction: column; flex: 1; min-width: 0; line-height: 15px; }
  .node-route-text > span, .node-route-text > small { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .node-route-text small { margin: 0; font-size: 10px; }
  .dialogue-node .node-footer {
    display: flex; justify-content: space-between; gap: 6px; align-items: center;
    flex: 1; min-height: 26px; padding: 0 11px; border-top: 1px solid var(--dialogue-rule);
    font-size: 10px; color: var(--dialogue-muted);
  }
  .dialogue-node .node-footer .source { width: auto; margin-left: auto; }
  .dialogue-route-list {
    padding-left: 24px; margin: 4px 0; max-height: 220px; overflow-y: auto;
  }
  .dialogue-route-list li { padding: 4px 9px 4px 0; overflow-wrap: anywhere; }
  .dialogue-route-list li::marker { color: var(--route-color, var(--dialogue-muted)); font-variant-numeric: tabular-nums; }
  .dialogue-route-list li .source { color: var(--dialogue-text); }
  .dialogue-route-list li:focus-within { color: var(--dialogue-link); }

  /* Narrow split editors keep all controls reachable and let the pane scroll. */
  @media (max-width: 950px) {
    body { height: auto; min-height: 100vh; overflow-y: auto; }
    .reader-layout { flex: none; overflow: visible; }
    .flow-view { grid-template-columns: minmax(0, 1fr); }
    main, #flow-pane, #dialogue-panel { overflow: visible; }
    .flow-view:not(.map-only):not(.dialogue-only) #dialogue-panel { border-top: 1px solid var(--dialogue-rule); }
    #dialogue-graph-scroll { height: clamp(300px, 60vh, 560px); }
    .flow-view:not(.map-only):not(.dialogue-only) #dialogue-graph-scroll { height: clamp(280px, 50vh, 480px); }
    .section-list { max-height: 165px; }
    .mock-controls { max-height: none; }
  }
  @media (max-width: 650px) {
    .workspace-header { align-items: start; flex-wrap: wrap; padding: 10px 12px; gap: 8px; }
    .context-strip, .reader-toolbar { padding-inline: 12px; }
    .workspace-count { display: none; }
    .preview-note { flex: none; margin-left: auto; }
    .preview-note > span { display: none; }
    .preview-note:has(.preview-help[open]) { flex-basis: 100%; }
    .history-actions { gap: 0; margin-left: auto; }
    .history-actions button { padding-inline: 8px; font-size: 1.1em; }
    .history-actions button > span { display: none; }
    #reader-history { flex-basis: 100%; }
    #reader-history:not(:has(button + button)) { display: none; }
    .reader-layout { grid-template-columns: minmax(0, 1fr); }
    .section-list { max-height: 165px; position: static; }
    .section-picker { display: flex; align-items: center; gap: 7px; min-width: 0; flex: 1 1 100%; }
    .section-picker select { flex: 1; max-width: none; }
    main { padding: 16px 12px; }
    #flow-pane { padding: 0; }
    :root { --portrait-size: 34px; --turn-gap: 10px; }
    .section-heading { margin-bottom: 22px; }
    .speech { font-size: 1.2em; }
    .reply-text { font-size: 1.12em; }
    .route-destination { grid-template-columns: 18px minmax(0, 1fr) 15px; gap: 5px; }
    .reply-meta { margin-left: 28px; }
    .dialogue-map .dialogue-zoom { margin-left: 0; flex-wrap: wrap; }
  }
  body.vscode-high-contrast, body.vscode-high-contrast-light {
    --dialogue-paper: var(--dialogue-bg);
    --dialogue-raised: var(--dialogue-bg);
    --dialogue-rule: var(--vscode-contrastBorder, var(--dialogue-text));
  }
  body.vscode-high-contrast .route-destination, body.vscode-high-contrast-light .route-destination,
  body.vscode-high-contrast #playtest, body.vscode-high-contrast-light #playtest { border-color: var(--dialogue-rule); }
  body.vscode-high-contrast .section-item[aria-current="true"], body.vscode-high-contrast-light .section-item[aria-current="true"],
  body.vscode-high-contrast .graph-tool-tabs button[aria-pressed="true"], body.vscode-high-contrast-light .graph-tool-tabs button[aria-pressed="true"] {
    outline: 1px solid var(--dialogue-accent); outline-offset: -2px;
  }
`;

module.exports = { STYLES };
