import React from "react";
import { Handle, Position, useConnection } from "@xyflow/react";
import { rgb, recolor } from "./values";
import { canNameDraft } from "../node-details";
import { cardType } from "./value-types";
import { draftValue, displayValue } from "../drafts";

export function socketProps(actions, node, direction, id, label, type, enabled) {
  const name = label + " · " + direction + " · " + (type || "source structure");
  function open(event) {
    event.stopPropagation();
    if (enabled) actions.portMenu(node.id, direction, id, name);
  }
  return {
    "data-glsl": type, "aria-label": name, role: "button", tabIndex: enabled ? 0 : -1,
    "aria-disabled": !enabled, "aria-haspopup": enabled ? "dialog" : undefined,
    title: name + (enabled ? " · Click or press Enter for connections" : " · Edit this expression in source"),
    onClick: open,
    onKeyDown(event) {
      if (direction === "input" && enabled && ["Delete", "Backspace"].includes(event.key)) {
        event.preventDefault();
        event.stopPropagation();
        actions.disconnect(id);
      } else if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        open(event);
      }
    },
  };
}

function DraftValue({ node, actions, documentVersion, port }) {
  const current = displayValue(port, node.values[port.id]);
  function save(field) {
    const raw = field.value.trim();
    field.value = current;
    try {
      const value = draftValue(port, raw);
      if (displayValue(port, value) !== current) actions.changeDraft("editDraft", node, { input: port.id, value }, documentVersion);
    } catch (error) {
      actions.report(error.message);
    }
  }
  return <input className={"nodrag nopan nowheel " + (port.components ? "vector-field" : "scalar")}
    title={port.components ? port.label + " · " + current + " · Enter " + port.components + " numbers" : undefined}
    aria-label={node.label + " · " + port.label} defaultValue={current} maxLength={120}
    onFocus={event => { actions.select(node, "inline"); event.target.select(); }}
    onClick={event => event.stopPropagation()}
    onKeyDown={event => {
      event.stopPropagation();
      if (event.nativeEvent.isComposing) return;
      if (event.key === "Escape" || event.key === "Enter") {
        event.preventDefault();
        if (event.key === "Escape") event.target.value = current;
        else save(event.currentTarget);
        event.target.blur();
        event.currentTarget.closest(".node")?.focus({ preventScroll: true });
      }
    }} onBlur={event => save(event.currentTarget)} />;
}

export function ResultName({ value = "", label, save }) {
  function commit(field) {
    const next = field.value.trim();
    field.value = value;
    if (next !== value) save(next);
  }
  return <input className="nodrag nopan nowheel result-field" aria-label={label + " · Result name"}
    spellCheck={false} maxLength={96} placeholder="Name result…" defaultValue={value}
    title={value ? "Rename " + value + " · Enter to apply" : "Optional local GLSL name · Enter to apply"}
    onClick={e => e.stopPropagation()} onDoubleClick={e => e.stopPropagation()} onFocus={e => e.target.select()}
    onBlur={e => commit(e.currentTarget)} onKeyDown={e => {
      e.stopPropagation();
      if (e.nativeEvent.isComposing || !["Escape", "Enter"].includes(e.key)) return;
      e.preventDefault();
      if (e.key === "Escape") e.currentTarget.value = value;
      else commit(e.currentTarget);
      e.currentTarget.blur();
    }} />;
}

export function CardTitle({ node, actions, title, collapsed }) {
  const { label, description } = node.annotation || {};
  return <strong title={label ? label + " · " + title : undefined}>
    {description && <button className="nodrag node-note" title={description} aria-label="Open node description"
      onDoubleClick={event => event.stopPropagation()}
      onClick={event => { event.stopPropagation(); actions.inspect(node, true); }}>
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" aria-hidden="true">
        <path d="M2 2.5h12v9H7L3 14v-2.5H2zM5 5.5h6M5 8.5h4" />
      </svg>
    </button>}
    {label || title}{collapsed ? " ▸" : ""}
  </strong>;
}

export function DraftCard({ data, selected, isConnectable }) {
  const { node, actions, documentVersion, index } = data;
  const { op } = node;
  const channels = data.color && op.inputs.slice(0, 3).map(p => node.values[p.id] ?? p.default);
  const from = useConnection(c => c.fromNode?.id);
  const output = useConnection(c => c.fromHandle?.id);
  return <div className={"node draft" + (node.issues.length ? " needs-input" : "")} data-glsl={cardType(data)} data-node={node.id} data-label={node.label} data-kind="draft"
    role="group" aria-label={[node.annotation?.label, node.label, "draft"].filter(Boolean).join(" ")} aria-pressed={selected} tabIndex={selected ? 0 : -1}
    onClick={event => actions.click(node, event)} onKeyDown={event => {
      if (event.target !== event.currentTarget) return;
      if (event.key === "Enter") event.currentTarget.querySelector("input, .source")?.focus();
      else actions.keyboard(event, node, index);
    }}>
    <div className="caption">{node.issues.length ? "Draft · Repair input" : "Draft" + (op.stage !== "any" ? " · " + op.stage : "")}
      <button className="nodrag" aria-label="Discard draft"
        onClick={event => { event.stopPropagation(); actions.changeDraft("discard", node); }}>×</button></div>
    <CardTitle node={node} actions={actions} title={node.label} />
    {op.inputs.map((port, i) => {
      const id = node.id + ":" + port.id;
      const link = node.links[port.id];
      const stale = link?.documentVersion != null && link.documentVersion !== documentVersion;
      const top = 62 + i * 26;
      return <React.Fragment key={port.id}>
        {!op.constant && <Handle type="target" id={id} position={Position.Left} isConnectableStart={false}
          data-input={port.id} style={{ top }} isConnectable={isConnectable}
          className={from && actions.valid(from, id, documentVersion, undefined, output) ? "compatible" : ""}
          {...socketProps(actions, node, "input", id, port.label, port.type, isConnectable)} />}
        <div className="port" data-paired={i < op.outputs.length && (op.outputs.length > 1 || port.components) || undefined} data-glsl={port.type} data-drop-input={op.constant ? undefined : id} style={{ top }}>
          <span>{port.label}</span>
          {link ? <button className="unlink nodrag" aria-label={"Disconnect " + port.label}
            title={link.missing ? "Repair " + link.missing + " or restore the default" : "Disconnect " + port.label}
            onClick={event => {
              event.stopPropagation();
              if (link.missing) actions.portMenu(node.id, "input", id, "Repair " + link.missing);
              else actions.changeDraft("unwireDraft", node, { input: port.id });
            }}>
            {link.missing ? "Repair " + link.missing : stale ? "Stale" : link.output.toUpperCase()} ×</button> : (port.type === "float" && port.default !== "time") || port.components
            ? <DraftValue key={node.revision} {...data} port={port} /> : <code>{port.default === "0.0" ? port.type : port.default}</code>}
        </div>
      </React.Fragment>;
    })}
    {op.outputs.map((port, i) => <React.Fragment key={port.id}>
      <span className="out" data-glsl={port.type} title={port.label + " · " + port.type} style={{ top: 62 + 26 * i }}>{port.label}</span>
      <Handle type="source" id={port.id} position={Position.Right} style={{ top: 62 + 26 * i }} isConnectable={isConnectable}
        isConnectableEnd={false} {...socketProps(actions, node, "output", port.id, port.label, port.type, isConnectable)} />
    </React.Fragment>)}
    {channels && <label className="color-row nodrag nopan" onClick={event => event.stopPropagation()}>
      <input type="color" aria-label="Draft RGB" value={rgb(channels)} onChange={event => {
        const values = recolor(channels, event.currentTarget.value);
        if (values.some(v => v != null)) actions.changeDraft("editDraft", node, { rgb: values }, documentVersion);
      }} /> RGB
    </label>}
    {canNameDraft(op)
      ? <ResultName key={node.revision} label={node.label} value={node.resultName}
        save={text => actions.changeDraft("nameDraft", node, { text }, documentVersion)} />
      : <small>Connect to write GLSL</small>}
  </div>;
}

// Highlight only the visible excerpt. Copy and navigation use the full host range.
function snippet(text) {
  const excerpt = text.slice(0, 8192);
  const tokens = /(\/\/[^\n]*|\/\*[\s\S]*?\*\/|\b(?:float|number|vec[234]|mat[234]|extern|uniform|return|void|bool|Image|if|else|for|int|const)\b|\b[A-Za-z_]\w*(?=\s*\()|\b\d+(?:\.\d*)?(?:[eE][+-]?\d+)?)/g;
  return excerpt.split(tokens).map((token, i, parts) => {
    if (i % 2 === 0) return token;
    const kind = token.startsWith("/") ? "comment" : /^\d/.test(token) ? "number"
      : /^\s*\(/.test(parts[i + 1]) ? "function" : "type";
    return <span key={i} className={"glsl-" + kind}>{token}</span>;
  });
}

export function CodeCard({ data, isConnectable }) {
  const { target, text, pinned, collapsed, actions, waiting, port, connected, blocked, stagePreview } = data;
  const hasSource = !!(stagePreview?.declaration || target?.range) && !waiting;
  const canCopy = !!(stagePreview || text) && !waiting && !data.error;
  const enabled = isConnectable && !blocked;
  const from = useConnection(c => c.fromNode?.id);
  const output = useConnection(c => c.fromHandle?.id);
  const message = waiting ? "Updating…" : data.error || (target?.kind === "draft" ? "Connect an output to preview its GLSL"
    : pinned ? "Source unavailable" : "Connect an output or select a shader node");
  return <section className="node code-card" data-glsl={stagePreview?.type || port?.type} aria-label="Code Preview" tabIndex={0}>
    <div className="code-header">
      <strong>{stagePreview ? "Stage wire · " + stagePreview.name : "Code Preview"}</strong>
      <span>{stagePreview ? stagePreview.type : hasSource ? "L" + (target.range.start.line + 1) : "GLSL"}</span>
      <button className="nodrag" disabled={!connected && !pinned && !hasSource}
        aria-pressed={pinned || connected} onClick={actions.pin}>{connected ? "Disconnect" : pinned ? "Unpin" : "Pin"}</button>
      <button className="nodrag" aria-label={collapsed ? "Expand preview" : "Collapse preview"}
        onClick={actions.collapse}>{collapsed ? "+" : "−"}</button>
      <button className="nodrag" aria-label="Remove preview" onClick={actions.close}>×</button>
    </div>
    <Handle type="target" id={data.input} position={Position.Left} style={{ top: 53 }}
      isConnectable={enabled} isConnectableStart={false}
      className={from && actions.valid(from, data.input, data.documentVersion, undefined, output) ? "compatible" : ""}
      {...socketProps(actions, data, "input", data.input, "Preview", port?.type || "any", enabled)} />
    <div className="code-ports">
      <span>In</span><span>{stagePreview ? "Interpolated · not recomputed per pixel"
        : port ? [port.label, port.type].filter(Boolean).join(" · ") : "Connect a value"}</span>
      <button className="nodrag" title="Frame preview branch (F)" aria-keyshortcuts="F"
        disabled={!data.canFrame} onClick={actions.frame}>Frame branch</button>
      <span>Out</span>
    </div>
    <Handle type="source" id="out" position={Position.Right} style={{ top: 53 }}
      isConnectable={enabled && !!port} isConnectableEnd={false}
      {...socketProps(actions, data, "output", "out", "Pass through", port?.type || "any", enabled && !!port)} />
    {!collapsed && stagePreview && <div className="stage-preview nodrag nopan nowheel" tabIndex={0}>
      {[["Vertex expression", stagePreview.write], ["Shared declaration", stagePreview.declaration], ["Pixel read" + (stagePreview.readCount > 1 ? " (1 of " + stagePreview.readCount + ")" : ""), stagePreview.read]].map(([label, part]) =>
        part && <div key={label} className="stage-preview-part">
          <div className="stage-preview-head">
            <span>{label}</span>
            <button onClick={() => actions.send("source", { id: part.id })}>L{part.line + 1}</button>
          </div>
          <pre>{snippet(part.text)}</pre>
        </div>)}
      {stagePreview.diagnostics?.length > 0 && <ul className="varying-diagnostics">
        {stagePreview.diagnostics.map((d, i) => <li key={i}>
          <strong>{d.label || "Validator"}</strong> {d.text}{" "}
          <button onClick={() => actions.send("source", { id: d.node.id })}>L{d.line + 1}</button>
        </li>)}
      </ul>}
      <div className="controls nodrag">
        <button onClick={() => actions.send("copySnippet", { stageIds: [stagePreview.write?.id, stagePreview.declaration?.id, stagePreview.read?.id].filter(Boolean) })}>Copy Snippet</button>
        <button disabled={!stagePreview.read} onClick={() => actions.send("source", { id: stagePreview.read.id })}>Open Source</button>
        <button disabled={waiting} onClick={() => actions.send("copyGLSL")}>Copy GLSL</button>
      </div>
    </div>}
    {!collapsed && !stagePreview && <>
      <pre className="nodrag nopan nowheel" tabIndex={0}>{canCopy ? snippet(text) : message}
        {canCopy && text.length > 8192 && "… (excerpt)"}</pre>
      <div className="controls nodrag">
        <button disabled={!canCopy} onClick={() => actions.send("copySnippet", target)}>Copy Snippet</button>
        <button disabled={!hasSource} onClick={() => actions.send("source", target)}>Open Source</button>
        <button disabled={waiting} onClick={() => actions.send("copyGLSL")}>Copy GLSL</button>
      </div>
    </>}
  </section>;
}
