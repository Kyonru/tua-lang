import React, { useRef, useState } from "react";
import { BaseEdge, EdgeLabelRenderer, useReactFlow } from "@xyflow/react";

// One continuous path and one hit area. Both halves retain the original
// edge ID, endpoints, trace, socket type and drop semantics.
export function RoutedWire({ id, sourceX, sourceY, targetX, targetY, data }) {
  const flow = useReactFlow();
  const [moving, setMoving] = useState();
  const grab = useRef();
  const { bend } = data.route;
  const { x, y } = moving || bend;
  const left = Math.min(100, Math.abs(x - sourceX) / 2);
  const right = Math.min(100, Math.abs(targetX - x) / 2);
  const path = `M${sourceX},${sourceY} C${sourceX + left},${sourceY} ${x - left},${y} ${x},${y} C${x + right},${y} ${targetX - right},${targetY} ${targetX},${targetY}`;
  const move = point => data.edit({ bend: { x: Math.round(point.x), y: Math.round(point.y) } });
  const relative = e => ({
    x: bend.x + (e.clientX - grab.current.x) / grab.current.zoom,
    y: bend.y + (e.clientY - grab.current.y) / grab.current.zoom,
  });
  return <>
    <BaseEdge id={id} path={path} />
    <EdgeLabelRenderer>
      <button autoFocus={data.focusBend} className="wire-bend nodrag nopan" aria-label={"Bend to " + data.destination}
        title="Drag or use arrows · Double-click or Delete to remove bend"
        style={{ transform: `translate(-50%, -50%) translate(${x}px, ${y}px)` }}
        onClick={e => e.stopPropagation()}
        onDoubleClick={e => { e.stopPropagation(); data.edit(null); }}
        onPointerDown={e => {
          if (e.button !== 0) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          grab.current = { x: e.clientX, y: e.clientY, zoom: flow.getZoom() };
        }}
        onPointerMove={e => { if (grab.current) setMoving(relative(e)); }}
        onPointerUp={e => {
          if (!grab.current) return;
          const point = relative(e);
          grab.current = undefined;
          setMoving(undefined);
          if (point.x !== bend.x || point.y !== bend.y) move(point);
        }}
        onPointerCancel={() => { grab.current = undefined; setMoving(undefined); }}
        onKeyDown={e => {
          const step = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
          const scale = e.shiftKey ? 32 : 8;
          if (step) move({ x: x + step[0] * scale, y: y + step[1] * scale });
          else if (e.key === "Delete" || e.key === "Backspace") data.edit(null);
          else return;
          e.preventDefault();
          e.stopPropagation();
        }} />
    </EdgeLabelRenderer>
  </>;
}

export function FoldedWire({ id, source, target, sourceX, sourceY, targetX, targetY, data }) {
  const { from, to, route } = data;
  const stub = (x, y, point) => `M${x},${y} L${(x + point.tip) / 2},${y} L${point.tip},${point.y}`;
  function endpoint(point, side, name) {
    return <span className={"reroute nodrag nopan " + side} data-peer={side === "producer" ? target : source}
      onClick={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()}
      style={{ width: point.width, transform: `translate(${point.x}px, ${point.y - 12}px)` }}>
      <button className="route-jump" title={route.label + " · Go to " + name}
        aria-label={route.label + " · Go to " + name} onClick={() => data.jump(side)}>{route.label}</button>
      <button className="route-uses" aria-label={"Show uses of " + route.label}
        title="Show uses, rename or restore wire" onClick={data.menu}>…</button>
    </span>;
  }
  return <>
    <BaseEdge id={id} path={stub(sourceX, sourceY, from) + " " + stub(targetX, targetY, to)} />
    <EdgeLabelRenderer>
      {endpoint(from, "producer", data.destination)}
      {endpoint(to, "consumer", data.producer)}
    </EdgeLabelRenderer>
  </>;
}
