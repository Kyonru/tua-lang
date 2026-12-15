"use strict";

// Render the unsaved Controls document captured by the installed host.
// Also accepts a captured GLSL file as a standalone graphics regression.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");

function checkGreenTint(source, love) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "tua-tint-"));
  try {
    fs.writeFileSync(path.join(dir, "tint.glsl"), source);
    fs.writeFileSync(path.join(dir, "main.lua"), `
local function check()
    local g = love.graphics
    local shader = g.newShader("tint.glsl")
    local white = love.image.newImageData(1, 1)
    white:setPixel(0, 0, 1, 1, 1, 1)
    local image = g.newImage(white)
    shader:send("noiseMap", image)
    if shader:hasUniform("amount") then shader:send("amount", 0.125) end
    local canvas = g.newCanvas(1, 1)
    g.setCanvas(canvas)
    g.setBlendMode("replace", "premultiplied")
    g.setShader(shader)
    g.draw(image)
    g.setShader()
    g.setCanvas()
    local pixel = {canvas:newImageData():getPixel(0, 0)}
    for i, value in ipairs({0, 1, 0, 0.75}) do
        assert(math.abs(pixel[i] - value) <= 1 / 255, "Unexpected RGBA " .. table.concat(pixel, ", "))
    end
    print("Green tint passed", unpack(pixel))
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
    assert.match(result.stdout, /Green tint passed/);
    console.log(result.stdout.trim());
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

if (require.main === module) {
  checkGreenTint(fs.readFileSync(process.argv[2], "utf8"), process.env.TUA_LOVE_BIN || "love");
}
module.exports = { checkGreenTint };
