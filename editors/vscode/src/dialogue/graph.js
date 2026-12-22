"use strict";

const { jsonForHtml } = require("../shared/webview");
const { richTextHtml } = require("./media");
const { fontPresentation } = require("./font-presentation");
const { sectionKey, routeLayoutKey, normalizeLayout, routedDialogueEdge, arrangedGraph } = require("./graph-layout");
const { AUTHORING_STYLES, installGraphAuthoring } = require("./graph-authoring");
const { createPayloadEditor } = require("./payload-editor");

const NODE_WIDTH = 320;
const HEADER_HEIGHT = 42;
const EXCERPT_HEIGHT = 36;
const ROUTE_HEIGHT = 36;
const INCOMING_GAP = 26;
const FOOTER_HEIGHT = 28;
const MAX_EXCERPTS = 3;
const MAX_EXCERPT_LENGTH = 160;
const ROUTE_LABELS = {
  choice: "Choice", fallback: "No available choices", wait: "After wait",
  branchTrue: "Condition true", branchFalse: "Condition false",
  actionSuccess: "Action succeeds", actionFailure: "Action fails",
};

function shortText(text, limit = MAX_EXCERPT_LENGTH) {
  const value = (text || "").trim().replace(/\s+/gu, " ");
  return value.length > limit ? value.slice(0, limit) + "…" : value;
}

function authoredText(value) {
  return shortText(value?.rich?.map(run => run.text).join("") || value?.text);
}

// Keep card excerpts bounded, retaining styles on the visible prose. Timing
// annotations are available in the reader; they do not occupy card space.
function authoredExcerpt(value, fonts) {
  const text = authoredText(value);
  if (!value?.rich?.length) return { text };
  let remaining = MAX_EXCERPT_LENGTH;
  const runs = [];
  for (const run of value.rich) {
    if (run.annotation || !run.text) continue;
    let content = run.text.replace(/\s+/gu, " ");
    if (!runs.length || runs.at(-1).text.endsWith(" ")) content = content.trimStart();
    if (!content) continue;
    const clipped = content.slice(0, remaining);
    if (clipped) runs.push({ ...run, text: clipped });
    if (content.length > remaining) {
      runs.push({ text: "…" });
      break;
    }
    remaining -= clipped.length;
  }
  return runs.length ? { text, richHtml: richTextHtml(runs, fonts) } : { text };
}

function previewExcerpt(value, fonts, localization) {
  const translated = value?.id && Object.hasOwn(localization?.fields || {}, value.id) ? localization.fields[value.id] : undefined;
  return authoredExcerpt(translated ? { text: translated.value, rich: translated.rich } : value, fonts);
}

function sectionExcerpts(section, sectionIndex, fonts, localization) {
  const lines = [];
  for (const [index, line] of (section.lines || []).entries()) {
    if (line.text?.trim()) lines.push({ line, index });
    if (lines.length === MAX_EXCERPTS) break;
  }
  if (lines.length) return lines.map(({ line, index }) => ({
    ...previewExcerpt(line, fonts, localization),
    fontClass: fonts.line(sectionIndex, index),
    speaker: line.character?.name || line.speaker || "",
    speakerId: line.speaker, color: /^#[0-9a-f]{6}$/i.test(line.character?.color || "") ? line.character.color : undefined,
  }));
  return [{ text: section.action ? "Action: " + section.action :
    section.wait != null ? "Wait " + section.wait + " seconds" : section.control?.kind === "branch" ? "If " + section.control.condition : "No dialogue lines", speaker: "" }];
}

// Remove DFS back edges from the ranking constraint, not from the map.
// Longest-path ranks keep converging acyclic branches advancing toward their
// shared destination even when one branch has a shortcut to it.
function dialogueColumns(nodes, edges) {
  const active = new Set();
  const visited = new Set();
  const feedback = new Set();
  function visit(node) {
    visited.add(node.index);
    active.add(node.index);
    for (const edge of node.outgoing) {
      if (edge.targetIndex === 0 || active.has(edge.targetIndex)) feedback.add(edge);
      else if (!visited.has(edge.targetIndex)) visit(nodes[edge.targetIndex]);
    }
    active.delete(node.index);
  }
  for (const node of nodes) if (!visited.has(node.index)) visit(node);
  const indegrees = nodes.map(() => 0);
  for (const edge of edges) if (!feedback.has(edge)) indegrees[edge.targetIndex]++;
  for (const node of nodes) node.column = 0;
  const ready = nodes.filter(node => indegrees[node.index] === 0);
  for (const node of ready) {
    for (const edge of node.outgoing) {
      if (feedback.has(edge)) continue;
      const target = nodes[edge.targetIndex];
      target.column = Math.max(target.column, node.column + 1);
      if (--indegrees[target.index] === 0) ready.push(target);
    }
  }
  const columns = [];
  for (const node of ready) (columns[node.column] ||= []).push(node);
  return columns;
}

// Keep authored choice order; only swap neighboring cards when it reduces
// crossings between adjacent columns.
function reduceColumnCrossings(columns, nodes, edges) {
  const adjacent = edges.filter(edge => nodes[edge.targetIndex].column === nodes[edge.section].column + 1);
  function crossings() {
    const ranks = new Map(columns.flatMap(column => column.map((node, rank) => [node.index, rank])));
    let total = 0;
    for (let i = 0; i < adjacent.length; i++) {
      const a = adjacent[i];
      for (let j = i + 1; j < adjacent.length; j++) {
        const b = adjacent[j];
        if (nodes[a.section].column !== nodes[b.section].column || a.targetIndex === b.targetIndex) continue;
        const sourceOrder = ranks.get(a.section) - ranks.get(b.section) || a.number - b.number;
        const targetOrder = ranks.get(a.targetIndex) - ranks.get(b.targetIndex);
        if (sourceOrder * targetOrder < 0) total++;
      }
    }
    return total;
  }
  let score = crossings();
  for (let pass = 0; pass < 4 && score; pass++) {
    let improved = false;
    for (const column of columns.slice(1)) {
      for (let index = 1; index < column.length; index++) {
        [column[index - 1], column[index]] = [column[index], column[index - 1]];
        const next = crossings();
        if (next < score) {
          score = next;
          improved = true;
        } else {
          [column[index - 1], column[index]] = [column[index], column[index - 1]];
        }
      }
    }
    if (!improved) break;
  }
}

// A track represents a vertical part of a connector in the empty space
// between columns. Reuse tracks only for disjoint vertical ranges, then
// reduce intersections with the horizontal segments entering that corridor.
function corridorLanes(tracks) {
  const lanes = [];
  for (const track of [...tracks].sort((a, b) => a.low - b.low || a.high - b.high || a.edge.number - b.edge.number)) {
    let lane = lanes.find(items => items.every(other => track.low - 14 > other.high || track.high + 14 < other.low));
    if (!lane) lanes.push(lane = []);
    lane.push(track);
  }
  const crosses = (y, track) => y > track.low && y < track.high;
  const crossingCost = (left, right) => {
    let total = 0;
    for (const a of left) for (const b of right) {
      total += b.ports.filter(port => port.side === "left" && crosses(port.y, a)).length;
      total += a.ports.filter(port => port.side === "right" && crosses(port.y, b)).length;
    }
    return total;
  };
  for (let pass = 0; pass < lanes.length; pass++) {
    let changed = false;
    for (let i = 1; i < lanes.length; i++) {
      if (crossingCost(lanes[i], lanes[i - 1]) < crossingCost(lanes[i - 1], lanes[i])) {
        [lanes[i - 1], lanes[i]] = [lanes[i], lanes[i - 1]];
        changed = true;
      }
    }
    if (!changed) break;
  }
  lanes.forEach((lane, index) => {
    for (const track of lane) for (const field of track.fields) track.edge[field] = index;
  });
  return lanes.length;
}

// Lay out authored destinations in ranked columns. Every section
// remains visible, including disconnected roots and cycles. Routes that skip
// columns or return to an earlier one use lanes outside the card area.
function dialogueGraphLayout(preview) {
  const fonts = fontPresentation(preview.typography);
  const nodes = preview.sections.slice(0, 40).map((section, index) => ({
    ...section, index, excerpts: sectionExcerpts(section, index, fonts, preview.localization), incoming: [], outgoing: [], externalRoutes: [],
  }));
  const labels = new Map();
  preview.sections.forEach((section, index) => {
    const matches = labels.get(section.label) || [];
    matches.push(index);
    labels.set(section.label, matches);
  });
  const edges = [];
  let omitted = 0;
  let externalCount = 0;
  for (const [routeIndex, route] of preview.routes.entries()) {
    if (route.target.includes("#") && nodes[route.section] && edges.length + externalCount < 80) {
      const node = nodes[route.section];
      const choice = node.lines?.[route.line]?.choices?.[route.choice];
      const excerpt = previewExcerpt(choice, fonts, preview.localization);
      node.externalRoutes.push({ ...excerpt, text: excerpt.text || ROUTE_LABELS[route.kind] || route.kind,
        routeIndex, target: route.target, kind: route.kind, resolved: !!route.external?.uri,
        error: route.external?.error || (!route.external?.uri ? "Unresolved destination" : undefined) });
      externalCount++;
      continue;
    }
    const targets = labels.get(route.target);
    if (!nodes[route.section] || targets?.length !== 1 || !nodes[targets[0]] || edges.length + externalCount >= 80) {
      omitted++;
      continue;
    }
    const source = nodes[route.section];
    const target = nodes[targets[0]];
    const choice = source.lines?.[route.line]?.choices?.[route.choice];
    const excerpt = previewExcerpt(choice, fonts, preview.localization);
    const text = excerpt.text || ROUTE_LABELS[route.kind] || route.kind;
    const edge = {
      ...route, ...excerpt, fontClass: fonts.base, routeIndex, targetIndex: target.index, number: edges.length + 1, text,
      label: source.label + " → " + route.target + ": " + text,
    };
    source.outgoing.push(edge);
    target.incoming.push(edge);
    edges.push(edge);
  }

  const columns = dialogueColumns(nodes, edges);
  reduceColumnCrossings(columns, nodes, edges);
  const forwardSkips = [];
  const returns = [];
  for (const edge of edges) {
    const source = nodes[edge.section];
    const target = nodes[edge.targetIndex];
    edge.targetSide = target.column > source.column ? "left" : "right";
    edge.sourceColumn = source.column;
    edge.targetColumn = edge.targetSide === "left" ? target.column - 1 : target.column;
    if (edge.sourceColumn !== edge.targetColumn) {
      (edge.targetSide === "left" ? forwardSkips : returns).push(edge);
    }
  }
  // Keep long advances above the graph and return routes below it. Put the
  // shortest spans nearest the cards so nested routes need fewer crossings.
  const span = edge => Math.abs(edge.sourceColumn - edge.targetColumn);
  const bySpan = (a, b) => span(a) - span(b) || a.number - b.number;
  forwardSkips.sort(bySpan);
  returns.sort(bySpan);
  const bandGap = 32;
  const topReserve = forwardSkips.length * bandGap;
  for (const node of nodes) {
    node.bodyHeight = Math.max(node.excerpts.length * EXCERPT_HEIGHT, node.incoming.length * INCOMING_GAP - HEADER_HEIGHT + 16);
    node.routeOffset = HEADER_HEIGHT + node.bodyHeight;
    node.routeRows = [...node.outgoing, ...node.externalRoutes].sort((left, right) => left.routeIndex - right.routeIndex);
    node.height = node.routeOffset + node.routeRows.length * ROUTE_HEIGHT + FOOTER_HEIGHT;
  }
  const rowGap = 44;
  const columnHeight = column => column.reduce((total, node) => total + node.height, 0) + Math.max(0, column.length - 1) * rowGap;
  const bandHeight = Math.max(0, ...columns.map(columnHeight));
  for (const [index, column] of columns.entries()) {
    let y = topReserve + 20 + (bandHeight - columnHeight(column)) / 2 + (index % 2) * 9;
    for (const node of column) {
      node.y = y;
      node.routeRows.forEach((edge, i) => { if (edge.number) edge.start = y + node.routeOffset + i * ROUTE_HEIGHT + ROUTE_HEIGHT / 2; });
      y += node.height + rowGap;
    }
  }
  const bottom = Math.max(20, ...nodes.map(node => node.y + node.height)) + 32;
  // Align incoming pins with their source order, avoiding a shared
  // horizontal segment with unrelated outputs in the same corridor.
  const used = columns.map(() => []);
  for (const edge of edges) used[edge.sourceColumn].push(edge.start);
  for (const node of nodes) {
    node.incoming.sort((a, b) => a.start - b.start || a.number - b.number);
    const offset = (node.routeOffset - (node.incoming.length - 1) * INCOMING_GAP) / 2;
    node.incoming.forEach((edge, index) => {
      const ideal = node.y + offset + index * INCOMING_GAP;
      const corridor = used[edge.targetColumn];
      const adjusted = [0, 4, -4].find(delta =>
        ideal + delta > node.y + 8 && ideal + delta < node.y + node.routeOffset - 8 &&
        corridor.every(y => Math.abs(y - ideal - delta) >= 4));
      edge.end = ideal + (adjusted ?? 0);
      corridor.push(edge.end);
    });
  }
  forwardSkips.forEach((edge, index) => { edge.outerY = 20 + (forwardSkips.length - 1 - index) * bandGap; });
  returns.forEach((edge, index) => { edge.outerY = bottom + index * bandGap; });

  const corridors = columns.map(() => []);
  function track(edge, column, fields, a, b, ports) {
    corridors[column].push({ edge, fields, low: Math.min(a, b), high: Math.max(a, b), ports });
  }
  for (const edge of edges) {
    const fromPort = { side: "left", y: edge.start };
    const toPort = { side: edge.targetSide === "left" ? "right" : "left", y: edge.end };
    if (edge.outerY === undefined) {
      track(edge, edge.sourceColumn, ["sourceLane", "targetLane"], edge.start, edge.end, [fromPort, toPort]);
    } else {
      track(edge, edge.sourceColumn, ["sourceLane"], edge.start, edge.outerY, [fromPort]);
      track(edge, edge.targetColumn, ["targetLane"], edge.end, edge.outerY, [toPort]);
    }
  }
  const laneCounts = corridors.map(corridorLanes);

  let x = 20;
  const columnRight = columns.map((column, index) => {
    for (const node of column) node.x = x;
    const right = x + NODE_WIDTH;
    x = right + Math.max(112, 68 + laneCounts[index] * 28);
    return right;
  });
  for (const edge of edges) {
    const sourceX = columnRight[edge.sourceColumn] + 32 + edge.sourceLane * 28;
    const targetX = columnRight[edge.targetColumn] + 32 + edge.targetLane * 28;
    const endX = nodes[edge.targetIndex].x + (edge.targetSide === "right" ? NODE_WIDTH : 0);
    edge.x = sourceX;
    edge.y = edge.outerY === undefined ? (edge.start + edge.end) / 2 : edge.start + 12;
    edge.geometry = { sx: columnRight[edge.sourceColumn], sy: edge.start, tx: endX, ty: edge.end,
      targetLeft: edge.targetSide === "left", sourceX, targetX, middleY: edge.outerY ?? (edge.start + edge.end) / 2 };
    edge.path = "M " + columnRight[edge.sourceColumn] + " " + edge.start + " H " + sourceX;
    if (edge.outerY !== undefined) edge.path += " V " + edge.outerY + " H " + targetX;
    edge.path += " V " + edge.end + " H " + endX;
  }
  return { nodes, edges, omitted, width: x, height: bottom + returns.length * bandGap + 20 };
}

function dialogueGraph(preview, link, uri = "", registerSource, speakers = new Map(), savedLayout = [], appliedSection) {
  if (!preview?.sections?.length) return { html: "", styles: "", script: "" };
  const graph = dialogueGraphLayout(preview);
  const fonts = fontPresentation(preview.typography);
  const routeCounts = new Map();
  for (const route of preview.routes) {
    routeCounts.set(route.section, (routeCounts.get(route.section) || 0) + 1);
  }
  const nodes = graph.nodes.map(node => ({
    id: String(node.index),
    type: "dialogue",
    position: { x: node.x, y: node.y },
    width: NODE_WIDTH,
    height: node.height,
    data: {
      index: node.index, key: sectionKey(node), label: node.label, source: registerSource(node.range),
      unreachable: node.unreachable, publicEntry: node.entry,
      kind: node.index === 0 ? "Entry" : node.action ? "Action" : node.wait != null ? "Wait" :
        node.outgoing.some(route => route.kind === "branchTrue") ? "Branch" : node.lines?.at(-1)?.end ? "End" : "",
      excerpts: node.excerpts.map(line => {
        const index = speakers.get(line.speakerId);
        return { ...line, speakerColor: index === undefined ? undefined : index % 4 };
      }),
      bodyHeight: node.bodyHeight,
      lines: node.lines?.length || 0,
      routes: routeCounts.get(node.index) || 0,
      externalRoutes: node.externalRoutes,
      choices: node.outgoing.map(edge => ({
        number: edge.number, routeIndex: edge.routeIndex, text: edge.text, richHtml: edge.richHtml, fontClass: edge.fontClass, target: edge.target, targetIndex: edge.targetIndex,
        kind: Object.hasOwn(ROUTE_LABELS, edge.kind) ? edge.kind : "other",
      })),
    },
  }));
  const edges = graph.edges.map(edge => ({
    id: "dialogue-path-" + edge.number,
    type: "route",
    source: String(edge.section), target: String(edge.targetIndex),
    sourceHandle: "exit", targetHandle: edge.targetSide === "left" ? "entry-left" : "entry",
    data: { number: edge.number, routeIndex: edge.routeIndex, routeKey: routeLayoutKey(graph.nodes[edge.section], edge), geometry: edge.geometry, routing: { sourceX: edge.geometry.sourceX, targetX: edge.geometry.targetX, middleY: edge.geometry.middleY }, label: edge.label, path: edge.path, x: (edge.geometry.sourceX + edge.geometry.targetX) / 2, y: edge.geometry.middleY, kind: edge.kind, sourceOffset: edge.start - graph.nodes[edge.section].y, targetOffset: edge.end - graph.nodes[edge.targetIndex].y },
  }));
  const editableSections = preview.sections.slice(0, 200).map((section, index) => ({
    label: section.label, entry: section.entry ?? index === 0, linked: section.linked, control: section.control, limited: section.lines.length > 100, routeLimited: (routeCounts.get(index) || 0) > 200, lines: section.lines.slice(0, 100).map((line, lineIndex) => ({ id: line.id, speaker: line.speaker, speakerColor: speakers.get(line.speaker), text: line.text || "", authored: line.authored, presentation: line.presentation, events: line.events, eventCount: line.eventCount, range: line.range, richHtml: line.rich?.length ? richTextHtml(line.rich, fonts) : undefined, fontClass: fonts.line(index, lineIndex), end: line.end, choiceCount: line.choices?.length || 0, character: line.character && { name: line.character.name, color: /^#[0-9a-f]{6}$/i.test(line.character.color || "") ? line.character.color : undefined, editableColor: line.character.editableColor } })),
  }));
  const editableCounts = new Map();
  const drawableRoutes = new Set(graph.edges.map(edge => edge.routeIndex));
  const editableRoutes = preview.routes.flatMap((route, index) => {
    const count = editableCounts.get(route.section) || 0;
    if (route.section >= editableSections.length || (count >= 200 && !drawableRoutes.has(index))) return [];
    editableCounts.set(route.section, count + 1);
    const choice = preview.sections[route.section]?.lines?.[route.line]?.choices?.[route.choice];
    return [{ index, section: route.section, line: route.line, target: route.target, kind: route.kind, text: choice?.authored ?? choice?.text,
      id: choice?.id, reasonId: choice?.reasonId, conditional: choice?.visibleCondition || choice?.enabledCondition, hasReason: !!choice?.reasonId,
      visible: choice?.visibleExpression, enabled: choice?.enabledExpression, reason: choice?.reasonAuthored, fallback: choice?.fallback, error: route.external?.error,
      richHtml: choice?.rich?.length ? richTextHtml(choice.rich, fonts) : undefined, fontClass: fonts.base,
      label: choice ? authoredText(choice) : ROUTE_LABELS[route.kind] || route.kind }];
  });
  const externalRoutes = preview.routes.filter(route => route.target.includes("#"));
  const issues = [
    ...(preview.flowIssues || []),
    ...externalRoutes.filter(route => route.external?.error).map(route => ({ message: route.external.error, range: route.range, severity: 1, route: preview.routes.indexOf(route) })),
  ];
  const routes = graph.edges.map(edge => `<li id="dialogue-route-${edge.number}" data-route="${edge.number}" class="route-${Object.hasOwn(ROUTE_LABELS, edge.kind) ? edge.kind : "other"}">${link(edge.label, edge.range)}</li>`).join("");
  return {
    html: `<details class="dialogue-map" data-section-count="${graph.nodes.length}"><summary>Conversation map · ${graph.nodes.length} sections · ${graph.edges.length} routes</summary>
      <div class="map-header">
        <div class="map-heading"><div class="map-title">Flow <span class="map-meta">${graph.nodes.length} ${graph.nodes.length === 1 ? "section" : "sections"}</span></div><div class="map-heading-actions"><button id="graph-project" title="Search the dialogue project">Project…</button><button id="graph-toggle-tools" aria-expanded="false" aria-controls="dialogue-graph-tools">Edit section</button></div></div>
        <div class="map-toolbar"><div class="dialogue-zoom" role="group" aria-label="Conversation map controls"><div class="zoom-controls"><button id="dialogue-zoom-out" aria-label="Zoom out" title="Zoom out">−</button><output id="dialogue-zoom-level">100%</output><button id="dialogue-zoom-in" aria-label="Zoom in" title="Zoom in">+</button></div><button id="dialogue-zoom-reset" title="Reset zoom to 100%" aria-label="Reset zoom">1:1</button><button id="dialogue-zoom-fit" title="Fit all sections">Fit</button><button id="dialogue-locate" title="Locate section" aria-label="Locate section">Locate</button><button id="dialogue-reset-route" disabled title="Restore the selected connector to automatic routing">Reset connector</button></div>
        <div class="map-selection-tools" role="group" aria-label="Section selection"><details class="map-selection-menu"><summary id="map-selection-label">Selection</summary><div role="group" aria-label="Selection actions"><button type="button" id="map-copy">Copy sections <kbd></kbd></button><button type="button" id="map-paste">Paste sections <kbd></kbd></button><div class="selection-menu-rule"></div><button type="button" id="map-fit-selection">Fit selection</button><button type="button" id="map-select-all">Select all visible <kbd></kbd></button><button type="button" id="map-clear-selection">Clear selection <kbd>Esc</kbd></button></div></details><button id="map-copy-quick" title="Copy selected authored sections" type="button">Copy</button><button id="map-paste-quick" title="Review paste of copied sections" type="button">Paste</button></div></div>
        <output id="map-clipboard-status" class="map-clipboard-status" aria-live="polite" hidden></output>
      </div>
      <div class="graph-workspace">
      <div id="dialogue-graph-scroll" tabindex="0" role="region" aria-label="Conversation map; modifier-click to select multiple sections, Control or Command C to copy, V to paste; drag cards to arrange">
        <div id="dialogue-graph" class="dialogue-editable"></div>
      </div></div>
      ${issues.length ? `<details class="map-sources flow-issues" ${issues.some(issue => issue.severity === 1) ? "open" : ""}><summary>Flow issues <span class="meta">${issues.length}</span></summary><ul class="dialogue-route-list">${issues.slice(0, 100).map(issue => `<li class="${issue.severity === 1 ? "error" : "meta"}">${link(issue.message, issue.range)} ${issue.route !== undefined ? `<button type="button" data-edit-external-route="${issue.route}">Repair route</button>` : ""}</li>`).join("")}</ul></details>` : ""}
      ${graph.omitted || preview.sections.length > graph.nodes.length ? '<p class="meta">Map limited to 40 sections and 80 routes. Routes beyond these limits or with undisplayed local destinations are omitted. Open Dialogue Project for the full map.</p>' : ""}
      ${externalRoutes.length ? `<details class="map-sources"><summary>Cross-file connections <span class="meta">${externalRoutes.length}</span></summary><ul class="dialogue-route-list">${externalRoutes.map(route => `<li>${link(route.target,route.range)} ${route.external?.uri ? `<button data-external-flow="${preview.routes.indexOf(route)}">Open Flow</button> <button data-external="${preview.routes.indexOf(route)}">Source</button>` : `<button data-edit-external-route="${preview.routes.indexOf(route)}">Repair route</button>`}</li>`).join("")}</ul></details>` : ""}
      ${routes ? `<details class="map-sources" id="map-route-sources"><summary>Connection sources <span class="meta">${graph.edges.length}</span></summary><ol class="dialogue-route-list" aria-label="Map route source links">${routes}</ol></details>` : externalRoutes.length ? "" : '<div class="map-sources map-empty meta">No connections</div>'}
      </details>`,
    styles: AUTHORING_STYLES + `
      .dialogue-map{margin:24px 0}.dialogue-map>summary{font-weight:600;color:var(--vscode-foreground)}
      .dialogue-zoom{display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:12px 0}
      .dialogue-zoom output{min-width:4ch;font-variant-numeric:tabular-nums}
      #dialogue-graph-scroll{height:360px;overflow:hidden;border:1px solid var(--vscode-contrastBorder,var(--vscode-panel-border));touch-action:none}
      #dialogue-graph-scroll:focus-visible{outline:2px solid var(--vscode-focusBorder);outline-offset:2px}
      #dialogue-graph{position:relative;width:100%;height:100%}
      #dialogue-graph .dialogue-route-underlay { fill:none; stroke:var(--dialogue-bg); stroke-width:6; stroke-linecap:round; stroke-linejoin:round; pointer-events:none; }
      #dialogue-graph .dialogue-route-path{stroke:var(--route-color,var(--vscode-descriptionForeground));stroke-width:2.2;stroke-linejoin:round}
      #dialogue-graph .dialogue-route-path.selected{stroke:var(--route-color,var(--vscode-focusBorder));stroke-width:3}
      #dialogue-graph .dialogue-route-path.dimmed{opacity:.68}
      #dialogue-graph .dialogue-route-port { fill:var(--dialogue-bg); stroke:var(--route-color,var(--vscode-descriptionForeground)); stroke-width:1.5; pointer-events:none; }
      #dialogue-graph .dialogue-route-destination { position:absolute; width:19px; height:19px; padding:0; display:grid; place-items:center;
        border:1px solid var(--route-color,var(--dialogue-rule)); border-radius:50%; background:var(--dialogue-bg);
        font-size:9px; font-variant-numeric:tabular-nums; cursor:grab; touch-action:none; }
      #dialogue-graph .dialogue-route-destination::after { content:""; position:absolute; inset-block:-2px; width:12px; }
      #dialogue-graph .dialogue-route-destination[data-target-left=true]::after { left:100%; }
      #dialogue-graph .dialogue-route-destination[data-target-left=false]::after { right:100%; }
      #dialogue-graph .dialogue-route-destination:hover, #dialogue-graph .dialogue-route-destination:focus-visible {
        outline:2px solid var(--route-color,var(--dialogue-accent)); outline-offset:1px;
        background:var(--dialogue-raised); }
      #dialogue-graph .dialogue-route-destination:active { cursor:grabbing; }
      #dialogue-graph .dialogue-reconnect-preview { fill:none; stroke:var(--route-color,var(--dialogue-accent)); stroke-width:2.5; stroke-dasharray:6 4; pointer-events:none; }
      #dialogue-graph .dialogue-reconnect-target .dialogue-node { outline:2px solid var(--dialogue-accent); outline-offset:3px; }
      #dialogue-graph .dialogue-edge{border-color:var(--route-color,var(--vscode-panel-border))}
      #dialogue-graph .dialogue-edge.related{outline:1px solid var(--route-color,var(--vscode-focusBorder));outline-offset:1px}
      .dialogue-node:has([aria-current="true"]){border-color:var(--vscode-focusBorder)}
      .dialogue-node[data-selected=true]{outline:2px solid var(--vscode-focusBorder);outline-offset:2px}
      .dialogue-map .map-header { display:grid; gap:6px; }
      .map-heading,.map-toolbar,.map-heading-actions,.map-selection-tools { display:flex; align-items:center; flex-wrap:wrap; gap:4px; min-width:0; }
      .map-heading { justify-content:space-between; }
      .map-heading-actions button,.map-selection-tools>button { padding:4px 7px; font-size:12px; background:transparent; white-space:nowrap; }
      .map-toolbar { justify-content:space-between; }
      .map-selection-tools { padding:2px; border:1px solid var(--dialogue-rule); border-radius:4px; background:var(--dialogue-bg); }
      .map-selection-tools>button:not(:disabled):hover { background:var(--dialogue-raised); }
      .map-selection-menu { position:relative; font-size:12px; }
      .map-selection-menu>summary { display:flex; align-items:center; gap:6px; padding:4px 7px; border:1px solid transparent; border-radius:3px; white-space:nowrap; list-style:none; cursor:pointer; }
      .map-selection-menu>summary::-webkit-details-marker { display:none; }
      .map-selection-menu>summary::after { content:""; width:5px; height:5px; border-right:1px solid currentColor; border-bottom:1px solid currentColor; transform:rotate(45deg) translateY(-1px); }
      .map-selection-menu>summary:hover,.map-selection-menu[open]>summary { background:var(--dialogue-raised); border-color:var(--dialogue-rule); }
      .map-selection-menu>div { position:fixed; z-index:9; display:grid; width:220px; max-width:calc(100vw - 16px); padding:4px; border:1px solid var(--dialogue-rule); background:var(--dialogue-bg); box-shadow:0 4px 12px var(--vscode-widget-shadow); border-radius:5px; overflow:auto; }
      .map-selection-menu button { display:flex; align-items:center; justify-content:space-between; gap:6px; text-align:left; background:transparent; padding:6px 7px; font-size:12px; white-space:normal; }
      .map-selection-menu kbd { color:var(--dialogue-muted); font:11px var(--vscode-font-family); white-space:nowrap; }
      .selection-menu-rule { border-top:1px solid var(--dialogue-rule); margin:3px 4px; }
      .map-clipboard-status { font-size:11px; color:var(--dialogue-muted); overflow-wrap:anywhere; }
      .map-clipboard-status[data-error=true] { color:var(--vscode-errorForeground); }

      .dialogue-node{width:100%;height:100%;box-sizing:border-box}
      .dialogue-edge{position:absolute;width:24px;height:24px;padding:0;font-size:11px;border-radius:50%;background:var(--vscode-editorWidget-background);border:1px solid var(--vscode-editorWidget-border,var(--vscode-panel-border))}
      #dialogue-graph .dialogue-route-hit { fill:none; stroke:transparent; stroke-width:12; vector-effect:non-scaling-stroke; pointer-events:stroke; cursor:move; touch-action:none; }
      #dialogue-graph .dialogue-edge { cursor: move; touch-action: none; }
      #dialogue-graph .dialogue-edge[aria-pressed=true] { box-shadow: 0 0 0 2px var(--vscode-focusBorder); }
      #dialogue-graph .dialogue-route-grip { position:absolute; width:18px; height:22px; padding:0; display:grid; place-items:center; font-size:12px; color:var(--vscode-foreground); border:1px solid var(--route-color,var(--vscode-focusBorder)); border-radius:4px; background:var(--vscode-editorWidget-background); cursor:ew-resize; touch-action:none; }
      #dialogue-graph .dialogue-route-grip:hover, #dialogue-graph .dialogue-route-grip:focus-visible { background:var(--route-color,var(--vscode-focusBorder)); }
      .dialogue-route-list li:focus-within{outline:1px solid var(--vscode-focusBorder)}`,
    script: `{
      const saved = vscode.getState();
      const state = saved?.dialogueMap?.uri === ${jsonForHtml(uri)} && saved.dialogueMap.layout === "columns"
        ? saved.dialogueMap : { uri: ${jsonForHtml(uri)}, layout: "columns", open: false, scale: 1 };
      const details = document.querySelector(".dialogue-map");
      details.open = state.open === true;
      const save = () => vscode.setState({ ...vscode.getState(), dialogueMap: state });
      details.addEventListener("toggle", () => { state.open = details.open; save(); });
      const graph = document.getElementById("dialogue-graph");
      const mapHeader = details.querySelector(".map-header");
      const headerObserver = new ResizeObserver(() => details.style.setProperty("--map-header-height", mapHeader.offsetHeight + "px"));
      headerObserver.observe(mapHeader);
      const nodes = ${jsonForHtml(nodes)};
      const edges = ${jsonForHtml(edges)};
      const routeKinds = ${jsonForHtml(Object.keys(ROUTE_LABELS))};
      const routeShape = ${routedDialogueEdge.toString()};
      const arrange = ${arrangedGraph.toString()};
      let layout = ${jsonForHtml(normalizeLayout(savedLayout))};
      let viewport;
      let loading = false;
      let current = 0;
      let highlighted = null;
      let selectedRoute = null;
      const savedSelection = state.selection || [];
      let selection = new Set(nodes.filter(node => savedSelection.includes(node.data.key)).map(node => node.data.index));
      let keepSelection = false;
      let restoringSelection = true;
      let clipboardKind;
      let clipboardCount = 0;
      let groupDrag;
      let graphFresh = true;
      const setZoom = scale => document.getElementById("dialogue-zoom-level").textContent = Math.round(scale * 100) + "%";
      setZoom(state.scale);
      const authoring = (${installGraphAuthoring.toString()})(
        ${jsonForHtml(uri)}, ${jsonForHtml(editableSections)}, ${jsonForHtml(editableRoutes)}, nodes, layout, ${jsonForHtml(preview.projectEntries || [])}, ${jsonForHtml(preview.authoringSpeakers || [])}, ${jsonForHtml(preview.authoringCasts || [])}, ${jsonForHtml(preview.richText === true)}, ${jsonForHtml(preview.authoringContracts || {})}, ${jsonForHtml(preview.documentId || "")}, ${jsonForHtml(preview.authoringSettings || null)},
        (${createPayloadEditor.toString()}), next => { layout = next; render(); }, ${jsonForHtml(appliedSection || "")}
      );
      function displayGraph(temporary) {
        const arranged = arrange(nodes, edges, temporary || layout, !!temporary, routeShape);
        if (!temporary && !layout.some(row => Number.isFinite(row.x) || row.group || row.routing)) {
          arranged.bounds = { x: 0, y: 0, width: ${graph.width}, height: ${graph.height} };
        }
        arranged.nodes = arranged.nodes.map(node => node.type !== "dialogue" ? node : ({
          ...node, data: { ...node.data, active: node.id === String(current), multiSelected: selection.has(node.data.index) }
        }));
        arranged.edges = arranged.edges.map(edge => {
          const kind = routeKinds.includes(edge.data.kind) ? edge.data.kind : "other";
          const color = "var(--dialogue-route-" + kind + ")";
          return { ...edge, markerEnd: { ...viewport.arrow, color, width: 10, height: 10 },
            data: { ...edge.data, kind, highlighted: isHighlighted(edge), routeSelected: selectedRoute === edge.data.number,
              selectRoute: () => selectConnector(edge.data.number),
              editRoute: routing => { selectConnector(edge.data.number, false); authoring.route(edge.data.routeKey, routing); },
              targetId: edge.target,
              reconnect: target => authoring.reconnect(edge.data.routeIndex, target),
            } };
        });
        return arranged;
      }
      function render() {
        const firstMount = !viewport;
        if (!viewport) {
          if (!details.open || document.getElementById("flow-pane").hidden) return;
          if (!window.tuaMountPreviewGraph) {
            if (loading) return;
            loading = true;
            graph.textContent = "Loading conversation map…";
            loadPreviewGraph().then(() => {
              loading = false;
              graph.textContent = "";
              render();
            }).catch(() => {
              graph.textContent = "Could not load the conversation map. Reload to retry.";
            });
            return;
          }
          viewport = window.tuaMountPreviewGraph(graph, {
            minZoom: 0.01, showGrid: true,
            viewport: state.viewport || { x: 0, y: 0, zoom: Number.isFinite(state.scale) ? state.scale : 1 },
            bounds: { x: 0, y: 0, width: ${graph.width}, height: ${graph.height} },
            onDragStart: (node, currentNodes) => {
              if (selection.has(node.data.index) && selection.size > 1) {
                groupDrag = { primary: node.data.key, initial: new Map(currentNodes.filter(item => selection.has(item.data.index)).map(item => [item.data.key, {...item.position}])), moved: [] };
              }
              selectionMenu.open = false;
            },
            onPositionsChange: currentNodes => {
              const positions = new Map(layout.map(row => [row.key, row]));
              for (const node of currentNodes) positions.set(node.data.key, { ...positions.get(node.data.key), key: node.data.key, ...node.position });
              if (groupDrag) {
                const start = groupDrag.initial.get(groupDrag.primary);
                const next = positions.get(groupDrag.primary);
                if (start && next) {
                  groupDrag.moved = [...groupDrag.initial].map(([key, point]) => ({ key, x: point.x + next.x - start.x, y: point.y + next.y - start.y }));
                  for (const row of groupDrag.moved) positions.set(row.key, { ...positions.get(row.key), ...row });
                }
              }
              return displayGraph([...positions.values()]);
            },
            onDragStop: node => {
              const moved = groupDrag?.moved;
              groupDrag = undefined;
              if (moved?.length) authoring.moveCards(moved);
              else authoring.move(node);
            },
            onPaneClick: () => { selection.clear(); syncSelection(); },
            onConnect: connection => authoring.connect(connection.source, connection.target),
            onViewportChange: camera => setZoom(camera.zoom),
            onViewportEnd: camera => {
              state.scale = camera.zoom;
              state.viewport = camera;
              save();
            },
          });
        }
        const arranged = displayGraph();
        viewport.update(arranged.nodes, arranged.edges, arranged.bounds);
        if (firstMount && !state.viewport) {
          if (arranged.bounds.width <= graph.clientWidth * 1.75 && arranged.bounds.height <= graph.clientHeight * 1.75) viewport.fit();
          else locate(0.75, true);
        }
        applyHighlights();
        const selected = arranged.edges.find(edge => edge.data.number === selectedRoute);
        document.getElementById("dialogue-reset-route").disabled = !selected?.data.manual;
      }
      const selectionMenu = document.querySelector(".map-selection-menu");
      let menuAnchor;
      let menuReturnFocus;
      const shortcut = /Mac|iPhone|iPad/.test(navigator.platform) ? "⌘" : "Ctrl+";
      for (const [id, key] of [["map-copy", "C"], ["map-paste", "V"], ["map-select-all", "A"]]) document.getElementById(id).querySelector("kbd").textContent = shortcut + key;
      function positionSelectionMenu() {
        if (!selectionMenu.open) return;
        const list = selectionMenu.querySelector("div[role=group]");
        const trigger = menuAnchor || selectionMenu.querySelector("summary").getBoundingClientRect();
        if (!menuAnchor && (trigger.bottom <= 0 || trigger.top >= window.innerHeight || !trigger.width)) { selectionMenu.open = false; return; }
        const below = window.innerHeight - trigger.bottom - 8;
        const above = trigger.top - 8;
        const placeAbove = below < list.scrollHeight && above > below;
        list.style.left = Math.max(8, Math.min(trigger.left, window.innerWidth - list.offsetWidth - 8)) + "px";
        list.style.top = placeAbove ? "auto" : trigger.bottom + "px";
        list.style.bottom = placeAbove ? window.innerHeight - trigger.top + "px" : "auto";
        list.style.maxHeight = Math.max(64, placeAbove ? above : below) + "px";
      }
      selectionMenu.addEventListener("toggle", () => {
        if (selectionMenu.open) positionSelectionMenu();
        else { menuAnchor = undefined; menuReturnFocus = undefined; }
      });
      window.addEventListener("resize", positionSelectionMenu);
      document.addEventListener("scroll", positionSelectionMenu, { capture:true, passive:true });
      selectionMenu.querySelector("summary").addEventListener("click", event => {
        event.preventDefault();
        if (selectionMenu.open) {
          closeSelectionMenu();
          return;
        }
        menuAnchor = undefined;
        menuReturnFocus = undefined;
        selectionMenu.open = true;
        positionSelectionMenu();
      });
      function closeSelectionMenu(restore = false) {
        const target = menuReturnFocus?.isConnected ? menuReturnFocus : selectionMenu.querySelector("summary");
        selectionMenu.open = false;
        menuAnchor = undefined;
        menuReturnFocus = undefined;
        if (restore) target?.focus({preventScroll:true});
      }
      function syncSelection(updateGraph = true) {
        state.selection = nodes.filter(node => selection.has(node.data.index)).map(node => node.data.key);
        save();
        authoring.selectCards(state.selection);
        document.getElementById("map-selection-label").textContent = selection.size ? selection.size + " selected" : "Selection";
        for (const id of ["map-copy", "map-copy-quick"]) document.getElementById(id).disabled = !selection.size || !graphFresh;
        for (const id of ["map-paste", "map-paste-quick"]) document.getElementById(id).disabled = clipboardKind !== "sections" || !graphFresh;
        document.getElementById("map-clear-selection").disabled = !selection.size;
        document.getElementById("map-fit-selection").disabled = !selection.size;
        if (updateGraph) render();
      }
      function chooseCard(index, modified = false) {
        if (!nodes.some(node => node.data.index === index)) return;
        if (modified) {
          if (selection.has(index)) selection.delete(index);
          else selection.add(index);
        } else selection = new Set([index]);
        const primary = selection.has(index) ? index : selection.has(current) ? current : selection.values().next().value ?? current;
        if (primary !== current) {
          keepSelection = true;
          document.dispatchEvent(new CustomEvent("dialogue-graph-select", { detail: primary }));
          keepSelection = false;
        } else syncSelection();
      }
      function copySections() {
        if (graphFresh && selection.size) authoring.copySections(nodes.filter(node => selection.has(node.data.index)).map(node => node.data.label));
      }
      function pasteSections() { if (graphFresh && clipboardKind === "sections") authoring.pasteSections(); }
      function selectAll() { selection = new Set(nodes.map(node => node.data.index)); syncSelection(); }
      document.getElementById("map-copy-quick").onclick = copySections;
      document.getElementById("map-paste-quick").onclick = pasteSections;
      document.getElementById("map-copy").onclick = () => { closeSelectionMenu(true); copySections(); };
      document.getElementById("map-paste").onclick = () => { closeSelectionMenu(true); pasteSections(); };
      document.getElementById("map-fit-selection").onclick = () => {
        closeSelectionMenu(true);
        const chosen = arrange(nodes, edges, layout, false, routeShape).nodes.filter(node => node.type === "dialogue" && selection.has(node.data.index));
        if (!chosen.length || !viewport) return;
        const left = Math.min(...chosen.map(node => node.position.x));
        const top = Math.min(...chosen.map(node => node.position.y));
        const right = Math.max(...chosen.map(node => node.position.x + node.width));
        const bottom = Math.max(...chosen.map(node => node.position.y + node.height));
        const zoom = Math.max(0.01, Math.min(1, graph.clientWidth / (right - left + 64), graph.clientHeight / (bottom - top + 64)));
        viewport.center((left + right) / 2, (top + bottom) / 2, zoom);
      };
      document.getElementById("map-select-all").onclick = () => { closeSelectionMenu(true); selectAll(); };
      document.getElementById("map-clear-selection").onclick = () => { closeSelectionMenu(true); selection.clear(); syncSelection(); };
      document.getElementById("graph-project").onclick = () => vscode.postMessage({command:"dialogueProject",uri:${jsonForHtml(uri)}});
      graph.addEventListener("click", event => {
        const card = event.target.closest(".dialogue-node");
        if (!card || event.target.closest(".node-route, .source, .react-flow__handle")) return;
        event.preventDefault(); event.stopPropagation();
        chooseCard(Number(card.dataset.sectionIndex), event.shiftKey || event.metaKey || event.ctrlKey);
      }, true);
      graph.addEventListener("contextmenu", event => {
        const card = event.target.closest(".dialogue-node");
        if (!card) return;
        event.preventDefault();
        const index = Number(card.dataset.sectionIndex);
        if (!selection.has(index)) chooseCard(index);
        menuReturnFocus = card.querySelector(".node-header button");
        menuAnchor = { left: event.clientX, top: event.clientY, bottom: event.clientY };
        selectionMenu.open = true;
        positionSelectionMenu();
        selectionMenu.querySelector("button:not(:disabled)")?.focus({ preventScroll: true });
      });
      document.getElementById("dialogue-graph-scroll").addEventListener("keydown", event => {
        if (event.target.matches("input,textarea,select") || event.target.isContentEditable) return;
        if (event.key === "Escape") { selection.clear(); syncSelection(); return; }
        if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
          const card = event.target.closest(".dialogue-node");
          if (!card) return;
          event.preventDefault();
          const index = Number(card.dataset.sectionIndex);
          if (!selection.has(index)) chooseCard(index);
          menuReturnFocus = card.querySelector(".node-header button");
          menuAnchor = card.getBoundingClientRect();
          selectionMenu.open = true;
          positionSelectionMenu();
          selectionMenu.querySelector("button:not(:disabled)")?.focus({preventScroll:true});
          return;
        }
        if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
        const key = event.key.toLowerCase();
        if (!["a","c","v"].includes(key)) return;
        event.preventDefault(); event.stopPropagation();
        if (key === "a") selectAll();
        else if (key === "c") copySections();
        else pasteSections();
      });
      document.addEventListener("pointerdown", event => { if (!selectionMenu.contains(event.target)) selectionMenu.open = false; });
      selectionMenu.addEventListener("keydown", event => {
        if (event.key === "Escape") {
          event.preventDefault(); closeSelectionMenu(true);
        } else if (selectionMenu.open && ["ArrowUp", "ArrowDown", "Home", "End"].includes(event.key)) {
          event.preventDefault();
          const buttons = [...selectionMenu.querySelectorAll("button:not(:disabled)")];
          const index = buttons.indexOf(document.activeElement);
          const next = event.key === "Home" ? 0 : event.key === "End" ? buttons.length - 1 : event.key === "ArrowDown" ? (index + 1) % buttons.length : index <= 0 ? buttons.length - 1 : index - 1;
          buttons[next]?.focus({preventScroll:true});
        }
      });

      window.addEventListener("message", ({data}) => {
        if (data.type !== "dialogueClipboard" || data.uri !== ${jsonForHtml(uri)}) return;
        clipboardKind = data.kind;
        clipboardCount = data.count || 0;
        const status = document.getElementById("map-clipboard-status");
        status.textContent = data.error || data.unavailable || (clipboardKind ? clipboardCount + (clipboardKind === "sections" ? " section" : " line") + (clipboardCount === 1 ? "" : "s") + " copied" + (clipboardKind === "lines" ? " · Paste in Write" : "") : "");
        status.hidden = !status.textContent;
        status.dataset.error = String(!!data.error);
        syncSelection(false);
      });
      document.addEventListener("dialogue-preview-freshness", event => { graphFresh = event.detail; if (!graphFresh) selectionMenu.open = false; syncSelection(false); });
      vscode.postMessage({command:"dialogueClipboardQuery",uri:${jsonForHtml(uri)}});
      function selectConnector(number, update = true) {
        selectedRoute = number;
        highlighted = number;
        if (update) render();
      }
      function isHighlighted(edge) {
        return highlighted === null ? edge.source === String(current) || edge.target === String(current)
          : edge.data.number === highlighted;
      }
      function applyHighlights() {
        for (const edge of edges) {
          const related = isHighlighted(edge);
          const path = document.getElementById(edge.id);
          path?.classList.toggle("selected", related);
          path?.classList.toggle("dimmed", !related);
          graph.querySelector('.dialogue-edge[data-route="' + edge.data.number + '"]')?.classList.toggle("related", related);
        }
      }
      document.getElementById("dialogue-zoom-in").onclick = () => viewport?.zoom(viewport.scale() * 1.2);
      document.getElementById("dialogue-zoom-out").onclick = () => viewport?.zoom(viewport.scale() / 1.2);
      document.getElementById("dialogue-zoom-reset").onclick = () => viewport?.zoom(1);
      document.getElementById("dialogue-zoom-fit").onclick = () => viewport?.fit();
      document.getElementById("dialogue-reset-route").onclick = () => {
        const selected = edges.find(edge => edge.data.number === selectedRoute);
        if (selected) authoring.route(selected.data.routeKey, null);
      };
      function locate(scale, showOutgoing = false) {
        const node = arrange(nodes, edges, layout, false, routeShape).nodes.find(node => node.id === String(current));
        if (!node || !viewport) return;
        const offset = showOutgoing
          ? Math.max(0, Math.min(graph.clientWidth / 4, (graph.clientWidth - node.width * scale) / 2 - 20)) / scale
          : 0;
        viewport.center(node.position.x + node.width / 2 + offset, node.position.y + node.height / 2, scale);
      }
      document.getElementById("dialogue-locate").onclick = () => locate(Math.max(0.85, viewport?.scale() || 0.85));
      document.addEventListener("dialogue-recenter", () => locate());
      document.addEventListener("dialogue-section-selected", event => {
        current = event.detail;
        if (!keepSelection && !(restoringSelection && selection.has(current))) selection = new Set(nodes.some(node => node.data.index === current) ? [current] : []);
        restoringSelection = false;
        authoring.select(current);
        syncSelection(false);
        document.getElementById("dialogue-locate").disabled = !nodes.some(node => node.id === String(current));
        highlighted = null;
        selectedRoute = null;
        render();
      });
      document.addEventListener("dialogue-layout-changed", () => render());
      function highlight(event) {
        const route = event.target.closest("[data-route]");
        if (!route) return;
        const number = Number(route.dataset.route);
        if (number === highlighted) return;
        highlighted = number;
        // These bounded routes are all mounted. Update the highlight without
        // replacing the focused React Flow edge label during a keyboard gesture.
        applyHighlights();
      }
      details.addEventListener("focusin", highlight);
      details.addEventListener("mouseover", highlight);
      details.addEventListener("click", event => {
        const badge = event.target.closest(".dialogue-edge");
        if (badge) {
          const sources = document.getElementById("map-route-sources");
          if (sources) sources.open = true;
          document.querySelector("#dialogue-route-" + badge.dataset.route + " button")?.focus();
        }
      });
    }`,
  };
}

module.exports = { dialogueGraphLayout, dialogueGraph };
