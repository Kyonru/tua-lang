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

local function render(shader, canvas, sprite, noise, time)
    if shader:hasUniform("time") then shader:send("time", time) end
    if shader:hasUniform("noiseTexture") then shader:send("noiseTexture", noise) end
    love.graphics.setCanvas(canvas)
    love.graphics.clear()
    love.graphics.setShader(shader)
    love.graphics.draw(sprite, 0, 0, 0, canvas:getWidth() / sprite:getWidth(), canvas:getHeight() / sprite:getHeight())
    love.graphics.setShader()
    love.graphics.setCanvas()
    return canvas:newImageData()
end

local function check(id)
    local standalone, layer = compile(id), compile(id .. "-layer")
    local sprite, sample = texture(31, 19)
    local noise, noiseAt = texture(11, 7, true)
    for _, w in ipairs({32, 64}) do
        local h = w * 3 / 4
        local canvas = love.graphics.newCanvas(w, h)
        for _, time in ipairs({0, 2}) do
            local a = render(standalone, canvas, sprite, noise, time)
            local b = render(layer, canvas, sprite, noise, time)
            local tested = 0
            for y = 0, h - 1 do
                for x = 0, w - 1 do
                    local u, v = (x + 0.5) / w, (y + 0.5) / h
                    local original = sample(u, v)
                    local expected, tolerance = reference[id](u, v, time, sample, w, h, noiseAt)
                    if expected then
                        tested = tested + 1
                        local first, second = {a:getPixel(x, y)}, {b:getPixel(x, y)}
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
end

function love.load()
    love.graphics.setBlendMode("replace", "premultiplied")
    love.graphics.setColor(unpack(tint))
    local failures, count = 0, 0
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
