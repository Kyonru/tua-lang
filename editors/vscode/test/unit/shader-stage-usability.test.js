"use strict";

// M13 usability: stage wire cards explain what each action does, why an action
// is unavailable, and never offer an edit the server would refuse.

const assert = require("node:assert/strict");
const test = require("node:test");
const { varyingCard, varyingGroup, stagePreview } = require("../../src/shader-graph/webview/varyings");

class FakeElement {
  constructor(tag) {
    this.tagName = tag.toUpperCase();
    this.children = [];
    this.dataset = {};
    this.attributes = {};
    this.className = "";
    this.title = "";
    this.disabled = false;
    this.hidden = false;
    this.ownText = undefined;
  }
  set textContent(value) {
    this.ownText = String(value);
    this.children = [];
  }
  get textContent() {
    return (this.ownText ?? "") + this.children.map(c => typeof c === "string" ? c : c.textContent).join("");
  }
  append(...items) {
    this.children.push(...items);
  }
  setAttribute(name, value) {
    this.attributes[name] = String(value);
  }
  getAttribute(name) {
    return this.attributes[name];
  }
  *walk() {
    for (const child of this.children) {
      if (typeof child === "string") continue;
      yield child;
      yield* child.walk();
    }
  }
  all(predicate) {
    return [...this.walk()].filter(predicate);
  }
  buttons() {
    return this.all(el => el.tagName === "BUTTON");
  }
  button(label) {
    return this.buttons().find(b => b.textContent === label);
  }
}

function withDocument(run) {
  const previous = global.document;
  global.document = {
    createElement: tag => new FakeElement(tag),
    // Disclosure icons come from <template> elements in the real webview.
    getElementById: () => ({ content: { cloneNode: () => new FakeElement("svg") } }),
  };
  try {
    return run();
  } finally {
    global.document = previous;
  }
}

const at = (id, line, extra = {}) => ({ id, range: { start: { line, character: 4 } }, ...extra });

function graph(rows) {
  return {
    documentVersion: 7,
    nodes: [at("decl", 1), at("write", 6), at("read-a", 13), at("read-b", 14)],
    varyings: rows,
  };
}

const linked = {
  name: "meshUV",
  types: ["vec2"],
  declarations: [0],
  writes: [1],
  reads: [2, 3],
  unresolved: [],
  route: [5, "out"],
  expression: "gradient",
};

test("an owned stage wire explains interpolation and every action it offers", () => {
  withDocument(() => {
    const calls = [];
    const card = varyingCard(linked, graph([linked]), () => {}, {
      manage: (kind, row, extra) => calls.push([kind, row.name, extra?.read]),
      follow: index => calls.push(["follow", index]),
      selectWire: name => calls.push(["select", name]),
    });
    assert.match(card.textContent, /Interpolated across stages · gradient \(not recomputed per pixel\)/);
    for (const label of ["Rename…", "Producer…", "Select wire", "Remove…"]) {
      assert(card.button(label), "offers " + label);
    }
    const follow = card.all(el => el.dataset.follow);
    assert.deepEqual(follow.map(el => el.dataset.follow), ["writes", "reads", "reads"]);
    assert(follow.every(el => /unfolds hidden stage/.test(el.title)), "Follow says it unfolds a folded stage");
    const replace = card.all(el => el.dataset.replaceRead);
    assert.deepEqual(replace.map(el => el.dataset.replaceRead), ["read-a", "read-b"]);
    assert(replace.every(el => el.title === "Replace only this pixel read"));
    // Removing is refused until every read is gone, and the reason is visible.
    const remove = card.button("Remove…");
    assert.equal(remove.disabled, true);
    assert.equal(remove.title, "Replace or remove all 2 pixel read(s) first");
    // Source links name the site and its exact location for screen readers.
    const links = card.all(el => el.dataset.site);
    assert.deepEqual(links.map(el => el.title), [
      "Declaration · meshUV · 2:5",
      "Vertex writes · meshUV · 7:5",
      "Pixel reads · meshUV · 14:5",
      "Pixel reads · meshUV · 15:5",
    ]);
    replace[1].onclick();
    follow[0].onclick();
    card.button("Select wire").onclick();
    assert.deepEqual(calls, [["replaceRead", "meshUV", "read-b"], ["follow", 1], ["select", "meshUV"]]);
  });
});

test("an unused varying can be removed and has no wire to select", () => {
  withDocument(() => {
    const unused = { ...linked, reads: [] };
    const card = varyingCard(unused, graph([unused]), () => {}, { manage: () => {}, selectWire: () => {} });
    assert.equal(card.button("Remove…").disabled, false);
    assert.equal(card.button("Select wire"), undefined);
  });
});

test("hand-written, conditional and LÖVE varyings stay read-only with a reason", () => {
  withDocument(() => {
    const cases = [
      [{ ...linked, route: undefined, conditional: true }, /Conditional · check each branch \(edit in GLSL\)/],
      [{ ...linked, declarations: [0, 0] }, /Ambiguous declaration \(edit in GLSL\)/],
      [{ ...linked, unresolved: [3] }, /Has helper or ambiguous references \(edit in GLSL\)/],
      [{ ...linked, name: "VaryingColor", engine: true, declarations: [], writes: [] }, /Provided by LÖVE/],
    ];
    for (const [row, reason] of cases) {
      const card = varyingCard(row, graph([row]), () => {}, { manage: () => {}, follow: () => {}, selectWire: () => {} });
      assert.match(card.textContent, reason);
      for (const label of ["Rename…", "Producer…", "Remove…", "Select wire", "Replace…"]) {
        assert.equal(card.button(label), undefined, row.name + " must not offer " + label);
      }
    }
  });
});

test("every stage control has a visible or accessible name", () => {
  withDocument(() => {
    const pixelOnly = { ...graph([linked]), canAddVertex: true, stageLink: { sources: [], inputs: [] } };
    const group = varyingGroup(pixelOnly, () => {}, "", new Set(), () => {}, () => {}, () => {}, () => {}, () => {});
    const buttons = group.buttons();
    assert(buttons.length > 8);
    for (const button of buttons) {
      assert((button.textContent || button.getAttribute("aria-label") || "").trim(), "unnamed button");
    }
    assert(group.button("Add vertex stage…"), "offer a vertex entry on a pixel-only shader");
    assert.match(group.textContent, /Preview adding a standard position\(\) entry before editing it\./);
  });
});

test("Controls search finds the vertex-stage offer and filters varyings", () => {
  withDocument(() => {
    const pixelOnly = { ...graph([linked]), canAddVertex: true };
    const search = query => varyingGroup(pixelOnly, () => {}, query, new Set(), () => {}, () => {}, () => {}, () => {});
    assert(search("vertex").button("Add vertex stage…"));
    assert(search("meshuv").all(el => el.dataset.varying === "meshUV").length);
    assert.equal(search("no such thing"), undefined);
  });
});

test("Code Preview shows whole statements for the write, declaration and chosen read", () => {
  const sourceText = "varying vec2 meshUV;\nvoid main() { meshUV = gradient; vec2 a = meshUV; vec2 b = meshUV + uv; }";
  const span = text => [sourceText.indexOf(text), sourceText.indexOf(text) + text.length];
  const node = (id, kind, text, parent, line = 0) => {
    const [start, end] = span(text);
    return { id, kind, parent, start, end, range: { start: { line, character: 0 } } };
  };
  const nodes = [
    node("decl", "declaration", "varying vec2 meshUV;"),
    node("decl-name", "identifier", "meshUV;", 0),
    node("write-stmt", "expression_statement", "meshUV = gradient;", undefined, 1),
    node("assign", "assignment_expression", "meshUV = gradient", 2, 1),
    node("write", "identifier", "meshUV = gradient", 3, 1),
    node("a", "local_declaration", "vec2 a = meshUV;", undefined, 1),
    node("read-a", "identifier", "meshUV; vec2 b", 5, 1),
    node("b", "local_declaration", "vec2 b = meshUV + uv;", undefined, 1),
    node("sum", "binary_expression", "meshUV + uv", 7, 1),
    node("read-b", "identifier", "meshUV + uv", 8, 1),
  ];
  const row = { ...linked, declarations: [1], writes: [4], reads: [6, 9] };
  const wire = { label: "meshUV", data: { varying: "meshUV", write: 4, read: 9 } };
  const preview = stagePreview({ nodes, sourceText, varyings: [row] }, wire);
  assert.equal(preview.write.text, "meshUV = gradient;");
  assert.equal(preview.declaration.text, "varying vec2 meshUV;");
  assert.equal(preview.read.text, "vec2 b = meshUV + uv;", "the selected wire's read, not the first one");
  assert.equal(preview.readCount, 2);
  assert.equal(preview.type, "vec2");
  assert.equal(stagePreview({ nodes, sourceText, varyings: [] }, wire), undefined);
});
