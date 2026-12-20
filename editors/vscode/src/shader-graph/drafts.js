"use strict";

const { cleanDetails } = require("./node-details");
const { draftConstraints, stageMatches, insertionMatches } = require("./draft-constraints");

// View-only cards live for the shared TextDocument's lifetime. The server
// supplies signatures. Source endpoints expire on *any* document change.
function point({ x, y }) {
  if (![x, y].every(n => Number.isFinite(n) && Math.abs(n) <= 1e7)) throw Error("Invalid position.");
  return { x, y };
}

function floatValue(text) {
  if (typeof text !== "string" || text.length > 120 || !/^-?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$/.test(text)
      || !Number.isFinite(Math.fround(Number(text)))) throw Error("Enter a finite number such as 0.5.");
  return /[.eE]/.test(text) ? text : text + ".0";
}

// The catalog decides which inputs are numeric. Keep tuples as checked
// float spellings so a clipboard fragment cannot carry a GLSL expression.
function draftValue(port, text) {
  if (port?.type === "float") return floatValue(text);
  if (!port?.components || typeof text !== "string" || text.length > 120) throw Error("Choose a numeric input.");
  const lanes = text.trim().split(/\s*,\s*|\s+/);
  if (lanes.length !== port.components) throw Error("Enter " + port.components + " numbers separated by spaces or commas.");
  const value = lanes.map(floatValue).join(" ");
  if (value.length > 120) throw Error("Use a shorter vector value.");
  return value;
}

function displayValue(port, stored) {
  const value = stored ?? port.default;
  if (!port.components) return value;
  const lanes = value.split(" ");
  return (lanes.length === 1 ? Array(port.components).fill(value) : lanes)
    .map(lane => lane.replace(/\.0$/, "")).join(" ");
}

// A loose card needs a free input and output. For a connected card,
// bypass it only when every former consumer can keep its upstream value.
function draftMove(cards, card, op, version) {
  if (!op?.wireInput) return;
  const input = card.links[op.wireInput];
  const consumers = [];
  for (const other of cards) {
    for (const [port, link] of Object.entries(other.links)) {
      if (link.from === card.id) consumers.push({ other, port });
    }
  }
  if (!!input !== !!consumers.length || (input && (!input.from ||
      (input.documentVersion != null && input.documentVersion !== version)))) return;
  // A destination already feeding a secondary input would create a cycle.
  const blocked = new Set([card.id]);
  const byId = new Map(cards.map(c => [c.id, c]));
  function visit(id) {
    if (blocked.has(id)) return;
    blocked.add(id);
    for (const link of Object.values(byId.get(id)?.links || {})) visit(link.from);
  }
  for (const [port, link] of Object.entries(card.links)) {
    if (port !== op.wireInput) visit(link.from);
  }
  return { input, consumers, blocked };
}

// Remap from the original snapshot. Remember the old default even under
// a connected wire so disconnecting later restores the same value.
function remapInputs(card, source, target) {
  const values = {};
  const links = {};
  for (const [index, port] of source.entries()) {
    const next = target[index];
    if (card.links[port.id]) links[next.id] = card.links[port.id];
    const value = card.values[port.id] ?? port.default;
    if (value !== next.default || Object.hasOwn(card.values, port.id)) values[next.id] = value;
  }
  Object.assign(card, { links, values });
}

class Drafts {
  constructor() {
    this.items = new Map();
    this.next = 1;
    this.epoch = 0;
    this.catalog = new Map();
  }

  configure(operations) {
    this.catalog = new Map(operations.map(op => [op.id, op]));
  }

  get({ from, revision }) {
    const card = this.items.get(from);
    if (!card || card.revision !== revision) throw Error("The draft changed. Try again with its current value.");
    return card;
  }

  check(epoch) {
    if (epoch !== this.epoch) throw Error("The draft chain changed. Connect again.");
  }

  change(message) {
    if (message.type === "place") {
      const { operation } = message;
      const op = this.catalog.get(operation);
      if (!op?.outputs.length) throw Error("Choose an operation with a value output.");
      if (this.items.size >= 128) throw Error("Connect or discard some drafts first.");
      const id = "draft-" + this.next++;
      this.items.set(id, { id, operation, values: {}, links: {}, revision: 0, position: point(message) });
      this.epoch++;
      return id;
    }
    const card = this.get(message);
    const op = this.catalog.get(card.operation);
    const input = op.inputs.find(p => p.id === message.input);
    switch (message.type) {
      case "discard":
        return this.discard([card.id]);
      case "moveDraft":
        card.position = point(message);
        break;
      case "annotateDraft": {
        const next = cleanDetails(message.details);
        if (!next) throw Error("Invalid node details.");
        card.annotation = next.label || next.description ? next : undefined;
        break;
      }
      case "nameDraft": {
        const name = message.text;
        if (typeof name !== "string" || name && !/^[A-Za-z_]\w{0,95}$/.test(name)) throw Error("Enter a GLSL result name.");
        if (op.love || op.outputs.length !== 1 || !/^(float|vec[234])$/.test(op.outputs[0].type)) {
          throw Error("Name a single numeric result.");
        }
        if (name && [...this.items.values()].some(other => other !== card && other.resultName === name)) {
          throw Error("That draft result name is already in use.");
        }
        card.resultName = name || undefined;
        break;
      }
      case "swapDraft":
        if (!op.swappable) throw Error("Choose two compatible inputs.");
        remapInputs(card, op.inputs, [...op.inputs].reverse());
        break;
      case "replaceDraft": {
        const next = this.catalog.get(message.operation);
        if (!next || !op.replacements?.includes(next.id)) throw Error("Choose a compatible replacement.");
        remapInputs(card, op.inputs, next.inputs);
        card.operation = next.id;
        break;
      }
      case "editDraft":
        if (Array.isArray(message.rgb)) {
          if (!["vec3Constant", "vec4Constant"].includes(op.id) || message.rgb.length !== 3) {
            throw Error("Choose a vector constant for RGB.");
          }
          // Validate the complete gesture before updating any component.
          const changes = message.rgb.flatMap((value, i) =>
            value === null ? [] : [[op.inputs[i].id, floatValue(value)]]);
          Object.assign(card.values, Object.fromEntries(changes));
          break;
        }
        if (!input || card.links[input.id]) throw Error("Choose an unconnected numeric input.");
        card.values[input.id] = draftValue(input, message.value);
        break;
      case "unwireDraft":
        if (!input) throw Error("Choose a draft input.");
        delete card.links[input.id];
        break;
      default: throw Error("Unknown draft action.");
    }
    card.revision++;
    this.epoch++;
  }

  discard(ids) {
    const removed = new Set(ids);
    for (const id of removed) this.items.delete(id);
    for (const other of this.items.values()) {
      for (const [input, link] of Object.entries(other.links)) {
        if (removed.has(link.from)) {
          delete other.links[input];
          other.revision++;
        }
      }
    }
    this.epoch++;
  }

  constraints(nodes, documentVersion) {
    const cards = [...this.items.values()].map(card => ({ ...card, op: this.catalog.get(card.operation) }));
    return draftConstraints(cards, nodes, documentVersion);
  }

  wire({ from, output, target, input, epoch, documentVersion }, nodes) {
    this.check(epoch);
    const dest = this.items.get(target);
    const op = this.catalog.get(dest?.operation);
    const port = op?.inputs.find(p => p.id === input);
    const source = this.items.get(from);
    const authored = nodes.find(n => n.id === from);
    const outputs = source ? draftOutputs(this.catalog.get(source.operation)) : sourceOutputs(authored, this.catalog);
    const type = outputs.find(p => p.id === output)?.type;
    if (!port || op.constant || type !== port.type) throw Error("Choose a matching socket.");
    const trace = this.constraints(nodes, documentVersion);
    const origin = trace(from);
    if (origin.upstream.has(target)) throw Error("This wire would create a cycle.");
    if (!stageMatches(origin.stage, trace(target, input).stage)) throw Error("Different shader stages or stale inputs.");
    dest.links[input] = source ? { from, output } : { from, output, documentVersion };
    dest.revision++;
    this.epoch++;
  }

  transfer({ epoch, documentVersion, id, transfer }, nodes) {
    this.check(epoch);
    const { from, output, channel, inputs } = transfer;
    if (!Array.isArray(inputs) || !inputs.length || inputs.length > 64) throw Error("Choose 1 to 64 inputs.");
    // Validate the evolving DAG in isolation. Never publish a partially
    // rewired draft when a later destination is stale or would close a cycle.
    const copy = new Drafts();
    copy.catalog = this.catalog;
    copy.items = structuredClone(this.items);
    for (const [index, handle] of inputs.entries()) {
      const [target, input] = handle.split(":");
      const link = copy.items.get(target)?.links[input];
      try {
        if (!link || link.from !== id || link.output !== output ||
            (link.documentVersion != null && link.documentVersion !== documentVersion)) {
          throw Error("The original wire changed.");
        }
        copy.wire({ from, output: channel, target, input, epoch: copy.epoch, documentVersion }, nodes);
      } catch (error) {
        throw Error("Input " + (index + 1) + " (" + handle + ") — " + error.message);
      }
    }
    this.items = copy.items;
    this.epoch++;
  }

  movement(message) {
    this.check(message.epoch);
    const card = this.get(message);
    const op = this.catalog.get(card.operation);
    const move = draftMove([...this.items.values()], card, op, message.documentVersion);
    if (!move || move.blocked.has(message.target) || message.operation !== card.operation) {
      throw Error("Choose a movable draft on a different wire.");
    }
    return { ...move, card, op };
  }

  // When the moved operation enters GLSL, its old consumers remain drafts.
  // Only preserve inputs whose original source precedes the entire patch.
  // Re-resolve the channel on the acknowledged snapshot, never by ID alone.
  prepareBypass(move, nodes, version, start) {
    if (!move?.consumers.length) return;
    const saved = new Map();
    const seen = new Set();
    const visit = card => {
      if (seen.has(card.id)) return;
      seen.add(card.id);
      for (const link of Object.values(card.links)) {
        const edge = link.from === move.card.id ? move.input : link;
        const upstream = this.items.get(edge.from);
        if (upstream) {
          visit(upstream);
          continue;
        }
        if (edge.missing) continue;
        const node = nodes.find(n => n.id === edge.from);
        const type = sourceOutputs(node, this.catalog).find(p => p.id === edge.output)?.type;
        if (edge.documentVersion !== version || !type || !(node.end <= start)) {
          throw Error("Cannot keep the previous draft wire unchanged. Disconnect it before moving.");
        }
        saved.set(edge, { node, type });
      }
    };
    for (const { other } of move.consumers) visit(other);
    if (!saved.size) return;
    return (current, nextVersion) => {
      if (nextVersion !== version + 1) return;
      const updates = [];
      for (const [edge, { node, type }] of saved) {
        const matches = current.filter(n => n.start === node.start && n.end === node.end && n.kind === node.kind
          && n.socket?.love?.[0] === node.socket?.love?.[0]
          && n.socket?.love?.[1] === node.socket?.love?.[1]
          && sourceOutputs(n, this.catalog).some(p => p.id === edge.output && p.type === type));
        if (matches.length !== 1) return;
        updates.push([edge, matches[0].id]);
      }
      for (const [edge, from] of updates) Object.assign(edge, { from, documentVersion: nextVersion });
      this.epoch++;
    };
  }

  bypass(move) {
    for (const { other, port } of move.consumers) {
      other.links[port] = move.input;
      other.revision++;
    }
  }

  insertWire(message, nodes) {
    const { target, input, operation, epoch, documentVersion, x, y } = message;
    this.check(epoch);
    const dest = this.items.get(target);
    const op = this.catalog.get(operation);
    const receiver = this.catalog.get(dest?.operation);
    const port = receiver?.inputs.find(p => p.id === input);
    const link = port && dest.links[input];
    if (!link?.from || (link.documentVersion != null && link.documentVersion !== documentVersion)) {
      throw Error("Choose a current draft wire.");
    }
    const trace = this.constraints(nodes, documentVersion);
    if (!op?.wireInput || op.outputs[0].type !== port.type ||
        !insertionMatches(op, trace(link.from).stage, trace(target, input).stage, trace, message.from)) {
      throw Error("Choose an operation matching this wire.");
    }
    // A subdivision keeps both validated endpoints, including the original
    // channel and document version. Publish only after both links are ready.
    let id;
    if (message.from != null) {
      const move = this.movement(message);
      if (link.from === message.from) throw Error("Choose a different wire.");
      move.card.position = point(message);
      this.bypass(move);
      id = move.card.id;
      move.card.revision++;
      this.epoch++;
    } else {
      id = this.change({ type: "place", operation, x, y });
    }
    this.items.get(id).links[op.wireInput] = link;
    dest.links[input] = { from: id, output: op.outputs[0].id };
    dest.revision++;
    return id;
  }

  proposal({ from, output, epoch, documentVersion, bridge, operation }, move) {
    this.check(epoch);
    if (!move && operation != null) {
      const op = this.catalog.get(operation);
      if (from != null || bridge || !op?.outputs.some(p => p.id === output)) throw Error("Choose a valid palette output.");
      // A direct drop uses the same server-checked defaults as a new draft,
      // without ever publishing or consuming a temporary canvas card.
      const id = "draft-palette";
      return { root: { from: id, output }, nodes: [{ id, operation, values: {}, links: {} }] };
    }
    const nodes = new Map();
    const visit = id => {
      const card = this.items.get(id);
      if (!card || nodes.has(id)) return;
      const { operation, values } = card;
      const links = {};
      nodes.set(id, { id, operation, values, links, ...(card.resultName ? { resultName: card.resultName } : {}) });
      for (const [input, edge] of Object.entries(card.links)) {
        if (move && card === move.card && input === move.op.wireInput) continue;
        if (edge.missing) throw Error("Reconnect " + edge.missing + " on " + this.catalog.get(operation).title + " or disconnect it to use the default.");
        if (edge.documentVersion != null && edge.documentVersion !== documentVersion) {
          throw Error("Reconnect the stale source on " + this.catalog.get(operation).title + ".");
        }
        links[input] = { from: edge.from, output: edge.output };
        visit(edge.from);
      }
    };
    visit(from);
    const trackOrigins = [...nodes.keys()].some(id => this.items.get(id).annotation);
    return { root: { from, output }, nodes: [...nodes.values()], bridge,
      ...(move && { insert: true }), ...(trackOrigins && { trackOrigins: true }) };
  }

  consume(chain) {
    // Keep upstream cards that still feed another disconnected draft.
    const consumed = new Set(chain.nodes.map(n => n.id));
    const retain = id => {
      if (!consumed.delete(id)) return;
      for (const link of Object.values(this.items.get(id).links)) retain(link.from);
    };
    for (const card of this.items.values()) {
      if (!consumed.has(card.id)) for (const link of Object.values(card.links)) retain(link.from);
    }
    for (const id of consumed) this.items.delete(id);
    this.epoch++;
  }
}

function sourceOutputs(node, catalog) {
  if (catalog && node?.socket?.love) return catalog.get(node.socket.love[0])?.outputs || [];
  if (node?.results?.length > 1 || node?.results?.length && !node.socket) return node.results.map((port, i) => ({
    id: i ? "result" + i : "out", type: port.type, label: port.label,
  }));
  const type = node?.socket?.type || node?.uniform?.type || node?.wire?.scalar || node?.macroType;
  if (!type) return [];
  const ports = [{ id: "out", type: type === "number" ? "float" : type, ...(node.results?.length ? { label: node.results[0].label } : {}) }];
  const channels = { vec2: ["x", "y", "xy", "yx"], vec3: ["x", "y", "z", "r", "g", "b"], vec4: ["r", "g", "b", "a", "rgb"] };
  for (const id of channels[type] || []) ports.push({ id, label: id.toUpperCase(), type: id.length === 1 ? "float" : "vec" + id.length });
  return ports;
}

// Preserve the primary output and the catalog's explicit multi-result
// signatures. A single vector can also feed a component directly.
function draftOutputs(op) {
  const [port] = op.outputs;
  if (op.love || op.outputs.length !== 1 || !/^vec[234]$/.test(port.type)) return op.outputs;
  return [port, ...vectorChannels(port.type)];
}

function vectorChannels(type) {
  return sourceOutputs({ socket: { type } }).slice(1)
    .filter(p => p.type === "float" && (type !== "vec3" || "xyz".includes(p.id)) || p.id === "rgb");
}

module.exports = { draftOutputs, vectorChannels, Drafts, draftMove, floatValue, draftValue, displayValue, sourceOutputs };
