"use strict";

// Run with TUA_LOVE_BIN pointing at stock LÖVE. This requires a graphics host.
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const { presets } = require("../src/shader-graph/presets");
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "tua-presets-"));
try {
  for (const { id, source } of presets) fs.writeFileSync(path.join(dir, id + ".glsl"), source);
  fs.writeFileSync(path.join(dir, "main.lua"), `
function love.load()
    local failures = 0
    local count = 0
    for _, file in ipairs(love.filesystem.getDirectoryItems("")) do
        if file:match("%.glsl$") then
            count = count + 1
            local ok, err = pcall(function()
                local source = assert(love.filesystem.read(file))
                for _, mobile in ipairs({false, true}) do
                    local valid, message = love.graphics.validateShader(mobile, source)
                    assert(valid, message)
                end
                local shader = love.graphics.newShader(source)
                if shader:hasUniform("time") then shader:send("time", 0.42) end
                love.graphics.setShader(shader)
                love.graphics.rectangle("fill", 0, 0, 32, 32)
                love.graphics.flushBatch()
                love.graphics.setShader()
            end)
            if not ok then
                failures = failures + 1
                print(file, err)
            end
        end
    end
    print("LÖVE presets", count, "failed", failures)
    love.event.quit(count == ${presets.length} and failures == 0 and 0 or 1)
end
`);
  const run = spawnSync(process.env.TUA_LOVE_BIN || "love", [dir], { stdio: "inherit", timeout: 60000 });
  if (run.error) throw run.error;
  process.exitCode = run.status ?? 1;
} finally {
  fs.rmSync(dir, { recursive: true, force: true });
}
