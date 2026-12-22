"use strict";
const { causalTraceNodes } = require("./causal-trace");

const compareKeys = new Intl.Collator(undefined, { numeric: true }).compare;

function shortValue(value) {
  if (typeof value === "number" && Number.isFinite(value)) return String(Number.isInteger(value) ? value : Number(value.toPrecision(6)));
  const text = typeof value === "string" ? JSON.stringify(value) : String(value);
  return text.length > 64 ? text.slice(0, 61) + "…" : text;
}
function tableSummary(value) {
  const keys = Object.keys(value);
  if (keys.length >= 2 && keys.length <= 4 && keys.every(key => ["x", "y", "z", "w"].includes(key) && typeof value[key] === "number")) {
    return keys.map(key => `${key} ${shortValue(value[key])}`).join(" · ");
  }
  return `${keys.length} ${keys.length === 1 ? "field" : "fields"}`;
}
function row(prefix, key, label, value, tooltip) {
  return { id: `${prefix}/${key}`, label, description: shortValue(value), tooltip: tooltip || `${label}: ${String(value)}` };
}
function duration(seconds) {
  if (typeof seconds !== "number") return "Never";
  if (seconds < 1) return "Just now";
  if (seconds < 60) return `${Math.floor(seconds)}s ago`;
  return `${Math.floor(seconds / 60)}m ago`;
}

function valueNodes(value, prefix, depth = 0) {
  if (!value || typeof value !== "object" || depth >= 8) return [];
  return Object.keys(value).slice(0, 128).sort(compareKeys).map(key => {
    const child = value[key];
    const nested = child !== null && typeof child === "object";
    return { id: `${prefix}/${encodeURIComponent(key)}`, label: key,
      description: nested ? tableSummary(child) : shortValue(child),
      tooltip: nested ? undefined : `${key}: ${typeof child === "string" ? JSON.stringify(child) : String(child)}`,
      children: nested ? valueNodes(child, `${prefix}/${encodeURIComponent(key)}`, depth + 1) : undefined };
  });
}

// Compare only serialized state, never runtime references or volatile age counters.
function storeNodes(data, prefix, previous) {
  const nodes = valueNodes(data, prefix);
  const state = nodes.find(node => node.label === "state");
  if (state && previous?.state && data.state && typeof data.state === "object") {
    state.children = changedValueNodes(data.state, previous.state, `${prefix}/state`);
  }
  return nodes;
}

function changedValueNodes(current, previous, prefix, depth = 0) {
  if (depth >= 8) return [];
  const keys = [...new Set([...Object.keys(current || {}), ...Object.keys(previous || {})])].slice(0, 128);
  return keys.sort(compareKeys).map(key => {
    const present = Object.hasOwn(current || {}, key), wasPresent = Object.hasOwn(previous || {}, key);
    const value = present ? current[key] : previous[key], old = previous?.[key];
    const nested = value !== null && typeof value === "object";
    const children = nested ? changedValueNodes(present ? value : {}, wasPresent && old && typeof old === "object" ? old : {}, `${prefix}/${encodeURIComponent(key)}`, depth + 1) : undefined;
    const change = !present ? "removed" : !wasPresent ? "added" : nested
      ? (old === null || typeof old !== "object" || children.some(child => child.change) ? "changed" : undefined)
      : !Object.is(value, old) ? "changed" : undefined;
    const summary = nested ? tableSummary(value) : shortValue(value);
    return { id: `${prefix}/${encodeURIComponent(key)}`, label: key, change, children,
      description: `${summary}${change ? ` · ${change}` : ""}`,
      icon: change ? (change === "added" ? "diff-added" : change === "removed" ? "diff-removed" : "diff-modified") : undefined,
      tooltip: change === "changed" && !nested ? `Previous: ${old !== null && typeof old === "object" ? "[table]" : String(old)}\nCurrent: ${String(value)}` : nested ? undefined : `${key}: ${typeof value === "string" ? JSON.stringify(value) : String(value)}` };
  });
}


function presentObject(object, prefix, previous) {
  const data = object.data;
  const details = [];
  let summary, children;
  if (data.unavailable) return { summary: "Unavailable", children: valueNodes(data, prefix), details };
  switch (object.kind) {
    case "stores": {
      children = data.state && typeof data.state === "object"
        ? (previous?.state && typeof previous.state === "object"
          ? changedValueNodes(data.state, previous.state, prefix + "/state")
          : valueNodes(data.state, prefix + "/state"))
        : (Object.hasOwn(data, "state") ? [row(prefix, "state", "Value", data.state)] : []);
      const changed = children.filter(node => node.change).length;
      const causal = causalTraceNodes(data.state, prefix);
      if (causal) children.unshift(causal);
      const fieldCount = data.state && typeof data.state === "object" ? Object.keys(data.state).length : children.length;
      summary = `${fieldCount} ${fieldCount === 1 ? "field" : "fields"}${changed ? ` · ${changed} changed` : ""}`;
      for (const [key, label] of [["updates", "Updates"], ["subscribers", "Subscribers"], ["watchers", "Field watchers"]]) {
        if (data[key] !== undefined) details.push(row(prefix, key, label, data[key]));
      }
      if (data.secondsSinceUpdate !== undefined) details.push({ id: prefix + "/secondsSinceUpdate", label: "Last update", description: duration(data.secondsSinceUpdate), tooltip: `Seconds since successful set/update: ${data.secondsSinceUpdate}` });
      if (data.watcherLimitReached) details.push({ id: prefix + "/watcherLimitReached", label: "Watcher count sampled", description: `${data.watcherKeysSampled} keys`, icon: "info" });
      if (data.history && typeof data.history === "object") {
        const history = Object.values(data.history).filter(update => update && typeof update === "object").sort((a, b) => b.sequence - a.sequence).slice(0, 20);
        details.push({ id: prefix + "/history", label: "Recent updates", description: `${history.length} of 20`, children: history.map(update => ({
        id: `${prefix}/history/${update.sequence}`,
        label: `${update.operation === "set" ? "Set" : "Update"} #${update.sequence}`,
        description: duration(update.secondsAgo),
        tooltip: `State after ${update.operation}: ${update.state}${update.truncated ? " (truncated)" : ""}`,
        })) });
      }
      break;
    }
    case "resources": {
      const resources = Object.values(data.resources || {}).filter(item => item && typeof item === "object");
      summary = data.closed ? "Closed" : `${data.sampled ?? resources.length}${data.limited ? "+" : ""} loaded`;
      children = resources.map((resource, index) => {
        const parameters = Object.values(resource.parameters || {}).join(", ");
        const owners = Object.values(resource.ownerNames || {}).join(", ");
        const id = `${prefix}/resource/${resource.id ?? index}`;
        return { id, label: String(resource.path), description: `${resource.kind}${parameters ? ` (${parameters})` : ""} · ${resource.owners} owner(s)`,
          icon: "file-media", children: [
            row(id, "owners", "Owners", owners),
            row(id, "sharing", "Storage", resource.shared ? "Shared" : "Independent instances"),
          ] };
      });
      if (data.revision !== undefined) details.push(row(prefix, "revision", "Revision", data.revision));
      if (data.limited) details.push({ id: prefix + "/limited", label: "Resource sample limited", description: "64 records", icon: "info" });
      break;
    }
    case "pools":
      summary = `${data.active ?? "?"} active · ${data.available ?? "?"} available`;
      children = [["active", "Active"], ["available", "Available"], ["capacity", "Capacity"]].filter(([key]) => data[key] !== undefined).map(([key, label]) => row(prefix, key, label, data[key]));
      if (data.highWater !== undefined) details.push(row(prefix, "highWater", "Peak active", data.highWater, "Highest simultaneous active count since this pool was created"));
      if (data.failedReleases !== undefined) details.push(row(prefix, "failedReleases", "Rejected releases", data.failedReleases, "Calls to release that returned false"));
      break;
    case "states":
      summary = String(data.current ?? "Unknown state");
      children = [row(prefix, "current", "Current state", data.current ?? "Unknown")];
      if (data.transition) children.push(row(prefix, "transition", "Pending transition", data.transition));
      if (data.asyncState !== undefined) details.push(row(prefix, "asyncState", "Async phase", data.asyncState));
      break;
    case "signals": {
      const listeners = data.listeners && typeof data.listeners === "object" ? data.listeners : {};
      const count = Object.values(listeners).filter(value => typeof value === "number").reduce((sum, value) => sum + value, 0);
      summary = `${count}${Object.keys(listeners).some(key => key.startsWith("<")) ? "+" : ""} ${count === 1 ? "listener" : "listeners"} · ${data.emitted ?? 0} emitted`;
      const recent = Object.values(data.recent || {}).filter(event => event && typeof event === "object").sort((a, b) => b.sequence - a.sequence).slice(0, 20);
      children = [
        { id: prefix + "/listeners", label: "Listeners", description: String(count), children: valueNodes(listeners, prefix + "/listeners") },
        { id: prefix + "/recent", label: "Recent events", description: String(recent.length), children: recent.map((event, index) => ({ id: `${prefix}/recent/${event.sequence ?? index}`, label: String(event.name ?? "Unnamed event"), description: `#${event.sequence ?? "?"}`, tooltip: `Emission ${event.sequence ?? "?"} · newest first` })) },
      ];
      break;
    }
    case "ecs": {
      const entities = data.entities && typeof data.entities === "object" ? data.entities : {};
      const count = data.sampledEntities ?? Object.keys(entities).length;
      summary = `${count} ${count === 1 ? "entity" : "entities"} sampled`;
      children = valueNodes(entities, prefix + "/entities").map(node => ({ ...node, label: /^\d+$/.test(node.label) ? `Entity ${node.label}` : node.label, description: node.children ? `${node.children.length} ${node.children.length === 1 ? "component" : "components"}` : node.description }));
      break;
    }
    case "inputs": {
      const controls = data.controls && typeof data.controls === "object" ? data.controls : {};
      const pairs = data.pairs && typeof data.pairs === "object" ? data.pairs : {};
      const held = [...Object.values(controls), ...Object.values(pairs)]
        .filter(value => value && typeof value === "object" && value.down === true).length;
      summary = `${data.device || "none"} · ${held} held`;
      const inputRows = (items, category) => Object.entries(items).sort(([a], [b]) => compareKeys(a, b)).map(([name, value]) => {
        if (!value || typeof value !== "object") return row(prefix + "/" + category, name, name, value);
        const scalar = category === "controls" ? shortValue(value.value) : `${shortValue(value.x)}, ${shortValue(value.y)}`;
        const binding = category === "controls" ? value.sources : value.controls;
        const sources = typeof binding === "string" ? binding : Array.isArray(binding) ? binding.join(", ") : "";
        return { id: `${prefix}/${category}/${encodeURIComponent(name)}`, label: name,
          description: `${scalar}${value.down ? " · held" : ""}`,
          tooltip: `${name}: ${scalar}${sources ? `\n${category === "controls" ? "Sources" : "Controls"}: ${sources}` : ""}`,
          children: [row(prefix + "/" + category + "/" + name, "raw", "Raw", category === "controls" ? value.raw : `${shortValue(value.rawX)}, ${shortValue(value.rawY)}`),
            ...(sources ? [{ id: `${prefix}/${category}/${encodeURIComponent(name)}/bindings`, label: category === "controls" ? "Sources" : "Controls", description: sources }] : [])] };
      });
      children = [
        { id: prefix + "/controls", label: "Controls", description: String(Object.keys(controls).length), children: inputRows(controls, "controls") },
        { id: prefix + "/pairs", label: "Directional pairs", description: String(Object.keys(pairs).length), children: inputRows(pairs, "pairs") },
      ];
      if (data.pointer && typeof data.pointer === "object") children.push({ id: prefix + "/pointer", label: "Pointer", description: `${shortValue(data.pointer.x)}, ${shortValue(data.pointer.y)}`, children: valueNodes(data.pointer, prefix + "/pointer") });
      if (data.deadzone !== undefined) details.push(row(prefix, "deadzone", "Deadzone", data.deadzone));
      break;
    }
    case "behaviors": {
      const active = Object.values(data.active || {}).filter(value => typeof value === "string").slice(0, 64);
      const history = Object.values(data.history || {}).filter(value => value && typeof value === "object")
        .sort((a, b) => b.tick - a.tick).slice(0, 20);
      summary = `${data.lastStatus || "Not ticked"} · ${active.length}${data.limited ? "+" : ""} active nodes`;
      children = [{ id: prefix + "/active", label: "Active after last tick", description: String(active.length),
        tooltip: "Node paths are sampled runtime state, not static execution traces",
        children: active.map((value, index) => row(prefix + "/active", index, value, "active")) }];
      details.push(row(prefix, "ticks", "Ticks", data.ticks ?? 0));
      details.push(row(prefix, "steps", "Steps in last tick", data.steps ?? 0));
      if (data.limited) details.push({ id: prefix + "/limited", label: "Active path scan limited", description: "First 256 nodes", icon: "info" });
      details.push({ id: prefix + "/history", label: "Recent root results", description: `${history.length} of 20`,
        children: history.map(item => ({ id: `${prefix}/history/${item.tick}`, label: `Tick ${item.tick}`,
          description: `${item.status} · ${item.steps} steps`,
          tooltip: `Root result after tick ${item.tick}; no per-node outcome is inferred` })) });
      break;
    }
    case "dialogues": {
      if (data.actionHandle === true) {
        summary = `${data.status || "Unknown status"} · ${(data.ignoredResolve || 0) + (data.ignoredReject || 0)} ignored completions`;
        children = [
          row(prefix, "handleId", "Handle ID", data.handleId),
          row(prefix, "ignoredResolve", "Ignored resolves", data.ignoredResolve ?? 0),
          row(prefix, "ignoredReject", "Ignored rejections", data.ignoredReject ?? 0),
          row(prefix, "ignoredAfterCancel", "Ignored after cancellation", data.ignoredAfterCancel ?? 0),
          row(prefix, "cancellationFailed", "Cancellation callback failed", data.cancellationFailed === true),
        ];
        break;
      }
      summary = `${data.state || "Unknown state"}${data.nodeId ? ` · ${data.nodeId}` : ""}${data.suspended ? " · suspended" : ""}`;
      children = [];
      for (const [key, label] of [["nodeId", "Current node"], ["documentId", "Document"], ["issueCode", "Issue code"]]) {
        if (data[key] !== undefined) children.push(row(prefix, key, label, data[key]));
      }
      if (data.issue) children.push({ id: prefix + "/issue", label: "Runtime issue", children: valueNodes(data.issue, prefix + "/issue") });
      if (data.localization) {
        const localization = data.localization;
        const labels = { requested: "Requested locale", locale_fallback: "Locale fallback", source_fallback: "Authored-source fallback", unlocalized: "No resolver", unknown: "Unknown provenance" };
        const fields = Object.values(localization.fields || {}).slice(0, 64);
        children.push({ id: prefix + "/localization", label: "Translation provenance",
          description: `${localization.requestedLocale || "Unknown locale"}${localization.truncated ? " · truncated" : ""}`,
          children: fields.map((field, index) => ({ id: `${prefix}/localization/${index}`, label: String(field.field || "Field"),
            description: labels[field.status] || "Unknown provenance",
            children: valueNodes(field, `${prefix}/localization/${index}`) })) });
      }
      if (data.history) {
        const history = Object.values(data.history).filter(item => item && typeof item === "object").slice(0, 20);
        children.push({ id: prefix + "/history", label: "Sampled changes", description: `${history.length} retained · may miss intermediate states`,
          children: history.map(item => ({ id: `${prefix}/history/${item.sequence}`, label: `#${item.sequence} ${item.state || "Unknown state"}`,
            description: `${item.nodeId || "No node"}${item.issueCode ? ` · ${item.issueCode}` : ""}`,
            children: valueNodes(item, `${prefix}/history/${item.sequence}`) })) });
      }
      if (data.wait) children.push({ id: prefix + "/wait", label: "Wait", children: valueNodes(data.wait, prefix + "/wait") });
      if (data.action) children.push({ id: prefix + "/action", label: "Action", children: valueNodes(data.action, prefix + "/action") });
      for (const key of ["generation", "visit"]) {
        if (data[key] !== undefined) details.push(row(prefix, key, key === "visit" ? "Visit" : "Generation", data[key]));
      }
      break;
    }
    case "audio": {
      const buses = data.buses && typeof data.buses === "object" ? data.buses : {};
      const voices = Object.values(data.voices || {}).filter(value => value && typeof value === "object").slice(0, 64);
      const music = data.music && typeof data.music === "object" ? data.music : {};
      summary = `${data.activeVoices ?? 0} active voices · ${music.state || "no music"}`;
      children = [
        { id: prefix + "/buses", label: "Buses", description: String(Object.keys(buses).length),
          children: Object.entries(buses).sort(([a], [b]) => compareKeys(a, b)).map(([name, bus]) => ({
            id: `${prefix}/buses/${encodeURIComponent(name)}`, label: name,
            description: `${bus.activeVoices ?? 0} voices · gain ${shortValue(bus.gain)}${bus.muted ? " · muted" : ""}${bus.fading ? " · fading" : ""}`,
            children: valueNodes(bus, `${prefix}/buses/${encodeURIComponent(name)}`),
          })) },
        { id: prefix + "/voices", label: "Active voices", description: `${voices.length}${data.voicesLimited ? "+" : ""}`,
          children: voices.map((voice, index) => ({ id: `${prefix}/voices/${index}`, label: `${voice.cue || "Unnamed cue"} #${index + 1}`,
            description: `${voice.bus || "master"} · priority ${shortValue(voice.priority)}${voice.paused ? " · paused" : voice.stopping ? " · stopping" : ""}`,
            children: [row(`${prefix}/voices/${index}`, "volume", "Volume", voice.volume),
              row(`${prefix}/voices/${index}`, "pitch", "Pitch", voice.pitch)] })) },
        { id: prefix + "/music", label: "Music", description: String(music.state || "No scene"), children: valueNodes(music, prefix + "/music") },
      ];
      for (const [key, label] of [["started", "Started"], ["stolen", "Stolen"], ["rejected", "Rejected"], ["pooledVoices", "Pooled records"]]) {
        if (data[key] !== undefined) details.push(row(prefix, key, label, data[key]));
      }
      break;
    }
    default: children = valueNodes(data, prefix);
  }
  return { summary, children, details };
}
module.exports = { valueNodes, storeNodes, presentObject, shortValue, tableSummary };
