"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");

module.exports = function checkStages(original, edited, love) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "tua-varying-"));
  try {
    fs.writeFileSync(path.join(dir, "original.glsl"), original);
    fs.writeFileSync(path.join(dir, "edited.glsl"), edited);
    // Independent scalar channels and an alternate expression for the gradient.
    fs.writeFileSync(path.join(dir, "reference.glsl"), `
varying float horizontal;
varying float vertical;
#ifdef VERTEX
vec4 position(mat4 m, vec4 p) {
    horizontal = mix(0.08, 0.81, VertexTexCoord.x);
    vertical = mix(0.21, 0.68, VertexTexCoord.y);
    return m * p;
}
#endif
#ifdef PIXEL
vec4 effect(vec4 c, Image t, vec2 uv, vec2 s) {
    return vec4(horizontal, vertical, 0.25, 1.0);
}
#endif
`);
    fs.writeFileSync(path.join(dir, "main.lua"), `
local function check()
    local g = love.graphics
    local canvas = g.newCanvas(64, 64)
    local vertices = {}
    local indices = {}
    for y = 0, 4 do
        for x = 0, 4 do
            local u, v = x / 4, y / 4
            vertices[#vertices + 1] = {x * 16, y * 16, u * u, v * (0.7 + u * 0.3)}
            if x < 4 and y < 4 then
                local a = #vertices
                for _, i in ipairs({a, a + 1, a + 5, a + 1, a + 6, a + 5}) do
                    indices[#indices + 1] = i
                end
            end
        end
    end
    local mesh = g.newMesh(vertices, "triangles", "static")
    mesh:setVertexMap(indices)
    local function render(file)
        local src = assert(love.filesystem.read(file .. ".glsl"))
        for _, gles in ipairs({false, true}) do
            local valid, log = g.validateShader(gles, src)
            assert(valid, file .. " GLES=" .. tostring(gles) .. " " .. tostring(log))
        end
        g.setCanvas(canvas)
        g.clear()
        g.setShader(g.newShader(src))
        g.draw(mesh)
        g.setShader()
        g.setCanvas()
        return canvas:newImageData()
    end
    local initial = render("original")
    local actual = render("edited")
    local reference = render("reference")
    local changed = 0
    for y = 3, 63, 8 do
        for x = 5, 63, 8 do
            local a = {actual:getPixel(x, y)}
            local b = {reference:getPixel(x, y)}
            local r, g0 = initial:getPixel(x, y)
            if math.abs(a[1] - r) + math.abs(a[2] - g0) > 0.02 then
                changed = changed + 1
            end
            for c = 1, 4 do
                assert(math.abs(a[c] - b[c]) <= 1.01 / 255, "Mismatch at " .. x .. "," .. y)
            end
        end
    end
    assert(changed >= 48, "Expected a visible gradient change")
    print("SHADER_STAGE_PIXELS passed desktop, GLES and 64 interior samples on 32 triangles")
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
    assert.match(result.stdout, /SHADER_STAGE_PIXELS passed/);
    console.log(result.stdout.trim());
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
};

// Compare graph-authored GLSL with hand-written references on a subdivided
// unit mesh. Positions and texture coordinates both vary over [0, 1].
module.exports.compare = function compare(love, cases) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "tua-varying-types-"));
  try {
    for (const { name, actual, reference } of cases) {
      fs.writeFileSync(path.join(dir, name + "_actual.glsl"), actual);
      fs.writeFileSync(path.join(dir, name + "_ref.glsl"), reference);
    }
    fs.writeFileSync(path.join(dir, "main.lua"), `
local names = {${cases.map(c => JSON.stringify(c.name)).join(", ")}}

local function check()
    local g = love.graphics
    local canvas = g.newCanvas(64, 64)
    local vertices = {}
    local indices = {}
    for y = 0, 4 do
        for x = 0, 4 do
            local u, v = x / 4, y / 4
            vertices[#vertices + 1] = {u, v, u * u, v * (0.7 + u * 0.3)}
            if x < 4 and y < 4 then
                local a = #vertices
                for _, i in ipairs({a, a + 1, a + 5, a + 1, a + 6, a + 5}) do
                    indices[#indices + 1] = i
                end
            end
        end
    end
    local mesh = g.newMesh(vertices, "triangles", "static")
    mesh:setVertexMap(indices)
    local function render(file)
        local src = assert(love.filesystem.read(file .. ".glsl"))
        for _, gles in ipairs({false, true}) do
            local valid, log = g.validateShader(gles, src)
            assert(valid, file .. " GLES=" .. tostring(gles) .. " " .. tostring(log))
        end
        g.setCanvas(canvas)
        g.setBlendMode("replace", "premultiplied")
        g.clear(0, 0, 0, 0)
        g.setShader(g.newShader(src))
        g.push()
        g.scale(64)
        g.draw(mesh)
        g.pop()
        g.setShader()
        g.setBlendMode("alpha")
        g.setCanvas()
        return canvas:newImageData()
    end
    for _, name in ipairs(names) do
        local a = render(name .. "_actual")
        local b = render(name .. "_ref")
        local distinct = {}
        local count = 0
        for y = 3, 63, 8 do
            for x = 5, 63, 8 do
                local p = {a:getPixel(x, y)}
                local q = {b:getPixel(x, y)}
                for c = 1, 4 do
                    assert(math.abs(p[c] - q[c]) <= 1.01 / 255, name .. " mismatch at " .. x .. "," .. y .. " channel " .. c)
                end
                local key = string.format("%.3f %.3f %.3f", p[1], p[2], p[3])
                if not distinct[key] then
                    distinct[key] = true
                    count = count + 1
                end
            end
        end
        assert(count >= 32, name .. " expected an interpolated gradient, found " .. count .. " colors")
    end
    print("SHADER_STAGE_TYPES passed " .. table.concat(names, ", ") .. " on desktop, GLES and 64 interior samples")
end

function love.load()
    local ok, err = pcall(check)
    if not ok then
        print(err)
    end
    love.event.quit(ok and 0 or 1)
end
`);
    const args = process.platform === "darwin" ? [dir, "-ApplePersistenceIgnoreState", "YES"] : [dir];
    const result = spawnSync(love, args, { encoding: "utf8", timeout: 30000 });
    if (result.error) throw result.error;
    assert.equal(result.status, 0, result.stdout + result.stderr);
    assert.match(result.stdout, /SHADER_STAGE_TYPES passed/);
    console.log(result.stdout.trim());
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
};
