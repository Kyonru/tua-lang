"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");

// Compare the unsaved document from the host with an independent hand-written
// expression. Also require an observable change from the initial image.
module.exports = function checkPixels(original, samples, love) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "tua-rewire-"));
  try {
    fs.writeFileSync(path.join(dir, "initial.glsl"), original);
    for (const [index, { actual, expected }] of samples.entries()) {
      fs.writeFileSync(path.join(dir, index + ".glsl"), actual);
      fs.writeFileSync(path.join(dir, index + "-expected.glsl"), expected);
    }
    fs.writeFileSync(path.join(dir, "main.lua"), `
local function check()
    local g = love.graphics
    local canvas = g.newCanvas(32, 32)
    local image = g.newImage(love.image.newImageData(1, 1))
    local function render(name)
        local shader = g.newShader(name .. ".glsl")
        g.setCanvas(canvas)
        g.clear()
        g.setBlendMode("replace", "premultiplied")
        g.setShader(shader)
        g.draw(image, 0, 0, 0, 32, 32)
        g.setShader()
        g.setCanvas()
        return canvas:newImageData():getString()
    end
    local initial = render("initial")
    for i = 0, ${samples.length - 1} do
        local pixels = render(i)
        assert(pixels ~= initial, "No visible change for sample " .. i)
        assert(pixels == render(i .. "-expected"), "Pixel mismatch for sample " .. i)
    end
    print("SHADER_REWIRE_PIXELS passed ${samples.length} comparisons")
end

function love.load()
    local ok, err = pcall(check)
    if not ok then print(err) end
    love.event.quit(ok and 0 or 1)
end
`);
    const args = process.platform === "darwin" ? [dir, "-ApplePersistenceIgnoreState", "YES"] : [dir];
    const result = spawnSync(love, args, { encoding: "utf8", timeout: 30000 });
    if (result.error) throw result.error;
    assert.equal(result.status, 0, result.stdout + result.stderr);
    assert.match(result.stdout, /SHADER_REWIRE_PIXELS passed/);
    console.log(result.stdout.trim());
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
};
