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

local function check()
    local white = love.image.newImageData(1, 1)
    white:setPixel(0, 0, 1, 1, 1, 1)
    local sprite = love.graphics.newImage(white)
    local canvas = love.graphics.newCanvas(9, 9)
    love.graphics.setBlendMode("replace", "premultiplied")
    checkLayers()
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
