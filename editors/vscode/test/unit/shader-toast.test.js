"use strict";

// Toast kinds decide the icon, color and how urgently screen readers announce
// a message. Keep real Shader Graph messages in the right bucket.

const assert = require("node:assert/strict");
const test = require("node:test");
const { toastKind, toastDuration } = require("../../src/shader-graph/webview/toast");

test("an explicit kind wins and unknown kinds fall back to the wording", () => {
  assert.equal(toastKind("Anything", "success"), "success");
  assert.equal(toastKind("Shader edited", "loud"), "success");
});

test("real Shader Graph messages are classified by intent", () => {
  const cases = {
    error: [
      "Reversed link · Pixel outputs cannot feed the Vertex stage.",
      "That input cannot accept the marked output. Choose another input or press Escape.",
      "Cannot connect Sine · Angle. Check scope, type and cycles.",
      "Shader validation failed",
    ],
    warning: [
      "Incomplete GLSL. Edit a source block to recover.",
      "Showing part of this large shader.",
      "The shader changed. Choose the input again.",
      "The selection changed. Preview the edit again.",
      "This connection changed. Select it again.",
      "Choose a helper defined before its caller.",
      "Select a card or wire to frame",
      "This connection represents source structure. Edit its GLSL instead.",
    ],
    success: ["GLSL copied", "Snippet copied", "Graph selection copied", "Raw errors copied", "Shader edited"],
    info: [
      "Stage wire selected · meshUV · Inspect varying, follow endpoints or open Code Preview",
      "Vertex stage · VertexTexCoord.xy * vec2(0.73, 0.47)",
      "Output marked. Choose a matching input or press Escape to cancel.",
      "Selection is already arranged.",
      "Wire selected · F to frame · Delete to disconnect",
    ],
  };
  for (const [kind, messages] of Object.entries(cases)) {
    for (const message of messages) assert.equal(toastKind(message), kind, message);
  }
});

test("errors stay longest, and every message eventually hides", () => {
  const text = "The shader changed. Choose the input again.";
  assert(toastDuration(text, "error") > toastDuration(text, "warning"));
  assert(toastDuration(text, "warning") > toastDuration(text, "info"));
  assert.equal(toastDuration("x".repeat(5000), "info"), 10000);
  assert(toastDuration("GLSL copied", "success") >= 4000);
});
