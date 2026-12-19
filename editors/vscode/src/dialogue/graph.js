"use strict";

const { jsonForHtml } = require("../shared/webview");

const NODE_WIDTH = 320;
const HEADER_HEIGHT = 42;
const EXCERPT_HEIGHT = 36;
const ROUTE_HEIGHT = 36;
const FOOTER_HEIGHT = 28;
const MAX_EXCERPTS = 3;
const ROUTE_LABELS = {
  choice: "Choice", fallback: "No available choices", wait: "After wait",
  branchTrue: "Condition true", branchFalse: "Condition false",
  actionSuccess: "Action succeeds", actionFailure: "Action fails",
};

function shortText(text, limit = 160) {
  const value = (text || "").trim().replace(/\s+/gu, " ");
  return value.length > limit ? value.slice(0, limit) + "…" : value;
}

function authoredText(value) {
  return shortText(value?.rich?.map(run => run.text).join("") || value?.text);
}

function sectionExcerpts(section) {
  const lines = [];
  for (const line of section.lines || []) {
    if (line.text?.trim()) lines.push(line);
    if (lines.length === MAX_EXCERPTS) break;
  }
  if (lines.length) return lines.map(line => ({
    text: authoredText(line),
    speaker: line.character?.name || line.speaker || "",
    speakerId: line.speaker,
  }));
  return [{ text: section.action ? "Action: " + section.action :
    section.wait != null ? "Wait " + section.wait + " seconds" : "No dialogue lines", speaker: "" }];
}

// Lay out the authored destinations in breadth-first columns. Every section
// remains visible, including disconnected roots and cycles. Routes that skip
// columns or return to an earlier one use lanes outside the card area.
function dialogueGraphLayout(preview) {
  const nodes = preview.sections.slice(0, 40).map((section, index) => ({
    ...section, index, excerpts: sectionExcerpts(section), incoming: [], outgoing: [],
  }));
  const labels = new Map();
  preview.sections.forEach((section, index) => {
    const matches = labels.get(section.label) || [];
    matches.push(index);
    labels.set(section.label, matches);
  });
  const edges = [];
  let omitted = 0;
  for (const route of preview.routes) {
    const targets = labels.get(route.target);
    if (!nodes[route.section] || targets?.length !== 1 || !nodes[targets[0]] || edges.length >= 80) {
      omitted++;
      continue;
    }
    const source = nodes[route.section];
    const target = nodes[targets[0]];
    const choice = source.lines?.[route.line]?.choices?.[route.choice];
    const text = authoredText(choice) || ROUTE_LABELS[route.kind] || route.kind;
    const edge = {
      ...route, targetIndex: target.index, number: edges.length + 1, text,
      label: source.label + " → " + route.target + ": " + text,
    };
    source.outgoing.push(edge);
    target.incoming.push(edge);
    edges.push(edge);
  }

  const columns = [];
  for (const root of nodes) {
    if (root.column !== undefined) continue;
    root.column = 0;
    const queue = [root];
    for (const node of queue) {
      (columns[node.column] ||= []).push(node);
      for (const edge of node.outgoing) {
        const target = nodes[edge.targetIndex];
        if (target.column !== undefined) continue;
        target.column = node.column + 1;
        queue.push(target);
      }
    }
  }

  const bottom = Math.max(20, ...columns.map((column, index) => {
    // Stagger adjacent columns so their facing endpoints do not share a
    // horizontal segment when two cards begin at the same height.
    let y = 20 + index * 9;
    for (const node of column) {
      node.y = y;
      node.bodyHeight = Math.max(node.excerpts.length * EXCERPT_HEIGHT, node.incoming.length * 18 - HEADER_HEIGHT + 16);
      node.routeOffset = HEADER_HEIGHT + node.bodyHeight;
      node.height = node.routeOffset + node.outgoing.length * ROUTE_HEIGHT + FOOTER_HEIGHT;
      node.incoming.forEach((edge, i) => { edge.end = y + 18 + i * 18; });
      node.outgoing.forEach((edge, i) => { edge.start = y + node.routeOffset + i * ROUTE_HEIGHT + ROUTE_HEIGHT / 2; });
      y += node.height + 36;
    }
    return y;
  }));

  const corridors = columns.map(() => []);
  const allocateLane = (column, a, b) => {
    const low = Math.min(a, b) - 14;
    const high = Math.max(a, b) + 14;
    const lanes = corridors[column];
    let lane = lanes.findIndex(intervals => intervals.every(([start, end]) => high < start || low > end));
    if (lane < 0) lane = lanes.push([]) - 1;
    lanes[lane].push([low, high]);
    return lane;
  };
  let outerRoutes = 0;
  for (const edge of edges) {
    const source = nodes[edge.section];
    const target = nodes[edge.targetIndex];
    edge.targetSide = target.column > source.column ? "left" : "right";
    edge.sourceColumn = source.column;
    edge.targetColumn = edge.targetSide === "left" ? target.column - 1 : target.column;
    if (edge.sourceColumn === edge.targetColumn) {
      edge.sourceLane = edge.targetLane = allocateLane(edge.sourceColumn, edge.start, edge.end);
    } else {
      edge.outerY = bottom + 20 + outerRoutes++ * 26;
      edge.sourceLane = allocateLane(edge.sourceColumn, edge.start, edge.outerY);
      edge.targetLane = allocateLane(edge.targetColumn, edge.end, edge.outerY);
    }
  }

  let x = 20;
  const columnRight = columns.map((column, index) => {
    for (const node of column) node.x = x;
    const right = x + NODE_WIDTH;
    x = right + Math.max(100, 54 + corridors[index].length * 28);
    return right;
  });
  for (const edge of edges) {
    const sourceX = columnRight[edge.sourceColumn] + 26 + edge.sourceLane * 28;
    const targetX = columnRight[edge.targetColumn] + 26 + edge.targetLane * 28;
    const endX = nodes[edge.targetIndex].x + (edge.targetSide === "right" ? NODE_WIDTH : 0);
    edge.x = sourceX;
    edge.y = edge.outerY === undefined ? (edge.start + edge.end) / 2 : edge.start + 12;
    edge.path = "M " + columnRight[edge.sourceColumn] + " " + edge.start + " H " + sourceX;
    if (edge.outerY !== undefined) edge.path += " V " + edge.outerY + " H " + targetX;
    edge.path += " V " + edge.end + " H " + endX;
  }
  return { nodes, edges, omitted, width: x, height: bottom + outerRoutes * 26 + 20 };
}

function dialogueGraph(preview, link, uri = "", registerSource, speakers = new Map()) {
  if (!preview?.sections?.length) return { html: "", styles: "", script: "" };
  const graph = dialogueGraphLayout(preview);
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
      index: node.index, label: node.label, source: registerSource(node.range),
      kind: node.index === 0 ? "Default entry" : node.action ? "Action" : node.wait != null ? "Wait" : "",
      excerpts: node.excerpts.map(line => {
        const index = speakers.get(line.speakerId);
        return { ...line, speakerColor: index === undefined ? undefined : index % 4 };
      }),
      bodyHeight: node.bodyHeight,
      lines: node.lines?.length || 0,
      routes: routeCounts.get(node.index) || 0,
      choices: node.outgoing.map(edge => ({
        number: edge.number, text: edge.text, target: edge.target, targetIndex: edge.targetIndex,
        kind: Object.hasOwn(ROUTE_LABELS, edge.kind) ? edge.kind : "other",
      })),
    },
  }));
  const edges = graph.edges.map(edge => ({
    id: "dialogue-path-" + edge.number,
    type: "route",
    source: String(edge.section), target: String(edge.targetIndex),
    sourceHandle: "exit", targetHandle: edge.targetSide === "left" ? "entry-left" : "entry",
    data: { number: edge.number, label: edge.label, path: edge.path, x: edge.x, y: edge.y, kind: edge.kind },
  }));
  const routes = graph.edges.map(edge => `<li id="dialogue-route-${edge.number}" data-route="${edge.number}" class="route-${Object.hasOwn(ROUTE_LABELS, edge.kind) ? edge.kind : "other"}">${link(edge.label, edge.range)}</li>`).join("");
  return {
    html: `<details class="dialogue-map" data-section-count="${graph.nodes.length}"><summary>Conversation map · ${graph.nodes.length} sections · ${graph.edges.length} routes</summary>
      <div class="map-header"><div><div class="map-title">Conversation map</div><div class="map-meta">${graph.nodes.length} sections · ${graph.edges.length} authored routes</div></div><div class="dialogue-zoom" role="group" aria-label="Conversation map zoom"><button id="dialogue-zoom-out" aria-label="Zoom out">−</button><output id="dialogue-zoom-level">100%</output><button id="dialogue-zoom-in" aria-label="Zoom in">+</button><button id="dialogue-zoom-reset">Reset zoom</button><button id="dialogue-zoom-fit">Fit</button><button id="dialogue-locate">Locate section</button></div></div>
      <div id="dialogue-graph-scroll" tabindex="0" role="region" aria-label="Conversation map; drag to pan, Control and wheel or plus and minus keys to zoom">
        <div id="dialogue-graph"></div>
      </div>
      ${graph.omitted || preview.sections.length > graph.nodes.length ? '<p class="meta">Map limited to 40 sections and 80 routes. Routes with missing, ambiguous or undisplayed destinations are omitted. Use the outline and Problems for full source details.</p>' : ""}
      ${routes ? `<div class="map-meta">Select a route number to find its source link.</div><ol class="dialogue-route-list" aria-label="Map route source links">${routes}</ol>` : '<p>No drawable routes.</p>'}
      </details>`,
    styles: `
      .dialogue-map{margin:24px 0}.dialogue-map>summary{font-weight:600;color:var(--vscode-foreground)}
      .dialogue-zoom{display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:12px 0}
      .dialogue-zoom output{min-width:4ch;font-variant-numeric:tabular-nums}
      #dialogue-graph-scroll{height:360px;overflow:hidden;border:1px solid var(--vscode-contrastBorder,var(--vscode-panel-border));touch-action:none}
      #dialogue-graph-scroll:focus-visible{outline:2px solid var(--vscode-focusBorder);outline-offset:2px}
      #dialogue-graph{position:relative;width:100%;height:100%}
      #dialogue-graph .dialogue-route-path{stroke:var(--route-color,var(--vscode-descriptionForeground));stroke-width:1.8}
      #dialogue-graph .dialogue-route-path.selected{stroke:var(--route-color,var(--vscode-focusBorder));stroke-width:3}
      #dialogue-graph .dialogue-route-path.dimmed{opacity:.35}
      #dialogue-graph .dialogue-edge{border-color:var(--route-color,var(--vscode-panel-border))}
      #dialogue-graph .dialogue-edge.related{outline:1px solid var(--route-color,var(--vscode-focusBorder));outline-offset:1px}
      .dialogue-node:has([aria-current="true"]){border-color:var(--vscode-focusBorder)}

      .dialogue-node{width:100%;height:100%;box-sizing:border-box}
      .dialogue-edge{position:absolute;width:24px;height:24px;padding:0;font-size:11px;border-radius:50%;background:var(--vscode-editorWidget-background);border:1px solid var(--vscode-editorWidget-border,var(--vscode-panel-border))}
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
      const nodes = ${jsonForHtml(nodes)};
      const edges = ${jsonForHtml(edges)};
      const routeKinds = ${jsonForHtml(Object.keys(ROUTE_LABELS))};
      let viewport;
      let loading = false;
      let current = 0;
      let highlighted = null;
      const setZoom = scale => document.getElementById("dialogue-zoom-level").textContent = Math.round(scale * 100) + "%";
      setZoom(state.scale);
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
            viewport: state.viewport || { x: 0, y: 0, zoom: Number.isFinite(state.scale) ? state.scale : 1 },
            bounds: { x: 0, y: 0, width: ${graph.width}, height: ${graph.height} },
            onViewportChange: camera => setZoom(camera.zoom),
            onViewportEnd: camera => {
              state.scale = camera.zoom;
              state.viewport = camera;
              save();
            },
          });
        }
        viewport.update(nodes.map(node => ({ ...node, data: { ...node.data, active: node.id === String(current) } })),
          edges.map(edge => {
            const kind = routeKinds.includes(edge.data.kind) ? edge.data.kind : "other";
            const color = "var(--dialogue-route-" + kind + ")";
            return { ...edge, markerEnd: { ...viewport.arrow, color },
              data: { ...edge.data, kind, highlighted: isHighlighted(edge) } };
          }));
        if (firstMount && !state.viewport && Math.min(graph.clientWidth / ${graph.width}, graph.clientHeight / ${graph.height}) >= .65) {
          viewport.fit();
        }
        applyHighlights();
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
      document.getElementById("dialogue-locate").onclick = () => {
        const node = nodes.find(node => node.id === String(current));
        if (node) viewport?.center(node.position.x + node.width / 2, node.position.y + node.height / 2);
      };
      document.addEventListener("dialogue-section-selected", event => {
        current = event.detail;
        document.getElementById("dialogue-locate").disabled = !nodes.some(node => node.id === String(current));
        highlighted = null;
        render();
      });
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
        if (badge) document.querySelector("#dialogue-route-" + badge.dataset.route + " button")?.focus();
      });
    }`,
  };
}

module.exports = { dialogueGraphLayout, dialogueGraph };
