"use strict";

// Keep the edited amplitude near the top of the first viewport in both tests.
module.exports = function largeShader(wave) {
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
  return [wave, ...helpers].join(eol);
};
