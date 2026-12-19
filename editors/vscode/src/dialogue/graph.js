"use strict";

const { jsonForHtml } = require("../shared/webview");

const ROUTE_LABELS = {
  choice: "Choice", fallback: "No available choices", wait: "After wait",
  branchTrue: "Condition true", branchFalse: "Condition false",
  actionSuccess: "Action succeeds", actionFailure: "Action fails",
};

// Source order is deliberate: disconnected sections and cycles remain visible.
// This is geometry over compiler facts, not a reachability analysis.
function dialogueGraphLayout(preview) {
  const nodes = preview.sections.slice(0, 40).map((section, index) => ({
    ...section, index, ports: [],
  }));
  const labels = new Map();
  preview.sections.forEach((section, index) => {
    const matches = labels.get(section.label) || [];
    matches.push(index);
    labels.set(section.label, matches);
  });
  const lanes = [];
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
    const edge = {
      ...route, targetIndex: target.index, number: edges.length + 1,
      label: source.label + " → " + route.target + ": " + (ROUTE_LABELS[route.kind] || route.kind),
    };
    source.ports.push({ edge, endpoint: "start" });
    target.ports.push({ edge, endpoint: "end" });
    edges.push(edge);
  }

  // Give incoming and outgoing routes their own endpoints on the right edge.
  // Crowded sections grow vertically, keeping arrowheads independently visible.
  let y = 20;
  for (const node of nodes) {
    node.y = y;
    node.height = Math.max(70, 40 + Math.max(0, node.ports.length - 1) * 28);
    node.ports.forEach(({ edge, endpoint }, index) => {
      edge[endpoint] = node.y + 20 + index * 28;
    });
    delete node.ports;
    y += node.height + 30;
  }

  for (const edge of edges) {
    const low = Math.min(edge.start, edge.end) - 16;
    const high = Math.max(edge.start, edge.end) + 16;
    let lane = lanes.findIndex(intervals => intervals.every(([a, b]) => high < a || low > b));
    if (lane < 0) lane = lanes.push([]) - 1;
    lanes[lane].push([low, high]);
    edge.x = 300 + lane * 36;
    edge.y = (edge.start + edge.end) / 2;
    edge.path = "M 260 " + edge.start + " H " + edge.x + " V " + edge.end + " H 260";
  }
  return { nodes, edges, omitted, width: Math.max(360, 340 + lanes.length * 36), height: y };

}

function dialogueGraph(preview, link, uri = "", registerSource) {
  if (!preview?.sections?.length) return { html: "", styles: "", script: "" };
  const graph = dialogueGraphLayout(preview);
  const nodes = graph.nodes.map(node => ({
    id: String(node.index),
    type: "dialogue",
    position: { x: 20, y: node.y },
    width: 240,
    height: node.height,
    data: {
      index: node.index, label: node.label, source: registerSource(node.range),
      kind: node.index === 0 ? "Default entry" : node.action ? "Action" : node.wait != null ? "Wait" : "Section",
    },
  }));
  const edges = graph.edges.map(edge => ({
    id: "dialogue-path-" + edge.number,
    type: "route",
    source: String(edge.section), target: String(edge.targetIndex),
    sourceHandle: "exit", targetHandle: "entry",
    data: { number: edge.number, label: edge.label, path: edge.path, x: edge.x, y: edge.y, kind: edge.kind },
  }));
  const routes = graph.edges.map(edge => `<li id="dialogue-route-${edge.number}" data-route="${edge.number}" class="route-${Object.hasOwn(ROUTE_LABELS, edge.kind) ? edge.kind : "other"}">${link(edge.label, edge.range)}</li>`).join("");
  return {
    html: `<details class="dialogue-map"><summary>Conversation map · ${graph.nodes.length} sections · ${graph.edges.length} routes</summary>
      <p class="meta">Authored routes in source order. Arrows point to destinations. Select a route number to find its source link below. Mock results do not remove routes.</p>
      <div class="dialogue-zoom" role="group" aria-label="Conversation map zoom"><button id="dialogue-zoom-out" aria-label="Zoom out">−</button><output id="dialogue-zoom-level">100%</output><button id="dialogue-zoom-in" aria-label="Zoom in">+</button><button id="dialogue-zoom-reset">Reset zoom</button><button id="dialogue-zoom-fit">Fit</button></div>
      <div id="dialogue-graph-scroll" tabindex="0" role="region" aria-label="Conversation map; drag to pan, Control and wheel or plus and minus keys to zoom">
        <div id="dialogue-graph"></div>
      </div>
      ${graph.omitted || preview.sections.length > graph.nodes.length ? '<p class="meta">Map limited to 40 sections and 80 routes. Routes with missing, ambiguous or undisplayed destinations are omitted. Use the outline and Problems for full source details.</p>' : ""}
      ${routes ? `<ol class="dialogue-route-list" aria-label="Map route source links">${routes}</ol>` : '<p>No drawable routes.</p>'}
      </details>`,
    styles: `
      .dialogue-map{margin:24px 0}.dialogue-map>summary{font-weight:600;color:var(--vscode-foreground)}
      .dialogue-zoom{display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin:12px 0}
      .dialogue-zoom output{min-width:4ch;font-variant-numeric:tabular-nums}
      #dialogue-graph-scroll{height:360px;overflow:hidden;border:1px solid var(--vscode-contrastBorder,var(--vscode-panel-border));touch-action:none}
      #dialogue-graph-scroll:focus-visible{outline:2px solid var(--vscode-focusBorder);outline-offset:2px}
      #dialogue-graph{position:relative;width:100%;height:100%}
      .dialogue-map {
        --dialogue-route-choice: var(--vscode-charts-blue,#5294e2);
        --dialogue-route-wait: var(--vscode-charts-purple,#b27fe0);
        --dialogue-route-fallback: var(--vscode-charts-orange,#d68640);
        --dialogue-route-branchTrue: var(--vscode-charts-green,#4b9b65);
        --dialogue-route-branchFalse: var(--vscode-charts-yellow,#c8a832);
        --dialogue-route-actionSuccess: var(--vscode-charts-green,#4b9b65);
        --dialogue-route-actionFailure: var(--vscode-charts-red,#df6767);
        --dialogue-route-other: var(--vscode-descriptionForeground);
      }
      .dialogue-route-list li::marker{color:var(--route-color,var(--vscode-descriptionForeground))}
      .dialogue-map .route-choice{--route-color:var(--dialogue-route-choice)}
      .dialogue-map .route-wait{--route-color:var(--dialogue-route-wait)}
      .dialogue-map .route-fallback{--route-color:var(--dialogue-route-fallback)}
      .dialogue-map .route-branchTrue{--route-color:var(--dialogue-route-branchTrue)}
      .dialogue-map .route-branchFalse{--route-color:var(--dialogue-route-branchFalse)}
      .dialogue-map .route-actionSuccess{--route-color:var(--dialogue-route-actionSuccess)}
      .dialogue-map .route-actionFailure{--route-color:var(--dialogue-route-actionFailure)}
      #dialogue-graph .dialogue-route-path{stroke:var(--route-color,var(--vscode-descriptionForeground));stroke-width:1.8}
      #dialogue-graph .dialogue-route-path.selected{stroke:var(--route-color,var(--vscode-focusBorder));stroke-width:3}
      #dialogue-graph .dialogue-route-path.dimmed{opacity:.35}
      #dialogue-graph .dialogue-edge{border-color:var(--route-color,var(--vscode-panel-border))}
      #dialogue-graph .dialogue-edge.related{outline:1px solid var(--route-color,var(--vscode-focusBorder));outline-offset:1px}
      .dialogue-node:has([aria-current="true"]){border-color:var(--vscode-focusBorder)}

      .dialogue-node{width:240px;height:100%;box-sizing:border-box;padding:8px 12px;background:var(--vscode-editor-background);border:1px solid var(--vscode-foreground)}
      .dialogue-node .source{display:block;width:100%;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
      .dialogue-node small{color:var(--vscode-descriptionForeground)}
      .dialogue-edge{position:absolute;width:24px;height:24px;padding:0;font-size:11px;border-radius:50%;background:var(--vscode-editorWidget-background);border:1px solid var(--vscode-editorWidget-border,var(--vscode-panel-border))}
      .dialogue-route-list li:focus-within{outline:1px solid var(--vscode-focusBorder)}`,
    script: `{
      const saved = vscode.getState();
      const state = saved?.dialogueMap?.uri === ${jsonForHtml(uri)} ? saved.dialogueMap : { uri: ${jsonForHtml(uri)}, open: false, scale: 1 };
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
      document.addEventListener("dialogue-section-selected", event => {
        current = event.detail;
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
