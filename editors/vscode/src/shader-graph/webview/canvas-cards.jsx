import React from "react";
import { Handle, Position } from "@xyflow/react";
import { floatValue } from "../drafts";

export function DraftCard({ data, selected, isConnectable }) {
  const { node, actions, documentVersion, index } = data;
  function save(field) {
    const raw = field.value.trim();
    field.value = node.value;
    try {
      const value = floatValue(raw);
      if (value !== node.value) actions.changeDraft("editDraft", node, { value }, documentVersion);
    } catch (error) {
      actions.report(error.message);
    }
  }
  return <div className="node draft" data-node={node.id} data-label={node.label} data-kind="draft"
    role="group" aria-label={node.label + " draft"} aria-pressed={selected} tabIndex={selected ? 0 : -1}
    onClick={() => actions.select(node)} onKeyDown={event => {
      if (event.target !== event.currentTarget) return;
      if (event.key === "Enter") event.currentTarget.querySelector("input").focus();
      else if (event.key === "Delete" || event.key === "Backspace") actions.changeDraft("discard", node);
      else actions.keyboard(event, node, index);
    }}>
    <div className="caption">Draft<button className="nodrag" aria-label="Discard draft"
      onClick={event => { event.stopPropagation(); actions.changeDraft("discard", node); }}>×</button></div>
    <strong>{node.label}</strong>
    <div className="port" style={{ top: 62 }}>
      <span>{node.input}</span>
      <input key={node.revision} className="nodrag nopan nowheel scalar"
        aria-label={node.label + " · " + node.input} defaultValue={node.value} maxLength={120}
        onFocus={event => { actions.select(node, "inline"); event.target.select(); }}
        onClick={event => event.stopPropagation()}
        onKeyDown={event => {
          event.stopPropagation();
          if (event.nativeEvent.isComposing) return;
          if (event.key === "Escape" || event.key === "Enter") {
            event.preventDefault();
            if (event.key === "Escape") event.target.value = node.value;
            else save(event.currentTarget);
            event.target.blur();
            event.currentTarget.closest(".node")?.focus({ preventScroll: true });
          }
        }} onBlur={event => save(event.currentTarget)} />
    </div>
    <span className="out">float</span>
    <Handle type="source" position={Position.Right} style={{ top: 62 }} isConnectable={isConnectable}
      isConnectableEnd={false} title="Drag to a float input to write GLSL" />
    <small>Connect to write GLSL</small>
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

export function CodeCard({ data }) {
  const { target, text, pinned, collapsed, actions, waiting } = data;
  const hasSource = !!target?.range && !waiting;
  const message = waiting ? "Updating…" : target?.kind === "draft" ? "Connect to write GLSL"
    : pinned ? "Source unavailable" : "Select a shader node";
  return <section className="node code-card" aria-label="Code Preview" tabIndex={0}>
    <div className="code-header">
      <strong>Code Preview</strong>
      <span>{hasSource ? "L" + (target.range.start.line + 1) : "GLSL"}</span>
      <button className="nodrag" disabled={!pinned && !hasSource}
        aria-pressed={pinned} onClick={actions.pin}>{pinned ? "Unpin" : "Pin"}</button>
      <button className="nodrag" aria-label={collapsed ? "Expand preview" : "Collapse preview"}
        onClick={actions.collapse}>{collapsed ? "+" : "−"}</button>
      <button className="nodrag" aria-label="Remove preview" onClick={actions.close}>×</button>
    </div>
    {!collapsed && <>
      <pre className="nodrag nopan nowheel" tabIndex={0}>{hasSource ? snippet(text) : message}
        {hasSource && text.length > 8192 && "… (excerpt)"}</pre>
      <div className="controls nodrag">
        <button disabled={!hasSource} onClick={() => actions.send("copySnippet", target)}>Copy Snippet</button>
        <button disabled={!hasSource} onClick={() => actions.send("source", target)}>Open Source</button>
        <button disabled={waiting} onClick={() => actions.send("copyGLSL")}>Copy GLSL</button>
      </div>
    </>}
  </section>;
}
