"use strict";

// M14B–M14C: LÖVE draw state, eye-toggle availability and layout-only
// preview visibility. The WebGL path is covered by the shader-preview suite.

const assert = require("node:assert/strict");
const test = require("node:test");
const state = require("../../src/shader-graph/webview/preview/love-state");
const { previewable } = require("../../src/shader-graph/webview/preview/controller");
const { cleanPreviews } = require("../../src/shader-graph/preview-layout");

test("blend modes follow LÖVE 11.5 setBlendMode, including alphamultiply", () => {
  assert.deepEqual(state.blendState("alpha"), {
    equation: "FUNC_ADD", srcRGB: "SRC_ALPHA", dstRGB: "ONE_MINUS_SRC_ALPHA", srcA: "ONE", dstA: "ONE_MINUS_SRC_ALPHA",
  });
  assert.equal(state.blendState("alpha", "premultiplied").srcRGB, "ONE");
  assert.deepEqual(state.blendState("add"), { equation: "FUNC_ADD", srcRGB: "SRC_ALPHA", dstRGB: "ONE", srcA: "ZERO", dstA: "ONE" });
  assert.equal(state.blendState("subtract").equation, "FUNC_REVERSE_SUBTRACT");
  assert.equal(state.blendState("screen").dstRGB, "ONE_MINUS_SRC_COLOR");
  assert.equal(state.blendState("replace").srcRGB, "SRC_ALPHA");
  for (const mode of ["multiply", "lighten", "darken"]) {
    assert.throws(() => state.blendState(mode), /premultiplied alpha/);
    assert.ok(state.blendState(mode, "premultiplied"));
  }
  assert.throws(() => state.blendState("glow"), /Unknown LÖVE blend mode/);
});

test("screen and canvas targets flip love_PixelCoord like Shader::updateScreenParams", () => {
  assert.deepEqual(state.screenSize(96, 64), [96, 64, -1, 64]);
  assert.deepEqual(state.screenSize(96, 64, "canvas"), [96, 64, 1, 0]);
});

test("the projection puts (0, 0) at the top-left corner", () => {
  const m = state.orthographic(200, 100);
  const apply = (x, y) => [m[0] * x + m[4] * y + m[12], m[1] * x + m[5] * y + m[13]];
  assert.deepEqual(apply(0, 0), [-1, 1]);
  assert.deepEqual(apply(200, 100), [1, -1]);
  assert.deepEqual(state.multiply(m, state.IDENTITY), m);
  // A Canvas stores the image bottom-up: (0, 0) maps to the bottom row.
  const c = state.orthographic(200, 100, "canvas");
  const canvasAt = (x, y) => [c[0] * x + c[4] * y + c[12], c[1] * x + c[5] * y + c[13]];
  assert.deepEqual(canvasAt(0, 0), [-1, -1]);
  assert.deepEqual(canvasAt(200, 100), [1, 1]);
});

test("sprites are LÖVE draw() quads with texcoords, white vertex colors and quad regions", () => {
  const quad = state.sprite(32, 16);
  assert.equal(quad.length, 4 * 12);
  assert.deepEqual([...quad.slice(0, 12)], [0, 0, 0, 1, 0, 0, 0, 0, 1, 1, 1, 1]);
  // LÖVE's Quad goes down the left side first, as gl_VertexID shows.
  assert.deepEqual([...quad.slice(12, 16)], [0, 16, 0, 1]);
  assert.deepEqual([...quad.slice(36, 40)], [32, 16, 0, 1]);
  const region = state.sprite(8, 8, [0.5, 0, 0.5, 0.25]);
  assert.deepEqual([...region.slice(4, 6)], [0.5, 0]);
  assert.deepEqual([...region.slice(40, 42)], [1, 0.25]);
});

test("a quad and size give draw()'s scale and texture region", () => {
  const { placement, quadFrom } = state;
  assert.deepEqual(placement([128, 64], undefined, "fill", 256), { width: 256, height: 256, region: [0, 0, 1, 1] });
  assert.deepEqual(placement([128, 64], undefined, "native", 256), { width: 128, height: 64, region: [0, 0, 1, 1] });
  // A number is the longest side of the quad, so its shape is kept.
  assert.deepEqual(placement([128, 64], [32, 16, 32, 16], "64", 256), { width: 64, height: 32, region: [0.25, 0.25, 0.25, 0.25] });
  assert.deepEqual(placement([8192, 4096], undefined, "native", 256), { width: 2048, height: 1024, region: [0, 0, 1, 1] });
  assert.deepEqual(placement([4096, 1], undefined, "16", 256).height, 1);
  assert.equal(quadFrom(["", " ", "", ""], [128, 64]), undefined);
  assert.deepEqual(quadFrom(["32", "", "", ""], [128, 64]), [32, 0, 96, 64]);
  assert.deepEqual(quadFrom(["-8", "4", "256", "0"], [128, 64]), [-8, 4, 256, 60]);
  assert.deepEqual(quadFrom(["200", "", "", ""], [128, 64]), [200, 0, 1, 64]);
  assert.deepEqual([1, 2, 3, 128, 902, 0].map(state.powerOfTwo), [true, true, false, true, false, false]);
});

test("vertex values offer previews unless position() is ambiguous", () => {
  const { calledFrom, effectMembers } = require("../../src/shader-graph/webview/preview/members");
  const fn = (id, name) => ({ id, function: { name } });
  const nodes = [
    fn("tone", "tone"), { id: "warm", parent: 0 },
    fn("shade", "shade"), { id: "lifted", parent: 2, callee: 0 },
    fn("grow", "grow"), { id: "more", parent: 4 },
    fn("idle", "idle"), { id: "unused", parent: 6 },
    fn("position", "position"), { id: "move", parent: 8, callee: 4 }, { id: "bend", parent: 8, callee: 2 },
    fn("effect", "effect"), { id: "statement", parent: 11 }, { id: "call", parent: 12, callee: 2 },
  ];
  assert.deepEqual([...calledFrom(nodes, 11)], [11, 2, 0]);
  const one = effectMembers(nodes);
  for (const id of ["call", "lifted", "warm", "unused", "more", "move", "bend"]) assert(one.has(id), id);
  const two = effectMembers([...nodes, fn("position2", "position"), { id: "other", parent: 14 }]);
  for (const id of ["call", "lifted", "warm", "unused"]) assert(two.has(id), id);
  for (const id of ["more", "move", "bend", "other"]) assert(!two.has(id), id);
  // Without effect() there is nothing to draw.
  assert.equal(effectMembers(nodes.slice(0, 11)).size, 0);
});

test("a preview mesh extends the sprite's vertices and diagonal", () => {
  const { grid, sprite, translation, multiply, orthographic } = require("../../src/shader-graph/webview/preview/love-state");
  const region = [0.25, 0.5, 0.5, 0.25];
  const one = grid(40, 20, region, 1);
  assert.deepEqual([...one.vertices], [...sprite(40, 20, region)]);
  assert.deepEqual([...one.triangles], [0, 1, 2, 2, 1, 3]);
  const many = grid(32, 32, undefined, 32);
  assert.equal(many.vertices.length / 12, 33 * 33);
  assert.equal(many.triangles.length, 32 * 32 * 6);
  assert.equal(Math.max(...many.triangles), 33 * 33 - 1);
  // Nine ruled rows and nine columns, each following every vertex.
  assert.equal(many.lines.length, 2 * 9 * 32 * 2);
  // A margin moves the mesh without changing its own coordinates.
  const matrix = multiply(orthographic(48, 48), translation(8, 8));
  assert(Math.abs(matrix[12] - (8 / 24 - 1)) < 1e-9 && Math.abs(matrix[13] - (1 - 8 / 24)) < 1e-9);
});

test("only vertex previews leave the sprite's 4 corners by default", () => {
  const { meshCells, meshNote } = require("../../src/shader-graph/webview/preview/controller");
  assert.deepEqual([meshCells("auto", false), meshCells("auto", true), meshCells("1", true), meshCells("32", false)], [1, 16, 1, 32]);
  assert.equal(meshNote(1), "");
  assert.match(meshNote(16), /16 × 16 mesh.*4 corners/);
});

test("tint clamps like setColor and test-set values fall back to zero", () => {
  assert.deepEqual(state.constantColor([2, -1, 0.5]), [1, 0, 0.5, 1]);
  assert.deepEqual(state.uniformValue("vec3", [1, "2", "x"]), [1, 2, 0]);
  assert.deepEqual(state.uniformValue("float", undefined), [0]);
  assert.deepEqual(state.uniformValue("bool", true), [1]);
  assert.equal(state.uniformValue("mat4", []), undefined);
});

test("eye toggles appear on pixel values, locals, uniforms and Pixel Color only", () => {
  const value = type => ({ kind: "function_call", socket: { type, stage: "pixel" } });
  assert(previewable(value("float"), {}));
  assert(previewable(value("Image"), {}));
  assert(!previewable(value("mat4"), {}));
  assert(previewable({ kind: "function_call", socket: { type: "vec2", stage: "vertex" } }, {}));
  assert(previewable(value("vec2"), { stage: "vertex" }));
  assert(previewable({ kind: "local_declaration" }, {}));
  // Helper bodies have no preview yet, so no eye toggle there.
  assert(!previewable({ kind: "local_declaration" }, {}, false));
  // Helper values preview when the probe can capture them.
  assert(previewable({ kind: "function_call", socket: { type: "float", stage: "helper" } }, {}, true));
  assert(!previewable({ kind: "function_call", socket: { type: "float", stage: "helper" } }, {}, false));
  assert(previewable({ kind: "declaration" }, { uniform: { type: "number" } }, false));
  assert(previewable({ kind: "declaration" }, { uniform: { type: "number" } }));
  assert(previewable({ kind: "return_statement" }, { boundary: "pixel" }));
  assert(previewable({ kind: "return_statement" }, { boundary: "vertex" }));
  assert(!previewable({ kind: "return_statement" }, { boundary: "vertex" }, false));
});

test("preview visibility is cleaned layout-only state", () => {
  const cleaned = cleanPreviews({ a: true, b: false, c: "yes", ["x".repeat(600)]: true });
  assert.deepEqual(cleaned, { previews: { a: true, b: false } });
  assert.deepEqual(cleanPreviews([]), {});
  assert.deepEqual(cleanPreviews(undefined), {});
});

const { resolveInputs, luaCalls, uniqueName, fits } = require("../../src/shader-graph/webview/preview/test-sets");
const { cleanTestSets } = require("../../src/shader-graph/preview-layout");

test("runtime inputs come from the set, then a literal send, the default, then a sample", () => {
  const inputs = [
    { name: "time", type: "float" },
    { name: "center", type: "vec2" },
    { name: "tint", type: "vec3" },
    { name: "on", type: "bool" },
    { name: "image", type: "Image" },
  ];
  const sends = [
    { name: "time", value: null, site: "main.luau:4" },
    { name: "center", value: [0.25, 0.75], site: "main.luau:5" },
    { name: "tint", value: [1, 0.5, 0, 1], color: true, site: "fx.luau:9" },
    { name: "on", value: 3, site: "main.luau:6" },
  ];
  const resolved = resolveInputs(inputs, { values: { time: 2 } }, sends);
  assert.deepEqual(resolved.map(input => [input.name, input.value, input.origin.kind]), [
    ["time", 2, "set"],
    ["center", [0.25, 0.75], "code"],
    ["tint", [1, 0.5, 0], "code"],
    ["on", true, "dynamic"],
  ]);
  assert.equal(resolved[1].origin.text, "From main.luau:5");
  assert.match(resolveInputs(inputs.slice(0, 1), {}, [])[0].origin.text, /LÖVE reads 0/);
  // A set value of the wrong shape falls back instead of breaking the draw.
  assert.equal(resolveInputs(inputs.slice(1, 2), { values: { center: 1 } }, [])[0].origin.kind, "sample");
  const defaults = resolveInputs([
    { name: "strength", type: "float", default: [2] },
    { name: "shift", type: "vec2", default: [1, -1] },
    { name: "flip", type: "bool", default: [0] },
  ], {}, []);
  assert.deepEqual(defaults.map(input => [input.value, input.origin.text]), [
    [2, "Default in the shader"], [[1, -1], "Default in the shader"], [false, "Default in the shader"],
  ]);
  assert(fits("vec3", [1, 2, 3, 4], true) && !fits("vec3", [1, 2, 3, 4]));
});

test("samples follow an input's name and the sizes it describes", () => {
  const sizes = { sprite: [64, 32], screen: [256, 128] };
  const values = list => resolveInputs(list.map(([type, name]) => ({ type, name })), {}, [], sizes).map(input => [input.value, input.screen]);
  assert.deepEqual(values([["vec2", "textureSize"], ["vec2", "screenSize"], ["vec2", "resolution"], ["float", "width"], ["float", "screen_height"]]), [
    [[64, 32], undefined], [[256, 128], "xy"], [[256, 128], "xy"], [256, "x"], [128, "y"],
  ]);
  assert.deepEqual(values([["float", "time"], ["float", "amount"], ["int", "steps"], ["bool", "on"], ["vec4", "tint"], ["vec2", "center"]]).map(([value]) => value),
    [1, 0.6, 3, true, [1, 0.55, 0.15, 1], [0.4, 0.6]]);
});

test("a preview reports one color and the strict compiler's first problem", () => {
  const { oneColor, firstProblem, defaultScene } = require("../../src/shader-graph/webview/preview/controller");
  assert.equal(defaultScene().sprite, "sample");
  assert(oneColor([10, 20, 30, 255, 11, 20, 30, 255]));
  assert(!oneColor([10, 20, 30, 255, 10, 20, 34, 255]));
  assert.equal(firstProblem("Pixel preview: ERROR: 1:12: '*' : wrong operand types\nERROR: 1:14: again"), "line 12: '*' : wrong operand types");
  assert.equal(firstProblem("Preview link: too many varyings"), "Preview link: too many varyings");
  assert.match(firstProblem("ERROR: 1:3: 'uniform' :  cannot initialize this type of qualifier "), /^line 3: an extern can't have a default value there/);
});

test("a preview names what can make the running game differ", () => {
  const { outsideLine, zeroDivisors, pitfalls } = require("../../src/shader-graph/webview/preview/controller");
  assert.equal(outsideLine([0, 0, 0, 255, 12, 1, 0, 255, 9, 0, 0, 0]), 268);
  assert.equal(outsideLine([0, 0, 0, 255]), 0);
  const size = value => ({ name: "size", divides: { line: 4, parts: "y" }, value });
  const all = (name, value) => ({ name, divides: { line: 7, parts: "" }, value });
  assert.deepEqual(zeroDivisors([size([0, 2]), all("count", 3), { name: "free", value: 0 }], false), []);
  assert.deepEqual(zeroDivisors([size([2, 0]), all("count", 0), all("sides", [1, 0])], false).map(item => item.name), ["size", "count", "sides"]);
  // The clock drives `time` while playing.
  assert.equal(zeroDivisors([all("time", 0)], true).length, 0);
  assert.deepEqual(pitfalls({}), []);
  assert.deepEqual(pitfalls({ unset: [{ line: 2, name: "sum", fix: "float sum = 0.0;" }], zeros: [{ name: "size", line: 4 }], outside: 9 }), [
    "Line 2: sum has no starting value. It is 0 here, but can be anything in LÖVE. Write float sum = 0.0;",
    "Line 4 divides by size, which is 0. The result can differ between graphics cards.",
    "Line 9 reads past the end of an array. The result can differ between graphics cards.",
  ]);
});

test("Copy as Lua writes shader:send calls a game can paste", () => {
  const text = luaCalls([
    { name: "time", value: 0.1 + 0.2 },
    { name: "center", value: [0.5, -0] },
    { name: "on", value: true },
  ], "wave");
  assert.equal(text, 'wave:send("time", 0.3)\nwave:send("center", { 0.5, 0 })\nwave:send("on", true)');
});

test("test set names stay unique and the layout keeps only valid sets", () => {
  assert.equal(uniqueName([{ name: "Set" }, { name: "Set 2" }], "Set"), "Set 3");
  assert.equal(uniqueName([{ name: "Default" }], "Warm"), "Warm");
  const { testSets } = cleanTestSets({
    active: "Missing",
    sets: [
      { name: " Warm ", values: { time: 1, tint: [1, 0, 0], bad: "x", "2d": 1, on: true, wide: [1, 2, 3, 4, 5] } },
      { name: "Warm", values: {} },
      { name: "", values: {} },
      { name: "Cold", values: { time: Infinity } },
    ],
  });
  assert.deepEqual(testSets, {
    active: "Warm",
    sets: [
      { name: "Warm", values: { time: 1, tint: [1, 0, 0], on: true } },
      { name: "Cold", values: {} },
    ],
  });
  assert.deepEqual(cleanTestSets({ sets: [] }), {});
  assert.deepEqual(cleanTestSets("nope"), {});
});

test("cross-stage precision link errors say how to fix the shader", () => {
  // renderer.js only touches the DOM when constructed.
  const { linkMessage } = require("../../src/shader-graph/webview/preview/renderer");
  const message = linkMessage("Precisions of uniform 'time' differ between VERTEX and FRAGMENT shaders.");
  assert.match(message, /^'time' is used in both stages/);
  assert.match(message, /extern mediump float time;/);
  assert.equal(linkMessage("error X"), "Preview link: error X");
});

test("preview images encode straight-alpha RGBA bytes exactly", () => {
  const { encodePng, decodePng, crc32 } = require("../../src/shader-graph/png");
  assert.equal(crc32(Buffer.from("IEND")), 0xae426082);
  const rgba = new Uint8Array([255, 0, 0, 255, 10, 20, 30, 1, 0, 0, 0, 0, 191, 77, 153, 191, 1, 2, 3, 4, 5, 6, 7, 8]);
  const png = encodePng(3, 2, rgba);
  assert.deepEqual([...png.subarray(0, 8)], [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  // The IEND chunk ends with its well-known CRC.
  assert.equal(png.readUInt32BE(png.length - 4), 0xae426082);
  const decoded = decodePng(png);
  assert.equal(decoded.width, 3);
  assert.equal(decoded.height, 2);
  assert.deepEqual([...decoded.rgba], [...rgba]);
  assert.throws(() => encodePng(2, 2, rgba), /does not match/);
  assert.throws(() => encodePng(0, 1, new Uint8Array()), /1 to 4096/);
});

test("every vec3 and vec4 input gets a swatch, and only colors get a color sample", () => {
  const { resolveInputs, toHex, fromHex } = require("../../src/shader-graph/webview/preview/test-sets");
  const resolved = resolveInputs([
    { name: "tint", type: "vec3" },
    { name: "glow", type: "vec4" },
    { name: "center", type: "vec2" },
    { name: "offset", type: "vec3" },
  ], {}, [{ name: "glow", value: [1, 0, 0, 1], color: true, site: "main.luau:3" }]);
  assert.deepEqual(resolved.map(input => input.swatch), [true, true, false, true]);
  assert.deepEqual(resolved.map(input => input.color), [true, true, false, false]);
  assert.equal(toHex([1, 0.5, -1]), "#ff8000");
  assert.deepEqual(fromHex("#ff8000"), [1, 0.502, 0]);
});

test("Image inputs keep a project path in the test set and copy as newImage", () => {
  const { cleanValue } = require("../../src/shader-graph/preview-layout");
  const { luaCalls } = require("../../src/shader-graph/webview/preview/test-sets");
  const { imageStatus } = require("../../src/shader-graph/webview/preview/images");
  assert.deepEqual(cleanValue({ image: "assets/noise.png" }), { image: "assets/noise.png" });
  for (const bad of ["../secret.png", "a/../../b.png", "/etc/passwd", "bad\u0000.png", 3]) {
    assert.equal(cleanValue({ image: bad }), undefined, String(bad));
  }
  assert.equal(luaCalls([{ name: "time", value: 0 }], "fx", [{ name: "noiseMap", path: "assets/noise.png" }, { name: "mask", path: "" }]),
    'fx:send("time", 0)\nfx:send("noiseMap", love.graphics.newImage("assets/noise.png"))');
  assert.match(imageStatus("", undefined), /White/);
  assert.match(imageStatus("a.png", { loading: true }), /Loading a\.png/);
  assert.match(imageStatus("a.png", { missing: true }), /^Missing: a\.png · using white$/);
  assert.equal(imageStatus("a.png", { bitmap: {} }), "Test set · a.png");
});

test("preview defines list the shader's own macros and keep user lines", () => {
  const { userMacros, withDefines } = require("../../src/shader-graph/webview/preview/defines");
  const source = [
    "#define GAIN 2.0",
    "#ifdef FANCY",
    "#if defined(SOFT) || defined(PIXEL)",
    "#ifndef GAIN",
    "#elif defined ( LOW )",
    "#ifdef TUA_PREVIEW",
    "#ifdef GL_ES",
  ].join("\n");
  assert.deepEqual(userMacros(source), ["FANCY", "SOFT", "LOW"]);
  const unit = "#version 100\n#define PIXEL PIXEL\n#line 1 1\nvoid main() {}\n";
  const defined = withDefines(unit, ["FANCY"]);
  assert.equal(defined, "#version 100\n#define PIXEL PIXEL\n#define TUA_PREVIEW 1\n#define FANCY 1\n#line 1 1\nvoid main() {}\n");
  assert.equal(withDefines("no marker", ["X"]), "no marker");
});

test("a preview knows which #if blocks its defines switch off", () => {
  const { switchedOff } = require("../../src/shader-graph/webview/preview/conditions");
  // The off lines, by the name that each one starts with.
  const off = (source, names) => switchedOff(source, names).flatMap(part =>
    source.slice(part.start, part.end).match(/^\w+(?=;)/gm) || []);
  const glow = "a;\n#ifdef GLOW\nb;\n#else // plain\nc;\n#endif\nd;\n";
  assert.deepEqual(off(glow), ["b"]);
  assert.deepEqual(off(glow, ["GLOW"]), ["c"]);
  assert.deepEqual(switchedOff(glow).map(part => part.reason),
    ['Not in this preview: "#ifdef GLOW" on line 2 is off. Change it in Preview → Defines.']);
  assert.match(switchedOff(glow, ["GLOW"])[0].reason, /"#else" on line 4 is off\. Change it/);
  assert.deepEqual(off(glow.replaceAll("\n", "\r\n").replaceAll(";\r\n", ";\n")), ["b"]);

  const levels = "#if defined(HIGH) && !defined LOW\na;\n#elif LEVEL >= 2 + 1\nb;\n#elif defined(MID)\nc;\n#else\nd;\n#endif\n";
  assert.deepEqual(off(levels), ["a", "b", "c"]);
  assert.deepEqual(off(levels, ["MID"]), ["a", "b", "d"]);
  assert.deepEqual(off(levels, ["HIGH"]), ["b", "c", "d"]);
  assert.deepEqual(off("#define LEVEL 3\n" + levels), ["a", "c", "d"]);
  assert.match(switchedOff("#define LEVEL 3\n#if LEVEL < 3\na;\n#endif\n")[0].reason, /"#if LEVEL < 3" on line 2 is off\.$/);

  // LÖVE, the stage and the device decide these.
  for (const name of ["PIXEL", "VERTEX", "GL_ES", "LOVE_GLES", "__VERSION__", "love_PixelColor"]) {
    assert.deepEqual(off("#ifdef " + name + "\na;\n#else\nb;\n#endif\n"), [], name);
  }
  assert.deepEqual(off("#if __VERSION__ > 120 && defined(GLOW)\na;\n#else\nb;\n#endif\n"), ["a"]);
  assert.deepEqual(off("#ifdef GL_ES\n#define GLOW\n#endif\n" + glow), [], "it may be defined");
  assert.deepEqual(off("#ifndef TUA_PREVIEW\na;\n#endif\n"), ["a"]);

  // Definitions count from their own line on, and only where they apply.
  assert.deepEqual(off(glow + "#define GLOW\n" + glow.replaceAll(/[a-d];/g, "z;")), ["b", "z"]);
  assert.deepEqual(off("#ifdef WIDE\n#define GLOW\n#endif\n" + glow), ["b"]);
  assert.deepEqual(off("#ifndef GLOW\n#define GLOW\n#endif\n" + glow + "#undef GLOW\n" + glow), ["c", "b"]);
  // A block inside one that is off is part of it.
  assert.equal(switchedOff("#ifdef A\na;\n#ifdef B\nb;\n#endif\n#endif\n").length, 1);
  assert.deepEqual(switchedOff("/*\n#ifdef GLOW\n*/\n// #ifdef GLOW\na;\n"), []);
  assert.deepEqual(switchedOff("#ifdef GLOW\na;\n"), [], "an unfinished edit");
});

test("dragging a number steps below its leading digit and spells a GLSL float", () => {
  const { scrubbed, scrubbable } = require("../../src/shader-graph/webview/preview/scrub");
  assert.equal(scrubbed("20.0", 3), "23.0");
  assert.equal(scrubbed("0.5", 7), "0.57");
  assert.equal(scrubbed("0.01", -4), "0.006");
  assert.equal(scrubbed("0.0", 5), "0.05");
  assert.equal(scrubbed("-1.0", 10), "0.0");
  assert.equal(scrubbed("1.0", 1), "1.1");
  // Alt moves by tenths of a step.
  assert.equal(scrubbed("0.5", 0.3), "0.503");
  // No step returns the same value; repeated addition leaves no float noise.
  assert.equal(scrubbed("0.1", 0), "0.1");
  assert.equal(scrubbed("0.1", 20), "0.3");
  // A bounded preset control keeps its range and ticks.
  const recipe = { min: 0, max: 1, step: 0.01 };
  assert.equal(scrubbed("0.95", 20, recipe), "1.0");
  assert.equal(scrubbed("0.35", 0.4, recipe), "0.35");
  for (const text of ["0.5", "-0.5", ".5", "2."]) assert(scrubbable(text), text);
  for (const text of ["3", "1e3", "0.5f", "uv.x", "", "1.0, 2.0"]) assert(!scrubbable(text), text);
});

test("an unfinished or out-of-range number has no live value", () => {
  const { liveNumber } = require("../../src/shader-graph/webview/values");
  assert.equal(liveNumber("0.25"), 0.25);
  assert.equal(liveNumber("-"), undefined);
  assert.equal(liveNumber("0.5 + x"), undefined);
  assert.equal(liveNumber("1.5", { min: 0, max: 1, step: 0.01 }), undefined);
});

test("a motion starts at From, reaches To and keeps its settings valid", () => {
  const { CURVES, cleanMotion, motionValue, newMotion } = require("../../src/shader-graph/motions");
  const move = (motion, extra) => ({ motion, from: 2, to: 6, seconds: 4, curve: "linear", ...extra });
  const at = (item, times, type) => times.map(time => Math.round(motionValue(item, time, type) * 1e6) / 1e6);
  assert.deepEqual(at({ motion: "time" }, [0, 1.5]), [0, 1.5]);
  assert.deepEqual(at(move("sine"), [0, 1, 2, 4]), [2, 4, 6, 2]);
  assert.deepEqual(at(move("bounce"), [0, 1, 2, 3, 4]), [2, 4, 6, 4, 2]);
  assert.deepEqual(at(move("loop"), [0, 1, 3, 4]), [2, 3, 5, 2]);
  assert.deepEqual(at(move("pulse"), [0, 1.9, 2, 3.9, 4]), [2, 2, 6, 6, 2]);
  assert.deepEqual(at(move("loop"), [0.4, 0.5], "int"), [2, 3], "an int input rounds");
  // Tween.easing.quadin(0.5), quadout(0.5), backinout(0.25) and elasticout(0.5).
  assert.deepEqual(["quadin", "quadout", "backinout", "elasticout"].map(name => Math.round(CURVES[name](0.5 - (name === "backinout") * 0.25) * 1e3) / 1e3),
    [0.25, 0.75, -0.044, 1.016]);
  for (const [name, curve] of Object.entries(CURVES)) assert(Math.abs(curve(1) - 1) < 1e-3, name + " ends at 1");
  assert.deepEqual(cleanMotion({ ...move("loop"), seconds: 0, curve: "toString", extra: 1 }), { motion: "loop", from: 2, to: 6, seconds: 0.05, curve: "linear" });
  assert.equal(cleanMotion({ motion: "constructor" }), undefined);
  assert.equal(cleanMotion(move("sine", { from: NaN })), undefined);
  assert.equal(cleanMotion(3), undefined);
  assert.deepEqual(newMotion("sine", 12), { motion: "sine", from: 0, to: 12, seconds: 2, fixed: 12 });
});

test("a moving input belongs to a number, is saved, and copies as Lua", () => {
  const { resolveInputs } = require("../../src/shader-graph/webview/preview/test-sets");
  const { motionLua } = require("../../src/shader-graph/motions");
  const sine = { motion: "sine", from: 0, to: 1, seconds: 2 };
  const values = { amount: sine, center: sine };
  const [amount, center] = resolveInputs([{ name: "amount", type: "float" }, { name: "center", type: "vec2" }], { values }, []);
  assert.deepEqual([amount.value, amount.origin.text, amount.motion], [0, "Sine wave", sine]);
  assert.equal(center.motion, undefined);
  assert.deepEqual(cleanTestSets({ sets: [{ name: "A", values: { ...values, bad: { motion: "fly" } } }] }).testSets.sets[0].values, values);
  assert.equal(luaCalls([amount]), 'shader:send("amount", (0.5 - 0.5 * math.cos(love.timer.getTime() / 2 * 2 * math.pi)))');
  const lua = (item, type) => motionLua(item, type, String);
  assert.equal(lua({ motion: "time" }), "love.timer.getTime()");
  assert.equal(lua({ motion: "pulse", from: 0, to: 1, seconds: 2 }), "love.timer.getTime() / 2 % 1 < 0.5 and 0 or 1");
  assert.equal(lua({ motion: "loop", from: 1, to: 4, seconds: 2, curve: "quadout" }, "int"),
    "math.floor(1 + 3 * Tween.easing.quadout(love.timer.getTime() / 2 % 1) + 0.5)");
});

test("an unsent image gets a sample that fits its name", () => {
  const { SIZE, sampleFor, samplePixels } = require("../../src/shader-graph/webview/preview/sample-images");
  const { imageStatus } = require("../../src/shader-graph/webview/preview/images");
  const names = Object.fromEntries(["normalTexture", "u_normalMap", "distortTexture", "displacement_map", "paletteTexture", "lut", "noiseTexture", "mask", "lutein"]
    .map(name => [name, sampleFor(name)?.name]));
  assert.deepEqual(names, { normalTexture: "normal map", u_normalMap: "normal map", distortTexture: "distortion map",
    displacement_map: "distortion map", paletteTexture: "palette", lut: "palette", noiseTexture: "noise", mask: undefined, lutein: undefined });
  const at = (name, x, y) => {
    const bytes = samplePixels(sampleFor(name));
    return [...bytes.slice((y * SIZE + x) * 4, (y * SIZE + x) * 4 + 4)];
  };
  assert.deepEqual(at("normal", 0, 0), [128, 128, 255, 255], "flat outside the bump");
  const [, up] = at("normal", SIZE / 2, SIZE / 4);
  assert(up > 160, "green points up on the upper half");
  assert(at("distort", 0, 0).slice(0, 2).every(value => Math.abs(value - 127.5) < 1), "no movement in the corner");
  const brightness = [0, 32, 64, 96, 127].map(x => at("palette", x, 5)).map(([r, g, b]) => 0.299 * r + 0.587 * g + 0.114 * b);
  assert.deepEqual(brightness, [...brightness].sort((a, b) => a - b), "a palette runs from dark to light");
  assert(new Set(samplePixels(sampleFor("noise"))).size > 60, "noise has many levels");
  assert.equal(imageStatus("", undefined, sampleFor("noise")), "Sample noise · LÖVE draws white until sent");
  assert.equal(imageStatus("", undefined), "White · LÖVE's default for an unsent image");
  assert.deepEqual(cleanTestSets({ sets: [{ name: "A", values: { noise: { image: "" } } }] }).testSets.sets[0].values, { noise: { image: "" } }, "white is a choice");
});

test("a quad input follows the sprite's quad and shows how to send it", () => {
  const { resolveInputs } = require("../../src/shader-graph/webview/preview/test-sets");
  const { binding } = require("../../src/shader-graph/webview/values");
  const sizes = { sprite: [902, 902], screen: [256, 256], quad: [129 / 902, 0, 128 / 902, 128 / 902] };
  const resolve = (inputs, set = {}) => resolveInputs(inputs, set, [], sizes)[0];
  const quad = resolve([{ name: "spriteQuad", type: "vec4" }]);
  assert.deepEqual(quad.value, [0.143016, 0, 0.141907, 0.141907]);
  assert.equal(quad.swatch, false, "a quad is not a color");
  assert.deepEqual(resolve([{ name: "spriteQuad", type: "vec4" }], { values: { spriteQuad: [0, 0, 1, 1] } }).value, [0, 0, 1, 1]);
  assert.equal(resolve([{ name: "quadratic", type: "float" }]).value, 0.6);
  assert.match(binding("spriteQuad", "vec4", [], "Runtime"), /quad:getViewport\(\)[^]*getTextureDimensions\(\)[^]*shader:send\("spriteQuad", \{ x \/ sheetW, y \/ sheetH, w \/ sheetW, h \/ sheetH \}\)$/);
  assert.equal(binding("spriteQuad", "vec4", ["0.0", "0.0", "1.0", "1.0"]), 'shader:send("spriteQuad", { 0.0, 0.0, 1.0, 1.0 })');
});

test("an ignored drawing color is explained without calling it an error", () => {
  const { pitfalls } = require("../../src/shader-graph/webview/preview/controller");
  assert.deepEqual(pitfalls({ tint: { line: 3, name: "color" } }),
    ["Line 3: effect() never uses color, the drawing color, so love.graphics.setColor does nothing. That's fine for a full-screen effect."]);
  assert.deepEqual(pitfalls({ tint: { line: 1, name: null } }),
    ["Line 1: effect() never uses the drawing color, so love.graphics.setColor does nothing. That's fine for a full-screen effect."]);
  assert.deepEqual(pitfalls({ tint: null }), []);
});

test("a screen size input suggests love_ScreenSize", () => {
  const { pitfalls } = require("../../src/shader-graph/webview/preview/controller");
  assert.deepEqual(pitfalls({ screenSize: [{ line: 2, name: "resolution" }] }),
    ["Line 2: resolution holds the screen size, which LÖVE already has as love_ScreenSize.xy. Write that instead, and remove the shader:send for resolution from your game."]);
});

test("a pass direction starts with the draw across", () => {
  const { resolveInputs, luaCalls } = require("../../src/shader-graph/webview/preview/test-sets");
  const { binding } = require("../../src/shader-graph/webview/values");
  const inputs = resolveInputs([{ name: "passDirection", type: "vec2" }], {}, []);
  assert.deepEqual(inputs[0].value, [1, 0]);
  // Copy as Lua draws twice, and the guide shows the same code.
  const { passLua } = require("../../src/shader-graph/webview/preview/test-sets");
  const guide = require("node:fs").readFileSync(require("node:path").resolve(__dirname, "../../../../docs/features/shader-graph/nodes.md"), "utf8");
  assert(guide.includes("```lua\n" + passLua("shader") + "\n```"), "the guide's Canvas code");
  assert.equal(luaCalls(inputs), passLua("shader"));
  assert.equal(luaCalls([{ name: "time", value: 2 }, ...inputs], "glow"), 'glow:send("time", 2)\n\n' + passLua("glow"));
  assert.match(passLua("glow"), /setShader\(glow\)[^]*glow:send\("passDirection", \{ 1, 0 \}\)[^]*glow:send\("passDirection", \{ 0, 1 \}\)/);
  const { passInput } = require("../../src/shader-graph/webview/preview/test-sets");
  assert(passInput({ name: "passDirection", type: "vec2" }));
  assert(!passInput({ name: "passDirection", type: "float" }) && !passInput({ name: "direction", type: "vec2" }));
  assert.equal(binding("passDirection", "vec2", [], "Runtime"), 'shader:send("passDirection", { 1, 0 })');
});
