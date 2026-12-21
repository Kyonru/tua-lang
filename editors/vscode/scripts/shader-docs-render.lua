-- Render the real feature-tour GLSL against its own sprite at a fixed time.
-- Write the shader's RGBA directly so transparent examples composite cleanly.
local names = {
  "wave",
  "astronaut",
  "eclipse",
  "screen-print",
  "color-tiles",
  "billboard",
  "color-layers",
}

function love.load()
  local ok, message = pcall(function()
    local g = love.graphics
    local size = 384
    local output = assert(os.getenv("TUA_SHADER_CAPTURE_TEMP"))
    local sprite = g.newImage("assets/player.png")
    local canvas = g.newCanvas(size, size)
    for _, name in ipairs(names) do
      local shader = g.newShader("assets/" .. name .. ".glsl")
      if shader:hasUniform("time") then
        shader:send("time", 1.5)
      end
      g.setCanvas(canvas)
      g.clear(0, 0, 0, 0)
      g.setColor(1, 1, 1, 1)
      g.setBlendMode("replace", "premultiplied")
      g.setShader(shader)
      g.draw(sprite, 0, 0, 0, size / sprite:getWidth(), size / sprite:getHeight())
      g.setShader()
      g.setCanvas()
      local image = canvas:newImageData()
      if name == "wave" or name == "billboard" or name == "color-layers" then
        local transparent = false
        local visible = false
        for y = 0, size - 1, 8 do
          for x = 0, size - 1, 8 do
            local _, _, _, alpha = image:getPixel(x, y)
            transparent = transparent or alpha == 0
            visible = visible or alpha > 0.5
          end
        end
        assert(transparent and visible, name .. " must retain its transparent and visible pixels")
      end
      local file = assert(io.open(output .. "/" .. name .. ".png", "wb"))
      file:write(image:encode("png"):getString())
      file:close()
      shader:release()
    end
  end)
  if not ok then
    print(message)
  end
  love.event.quit(ok and 0 or 1)
end
