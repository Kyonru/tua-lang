"use strict";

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
        if (input?.type !== "float" || card.links[input.id]) throw Error("Choose an editable scalar.");
        card.values[input.id] = floatValue(message.value);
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

  wire({ from, output, target, input, epoch, documentVersion }, nodes) {
    this.check(epoch);
    const dest = this.items.get(target);
    const op = this.catalog.get(dest?.operation);
    const port = op?.inputs.find(p => p.id === input);
    const source = this.items.get(from);
    const authored = nodes.find(n => n.id === from);
    const def = this.catalog.get(source?.operation || authored?.socket?.love?.[0]);
    const type = def ? def.outputs.find(p => p.id === output)?.type
      : sourceOutputs(authored).find(p => p.id === output)?.type;
    if (!port || op.constant || type !== port.type) throw Error("Choose a matching socket.");
    if (def && def.stage !== "any" && op.stage !== "any" && def.stage !== op.stage) throw Error("Different shader stages.");
    const visited = new Set();
    const visit = id => {
      if (id === target) throw Error("This wire would create a cycle.");
      if (visited.has(id)) return;
      visited.add(id);
      for (const link of Object.values(this.items.get(id)?.links || {})) visit(link.from);
    };
    visit(from);
    dest.links[input] = source ? { from, output } : { from, output, documentVersion };
    dest.revision++;
    this.epoch++;
  }

  insertWire({ target, input, operation, epoch, documentVersion, x, y }, nodes) {
    this.check(epoch);
    const dest = this.items.get(target);
    const op = this.catalog.get(operation);
    const receiver = this.catalog.get(dest?.operation);
    const port = receiver?.inputs.find(p => p.id === input);
    const link = port && dest.links[input];
    if (!link?.from || (link.documentVersion != null && link.documentVersion !== documentVersion)) {
      throw Error("Choose a current draft wire.");
    }
    const stage = this.catalog.get(this.items.get(link.from)?.operation)?.stage
      || nodes.find(n => n.id === link.from)?.socket?.stage || "any";
    if (!op?.wireInput || op.outputs[0].type !== port.type ||
        (op.stage !== "any" && [stage, receiver.stage].some(s => s !== "any" && s !== op.stage))) {
      throw Error("Choose an operation matching this wire.");
    }
    // A subdivision keeps both validated endpoints, including the original
    // channel and document version. Publish only after both links are ready.
    const id = this.change({ type: "place", operation, x, y });
    this.items.get(id).links[op.wireInput] = link;
    dest.links[input] = { from: id, output: op.outputs[0].id };
    dest.revision++;
    return id;
  }

  proposal({ from, output, epoch, documentVersion, bridge }) {
    this.check(epoch);
    const nodes = new Map();
    const visit = id => {
      const card = this.items.get(id);
      if (!card || nodes.has(id)) return;
      const { operation, values } = card;
      const links = {};
      nodes.set(id, { id, operation, values, links });
      for (const [input, edge] of Object.entries(card.links)) {
        if (edge.missing) throw Error("Reconnect " + edge.missing + " on " + this.catalog.get(operation).title + " or disconnect it to use the default.");
        if (edge.documentVersion != null && edge.documentVersion !== documentVersion) {
          throw Error("Reconnect the stale source on " + this.catalog.get(operation).title + ".");
        }
        links[input] = { from: edge.from, output: edge.output };
        visit(edge.from);
      }
    };
    visit(from);
    return { root: { from, output }, nodes: [...nodes.values()], bridge };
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

function sourceOutputs(node) {
  if (node?.results?.length) return node.results.map((port, i) => ({
    id: i ? "result" + i : "out", type: port.type, label: port.label,
  }));
  const type = node?.socket?.type || node?.uniform?.type || node?.wire?.scalar;
  if (!type) return [];
  const ports = [{ id: "out", type: type === "number" ? "float" : type }];
  const channels = { vec2: ["x", "y", "xy", "yx"], vec3: ["x", "y", "z", "r", "g", "b"], vec4: ["r", "g", "b", "a"] };
  for (const id of channels[type] || []) ports.push({ id, label: id.toUpperCase(), type: id.length === 2 ? "vec2" : "float" });
  return ports;
}

module.exports = { Drafts, floatValue, sourceOutputs };
