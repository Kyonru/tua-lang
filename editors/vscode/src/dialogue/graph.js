"use strict";

const { jsonForHtml } = require("../shared/webview");
const { sectionKey, routeLayoutKey, normalizeLayout, routedDialogueEdge, arrangedGraph } = require("./graph-layout");
const { graphAuthoringHtml, AUTHORING_STYLES, installGraphAuthoring } = require("./graph-authoring");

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
    speakerId: line.speaker, color: /^#[0-9a-f]{6}$/i.test(line.character?.color || "") ? line.character.color : undefined,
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
    edge.geometry = { sx: columnRight[edge.sourceColumn], sy: edge.start, tx: endX, ty: edge.end,
      targetLeft: edge.targetSide === "left", sourceX, targetX, middleY: edge.outerY ?? (edge.start + edge.end) / 2 };
    edge.path = "M " + columnRight[edge.sourceColumn] + " " + edge.start + " H " + sourceX;
    if (edge.outerY !== undefined) edge.path += " V " + edge.outerY + " H " + targetX;
    edge.path += " V " + edge.end + " H " + endX;
  }
  return { nodes, edges, omitted, width: x, height: bottom + outerRoutes * 26 + 20 };
}

function dialogueGraph(preview, link, uri = "", registerSource, speakers = new Map(), savedLayout = []) {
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
      index: node.index, key: sectionKey(node), label: node.label, source: registerSource(node.range),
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
    data: { number: edge.number, routeKey: routeLayoutKey(graph.nodes[edge.section], edge), geometry: edge.geometry, routing: { sourceX: edge.geometry.sourceX, targetX: edge.geometry.targetX, middleY: edge.geometry.middleY }, label: edge.label, path: edge.path, x: (edge.geometry.sourceX + edge.geometry.targetX) / 2, y: edge.geometry.middleY, kind: edge.kind, sourceOffset: edge.start - graph.nodes[edge.section].y, targetOffset: edge.end - graph.nodes[edge.targetIndex].y },
  }));
  const editableSections = preview.sections.slice(0, 200).map(section => ({
    label: section.label, limited: section.lines.length > 100, lines: section.lines.slice(0, 100).map(line => ({ id: line.id, speaker: line.speaker, text: line.text || "", authored: line.authored, end: line.end, choiceCount: line.choices?.length || 0, character: line.character && { name: line.character.name, color: /^#[0-9a-f]{6}$/i.test(line.character.color || "") ? line.character.color : undefined, editableColor: line.character.editableColor } })),
  }));
  const editableCounts = new Map();
  const editableRoutes = preview.routes.flatMap((route, index) => {
    const count = editableCounts.get(route.section) || 0;
    if (route.section >= editableSections.length || count >= 200) return [];
    editableCounts.set(route.section, count + 1);
    const choice = preview.sections[route.section]?.lines?.[route.line]?.choices?.[route.choice];
    return [{ index, section: route.section, target: route.target, kind: route.kind, text: choice?.authored ?? choice?.text }];
  });
  const externalRoutes = preview.routes.filter(route => route.target.includes("#"));
  const routes = graph.edges.map(edge => `<li id="dialogue-route-${edge.number}" data-route="${edge.number}" class="route-${Object.hasOwn(ROUTE_LABELS, edge.kind) ? edge.kind : "other"}">${link(edge.label, edge.range)}</li>`).join("");
  return {
    html: `<details class="dialogue-map" data-section-count="${graph.nodes.length}"><summary>Conversation map · ${graph.nodes.length} sections · ${graph.edges.length} routes</summary>
      <div class="map-header"><div><div class="map-title">Conversation map</div><div class="map-meta">${graph.nodes.length} sections · ${graph.edges.length} authored routes${graph.edges.length ? " · Drag connectors to adjust" : ""}</div></div><div class="dialogue-zoom" role="group" aria-label="Conversation map zoom"><button id="dialogue-zoom-out" aria-label="Zoom out">−</button><output id="dialogue-zoom-level">100%</output><button id="dialogue-zoom-in" aria-label="Zoom in">+</button><button id="dialogue-zoom-reset">Reset zoom</button><button id="dialogue-zoom-fit">Fit</button><button id="dialogue-locate">Locate section</button><button id="dialogue-reset-route" disabled title="Restore the selected connector to automatic routing">Reset connector</button><button id="graph-toggle-tools" aria-expanded="false" aria-controls="dialogue-graph-tools">Edit graph</button></div></div>
      <div class="graph-workspace">
      <div id="dialogue-graph-scroll" tabindex="0" role="region" aria-label="Conversation map; drag cards to arrange, drag empty space to pan, Control and wheel or plus and minus keys to zoom">
        <div id="dialogue-graph" class="dialogue-editable"></div>
      </div>${graphAuthoringHtml()}</div>
      ${graph.omitted || preview.sections.length > graph.nodes.length ? '<p class="meta">Map limited to 40 sections and 80 routes. Routes with missing, ambiguous, cross-file or undisplayed destinations are omitted. Open Dialogue Project for the full map.</p>' : ""}
      ${externalRoutes.length ? `<div class="map-meta">Cross-file connections</div><ul class="dialogue-route-list">${externalRoutes.map(route => `<li>${link(route.target,route.range)} ${route.external?.uri ? `<button data-external="${preview.routes.indexOf(route)}">Open entry</button>` : ""}</li>`).join("")}</ul>` : ""}
      ${routes ? `<div class="map-meta">Select a route number to find its source link.</div><ol class="dialogue-route-list" aria-label="Map route source links">${routes}</ol>` : '<p>No drawable routes.</p>'}
      </details>`,
    styles: AUTHORING_STYLES + `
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
      const setZoom = scale => document.getElementById("dialogue-zoom-level").textContent = Math.round(scale * 100) + "%";
      setZoom(state.scale);
      const authoring = (${installGraphAuthoring.toString()})(
        ${jsonForHtml(uri)}, ${jsonForHtml(editableSections)}, ${jsonForHtml(editableRoutes)}, nodes, layout, ${jsonForHtml(preview.projectEntries || [])}, ${jsonForHtml(preview.authoringSpeakers || [])},
        next => { layout = next; render(); }
      );
      function displayGraph(temporary) {
        const arranged = arrange(nodes, edges, temporary || layout, !!temporary, routeShape);
        if (!temporary && !layout.some(row => Number.isFinite(row.x) || row.group || row.routing)) {
          arranged.bounds = { x: 0, y: 0, width: ${graph.width}, height: ${graph.height} };
        }
        arranged.nodes = arranged.nodes.map(node => node.type !== "dialogue" ? node : ({
          ...node, data: { ...node.data, active: node.id === String(current) }
        }));
        arranged.edges = arranged.edges.map(edge => {
          const kind = routeKinds.includes(edge.data.kind) ? edge.data.kind : "other";
          const color = "var(--dialogue-route-" + kind + ")";
          return { ...edge, markerEnd: { ...viewport.arrow, color },
            data: { ...edge.data, kind, highlighted: isHighlighted(edge), routeSelected: selectedRoute === edge.data.number,
              selectRoute: () => selectConnector(edge.data.number),
              editRoute: routing => { selectConnector(edge.data.number, false); authoring.route(edge.data.routeKey, routing); },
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
            viewport: state.viewport || { x: 0, y: 0, zoom: Number.isFinite(state.scale) ? state.scale : 1 },
            bounds: { x: 0, y: 0, width: ${graph.width}, height: ${graph.height} },
            onPositionsChange: currentNodes => {
              const positions = new Map(layout.map(row => [row.key, row]));
              for (const node of currentNodes) positions.set(node.data.key, { ...positions.get(node.data.key), key: node.data.key, ...node.position });
              return displayGraph([...positions.values()]);
            },
            onDragStop: node => authoring.move(node),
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
        if (firstMount && !state.viewport && Math.min(graph.clientWidth / ${graph.width}, graph.clientHeight / ${graph.height}) >= .65) {
          viewport.fit();
        }
        applyHighlights();
        const selected = arranged.edges.find(edge => edge.data.number === selectedRoute);
        document.getElementById("dialogue-reset-route").disabled = !selected?.data.manual;
      }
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
      document.getElementById("dialogue-locate").onclick = () => {
        const node = arrange(nodes, edges, layout, false, routeShape).nodes.find(node => node.id === String(current));
        if (node) viewport?.center(node.position.x + node.width / 2, node.position.y + node.height / 2);
      };
      document.addEventListener("dialogue-section-selected", event => {
        current = event.detail;
        authoring.select(current);
        document.getElementById("dialogue-locate").disabled = !nodes.some(node => node.id === String(current));
        highlighted = null;
        selectedRoute = null;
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
