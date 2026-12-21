import { dockRoutes } from "./reroutes";
import { FoldedWire, RoutedWire } from "./routed-wire.jsx";
import { StageRegions, StageWire } from "./stage-regions.jsx";
import { Frames } from "./frames.jsx";
import React, { memo, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import {
  ReactFlow, Background, Handle, Position, MiniMap, applyNodeChanges, useConnection,
  BaseEdge, getBezierPath, getSmoothStepPath, getViewportForBounds, useReactFlow,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import "./graph.css";
import { rgb, checked, liveColor, liveNumber } from "./values";
import { beginScrub, scrubbable } from "./preview/scrub";
import { frameIds, isolateBranch, traceConnections } from "./trace";
import { cardType } from "./value-types";
import { uniformOutput } from "./shader-parameters";
import { width, portY } from "./projection";
import { CardTitle, DraftCard, CodeCard, socketProps, ResultName } from "./canvas-cards.jsx";

const palette = { Vector: "#60a5fa", Texture: "#38bdf8", Extern: "#24b7bc", Uniform: "#24b7bc", Subgraph: "#14b8a6", Input: "#3b82f6", Math: "#f97316", Function: "#a855f7", Macro: "#eab308", Output: "#ef4444", Source: "#71717a" };

function ValueField({ node, actions, version, owner = node, label }) {
  function commit(field) {
    const text = field.value.trim();
    field.value = node.label;
    if (text !== node.label) {
      try {
        actions.replace(node.id, node.recipe ? checked(text, node.recipe) : text, version);
        return true;
      } catch (error) { actions.report(error.message); }
    }
    return false;
  }
  const drags = scrubbable(node.label);
  const adjust = field => {
    actions.live.tune([node.id], field);
    actions.live.adjust(node.id, liveNumber(field.value, node.recipe));
  };
  return <input className="nodrag nopan nowheel scalar" aria-label={label || "Edit value on line " + (node.range.start.line + 1)}
    title={node.recipe ? (node.recipe.step ? "0 to 1, step 0.01 · " : "") + "Home resets to " + node.recipe.reset
      : (drags ? "Drag sideways or type. " : "") + "Enter or click away to apply. Escape cancels."}
    defaultValue={node.label} data-scrub={drags || undefined}
    onPointerDown={event => beginScrub(event, node.recipe)} onInput={event => adjust(event.currentTarget)}
    autoComplete="off" spellCheck={false}
    onFocus={event => {
      actions.select(owner, "inline");
      event.currentTarget.select();
      if (drags) actions.live.tune([node.id], event.currentTarget);
    }}
    onClick={event => event.stopPropagation()} onDoubleClick={event => event.stopPropagation()}
    onKeyDown={event => {
      event.stopPropagation();
      if (event.nativeEvent.isComposing) return;
      if (node.recipe && event.key === "Home") {
        event.preventDefault();
        event.currentTarget.value = node.recipe.reset;
        adjust(event.currentTarget);
      } else if (node.recipe?.step && ["ArrowUp", "ArrowDown"].includes(event.key)) {
        event.preventDefault();
        const { min, max, step } = node.recipe;
        const next = Number(event.currentTarget.value) + (event.key === "ArrowUp" ? step : -step);
        event.currentTarget.value = String(Number(Math.min(max, Math.max(min, next)).toFixed(8)));
        adjust(event.currentTarget);
      }
      if (event.key === "Escape" || event.key === "Enter") {
        event.preventDefault();
        if (event.key === "Escape") event.currentTarget.value = node.label;
        else actions.live.settle(commit(event.currentTarget));
        event.currentTarget.blur();
        event.currentTarget.closest(".node")?.focus({ preventScroll: true });
      }
    }}
    onBlur={event => actions.live.settle(commit(event.currentTarget))} />;
}

// Previews follow an open picker. Closing it commits once.
function ColorField({ node, actions, version }) {
  const field = useRef(null);
  useEffect(() => {
    const input = field.current;
    // React's onChange follows every pick; only the DOM event ends one.
    const commit = () => actions.live.settle(actions.color(node, input.value, version));
    input.addEventListener("change", commit);
    return () => input.removeEventListener("change", commit);
  }, [node, actions, version]);
  return <input ref={field} type="color" aria-label="Edit RGB" defaultValue={rgb(node.control.tokens)}
    onFocus={() => actions.live.tune(node.control.ids, field.current)}
    onInput={() => liveColor(actions.live, node.control, field.current)}
    onBlur={() => actions.live.settle(false)} />;
}

const ShaderNode = memo(function ShaderNode({ data, selected, isConnectable }) {
  const { node, category, title, ports, collapsed, index, actions, documentVersion } = data;
  const from = useConnection(connection => connection.fromNode?.id);
  const fromOutput = useConnection(connection => connection.fromHandle?.id);
  const boolean = node.kind === "bool_literal";
  const output = Boolean(isConnectable && (node.socket?.input || node.socket?.local != null || data.outputSource || data.coordinate
    || data.helperOwner != null && node.kind === "parameter_declaration" || uniformOutput(data.uniform) || node.macroType
    || ((node.numeric || boolean || data.builtin) && node.wire)));
  const type = cardType(data);
  const outputLabel = data.outputLabel || data.uniform?.type || data.output || data.builtin?.output || node.socket?.type || node.wire?.scalar || "Out";
  const line = node.range.start.line + 1;
  return <div className={"node" + (node.diagnostics ? " diagnostic" : "")} role="button"
    style={{ "--accent": palette[category] }} data-glsl={type} data-node={node.id} data-kind={node.kind}
    data-stage={data.stage} data-family={data.family} data-boundary={data.boundary} data-uniform={data.uniform?.name} data-builtin={data.builtin?.title}
    data-vertical={data.vertical || undefined} data-off={data.off ? "" : undefined} data-label={node.label} aria-pressed={selected} tabIndex={selected ? 0 : -1}
    aria-label={(node.annotation?.label ? node.annotation.label + ", " : "") + (data.resultLabel ? data.resultLabel + ", " : "") + actions.labelFor(node) + " " + node.label + (data.stage ? ", " + data.stage + " stage" : "") + (collapsed ? ", collapsed" : "") + (data.off ? ", not in this preview" : "") + (node.diagnostics ? ", has diagnostics" : "")}
    title={node.diagnostics?.map(d => [d.label, d.text].filter(Boolean).join("\n")).join("\n") || [node.label, data.off].filter(Boolean).join("\n")}
    onKeyDown={event => {
      if (event.target !== event.currentTarget) return;
      if (event.key.toLowerCase() === "p" && !event.ctrlKey && !event.metaKey && !event.altKey) {
        actions.preview(node);
        return;
      }
      if (event.key === "Enter") {
        event.preventDefault();
        if (node.callee != null) actions.openFunction(node.callee, node);
        else if (event.currentTarget.querySelector(".scalar")) event.currentTarget.querySelector(".scalar").focus();
        else actions.inspect(node);
      } else actions.keyboard(event, node, index);
    }}
    onClick={event => actions.click(node, event)} onDoubleClick={() => actions.source(node)}
    onContextMenu={event => { event.preventDefault(); actions.preview(node); }}>
    <button className="nodrag preview-code" title="Preview Code (P)" aria-label="Preview Code"
      onClick={event => { event.stopPropagation(); actions.preview(node); }}>{"‹/›"}</button>
    {data.preview && <button className="nodrag preview-toggle" aria-pressed={data.preview.on}
      title={data.preview.on ? "Hide rendered preview" : "Show rendered preview"}
      aria-label={(data.preview.on ? "Hide" : "Show") + " rendered preview of " + title}
      onDoubleClick={event => event.stopPropagation()}
      onClick={event => { event.stopPropagation(); actions.togglePreview(node, !data.preview.on); }}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12z" /><circle cx="12" cy="12" r="3" /></svg>
    </button>}
    {data.preview?.on && <div className="node-preview nodrag nopan" data-preview-node={node.id}
      data-preview-final={data.preview.final} role="img"
      aria-label={"Preview of " + title + (node.socket?.type ? ", " + node.socket.type : "")}
      ref={element => { if (element) actions.previewMounted(); }} />}
    <div className="caption">
      {node.diagnostics?.[0]?.label || (data.resultName ? <span className="result-name editable" title={data.resultLabel}>
        <ResultName key={documentVersion} value={data.resultName} label={title}
          save={text => actions.renameResult((data.outputSource || node).id, text, documentVersion)} />
        <span className="result-type">· {data.resultType}</span>
      </span>
        : data.resultLabel ? <span className="result-name" title={data.resultLabel}>{data.resultLabel}</span> : data.family || category)}
      {data.aliases?.length ? <button className="nodrag aliases" aria-expanded={data.expanded}
        onDoubleClick={event => event.stopPropagation()}
        onClick={event => { event.stopPropagation(); actions.toggleLocals(node); }}>
        Locals {data.expanded ? "▾" : "▸"}</button> : data.callee ? <button className="nodrag drill" aria-label={"Open subgraph " + title}
        onDoubleClick={event => event.stopPropagation()}
        onClick={event => { event.stopPropagation(); actions.openFunction(node.callee, node); }}>Open ↗</button>
        : <span>L{line}</span>}
    </div>
    <CardTitle node={node} actions={actions} title={title} collapsed={collapsed} />
    {node.numeric && !ports.length && <ValueField key={documentVersion} node={node} actions={actions} version={documentVersion} />}
    {boolean && <select className="nodrag nopan scalar" aria-label={"Boolean on line " + line}
      value={node.label} onChange={event => actions.replace(node.id, event.currentTarget.value, documentVersion)}
      onClick={event => event.stopPropagation()} onDoubleClick={event => event.stopPropagation()}>
      <option>true</option><option>false</option>
    </select>}
    {output && (node.numeric || boolean) && node.expressionInput && !ports.length && <Handle type="target" id={node.id} position={Position.Left}
      style={{ top: portY }} isConnectableStart={false} {...socketProps(actions, node, "input", node.id, "Value", node.socket?.type || node.wire?.scalar, output)}
      className={from && actions.valid(from, node.id, documentVersion, undefined, fromOutput) ? "compatible" : ""} />}
    {ports.map(port => {
      const { input, linked, id, y } = port;
      const enabled = Boolean(isConnectable && (input.socket?.input || (!input.builtin && input.wire && input.expressionInput)));
      const compatible = from && enabled && actions.valid(from, id, documentVersion, undefined, fromOutput);
      return <React.Fragment key={id}>
        <Handle type="target" id={id} position={data.vertical ? Position.Top : Position.Left}
          style={data.vertical ? { left: port.x } : { top: y }}
          data-input={input.label} data-glsl={port.type} className={compatible ? "compatible" : ""}
          isConnectable={enabled} isConnectableStart={false}
          {...socketProps(actions, node, "input", id, port.label, port.type, enabled)} />
        <div className="port" data-paired={(data.callee?.operation || data.outputs) && (data.outputs ? y < portY + 26 * data.outputs.length : y === portY) || undefined} data-glsl={port.type} data-drop-input={id} style={{ top: y }}>
          <span className={port.label?.length < 4 ? "short" : undefined} title={port.reason || [port.label, port.type].filter(Boolean).join(" · ")}>{port.label}</span>
          {port.inline ? <ValueField key={documentVersion} node={port.scalar || input} owner={node} actions={actions}
            version={documentVersion} label={title + " · " + port.label} /> : linked ? <button className="nodrag nopan unlink" title={"Disconnect " + linked + " and keep its value"}
            aria-label={"Disconnect " + port.label} onClick={event => {
              event.stopPropagation();
              actions.unlink(input.id, documentVersion);
            }}>{linked} ×</button> : <code title={port.connection?.source}>{port.connection?.channel || (input.expressionInput && !data.callee ? input.label : "")}</code>}
        </div>
      </React.Fragment>;
    })}
    {data.hasColor && <label className="color-row nodrag nopan" onClick={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()}>
      <ColorField key={documentVersion} node={node} actions={actions} version={documentVersion} />
      {node.control.ty === "vec4" ? "RGB · W = alpha" : "RGB"}
    </label>}
    {data.hasMask && <label className="color-row nodrag nopan" onClick={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()}>
      <input type="checkbox" aria-label="Toggle numeric mask" checked={Number(node.label) === 1}
        onChange={e => actions.values(node, [e.currentTarget.checked ? "1.0" : "0.0"], documentVersion)} /> 0 / 1 mask
    </label>}
    {data.outputs ? data.outputs.map((port, i) => <React.Fragment key={port.id}>
      <span className="out" data-glsl={port.type} title={port.label ? port.label + " · " + port.type : port.type} style={{ top: portY + 26 * i }}>{port.label || port.type}</span>
      <Handle type="source" id={port.id} position={Position.Right} style={{ top: portY + 26 * i }}
        isConnectable={output} isConnectableEnd={false}
        {...socketProps(actions, node, "output", port.id, port.label || title, port.type, output)} />
    </React.Fragment>) : !data.boundary && (!data.vertical || data.parentId) && <>
      <span className="out" data-glsl={type} title={outputLabel}>{outputLabel}</span>
      <Handle type="source" position={data.vertical ? Position.Bottom : Position.Right}
        style={data.vertical ? { left: width / 2 } : { top: portY }} isConnectable={output}
        isConnectableEnd={false} {...socketProps(actions, node, "output", "out", outputLabel, type, output)} />
    </>}
  </div>;
});

// When a preview sits beyond its consumer, an ordinary backwards curve
// can disappear behind both cards. Route it above or below their bounds.
function PreviewWire(props) {
  const flow = useReactFlow();
  const a = flow.getNode(props.source);
  const b = flow.getNode(props.target);
  if (!a || !b || props.targetX > props.sourceX + 30) {
    return <BaseEdge id={props.id} path={getBezierPath(props)[0]} />;
  }
  const top = Math.min(a.position.y, b.position.y) - 22;
  const bottom = Math.max(a.position.y + a.height, b.position.y + b.height) + 22;
  const centerY = props.sourceY + props.targetY < top + bottom ? top : bottom;
  const [path] = getSmoothStepPath({ ...props, centerY, borderRadius: 10 });
  return <BaseEdge id={props.id} path={path} />;
}

const edgeTypes = { interpolated: StageWire, preview: PreviewWire, routed: RoutedWire, folded: FoldedWire };
const nodeTypes = { shader: ShaderNode, draft: DraftCard, code: CodeCard };

// React Flow tells every card and wire when a handler changes. Give it the
// same functions for the life of the canvas; each calls the latest version.
function useHandlers(latest) {
  const current = useRef(latest);
  current.current = latest;
  const [stable] = useState(() => Object.fromEntries(Object.keys(latest)
    .map(name => [name, (...args) => current.current[name](...args)])));
  return stable;
}

export function createCanvas(element, actions) {
  const root = createRoot(element);
  let api;
  let gestureVersion;
  let gestureRevision;
  let dragRevision;
  let wireStart;
  function cancelConnection() {
    if (!wireStart) return;
    wireStart = undefined;
    gestureVersion = undefined;
    element.style.removeProperty("--drag-color");
  }
  window.addEventListener("blur", cancelConnection);
  window.addEventListener("keydown", event => {
    if (wireStart && event.key === "Escape") {
      event.preventDefault();
      cancelConnection();
    }
  }, true);
  function finishConnection(event, state) {
    const start = wireStart;
    const version = gestureVersion;
    cancelConnection();
    if (!start || state.isValid || state.toHandle || state.fromHandle?.type !== "source") return;
    const { clientX: x, clientY: y } = event.changedTouches?.[0] || event;
    if (Math.hypot(x - start.x, y - start.y) < 6) return;
    // Touch events keep their original target. Hit-test the release so a
    // failed connection on a card, wire or overlay never creates a node.
    const hit = document.elementFromPoint(x, y);
    if (!hit?.matches(".react-flow__pane") || !element.contains(hit)) return;
    actions.createFromWire(state.fromNode.id, state.fromHandle.id || "out", { x, y }, version, gestureRevision);
  }
  let initialView;
  let pendingReveal;
  let activeId;
  let mounted = false;
  function focus(id, center, moveFocus = true, zoom) {
    const button = element.querySelector('[data-node="' + CSS.escape(id) + '"]');
    if (moveFocus) button?.focus({ preventScroll: true });
    if (!api) return;
    const rect = button?.getBoundingClientRect();
    const bounds = element.getBoundingClientRect();
    if (center || !rect || rect.left < bounds.left || rect.right > bounds.right ||
        rect.top < bounds.top || rect.bottom > bounds.bottom) {
      const node = api.getNode(id);
      if (!node) return;
      api.setCenter(node.position.x + node.width / 2, node.position.y + node.height / 2, { zoom: zoom ?? api.getZoom() });
      if (!button && moveFocus) requestAnimationFrame(() => {
        if (activeId === id) element.querySelector('[data-node="' + CSS.escape(id) + '"]')?.focus({ preventScroll: true });
      });
    }
  }
  function onInit(instance) {
    api = instance;
    if (pendingReveal) focus(pendingReveal, true);
  }
  function Flow({ model, active, focusNode, interactive }) {
    const [nodes, setNodes] = useState(model.nodes);
    const [previous, setPrevious] = useState(model);
    // Replace controlled drag positions atomically when a new snapshot arrives.
    if (previous !== model) {
      setPrevious(model);
      setNodes(model.nodes);
    }
    useLayoutEffect(() => {
      if (focusNode && active) focus(active, false);
    }, [active, focusNode, model]);
    const handlers = useHandlers({
      onMove: (_, view) => actions.zoom(view.zoom),
      onMoveEnd: (_, view) => { if (!isolation) actions.remember(view); },
      onNodesChange: changes => setNodes(current => applyNodeChanges(changes, current)),
      onNodeDragStart: (_, node, moved) => {
        if (node.type === "code") actions.wireDrops.begin();
        else if (moved.length === 1) actions.beginWireMove(node.data);
        else actions.wireDrops.beginLayout();
        gestureVersion = node.data.documentVersion;
        dragRevision = node.data.node?.revision;
        gestureRevision = actions.epoch();
      },
      onNodeDrag: event => actions.wireDrops.move(event),
      onNodeDragStop: (event, node, moved) => {
        if (gestureVersion !== model.version || gestureRevision !== actions.epoch()) actions.wireDrops.end();
        const result = actions.wireDrops.finish(event);
        if (result !== "move") {
          // Restore the snapshot after cancellation or while waiting for an edit.
          // A successful preview tap already rendered its new position.
          if (result === "canceled" || node.type !== "code") setNodes(model.nodes);
          return;
        }
        if (node.type === "code") return actions.movePreview(node.position);
        if (moved.length > 1) {
          const start = model.nodes.find(n => n.id === node.id).position;
          return actions.groupMove(moved.map(n => n.id), node.position.x - start.x, node.position.y - start.y,
            gestureVersion, gestureRevision);
        }
        if (node.type === "draft") return actions.changeDraft("moveDraft",
          { id: node.id, revision: dragRevision }, node.position, gestureVersion);
        if (!node.data.canPosition) {
          setNodes(model.nodes);
          return;
        }
        const { origin } = node.data;
        actions.move(node.id, gestureVersion, node.position.x - origin.x, node.position.y - origin.y);
      },
      onConnectStart: event => {
        const start = event.touches?.[0] || event;
        wireStart = { x: start.clientX, y: start.clientY };
        const handle = event.target.closest?.(".react-flow__handle");
        if (handle) element.style.setProperty("--drag-color", getComputedStyle(handle).backgroundColor);
        gestureVersion = model.version;
        gestureRevision = actions.epoch();
      },
      isValidConnection: ({ source, sourceHandle, targetHandle }) => actions.valid(source, targetHandle, gestureVersion, gestureRevision, sourceHandle),
      onConnect: ({ source, sourceHandle, targetHandle }) => actions.connect(source, targetHandle, gestureVersion, gestureRevision, sourceHandle),
    });
    return <ReactFlow
      nodes={nodes} edges={dockRoutes(model.edges, nodes)} nodeTypes={nodeTypes} edgeTypes={edgeTypes}
      defaultViewport={initialView} minZoom={0.1} maxZoom={2}
      onInit={onInit} panOnDrag={actions.pan() ? true : [1, 2]} panActivationKeyCode={null}
      deleteKeyCode={null} multiSelectionKeyCode={null} selectionKeyCode={null}
      nodesFocusable={false} edgesFocusable={false} elementsSelectable={false} autoPanOnNodeFocus={false}
      edgesReconnectable={false} zoomOnDoubleClick={false} connectOnClick={false}
      nodesConnectable={interactive} onlyRenderVisibleElements={nodes.length > 250}
      onEdgeClick={(event, edge) => actions.edge(edge, event.currentTarget)}
      onEdgeDoubleClick={(event, edge) => actions.bend(edge, api.screenToFlowPosition({ x: event.clientX, y: event.clientY }))}
      onConnectEnd={finishConnection}
      {...handlers}
    >
      {!isolation && model.stages?.length > 0 &&
        <StageRegions regions={model.stages} nodes={nodes} actions={actions} />}
      {interactive && model.frames?.length > 0 && <Frames {...{ model, nodes, setNodes, actions }} />}
      <Background gap={20} size={1} />
      {nodes.length > 8 && nodes.length <= 250 && <MiniMap pannable zoomable position="bottom-left"
        nodeClassName={node => "value-" + CSS.escape(cardType(node.data) || "unknown")}
        nodeColor={node => "var(--value-color, " + (palette[node.data.category] || "var(--vscode-descriptionForeground)") + ")"}
        ariaLabel="Shader overview" />}
    </ReactFlow>;
  }
  let model;
  let interactive;
  let trace;
  let previousView;
  let isolation;
  let isolated;
  const isolate = document.getElementById("isolate-branch");
  const exit = document.getElementById("exit-isolation");

  function endIsolation(restoreSelection = true) {
    if (!isolation) return false;
    const { view, root, branch, framed } = isolation;
    isolation = isolated = undefined;
    previousView = framed;
    restore.hidden = !framed;
    if (restoreSelection) actions.choose([root], "inline");
    render(false, restoreSelection ? branch : undefined);
    api.setViewport(view);
    if (restoreSelection) element.focus({ preventScroll: true });
    return true;
  }

  function toggleIsolation() {
    if (endIsolation()) return;
    if (!api || !trace?.direct.length) return actions.report("Select a connected card to isolate its branch");
    isolation = { root: activeId, branch: trace.active, view: api.getViewport(), framed: previousView };
    forgetView();
    render(false);
    element.focus({ preventScroll: true });
  }
  isolate.onclick = exit.onclick = toggleIsolation;

  const restore = document.getElementById("restore-view");
  function forgetView() {
    previousView = undefined;
    restore.hidden = true;
  }
  function restoreView() {
    if (!previousView) return;
    api.setViewport(previousView);
    if (!element.contains(document.activeElement)) element.focus({ preventScroll: true });
    forgetView();
  }
  function frameBranch(preview = false) {
    if (!api || !trace) return;
    const ids = frameIds(trace, { preview, selectedWire: actions.selectedWire() });
    if (!ids.length) return actions.report("Select a card or wire to frame");
    // React Flow knows the latest dragged positions, even for virtualized
    // cards. Keep room for the view controls and the minimap or wire label.
    const bounds = api.getNodesBounds(ids);
    const w = element.clientWidth;
    const h = element.clientHeight;
    if (!bounds.width || !bounds.height || !w || !h) return;
    const bottom = trace.active || element.querySelector(".react-flow__minimap")?.offsetHeight ? 112 : 68;
    const view = getViewportForBounds(bounds, w, h, 0.1, 1.1, {
      x: Math.min(28, w * 0.1) + "px", top: Math.min(52, h * 0.15) + "px",
      bottom: Math.min(bottom, h * 0.3) + "px",
    });
    previousView ??= api.getViewport();
    restore.hidden = false;
    api.setViewport(view);
  }
  restore.onclick = restoreView;
  const frame = document.getElementById("frame-branch");
  frame.onclick = () => frameBranch();
  const tools = document.getElementById("trace-tools");
  const detail = document.getElementById("trace-detail");
  const count = document.getElementById("trace-count");
  const next = document.getElementById("trace-next");
  function stepTrace(delta) {
    if (!trace || tools.hidden || (!delta && !trace.active)) return false;
    const { direct, active } = trace;
    const index = active ? direct.indexOf(active) : delta > 0 ? -1 : 0;
    const edge = direct[(index + delta + direct.length) % direct.length];
    if (!delta && detail.contains(document.activeElement)) next.focus();
    render(false, delta ? edge : undefined);
    return true;
  }
  document.getElementById("trace-prev").onclick = () => stepTrace(-1);
  next.onclick = () => stepTrace(1);
  document.getElementById("trace-reset").onclick = () => stepTrace(0);
  // A pointer click leaves focus on Frame, a sibling of the trace tools.
  // Keep the focus ring there and handle exactly the same trace shortcuts.
  isolate.onkeydown = frame.onkeydown = tools.onkeydown = event => {
    if (event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return;
    const delta = { "[": -1, "]": 1, Escape: 0 }[event.key];
    if (delta != null && stepTrace(delta)) event.preventDefault();
  };
  let find;
  function render(focusNode, branch) {
    if (!model) return;
    const full = actions.withPreview(model);
    if (isolation) {
      const result = isolateBranch(full, isolation);
      if (!result || full.nodes.some(n => n.selected && !result.model.nodes.includes(n))) {
        endIsolation(false);
        return;
      }
      isolated = result.model;
      const { cards, wires, diagnostics } = result.hidden;
      const amount = (n, unit) => n + " " + unit + (n === 1 ? "" : "s");
      const hidden = [amount(cards, "card"), amount(wires, "wire")];
      if (diagnostics) hidden.push(amount(diagnostics, "diagnostic"));
      exit.lastElementChild.textContent = hidden.join(" · ") + " hidden";
    }
    exit.hidden = !isolation;
    isolate.setAttribute("aria-pressed", String(!!isolation));
    isolate.title = isolation ? "Show all and restore view (I)" : "Isolate branch (I)";
    trace = traceConnections(isolated || full, branch);
    isolate.setAttribute("aria-label", isolate.title);
    isolate.disabled = !isolation && !trace.direct.length;
    const { model: displayed, direct, active, label } = trace;
    tools.hidden = direct.length < 2;
    detail.hidden = !active;
    const index = active ? direct.indexOf(active) + 1 + "/" : "";
    count.textContent = index + direct.length + (active ? "" : " wires");
    detail.firstElementChild.textContent = active ? label : "";
    detail.title = label || "";
    const painted = !find ? displayed : { ...displayed, nodes: displayed.nodes.map(node => ({
      ...node, domAttributes: { ...node.domAttributes, "data-find": find.get(node.id) || "other" },
    })) };
    root.render(<Flow model={painted} active={activeId} focusNode={focusNode} interactive={interactive} />);
  }
  return {
    items: () => model?.nodes || [],
    selectable: () => (isolated || model)?.nodes || [],
    isolated: () => isolated,
    toggleIsolation, endIsolation,
    viewport: () => api?.getViewport(),
    returnTo: view => { if (view) api?.setViewport(view); },
    markMatches(matches, active) {
      if (!find && !matches.length) return;
      find = matches.length ? new Map(matches.map(card => [card.id, card === active ? "active" : "match"])) : undefined;
      render(false, trace?.active);
    },
    showMatch(id, top) {
      const node = model?.nodes.find(item => item.id === id);
      if (!node || !api) return;
      const w = element.clientWidth;
      const h = element.clientHeight;
      const room = Math.max(1, h - top - 56);
      const zoom = Math.max(0.1, Math.min(1, (w - 36) / node.width, room / node.height));
      api.setViewport({
        x: w / 2 - (node.position.x + node.width / 2) * zoom,
        y: top + room / 2 - (node.position.y + node.height / 2) * zoom,
        zoom,
      });
    },
    activeWire: () => trace?.active,
    jumpWire(id, edge) {
      actions.choose([id], "inline");
      render(false, edge);
      focus(id, true, true);
    },
    routeWire: () => trace?.active || (trace?.direct.length === 1 ? trace.direct[0] : undefined),
    stepTrace, frameBranch, restoreView, forgetView,
    refreshPreview: () => render(false, trace?.active),
    preserveOrigin(resize) {
      const before = element.getBoundingClientRect();
      resize();
      const after = element.getBoundingClientRect();
      if (!api || (before.left === after.left && before.top === after.top)) return;
      const { x, y, zoom } = api.getViewport();
      api.setViewport({ x: x + before.left - after.left, y: y + before.top - after.top, zoom });
    },
    point(clientX, clientY) {
      const bounds = element.getBoundingClientRect();
      return api?.screenToFlowPosition({
        x: clientX ?? bounds.left + bounds.width / 2,
        y: clientY ?? bounds.top + bounds.height / 2,
      });
    },
    showPair(receiver, point, height) {
      if (!api) return;
      const left = Math.min(point.x, receiver.position.x);
      const top = Math.min(point.y, receiver.position.y);
      const right = Math.max(point.x + width, receiver.position.x + receiver.width);
      const bottom = Math.max(point.y + height, receiver.position.y + receiver.height);
      const { x, y, zoom } = api.getViewport();
      const w = element.clientWidth;
      const h = element.clientHeight;
      const scale = Math.max(0.1, Math.min(zoom, (w - 40) / (right - left), (h - 40) / (bottom - top)));
      const dx = Math.max(20 - left * scale, Math.min(x, w - 20 - right * scale));
      const dy = Math.max(20 - top * scale, Math.min(y, h - 20 - bottom * scale));
      if (dx !== x || dy !== y || scale !== zoom) api.setViewport({ x: dx, y: dy, zoom: scale });
    },
    beside(id) {
      const node = api?.getNode(id);
      if (!node) return;
      const { x, y } = node.position;
      return { x: x + node.width + 30, y: y + node.height / 2 + 12 };
    },
    update(projection, version, enabled, view, target, focusNode) {
      if (version !== model?.version) endIsolation(false);
      // Validation can publish the same buffer again during a trace.
      const branch = version === model?.version && activeId === target?.id ? trace?.active : undefined;
      interactive = enabled;
      activeId = target?.id;
      model = { ...projection, version, nodes: projection.nodes.map(item => ({
        ...item, selected: actions.selected(item.id), data: { ...item.data, actions },
      })) };
      if (!mounted) {
        const position = model.nodes.find(item => item.id === activeId)?.position || { x: 0, y: 0 };
        const zoom = 0.88;
        initialView = view ? { x: view.left, y: view.top, zoom: view.zoom } : {
          x: element.clientWidth / 2 - (position.x + width / 2) * zoom,
          y: element.clientHeight / 2 - (position.y + portY) * zoom, zoom,
        };
        if (!view && model.stages?.length && element.clientWidth && element.clientHeight) {
          const boxes = [...model.stages, ...model.nodes.map(n => ({ ...n.position, width: n.width, height: n.height }))];
          const x = Math.min(...boxes.map(b => b.x));
          const y = Math.min(...boxes.map(b => b.y));
          initialView = getViewportForBounds({ x, y,
            width: Math.max(...boxes.map(b => b.x + b.width)) - x,
            height: Math.max(...boxes.map(b => b.y + b.height)) - y,
          }, element.clientWidth, element.clientHeight, 0.1, 1, 0.1);
        }
        actions.zoom(initialView.zoom);
        mounted = true;
      }
      pendingReveal = focusNode && activeId;
      render(focusNode, branch);
    },
    select(id, focusNode = true) {
      if (!model) return;

      activeId = id;
      model = { ...model, nodes: model.nodes.map(item =>
        item.selected !== actions.selected(item.id) ? { ...item, selected: actions.selected(item.id) } : item) };
      render(focusNode);
      if (focusNode && id) focus(id, false);
    },
    zoomIn: () => api?.zoomIn(),
    zoomOut: () => api?.zoomOut(),
    reset: () => api?.zoomTo(1),
    focusSelection: () => activeId && focus(activeId, true, true, 1),
    center: (id, moveFocus) => focus(id, true, moveFocus),
    fit: () => api?.fitView({ padding: 0.12, maxZoom: 1.1 }),
  };
}
