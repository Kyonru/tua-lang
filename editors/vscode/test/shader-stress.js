"use strict";

// Keep the edited amplitude near the top of the first viewport in both tests.
// `macros` adds number, function and per-branch macros that a helper uses.
module.exports = function largeShader(wave, macros = 0) {
  const eol = wave.includes("\r\n") ? "\r\n" : "\n";
  const helpers = Array.from({ length: 25 }, (_, i) => [
    "float helper" + i + "(float x) {",
    "    for (int j = 0; j < 3; ++j) {",
    "        if (j > 1) break;",
    "        x += 0.25;",
    "    }",
    "    return x;",
    "}",
  ].join(eol));
  const defines = Array.from({ length: macros }, (_, i) => [
    "#define STEP" + i + " 0.25",
    "#define GROW" + i + "(a, b) mix(a, b, STEP" + (i - 1) + ")",
    "#ifdef DETAIL" + i + eol + "#define TONE" + i + " 0.5" + eol + "#else" + eol + "#define TONE" + i + " 0.375" + eol + "#endif",
  ][i % 3]);
  const uses = Array.from({ length: macros }, (_, i) => "    x += " + ["STEP" + i, "GROW" + i + "(x, 0.5)", "TONE" + i][i % 3] + ";");
  const tone = macros ? ["float macros(float x) {", ...uses, "    return x;", "}"] : [];
  return [wave, ...defines, ...helpers, ...tone].join(eol);
};
