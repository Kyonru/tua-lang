import React, { memo, useLayoutEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";
import { Background, BaseEdge, EdgeLabelRenderer, Handle, MarkerType, Position, ReactFlow, applyNodeChanges, getViewportForBounds, useReactFlow } from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import "./flow.css";
import { routedDialogueEdge } from "../../dialogue/graph-layout";

// Only the host's escaped richTextHtml output reaches this element.
function DialogueExcerpt({ text, richHtml, fontClass }) {
  return richHtml ? <span className={fontClass} dangerouslySetInnerHTML={{ __html: richHtml }} /> : <span className={fontClass}>{text}</span>;
}

const DialogueNode = memo(function DialogueNode({ data }) {
  return <div className="dialogue-node" data-active={String(data.active)} data-selected={String(data.multiSelected)} data-section-index={data.index} data-kind={data.kind || "Dialogue"} title={data.label}
    style={data.color ? { "--node-color": data.color } : undefined}>
    <Handle id="entry" type="target" position={Position.Right} style={{ top: 50 }} />
    <Handle id="entry-left" type="target" position={Position.Left} style={{ top: 18 }} />
    <Handle id="exit" type="source" position={Position.Right} style={{ top: 20 }} />
    <header className="node-header">
      <button type="button" className="nodrag nopan" data-select-section={data.index} aria-current={String(data.active)} aria-pressed={String(data.multiSelected)}>{data.label}</button>
      {data.unreachable && <span className="node-kind node-warning" title="Unreachable from declared entries">Unreachable</span>}
      {data.publicEntry && data.kind !== "Entry" && <span className="node-kind node-entry">Public</span>}
      {data.kind && <span className="node-kind">{data.kind}</span>}
    </header>
    <div className="node-excerpts" style={{ height: data.bodyHeight }}>
      {data.excerpts.map((line, index) => <div key={index} className="node-excerpt" title={line.text}>
        {line.speaker && <strong className={"speaker-" + line.speakerColor + (line.color ? " character-colored" : "")} style={line.color ? { "--speaker-accent": line.color } : undefined}>{line.speaker} · </strong>}<DialogueExcerpt {...line} />
      </div>)}
    </div>
    {[...data.choices, ...(data.externalRoutes || [])].sort((left, right) => left.routeIndex - right.routeIndex).map(choice => {
      const external = choice.targetIndex === undefined;
      const arrow = external ? choice.resolved ? "↗" : "!" : "→";
      return <button key={choice.routeIndex ?? choice.number} type="button"
        className={"node-route nodrag nopan route-" + choice.kind + (external && !choice.resolved ? " unresolved-route" : "")}
        data-route={choice.number} data-select-section={choice.targetIndex}
        data-external-flow={external && choice.resolved ? choice.routeIndex : undefined}
        data-edit-external-route={external && !choice.resolved ? choice.routeIndex : undefined}
        title={choice.error || choice.text + " → " + choice.target}
        aria-label={choice.error || choice.text + ", go to " + choice.target}>
        <span className="node-route-number" aria-hidden={external || undefined}>{external ? arrow : choice.number}</span>
        <span className="node-route-text"><DialogueExcerpt {...choice} /><small>{choice.target}</small></span>
        <span aria-hidden="true">{arrow}</span>
      </button>;
    })}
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
  const [destinationDrag, setDestinationDrag] = useState();
  const grab = useRef();
  const suppressClick = useRef(false);
  const destinationGrab = useRef();
  const suppressDestinationClick = useRef(false);
  const dropCard = useRef();
  const routeClass = "route-" + data.kind;
  const displayed = moving ? routedDialogueEdge(data.geometry, moving) : data;
  const routing = displayed.routing;
  const position = (x, y) => ({ position: "absolute", transform: `translate(-50%, -50%) translate(${x}px, ${y}px)`, pointerEvents: "all" });
  function cardAt(event) {
    return document.elementsFromPoint(event.clientX, event.clientY)
      .map(element => element.closest(".react-flow__node-dialogue"))
      .find(card => card && flow.getNode(card.dataset.id)?.type === "dialogue");
  }
  function highlightDropCard(card) {
    if (dropCard.current === card) return;
    dropCard.current?.classList.remove("dialogue-reconnect-target");
    dropCard.current = card;
    card?.classList.add("dialogue-reconnect-target");
  }
  function clearDestinationDrag() {
    destinationGrab.current = undefined;
    highlightDropCard(undefined);
    setDestinationDrag(undefined);
  }
  useLayoutEffect(() => () => {
    dropCard.current?.classList.remove("dialogue-reconnect-target");
  }, []);
  function destinationHandlers() {
    return {
      onPointerDown(event) {
        if (event.button !== 0) return;
        event.stopPropagation();
        event.currentTarget.setPointerCapture(event.pointerId);
        suppressDestinationClick.current = false;
        destinationGrab.current = { pointerId: event.pointerId, x: event.clientX, y: event.clientY };
      },
      onPointerMove(event) {
        const start = destinationGrab.current;
        if (!start || start.pointerId !== event.pointerId) return;
        if (!suppressDestinationClick.current && Math.hypot(event.clientX - start.x, event.clientY - start.y) < 3) return;
        suppressDestinationClick.current = true;
        const point = flow.screenToFlowPosition({ x: event.clientX, y: event.clientY });
        highlightDropCard(cardAt(event));
        setDestinationDrag(point);
      },
      onPointerUp(event) {
        const start = destinationGrab.current;
        if (!start || start.pointerId !== event.pointerId) return;
        const dragged = suppressDestinationClick.current;
        const target = dragged ? cardAt(event)?.dataset.id : undefined;
        clearDestinationDrag();
        if (dragged) {
          event.stopPropagation();
          if (target && target !== data.targetId) data.reconnect(target);
        }
      },
      onPointerCancel: clearDestinationDrag,
      onLostPointerCapture: clearDestinationDrag,
      onKeyDown(event) {
        if (event.key !== "Escape" || !destinationGrab.current) return;
        const pointerId = destinationGrab.current.pointerId;
        suppressDestinationClick.current = true;
        clearDestinationDrag();
        if (event.currentTarget.hasPointerCapture(pointerId)) event.currentTarget.releasePointerCapture(pointerId);
        event.preventDefault();
        event.stopPropagation();
      },
      onClick(event) {
        event.stopPropagation();
        if (event.detail === 0 || !suppressDestinationClick.current) data.reconnect();
        suppressDestinationClick.current = false;
      },
    };
  }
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
    <path className="dialogue-route-underlay" d={displayed.path} />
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
    <circle className={"dialogue-route-port " + routeClass} cx={data.geometry.sx} cy={data.geometry.sy} r={3.5} />
    {destinationDrag && <path className={"dialogue-reconnect-preview " + routeClass}
      d={`M ${data.geometry.sx} ${data.geometry.sy} H ${routing.sourceX} V ${destinationDrag.y} H ${destinationDrag.x}`} />}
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
      <button type="button" className={"dialogue-route-destination nodrag nopan " + routeClass}
        data-route={data.number} data-target-left={String(data.geometry.targetLeft)} aria-label={"Reconnect destination for " + data.label}
        title={"Drag to another section to change destination, or click to choose a destination: " + data.label}
        style={position(data.geometry.tx + (data.geometry.targetLeft ? -18 : 18), data.geometry.ty)}
        {...destinationHandlers()}>{data.number}</button>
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
function mountPreviewGraph(element, { viewport, onViewportChange, onViewportEnd, bounds, onPositionsChange, onDragStart, onDragStop, onPaneClick, onConnect, minZoom = 0.25, showGrid = false }) {
  viewport = {
    x: Number.isFinite(viewport?.x) ? viewport.x : 0,
    y: Number.isFinite(viewport?.y) ? viewport.y : 0,
    zoom: Number.isFinite(viewport?.zoom) ? Math.min(2.5, Math.max(minZoom, viewport.zoom)) : 1,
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
    minZoom={minZoom} maxZoom={2.5} nodesDraggable={!!onPositionsChange} nodesConnectable={!!onConnect}
    onNodesChange={onPositionsChange ? onNodesChange : undefined}
    onNodeDragStart={onDragStart ? (_event, node) => onDragStart(node, nodes) : undefined}
    onNodeDragStop={onDragStop ? (_event, node) => onDragStop(node) : undefined}
    onPaneClick={onPaneClick}
    onConnect={onConnect}
    elementsSelectable={false} nodesFocusable={false} edgesFocusable={false}
    panOnDrag panOnScroll zoomOnScroll={false} zoomOnPinch zoomOnDoubleClick={false}
    zoomActivationKeyCode={["Control", "Meta"]} deleteKeyCode={null}
    onlyRenderVisibleElements={nodes.length > 250}
  >{showGrid && <Background gap={20} size={1.2} color="var(--dialogue-grid)" />}</ReactFlow>);
  const zoom = value => {
    const next = Math.min(2.5, Math.max(minZoom, value));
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
    center: (x, y, scale = camera.zoom) => withCamera(flow => flow.setViewport({
      x: element.clientWidth / 2 - x * scale,
      y: element.clientHeight / 2 - y * scale,
      zoom: scale,
    })),
    fit: () => withCamera(flow => flow.setViewport(getViewportForBounds(graphBounds, element.clientWidth, element.clientHeight, minZoom, 1, 0.1))),
    arrow: { type: MarkerType.ArrowClosed, color: "var(--vscode-descriptionForeground)", width: 8, height: 8 },
  };
}

window.tuaMountPreviewGraph = mountPreviewGraph;
