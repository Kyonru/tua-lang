import React, { memo, useLayoutEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";
import { BaseEdge, EdgeLabelRenderer, Handle, MarkerType, Position, ReactFlow, applyNodeChanges, getViewportForBounds } from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import "./flow.css";

const DialogueNode = memo(function DialogueNode({ data }) {
  return <div className="dialogue-node" data-active={String(data.active)} title={data.label}
    style={data.color ? { "--node-color": data.color } : undefined}>
    <Handle id="entry" type="target" position={Position.Right} style={{ top: 50 }} />
    <Handle id="entry-left" type="target" position={Position.Left} style={{ top: 18 }} />
    <Handle id="exit" type="source" position={Position.Right} style={{ top: 20 }} />
    <header className="node-header">
      <button type="button" className="nodrag nopan" data-select-section={data.index} aria-current={String(data.active)}>{data.label}</button>
      {data.kind && <span className="node-kind">{data.kind}</span>}
    </header>
    <div className="node-excerpts" style={{ height: data.bodyHeight }}>
      {data.excerpts.map((line, index) => <div key={index} className="node-excerpt" title={line.text}>
        {line.speaker && <strong className={"speaker-" + line.speakerColor + (line.color ? " character-colored" : "")} style={line.color ? { "--speaker-accent": line.color } : undefined}>{line.speaker} · </strong>}{line.text}
      </div>)}
    </div>
    {data.choices.map(choice => <button key={choice.number} type="button"
      className={"node-route nodrag nopan route-" + choice.kind} data-route={choice.number} data-select-section={choice.targetIndex}
      title={choice.text + " → " + choice.target} aria-label={choice.text + ", go to " + choice.target}>
      <span className="node-route-number">{choice.number}</span>
      <span className="node-route-text"><span>{choice.text}</span><small>{choice.target}</small></span>
      <span aria-hidden="true">→</span>
    </button>)}
    <div className="node-footer">
      <span>{data.lines} {data.lines === 1 ? "line" : "lines"} · {data.routes} {data.routes === 1 ? "route" : "routes"}</span>
      <button type="button" className="source nodrag nopan" data-source={data.source}>Source</button>
    </div>
  </div>;
});

const DialogueGroup = memo(function DialogueGroup({ data }) {
  return <div className="dialogue-graph-group"><span>{data.label}</span></div>;
});

const RouteEdge = memo(function RouteEdge({ id, data, markerEnd }) {
  const routeClass = "route-" + data.kind;
  return <>
    <BaseEdge id={id} path={data.path} markerEnd={markerEnd}
      className={"dialogue-route-path " + routeClass + (data.highlighted ? " selected" : " dimmed")} />
    <EdgeLabelRenderer>
      <button type="button" className={"dialogue-edge nodrag nopan " + routeClass + (data.highlighted ? " related" : "")} data-route={data.number}
        aria-label={data.label} title={data.label}
        style={{ position: "absolute", transform: "translate(-50%, -50%) translate(" + data.x + "px, " + data.y + "px)", pointerEvents: "all" }}>{data.number}</button>
    </EdgeLabelRenderer>
  </>;
});

// The other preview inspectors already own their card buttons and source
// navigation callbacks. Mount the card in a custom node, retaining the same
// element and focus while React Flow moves or virtualizes it.
const PreviewCard = memo(function PreviewCard({ data }) {
  const content = useRef(null);
  useLayoutEffect(() => {
    content.current.replaceChildren(data.element);
  }, [data.element]);
  return <>
    <Handle type="target" position={Position.Left} />
    <div ref={content} className="preview-card-content" />
    <Handle type="source" position={Position.Right} />
  </>;
});

const PreviewEdge = memo(function PreviewEdge({ id, data, markerEnd }) {
  const path = useRef(null);
  const hover = value => path.current?.classList.toggle("hovered", value);
  return <>
    <path id={id} ref={path} className={data.className} d={data.path} markerEnd={markerEnd} strokeWidth={data.strokeWidth} style={data.style}
      onClick={data.onClick} onDoubleClick={data.onDoubleClick}>
      {data.title && <title>{data.title}</title>}
    </path>
    {data.onClick && <path className="connection-hit" d={data.path} aria-label={data.title}
      onMouseEnter={() => hover(true)} onMouseLeave={() => hover(false)} onClick={data.onClick} onDoubleClick={data.onDoubleClick} />}
    {data.label && <EdgeLabelRenderer>
      <button type="button" className={data.label.className + " nodrag nopan"} aria-pressed={String(data.label.selected)}
        title={data.label.title} aria-label={data.title}
        style={{ ...data.style, transform: "translate(-50%, -50%) translate(" + data.label.x + "px, " + data.label.y + "px)", pointerEvents: "all" }}
        onMouseEnter={() => hover(true)} onMouseLeave={() => hover(false)}
        onClick={data.onClick} onDoubleClick={data.onDoubleClick}>{data.label.text}</button>
    </EdgeLabelRenderer>}
  </>;
});

const nodeTypes = { dialogue: DialogueNode, card: PreviewCard, dialogueGroup: DialogueGroup };
const edgeTypes = { route: RouteEdge, preview: PreviewEdge };

function withHandleBounds(node) {
  // Every preview card has explicit layout dimensions. Supply its known
  // handles so edge rendering can start before the first ResizeObserver pass.
  const dialogue = node.type === "dialogue";
  if (node.type === "dialogueGroup") return node;
  return {
    ...node,
    handles: [
      { id: dialogue ? "entry" : null, type: "target", position: dialogue ? Position.Right : Position.Left,
        x: dialogue ? node.width : 0, y: dialogue ? 50 : node.height / 2, width: 0, height: 0 },
      { id: dialogue ? "exit" : null, type: "source", position: Position.Right,
        x: node.width, y: dialogue ? 20 : node.height / 2, width: 0, height: 0 },
      ...(dialogue ? [{ id: "entry-left", type: "target", position: Position.Left,
        x: 0, y: 18, width: 0, height: 0 }] : []),
    ],
  };
}

// The host preview supplies graph facts and layout. React Flow owns the
// rendering and camera without performing source analysis or source edits.
function mountPreviewGraph(element, { viewport, onViewportChange, onViewportEnd, bounds, onPositionsChange, onDragStop, onConnect }) {
  viewport = {
    x: Number.isFinite(viewport?.x) ? viewport.x : 0,
    y: Number.isFinite(viewport?.y) ? viewport.y : 0,
    zoom: Number.isFinite(viewport?.zoom) ? Math.min(2.5, Math.max(0.25, viewport.zoom)) : 1,
  };
  const root = createRoot(element);
  let instance;
  let nodes = [];
  let edges = [];
  let camera = viewport;
  let graphBounds = bounds;
  let pendingCamera;
  const onInit = flow => {
    instance = flow;
    if (pendingCamera) {
      pendingCamera(flow);
      pendingCamera = undefined;
    }
  };
  const onMove = (event, next) => {
    camera = next;
    onViewportChange(next);
    // Programmatic zoom and fit may be followed immediately by a refresh.
    // Pointer gestures publish their final viewport on move end.
    if (!event) onViewportEnd?.(next);
  };
  const onNodesChange = changes => {
    if (!onPositionsChange) return;
    const positions = changes.filter(change => change.type === "position");
    if (!positions.length) return;
    nodes = applyNodeChanges(positions, nodes);
    const updated = onPositionsChange(nodes.filter(node => node.type !== "dialogueGroup"));
    nodes = updated.nodes.map(withHandleBounds);
    edges = updated.edges;
    graphBounds = updated.bounds;
    render();
  };
  const render = () => root.render(<ReactFlow
    nodes={nodes} edges={edges} nodeTypes={nodeTypes} edgeTypes={edgeTypes}
    defaultViewport={viewport} onInit={onInit} onMove={onMove} onMoveEnd={(_event, next) => onViewportEnd?.(next)}
    minZoom={0.25} maxZoom={2.5} nodesDraggable={!!onPositionsChange} nodesConnectable={!!onConnect}
    onNodesChange={onPositionsChange ? onNodesChange : undefined}
    onNodeDragStop={onDragStop ? (_event, node) => onDragStop(node) : undefined}
    onConnect={onConnect}
    elementsSelectable={false} nodesFocusable={false} edgesFocusable={false}
    panOnDrag panOnScroll zoomOnScroll={false} zoomOnPinch zoomOnDoubleClick={false}
    zoomActivationKeyCode={["Control", "Meta"]} deleteKeyCode={null}
    onlyRenderVisibleElements={nodes.length > 250}
  />);
  const zoom = value => {
    const next = Math.min(2.5, Math.max(0.25, value));
    withCamera(flow => flow.zoomTo(next));
  };
  function withCamera(action) {
    if (instance) void action(instance);
    else pendingCamera = action;
  }
  element.parentElement.addEventListener("keydown", event => {
    if (event.target !== element.parentElement) return;
    if (event.key === "+" || event.key === "=") zoom(camera.zoom * 1.2);
    else if (event.key === "-" || event.key === "_") zoom(camera.zoom / 1.2);
    else if (event.key === "0") zoom(1);
    else return;
    event.preventDefault();
  });
  return {
    update(nextNodes, nextEdges, nextBounds) {
      nodes = nextNodes.map(withHandleBounds);
      edges = nextEdges;
      if (nextBounds) graphBounds = nextBounds;
      flushSync(render);
    },
    scale: () => camera.zoom,
    camera: () => camera,
    resetPosition: () => withCamera(flow => flow.setViewport({ x: 0, y: 0, zoom: camera.zoom })),
    zoom,
    center: (x, y) => withCamera(flow => flow.setViewport({
      x: element.clientWidth / 2 - x * camera.zoom,
      y: element.clientHeight / 2 - y * camera.zoom,
      zoom: camera.zoom,
    })),
    fit: () => withCamera(flow => flow.setViewport(getViewportForBounds(graphBounds, element.clientWidth, element.clientHeight, 0.25, 1, 0.1))),
    arrow: { type: MarkerType.ArrowClosed, color: "var(--vscode-descriptionForeground)", width: 8, height: 8 },
  };
}

window.tuaMountPreviewGraph = mountPreviewGraph;
