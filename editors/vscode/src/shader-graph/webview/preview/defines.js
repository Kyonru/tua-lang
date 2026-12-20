"use strict";

// Preview-only #define sets. Previews always define TUA_PREVIEW, like
// Unity's SHADERGRAPH_PREVIEW, so a shader can swap in a stand-in for a value
// only the game provides. Checked user macros are defined too. Both go into
// LÖVE's preamble before the `#line 1 1` marker, so user line numbers and
// the GLSL file stay unchanged.

const PREVIEW = "TUA_PREVIEW";
// Names LÖVE, GLSL or the driver define; toggling them would not match LÖVE.
const BUILTIN = /^(PIXEL|VERTEX|GL_\w+|LOVE_\w+|__\w+|TUA_PREVIEW)$/;
const MARKER = "#line 1 1\n";

// Macros the shader tests with #ifdef, #ifndef or defined() and never
// defines itself, in source order.
function userMacros(source = "") {
  const tested = [];
  const defined = new Set();
  const add = name => {
    if (!tested.includes(name)) tested.push(name);
  };
  for (const line of source.split(/\r?\n/)) {
    const directive = /^\s*#\s*(ifdef|ifndef|if|elif|define)\b(.*)$/.exec(line);
    if (!directive) continue;
    const [, kind, rest] = directive;
    const first = /^\s+([A-Za-z_]\w*)/.exec(rest)?.[1];
    if (kind === "define") {
      if (first) defined.add(first);
    } else if (kind === "ifdef" || kind === "ifndef") {
      if (first) add(first);
    } else {
      for (const match of rest.matchAll(/defined\s*\(?\s*([A-Za-z_]\w*)/g)) add(match[1]);
    }
  }
  return tested.filter(name => !defined.has(name) && !BUILTIN.test(name)).slice(0, 32);
}

// One GLES unit with TUA_PREVIEW and `names` defined before the user code.
function withDefines(unit, names = []) {
  const at = unit.lastIndexOf(MARKER);
  if (at < 0) return unit;
  const lines = [PREVIEW, ...names].map(name => "#define " + name + " 1\n").join("");
  return unit.slice(0, at) + lines + unit.slice(at);
}

module.exports = { PREVIEW, BUILTIN, userMacros, withDefines };
