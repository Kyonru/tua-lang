"use strict";

const { escapeHtml, jsonForHtml, webviewDocument } = require("../shared/webview");

const { restoreGraphState } = require("./selection");

const GRAPH_LAYOUT = {
  columnWidth: 320,
  nodeHeight: 68,
  nodeWidth: 158,
  paddingX: 88,
  paddingY: 64,
  routeGap: 32,
  portGap: 28,
  laneGap: 16,
  labelWidth: 150,
  rowHeight: 148,
};

// Serialize the whole helper closure so bundled names and dependencies stay together.
function graphHelpers() {
function statePastelHue(index) {
  return (210 + index * 137.508) % 360;
}

function connectionRoutes(edges, depth, portGap = 28) {
  const routes = edges.map(edge => {
    const sourceDepth = depth.get(edge.source) || 0;
    const targetDepth = depth.get(edge.target) || 0;
    const kind = edge.source === edge.target ? "loop" : sourceDepth === targetDepth ? "vertical" :
      targetDepth < sourceDepth ? "backward" : targetDepth - sourceDepth > 1 ? "longForward" : "forward";
    return { kind, sourceDepth, targetDepth };
  });
  const maxDepth = Math.max(0, ...depth.values());
  const sameColumnCounts = new Map();
  const ports = new Map();
  const addPort = (name, side, index, endpoint) => {
    const key = JSON.stringify([name, side]);
    const group = ports.get(key) || [];
    group.push({ index, endpoint });
    ports.set(key, group);
  };

  for (const [index, route] of routes.entries()) {
    const edge = edges[index];
    let sourceSide = route.kind === "backward" ? "left" : "right";
    let targetSide = route.kind === "backward" ? "right" : "left";
    if (route.kind === "loop" || route.kind === "vertical") {
      const count = sameColumnCounts.get(route.sourceDepth) || 0;
      // Prefer the outer edge of the graph for loops; alternate within an
      // interior column so heavily connected states can use both sides.
      sourceSide = route.sourceDepth === maxDepth ? "right" :
        route.sourceDepth === 0 ? "left" : count % 2 === 0 ? "right" : "left";
      targetSide = sourceSide;
      sameColumnCounts.set(route.sourceDepth, count + 1);
    }
    route.sourceSide = sourceSide;
    route.targetSide = targetSide;
    route.sourceGap = route.sourceDepth - (sourceSide === "left" ? 1 : 0);
    route.targetGap = route.targetDepth - (targetSide === "left" ? 1 : 0);
    route.sourceBank = sourceSide === "right" ? "left" : "right";
    // A same-column connection travels across the lane between its two
    // distinct vertical tracks, giving even self-transitions an event label.
    route.targetBank = sourceSide === targetSide
      ? (route.sourceBank === "left" ? "right" : "left")
      : targetSide === "left" ? "right" : "left";
    route.band = route.kind === "forward" ? "local" :
      route.kind === "backward" ? "bottom" : "top";
    addPort(edge.source, sourceSide, index, "source");
    addPort(edge.target, targetSide, index, "target");
  }

  for (const group of ports.values()) {
    group.sort((left, right) => {
      const a = edges[left.index];
      const b = edges[right.index];
      const other = (edge, endpoint) => endpoint === "source" ? edge.target : edge.source;
      return other(a, left.endpoint).localeCompare(other(b, right.endpoint)) ||
        a.transition.event.localeCompare(b.transition.event) || left.index - right.index ||
        left.endpoint.localeCompare(right.endpoint);
    });
    group.forEach(({ index, endpoint }, position) => {
      routes[index][endpoint + "Offset"] = (position - (group.length - 1) / 2) * portGap;
    });
  }
  return routes;
}

function stateLayout(machine, edges, config) {
  const stateByName = new Map(machine.states.map((state) => [state.name, state]));
  const colorIndexByName = new Map(
    machine.states.map((state, index) => [state.name, index]),
  );
  const names = machine.states.map((state) => state.name);
  const hasWildcard = edges.some((edge) => edge.source === "*");
  if (hasWildcard) names.push("*");

  const depth = new Map([[machine.initial, 0]]);
  const queue = [machine.initial];
  while (queue.length > 0) {
    const source = queue.shift();
    const nextDepth = (depth.get(source) || 0) + 1;
    for (const edge of edges.filter((candidate) => candidate.source === source)) {
      if (!depth.has(edge.target)) {
        depth.set(edge.target, nextDepth);
        queue.push(edge.target);
      }
    }
  }

  const fallbackDepth = Math.max(0, ...depth.values()) + 1;
  for (const name of names) {
    if (name !== "*" && !depth.has(name)) depth.set(name, fallbackDepth);
  }
  if (hasWildcard) {
    for (const name of names) {
      if (name !== "*") depth.set(name, (depth.get(name) || 0) + 1);
    }
    depth.set("*", 0);
  }

  const columns = new Map();
  for (const name of names) {
    const columnDepth = depth.get(name) || 0;
    const column = columns.get(columnDepth) || [];
    column.push(name);
    columns.set(columnDepth, column);
  }

  const rowOrder = new Map();
  for (const [columnDepth, column] of [...columns.entries()].sort((a, b) => a[0] - b[0])) {
    column.sort((left, right) => {
      if (left === "*") return -1;
      if (right === "*") return 1;
      if (left === machine.initial) return -1;
      if (right === machine.initial) return 1;

      const barycenter = (name) => {
        const incoming = edges
          .filter(
            (edge) =>
              edge.target === name &&
              (depth.get(edge.source) || 0) < columnDepth &&
              rowOrder.has(edge.source),
          )
          .map((edge) => rowOrder.get(edge.source));
        return incoming.length > 0
          ? incoming.reduce((total, value) => total + value, 0) / incoming.length
          : Number.POSITIVE_INFINITY;
      };
      return barycenter(left) - barycenter(right) || left.localeCompare(right);
    });
    column.forEach((name, row) => rowOrder.set(name, row));
  }

  const routes = connectionRoutes(edges, depth, config.portGap);
  const maxDepth = Math.max(0, ...columns.keys(), ...depth.values());
  const heights = new Map(names.map(name => [name, config.nodeHeight]));
  routes.forEach((route, index) => {
    route.labelWidth = Math.min(config.labelWidth, Math.max(60, edges[index].transition.event.length * 7 + 18));
    for (const endpoint of ["source", "target"]) {
      const name = edges[index][endpoint];
      if (heights.has(name)) {
        heights.set(name, Math.max(heights.get(name), 2 * Math.abs(route[endpoint + "Offset"]) + 32));
      }
    }
  });
  const topRoutes = routes.filter(route => route.band === "top");
  const bottomRoutes = routes.filter(route => route.band === "bottom");
  const topReserve = topRoutes.length ? 24 + topRoutes.length * config.routeGap : 0;
  const bottomReserve = bottomRoutes.length ? 24 + bottomRoutes.length * config.routeGap : 0;

  // Allocate unique vertical tracks in each inter-column gap. The center of
  // every gap is reserved for a full-width event label and horizontal route.
  const gaps = new Map();
  for (let depth = -1; depth <= maxDepth; depth++) {
    gaps.set(depth, { left: [], right: [], local: [], labelWidth: 0 });
  }
  routes.forEach((route, index) => {
    for (const endpoint of ["source", "target"]) {
      gaps.get(route[endpoint + "Gap"])[route[endpoint + "Bank"]].push({ route, endpoint, index });
      const gap = gaps.get(route[endpoint + "Gap"]);
      gap.labelWidth = Math.max(gap.labelWidth, route.labelWidth);
    }
    if (route.band === "local") gaps.get(route.sourceGap).local.push({ route, index });
  });
  let x = 0;
  const columnX = new Map();
  for (const [gapIndex, gap] of gaps) {
    const trackCount = gap.left.length + gap.right.length;
    const outer = gapIndex === -1 || gapIndex === maxDepth;
    const defaultWidth = outer ? config.paddingX : config.columnWidth - config.nodeWidth;
    const width = trackCount ? Math.max(defaultWidth, gap.labelWidth + 24 + trackCount * config.laneGap) : defaultWidth;
    gap.x = x;
    gap.width = width;
    gap.center = x + (width + (gap.left.length - gap.right.length) * config.laneGap) / 2;
    for (const bank of ["left", "right"]) {
      gap[bank].forEach(({ route, endpoint }, index) => {
        route[endpoint + "X"] = bank === "left"
          ? x + 12 + index * config.laneGap
          : x + width - 12 - index * config.laneGap;
      });
    }
    x += width;
    if (gapIndex < maxDepth) {
      columnX.set(gapIndex + 1, x);
      x += config.nodeWidth;
    }
  }

  const rowGap = config.rowHeight - config.nodeHeight;
  const columnHeight = column => column.reduce((sum, name) => sum + heights.get(name), 0) + (column.length - 1) * rowGap;
  const stateBandHeight = Math.max(180, ...Array.from(columns.values(), columnHeight));
  const states = [];
  for (const [columnDepth, column] of [...columns.entries()].sort((a, b) => a[0] - b[0])) {
    let y = topReserve + config.paddingY + Math.max(0, (stateBandHeight - columnHeight(column)) / 2);
    for (const name of column) {
      const height = heights.get(name);
      states.push({
        name, colorIndex: colorIndexByName.get(name), depth: columnDepth,
        initial: name === machine.initial, wildcard: name === "*",
        range: stateByName.get(name)?.range,
        incoming: edges.filter(edge => edge.target === name).length,
        outgoing: edges.filter(edge => edge.source === name).length,
        x: columnX.get(columnDepth), y, height,
      });
      y += height + rowGap;
    }
  }

  const positions = new Map(states.map(state => [state.name, state]));
  // Ports on opposing cards may align horizontally. Give each unrelated
  // endpoint in a gap a separate Y, including routes which cross the gap.
  for (const gap of gaps.values()) {
    const occupied = [];
    for (const { route, endpoint, index } of [...gap.left, ...gap.right]) {
      const state = positions.get(edges[index][endpoint]);
      if (!state) continue;
      const center = state.y + state.height / 2;
      let offset = route[endpoint + "Offset"];
      while (occupied.some(port => port.index !== index && Math.abs(port.y - center - offset) < 4)) offset += 4;
      route[endpoint + "Offset"] = offset;
      route[endpoint + "Y"] = center + offset;
      occupied.push({ y: center + offset, index });
    }
  }

  let bottom = topReserve + config.paddingY + stateBandHeight;
  for (const gap of gaps.values()) {
    const local = gap.local.filter(({ route }) => Number.isFinite(route.sourceY) && Number.isFinite(route.targetY));
    const ideal = route => (route.sourceY + route.targetY) / 2;
    local.sort((a, b) => ideal(a.route) - ideal(b.route) || a.index - b.index);
    let previous = -Infinity;
    const endpoints = [...gap.left, ...gap.right];
    for (const { route, index } of local) {
      let y = Math.max(ideal(route), previous + config.routeGap);
      // Far-bank stubs cross the label strip. Keep them out of the full
      // label height as well as keeping unrelated horizontal paths separate.
      while (endpoints.some(port => {
        if (port.index === index) return false;
        const bank = port.route[port.endpoint + "Bank"];
        const side = port.route[port.endpoint + "Side"];
        return Math.abs(port.route[port.endpoint + "Y"] - y) < (bank === side ? 16 : 4);
      })) y += 4;
      route.labelY = y;
      route.labelX = gap.center;
      previous = y;
      bottom = Math.max(bottom, y + config.routeGap);
    }
  }

  const labelCenter = route => {
    const low = Math.min(route.sourceX, route.targetX);
    const high = Math.max(route.sourceX, route.targetX);
    const middle = (low + high) / 2;
    const candidates = [...gaps.values()].filter(gap => gap.labelWidth >= route.labelWidth &&
      gap.center >= low + route.labelWidth / 2 && gap.center <= high - route.labelWidth / 2);
    return candidates.sort((a, b) => Math.abs(a.center - middle) - Math.abs(b.center - middle))[0]?.center ?? middle;
  };
  topRoutes.forEach((route, lane) => {
    route.labelY = 24 + lane * config.routeGap;
    route.labelX = labelCenter(route);
  });
  bottomRoutes.forEach((route, lane) => {
    route.labelY = bottom + config.paddingY + lane * config.routeGap;
    route.labelX = labelCenter(route);
  });
  return {
    bottomReserve, topReserve, maxDepth, routes, states,
    width: Math.max(700, x),
    height: bottom + config.paddingY + bottomReserve,
  };
}

function orthogonalPath(points, radius = 10) {
  if (points.length < 2) return "";
  let path = "M " + points[0].x + " " + points[0].y;

  for (let index = 1; index < points.length - 1; index += 1) {
    const previous = points[index - 1];
    const corner = points[index];
    const next = points[index + 1];
    const incoming = Math.hypot(corner.x - previous.x, corner.y - previous.y);
    const outgoing = Math.hypot(next.x - corner.x, next.y - corner.y);
    const bend = Math.min(radius, incoming / 2, outgoing / 2);
    const before = {
      x: corner.x - Math.sign(corner.x - previous.x) * bend,
      y: corner.y - Math.sign(corner.y - previous.y) * bend,
    };
    const after = {
      x: corner.x + Math.sign(next.x - corner.x) * bend,
      y: corner.y + Math.sign(next.y - corner.y) * bend,
    };
    path += " L " + before.x + " " + before.y;
    if (bend > 0) path += " Q " + corner.x + " " + corner.y + " " + after.x + " " + after.y;
  }

  const last = points.at(-1);
  return path + " L " + last.x + " " + last.y;
}

function connectionGeometry(edge, route, source, target) {
  const start = { x: route.sourceSide === "left" ? source.left : source.right,
    y: source.centerY + route.sourceOffset };
  const end = { x: route.targetSide === "left" ? target.left : target.right,
    y: target.centerY + route.targetOffset };
  const points = [
    start,
    { x: route.sourceX, y: start.y },
    { x: route.sourceX, y: route.labelY },
    { x: route.targetX, y: route.labelY },
    { x: route.targetX, y: end.y },
    end,
  ];
  return { labelX: route.labelX, labelY: route.labelY, pathData: orthogonalPath(points), points };
}

  return { statePastelHue, connectionRoutes, stateLayout, orthogonalPath, connectionGeometry };
}
const { statePastelHue, connectionRoutes, stateLayout, orthogonalPath, connectionGeometry } = graphHelpers();

function stateMachinePreviewLoadingHtml(webview, source) {
  return previewDocument(
    webview,
    `<main class="message-state"><div class="spinner" aria-hidden="true"></div><strong>Reading state machines…</strong><span>${escapeHtml(source)}</span></main>`,
    "",
  );
}

function stateMachinePreviewErrorHtml(webview, source, message) {
  return previewDocument(
    webview,
    `<main class="message-state error"><strong>State-machine preview unavailable</strong><span>${escapeHtml(message)}</span><small>${escapeHtml(source)}</small><button id="reload" type="button">Reload</button></main>`,
    `document.getElementById("reload").addEventListener("click", () => vscode.postMessage({ command: "reload" }));`,
  );
}

function stateMachinePreviewHtml(webview, viewModel, assets) {
  const data = jsonForHtml(viewModel);
  const body = `
    <header class="toolbar">
      <div class="title-block">
        <h1>State Machine</h1>
        <span class="source">${escapeHtml(viewModel.sourceLabel)}</span>
      </div>
      <div class="toolbar-actions">
        <label class="machine-picker">
          <span>Machine</span>
          <select id="machine-picker"></select>
        </label>
        <span id="summary" class="summary"></span>
        <button id="reload" class="icon-button" type="button" title="Reload graph" aria-label="Reload graph">&#8635;</button>
      </div>
    </header>
    <main class="workspace">
      <section class="graph-panel" aria-label="State transition graph">
        <div class="graph-legend">
          <span><i class="legend-dot initial"></i>Initial state</span>
          <span><i class="legend-line"></i>Event · source color</span>
          <span><i class="legend-dot wildcard"></i>Any state</span>
          <span id="runtime-status" class="runtime-status" role="status" aria-live="polite" hidden></span>
          <div class="graph-zoom" role="group" aria-label="Graph zoom">
            <button id="zoom-out" type="button" aria-label="Zoom out">−</button>
            <output id="zoom-level" aria-live="polite">100%</output>
            <button id="zoom-in" type="button" aria-label="Zoom in">+</button>
            <button id="zoom-fit" type="button" aria-label="Fit graph to view">Fit</button>
          </div>
        </div>
        <div id="graph-scroll" class="graph-scroll" tabindex="0" role="region" aria-label="State transition graph; drag to pan, pinch or Control and wheel to zoom, plus and minus keys to zoom">
          <div id="graph" class="graph"></div>
        </div>
      </section>
      <aside id="inspector" class="inspector" aria-live="polite"></aside>
    </main>`;

  const script = `
    const preview = ${data};
    const picker = document.getElementById("machine-picker");
    const summary = document.getElementById("summary");
    const graph = document.getElementById("graph");
    const inspector = document.getElementById("inspector");
    const runtimeStatus = document.getElementById("runtime-status");
    let liveRuntime = preview.runtime;
    const restoreGraphState = (${restoreGraphState.toString()});
    const restored = restoreGraphState(preview, vscode.getState());
    let machineIndex = restored.machineIndex;
    let selection = restored.selection;
    let graphNodes = [];
    let positionedNodes = new Map();
    let renderedEdges = [];
    let renderedLayout;
    const savedCamera = vscode.getState()?.camera;
    const initialCamera = vscode.getState()?.source === preview.source &&
      vscode.getState()?.machine === preview.machines[machineIndex]?.name &&
      Number.isFinite(savedCamera?.x) && Number.isFinite(savedCamera?.y)
      ? { x: savedCamera.x, y: savedCamera.y, zoom: restored.scale }
      : { x: -restored.left, y: -restored.top, zoom: restored.scale };
    const viewport = window.tuaMountPreviewGraph(graph, {
      viewport: initialCamera,
      onViewportChange: camera => {
        document.getElementById("zoom-level").textContent = Math.round(camera.zoom * 100) + "%";
      },
      onViewportEnd: saveState,
    });
    document.getElementById("zoom-level").textContent = Math.round(restored.scale * 100) + "%";
    document.getElementById("zoom-in").addEventListener("click", () => viewport.zoom(viewport.scale() * 1.2));
    document.getElementById("zoom-out").addEventListener("click", () => viewport.zoom(viewport.scale() / 1.2));
    document.getElementById("zoom-fit").addEventListener("click", () => viewport.fit());

    const graphLayoutConfig = ${jsonForHtml(GRAPH_LAYOUT)};
    const { statePastelHue, connectionRoutes, stateLayout, orthogonalPath, connectionGeometry } = (${graphHelpers.toString()})();

    for (const [index, machine] of preview.machines.entries()) {
      const option = document.createElement("option");
      option.value = String(index);
      option.textContent = machine.name;
      picker.append(option);
    }
    picker.hidden = preview.machines.length < 2;
    picker.parentElement.hidden = preview.machines.length < 2;
    picker.addEventListener("change", () => {
      machineIndex = Number(picker.value) || 0;
      selection = { kind: "machine" };
      viewport.resetPosition();
      render();
      saveState();
    });
    document.getElementById("reload").addEventListener("click", () => {
      vscode.postMessage({ command: "reload" });
    });
    window.addEventListener("message", (event) => {
      if (event.data?.command !== "tua/liveStateMachine") return;
      liveRuntime = event.data.runtime;
      updateLiveState();
    });
    setInterval(updateLiveState, 1000);

    window.addEventListener("beforeunload", saveState);
    render();

    function saveState() {
      const machine = currentMachine();
      const transition = selection.kind === "transition"
        ? machine.transitions.find(item => item.id === selection.id) : undefined;
      vscode.setState({
        source: preview.source, machine: machine.name,
        selection: transition ? { ...selection, event: transition.event, to: transition.to } : selection,
        left: Math.max(0, -viewport.camera().x), top: Math.max(0, -viewport.camera().y), scale: viewport.scale(), camera: viewport.camera(),
      });
    }

    function select(next) {
      const fromInspector = inspector.contains(document.activeElement);
      selection = next;
      const selectedRoute = next.kind === "transition" && renderedEdges.find(edge =>
        edge.transition.id === next.id && edge.source === next.source);
      for (const [name, entry] of positionedNodes) {
        const selected = selection.kind === "state" && selection.name === name;
        entry.element.classList.toggle("selected", selected);
        entry.element.setAttribute("aria-pressed", String(selected));
        entry.element.classList.toggle("route-endpoint", Boolean(selectedRoute &&
          (selectedRoute.source === name || selectedRoute.target === name)));
      }
      drawConnections();
      renderInspector(currentMachine());
      if (fromInspector) inspector.querySelector(".source-button, .source-link")?.focus();
      saveState();
    }

    function currentMachine() {
      return preview.machines[machineIndex];
    }

    function render() {
      const machine = currentMachine();
      picker.value = String(machineIndex);
      summary.textContent = machine.states.length + " states / " +
        machine.transitions.length + " transitions";
      renderGraph(machine);
      updateLiveState();
      renderInspector(machine);
      drawConnections();
    }

    function renderGraph(machine) {
      graphNodes = [];
      positionedNodes = new Map();
      renderedEdges = expandedEdges(machine);

      const layout = stateLayout(machine, renderedEdges, graphLayoutConfig);
      renderedLayout = layout;
      const selectedRoute = selection.kind === "transition" && renderedEdges.find(edge =>
        edge.transition.id === selection.id && edge.source === selection.source);

      for (const state of layout.states) {
        const button = document.createElement("button");
        const selected = selection.kind === "state" && selection.name === state.name;
        button.type = "button";
        button.className = "state-node" +
          (state.initial ? " initial" : "") +
          (state.wildcard ? " wildcard" : "") +
          (selectedRoute && (selectedRoute.source === state.name || selectedRoute.target === state.name) ? " route-endpoint" : "") +
          (selected ? " selected" : "");
        if (!state.wildcard) {
          const hue = statePastelHue(state.colorIndex) + "deg";
          const name = "--state-wire-" + state.colorIndex;
          button.style.setProperty("--state-hue", hue);
          graph.style.setProperty(name, "color-mix(in srgb, hsl(" + hue + " 68% 54%) 78%, var(--text))");
          graph.style.setProperty(name + "-dim", "color-mix(in srgb, var(" + name + ") 35%, var(--canvas))");
        }
        button.dataset.state = state.name;
        button.setAttribute("aria-pressed", String(selected));
        button.title = state.wildcard ? "Wildcard transition source" : "State " + state.name;

        const name = document.createElement("span");
        name.className = "state-name";
        name.textContent = state.wildcard ? "Any state" : state.name;
        button.append(name);

        const meta = document.createElement("span");
        meta.className = "state-meta";
        meta.textContent = state.initial ? "initial" : state.wildcard ? "*" : state.incoming +
          " in / " + state.outgoing + " out";
        button.append(meta);

        button.addEventListener("click", () => {
          select({ kind: "state", name: state.name });
        });
        if (!state.wildcard) {
          button.addEventListener("dblclick", () => openLocation(state.range));
        }

        positionedNodes.set(state.name, { element: button, state });
        graphNodes.push({ id: state.name, type: "card", position: { x: state.x, y: state.y }, width: graphLayoutConfig.nodeWidth, height: state.height, data: { element: button } });
      }
    }

    function updateLiveState() {
      runtimeStatus.hidden = !liveRuntime;
      if (!liveRuntime) return;
      const state = liveRuntime.state;
      const age = Number.isFinite(liveRuntime.receivedAt)
        ? Math.max(0, Math.floor((Date.now() - liveRuntime.receivedAt) / 1000)) + "s ago"
        : "awaiting a sample";
      const status = liveRuntime.status === "connected" ? "Live sample" :
        liveRuntime.status === "ended" ? "Ended sample" : "Inspector " + liveRuntime.status;
      const inDiagram = state && currentMachine().states.some(candidate => candidate.name === state);
      runtimeStatus.textContent = status + " · " + (liveRuntime.sessionTitle || "selected instance") +
        (state ? " · " + state + (inDiagram ? "" : " (not in diagram)") : "") + " · " + age;
      for (const [name, entry] of positionedNodes) {
        const current = Boolean(state && name === state);
        entry.element.classList.toggle("live-current", current);
        if (current) entry.element.setAttribute("aria-current", "true");
        else entry.element.removeAttribute("aria-current");
        entry.element.title = current ? "Current inspected state " + name + " · sampled " + age :
          entry.state.wildcard ? "Wildcard transition source" : "State " + name;
      }
    }

    function expandedEdges(machine) {
      const edges = [];
      for (const transition of machine.transitions) {
        for (const source of transition.from) {
          edges.push({ source, target: transition.to, transition });
        }
        if (transition.wildcardFrom) {
          edges.push({ source: "*", target: transition.to, transition, wildcard: true });
        }
      }
      return edges;
    }

    function drawConnections() {
      const graphEdges = [];
      const rectangle = state => ({
        left: state.x, top: state.y,
        right: state.x + graphLayoutConfig.nodeWidth, bottom: state.y + state.height,
        centerX: state.x + graphLayoutConfig.nodeWidth / 2,
        centerY: state.y + state.height / 2,
      });
      for (const [edgeIndex, edge] of renderedEdges.entries()) {
        const source = positionedNodes.get(edge.source);
        const target = positionedNodes.get(edge.target);
        if (!source || !target) continue;
        const route = renderedLayout.routes[edgeIndex];
        const selected = selection.kind === "transition" &&
          selection.id === edge.transition.id && selection.source === edge.source;
        const related = selection.kind === "state" &&
          (selection.name === edge.source || selection.name === edge.target);
        const dimmed = selection.kind !== "machine" && !selected && !related;
        const colorName = source.state.wildcard ? "--state-wire-neutral" : "--state-wire-" + source.state.colorIndex;
        const color = "var(" + colorName + ")";
        const markerColor = "var(" + colorName + (dimmed ? "-dim" : "") + ")";
        const classes = (selected ? " selected" : "") + (related ? " related" : "") + (dimmed ? " dimmed" : "");
        const geometry = connectionGeometry(
          edge, route, rectangle(source.state), rectangle(target.state), renderedLayout,
          { height: renderedLayout.height, width: renderedLayout.width }, graphLayoutConfig,
        );
        graphEdges.push({
          id: JSON.stringify([edge.transition.id, edge.source, edgeIndex]),
          type: "preview", source: edge.source, target: edge.target,
          markerEnd: { ...viewport.arrow, color: markerColor },
          data: {
            path: geometry.pathData,
            className: "connection" + (edge.wildcard ? " wildcard" : "") + classes,
            style: { "--route-color": color, "--route-label-width": route.labelWidth + "px" },
            title: edge.transition.event + ": " + edge.source + " to " + edge.target,
            label: {
              className: "edge-label" + classes,
              text: edge.transition.event, title: edge.source + " → " + edge.target,
              x: geometry.labelX, y: geometry.labelY, selected,
            },
            onClick: () => select({ kind: "transition", id: edge.transition.id, source: edge.source }),
            onDoubleClick: () => openLocation(edge.transition.selectionRange),
          },
        });
      }
      viewport.update(graphNodes, graphEdges, { x: 0, y: 0, width: renderedLayout.width, height: renderedLayout.height });
    }

    function renderInspector(machine) {
      inspector.replaceChildren();
      const header = element("header", "inspector-header");
      const title = element("button", "source-link");
      title.type = "button";
      title.textContent = machine.name;
      title.title = "Open state-machine declaration";
      title.addEventListener("click", () => openLocation(machine.selectionRange));
      header.append(title, text(machine.initial + " is initial", "inspector-subtitle"));
      inspector.append(header);

      const content = element("div", "inspector-content");
      if (selection.kind === "state") {
        renderStateInspector(content, machine, selection.name);
      } else if (selection.kind === "transition") {
        renderTransitionInspector(content, machine, selection);
      } else {
        renderMachineInspector(content, machine);
      }
      inspector.append(content);
    }

    function renderMachineInspector(root, machine) {
      root.append(sectionLabel("Event routes"));
      root.append(transitionList(expandedEdges(machine), "No transition routes are declared."));
      root.append(sectionLabel("States"));
      const list = element("div", "item-list");
      for (const state of machine.states) {
        const button = element("button", "list-item");
        button.type = "button";
        button.append(text(state.name, "item-name"));
        if (state.initial) button.append(text("initial", "tag"));
        button.addEventListener("click", () => {
          select({ kind: "state", name: state.name });
        });
        list.append(button);
      }
      root.append(list);
    }

    function renderStateInspector(root, machine, name) {
      const state = machine.states.find(candidate => candidate.name === name);
      if (!state) return renderMachineInspector(root, machine);
      const incoming = expandedEdges(machine).filter(edge => edge.target === name);
      const outgoing = expandedEdges(machine).filter(edge => edge.source === name);
      root.append(sectionLabel(state.initial ? "Initial state" : "State"));
      root.append(text(name, "selection-title"));
      root.append(metricRow([
        [incoming.length, "incoming"],
        [outgoing.length, "outgoing"],
      ]));
      root.append(sourceButton("Open state source", state.range));
      root.append(sectionLabel("Outgoing events"));
      root.append(transitionList(outgoing, "No events leave this state."));
      root.append(sectionLabel("Incoming events"));
      root.append(transitionList(incoming, "No events enter this state."));
    }

    function renderTransitionInspector(root, machine, selected) {
      const edge = expandedEdges(machine).find(candidate =>
        candidate.transition.id === selected.id && candidate.source === selected.source
      );
      if (!edge) return renderMachineInspector(root, machine);
      root.append(sectionLabel("Transition event"));
      root.append(text(edge.transition.event, "selection-title"));
      const route = element("div", "route");
      route.append(text(edge.source === "*" ? "Any state" : edge.source, "route-state"));
      route.append(text("→", "route-arrow"));
      route.append(text(edge.target, "route-state"));
      root.append(route);
      if (edge.wildcard) {
        root.append(text("Fires from any state without a more specific route.", "note"));
      }
      root.append(sourceButton("Open event source", edge.transition.selectionRange));
    }

    function transitionList(edges, emptyMessage) {
      const list = element("div", "item-list");
      if (edges.length === 0) {
        list.append(text(emptyMessage, "empty"));
        return list;
      }
      for (const edge of edges) {
        const button = element("button", "list-item transition-item");
        button.type = "button";
        button.append(text(edge.transition.event, "item-name"));
        button.append(text(edge.source + " → " + edge.target, "item-meta"));
        button.addEventListener("click", () => {
          select({ kind: "transition", id: edge.transition.id, source: edge.source });
        });
        list.append(button);
      }
      return list;
    }

    function sourceButton(label, range) {
      const button = element("button", "source-button");
      button.type = "button";
      button.textContent = label;
      button.addEventListener("click", () => openLocation(range));
      return button;
    }

    function metricRow(entries) {
      const row = element("div", "metrics");
      for (const [value, label] of entries) {
        const metric = element("div", "metric");
        metric.append(text(String(value), "metric-value"), text(label, "metric-label"));
        row.append(metric);
      }
      return row;
    }

    function sectionLabel(value) {
      return text(value, "section-label");
    }

    function openLocation(range) {
      if (!range) return;
      vscode.postMessage({
        command: "openLocation",
        uri: preview.source,
        range,
      });
    }

    function element(tag, className) {
      const node = document.createElement(tag);
      node.className = className;
      return node;
    }

    function text(value, className) {
      const node = element("span", className);
      node.textContent = value;
      return node;
    }

  `;

  return previewDocument(webview, body, script, assets);
}

function previewDocument(webview, body, script, assets) {
  return webviewDocument(webview, {
    title: "Tua State Machine Preview",
    body,
    styles: STYLES,
    script, assets,
  });
}

const STYLES = `
  :root {
    color-scheme: light dark;
    --canvas: var(--vscode-editor-background);
    --surface: var(--vscode-sideBar-background, var(--vscode-editor-background));
    --raised: var(--vscode-editorWidget-background, var(--vscode-sideBar-background));
    --border: color-mix(in srgb, var(--vscode-panel-border) 82%, transparent);
    --text: var(--vscode-foreground);
    --muted: var(--vscode-descriptionForeground);
    --accent: var(--vscode-focusBorder, var(--vscode-button-background));
    --accent-soft: color-mix(in srgb, var(--accent) 16%, transparent);
    --input: var(--vscode-input-background);
    --input-border: var(--vscode-input-border, var(--border));
    --button: var(--vscode-button-secondaryBackground, var(--vscode-button-background));
    --button-text: var(--vscode-button-secondaryForeground, var(--vscode-button-foreground));
    --button-hover: var(--vscode-button-secondaryHoverBackground, var(--vscode-button-hoverBackground));
    --danger: var(--vscode-errorForeground);
    --node-width: 158px;
    --node-height: 68px;
    font: 13px/1.45 var(--vscode-font-family);
  }

  * { box-sizing: border-box; }

  body {
    margin: 0;
    height: 100vh;
    display: flex;
    flex-direction: column;
    color: var(--text);
    background: var(--canvas);
    -webkit-font-smoothing: antialiased;
  }

  button, select { font: inherit; }
  button:focus-visible, select:focus-visible {
    outline: 1px solid var(--accent);
    outline-offset: 2px;
  }

  .toolbar {
    flex: none;
    min-height: 58px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 10px 16px;
    border-bottom: 1px solid var(--border);
    background: var(--canvas);
  }

  .title-block { min-width: 0; }
  h1 { margin: 0; font-size: 16px; line-height: 1.2; font-weight: 600; }
  .source {
    display: block;
    max-width: 70ch;
    margin-top: 2px;
    color: var(--muted);
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .toolbar-actions {
    display: flex;
    align-items: end;
    justify-content: end;
    gap: 10px;
  }

  .machine-picker {
    display: grid;
    gap: 2px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 500;
  }

  select {
    min-width: 150px;
    height: 28px;
    padding: 2px 26px 2px 8px;
    color: var(--text);
    background: var(--input);
    border: 1px solid var(--input-border);
    border-radius: 4px;
  }

  .summary {
    min-height: 28px;
    display: inline-flex;
    align-items: center;
    color: var(--muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .icon-button {
    width: 32px;
    height: 32px;
    padding: 0;
    color: var(--button-text);
    background: var(--button);
    border: 0;
    border-radius: 4px;
    cursor: pointer;
  }
  .icon-button:hover { background: var(--button-hover); }
  .icon-button:active { transform: scale(.97); }

  .workspace {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 290px;
    grid-template-rows: minmax(0, 1fr);
  }

  .graph-panel { min-width: 0; min-height: 0; display: grid; grid-template-rows: auto minmax(0, 1fr); }
  .graph-legend {
    min-height: 38px;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 16px;
    padding: 6px 16px;
    color: var(--muted);
    border-bottom: 1px solid var(--border);
    font-size: 11px;
    min-width: 0;
  }
  .graph-legend span { display: inline-flex; align-items: center; gap: 6px; }
  .graph-legend .runtime-status[hidden] { display: none; }
  .runtime-status { color: var(--vscode-debugIcon-startForeground, var(--accent)); font-variant-numeric: tabular-nums; }
  .graph-zoom { margin-left: auto; display: flex; align-items: center; gap: 4px; }
  .graph-zoom button { min-width: 28px; height: 26px; color: var(--text); background: var(--surface); border: 1px solid var(--border); border-radius: 4px; cursor: pointer; }
  .graph-zoom button:focus-visible, .graph-scroll:focus-visible { outline: 2px solid var(--vscode-focusBorder); outline-offset: -2px; }
  .graph-zoom output { min-width: 42px; text-align: center; font-variant-numeric: tabular-nums; }
  .legend-dot {
    width: 9px;
    height: 9px;
    border: 1px solid var(--border);
    border-radius: 50%;
    background: var(--surface);
  }
  .legend-dot.initial { border-color: var(--accent); background: var(--accent-soft); }
  .legend-dot.wildcard { border-style: dashed; }
  .legend-line { width: 18px; height: 1px; background: var(--muted); }

  .graph-scroll {
    min-height: 0;
    overflow: hidden;
    background: var(--canvas);
    touch-action: none;
    cursor: grab;
  }
  .graph {
    position: relative; width: 100%; height: 100%;
    --state-wire-neutral: var(--muted);
    --state-wire-neutral-dim: color-mix(in srgb, var(--muted) 35%, var(--canvas));
  }
  .connection {
    fill: none;
    stroke: var(--route-color, var(--muted));
    stroke-width: 1.8;
    vector-effect: non-scaling-stroke;
  }
  .connection.wildcard { stroke-dasharray: 5 4; }
  .connection-hit { fill: none; stroke: transparent; stroke-width: 12; vector-effect: non-scaling-stroke; pointer-events: stroke; cursor: pointer; }
  .connection.dimmed { opacity: .35; }
  .connection.related, .connection.selected, .connection.hovered { opacity: 1; stroke-width: 3; }
  .state-node {
    --state-pastel: hsl(var(--state-hue, 210deg) 72% 82%);
    --state-wire: color-mix(in srgb, hsl(var(--state-hue, 210deg) 68% 54%) 78%, var(--text));
    position: static;
    width: var(--node-width);
    min-height: var(--node-height);
    display: grid;
    align-content: center;
    gap: 3px;
    padding: 10px 12px;
    color: var(--text);
    text-align: left;
    background: color-mix(in srgb, var(--state-pastel) 24%, var(--surface));
    border: 1px solid color-mix(in srgb, var(--state-wire) 52%, var(--border));
    box-shadow: inset 3px 0 0 var(--state-wire);
    border-radius: 6px;
    cursor: pointer;
  }
  .state-node:hover { border-color: color-mix(in srgb, var(--accent) 55%, var(--border)); }
  .state-node.initial {
    border-color: var(--state-wire);
  }
  .state-node.wildcard {
    color: var(--muted);
    background: var(--surface);
    border-color: var(--border);
    border-style: dashed;
    box-shadow: none;
  }
  .state-node.selected {
    outline: 1px solid var(--accent);
    outline-offset: 1px;
  }
  .state-node.route-endpoint { border-color: var(--accent); outline: 1px dashed var(--accent); }
  .state-node.live-current { outline: 3px solid var(--vscode-debugIcon-startForeground, var(--vscode-focusBorder)); outline-offset: 3px; }
  .state-name {
    font-size: 14px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .state-meta { color: var(--muted); font-size: 11px; font-variant-numeric: tabular-nums; }

  .edge-label {
    position: absolute;
    z-index: 2;
    min-height: 24px;
    max-width: var(--route-label-width, 150px);
    transform: translate(-50%, -50%);
    padding: 2px 7px;
    color: var(--text);
    background: var(--raised);
    border: 1px solid var(--route-color, var(--border));
    border-radius: 999px;
    font-size: 11px;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
  .edge-label.dimmed { border-color: var(--border); color: var(--muted); }
  .edge-label:hover, .edge-label:focus-visible, .edge-label.selected, .edge-label.related {
    color: var(--text);
    border-color: var(--route-color, var(--accent));
  }
  .edge-label.selected { outline: 2px solid var(--accent); outline-offset: 1px; background: var(--accent-soft); }

  .inspector {
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
    border-left: 1px solid var(--border);
    background: var(--surface);
  }
  .inspector-header {
    display: grid;
    gap: 3px;
    padding: 14px 16px;
    border-bottom: 1px solid var(--border);
  }
  .source-link {
    width: fit-content;
    max-width: 100%;
    padding: 0;
    color: var(--text);
    background: transparent;
    border: 0;
    font-size: 15px;
    font-weight: 600;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    cursor: pointer;
  }
  .source-link:hover { color: var(--accent); }
  .inspector-subtitle, .note, .empty { color: var(--muted); font-size: 12px; }
  .inspector-content { display: grid; gap: 12px; padding: 16px; }
  .section-label {
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: .05em;
    text-transform: uppercase;
  }
  .selection-title { font-size: 20px; line-height: 1.2; font-weight: 600; }
  .metrics { display: grid; grid-template-columns: repeat(auto-fit, minmax(64px, 1fr)); gap: 8px; }
  .metric {
    display: grid;
    gap: 2px;
    padding: 8px;
    border: 1px solid var(--border);
    border-radius: 5px;
  }
  .metric-value { font-size: 18px; font-weight: 600; font-variant-numeric: tabular-nums; }
  .metric-label { color: var(--muted); font-size: 11px; }
  .item-list { display: grid; gap: 4px; }
  .list-item {
    min-height: 34px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 8px;
    color: var(--text);
    text-align: left;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 4px;
    cursor: pointer;
  }
  .list-item:hover { background: var(--raised); border-color: var(--border); }
  .item-name { min-width: 0; font-weight: 500; overflow: hidden; text-overflow: ellipsis; }
  .item-meta { color: var(--muted); font-size: 11px; }
  .tag {
    padding: 1px 6px;
    color: var(--accent);
    background: var(--accent-soft);
    border-radius: 999px;
    font-size: 10px;
  }
  .route {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    gap: 8px;
    align-items: center;
  }
  .route-state {
    padding: 7px 8px;
    text-align: center;
    background: var(--raised);
    border: 1px solid var(--border);
    border-radius: 4px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .route-arrow { color: var(--muted); }
  .source-button {
    min-height: 32px;
    padding: 5px 10px;
    color: var(--button-text);
    background: var(--button);
    border: 0;
    border-radius: 4px;
    cursor: pointer;
  }
  .source-button:hover { background: var(--button-hover); }
  .source-button:active { transform: scale(.98); }

  .message-state {
    min-height: 100vh;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 8px;
    padding: 24px;
    color: var(--muted);
    text-align: center;
  }
  .message-state strong { color: var(--text); font-size: 15px; }
  .message-state.error strong { color: var(--danger); }
  .message-state button {
    min-height: 32px;
    margin-top: 6px;
    padding: 5px 12px;
    color: var(--button-text);
    background: var(--button);
    border: 0;
    border-radius: 4px;
    cursor: pointer;
  }
  .spinner {
    width: 20px;
    height: 20px;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin .8s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }

  @media (max-width: 760px) {
    body { height: auto; min-height: 100vh; }
    .toolbar { align-items: start; }
    .toolbar-actions { flex-wrap: wrap; }
    .workspace { flex: none; grid-template-columns: 1fr; grid-template-rows: auto auto; }
    .inspector { overflow-y: visible; border-left: 0; border-top: 1px solid var(--border); }
    .graph-scroll, .graph { min-height: 360px; }
  }

  @media (prefers-color-scheme: dark) {
    .state-node {
      background: color-mix(in srgb, var(--state-pastel) 15%, var(--surface));
    }
  }

  body.vscode-high-contrast .state-node,
  body.vscode-high-contrast-light .state-node {
    color: var(--text);
    background: var(--canvas);
    border-color: var(--vscode-contrastBorder, var(--text));
  }
  body.vscode-high-contrast button[aria-pressed="true"],
  body.vscode-high-contrast-light button[aria-pressed="true"] {
    outline: 2px solid var(--vscode-focusBorder);
  }

  @media (prefers-reduced-motion: reduce) {
    .spinner { animation: none; }
  }
`;

module.exports = {
  GRAPH_LAYOUT,
  connectionGeometry,
  connectionRoutes,
  orthogonalPath,
  statePastelHue,
  stateLayout,
  stateMachinePreviewErrorHtml,
  stateMachinePreviewHtml,
  stateMachinePreviewLoadingHtml,
};
