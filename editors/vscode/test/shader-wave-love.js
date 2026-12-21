"use strict";

// Run after `tua build` in examples/features. Exercise the emitted entry point,
// ShaderScan and the real draw callback, without touching the user's build.
const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const build = path.resolve(__dirname, "../../../examples/features/build");
const game = fs.mkdtempSync(path.join(os.tmpdir(), "tua-wave-"));
const read = asset => fs.readFileSync(path.join(build, "assets", asset), "utf8");
function render(source) {
  fs.writeFileSync(path.join(game, "assets/wave.glsl"), source);
  const result = spawnSync(process.env.TUA_LOVE_BIN || "love", [game, "--wave"], {
    encoding: "utf8", timeout: 30000,
  });
  if (result.error) throw result.error;
  assert.equal(result.status, 0, result.stdout + result.stderr);
  const frames = [...result.stdout.matchAll(/wave frame ([0-9a-f]+)/g)].map(match => match[1]);
  assert.equal(frames.length, 2, result.stdout);
  return frames;
}

try {
  fs.mkdirSync(path.join(game, "assets"));
  for (const file of ["shaders.lua", "tuashaderscan.lua", "assets/player.png"]) {
    fs.copyFileSync(path.join(build, file), path.join(game, file));
  }
  fs.copyFileSync(path.join(build, "main.lua"), path.join(game, "demo.lua"));
  fs.writeFileSync(path.join(game, "main.lua"), `
local function check()
    require("demo")
    love.load()
    local g = love.graphics
    local canvas = g.newCanvas(g.getDimensions())
    for _, dt in ipairs({0, 1.5}) do
        love.update(dt)
        g.setCanvas(canvas)
        g.clear()
        love.draw()
        g.setCanvas()
        local digest = love.data.hash("sha256", canvas:newImageData():getString())
        print("wave frame " .. love.data.encode("string", "hex", digest))
    end
end

function love.load()
    local ok, err = pcall(check)
    if not ok then print(err) end
    love.event.quit(ok and 0 or 1)
end
`);
  const [start, later] = render(read("wave.glsl"));
  assert.notEqual(start, later, "the player image should ripple over time");
  const linked = read("wave-subgraph.glsl");
  const normal = render(linked);
  const reduced = render(linked.replace("value * 0.75", "value * 0.25"));
  for (const i of [0, 1]) {
    assert.notEqual(normal[i], reduced[i], "changing both linked gains must change the image at frame " + i);
  }
  console.log("Wave demo passed at 0 and 1.5 seconds with gains 0.75 and 0.25");
} finally {
  fs.rmSync(game, { recursive: true, force: true });
}
