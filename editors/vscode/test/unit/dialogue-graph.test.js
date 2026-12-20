"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const { dialogueGraphLayout, dialogueGraph } = require("../../src/dialogue/graph");

const range = { start: { line: 1, character: 0 }, end: { line: 1, character: 4 } };
const sections = ["start", "branch", "done", "unused"].map(label => ({ label, range, lines: [] }));
const route = (section, target, kind = "choice") => ({ section, target, kind, range });

test("map preserves cycles, parallel routes, disconnected nodes and source order", () => {
  const routes = [route(0, "branch"), route(0, "branch", "fallback"), route(1, "start", "branchFalse"), route(1, "branch", "branchTrue")];
  const graph = dialogueGraphLayout({ sections, routes });
  assert.deepEqual(graph.nodes.map(node => node.label), ["start", "branch", "done", "unused"]);
  assert.equal(graph.edges.length, 4);
  for (const node of graph.nodes) {
    const endpoints = [
      ...node.outgoing.map(edge => edge.start),
      ...node.incoming.map(edge => edge.end),
    ];
    assert.equal(new Set(endpoints).size, endpoints.length, "every port on a card is distinct");
  }
  assert.ok(graph.nodes[1].x > graph.nodes[0].x, "forward routes lead to the next column");
  for (const edge of graph.edges) {
    assert.ok(edge.start >= graph.nodes[edge.section].y);
    assert.ok(edge.start < graph.nodes[edge.section].y + graph.nodes[edge.section].height);
    assert.ok(edge.end >= graph.nodes[edge.targetIndex].y);
    assert.ok(edge.end < graph.nodes[edge.targetIndex].y + graph.nodes[edge.targetIndex].height);
  }
  assert.notEqual(graph.edges[3].start, graph.edges[3].end, "self-connection has separate endpoints");
  for (const [index, edge] of graph.edges.entries()) {
    for (const other of graph.edges.slice(index + 1).filter(other => other.x === edge.x && other.outerY === undefined && edge.outerY === undefined)) {
      assert.ok(Math.max(edge.start, edge.end) < Math.min(other.start, other.end) ||
        Math.max(other.start, other.end) < Math.min(edge.start, edge.end), "reused lanes have non-overlapping routes");
    }
  }
  assert.equal(graph.edges[2].label, "branch → start: Condition false");
  assert.equal(graph.omitted, 0);
});

test("map excerpts preserve rich styles, escape literal markup and stay bounded", () => {
  const richSections = [
    { label: "start", range, lines: [{ text: "Hello <world>", rich: [
      { text: "Hello ", marks: [] },
      { text: "<world>", marks: ["em", "style:underline"] },
      { text: "", marks: [], annotation: "Pause 1s" },
    ], choices: [{ text: "Stay", rich: [{ text: "Stay", marks: ["style:thought"] }] }] }] },
    { label: "end", range, lines: [
      { text: "A".repeat(180), rich: [{ text: "A".repeat(180), marks: ["em"] }] },
      { text: "[em]literal[/em]" },
    ] },
  ];
  const typography = { base: "body.ttf", lines: [["character.ttf"]], styleFonts: { underline: "style.ttf" }, resources: ["body.ttf", "character.ttf", "style.ttf"].map(font => ({ font, uri: "resource:" + font })) };
  const graph = dialogueGraphLayout({ sections: richSections, typography, routes: [{ ...route(0, "end"), line: 0, choice: 0 }] });
  const excerpt = graph.nodes[0].excerpts[0];
  assert.equal(excerpt.text, "Hello <world>");
  assert.equal(excerpt.fontClass, "dialogue-font-1");
  assert.equal(graph.edges[0].fontClass, "dialogue-font-0");
  assert.match(excerpt.richHtml, /dialogue-font-2/);
  assert.match(excerpt.richHtml, /<strong><span class="rich-style rich-underline dialogue-font-2"[^>]*>&lt;world&gt;<\/span><\/strong>/);
  assert.doesNotMatch(excerpt.richHtml, /Pause|<world>/);
  assert.match(graph.edges[0].richHtml, /class="rich-style rich-thought"/);
  assert.equal(graph.edges[0].label, "start → end: Stay");
  assert.equal(graph.nodes[1].excerpts[0].richHtml, "<strong>" + "A".repeat(160) + "</strong>…");
  assert.equal(graph.nodes[1].excerpts[1].text, "[em]literal[/em]");
  assert.equal(graph.nodes[1].excerpts[1].richHtml, undefined);
});

test("branching columns keep connection segments outside every card", () => {
  const routes = [route(0, "branch"), route(0, "done"), route(1, "unused"), route(2, "unused"),
    route(3, "start"), route(0, "unused"), route(2, "done")];
  const graph = dialogueGraphLayout({ sections, routes });
  for (const edge of graph.edges) {
    const [, startX, startY, ...commands] = edge.path.split(" ");
    let x = Number(startX);
    let y = Number(startY);
    for (let i = 0; i < commands.length; i += 2) {
      const nextX = commands[i] === "H" ? Number(commands[i + 1]) : x;
      const nextY = commands[i] === "V" ? Number(commands[i + 1]) : y;
      for (const node of graph.nodes) {
        const crosses = Math.max(x, nextX) > node.x && Math.min(x, nextX) < node.x + 320 &&
          Math.max(y, nextY) > node.y && Math.min(y, nextY) < node.y + node.height;
        assert.equal(crosses, false, "connection does not run through " + node.label);
      }
      x = nextX;
      y = nextY;
    }
  }
});

test("map bounds nodes/routes and does not invent unresolved destinations", () => {
  const many = Array.from({ length: 41 }, (_, i) => ({ label: `node${i}`, range, lines: [] }));
  const routes = [route(0, "node40"), route(40, "node0"), route(0, "missing"), ...Array.from({ length: 81 }, () => route(0, "node1"))];
  const graph = dialogueGraphLayout({ sections: many, routes });
  assert.equal(graph.nodes.length, 40);
  assert.equal(graph.edges.length, 80);
  assert.equal(graph.omitted, 4);
  assert.deepEqual(graph.edges.map(edge => edge.routeIndex), Array.from({ length: 80 }, (_, index) => index + 3), "drawable routes retain their original compiler indices");
  const duplicateBeyondLimit = [...many.slice(0, 40), many[1]];
  assert.equal(dialogueGraphLayout({ sections: duplicateBeyondLimit, routes: [route(0, "node1")] }).edges.length, 0);
  assert.equal(dialogueGraphLayout({ sections: [sections[0], sections[0]], routes: [route(0, "start")] }).edges.length, 0);
});

test("non-overlapping routes reuse lanes and all route types keep source ownership", () => {
  const kinds = ["choice", "fallback", "wait", "branchTrue", "branchFalse", "actionSuccess", "actionFailure"];
  const graph = dialogueGraphLayout({ sections, routes: [route(0, "start"), route(2, "done")] });
  assert.equal(graph.edges[0].x, graph.edges[1].x);
  const linked = [];
  const view = dialogueGraph({ sections, routes: kinds.map(kind => route(0, "done", kind)) }, (label, source) => {
    linked.push({ label, source });
    return "source link";
  }, "", source => {
    linked.push({ label: "Source", source });
    return linked.length - 1;
  });
  assert.equal(linked.length, sections.length + kinds.length);
  assert.ok(linked.every(link => link.source === range));
  assert.match(view.script, /Action succeeds/);
  assert.match(view.script, /Action fails/);
  assert.match(view.script, /After wait/);
  assert.match(view.html, /aria-label="Map route source links"/);
  assert.equal(dialogueGraph(null, () => {}).html, "");
});

test("saved layout follows stable section identities through renames and reordering", () => {
  const { sectionKey, normalizeLayout, arrangedGraph } = require("../../src/dialogue/graph-layout");
  const renamed = { label: "renamed", lines: [{ id: "dialogue.start" }] };
  const key = sectionKey(renamed);
  const layout = normalizeLayout([
    { key, x: 180, y: 95, group: " Harbor ", color: "#467DA8" },
    { key: "label:invalid", x: Infinity, y: 0, color: "invalid" },
  ]);
  assert.deepEqual(layout, [{ key, x: 180, y: 95, group: "Harbor", color: "#467da8" }]);
  const nodes = [
    { id: "0", position: { x: 0, y: 0 }, width: 320, height: 120, data: { key: "label:other" } },
    { id: "1", position: { x: 400, y: 0 }, width: 320, height: 120, data: { key } },
  ];
  const graph = arrangedGraph(nodes, [], layout);
  assert.deepEqual(graph.nodes.find(node => node.id === "1").position, { x: 180, y: 95 });
  assert.equal(graph.nodes.find(node => node.id === "1").data.color, "#467da8");
  const group = graph.nodes.find(node => node.type === "dialogueGroup");
  assert.equal(group.data.label, "Harbor");
  assert.deepEqual(group.position, { x: 168, y: 59 });
  assert.deepEqual(nodes[1].position, { x: 400, y: 0 });
});

test("manual route rails follow choice identities and retain attached endpoints", () => {
  const { routeLayoutKey, normalizeLayout, routedDialogueEdge, arrangedGraph } = require("../../src/dialogue/graph-layout");
  const section = { label: "start", lines: [{ id: "hello", choices: [{ id: "yes" }, { id: "no" }] }] };
  const key = routeLayoutKey(section, { kind: "choice", line: 0, choice: 0 });
  section.lines[0].choices.reverse();
  assert.equal(routeLayoutKey(section, { kind: "choice", line: 0, choice: 1 }), key);
  const geometry = { sx: 320, sy: 100, tx: 600, ty: 180, targetLeft: true, sourceX: 400, targetX: 400, middleY: 140 };
  const routing = { sourceX: 430, targetX: 520, middleY: -120 };
  const layout = normalizeLayout([{ key, routing }, { key: "route:invalid", routing: { ...routing, middleY: Infinity } }]);
  assert.deepEqual(layout, [{ key, routing }]);
  assert.equal(routedDialogueEdge(geometry, routing).path, "M 320 100 H 430 V -120 H 520 V 180 H 600");
  const clamped = routedDialogueEdge(geometry, { sourceX: 0, middleY: 60, targetX: 900 });
  assert.deepEqual(clamped.routing, { sourceX: 332, middleY: 60, targetX: 588 });
  const nodes = [
    { id: "0", position: { x: 0, y: 0 }, width: 320, height: 200, data: { key: "line:hello" } },
    { id: "1", position: { x: 600, y: 0 }, width: 320, height: 200, data: { key: "label:done" } },
  ];
  const edges = [{ source: "0", target: "1", targetHandle: "entry-left", data: {
    routeKey: key, geometry, routing: { sourceX: 400, targetX: 400, middleY: 140 }, number: 1, sourceOffset: 100, targetOffset: 180, path: "automatic",
  } }];
  const routed = arrangedGraph(nodes, edges, layout);
  assert.equal(routed.edges[0].data.manual, true);
  assert.equal(routed.bounds.y, -140);
  assert.equal(arrangedGraph(nodes, edges, []).edges[0].data.path, "automatic");
  const moved = arrangedGraph(nodes, edges, [...layout, { key: "line:hello", x: 100, y: 50 }]);
  assert.match(moved.edges[0].data.path, /^M 420 150 H 432/);
  assert.match(moved.edges[0].data.path, /V 180 H 600$/);
});

test("acyclic shortcuts advance to joins and loopbacks occupy a separate outer band", () => {
  const labels = ["start", "A", "B", "C", "X", "Y", "Z", "end"];
  const sections = labels.map(label => ({ label, range, lines: [] }));
  const routes = [
    route(0, "A"), route(0, "B"), route(0, "C"),
    route(1, "X"), route(1, "Y"), route(1, "Z"),
    route(2, "Z"), route(3, "Y"), route(4, "end"), route(5, "end"), route(6, "end"),
    route(0, "end"), route(7, "start"),
  ];
  const graph = dialogueGraphLayout({ sections, routes });
  assert.equal(graph.nodes[7].column, 3, "shortcut does not pull the join into an earlier layer");
  assert.ok(graph.nodes[6].y < graph.nodes[5].y, "order converging branches to reduce crossings");
  const shortcut = graph.edges[11];
  const loop = graph.edges[12];
  assert.ok(shortcut.outerY < Math.min(...graph.nodes.map(node => node.y)));
  assert.ok(loop.outerY > Math.max(...graph.nodes.map(node => node.y + node.height)));
  assert.equal(shortcut.targetSide, "left");
  assert.equal(loop.targetSide, "right");
  for (const node of graph.nodes) {
    const ports = node.incoming.map(edge => edge.end).sort((a, b) => a - b);
    assert.ok(ports.every((y, i) => i === 0 || y - ports[i - 1] >= 18), "numbered input pins have room");
  }
  assert.deepEqual(dialogueGraphLayout({ sections, routes }), graph, "automatic routing is reproducible");
});
