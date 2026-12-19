import React, { memo, useLayoutEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";
import { BaseEdge, EdgeLabelRenderer, Handle, MarkerType, Position, ReactFlow, applyNodeChanges, getViewportForBounds, useReactFlow } from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import "./flow.css";
import { routedDialogueEdge } from "../../dialogue/graph-layout";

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
  const flow = useReactFlow();
  const [moving, setMoving] = useState();
  const grab = useRef();
  const suppressClick = useRef(false);
  const routeClass = "route-" + data.kind;
  const displayed = moving ? routedDialogueEdge(data.geometry, moving) : data;
  const routing = displayed.routing;
  const position = (x, y) => ({ position: "absolute", transform: `translate(-50%, -50%) translate(${x}px, ${y}px)`, pointerEvents: "all" });
  function moveBy(base, handle, dx, dy) {
    const result = { ...base };
    if (handle === "source" || handle === "middle") result.sourceX += dx;
    if (handle === "target" || handle === "middle") result.targetX += dx;
    if (handle === "middle") result.middleY += dy;
    return result;
  }
  function commit(next) {
    data.editRoute(routedDialogueEdge(data.geometry, next).routing);
  }
  function dragHandlers(handle) {
    return {
      onPointerDown(event) {
        if (event.button !== 0) return;
        event.stopPropagation();
        event.currentTarget.setPointerCapture(event.pointerId);
        suppressClick.current = false;
        grab.current = { pointerId: event.pointerId, x: event.clientX, y: event.clientY, zoom: flow.getZoom(), base: routing, handle };
      },
      onPointerMove(event) {
        const start = grab.current;
        if (!start || start.pointerId !== event.pointerId) return;
        const dx = event.clientX - start.x;
        const dy = event.clientY - start.y;
        if (!suppressClick.current && Math.hypot(dx, dy) < 3) return;
        suppressClick.current = true;
        setMoving(moveBy(start.base, start.handle, dx / start.zoom, dy / start.zoom));
      },
      onPointerUp(event) {
        const start = grab.current;
        if (!start || start.pointerId !== event.pointerId) return;
        grab.current = undefined;
        setMoving(undefined);
        if (suppressClick.current) {
          event.stopPropagation();
          commit(moveBy(start.base, start.handle, (event.clientX - start.x) / start.zoom, (event.clientY - start.y) / start.zoom));
        }
      },
      onPointerCancel() { grab.current = undefined; setMoving(undefined); suppressClick.current = false; },
      onLostPointerCapture() { grab.current = undefined; setMoving(undefined); },
      onKeyDown(event) {
        const direction = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
        if (direction && (handle === "middle" || direction[0])) {
          const step = event.shiftKey ? 32 : 8;
          commit(moveBy(routing, handle, direction[0] * step, direction[1] * step));
        } else if (event.key === "Delete" || event.key === "Backspace") {
          data.editRoute(null);
        } else return;
        event.preventDefault();
        event.stopPropagation();
      },
    };
  }
  function grip(handle) {
    const source = handle === "source";
    const rail = source ? routing.sourceX : routing.targetX;
    const endpointX = source ? data.geometry.sx : data.geometry.tx;
    const endpointY = source ? data.geometry.sy : data.geometry.ty;
    let x = rail;
    let y = endpointY + (routing.middleY - endpointY) / 4;
    // On short lanes, move toward the adjacent horizontal segment so
    // each grip remains on its own connector and clear of the number.
    if (Math.hypot(x - displayed.x, y - displayed.y) < 23) {
      y = endpointY;
      if (Math.hypot(x - displayed.x, y - displayed.y) < 23) {
        x += Math.sign(endpointX - rail) * Math.min(26, Math.abs(endpointX - rail));
      }
    }
    const title = "Move " + (source ? "outgoing" : "incoming") + " bend";
    return <button key={handle} type="button" className={"dialogue-route-grip nodrag nopan " + routeClass}
      data-route={data.number} data-bend={handle} title={title + " · Drag horizontally or use arrows"}
      aria-label={title + " for " + data.label} style={position(x, y)}
      {...dragHandlers(handle)} onClick={event => { event.stopPropagation(); suppressClick.current = false; }}>↔</button>;
  }
  return <>
    <BaseEdge id={id} path={displayed.path} markerEnd={markerEnd}
      className={"dialogue-route-path " + routeClass + (data.highlighted ? " selected" : " dimmed")} />
    <path className="dialogue-route-hit nodrag nopan" d={displayed.path} data-route={data.number}
      {...dragHandlers("middle")} onClick={event => {
        event.stopPropagation();
        if (suppressClick.current) suppressClick.current = false;
        else data.selectRoute();
      }}>
      <title>{data.label + " · Drag connector or select to adjust bends"}</title>
    </path>
    <EdgeLabelRenderer>
      <button type="button" className={"dialogue-edge nodrag nopan " + routeClass + (data.highlighted ? " related" : "")} data-route={data.number}
        aria-label={data.label} aria-pressed={String(data.routeSelected)} title={data.label + " · Drag to move connector; click for source"}
        style={position(displayed.x, displayed.y)} {...dragHandlers("middle")}
        onClick={event => {
          if (suppressClick.current) {
            event.stopPropagation();
            suppressClick.current = false;
          } else data.selectRoute();
        }}>{data.number}</button>
      {data.routeSelected && <>
        {grip("source")}
        {grip("target")}
      </>}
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
