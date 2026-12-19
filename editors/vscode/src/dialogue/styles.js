"use strict";

const STYLES = `
  :root {
    color-scheme: light dark;
    --dialogue-bg: var(--vscode-editor-background);
    --dialogue-text: var(--vscode-foreground);
    --dialogue-muted: var(--vscode-descriptionForeground);
    --dialogue-paper: color-mix(in srgb, var(--dialogue-bg) 94%, var(--dialogue-text));
    --dialogue-raised: color-mix(in srgb, var(--dialogue-bg) 89%, var(--dialogue-text));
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
    border: 1px solid var(--dialogue-rule); border-radius: 6px;
    padding: 6px 10px; min-width: 0;
  }
  button:hover:not(:disabled) { background: var(--dialogue-raised); border-color: var(--dialogue-accent); }
  button:disabled { cursor: default; color: var(--vscode-disabledForeground); }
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
    gap: 16px; padding: 13px 18px 10px; background: var(--dialogue-paper);
    border-bottom: 1px solid var(--dialogue-rule);
  }
  .workspace-title { min-width: 0; }
  .file-path { color: var(--dialogue-muted); overflow-wrap: anywhere; margin: 3px 0 0; font-size: .84em; }
  .workspace-actions { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .workspace-count { color: var(--dialogue-muted); font-size: .86em; font-variant-numeric: tabular-nums; }
  .workspace-count > span { margin: 0 3px; }
  .context-strip {
    flex: none; display: flex; align-items: center; flex-wrap: wrap; gap: 8px; padding: 6px 18px;
  }
  .preview-note {
    flex: 1; display: flex; gap: 8px; justify-content: flex-end; flex-wrap: wrap;
    font-size: .86em; line-height: 1.4;
  }
  .preview-help summary { color: var(--dialogue-link); }
  .preview-help p { margin: 8px 0; }
  .preview-help[open] { flex-basis: 100%; }
  .mock-controls {
    flex: none; min-width: 0; max-width: 100%; margin: 0; padding: 0; border: 1px solid var(--dialogue-rule);
    border-radius: 8px; background: var(--dialogue-paper); overflow: auto; max-height: 34vh;
  }
  .mock-controls[open] { flex-basis: 100%; }
  .mock-controls > summary { font-size: .9em; font-weight: 600; padding: 6px 10px; }
  #mock-status {
    display: inline-block; margin-left: 9px; padding: 2px 7px; border-radius: 4px;
    border: 1px solid var(--dialogue-rule); color: var(--dialogue-muted); font-weight: 400; font-size: .85em;
  }
  .mock-controls > label, .mock-controls > p, .mock-actions { margin: 8px 12px; }
  .mock-controls label { display: block; font-size: .9em; }
  textarea {
    display: block; width: calc(100% - 24px); max-width: 75ch; min-height: 85px;
    margin: 8px 12px; padding: 10px; resize: vertical; color: var(--vscode-input-foreground);
    background: var(--vscode-input-background); border: 1px solid var(--dialogue-rule); border-radius: 6px;
    font-family: var(--vscode-editor-font-family);
  }
  .mock-actions, .reader-toolbar, .history-actions, .reply-actions, .section-heading, .line-source {
    display: flex; gap: 8px; align-items: center; flex-wrap: wrap;
  }
  #apply-mock { background: var(--vscode-button-background); color: var(--vscode-button-foreground); }
  #apply-mock:hover { background: var(--vscode-button-hoverBackground); }
  .reader-toolbar {
    flex: none; padding: 7px 18px; gap: 12px; background: var(--dialogue-paper);
    border-block: 1px solid var(--dialogue-rule);
  }
  .view-tabs {
    display: inline-flex; gap: 2px; padding: 3px;
    background: var(--dialogue-bg); border: 1px solid var(--dialogue-rule); border-radius: 8px;
  }
  .view-tabs button { min-width: 57px; border: 1px solid transparent; padding: 5px 10px; background: transparent; }
  .view-tabs button[aria-pressed="true"] {
    color: var(--dialogue-text); background: var(--dialogue-raised); border-color: var(--dialogue-accent); font-weight: 600;
  }
  .history-actions button { background: transparent; border-color: transparent; }
  .section-picker { display: none; }
  .flow-view-active .section-picker { display: flex; gap: 8px; align-items: center; min-width: 0; margin-left: auto; }
  select {
    max-width: 200px; min-width: 0; color: var(--vscode-dropdown-foreground); background: var(--vscode-dropdown-background);
    border: 1px solid var(--dialogue-rule); border-radius: 6px; padding: 6px;
  }
  #reader-history {
    flex: 1; min-width: 80px; display: flex; align-items: center; gap: 4px; overflow-x: auto;
  }
  #reader-history button { white-space: nowrap; background: transparent; border: 1px solid transparent; padding: 4px 7px; font-size: .85em; color: var(--dialogue-muted); }
  #reader-history button[aria-current="true"] { color: var(--dialogue-text); background: var(--dialogue-paper); border-color: var(--dialogue-rule); }
  #reader-history button + button::before { content: '›'; margin-right: 7px; color: var(--dialogue-muted); }

  /* A searchable outline and independently scrollable reading surface. */
  .reader-layout {
    display: grid; grid-template-columns: minmax(180px, 224px) minmax(0, 1fr);
    flex: 1; min-height: 0; overflow: hidden;
  }
  .empty-layout { grid-template-columns: minmax(0, 1fr); }
  .section-list {
    display: flex; flex-direction: column; gap: 10px; min-width: 0; min-height: 0; overflow: hidden;
    background: var(--vscode-sideBar-background, var(--dialogue-paper));
    border-right: 1px solid var(--dialogue-rule); padding: 14px 10px;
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
    border-color: transparent; border-left: 3px solid transparent; padding: 8px 9px;
  }
  .section-item-name { font-size: .94em; font-weight: 550; }
  .section-item-meta { font-size: .76em; color: var(--dialogue-muted); }
  .section-item[aria-current="true"] {
    border-left-color: var(--dialogue-accent); border-top-color: var(--dialogue-rule);
    border-right-color: var(--dialogue-rule); border-bottom-color: var(--dialogue-rule);
    background: var(--vscode-list-inactiveSelectionBackground, var(--dialogue-raised));
  }
  #section-filter-empty { margin: 8px; color: var(--dialogue-muted); font-size: .86em; }
  main { min-width: 0; min-height: 0; overflow-y: auto; padding: 22px clamp(14px, 3vw, 42px) 34px; }
  .conversation-section { max-width: 860px; margin: 0 auto; }
  .section-heading { position: relative; margin: 0 0 20px; padding: 0 0 15px; border-bottom: 1px solid var(--dialogue-rule); justify-content: space-between; align-items: end; }
  .section-title { min-width: 0; }
  .section-kicker { font-size: .76em; letter-spacing: .045em; font-weight: 650; color: var(--dialogue-link); margin-bottom: 5px; }
  .section-metadata { font-size: .84em; color: var(--dialogue-muted); margin-top: 7px; }
  .section-heading > .source { border: 1px solid var(--dialogue-rule); padding: 6px 9px; background: var(--dialogue-paper); border-radius: 5px; }

  /* Character identity is consistent across sections, with narrative text
     given a slightly larger, literary reading scale. */
  .utterance { margin: 0 0 18px; }
  .bubble {
    width: fit-content; min-width: min(230px, 100%); max-width: 88%;
    padding: 12px 16px 10px; border-radius: 5px 13px 13px 13px;
    background: color-mix(in srgb, var(--dialogue-paper) 94%, var(--speaker-accent));
    border: 1px solid color-mix(in srgb, var(--dialogue-rule) 80%, var(--speaker-accent));
  }
  .side-1 { margin-left: auto; border-radius: 13px 5px 13px 13px; }
  .speaker-0 { --speaker-accent: var(--vscode-charts-green, #71ad87); }
  .speaker-1 { --speaker-accent: var(--vscode-charts-purple, #b18ad8); }
  .speaker-2 { --speaker-accent: var(--vscode-charts-orange, #d59a62); }
  .speaker-3 { --speaker-accent: var(--vscode-charts-blue, #659ce1); }
  .speaker-heading { display: flex; gap: 10px; align-items: center; min-width: 0; }
  .side-1 .speaker-heading { flex-direction: row-reverse; text-align: right; }
  .speaker-identity { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .speaker { color: color-mix(in srgb, var(--speaker-accent) 64%, var(--dialogue-text)); font-size: .94em; overflow-wrap: anywhere; }
  .character-colored .speaker, .character-colored .speaker-initials,
  .dialogue-node .node-excerpt strong.character-colored {
    color: color-mix(in srgb, var(--speaker-accent) 30%, var(--dialogue-text));
  }
  .speaker-expression { color: var(--dialogue-muted); font-size: .78em; }
  .portrait, .speaker-initials {
    width: 40px; height: 40px; flex: 0 0 40px; border-radius: 11px;
    border: 1px solid color-mix(in srgb, var(--speaker-accent) 50%, var(--dialogue-rule));
    background: var(--dialogue-bg);
  }
  .portrait { object-fit: contain; }
  .speaker-initials {
    display: grid; place-items: center; color: var(--speaker-accent); font-size: .9em; font-weight: 650;
    background: color-mix(in srgb, var(--dialogue-paper) 83%, var(--speaker-accent));
  }
  .portrait-fallback { font-size: .78em; max-width: 110px; color: var(--dialogue-muted); overflow-wrap: anywhere; }
  .speech, .reply-text {
    font-family: Georgia, Cambria, var(--vscode-font-family);
    font-size: 1.13em; line-height: 1.65; white-space: pre-wrap; overflow-wrap: anywhere;
  }
  .speech { margin: 8px 0 7px; }
  .line-source { font-size: .83em; justify-content: space-between; }
  .side-1 .line-source { flex-direction: row-reverse; }
  .narration, .stage-direction {
    text-align: center; margin: 12px auto; max-width: 66ch; color: var(--dialogue-muted);
  }
  .narration { padding: 10px 14px; border-top: 1px solid var(--dialogue-rule); border-bottom: 1px solid var(--dialogue-rule); }
  .narration-label { font-family: var(--vscode-font-family); font-size: .74em; font-weight: 600; letter-spacing: .04em; }
  .narration .line-source { justify-content: center; }
  .stage-direction { padding: 8px 10px; border: 1px dashed var(--dialogue-rule); border-radius: 8px; }
  .stage-direction span { display: inline-block; border-radius: 4px; background: var(--dialogue-raised); padding: 2px 6px; font-size: .85em; margin-right: 6px; }

  .route-choice { --route-color: var(--dialogue-route-choice); }
  .route-wait { --route-color: var(--dialogue-route-wait); }
  .route-fallback { --route-color: var(--dialogue-route-fallback); }
  .route-branchTrue { --route-color: var(--dialogue-route-branchTrue); }
  .route-branchFalse { --route-color: var(--dialogue-route-branchFalse); }
  .route-actionSuccess { --route-color: var(--dialogue-route-actionSuccess); }
  .route-actionFailure { --route-color: var(--dialogue-route-actionFailure); }
  .route-other { --route-color: var(--dialogue-route-other); }
  .route-group { max-width: 680px; margin: 12px 0 22px 12px; padding-left: 12px; border-left: 1px solid var(--dialogue-rule); }
  .route-heading { color: var(--dialogue-muted); font-size: .83em; font-weight: 650; margin: 0 0 8px; }
  .route-heading span { color: var(--dialogue-muted); font-weight: 400; margin-left: 4px; }
  .replies { list-style: none; padding: 0; margin: 0; display: grid; gap: 8px; }
  .reply {
    display: grid; gap: 5px; padding: 10px 12px; border-radius: 9px; min-width: 0;
    overflow-wrap: anywhere; background: var(--dialogue-paper);
    border: 1px solid var(--dialogue-rule);
  }
  .reply-top { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .reply-kind { font-size: .77em; font-weight: 650; color: color-mix(in srgb, var(--route-color) 66%, var(--dialogue-text)); }
  .reply-text { color: var(--dialogue-text); }
  .reply-actions { justify-content: end; padding-top: 4px; }
  .route-destination {
    width: 100%; display: flex; gap: 12px; justify-content: space-between; align-items: center;
    font-weight: 550; text-align: left; color: var(--dialogue-text);
    background: color-mix(in srgb, var(--dialogue-raised) 90%, var(--route-color, var(--dialogue-link)));
    border: 1px solid color-mix(in srgb, var(--dialogue-rule) 35%, var(--route-color, var(--dialogue-link)));
  }
  .route-destination:hover:not(:disabled) {
    background: color-mix(in srgb, var(--dialogue-raised) 77%, var(--route-color, var(--dialogue-link)));
    border-color: var(--route-color, var(--dialogue-accent));
  }
  .route-destination > span:first-child { min-width: 0; overflow-wrap: anywhere; }
  .condition-result {
    display: flex; flex-wrap: wrap; align-items: baseline; gap: 7px; padding: 6px 8px;
    border-radius: 5px; background: var(--dialogue-bg); border: 1px solid var(--dialogue-rule);
    font-size: .82em; color: var(--dialogue-muted);
  }
  .condition-status { color: var(--dialogue-text); font-weight: 650; }
  .condition-true .condition-status { color: var(--dialogue-success); }
  .condition-false .condition-status { color: var(--dialogue-warning); }
  .condition-result.error .condition-status, .condition-result.error { color: var(--vscode-errorForeground); }
  .condition-result .source { margin-left: auto; }
  .reason { font-size: .88em; color: var(--dialogue-muted); margin-top: 4px; }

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
  .speech details, .reply-text details { white-space: normal; font: .8em var(--vscode-font-family); margin-top: 6px; }
  .speech summary, .reply-text summary { color: var(--dialogue-muted); }
  code { font-family: var(--vscode-editor-font-family); }

  .flow-view { grid-template-columns: minmax(0, 1.8fr) minmax(280px, 1fr); }
  .flow-view.map-only { grid-template-columns: minmax(0, 1fr); }
  .map-only main { display: none; }
  #flow-reader[aria-pressed="true"] { border-color: var(--dialogue-accent); }
  .flow-view .section-list { display: none; }
  .flow-view main { border-left: 1px solid var(--dialogue-rule); padding: 18px; }
  #flow-pane { min-width: 0; min-height: 0; overflow-y: auto; padding: 16px; background: var(--dialogue-bg); }
  .dialogue-map { margin: 0; }
  .dialogue-map > summary { display: none; }
  .dialogue-map .map-header { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; padding: 0 0 10px; }
  .dialogue-map .map-title { font-weight: 650; }
  .dialogue-map .map-meta { font-size: .82em; color: var(--dialogue-muted); margin-top: 2px; }
  .dialogue-map .dialogue-zoom { margin: 0 0 0 auto; gap: 4px; }
  .dialogue-map .dialogue-zoom button { padding: 5px 8px; }
  #dialogue-graph-scroll {
    height: clamp(360px, calc(100vh - 310px), 780px); border: 1px solid var(--dialogue-rule); border-radius: 9px;
    background: radial-gradient(circle, color-mix(in srgb,var(--dialogue-rule) 65%,transparent) 1px, transparent 1px) 0 0 / 22px 22px, var(--dialogue-bg);
  }
  .dialogue-node {
    border: 1px solid var(--dialogue-rule); border-radius: 10px; background: var(--dialogue-paper);
    display: flex; flex-direction: column; overflow: hidden; font-size: 12px; line-height: 16px;
  }
  .dialogue-node[data-active="true"] { border-color: var(--dialogue-accent); }
  .node-header {
    display: flex; flex: none; height: 41px; align-items: center; gap: 8px; padding: 0 11px;
    background: var(--dialogue-raised); border-bottom: 1px solid var(--dialogue-rule);
  }
  .dialogue-node[data-active="true"] .node-header { background: color-mix(in srgb, var(--dialogue-raised) 84%, var(--node-color, var(--dialogue-accent))); }
  .node-header button[data-select-section] {
    display: block; flex: 1; padding: 3px 0; background: transparent; border: 0;
    text-align: left; font-weight: 650; overflow: hidden; white-space: nowrap; text-overflow: ellipsis;
    font-size: 14px;
  }
  .node-header [aria-current="true"] { color: var(--dialogue-link); }
  .node-kind { font-size: 10px; color: var(--dialogue-muted); white-space: nowrap; }
  .node-excerpts { flex: none; padding: 0 11px; }
  .dialogue-node .node-excerpt {
    height: 36px; padding: 2px 0; color: var(--dialogue-text); overflow: hidden;
    display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; overflow-wrap: anywhere;
  }
  .dialogue-node .node-excerpt strong { color: color-mix(in srgb, var(--speaker-accent,var(--dialogue-muted)) 60%, var(--dialogue-text)); font-weight: 600; }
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
  .node-route-text span, .node-route-text small { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .node-route-text small { margin: 0; font-size: 10px; }
  .dialogue-node .node-footer {
    display: flex; justify-content: space-between; gap: 6px; align-items: center;
    flex: 1; min-height: 26px; padding: 0 11px; border-top: 1px solid var(--dialogue-rule);
    font-size: 10px; color: var(--dialogue-muted);
  }
  .dialogue-node .node-footer .source { width: auto; margin-left: auto; }
  .dialogue-route-list {
    padding-left: 24px; margin: 10px 0 4px; max-height: 220px; overflow-y: auto;
    border: 1px solid var(--dialogue-rule); border-radius: 7px; background: var(--dialogue-paper);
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
    main, #flow-pane { overflow: visible; }
    .section-list { max-height: 75vh; position: sticky; top: 0; }
    .flow-view main { border-left: 0; border-top: 1px solid var(--dialogue-rule); }
    .mock-controls { max-height: none; }
  }
  @media (max-width: 650px) {
    .workspace-header { align-items: start; flex-wrap: wrap; padding: 10px 12px; gap: 8px; }
    .context-strip, .reader-toolbar { padding-inline: 12px; }
    .preview-note { flex-basis: 100%; justify-content: space-between; }
    #reader-history { flex-basis: 100%; }
    .reader-layout { grid-template-columns: minmax(0, 1fr); }
    .section-list { display: none; }
    .section-picker { display: flex; align-items: center; gap: 7px; min-width: 0; width: 100%; }
    .flow-view-active .section-picker { margin-left: 0; }
    .section-picker select { flex: 1; max-width: none; }
    main, .flow-view main, #flow-pane { padding: 16px 12px; }
    .bubble { max-width: 96%; padding: 10px 12px; min-width: min(200px, 100%); }
    .route-group { margin-left: 2px; padding-left: 8px; }
    .speech, .reply-text { font-size: 1.08em; }
    .dialogue-map .dialogue-zoom { margin-left: 0; flex-wrap: wrap; }
  }
  body.vscode-high-contrast, body.vscode-high-contrast-light {
    --dialogue-paper: var(--dialogue-bg);
    --dialogue-raised: var(--dialogue-bg);
    --dialogue-rule: var(--vscode-contrastBorder, var(--dialogue-text));
  }
  body.vscode-high-contrast .bubble, body.vscode-high-contrast-light .bubble { background: var(--dialogue-bg); border-color: var(--dialogue-rule); }
  body.vscode-high-contrast .section-item[aria-current="true"], body.vscode-high-contrast-light .section-item[aria-current="true"],
  body.vscode-high-contrast .view-tabs button[aria-pressed="true"], body.vscode-high-contrast-light .view-tabs button[aria-pressed="true"] {
    outline: 1px solid var(--dialogue-accent); outline-offset: -2px;
  }
`;

module.exports = { STYLES };
