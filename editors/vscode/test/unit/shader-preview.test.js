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
});

test("sprites are LÖVE draw() quads with texcoords, white vertex colors and quad regions", () => {
  const quad = state.sprite(32, 16);
  assert.equal(quad.length, 4 * 12);
  assert.deepEqual([...quad.slice(0, 12)], [0, 0, 0, 1, 0, 0, 0, 0, 1, 1, 1, 1]);
  assert.deepEqual([...quad.slice(36, 40)], [32, 16, 0, 1]);
  const region = state.sprite(8, 8, [0.5, 0, 0.5, 0.25]);
  assert.deepEqual([...region.slice(4, 6)], [0.5, 0]);
  assert.deepEqual([...region.slice(40, 42)], [1, 0.25]);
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
  assert(!previewable({ kind: "function_call", socket: { type: "vec2", stage: "vertex" } }, {}));
  assert(!previewable(value("vec2"), { stage: "vertex" }));
  assert(previewable({ kind: "local_declaration" }, {}));
  assert(previewable({ kind: "declaration" }, { uniform: { type: "number" } }));
  assert(previewable({ kind: "return_statement" }, { boundary: "pixel" }));
  assert(!previewable({ kind: "return_statement" }, { boundary: "vertex" }));
});

test("preview visibility is cleaned layout-only state", () => {
  const cleaned = cleanPreviews({ a: true, b: false, c: "yes", ["x".repeat(600)]: true });
  assert.deepEqual(cleaned, { previews: { a: true, b: false } });
  assert.deepEqual(cleanPreviews([]), {});
  assert.deepEqual(cleanPreviews(undefined), {});
});
