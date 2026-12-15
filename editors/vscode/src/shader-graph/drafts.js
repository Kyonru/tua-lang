"use strict";

// View-only cards live for the shared TextDocument's lifetime.
const operations = new Map([
  ["float", { title: "Float Constant", input: "Value", glyph: "1.0" }],
  ["sin", { title: "Sine", input: "Angle", glyph: "sin" }],
  ["cos", { title: "Cosine", input: "Angle", glyph: "cos" }],
]);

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
  }

  get({ from, revision }) {
    const card = this.items.get(from);
    if (!card || card.revision !== revision) throw Error("The draft changed. Try again with its current value.");
    return card;
  }

  change(message) {
    if (message.type === "place") {
      const { operation } = message;
      if (!operations.has(operation)) throw Error("Choose Sine, Cosine or Float Constant.");
      if (this.items.size >= 128) throw Error("Connect or discard some drafts first.");
      const id = "draft-" + this.next++;
      this.items.set(id, { id, operation, value: "0.0", revision: 0, position: point(message) });
      return id;
    }
    const card = this.get(message);
    if (message.type === "discard") this.items.delete(card.id);
    else {
      if (message.type === "moveDraft") card.position = point(message);
      else if (message.type === "editDraft") card.value = floatValue(message.value);
      else throw Error("Unknown draft action.");
      card.revision++;
    }
  }
}

module.exports = { Drafts, operations, floatValue };
