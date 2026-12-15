local cases = {
-- FIXTURES
}

local function checkLayers()
    -- Three different colors and alphas under the left, center and right
    -- of the mask. A third of a turn permutes RGB to BRG.
    local source = [==[-- LAYERS]==]
    for _, mobile in ipairs({false, true}) do
        local valid, message = love.graphics.validateShader(mobile, source)
        assert(valid, message)
    end
    local texture = love.image.newImageData(3, 1)
    texture:setPixel(0, 0, 0.85, 0.4, 0.2, 0.25)
    texture:setPixel(1, 0, 0.6, 0.15, 0.95, 0.5)
    texture:setPixel(2, 0, 0.2, 0.7, 0.45, 0.75)
    local target = love.graphics.newCanvas(3, 1)
    love.graphics.setCanvas(target)
    love.graphics.setShader(love.graphics.newShader(source))
    love.graphics.draw(love.graphics.newImage(texture))
    love.graphics.setShader()
    love.graphics.setCanvas()
    local pixels = target:newImageData()
    for x = 0, 2 do
        local r, g, b, a = texture:getPixel(x, 0)
        local t = x * 0.425
        local expected = {r + t * (b - r), g + t * (r - g), b + t * (g - b), a}
        local actual = {pixels:getPixel(x, 0)}
        for i = 1, 4 do
            assert(math.abs(expected[i] - actual[i]) <= 2 / 255, ("layers x=%d channel=%d"):format(x, i))
        end
    end
    print("Color layers passed: left, center and right RGBA")
end

-- Exercise real derivatives and channel separation on a non-square,
-- nearest-filtered sprite. The center is transparent and its right
-- neighbor is a partially transparent green pixel.
local function checkSpatial()
    local texture = love.image.newImageData(5, 3)
    texture:setPixel(1, 1, 0.1, 0.2, 0.9, 1)
    texture:setPixel(3, 1, 0.2, 0.7, 0.4, 0.6)
    texture:setPixel(4, 1, 0.8, 0.1, 0.2, 1)
    local sprite = love.graphics.newImage(texture)
    sprite:setFilter("nearest", "nearest")
    local canvas = love.graphics.newCanvas(5, 3)
    local function render(definitions, expression, x, expected, atlas)
        local source = definitions .. "\nvec4 effect(vec4 c, Image s, vec2 uv, vec2 sc) { " .. expression .. " }"
        for _, mobile in ipairs({false, true}) do
            local valid, message = love.graphics.validateShader(mobile, source)
            assert(valid, message)
        end
        local shader = love.graphics.newShader(source)
        if atlas then
            shader:send("tiles", atlas)
        end
        love.graphics.setCanvas(canvas)
        love.graphics.setShader(shader)
        love.graphics.draw(sprite)
        love.graphics.setShader()
        love.graphics.setCanvas()
        local actual = {canvas:newImageData():getPixel(x, 1)}
        for i, value in ipairs(expected) do
            assert(math.abs(actual[i] - value) <= 2 / 255,
                ("%s at %d channel %d expected %.4f got %.4f"):format(expression, x, i, value, actual[i]))
        end
    end
    local effects = [==[-- EFFECTS]==]
    render(effects, "return tuaOutline2D(Texel(s,uv),uv,1.0,vec4(0.8,0.4,0.2,0.75),s);", 2, {0.8,0.4,0.2,0.75})
    render(effects, "return tuaChromaticAberration(uv,0.2,vec2(0.0),s);", 3, {0.8,0.7,0.0,0.6})
    render(effects, "return tuaMaskedWaterDisplace(vec4(0.3),uv,0.0,0.0,0.0,1.0,0.5,s);", 3, {0.3,0.3,0.3,0.3})
    render(effects, "return tuaTextureStrength(Texel(s,uv),1.0,0.5);", 3, {0.1,0.35,0.2,0.36})
    render(effects, "return tuaHitFlash(Texel(s,uv),vec4(1.0),0.5);", 3, {0.6,0.85,0.7,0.6})
    render(effects, "return vec4(tuaPixelate(uv,2.0),0.0,1.0);", 3, {0.4,0.0,0.0,1.0})
    local depth = [==[-- DEPTH]==]
    render(depth, "return tuaSpriteTextureSample(vec2(1.4,0.5),0.5,s);", 2, {0.8,0.1,0.2,0.5})
    render(depth, "return tuaFakeDepthShade(vec4(1.0),uv.x,0.6,vec2(-1.0,0.0),0.0,0.5,0.0);",
        2, {0.49694,0.49694,0.49694,0.6})
    local tiles = love.image.newImageData(2, 1)
    tiles:setPixel(0, 0, 1, 0, 0, 0.5)
    tiles:setPixel(1, 0, 0, 0, 1, 0.75)
    local atlas = love.graphics.newImage(tiles)
    atlas:setFilter("nearest", "nearest")
    local stack = "float m; float d; vec4 layer = tuaStackedSpriteSample(tiles,uv,2.0,1.0,20.0,vec2(0.0),0.0,0.9,m,d); "
    local withAtlas = "extern Image tiles;\n" .. depth
    render(withAtlas, stack .. "return layer;", 2, {4/7,0,3/7,0.875}, atlas)
    render(withAtlas, stack .. "return vec4(m,d,Texel(s,uv).gb);", 3, {0,0.75,0.7,0.4}, atlas)
    print("Spatial sprite and independent atlas readback passed")
end

local function checkTiles()
    local source = [==[-- TILES]==]
    for _, mobile in ipairs({false, true}) do
        local valid, message = love.graphics.validateShader(mobile, source)
        assert(valid, message)
    end
    -- A transparent sprite exposes the per-cell background. The zero
    -- seed yields the lower HSV bound, independent of the GPU's sine.
    local sprite = love.graphics.newImage(love.image.newImageData(16, 16))
    local canvas = love.graphics.newCanvas(16, 16)
    love.graphics.setCanvas(canvas)
    love.graphics.setShader(love.graphics.newShader(source))
    love.graphics.draw(sprite)
    love.graphics.setShader()
    love.graphics.setCanvas()
    local pixels = canvas:newImageData()
    local r, g, b, a = pixels:getPixel(0, 0)
    assert(math.abs(r - 0.375) < 0.005 and math.abs(g - 0.16875) < 0.005 and b == g and a == 1)
    local varied = false
    for y = 0, 15 do
        for x = 0, 15 do
            local rr, gg, bb = pixels:getPixel(x, y)
            local cr, cg, cb = pixels:getPixel(x - x % 4, y - y % 4)
            assert(rr == cr and gg == cg and bb == cb, "color changed within a tile")
            varied = varied or rr ~= r or gg ~= g or bb ~= b
        end
    end
    assert(varied, "all tiles had the same seed")
    -- A synthetic 7 × 7 atlas identifies each frame by its column and row.
    local atlas = love.image.newImageData(7, 7)
    atlas:mapPixel(function(x, y)
        return x / 6, y / 6, 0, 1
    end)
    local frames = love.graphics.newImage(atlas)
    frames:setFilter("nearest", "nearest")
    love.graphics.setCanvas(canvas)
    love.graphics.setShader(love.graphics.newShader(source))
    love.graphics.draw(frames, 0, 0, 0, 16 / 7)
    love.graphics.setShader()
    love.graphics.setCanvas()
    local rendered = canvas:newImageData()
    for y = 0, 15 do
        for x = 0, 15 do
            local column, row, blue = rendered:getPixel(x, y)
            local dx, dy = math.abs(x % 4 - 1.5), math.abs(y % 4 - 1.5)
            if dx == 1.5 and dy == 1.5 then
                -- The four corners lie outside a 15 degree rotated frame.
                -- Clamping alone would stretch its edge into the background.
                local r, g, b = pixels:getPixel(x, y)
                assert(column == r and row == g and blue == b, "sprite edge bled into tile")
            else
                assert(math.abs(column * 6 - math.floor(x / 4) - 2) < 0.02, "wrong sprite column")
                assert(math.abs(row * 6 - math.floor(y / 4) - 1) < 0.02, "wrong sprite row")
            end
        end
    end
    print("Seeded tile backgrounds and sprite frames passed")
end

local function animatedFixture(sprite, size)
    local canvas = love.graphics.newCanvas(size, size)
    local function compile(text)
        for _, mobile in ipairs({false, true}) do
            local valid, message = love.graphics.validateShader(mobile, text)
            assert(valid, message)
        end
        return love.graphics.newShader(text)
    end
    local function render(shader, time)
        shader:send("time", time)
        love.graphics.setCanvas(canvas)
        love.graphics.setShader(shader)
        love.graphics.draw(sprite, 0, 0, 0, size, size)
        love.graphics.setShader()
        love.graphics.setCanvas()
        return canvas:newImageData()
    end
    return compile, render
end

local function checkEclipse(sprite)
    local source = [==[-- ECLIPSE]==]
    local compile, render = animatedFixture(sprite, 256)
    local shader = compile(source)
    local crescent = render(shader, 0)
    local edited, count = source:gsub("0%.268", "0.18")
    assert(count == 1)
    local ring = render(compile(edited), 0)
    -- A point inside the sun is exposed when the moon shrinks.
    assert(crescent:getPixel(184, 161) < 0.5 and ring:getPixel(184, 161) > 0.94)
    assert(crescent:getPixel(127, 127) < 0.5 and ring:getPixel(127, 127) < 0.5)
    local quarter = render(shader, math.pi / 2)
    local function green(frame, x, y)
        return select(2, frame:getPixel(x, y))
    end
    assert(green(crescent, 227, 127) > 0.98 and green(quarter, 227, 127) < 0.8)
    assert(green(crescent, 127, 227) < 0.8 and green(quarter, 127, 227) > 0.98)
    print("Eclipse radius edit and satellite motion passed")
end

local function checkPrint(sprite)
    local source = [==[-- PRINT]==]
    local compile, render = animatedFixture(sprite, 192)
    local shader = compile(source)
    local first = render(shader, 0)
    local nextFrame = render(shader, 1)
    assert(render(shader, 0):getString() == first:getString(), "time drift in procedural texture")
    local finer = render(compile((source:gsub("0%.75, 1%.0%);", "1.5, 1.0);"))), 0)
    local moving, rescreened = 0, 0
    for y = 0, 191 do
        for x = 0, 191 do
            local r, g, b, a = first:getPixel(x, y)
            local rr, gg, bb = nextFrame:getPixel(x, y)
            if y < 96 then
                assert(r == rr and g == gg and b == bb, "time changed the sky")
            elseif math.abs(g - gg) > 0.05 then
                moving = moving + 1
            end
            assert(a == 1)
            if math.abs(r - finer:getPixel(x, y)) > 0.05 then
                rescreened = rescreened + 1
            end
        end
    end
    assert(moving > 300 and rescreened > 1000, "missing motion or dot-spacing change")
    print("Screen-print motion and dot spacing passed")
end

-- Compare entire binary masks, including the unlit background. Using a
-- non-square viewport catches signs and UV/pixel units that a center misses.
local function checkPixelMasks(sprite)
    local definitions = [==[-- PIXEL MASKS]==]
    local function render(w, h, expression)
        local source = definitions .. "\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) { return vec4(" .. expression .. "); }"
        for _, mobile in ipairs({false, true}) do
            local valid, message = love.graphics.validateShader(mobile, source)
            assert(valid, message)
        end
        local canvas = love.graphics.newCanvas(w, h)
        love.graphics.setCanvas(canvas)
        love.graphics.setShader(love.graphics.newShader(source))
        love.graphics.draw(sprite, 0, 0, 0, w, h)
        love.graphics.setShader()
        love.graphics.setCanvas()
        return canvas:newImageData()
    end
    local function assertMask(w, h, expression, expected)
        local image = render(w, h, expression)
        for y = 0, h - 1 do
            for x = 0, w - 1 do
                local value = image:getPixel(x, y)
                assert(value == (expected(x, y) and 1 or 0), ("%s at %d,%d got %f"):format(expression, x, y, value))
            end
        end
    end
    local function single(x, y)
        return x == 2 and y == 1
    end
    assertMask(16, 8, "tuaPixelPoint(uv, vec2(0.15625, 0.1875))", single)
    assertMask(16, 8, "tuaPixelPoint(vec2(1.0 - uv.x, uv.y), vec2(0.84375, 0.1875))", single)
    assertMask(16, 8, "tuaPixelLine(uv, vec2(0.15625, 0.1875), vec2(0.15625, 0.1875))", single)
    -- A point on a boundary must have one owner, even if the target
    -- backend reverses the screen Y axis.
    local edge = render(16, 8, "tuaPixelPoint(uv, vec2(0.5))")
    local count = 0
    for y = 0, 7 do
        for x = 0, 15 do
            count = count + edge:getPixel(x, y)
        end
    end
    assert(count == 1, "a point on a pixel corner must light one pixel")
    assertMask(16, 8, "tuaPixelPointGrid(uv, vec2(0.15625, 0.1875), 0.25)", function(x, y)
        return x % 4 == 2 and y % 2 == 1
    end)
    assertMask(16, 8, "tuaPixelRay(uv, vec2(0.15625, 0.1875), vec2(1.0, 0.0))", function(_, y)
        return y == 1
    end)
    assertMask(16, 8, "tuaPixelRay(uv, vec2(0.5), vec2(0.0))", function()
        return false
    end)
    assertMask(16, 8, "tuaPixelRays(uv, vec2(0.15625, 0.1875), vec2(0.0, -1.0), 0.25)", function(x)
        return x % 4 == 2
    end)
    assertMask(16, 8, "tuaPixelLine(uv, vec2(0.40625, 0.8125), vec2(0.09375, 0.1875))", function(x, y)
        return x == y and x >= 1 and x <= 6
    end)
    assertMask(16, 8, "tuaPixelLines(uv, vec2(0.15625, 0.1875), vec2(0.78125, 0.1875), 0.25)", function(x, y)
        return x >= 2 and x <= 12 and y % 2 == 1
    end)
    assertMask(16, 16, "tuaPixelCircle(uv, vec2(0.5), 0.25)", function(x, y)
        local a, b = math.abs(x - 7.5), math.abs(y - 7.5)
        return (math.max(a, b) - 0.5)^2 + math.min(a, b)^2 < 16
            and (math.max(a, b) + 0.5)^2 + math.min(a, b)^2 >= 16
    end)
    assertMask(16, 16, "tuaPixelPolygon(uv, vec2(0.5), 0.21875, 4.0, 0.0)", function(x, y)
        return math.max(math.abs(x - 7.5), math.abs(y - 7.5)) == 3.5
    end)
    assertMask(16, 16, "tuaPixelPolygon(uv, vec2(0.5), 0.22, 4.0, 45.0)", function(x, y)
        return math.abs(x - 7.5) + math.abs(y - 7.5) == 5
    end)
    print("Pixel Perfect binary masks passed")
end

local function checkDistanceMasks(sprite)
    local source = [==[-- DISTANCE MASKS
vec4 effect(vec4 c, Image image, vec2 uv, vec2 screen)
{
    float d = uv.x - 0.5;
    return vec4(tuaSDFSample(d, 0.0), tuaSDFSample(d, 0.03125),
                tuaSDFSampleStrip(d, -0.0078125, 0.0078125),
                tuaSDFSampleStrip(d, 0.1, -0.1));
}
]==]
    for _, mobile in ipairs({false, true}) do
        local valid, message = love.graphics.validateShader(mobile, source)
        assert(valid, message)
    end
    local shader = love.graphics.newShader(source)
    for _, width in ipairs({16, 32, 128}) do
        local target = love.graphics.newCanvas(width, 4)
        love.graphics.setCanvas(target)
        love.graphics.setShader(shader)
        love.graphics.draw(sprite, 0, 0, 0, width, 4)
        love.graphics.setShader()
        love.graphics.setCanvas()
        local image = target:newImageData()
        local total = 0
        for x = 0, width - 1 do
            local fill, shifted, strip, reversed = image:getPixel(x, 2)
            assert(fill == (x < width / 2 and 1 or 0) and reversed == 0)
            local limit = width * 0.53125
            assert(math.abs(shifted - math.min(1, math.max(0, limit - x))) < 0.005)
            if x == width / 2 - 1 or x == width / 2 then
                assert(math.abs(strip - width / 128) < 0.005)
            end
            total = total + strip
        end
        assert(math.abs(total - width / 64) < 0.01, "strip coverage changed with resolution")
    end
    print("SDF fills and fractional strip coverage passed")
end

local function check()
    local white = love.image.newImageData(1, 1)
    white:setPixel(0, 0, 1, 1, 1, 1)
    local sprite = love.graphics.newImage(white)
    local canvas = love.graphics.newCanvas(9, 9)
    love.graphics.setBlendMode("replace", "premultiplied")
    checkLayers()
    checkSpatial()
    checkTiles()
    checkPrint(sprite)
    checkEclipse(sprite)
    checkPixelMasks(sprite)
    checkDistanceMasks(sprite)
    local failures = 0
    for _, case in ipairs(cases) do
        local name, expected, source = unpack(case)
        local ok, err = pcall(function()
            for _, mobile in ipairs({false, true}) do
                local valid, message = love.graphics.validateShader(mobile, source)
                assert(valid, message)
            end
            local shader = love.graphics.newShader(source)
            love.graphics.setCanvas(canvas)
            love.graphics.clear(0.25, 0.25, 0.25, 1)
            love.graphics.setShader(shader)
            love.graphics.draw(sprite, 0, 0, 0, 9, 9)
            love.graphics.setShader()
            love.graphics.setCanvas()
            local pixel = {canvas:newImageData():getPixel(4, 4)}
            local channels = type(expected) == "number" and {expected} or expected
            for i, value in ipairs(channels) do
                assert(math.abs(pixel[i] - value) <= 2 / 255,
                    ("channel %d got %.5f, expected %.5f"):format(i, pixel[i], value))
            end
        end)
        love.graphics.setShader()
        love.graphics.setCanvas()
        if not ok then
            failures = failures + 1
            print(name, err, source)
        end
    end
    assert(failures == 0, failures .. " failed graphics checks")
    print("M2 readback passed", #cases)
end

function love.load()
    local ok, err = pcall(check)
    if not ok then
        print(err)
    end
    love.event.quit(ok and 0 or 1)
end
