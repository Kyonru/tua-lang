"use strict";

// Explain the error family using only the captured text. A runtime message
// alone cannot establish which assignment or state transition caused it.
const FAMILIES = [
  [/attempt to index (?:a )?nil|attempt to index .*nil value/i, "A value used as a table or object is nil.", "Open the failing expression and inspect the value before indexing it. Trace its assignment or initialization, including any optional lookup."],
  [/attempt to call (?:a )?nil|attempt to call .*nil value/i, "The called value is nil instead of a function.", "Check the function name, module import and initialization order. Inspect the value at the caller."],
  [/attempt to perform arithmetic|arithmetic on .*value/i, "An arithmetic operand has an unexpected type.", "Inspect both operands at the failing line. Check input conversion and whether a value can be absent."],
  [/bad argument #?\d+|expected .* got|expected .*got/i, "A function received a value outside its expected argument contract.", "Open the call and inspect the argument values and the function's signature."],
  [/module .*not found|no field package\.preload/i, "Lua could not resolve a required module.", "Check the require path, its spelling and casing, the project source directory, and the emitted build files."],
  [/cannot open|could not open|file not found|no such file/i, "A requested file or resource could not be opened.", "Check the asset path, casing, game working directory and whether the resource is included in the build."],
  [/shader.*(?:error|failed)|(?:error|failed).*shader/i, "Shader creation or compilation reported a failure.", "Inspect the complete shader diagnostic and open the referenced shader source. Check the target graphics capabilities and declared uniforms."],
  [/assertion failed|assertion failure/i, "An assertion evaluated to false or nil.", "Inspect the assertion condition and the caller that supplied the values."],
];

function explainConsoleEntry(entry) {
  if (!entry || entry.severity !== "error") return undefined;
  for (const [pattern, summary, action] of FAMILIES) {
    if (pattern.test(entry.raw)) return { summary, action };
  }
  return {
    summary: entry.failure ? "The runtime reported a failure." : "The captured output contains an error message.",
    action: "Review the original message and mapped stack frames. Inspect the relevant values in a paused debug session.",
  };
}

module.exports = { explainConsoleEntry };
