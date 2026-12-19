"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const vm = require("node:vm");
const path = require("node:path");
const { buildSync } = require("esbuild");
const { createGraphViewport } = require("../../src/shared/graph-viewport");
function bundled(file) {
  const { outputFiles } = buildSync({ entryPoints: [path.resolve(__dirname, "../../src", file)], bundle: true, minify: true, platform: "node", format: "cjs", write: false });
  const context = { module: { exports: {} }, require };
  vm.runInNewContext(outputFiles[0].text, context);
  return context.module.exports;
}
test("graph viewport handles pinch zoom and single-pointer pan", () => {
  const previousDocument = global.document;
  const listeners = new Map();
  const stage = { style: {}, append() {} };
  const scroll = {
    clientWidth: 400, clientHeight: 300, scrollLeft: 100, scrollTop: 50,
    classList: { add() {}, remove() {} },
    addEventListener(name, listener) { listeners.set(name, listener); },
    getBoundingClientRect() { return { left: 0, top: 0 }; },
    setPointerCapture() {},
  };
  const content = { style: {}, before() {} };
  const event = (id, x, y) => ({ pointerId: id, pointerType: "touch", clientX: x, clientY: y,
    target: { closest: () => false }, preventDefault() {} });
  global.document = { createElement: () => stage };
  try {
    const viewport = createGraphViewport(scroll, content);
    viewport.setSize(800, 600);
    listeners.get("pointerdown")(event(1, 100, 100));
    listeners.get("pointerdown")(event(2, 200, 100));
    listeners.get("pointermove")(event(2, 300, 100));
    assert.equal(viewport.scale(), 2);
    listeners.get("pointerup")(event(2, 300, 100));
    const left = scroll.scrollLeft;
    listeners.get("pointermove")(event(1, 120, 100));
    assert.equal(scroll.scrollLeft, left - 20);
    assert.equal(stage.style.width, "1600px");
  } finally {
    global.document = previousDocument;
  }
});
test("minified sprite webviews preserve callable playback helpers", () => {
  const { spritePreviewRuntime } = bundled("love/sprite-preview/runtime.js");
  const script = spritePreviewRuntime([], "demo.tua");
  const helpers = script.slice(script.indexOf("const expandAnimationFrames ="), script.indexOf("function saveState()"));
  const result = vm.runInNewContext(helpers + '; ({frames: expandAnimationFrames({from:0,to:3,row:0}).length, playing:advancePlayback({playing:true,offset:0,elapsed:0},[0.1],false,0.2).playing})');
  assert.equal(result.frames, 4); assert.equal(result.playing, false);
});
test("minified graph webviews preserve helper closure dependencies", () => {
  const { stateMachinePreviewHtml, GRAPH_LAYOUT } = bundled("state-machines/template.js");
  const html = stateMachinePreviewHtml({ cspSource: "test" }, { source: "demo.tua", machines: [] });
  const restore = html.slice(html.indexOf("const restoreGraphState ="), html.indexOf("const restored ="));
  const begin = html.indexOf("const { statePastelHue, connectionRoutes");
  const helpers = html.slice(begin, html.indexOf("for (const [index, machine]", begin));
  const context = { config: GRAPH_LAYOUT };
  const result = vm.runInNewContext(restore + helpers + `
    const machine={initial:'idle',states:[{name:'idle'},{name:'run'}]};
    const edges=[{source:'idle',target:'run',transition:{event:'start'}}];
    const layout=stateLayout(machine,edges,config);
    ({states:layout.states.length,routes:layout.routes.length,hue:statePastelHue(0),selection:restoreGraphState({source:'demo'},null).selection.kind,path:orthogonalPath([{x:0,y:0},{x:20,y:20}])});`, context);
  assert.equal(result.states, 2); assert.equal(result.routes, 1);
  assert.equal(result.hue, 210); assert.equal(result.selection, "machine");
  assert.match(result.path, /^M /);
});


test("backward transitions remain inside the layout when the canvas stretches", () => {
  const { stateLayout, connectionGeometry, GRAPH_LAYOUT: config } = bundled("state-machines/template.js");
  const machine = {initial: "title", states: [{name: "title"}, {name: "playing"}, {name: "over"}]};
  const edges = [
    {source: "title", target: "playing", transition: {event: "play"}},
    {source: "playing", target: "over", transition: {event: "crash"}},
    {source: "over", target: "playing", transition: {event: "play"}},
  ];
  const layout = stateLayout(machine, edges, config);
  const rect = name => {
    const state = layout.states.find(state => state.name === name);
    return {left: state.x, right: state.x + config.nodeWidth, top: state.y,
      bottom: state.y + state.height, centerY: state.y + state.height / 2};
  };
  const geometry = height => connectionGeometry(edges[2], layout.routes[2],
    rect("over"), rect("playing"), layout, {height, width: layout.width}, config);
  const normal = geometry(layout.height);
  const stretched = geometry(layout.height + 800);
  assert.equal(layout.routes[2].kind, "backward");
  assert.equal(stretched.pathData, normal.pathData);
  assert.equal(stretched.labelY, normal.labelY);
  assert.ok(stretched.labelY > rect("over").bottom);
  assert.ok(stretched.points.every(point => point.y >= 0 && point.y < layout.height));
});

test("crowded state-machine routes keep distinct source and target ports", () => {
  const { stateLayout, connectionRoutes, connectionGeometry, GRAPH_LAYOUT: config } = bundled("state-machines/template.js");
  const machine = { initial: "idle", states: [{ name: "idle" }, { name: "run" }] };
  const edges = Array.from({ length: 9 }, (_, index) => ({
    source: "idle", target: "run", transition: { event: `event${index}` },
  }));
  const layout = stateLayout(machine, edges, config);
  assert.equal(new Set(layout.routes.map(route => route.sourceOffset)).size, edges.length);
  assert.equal(new Set(layout.routes.map(route => route.targetOffset)).size, edges.length);
  const rect = name => {
    const state = layout.states.find(item => item.name === name);
    return { left: state.x, right: state.x + config.nodeWidth, top: state.y,
      bottom: state.y + state.height, centerY: state.y + state.height / 2 };
  };
  const paths = edges.map((edge, index) => connectionGeometry(edge, layout.routes[index],
    rect("idle"), rect("run"), layout, layout, config).pathData);
  assert.equal(new Set(paths).size, edges.length);

  const converging = Array.from({ length: 9 }, (_, index) => ({
    source: `source${index}`, target: "run", transition: { event: `event${index}` },
  }));
  const depth = new Map([...converging.map(edge => [edge.source, 0]), ["run", 1]]);
  const incoming = connectionRoutes(converging, depth);
  assert.equal(new Set(incoming.map(route => route.targetOffset)).size, converging.length);
});

test("mixed state routes reserve separate tracks, clear cards and event labels", () => {
  const { stateLayout, connectionGeometry, GRAPH_LAYOUT: config } = bundled("state-machines/template.js");
  const names = ["idle", "loading", "playing", "paused", "saving", "over", "disconnected"];
  const machine = { initial: "idle", states: names.map(name => ({ name })) };
  const edges = [
    ["idle", "loading"], ["idle", "loading"], ["idle", "playing"],
    ["loading", "playing"], ["playing", "paused"], ["playing", "saving"],
    ["paused", "saving"], ["saving", "paused"], ["paused", "playing"],
    ["saving", "idle"], ["paused", "paused"], ["paused", "paused"],
    ["*", "over"], ["*", "saving"], ["playing", "playing"], ["over", "idle"],
    ["over", "paused"], ["disconnected", "idle"],
  ].map(([source, target], index) => ({ source, target, transition: { event: "event" + index } }));
  const layout = stateLayout(machine, edges, config);
  assert.deepEqual(layout, stateLayout(machine, edges, config), "layout is deterministic");
  const rectangles = new Map(layout.states.map(state => [state.name, {
    left: state.x, right: state.x + config.nodeWidth, top: state.y,
    bottom: state.y + state.height, centerY: state.y + state.height / 2,
  }]));
  const geometry = edges.map((edge, index) => ({
    ...connectionGeometry(edge, layout.routes[index], rectangles.get(edge.source), rectangles.get(edge.target), layout, layout, config),
    width: layout.routes[index].labelWidth,
  }));
  const segments = route => route.points.slice(1).map((end, index) => [route.points[index], end])
    .filter(([start, end]) => start.x !== end.x || start.y !== end.y);
  const overlap = (a, b, c, d) => Math.min(Math.max(a, b), Math.max(c, d)) - Math.max(Math.min(a, b), Math.min(c, d));
  function intersects([start, end], rectangle) {
    if (start.x === end.x) {
      return start.x > rectangle.left && start.x < rectangle.right &&
        overlap(start.y, end.y, rectangle.top, rectangle.bottom) > 0;
    }
    return start.y > rectangle.top && start.y < rectangle.bottom &&
      overlap(start.x, end.x, rectangle.left, rectangle.right) > 0;
  }
  const labelBox = route => ({
    left: route.labelX - route.width / 2, right: route.labelX + route.width / 2,
    top: route.labelY - 12, bottom: route.labelY + 12,
  });
  for (const [index, route] of geometry.entries()) {
    const label = labelBox(route);
    assert.ok(route.points.every(point => point.x >= 0 && point.x <= layout.width && point.y >= 0 && point.y <= layout.height));
    assert.ok(label.left >= 0 && label.right <= layout.width && label.top >= 0 && label.bottom <= layout.height);
    for (const rect of rectangles.values()) {
      assert.ok(segments(route).every(segment => !intersects(segment, rect)), "route avoids all state interiors");
    }
    for (const other of geometry.slice(index + 1)) {
      assert.ok(segments(route).every(segment => !intersects(segment, labelBox(other))), "unrelated wire clears label");
      assert.ok(segments(other).every(segment => !intersects(segment, label)), "unrelated wire clears label");
      assert.ok(Math.abs(route.labelX - other.labelX) >= (route.width + other.width) / 2 || Math.abs(route.labelY - other.labelY) >= 24,
        "event labels do not overlap");
      for (const [a, b] of segments(route)) {
        for (const [c, d] of segments(other)) {
          if (a.x === b.x && c.x === d.x && a.x === c.x) {
            assert.ok(overlap(a.y, b.y, c.y, d.y) <= 0, "vertical lanes never share a segment");
          }
          if (a.y === b.y && c.y === d.y && a.y === c.y) {
            assert.ok(overlap(a.x, b.x, c.x, d.x) <= 0, "horizontal lanes never share a segment");
          }
        }
      }
    }
  }
});
