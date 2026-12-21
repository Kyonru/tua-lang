"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const { createMenu } = require("../../src/shader-graph/webview/connections");

// A stand-in for the few DOM features the wire menu uses. Like a browser, it
// delivers a dialog's close event later than the close itself; the test
// decides when.
class Element {
  constructor(tag) {
    this.tag = tag;
    this.children = [];
    this.listeners = new Map();
    this.classList = { add() {}, remove() {}, contains: () => false };
    this.style = { removeProperty() {} };
    this.textContent = "";
  }

  setAttribute() {}
  focus() {}
  append(...nodes) { this.children.push(...nodes); }
  replaceChildren(...nodes) { this.children = nodes; }
  contains(node) { return node === this || this.children.some(child => child.contains?.(node)); }
  querySelector(tag) { return this.all().find(node => node.tag === tag); }
  all() { return this.children.flatMap(child => [child, ...child.all()]); }

  addEventListener(type, listener, options) {
    const list = this.listeners.get(type) || [];
    list.push({ listener, once: options?.once });
    this.listeners.set(type, list);
  }

  removeEventListener(type, listener) {
    this.listeners.set(type, (this.listeners.get(type) || []).filter(entry => entry.listener !== listener));
  }

  dispatch(type) {
    for (const entry of [...(this.listeners.get(type) || [])]) {
      if (entry.once) this.removeEventListener(type, entry.listener);
      entry.listener({ target: this });
    }
  }
}

class Dialog extends Element {
  constructor() {
    super("dialog");
    this.open = false;
    this.pendingClose = 0;
  }

  showModal() { this.open = true; }

  close() {
    if (!this.open) return;
    this.open = false;
    this.pendingClose++;
  }

  deliverClose() {
    for (; this.pendingClose > 0; this.pendingClose--) this.dispatch("close");
  }
}

function withDocument(run) {
  const previous = global.document;
  let dialog;
  global.document = {
    createElement: tag => {
      if (tag !== "dialog") return new Element(tag);
      dialog = new Dialog();
      return dialog;
    },
    body: { append() {} },
  };
  try {
    return run(() => dialog);
  } finally {
    global.document = previous;
  }
}

function buttons(dialog, label) {
  return dialog.all().find(node => node.tag === "button" && node.textContent === label);
}

function preview(token) {
  return { action: "remove", references: ["Line 1 · cos"], drafts: 0, oldText: "cos(x)", newText: "0.0", token };
}

test("a late close event from a cancelled removal does not cancel the next preview", () => withDocument(dialogOf => {
  const menu = createMenu();
  const dialog = dialogOf();
  const confirmed = [];
  const cancelled = [];
  const confirm = token => confirmed.push(token);
  const cancel = token => cancelled.push(token);

  menu.removal(preview("cut"), confirm, cancel);
  buttons(dialog, "Cancel").onclick();
  // The next preview opens before the browser delivers the first close event.
  menu.removal(preview("delete"), confirm, cancel);
  dialog.deliverClose();
  assert.deepEqual(cancelled, []);
  assert.equal(dialog.open, true);

  buttons(dialog, "Delete").onclick();
  dialog.deliverClose();
  assert.deepEqual(confirmed, ["delete"]);
  assert.deepEqual(cancelled, ["cut"], "only the earlier preview is cancelled");
}));

test("closing a removal preview cancels it once", () => withDocument(dialogOf => {
  const menu = createMenu();
  const dialog = dialogOf();
  const cancelled = [];

  menu.removal(preview("only"), () => assert.fail("not confirmed"), token => cancelled.push(token));
  menu.close();
  dialog.deliverClose();
  dialog.showModal();
  dialog.close();
  dialog.deliverClose();
  assert.deepEqual(cancelled, ["only"]);
}));
