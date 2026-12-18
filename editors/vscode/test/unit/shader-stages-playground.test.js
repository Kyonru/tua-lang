"use strict";

// The stage wire playground is the hand-testing entry point for M13. Keep it
// formatted, type-checked and buildable, and never overwrite a tester's edits.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const test = require("node:test");
const { spawnSync } = require("node:child_process");

const script = path.resolve(__dirname, "../../scripts/shader-stages-playground.js");
const tua = process.env.TUA_REAL_SERVER_PATH || path.resolve(__dirname, "../../bin/tua");

function generate(dir, ...flags) {
  const result = spawnSync(process.execPath, [script, "--dir", dir, ...flags], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout;
}

test("the playground keeps tester edits unless reset", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "tua-stage-playground-"));
  try {
    assert.match(generate(dir), /6 file\(s\) written/);
    for (const file of ["tua.toml", "README.md", "src/main.luau", "src/assets/stage-link.glsl",
      "src/assets/pixel-only.glsl", "src/assets/vectors.glsl"]) {
      assert(fs.existsSync(path.join(dir, file)), file);
    }
    const shader = path.join(dir, "src/assets/stage-link.glsl");
    fs.writeFileSync(shader, "// edited while testing\n");
    assert.match(generate(dir), /0 file\(s\) written/);
    assert.equal(fs.readFileSync(shader, "utf8"), "// edited while testing\n");
    assert.match(generate(dir, "--reset"), /6 file\(s\) written/);
    assert.match(fs.readFileSync(shader, "utf8"), /#ifdef VERTEX/);
    // Every walkthrough shader the README names exists.
    const readme = fs.readFileSync(path.join(dir, "README.md"), "utf8");
    for (const [, name] of readme.matchAll(/^## (\S+\.glsl)/gm)) {
      assert(fs.existsSync(path.join(dir, "src/assets", name)), name);
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("the playground is formatted, type-checks and builds", { skip: !fs.existsSync(tua) && "no staged tua binary" }, () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "tua-stage-playground-"));
  try {
    generate(dir);
    for (const args of [["fmt", "--check"], ["check"], ["build"]]) {
      const result = spawnSync(tua, args, { cwd: dir, encoding: "utf8", timeout: 60000 });
      assert.equal(result.status, 0, args.join(" ") + "\n" + result.stdout + result.stderr);
    }
    for (const name of ["stage-link", "pixel-only", "vectors"]) {
      assert(fs.existsSync(path.join(dir, "build/assets", name + ".glsl")), name);
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
