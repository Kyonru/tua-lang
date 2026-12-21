import React, { useRef, useState } from "react";
import { ViewportPortal, useReactFlow } from "@xyflow/react";
import { visibleFrames } from "../decorations";
import { askLabel } from "./decoration-label";

const extend = n => Math.max(0, Math.min(4000, n));

function Frame({ box, actions, setNodes, nodes, version }) {
  const { frame, ids, x, y, width, height } = box;
  const flow = useReactFlow();
  const gesture = useRef();
  const [size, resize] = useState();
  function commit(mode, dx, dy, epoch) {
    if (mode === "move") actions.groupMove(ids, dx, dy, version, epoch);
    else actions.editFrame(frame, { ...frame, extraX: extend(frame.extraX + dx), extraY: extend(frame.extraY + dy) }, version);
  }
  function handle(mode) {
    return {
      onKeyDown(e) {
        const step = { ArrowLeft: [-16, 0], ArrowRight: [16, 0], ArrowUp: [0, -16], ArrowDown: [0, 16] }[e.key];
        if (!step) return;
        e.preventDefault();
        e.stopPropagation();
        commit(mode, ...step, actions.epoch());
      },
      onPointerDown(e) {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        gesture.current = { x: e.clientX, y: e.clientY, nodes, version, epoch: actions.epoch(), zoom: flow.getZoom() };
      },
      onPointerMove(e) {
        const start = gesture.current;
        if (!start || start.version !== version || start.epoch !== actions.epoch()) return;
        const dx = Math.round((e.clientX - start.x) / start.zoom);
        const dy = Math.round((e.clientY - start.y) / start.zoom);
        if (mode === "resize") resize({ x: extend(frame.extraX + dx), y: extend(frame.extraY + dy) });
        else setNodes(start.nodes.map(n => ids.includes(n.id) ?
          { ...n, position: { x: n.position.x + dx, y: n.position.y + dy } } : n));
      },
      onPointerUp(e) {
        const start = gesture.current;
        gesture.current = undefined;
        resize(undefined);
        if (!start || start.version !== version || start.epoch !== actions.epoch()) return;
        const dx = Math.round((e.clientX - start.x) / start.zoom);
        const dy = Math.round((e.clientY - start.y) / start.zoom);
        if (e.buttons || (!dx && !dy)) setNodes(start.nodes);
        else commit(mode, dx, dy, start.epoch);
      },
      onPointerCancel() {
        if (gesture.current?.version === version) setNodes(gesture.current.nodes);
        gesture.current = undefined;
        resize(undefined);
      },
    };
  }
  return <div className="shader-frame nodrag nopan" style={{ transform: "translate(" + x + "px," + y + "px)",
    width: width - frame.extraX + (size?.x ?? frame.extraX), height: height - frame.extraY + (size?.y ?? frame.extraY) }}>
    <div className="frame-title">
      <button className="frame-move" title="Move frame · Drag or use arrow keys" {...handle("move")}>{frame.label}</button>
      <button aria-label="Rename frame" title="Rename frame" onClick={() =>
        askLabel("Rename frame", frame.label, label => actions.editFrame(frame, { ...frame, label }, version))}>✎</button>
      <button aria-label="Remove frame" title="Remove frame and keep cards" onClick={() => actions.editFrame(frame, null, version)}>×</button>
    </div>
    <button className="frame-resize" aria-label="Resize frame" title="Resize frame · Drag or use arrow keys" {...handle("resize")}>◢</button>
  </div>;
}

export function Frames({ model, nodes, setNodes, actions }) {
  return <ViewportPortal>{visibleFrames(model.frames, nodes).map(box =>
    <Frame key={box.frame.members.join(":")} {...{ box, nodes, setNodes, actions }} version={model.version} />)}</ViewportPortal>;
}
