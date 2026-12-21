-- Top-left origin, normalized pixel centers, nearest clamped sampling and
-- straight alpha. Check color even when alpha is zero. No gamma conversion.
local reference = require("reference")
local tint = {0.8, 0.6, 0.4, 0.75}
local function texture(w, h, noise)
    local data = love.image.newImageData(w, h)
    for y = 0, h - 1 do
        for x = 0, w - 1 do
            if noise then
                data:setPixel(x, y, x / w, y / h, ((3 * x + y) % 7) / 7, 1)
            else
                local alpha = x < w / 4 and 0 or (y < h / 2 and 0.4 or 1)
                data:setPixel(x, y, x / (w - 1), y / (h - 1), ((x + 3 * y) % 11) / 10, alpha)
            end
        end
    end
    local image = love.graphics.newImage(data)
    image:setFilter("nearest", "nearest")
    local function sample(u, v)
        local x = math.min(w - 1, math.max(0, math.floor(u * w)))
        local y = math.min(h - 1, math.max(0, math.floor(v * h)))
        return {data:getPixel(x, y)}
    end
    return image, sample
end

local function compile(name)
    local source = assert(love.filesystem.read(name .. ".glsl"))
    for _, mobile in ipairs({false, true}) do
        local valid, message = love.graphics.validateShader(mobile, source)
        assert(valid, name .. " " .. tostring(message))
    end
    return love.graphics.newShader(source)
end

local function render(shader, canvas, sprite, noise, time, direction)
    if direction then shader:send("passDirection", direction) end
    if shader:hasUniform("time") then shader:send("time", time) end
    for _, name in ipairs({"noiseTexture", "normalTexture", "distortTexture", "paletteTexture"}) do
        if shader:hasUniform(name) then shader:send(name, noise) end
    end
    love.graphics.setCanvas(canvas)
    love.graphics.clear()
    love.graphics.setShader(shader)
    love.graphics.draw(sprite, 0, 0, 0, canvas:getWidth() / sprite:getWidth(), canvas:getHeight() / sprite:getHeight())
    love.graphics.setShader()
    love.graphics.setCanvas()
    return canvas:newImageData()
end

-- Rasterize an independently displaced mesh with the stock pass-through
-- shader. Compare all channels, including the silhouette after translation.
local function checkMesh(standalone, layer, sprite, w, h, time)
    local function draw(shader)
        local vertices = {}
        for j = 0, 12 do
            for i = 0, 16 do
                local u, v = i / 16, j / 12
                local x, y = u * w, v * h
                if not shader then
                    x, y = x + 12 * math.sin(0.035 * y + 2.1 * time), y + 12 * math.cos(0.035 * x + 2.1 * time)
                end
                vertices[#vertices + 1] = {x, y, u, v}
            end
        end
        local mesh = love.graphics.newMesh(vertices, "triangles", "static")
        local map = {}
        for j = 0, 11 do
            for i = 1, 16 do
                local k = i + j * 17
                for _, index in ipairs({k, k + 1, k + 17, k + 1, k + 18, k + 17}) do
                    map[#map + 1] = index
                end
            end
        end
        mesh:setVertexMap(map)
        mesh:setTexture(sprite)
        local canvas = love.graphics.newCanvas(w + 32, h + 32)
        love.graphics.setCanvas(canvas)
        love.graphics.clear()
        if shader then shader:send("time", time) end
        love.graphics.setShader(shader)
        love.graphics.draw(mesh, 16, 16)
        love.graphics.setShader()
        love.graphics.setCanvas()
        return canvas:newImageData()
    end
    local expected = draw()
    for _, shader in ipairs({standalone, layer}) do
        local actual = draw(shader)
        local errors = 0
        for y = 0, h + 31 do
            for x = 0, w + 31 do
                local a, b = {actual:getPixel(x, y)}, {expected:getPixel(x, y)}
                for i = 1, 4 do
                    if math.abs(a[i] - b[i]) > 0.009 then errors = errors + 1 end
                end
            end
        end
        -- One rasterization tie at a triangle edge is allowed.
        assert(errors <= 4, "vertex wave mismatched channels " .. errors)
    end
end

local function check(id)
    local standalone, layer = compile(id), compile(id .. "-layer")
    local sprite, sample = texture(31, 19)
    local noise, noiseAt = texture(64, 7, true)
    if id == "texture-noise-water" then
        sprite, sample = texture(65, 33)
        assert(standalone:hasUniform("noiseTexture") and layer:hasUniform("noiseTexture"))
    end
    if id == "vertex-wave" then
        for _, w in ipairs({32, 64}) do
            for _, t in ipairs({0, 2}) do
                checkMesh(standalone, layer, sprite, w, w / 2, t)
            end
        end
        return
    end
    -- Dots and scanlines are visible only where they are wide enough.
    local widths = id == "halftone-dots" and {32, 64, 256} or id == "crt-screen" and {32, 512} or {32, 64}
    for _, w in ipairs(widths) do
        local h = w / 2
        local canvas = love.graphics.newCanvas(w, h)
        -- Bloom does not move. Check each of its two draws instead.
        for _, step in ipairs(id == "bloom" and {{1, 0}, {0, 1}} or {0, 2}) do
            local direction = id == "bloom" and step or nil
            local time = direction and 0 or step
            local a = render(standalone, canvas, sprite, noise, time, direction)
            local b = render(layer, canvas, sprite, noise, time, direction)
            local tested = 0
            for y = 0, h - 1 do
                for x = 0, w - 1 do
                    local u, v = (x + 0.5) / w, (y + 0.5) / h
                    local original = sample(u, v)
                    local first, second = {a:getPixel(x, y)}, {b:getPixel(x, y)}
                    local expected, tolerance = reference[id](u, v, time, sample, w, h, noiseAt, first, direction)
                    if expected then
                        tested = tested + 1
                        for i = 1, 4 do
                            local target = expected[i] * tint[i]
                            local mixed = target * 0.75 + original[i] * tint[i] * 0.25
                            local limit = tolerance or 0.009
                            if math.abs(first[i] - math.min(1, math.max(0, target))) > limit
                                or math.abs(second[i] - math.min(1, math.max(0, mixed))) > limit then
                                error(("%s %dx%d t=%g (%d,%d) channel %d got %.4f/%.4f expected %.4f/%.4f"):format(
                                    id, w, h, time, x, y, i, first[i], second[i], target, mixed))
                            end
                        end
                    end
                end
            end
            assert(tested > 0, id)
        end
    end
    if id == "film-grain" then
        reference.grainChecks()
    end
end

-- The preset shows green-blind. Check red-blind and blue-blind too.
local function colorBlindKinds()
    for _, kind in ipairs({0, 2}) do
        for _, suffix in ipairs({"", "-layer"}) do
            local source = assert(love.filesystem.read("color-blind-view" .. suffix .. ".glsl"))
            local changed, calls = source:gsub(", 1%.0, 1%.0%)", ", " .. kind .. ".0, 1.0)")
            assert(calls == 1, "the preset call")
            love.filesystem.write("color-blind-view-" .. kind .. suffix .. ".glsl", changed)
        end
        reference["color-blind-view-" .. kind] = function(...)
            reference.colorBlindKind = kind
            local expected = reference["color-blind-view"](...)
            reference.colorBlindKind = 1
            return expected
        end
        check("color-blind-view-" .. kind)
    end
end

-- The whole effect: both draws at half size, then added to the picture.
local function finishedBloom()
    local shader = compile("bloom")
    local w, h = 64, 32
    local scene = love.graphics.newCanvas(w, h)
    local across, down = love.graphics.newCanvas(w / 2, h / 2), love.graphics.newCanvas(w / 2, h / 2)
    local function bytes(value)
        return math.floor(math.min(1, math.max(0, value)) * 255 + 0.5) / 255
    end
    -- Linear filtering of a w x h picture, clamped at its edges.
    local function linear(at, sw, sh)
        return function(u, v)
            local x, y = u * sw - 0.5, v * sh - 0.5
            local left, top = math.floor(x), math.floor(y)
            local fx, fy = x - left, y - top
            local color = {0, 0, 0, 0}
            for _, p in ipairs({{0, 0, (1 - fx) * (1 - fy)}, {1, 0, fx * (1 - fy)}, {0, 1, (1 - fx) * fy}, {1, 1, fx * fy}}) do
                local c = at(math.min(sw - 1, math.max(0, left + p[1])), math.min(sh - 1, math.max(0, top + p[2])))
                for i = 1, 4 do color[i] = color[i] + c[i] * p[3] end
            end
            return color
        end
    end
    local function pass(sample, direction)
        local rows = {}
        for y = 0, h / 2 - 1 do
            rows[y] = {}
            for x = 0, w / 2 - 1 do
                local c = reference.bloom((x + 0.5) * 2 / w, (y + 0.5) * 2 / h, 0, sample, w / 2, h / 2, nil, nil, direction)
                rows[y][x] = {bytes(c[1]), bytes(c[2]), bytes(c[3]), 1}
            end
        end
        return linear(function(x, y) return rows[y][x] end, w / 2, h / 2)
    end
    love.graphics.push("all")
    love.graphics.reset()
    love.graphics.setCanvas(scene)
    love.graphics.clear(0, 0, 0, 1)
    love.graphics.setColor(1, 0.5, 0.1)
    love.graphics.rectangle("fill", 24, 10, 12, 8)
    love.graphics.setColor(0.3, 0.3, 0.4)
    love.graphics.rectangle("fill", 48, 4, 8, 20)
    love.graphics.setColor(1, 1, 1)
    love.graphics.setShader(shader)
    shader:send("passDirection", {1, 0})
    love.graphics.setCanvas(across)
    love.graphics.draw(scene, 0, 0, 0, 0.5)
    shader:send("passDirection", {0, 1})
    love.graphics.setCanvas(down)
    love.graphics.draw(across)
    love.graphics.setShader()
    love.graphics.setCanvas()
    local before = scene:newImageData()
    love.graphics.setCanvas(scene)
    love.graphics.setBlendMode("add")
    love.graphics.draw(down, 0, 0, 0, 2)
    love.graphics.pop()
    local after = scene:newImageData()
    local picture = linear(function(x, y) return {before:getPixel(x, y)} end, w, h)
    local glow = pass(pass(picture, {1, 0}), {0, 1})
    local lit = 0
    for y = 0, h - 1 do
        for x = 0, w - 1 do
            local old, new = {before:getPixel(x, y)}, {after:getPixel(x, y)}
            local light = glow((x + 0.5) / w, (y + 0.5) / h)
            for i = 1, 3 do
                local expected = math.min(1, old[i] + light[i])
                assert(math.abs(new[i] - expected) < 0.012,
                    ("finished bloom (%d,%d) channel %d got %.4f expected %.4f"):format(x, y, i, new[i], expected))
            end
            if old[1] == 0 and new[1] > 0.05 then lit = lit + 1 end
            -- The gray box is below the threshold and far from the bright one.
            if x >= 52 and x < 56 and y >= 4 and y < 24 then
                assert(math.abs(new[1] - old[1]) < 0.012, "dark parts do not glow")
            end
        end
    end
    assert(lit > 40, "the glow reaches past the bright box")
    print("Finished bloom matches CPU reference, lit pixels", lit)
end

local function reflection()
    local sprite = texture(65, 33)
    local canvas = love.graphics.newCanvas(96, 96)
    local before = render(compile("reflection"), canvas, sprite, nil, 0)
    local after = render(compile("reflection-edited"), canvas, sprite, nil, 0)
    local changed = 0
    for y = 0, 95 do
        for x = 0, 95 do
            local _, _, b = before:getPixel(x, y)
            local _, _, edited = after:getPixel(x, y)
            if b ~= edited then
                assert(y >= 61, "editing the reflection changed the sky")
                changed = changed + 1
            end
        end
    end
    assert(changed > 100, "reflection did not change")
    local authored = compile("authored")
    local original = compile("reflection")
    local astronaut = love.graphics.newImage("player.png")
    local count = 0
    for _, dimensions in ipairs({{256, 256}, {480, 320}}) do
        local target = love.graphics.newCanvas(unpack(dimensions))
        for _, time in ipairs({0, 0.75, 2}) do
            local expected = render(original, target, astronaut, nil, time)
            local actual = render(authored, target, astronaut, nil, time)
            assert(actual:getString() == expected:getString(), "graph-only astronaut differs at t=" .. time)
            count = count + 1
        end
    end
    print("Graph-only astronaut matched original RGBA bytes", count)
end

function love.load()
    love.graphics.setBlendMode("replace", "premultiplied")
    love.graphics.setColor(unpack(tint))
    local ok, err = pcall(reflection)
    if not ok then print(err) end
    local failures, count = ok and 0 or 1, 0
    ok, err = pcall(finishedBloom)
    if not ok then
        print(err)
        failures = failures + 1
    end
    ok, err = pcall(colorBlindKinds)
    if not ok then
        print(err)
        failures = failures + 1
    end
    for id in love.filesystem.lines("ids.txt") do
        local ok, err = pcall(check, id)
        if not ok then
            print(id, err)
            failures = failures + 1
        end
        count = count + 1
    end
    print("LÖVE presets standalone and layered", count, "failed", failures)
    love.event.quit(failures == 0 and count > 0 and 0 or 1)
end
