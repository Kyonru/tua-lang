import React from "react";
import { BaseEdge, ViewportPortal, useViewport } from "@xyflow/react";
import { bounds } from "./stage-layout";

export function StageRegions({ regions, nodes, actions }) {
  const { zoom } = useViewport();
  return <ViewportPortal>{regions.map(region => {
    const { stage, title, index, name, count, folded, focused } = region;
    const cards = nodes.filter(n => n.data.stage === stage);
    const { x, y, width, height } = cards.length ? bounds(cards) : region;
    const compact = zoom < 0.75;
    const scale = compact ? Math.min(3, 0.95 / zoom, width / 190) : 1;
    return <section key={stage} className="stage-region" data-stage={stage}
      aria-label={title + " stage"} style={{ left: x, top: y, width, height: folded ? (compact ? 29 : 55) * scale : height }}>
      <div className="stage-heading nodrag nopan" data-compact={compact || undefined}
        style={{ transform: "scale(" + scale + ")" }}>
        {!focused && <button aria-label={(folded ? "Expand " : "Collapse ") + title}
          aria-expanded={!folded} onClick={() => actions.foldStage(stage)}>{folded ? "▸" : "▾"}</button>}
        <strong>{title}</strong>
        {!compact && <><code>{name}()</code><span>{count} nodes</span></>}
        {region.diagnosticCount > 0 && <span className="stage-diagnostics"
          title={region.diagnosticCount + " validator diagnostic(s) in " + title}>! {region.diagnosticCount}</span>}
        <button aria-label={focused ? "Show both stages" : "Focus " + title}
          onClick={() => actions.openFunction(focused ? undefined : index)}>{focused ? "Both stages" : "Focus"}</button>
      </div>
    </section>;
  })}</ViewportPortal>;
}

export function StageWire({ id, label, data, sourceX, sourceY, targetX, targetY }) {
  const { zoom } = useViewport();
  const y = data?.crossing ?? (sourceY + targetY) / 2;
  const left = sourceX + 24;
  const right = targetX - 24;
  const path = `M ${sourceX},${sourceY} H ${left} V ${y} H ${right} V ${targetY} H ${targetX}`;
  return <BaseEdge id={id} path={path} label={label} labelX={(left + right) / 2} labelY={y}
    aria-label={"Interpolated varying " + label}
    labelStyle={{ fill: "var(--vscode-foreground)", fontSize: Math.min(30, Math.max(13, 11 / zoom)) }}
    labelBgStyle={{ fill: "var(--vscode-editor-background)" }} />;
}
