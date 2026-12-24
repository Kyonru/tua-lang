local scene = require("tuascene3d")

-- These checks place their scenes in front of a camera that looks toward +Z,
-- so +X lies to the left of each view. A new camera looks toward -Z.
local function facingPlusZ(options)
  local view = scene.camera(options)
  view:lookAt({ x = 0, y = 0, z = 0 }, { x = 0, y = 0, z = 1 })
  return view
end

local g = love.graphics
local near =
  { center = { x = 0, y = 0, z = 3 }, size = { x = 1, y = 1, z = 1 }, color = { 1, 0, 0 } }
local far =
  { center = { x = 0, y = 0, z = 7 }, size = { x = 4, y = 4, z = 1 }, color = { 0, 1, 0 } }

local function verify(options, first, second)
  local view = facingPlusZ(options)
  view:setViewport(10, 5, 80, 80)
  view:setProjectionOffset(12, -7)
  local world = scene.world()
  world:addBox(first)
  world:addBox(second)
  local out = g.newCanvas(100, 100)
  g.setCanvas(out)
  g.clear(0, 0, 1, 1)
  g.setColor(0.25, 0.5, 0.75)
  world:draw(view, "solid")
  assert(g.getCanvas() == out and math.abs(g.getColor() - 0.25) < 0.01)
  g.setCanvas()
  local pixels = out:newImageData()
  local r, g1, b = pixels:getPixel(62, 38)
  assert(r > 0.4 and g1 < 0.01 and b < 0.01, ("front %f %f %f"):format(r, g1, b))
  local x = options.projection == "perspective" and 60 or 65
  r, g1, b = pixels:getPixel(x + 12, 38)
  assert(g1 > 0.4 and r < 0.01 and b < 0.01, ("back %f %f %f"):format(r, g1, b))
  assert(select(3, pixels:getPixel(0, 0)) == 1)
  pixels:release()
  out:release()
end

local function verifySprite(options)
  local view = facingPlusZ(options)
  view:setViewport(0, 0, 100, 100)
  local world = scene.world()
  -- The view looks toward +Z, so this box at +X covers the left of the view.
  world:addBox({
    center = { x = 1, y = 0, z = 3 },
    size = { x = 1.5, y = 3, z = 1 },
    color = { 1, 0, 0 },
  })
  local data = love.image.newImageData(4, 4)
  for y = 0, 3 do
    for x = 0, 3 do
      data:setPixel(x, y, 1, 0, 1, x < 2 and 1 or 0)
    end
  end
  local front = g.newImage(data)
  data:mapPixel(function()
    return 1, 1, 0, 1
  end)
  local back = g.newImage(data)
  front:setFilter("nearest", "nearest")
  local target = g.newCanvas(100, 100)
  g.setCanvas(target)
  g.clear(0, 0, 1, 1)
  local saved
  world:draw(view, "solid", function(frame)
    saved = frame
    frame:billboard(front, { x = 0, y = -2, z = 4 }, { height = 4 })
    frame:billboard(back, { x = 0, y = 0, z = 6 }, { height = 6, anchor = "center" })
  end)
  assert(not pcall(saved.billboard, saved, front, { x = 0, y = 0, z = 4 }, { height = 2 }))
  g.setCanvas()
  local pixels = target:newImageData()
  local r, green, b = pixels:getPixel(40, 50)
  assert(r > 0.4 and green < 0.01 and b < 0.01, "box must cover left side of sprite")
  r, green, b = pixels:getPixel(48, 50)
  assert(r > 0.9 and green < 0.01 and b > 0.9, "opaque sprite must cover farther sprite")
  r, green, b = pixels:getPixel(56, 50)
  assert(r > 0.9 and green > 0.9 and b < 0.01, "transparent texel must leave depth free")
  pixels:release()
  target:release()
  front:release()
  back:release()
  data:release()
end

local function verifyStack(options)
  local data = love.image.newImageData(8, 8)
  data:mapPixel(function(x, y)
    local layer = math.floor(y / 4) * 2 + math.floor(x / 4)
    if layer == 0 then
      return 1, 1, 0, 1
    end
    if layer == 1 and x % 4 == 0 then
      return 0, 1, 0, 1
    end
    if layer == 2 and x % 4 >= 2 then
      return 1, 0, 1, 1
    end
    return 0, 0, 0, 0
  end)
  local sheet = g.newImage(data)
  sheet:setFilter("nearest", "nearest")
  assert(not pcall(scene.spriteStack, sheet, { columns = 3, rows = 1, slices = 2 }))
  assert(not pcall(scene.spriteStack, sheet, { columns = 2, rows = 2, slices = 5 }))
  local stack = scene.spriteStack(sheet, { columns = 2, rows = 2, slices = 3 })
  local view = facingPlusZ(options)
  view:lookAt({ x = 0, y = 8, z = 0 }, { x = 0, y = 0, z = 0 })
  view:setViewport(0, 0, 160, 160)
  local canvas = g.newCanvas(160, 160)
  for _, yaw in ipairs({ 0, math.pi / 2 }) do
    local function position(x, y)
      return { x = x * math.cos(yaw), y = y, z = -x * math.sin(yaw) }
    end
    local world = scene.world()
    world:addBox({
      center = position(-0.8, 0.5),
      size = { x = 0.5, y = 0.3, z = 0.5 },
      color = { 1, 0, 0 },
    })
    g.setCanvas(canvas)
    g.clear(0, 0, 1, 1)
    world:draw(view, "solid", function(frame)
      frame:stack(stack, { position = position(0, 0), yaw = yaw }, {
        width = 4,
        depth = 2,
        height = 2,
      })
    end)
    g.setCanvas()
    local pixels = canvas:newImageData()
    local function check(x, y, r, g, b, label)
      local at = view:project(position(x, y))
      local red, green, blue = pixels:getPixel(math.floor(at.x), math.floor(at.y))
      assert(
        math.abs(red - r) < 0.05 and math.abs(green - g) < 0.05 and math.abs(blue - b) < 0.05,
        ("%s at %.1f %.1f: %.2f %.2f %.2f"):format(label, at.x, at.y, red, green, blue)
      )
    end
    check(-1.85, 1, 0, 1, 0, "middle slice")
    check(-0.8, 0.65, 1, 0, 0, "cover above bottom slice")
    check(-0.2, 0, 1, 1, 0, "bottom through upper cutouts")
    check(0.8, 2, 1, 0, 1, "upper slice from second atlas row")
    pixels:release()
  end
  canvas:release()
  sheet:release()
  data:release()
end

local function verifyRampMaterial(yaw)
  local view = facingPlusZ({ projection = "orthographic", span = 5 })
  view:setViewport(0, 0, 100, 100)
  local world = scene.world()
  world:addRamp({
    center = { x = 0, y = 0, z = 5 },
    size = { x = 2, y = 2, z = 2 },
    scale = { x = 2, y = 1, z = 1 },
    yaw = yaw,
    material = { color = { 0.7, 0, 0 }, outlineWidth = 0.16, ditherLevels = 2 },
  })
  local target = g.newCanvas(100, 100)
  g.setCanvas(target)
  g.clear(0, 0, 1, 1)
  world:draw(view, "solid")
  g.setCanvas()
  local pixels = target:newImageData()
  -- The view looks toward +Z, so the unturned ramp rises toward the left.
  local function pixel(x, y)
    if yaw == 0 then
      x = 99 - x
    end
    local r, _, b = pixels:getPixel(x, y)
    return r, b
  end
  assert(select(2, pixel(25, 40)) > 0.9, "empty half above wedge")
  assert(select(2, pixel(70, 56)) < 0.01, "wedge face covers background")
  local bright, dark = 0, 0
  for x = 68, 71 do
    for y = 54, 57 do
      if pixel(x, y) > 0.9 then
        bright = bright + 1
      else
        dark = dark + 1
      end
    end
  end
  assert(bright > 0 and dark > 0, "ordered material tones")
  for y = 49, 53 do
    local red, blue = pixel(89, y)
    assert(red < 0.01 and blue < 0.01, "visible black end edge")
  end
  pixels:release()
  target:release()
end

local function verifyTilt()
  local world = scene.world()
  local handle = world:addBox({
    center = { x = 0, y = 0, z = 5 },
    size = { x = 4, y = 0.5, z = 1 },
    roll = math.pi / 4,
    color = { 1, 0, 0 },
  })
  local view = facingPlusZ({ projection = "orthographic", span = 5 })
  view:setViewport(0, 0, 100, 100)
  local target = g.newCanvas(100, 100)
  g.setCanvas(target)
  g.clear(0, 0, 1, 1)
  world:draw(view, "solid")
  g.setCanvas()
  local pixels = target:newImageData()
  -- The view looks toward +Z, so the raised +X end appears at the upper left.
  for _, sample in ipairs({ { 29, 30, true }, { 29, 70, false } }) do
    local x, y, expected = sample[1], sample[2], sample[3]
    local hit = world:raycast(view:screenRay(x + 0.5, y + 0.5), 10)
    local red = pixels:getPixel(x, y)
    assert((hit ~= nil and hit.instance == handle) == expected)
    assert((red > 0.4) == expected)
  end
  pixels:release()
  target:release()
end

local function verifyTexturedMaterial(stackMode)
  local view = facingPlusZ({ projection = "orthographic", span = 5 })
  view:setViewport(0, 0, 100, 100)
  local at = { x = 0, y = 0, z = 5 }
  if stackMode then
    view:lookAt({ x = 0, y = 5, z = 5 }, at)
  end
  local data = love.image.newImageData(stackMode and 32 or 16, 16)
  data:mapPixel(function(x)
    return 1, 1, 1, x < 8 and 0 or 1
  end)
  local image = g.newImage(data)
  image:setFilter("nearest", "nearest")
  local material = { color = { 0, 0.75, 0 }, outlineWidth = 0.4, ditherLevels = 3 }
  local world = scene.world()
  local target = g.newCanvas(100, 100)
  g.setCanvas(target)
  g.clear(0, 0, 1, 1)
  world:draw(view, "solid", function(frame)
    if stackMode then
      local asset = scene.spriteStack(image, { columns = 2, rows = 1, slices = 1 })
      frame:stack(asset, { position = at }, {
        width = 4,
        height = 1,
        depth = 4,
        material = material,
      })
    else
      frame:billboard(image, at, { height = 4, anchor = "center", material = material })
    end
    -- Keep this marker at the left of the view. Looking straight down, +X is
    -- on the right; looking toward +Z, it is on the left.
    local left = stackMode and -2 or 2
    frame:billboard(image, { x = left, y = 0, z = 5 }, { height = 0.5, anchor = "center" })
  end)
  g.setCanvas()
  local pixels = target:newImageData()
  local wr, wg, wb = pixels:getPixel(12, 50)
  assert(wr > 0.95 and wg > 0.95 and wb > 0.95, "material must stay on its own object")
  assert(select(3, pixels:getPixel(35, 60)) > 0.9, "transparent hole must preserve background")
  for _, x in ipairs({ 53, 87 }) do
    local r, green, b = pixels:getPixel(x, 60)
    assert(r < 0.01 and green < 0.01 and b < 0.01, "inner and outer silhouette edges")
  end
  local low, high = 1, 0
  for x = 66, 69 do
    local r, green, b = pixels:getPixel(x, 60)
    assert(r < 0.01 and b < 0.01, "texture tint")
    low, high = math.min(low, green), math.max(high, green)
  end
  assert(low > 0.45 and low < 0.55 and high > 0.95, "dithered green tones")
  pixels:release()
  target:release()
  image:release()
  data:release()
end

local function verifyBillboardBatches()
  local world = scene.world()
  local view = facingPlusZ({ projection = "orthographic", span = 4 })
  view:setViewport(0, 0, 80, 80)
  local target = g.newCanvas(80, 80)
  local data = love.image.newImageData(2, 2)
  data:mapPixel(function()
    return 1, 1, 1, 1
  end)
  local whiteImage = g.newImage(data)
  data:mapPixel(function()
    return 0, 1, 0, 1
  end)
  local greenImage = g.newImage(data)
  local stack = scene.spriteStack(greenImage, { columns = 1, rows = 1, slices = 1 })
  local red = { height = 0.5, anchor = "center", material = { color = { 1, 0, 0 } } }
  local plain = { height = 0.5, anchor = "center" }
  -- The view looks toward +Z, so +X lies to its left.
  local center = { x = 0, y = 0, z = 4 }
  local side = { x = 1, y = 0, z = 4 }
  local function render(expectedCalls, submit)
    g.setCanvas(target)
    g.clear(0, 0, 1, 1)
    g.flushBatch()
    local before = g.getStats().drawcalls
    world:draw(view, "solid", submit)
    g.flushBatch()
    local calls = g.getStats().drawcalls - before
    assert(calls == expectedCalls, ("expected %d draws, got %d"):format(expectedCalls, calls))
    g.setCanvas()
  end
  for _, count in ipairs({ 1, 5, 64, 3 }) do
    render(2, function(frame)
      for i = 1, count do
        frame:billboard(whiteImage, i == count and center or side, red)
      end
    end)
  end
  local perspective = facingPlusZ({ projection = "perspective", fovY = math.pi / 2 })
  perspective:setViewport(0, 0, 80, 80)
  -- Looking toward +Z, -X lies to the right: this point is just past the right edge.
  local edge = { x = -4.2, y = 0, z = 4 }
  assert(not perspective:sphereVisible(edge, 0.05))
  assert(perspective:sphereVisible(edge, 0.2))
  perspective:setProjectionOffset(-10, 0)
  assert(perspective:sphereVisible(edge, 0.05))
  perspective:setFovY(math.pi / 4)
  assert(not perspective:sphereVisible(edge, 0.05))
  assert(perspective:sphereVisible({ x = 0, y = 0, z = -0.1 }, 0.2))
  assert(not perspective:sphereVisible({ x = 0, y = 0, z = -1 }, 0.2))
  assert(not pcall(scene.billboardBatch, greenImage, {}, 0))
  -- From +Z, a world-X card fills the center while a world-Z card is edge-on.
  for _, yaw in ipairs({ 0, math.pi / 2 }) do
    local fixed = scene.billboardBatch(greenImage, { { position = center, height = 1, yaw = yaw } })
    render(2, function(frame)
      frame:billboardBatch(fixed)
    end)
    local image = target:newImageData()
    local green = select(2, image:getPixel(36, 30))
    assert(math.abs(green - (yaw == 0 and 1 or 0)) < 0.02, "fixed heading lost")
    image:release()
    fixed:release()
  end
  local retained = scene.billboardBatch(greenImage, {
    { position = center, height = 1 },
    { position = { x = 200, y = 0, z = 4 }, height = 1 },
  }, 8)
  render(2, function(frame)
    frame:billboardBatch(retained)
  end)
  local pixels = target:newImageData()
  assert(select(2, pixels:getPixel(40, 30)) > 0.9)
  assert(select(3, pixels:getPixel(40, 45)) > 0.9)
  pixels:release()
  render(0, function(frame)
    frame:billboardBatch(retained, 1)
  end)
  render(2, function(frame)
    frame:billboardBatch(retained, 3.9)
  end)
  local sway = { x = -1, z = 0, phase = -math.pi / 2, waveX = 0, waveZ = 0 }
  local function verifyRootedTip(expected)
    local image = target:newImageData()
    assert(math.abs(select(2, image:getPixel(57, 23)) - expected) < 0.02)
    assert(select(2, image:getPixel(36, 39)) > 0.98, "billboard foot moved")
    image:release()
  end
  render(2, function(frame)
    frame:billboardBatch(retained, nil, sway)
  end)
  verifyRootedTip(1)
  render(2, function(frame)
    frame:billboardBatch(retained)
  end)
  verifyRootedTip(0)
  render(2, function(frame)
    frame:billboard(greenImage, center, { height = 1, tipOffset = { x = -1, y = 0, z = 0 } })
  end)
  verifyRootedTip(1)
  view:setProjectionOffset(400, 0)
  render(0, function(frame)
    frame:billboardBatch(retained)
  end)
  view:setProjectionOffset(0, 0)
  retained:release()
  retained:release()
  assert(not pcall(world.draw, world, view, "solid", function(frame)
    frame:billboardBatch(retained)
  end))
  local views = scene.directionalSprite(whiteImage, { directions = 2 })
  render(2, function(frame)
    frame:directional(views, { position = side, yaw = 0 }, plain)
    frame:directional(views, { position = center, yaw = math.pi }, plain)
    frame:billboard(whiteImage, side, plain)
  end)
  render(3, function(frame)
    local outline = { outlineWidth = 0.1 }
    frame:billboard(whiteImage, side, { height = 1, material = outline })
    frame:billboard(whiteImage, center, { height = 1, material = { outlineWidth = 0.1 } })
    frame:billboard(whiteImage, side, { height = 2, material = outline })
  end)
  -- White-green-white at equal depth: merging nonconsecutive white runs
  -- would draw white first at the center and hide the green sprite.
  render(4, function(frame)
    frame:billboard(whiteImage, side, plain)
    frame:billboard(greenImage, center, plain)
    frame:billboard(whiteImage, center, plain)
  end)
  local pixels = target:newImageData()
  local r, green = pixels:getPixel(40, 40)
  assert(r < 0.01 and green > 0.99, "batching changed coplanar submission order")
  pixels:release()
  render(4, function(frame)
    frame:billboard(whiteImage, center, red)
    frame:billboard(whiteImage, side, plain)
    frame:stack(stack, { position = center }, { width = 1, depth = 1, height = 1 })
    frame:billboard(whiteImage, side, plain)
  end)
  pixels = target:newImageData()
  assert(pixels:getPixel(40, 40) > 0.99 and select(2, pixels:getPixel(40, 40)) < 0.01)
  assert(select(2, pixels:getPixel(20, 40)) > 0.99)
  pixels:release()
  -- A short run following a long one must draw only its live indices.
  render(2, function(frame)
    frame:billboard(whiteImage, side, plain)
  end)
  pixels = target:newImageData()
  assert(select(3, pixels:getPixel(40, 40)) == 1 and pixels:getPixel(40, 40) == 0)
  pixels:release()
  target:release()
  greenImage:release()
  whiteImage:release()
  data:release()
end

local function verifyCustomDepth()
  local pass = scene.depthPass()
  if not g.getCanvasFormats().r32f then
    assert(pass:render(function()
      error("unavailable depth pass ran")
    end) == nil)
    return
  end
  local target = g.newCanvas(8, 4, { dpiscale = 2 })
  g.setCanvas(target)
  local function fill(w, h)
    assert(w == 8 and h == 4)
    g.clear(9, 0, 0, 1)
  end
  local map = pass:render(fill)
  assert(g.getCanvas() == target and map:getDPIScale() == 2)
  assert(map:newImageData():getPixel(0, 0) == 9)
  assert(pass:render(fill) == map)
  assert(not pcall(function()
    pass:render(function()
      error("fixture")
    end)
  end))
  assert(g.getCanvas() == target and pass:render(fill) == map)
  g.setCanvas()
  local replacement = pass:render(function() end)
  assert(replacement ~= map and replacement:newImageData():getPixel(0, 0) > 100000)
  pass:release()
  assert(not pcall(pass.render, pass, fill))
  map:release()
  target:release()
end

local function verifyTerrain()
  local grid = { originX = -2, originZ = -1, cellsX = 1, cellsZ = 1, spacingX = 4, spacingZ = 2 }
  local samples = { 0, 0, 0, 4 }
  local field = scene.heightfield(grid, samples)
  samples[4], grid.spacingX = 99, 8
  local world = scene.world()
  local ground = world:addTerrain(field, { color = { 1, 0, 0 } })
  local platform = world:addBox({
    center = { x = 0, y = 0.9, z = 0 },
    size = { x = 4, y = 0.2, z = 2 },
    color = { 0, 1, 0 },
  })
  local view = facingPlusZ({ projection = "orthographic", span = 4 })
  view:setViewport(0, 0, 80, 80)
  view:lookAt({ x = 0, y = 8, z = 0 }, { x = 0, y = 0, z = 0 })
  local output = g.newCanvas(80, 80)
  g.setCanvas(output)
  world:draw(view, "solid")
  g.setCanvas()
  local pixels = output:newImageData()
  for _, p in ipairs({ { x = -1, y = 1, z = -0.5 }, { x = 1.5, y = 2.5, z = 0.5 } }) do
    local screen = view:project(p)
    local hit = assert(world:raycast(view:screenRay(screen.x, screen.y), 10))
    local r, green = pixels:getPixel(math.floor(screen.x), math.floor(screen.y))
    if p.x < 0 then
      assert(hit.instance == platform and green > 0.9 and r < 0.1)
    else
      assert(hit.instance == ground and r > 0.9 and green < 0.1)
      assert(
        math.abs(hit.point.y - p.y) < 1e-8 and math.abs(hit.normal.z + 2 / math.sqrt(6)) < 1e-8
      )
    end
  end
  pixels:release()
  output:release()
end

local function verifyPlane()
  local world = scene.world()
  world:addPlane({
    center = { x = 0, y = 0, z = 0 },
    width = 2,
    depth = 2,
    material = { color = { 1, 0, 0 }, outlineWidth = 0.1 },
  })
  local view = facingPlusZ({ projection = "orthographic", span = 4 })
  view:setViewport(0, 0, 64, 64)
  local output = g.newCanvas(64, 64)
  for _, sign in ipairs({ -1, 1 }) do
    view:lookAt({ x = 0, y = sign * 4, z = 0 }, { x = 0, y = 0, z = 0 })
    g.setCanvas(output)
    g.clear(0, 0, 0, 1)
    world:draw(view, "wireframe")
    world:draw(view, "solid")
    g.setCanvas()
    local pixels = output:newImageData()
    assert(pixels:getPixel(32, 32) > 0.9)
    assert(pixels:getPixel(8, 8) < 0.1)
    pixels:release()
  end
  output:release()
end

local function verifyEffects()
  local addRed = g.newShader([[
    vec4 effect(vec4 c, Image image, vec2 uv, vec2 p) {
      return Texel(image, uv) + vec4(0.3, 0.0, 0.0, 0.0);
    }
  ]])
  local flip = g.newShader([[
    vec4 effect(vec4 c, Image image, vec2 uv, vec2 p) {
      return Texel(image, uv).bgra;
    }
  ]])
  local stack = scene.effectStack({ addRed, flip, addRed })
  for _, size in ipairs({ 8, 16 }) do
    local out = g.newCanvas(size, size, { dpiscale = 2 })
    g.setCanvas(out)
    assert(not pcall(stack.draw, stack, function()
      error("draw failed")
    end))
    assert(g.getCanvas() == out)
    stack:draw(function()
      local w, h = g.getCanvas():getDimensions()
      assert(w == size and h == size and g.getCanvas():getDPIScale() == 2)
      g.clear(0, 0, 0.2, 1)
    end)
    assert(g.getCanvas() == out)
    g.setCanvas()
    local pixels = out:newImageData()
    local r, _, b = pixels:getPixel(size, size)
    assert(math.abs(r - 0.5) < 0.02 and math.abs(b - 0.3) < 0.02)
    pixels:release()
    out:release()
  end
  stack:release()
  assert(not pcall(stack.draw, stack, function() end))
  addRed:release()
  flip:release()
end

local function verifyPaint()
  local world = scene.world()
  -- The camera looks toward +Z, so +X lies to the left of the view.
  world:addBox({
    center = { x = 1, y = 0, z = 2 },
    size = { x = 2, y = 4, z = 0.2 },
    color = { 0, 1, 0 },
  })
  local camera = facingPlusZ({ projection = "orthographic", span = 4 })
  camera:setViewport(0, 0, 80, 80)
  local ring = scene.billboardArt(function(p)
    p:setColor(1, 0, 0)
    p:setLineWidth(0.25)
    p:circle("line", 0, 0, 1)
  end)
  local out = g.newCanvas(80, 80)
  g.setCanvas(out)
  g.clear(0, 0, 0, 1)
  world:draw(camera, "solid", function(frame)
    frame:billboardAt({ x = 0, y = 0, z = 4 }, { opacity = 0.5 }, ring)
    frame:billboardAt({ x = -1.4, y = -0.7, z = 4 }, { opacity = 0.25, scale = 0.5 }, ring)
    assert(not pcall(frame.billboardAt, frame, { x = 0, y = 0, z = 1 }, {}, function(p)
      p:rectangle("fill", -1, -1, 2, 2)
      error("discard partial paint")
    end))
    frame:billboardAt({ x = 0, y = 0, z = 4 }, {}, function(p)
      p:push()
      p:translate(0.5, 0)
      p:rotate(math.pi / 2)
      p:setColor(0, 0, 1)
      p:setLineWidth(0.12)
      p:line(-0.3, 0, 0.3, 0)
      p:pop()
    end)
  end)
  assert(g.getCanvas() == out)
  g.setCanvas()
  local pixels = out:newImageData()
  local r, green = pixels:getPixel(19, 40)
  assert(r < 0.05 and green > 0.4, "near box must cover ring")
  r = pixels:getPixel(60, 40)
  assert(math.abs(r - 0.5) < 0.05, "uncovered half-opacity ring")
  assert(math.abs(pixels:getPixel(78, 54) - 0.25) < 0.05, "second placement scale and opacity")
  assert(select(3, pixels:getPixel(50, 41)) > 0.9, "transformed stroke")
  assert(pixels:getPixel(44, 40) < 0.05, "ring center should stay clear")
  pixels:release()
  out:release()
end

local function verifyLiveGeometry()
  local world = scene.world()
  local camera = facingPlusZ({ projection = "orthographic", span = 4 })
  camera:setViewport(0, 0, 64, 64)
  local spec =
    { center = { x = 0, y = 0, z = 3 }, size = { x = 1, y = 1, z = 1 }, color = { 1, 0, 0 } }
  local hidden = world:addBox({ center = spec.center, size = spec.size, visible = false })
  spec.collision = false
  local red = world:addBox(spec)
  local out = g.newCanvas(64, 64)
  local function middle()
    g.setCanvas(out)
    g.clear(0, 0, 0, 1)
    world:draw(camera, "solid")
    g.setCanvas()
    local data = out:newImageData()
    local r, green = data:getPixel(32, 32)
    data:release()
    return r, green
  end
  local ray = { origin = { x = 0, y = 0, z = 0 }, direction = { x = 0, y = 0, z = 1 } }
  assert(world:raycast(ray, 5).instance == hidden)
  assert(middle() > 0.4)
  red:setTransform({ center = { x = 1.4, y = 0, z = 3 } })
  assert(middle() < 0.05)
  world:remove(red)
  assert(middle() < 0.05)
  g.setCanvas(out)
  g.clear(0, 0, 0, 1)
  g.setColor(1, 1, 1, 1)
  world:draw(camera, "wireframe")
  g.setCanvas()
  local wire = out:newImageData()
  for y = 0, 63 do
    for x = 0, 63 do
      assert(wire:getPixel(x, y) < 0.05, "hidden collider drew a wireframe edge")
    end
  end
  wire:release()
  spec.color = { 0, 1, 0 }
  world:addBox(spec)
  local r, green = middle()
  assert(r < 0.05 and green > 0.4)
  hidden:setTransform({ center = { x = -1, y = 0, z = 3 } })
  assert(not world:raycast(ray, 5))
  world:remove(hidden)
  assert(select(2, middle()) > 0.4)
  world:release()
  assert(not pcall(world.draw, world, camera, "solid"))
  out:release()
end

local function verifyDirectional()
  local pixels = love.image.newImageData(16, 12)
  -- Four colored columns, a middle row with two views, and a single asymmetric top.
  pixels:mapPixel(function(x, y)
    local column = math.floor(x / 4)
    if y >= 8 then
      return 1, x < 2 and 1 or 0, 1, 1
    end
    if y >= 4 then
      return 0, 1, column == 0 and 1 or 0, 1
    end
    return column == 0 and 1 or 0, column == 1 and 1 or 0, column == 2 and 1 or 0, 1
  end)
  local sheet = g.newImage(pixels)
  local sprite = scene.directionalSprite(sheet, {
    rows = {
      { elevation = -0.5, directions = 4 },
      { elevation = 0.5, directions = 2 },
      { elevation = math.pi / 2, directions = 1 },
    },
  })
  assert(not pcall(scene.directionalSprite, sheet, { directions = 3 }))
  assert(not pcall(scene.directionalSprite, sheet, {
    rows = {
      { elevation = 0, directions = 1 },
      { elevation = -1, directions = 2 },
    },
  }))
  local world = scene.world()
  local view = facingPlusZ({ projection = "orthographic", span = 4 })
  local perspective = facingPlusZ({ projection = "perspective", fovY = math.pi / 2 })
  local target = g.newCanvas(80, 80)
  local origin = { x = 0, y = 0, z = 0 }
  local function sample(camera, eye, yaw, sx, sy)
    camera:lookAt(eye, origin)
    camera:setViewport(0, 0, 80, 80)
    g.setCanvas(target)
    g.clear(0, 0, 0, 1)
    world:draw(camera, "solid", function(frame)
      frame:directional(sprite, { position = origin, yaw = yaw }, { height = 2, anchor = "center" })
    end)
    g.setCanvas()
    local data = target:newImageData()
    local r, green, b = data:getPixel(sx or 40, sy or 40)
    data:release()
    return r > 0.9, green > 0.9, b > 0.9
  end
  -- This placement is to the side of the optical axis. Its side view wins in
  -- perspective even though the camera looks straight down the Z axis.
  perspective:lookAt({ x = 0, y = 0, z = 0 }, { x = 0, y = 0, z = 1 })
  perspective:setViewport(0, 0, 80, 80)
  local placement = { x = 2.4, y = 0.4, z = 3 }
  g.setCanvas(target)
  g.clear(0, 0, 0, 1)
  world:draw(perspective, "solid", function(frame)
    -- Optical-axis selection would choose column three (blue). The true
    -- sprite-to-eye azimuth selects column two (green).
    frame:directional(sprite, { position = placement, yaw = -0.45 }, {
      height = 1,
      anchor = "center",
    })
  end)
  g.setCanvas()
  local offAxis = target:newImageData()
  local spot = perspective:project(placement)
  assert(select(2, offAxis:getPixel(math.floor(spot.x), math.floor(spot.y))) > 0.9)
  offAxis:release()
  local front = { x = 0, y = -1, z = 4 }
  assert(sample(view, front, 0))
  -- Facing +X, the character turns its right side toward a viewer at +Z.
  assert(select(2, sample(view, front, math.pi / 2)))
  assert(select(3, sample(perspective, front, math.pi)))
  local r, green, b = sample(view, { x = 0, y = 2, z = 4 }, 0)
  assert(not r and green and b)
  local top = { x = 0, y = 4, z = 0 }
  local _, before = sample(view, top, 0, 30, 40)
  local _, after = sample(view, top, math.pi, 30, 40)
  assert(before ~= after, "single overhead view turns with heading")
  target:release()
  sheet:release()
  pixels:release()
  world:release()
end

local function verifyIndexedMesh(useCanvas)
  local data = love.image.newImageData(2, 1)
  data:setPixel(0, 0, 1, 0, 0, 1)
  data:setPixel(1, 0, 0, 1, 0, 1)
  local image = g.newImage(data)
  image:setFilter("nearest", "nearest")
  data:setPixel(0, 0, 0, 0, 1, 1)
  data:setPixel(1, 0, 0, 0, 1, 1)
  local behind = g.newImage(data)
  local normal = { x = 0, y = 0, z = -1 }
  local function vertex(x, y, u, v)
    return { position = { x = x, y = y, z = 0 }, normal = normal, u = u, v = v }
  end
  local texture = image
  if useCanvas then
    texture = g.newCanvas(2, 1, { dpiscale = 1 })
    texture:setFilter("nearest", "nearest")
  end
  local asset = scene.indexedMesh(texture, {
    vertex(-1, -1, 0, 1),
    vertex(1, -1, 1, 1),
    vertex(1, 1, 1, 0),
    vertex(-1, 1, 0, 0),
  }, { 1, 2, 3, 1, 3, 4 })
  if useCanvas then
    -- Write after mesh creation. The next draw must sample the live canvas.
    g.push("all")
    g.setCanvas(texture)
    g.origin()
    g.setShader()
    g.setColor(1, 1, 1, 1)
    g.draw(image)
    g.pop()
  end
  local world = scene.world()
  local out = g.newCanvas(80, 80)
  local pose = { position = { x = 0, y = 0, z = 2 } }
  for _, projection in ipairs({
    { projection = "orthographic", span = 4 },
    { projection = "perspective", fovY = math.pi / 2 },
  }) do
    local view = facingPlusZ(projection)
    view:setViewport(0, 0, 80, 80)
    for _, meshFirst in ipairs({ true, false }) do
      g.setCanvas(out)
      g.clear(0, 0, 0, 1)
      world:draw(view, "solid", function(frame)
        if meshFirst then
          frame:mesh(asset, pose)
        end
        frame:billboard(behind, { x = 0, y = 0, z = 4 }, { height = 4, anchor = "center" })
        if not meshFirst then
          frame:mesh(asset, pose)
        end
      end)
      g.setCanvas()
      local pixels = out:newImageData()
      local left = view:project({ x = -0.5, y = 0, z = 2 })
      local right = view:project({ x = 0.5, y = 0, z = 2 })
      assert(pixels:getPixel(math.floor(left.x), math.floor(left.y)) > 0.9)
      assert(select(2, pixels:getPixel(math.floor(right.x), math.floor(right.y))) > 0.9)
      assert(select(3, pixels:getPixel(68, 40)) > 0.9)
      pixels:release()
    end
  end
  asset:release()
  asset:release()
  world:release()
  out:release()
  behind:release()
  if useCanvas then
    texture:release()
  end
  image:release()
  data:release()
end

local function verifyFoliage(options)
  local view = facingPlusZ(options)
  view:setViewport(0, 0, 80, 80)
  local data = love.image.newImageData(2, 1)
  data:setPixel(0, 0, 1, 1, 1, 1)
  data:setPixel(1, 0, 1, 1, 1, 0)
  local shape = g.newImage(data)
  shape:setFilter("nearest", "nearest")
  data:mapPixel(function()
    return 1, 0, 0, 1
  end)
  local ramp = g.newImage(data)
  local material = scene.foliageMaterial({ shape = shape, ramp = ramp })
  local world = scene.world()
  world:addBox({
    center = { x = 0, y = 0, z = 4 },
    size = { x = 6, y = 6, z = 1 },
    color = { 0, 1, 0 },
  })
  local function vertex(x, y, u)
    return { position = { x = x, y = y, z = 0 }, normal = { x = 0, y = 0, z = -1 }, u = u, v = 0.5 }
  end
  local mesh = scene.indexedMesh(shape, {
    vertex(-1, -1, 0),
    vertex(1, -1, 1),
    vertex(1, 1, 1),
    vertex(-1, 1, 0),
  }, { 1, 2, 3, 1, 3, 4 })
  local out = g.newCanvas(80, 80)
  for _, fog in ipairs({ false, true }) do
    if fog then
      view:setFog({
        startDepth = 0,
        endDepth = 1,
        near = { 0, 0, 1, 1 },
        middle = { 0, 0, 1, 1 },
        far = { 0, 0, 1, 1 },
      })
    end
    world:draw(view, "solid", function(frame)
      frame:foliage(mesh, { position = { x = 0, y = 0, z = 2 } }, material)
    end, out)
    local pixels = out:newImageData()
    -- The opaque half lies at x < 0, which a view toward +Z shows on the right.
    local r, _, blue = pixels:getPixel(46, 40)
    local _, green = pixels:getPixel(34, 40)
    assert(fog and blue > 0.9 or not fog and r > 0.9 and green > 0.4, "foliage ramp, cutout or fog")
    pixels:release()
  end
  world:release()
  mesh:release()
  shape:release()
  ramp:release()
  data:release()
  out:release()
end

local function verifyLineBatch()
  local world = scene.world()
  world:addBox({
    center = { x = 0, y = 0, z = 2 },
    size = { x = 0.45, y = 2, z = 0.5 },
    color = { 0, 1, 0 },
  })
  local style = { width = 0.12, color = { 1, 0, 0 } }
  local batch = scene.lineBatch(style)
  local target = g.newCanvas(80, 80)
  local a, b = { x = -1.4, y = -0.2, z = 3 }, { x = 1.4, y = 0.2, z = 3 }
  local function render(camera, count, batched)
    g.setCanvas(target)
    g.clear(0, 0, 0, 1)
    world:draw(camera, "solid", function(frame)
      if batched then
        frame:lineBatch(batch)
      else
        for i = 1, count do
          frame:line3D(a, b, style)
        end
      end
    end)
    g.setCanvas()
    local pixels = target:newImageData()
    local bytes = pixels:getString()
    pixels:release()
    return bytes
  end
  for _, count in ipairs({ 0, 1, 17, 2, 0 }) do
    batch:clear()
    for i = 1, count do
      batch:add(a, b)
    end
    for _, options in ipairs({
      { projection = "perspective", fovY = math.pi / 2 },
      { projection = "orthographic", span = 4 },
    }) do
      local camera = facingPlusZ(options)
      camera:setViewport(0, 0, 80, 80)
      assert(
        render(camera, count, false) == render(camera, count, true),
        "batched strokes must match the immediate path through occlusion"
      )
    end
  end
  batch:release()
  batch:release()
  assert(not pcall(batch.add, batch, a, b))
  world:release()
  target:release()
end

local function verifyGradientFog()
  local profile = {
    startDepth = 2,
    endDepth = 6,
    near = { 1, 1, 1, 0 },
    middle = { 0, 0, 1, 0.5 },
    far = { 0, 1, 0, 1 },
  }
  local world = scene.world()
  local target = g.newCanvas(64, 64)
  local batch = scene.lineBatch({ width = 1, color = { 1, 0, 0 } })
  local function sample(view, depth, expected, height)
    height = height or 0
    batch:clear()
    batch:add({ x = -1, y = height, z = depth }, { x = 1, y = height, z = depth })
    g.setCanvas(target)
    g.clear(0, 0, 0, 0)
    world:draw(view, "solid", function(frame)
      frame:lineBatch(batch)
    end)
    g.setCanvas()
    local pixels = target:newImageData()
    local center = view:project({ x = 0, y = height, z = depth })
    local r, green, b, alpha = pixels:getPixel(math.floor(center.x), math.floor(center.y))
    if expected == "partial" then
      local count = 0
      for y = 30, 33 do
        for x = 30, 33 do
          if select(4, pixels:getPixel(x, y)) > 0 then
            count = count + 1
          end
        end
      end
      assert(count > 0 and count < 16, "the fade must expose some background before the cutoff")
      pixels:release()
      return
    end
    if not expected then
      assert(alpha == 0, "geometry past the visibility range should reveal the background")
      pixels:release()
      return
    end
    for i, channel in ipairs({ r, green, b }) do
      assert(math.abs(channel - expected[i]) < 0.015, "incorrect depth palette color")
    end
    assert(alpha == 1 and select(4, pixels:getPixel(0, 0)) == 0)
    pixels:release()
  end
  for _, options in ipairs({
    { projection = "perspective", fovY = math.pi / 2 },
    { projection = "orthographic", span = 4 },
  }) do
    local view = facingPlusZ(options)
    local clear = facingPlusZ(options)
    view:setViewport(0, 0, 64, 64)
    clear:setViewport(0, 0, 64, 64)
    assert(view:sphereVisible({ x = 0, y = 0, z = 40 }, 8, 32))
    assert(not view:sphereVisible({ x = 0, y = 0, z = 40.01 }, 8, 32))
    assert(view:sphereVisible({ x = 0, y = 0, z = 40.01 }, 8))
    view:setFog(profile)
    assert(not pcall(view.setFog, view, { startDepth = 6, endDepth = 2 }))
    sample(view, 1, { 1, 0, 0 })
    sample(view, 4, { 0.5, 0, 0.5 })
    sample(view, 8, { 0, 1, 0 })
    g.setCanvas(target)
    g.clear(0, 0, 0, 1)
    world:draw(view, "solid", function(frame)
      frame:billboardAt({ x = 0, y = 0, z = 8 }, { opacity = 0.5 }, function(brush)
        brush:setColor(1, 0, 0)
        brush:rectangle("fill", -1, -1, 2, 2)
      end)
    end)
    g.setCanvas()
    local pixels = target:newImageData()
    local r, green, b = pixels:getPixel(32, 32)
    assert(r < 0.01 and b < 0.01 and math.abs(green - 0.5) < 0.02, "fog preserves paint opacity")
    pixels:release()
    sample(clear, 8, { 1, 0, 0 })
    local custom = {
      startDepth = 1,
      middleDepth = 2,
      endDepth = 9,
      intensity = 0.5,
      near = { 0, 0, 0, 0 },
      middle = { 0, 1, 0, 1 },
      far = { 0, 0, 1, 1 },
    }
    view:setFog(custom)
    custom.middle[2] = 0
    sample(view, 2, { 0.5, 0.5, 0 })
    assert(not pcall(view.setFog, view, { startDepth = 1, middleDepth = 1, endDepth = 4 }))
    view:setFog()
    sample(view, 8, { 1, 0, 0 })
  end
  local view = facingPlusZ({ projection = "perspective", fovY = math.pi / 2 })
  view:setViewport(0, 0, 64, 64)
  profile.distanceMode = "ground"
  profile.visibilityRange = 8
  view:setFog(profile)
  sample(view, 7, "partial")
  for _, x in ipairs({ 0, 0.65, -0.65 }) do
    view:lookAt({ x = 0, y = 0, z = 0 }, { x = x, y = 0, z = 1 })
    sample(view, 4, { 0.5, 0, 0.5 })
    sample(view, 9, nil)
  end
  local blue = { 0, 0, 1, 1 }
  profile.near, profile.middle, profile.far = blue, blue, blue
  profile.visibilityRange = nil
  profile.density = math.log(2) / 4
  profile.heightFalloff = 0.1
  view:setFog(profile)
  view:lookAt({ x = 0, y = 0, z = 0 }, { x = 0, y = 0, z = 1 })
  for _, depth in ipairs({ 1, 2, 4, 6, 8 }) do
    local contrast = math.exp(-profile.density * depth)
    sample(view, depth, { contrast, 0, 1 - contrast })
  end
  view:lookAt({ x = 0, y = 10, z = 0 }, { x = 0, y = 10, z = 1 })
  local contrast = math.exp(-profile.density * 4 * math.exp(-1))
  sample(view, 4, { contrast, 0, 1 - contrast }, 10)
  batch:release()
  target:release()
  world:release()
end

local function verifyReadableDepth()
  local formats = g.getCanvasFormats(true)
  local format = formats.depth24 and "depth24" or "depth16"
  if not formats[format] then
    return
  end
  local depth = g.newCanvas(64, 64, { format = format, readable = true, dpiscale = 1 })
  depth:setFilter("nearest", "nearest")
  local target = g.newCanvas(64, 64)
  local readback = g.newCanvas(64, 64)
  local world = scene.world()
  local box = world:addBox(near)
  local shader = g.newShader([[
    #pragma language glsl3
    extern Image depths;
    extern float factor, perspective;
    vec4 effect(vec4 tint, Image image, vec2 uv, vec2 px) {
      highp float d = Texel(depths, uv).r;
      highp float z = perspective > 0.5 ? factor / max(.00001, 1.0-d) : d * factor;
      return vec4(z / 10.0, d == 1.0 ? 1.0 : 0.0, 0.0, 1.0);
    }
  ]])
  shader:send("depths", depth)
  for _, projection in ipairs({ "perspective", "orthographic" }) do
    local cam = facingPlusZ({ projection = projection, span = 4, fovY = math.pi / 2 })
    cam:setViewport(0, 0, 64, 64)
    local factor = world:draw(cam, "solid", nil, target, depth)
    g.push("all")
    g.setCanvas(readback)
    g.setShader(shader)
    shader:send("factor", factor)
    shader:send("perspective", projection == "perspective" and 1 or 0)
    g.draw(target)
    g.pop()
    local data = readback:newImageData()
    assert(math.abs(data:getPixel(32, 32) * 10 - 2.5) < 0.05, "decode nearest box face")
    assert(select(2, data:getPixel(1, 1)) == 1, "uncovered depth is one")
    data:release()
  end
  world:remove(box)
  local cam = facingPlusZ({ projection = "orthographic", span = 4 })
  cam:setViewport(0, 0, 64, 64)
  assert(world:draw(cam, "solid", nil, target, depth) == 1, "empty draw refreshes depth")
  world:release()
  shader:release()
  readback:release()
  target:release()
  depth:release()
end

local function verifyDirectCanvas()
  local world = scene.world()
  world:addBox(near)
  local camera = facingPlusZ({ projection = "perspective", fovY = math.pi / 2 })
  camera:setViewport(0, 0, 64, 64)
  local target = g.newCanvas(64, 64)
  local function draw(direct)
    g.setCanvas(target)
    g.clear(0, 0, 1, 1)
    world:draw(camera, "solid", nil, direct and target or nil)
    assert(g.getCanvas() == target)
    g.setCanvas()
    local pixels = target:newImageData()
    local result = pixels:getString()
    pixels:release()
    return result
  end
  assert(draw(false) == draw(true), "direct canvas should preserve the background and depth")
  camera:setViewport(1, 0, 63, 64)
  assert(not pcall(world.draw, world, camera, "solid", nil, target))
  world:release()
  target:release()
end

local function verifyBackground()
  local world = scene.world()
  local camera = facingPlusZ({ projection = "orthographic", span = 4 })
  camera:setViewport(0, 0, 64, 64)
  local target = g.newCanvas(64, 64)
  local shader = g.newShader([[
    vec4 position(mat4 transform_projection, vec4 v) {
      vec4 clip = transform_projection * v;
      clip.z = clip.w;
      return clip;
    }
  ]])
  local function sky()
    g.setShader(shader)
    g.setColor(0, 0, 1)
    g.rectangle("fill", 0, 0, 64, 64)
  end
  local function background(frame)
    frame:background(sky)
  end
  for _, direct in ipairs({ false, true }) do
    local destination = direct and target or nil
    g.setCanvas(target)
    g.clear(0, 0, 0, 1)
    world:draw(camera, "solid", background, destination)
    g.setCanvas()
    local pixels = target:newImageData()
    assert(select(3, pixels:getPixel(0, 0)) == 1, "empty scene background")
    pixels:release()
  end
  world:addBox(near)
  for _, direct in ipairs({ false, true }) do
    local destination = direct and target or nil
    g.setCanvas(target)
    local ok = pcall(world.draw, world, camera, "solid", function(frame)
      frame:background(function()
        error("sky failed")
      end)
    end, destination)
    assert(not ok and g.getCanvas() == target)
    world:draw(camera, "solid", function(frame)
      frame:background(sky)
      frame:billboardAt({ x = 1, y = 0, z = 3 }, { opacity = 0.5 }, function(brush)
        brush:setColor(0, 1, 0)
        brush:rectangle("fill", -0.5, -0.5, 1, 1)
      end)
    end, destination)
    g.setCanvas()
    local pixels = target:newImageData()
    local r, green, b = pixels:getPixel(32, 32)
    assert(r > 0.4 and b == 0, "opaque box occludes sky")
    -- The camera looks toward +Z, so the paint at x = 1 lands left of center.
    r, green, b = pixels:getPixel(16, 32)
    assert(green > 0.48 and b > 0.48, "paint composites over sky")
    pixels:release()
  end
  shader:release()
  target:release()
  world:release()
end

local function verifyWater()
  local center = { x = 0, y = 0, z = 0 }
  local pond = scene.waterSurface({ center = center, size = { x = 10, z = 8 } })
  assert(pond:depthAt(0, 0) == 1 and pond:depthAt(5.1, 0) == 0)
  assert(not pond:disturb(6, 0, { strength = 1 }))
  local eye = { x = 3, y = 2, z = -3 }
  local function read(view)
    local data = pond:texture(view):newImageData()
    local bytes = data:getString()
    data:release()
    return bytes
  end
  local still = read(eye)
  local other = { x = -3, y = 0.6, z = 1 }
  assert(still ~= read(other), "second eye reused first reflection")
  assert(still == read(eye), "rendering a view advanced the simulation")
  local a, b = pond:wakeEmitter(), pond:wakeEmitter()
  for i = 0, 24 do
    a:move(-2 + i * 0.09, 1, -1, 0.05)
    b:move(2 - i * 0.09, 1, 1, 0.05)
    pond:update(0.05)
  end
  assert(read(eye) == still, "airborne feet disturbed the water")
  for i = 1, 20 do
    a:move(0.16 - i * 0.09, -0.3, -1, 0.05)
    b:move(-0.16 + i * 0.09, -0.3, 1, 0.05)
    pond:update(0.05)
  end
  local moving = read(eye)
  local north, south = false, false
  local width = pond:texture(eye):getWidth()
  for row = 30, 81 do
    local start = row * width * 4 + 1
    if still:sub(start, start + width * 4 - 1) ~= moving:sub(start, start + width * 4 - 1) then
      if row < 51 then
        north = true
      end
      if row > 60 then
        south = true
      end
    end
  end
  assert(north and south, "expected independent crossing wakes on both paths")
  local world = scene.world()
  local camera = facingPlusZ({ projection = "perspective", fovY = math.rad(60) })
  camera:setViewport(0, 0, 80, 80)
  for _, position in ipairs({ eye, other }) do
    camera:lookAt(position, center)
    world:draw(camera, "solid", function(frame)
      frame:water(pond)
    end)
  end
  assert(read(eye) == moving)

  -- A new bed changes the depths: the west half is now dry land, where
  -- ripples stop and impulses fail, while the east half stays wet.
  local bank = scene.heightfield({
    originX = -6,
    originZ = -5,
    cellsX = 2,
    cellsZ = 1,
    spacingX = 6,
    spacingZ = 10,
  }, { 1, -1, -1, 1, -1, -1 })
  pond:setTerrain(bank)
  assert(pond:depthAt(-4, 0) == 0 and pond:depthAt(3, 0) == 1)
  assert(not pond:disturb(-4, 0, { strength = 1 }), "dry ground takes no impulse")
  assert(pond:disturb(3, 0, { strength = 1 }))
  pond:update(0.05)
  assert(read(eye) ~= moving, "the texture follows the new depths")
  pond:setTerrain(nil)
  assert(pond:depthAt(-4, 0) == 1, "without a bed the ground lies one unit down")
  assert(not pcall(pond.setTerrain, pond, 7))
  world:release()
  pond:release()
  pond:release()
  assert(not pcall(pond.setTerrain, pond, bank), "a released surface")
  assert(not pcall(a.move, a, 0, 0, 0, 0.05))
end

local function verifyDaylightTerrain()
  local world = scene.world({ lighting = "daylight" })
  local heights = scene.heightfield({
    originX = -2,
    originZ = -2,
    cellsX = 1,
    cellsZ = 1,
    spacingX = 4,
    spacingZ = 4,
  }, { 0, 0, 0, 0 })
  world:addTerrain(heights, { color = { 1, 1, 1 } })
  local camera = facingPlusZ({ projection = "orthographic", span = 5 })
  camera:setViewport(0, 0, 64, 64)
  camera:lookAt({ x = 0, y = 5, z = 0 }, { x = 0, y = 0, z = 0 })
  local target = g.newCanvas(64, 64)
  local function center()
    world:draw(camera, "solid", nil, target)
    local pixels = target:newImageData()
    local red = pixels:getPixel(32, 32)
    pixels:release()
    return red
  end
  world.sun:setDirection({ x = 0, y = -1, z = 0 })
  local lit = center()
  center()
  assert(world.sun.shadowUpdates == 1)
  world.sun:setDirection({ x = 0, y = 1, z = 0 })
  local shaded = center()
  assert(lit > shaded + 0.2, "terrain normal must respond to the world sun")
  world:release()
  target:release()
end

-- Ground paint draws pixel by pixel: one red pixel of four over a single
-- cell colors the cell's first quarter. By facet, the cell's two facets take
-- the clear pixels under their centers instead. The paint layer draws as
-- one more part of the model and casts no shadow of its own.
local function verifyGroundPaint()
  local world = scene.world({ lighting = "daylight" })
  local field = scene.heightfield({
    originX = -2,
    originZ = -2,
    cellsX = 1,
    cellsZ = 1,
    spacingX = 4,
    spacingZ = 4,
  }, { 0, 0, 0, 0 })
  local paint = love.image.newImageData(4, 1)
  paint:setPixel(0, 0, 1, 0, 0, 1)
  local style = { bands = { { color = { 0, 1, 0 } } }, paint = paint }
  local camera = facingPlusZ({ projection = "orthographic", span = 5 })
  camera:setViewport(0, 0, 64, 64)
  camera:lookAt({ x = 0, y = 5, z = 0 }, { x = 0, y = 0, z = 0 })
  world.sun:setDirection({ x = 0, y = -1, z = 0 })
  local target = g.newCanvas(64, 64)
  local function colorAt(mesh, x)
    local model = world:addModel({ parts = { { mesh = mesh } } }, {
      position = { x = 0, y = 0, z = 0 },
    })
    world:draw(camera, "solid", nil, target)
    local pixels = target:newImageData()
    local screen = camera:project({ x = x, y = 0, z = 0 })
    local red, green = pixels:getPixel(math.floor(screen.x), math.floor(screen.y))
    pixels:release()
    world:remove(model)
    return red, green, model
  end
  local byPixel = scene.groundMesh(field, style)
  local red, green, model = colorAt(byPixel, -1.5)
  assert(red > green + 0.3, "the painted quarter is red")
  assert(#model.parts == 2 and model.parts[2].material.castShadow == false)
  red, green = colorAt(byPixel, 0.5)
  assert(green > red + 0.3, "the rest of the cell keeps its band color")
  style.paintEdges = "facet"
  local byFacet = scene.groundMesh(field, style)
  red, green = colorAt(byFacet, -1.5)
  assert(green > red + 0.3, "by facet, the clear pixels under the facets' centers")
  byPixel:release()
  byFacet:release()
  paint:release()
  target:release()
  world:release()
end

-- A slanted sun casts a block's shadow onto flat ground. Each shadow filter
-- darkens the same ground, and a model that stops casting leaves no shadow.
local function verifyShoreWater()
  local world = scene.world()
  -- The bed rises 0.25 per unit along X and meets the resting level at x = 0.
  local beach = scene.heightfield({
    originX = -4,
    originZ = -4,
    cellsX = 1,
    cellsZ = 1,
    spacingX = 8,
    spacingZ = 8,
  }, { -1, 1, -1, 1 })
  world:addTerrain(beach, { color = { 1, 0.2, 0.2 } })
  local spec = {
    center = { x = 0, y = 0, z = 0 },
    size = { x = 16, z = 16 },
    terrain = beach,
    shore = {
      rise = 0.4,
      period = 4,
      foam = 0.15,
      clarity = 0.6,
    },
  }
  local pond = scene.waterSurface(spec)
  local camera = facingPlusZ({ projection = "orthographic", span = 10 })
  camera:setViewport(0, 0, 128, 128)
  camera:lookAt({ x = 0, y = 5, z = 0.001 }, { x = 0, y = 0, z = 0 })
  local target = g.newCanvas(128, 128)
  local function submit(frame)
    frame:water(pond)
  end
  local function capture(view, withWater, depthTarget)
    g.setCanvas(target)
    g.clear(0, 0, 0, 0)
    g.setCanvas()
    local scale = world:draw(view, "solid", withWater and submit or nil, target, depthTarget)
    return target:newImageData(), scale
  end
  local function at(pixels, x, z)
    local screen = camera:project({ x = x, y = 0, z = z })
    return pixels:getPixel(math.floor(screen.x), math.floor(screen.y))
  end
  local function foamy(r, green, b)
    return math.min(r, green, b) > 0.85
  end
  -- Walk from `from` toward `to` and return the first foam.
  local function foamBetween(pixels, from, to)
    for step = 0, 40 do
      local x = from + (to - from) * step / 40
      if foamy(at(pixels, x, 0)) then
        return x
      end
    end
  end
  -- The red level of the water at X, read beside any wave crest.
  local function waterAt(pixels, x)
    for step = 0, 20 do
      local z = (step % 2 == 0 and 1 or -1) * step * 0.05
      local r, green, b = at(pixels, x, z)
      if not foamy(r, green, b) then
        return r
      end
    end
  end
  -- Sample open water away from the shore for wave crests.
  local function crests(pixels)
    local mask, count = {}, 0
    for i = 0, 31 do
      for j = 0, 31 do
        local crest = foamy(at(pixels, -3.8 + i * 0.045, -3.9 + j * 0.25))
        mask[#mask + 1] = crest
        if crest then
          count = count + 1
        end
      end
    end
    return mask, count
  end
  -- A steady wind raises more crests. A zero-time update sets it without
  -- moving the water, and a wash starts at its lowest point, 0.2 under the
  -- resting level.
  local wind = { x = 2.5, z = 0 }
  pond:update(0, wind)
  assert(math.abs(pond:level() + 0.2) < 1e-9)
  assert(pond:depthAt(0.5, 0) == 0)
  local bare = capture(camera, false)
  local wet = capture(camera, true)
  -- An unsuccessful resize must leave the previous depth attachment usable.
  local larger = g.newCanvas(160, 160)
  camera:setViewport(0, 0, 160, 160)
  local allocate = g.newCanvas
  g.newCanvas = function()
    error("simulated shore allocation failure")
  end
  local ok, message = pcall(world.draw, world, camera, "solid", submit, larger)
  g.newCanvas = allocate
  larger:release()
  camera:setViewport(0, 0, 128, 128)
  assert(not ok and message:find("simulated shore allocation failure", 1, true), message)
  world:draw(camera, "solid", submit, target)
  local sandR, sandG, sandB = at(bare, 2, 0)
  local dryR, dryG, dryB = at(wet, 2, 0)
  assert(dryR == sandR and dryG == sandG and dryB == sandB, "dry sand stays untouched")
  -- The surface meets the bed at x = -0.8, where the foam is solid.
  local foam = foamBetween(wet, -0.6, -1.8)
  assert(foam and foam > -1 and foam < -0.7, "foam marks the waterline")
  local deep = waterAt(wet, -3.6)
  local shallow = waterAt(wet, -2)
  assert(
    shallow > deep + 0.05 and shallow < at(bare, -2, 0),
    "the sand shows through shallow water"
  )
  local lowCrests, lowCount = crests(wet)
  assert(lowCount > 0, "open water shows wave crests")
  wet:release()
  -- A quick rush lifts the water to its highest point after 30 percent of the period.
  pond:update(1.2, wind)
  assert(math.abs(pond:level() - 0.2) < 1e-6)
  assert(math.abs(pond:depthAt(0.5, 0) - 0.075) < 1e-6)
  local high = capture(camera, true)
  local highFoam = foamBetween(high, 1, -0.2)
  assert(highFoam and highFoam > 0.5 and highFoam < 0.85, "the waterline follows the tide")
  local highCrests, highCount = crests(high)
  local moved = false
  for i = 1, #lowCrests do
    moved = moved or lowCrests[i] ~= highCrests[i]
  end
  assert(highCount > 0 and moved, "the waves drift")
  -- The crest scroll wraps at one tile without a visible jump. In full wind
  -- it advances 0.14 / 6 of a tile a second and has covered 0.028 so far,
  -- so 41.655 seconds leave it 0.00005 short of wrapping and 0.01 more
  -- wrap it. Across the wrap the image changes no more than over the next
  -- 0.01 seconds.
  local function changed(a, b)
    local count = 0
    for y = 0, a:getHeight() - 1 do
      for x = 0, a:getWidth() - 1 do
        local r1, g1, b1 = a:getPixel(x, y)
        local r2, g2, b2 = b:getPixel(x, y)
        if math.max(math.abs(r1 - r2), math.abs(g1 - g2), math.abs(b1 - b2)) > 0.1 then
          count = count + 1
        end
      end
    end
    return count
  end
  pond:update(41.655, wind)
  local beforeWrap = capture(camera, true)
  pond:update(0.01, wind)
  local afterWrap = capture(camera, true)
  pond:update(0.01, wind)
  local later = capture(camera, true)
  local acrossWrap, ordinary = changed(beforeWrap, afterWrap), changed(afterWrap, later)
  assert(
    acrossWrap <= ordinary + 4,
    ("crests jump when the scroll wraps: %d pixels changed, %d over a plain step"):format(
      acrossWrap,
      ordinary
    )
  )
  beforeWrap:release()
  afterWrap:release()
  later:release()
  local coveredR, coveredG, coveredB = at(high, 0.5, 0)
  local sandR2, sandG2, sandB2 = at(bare, 0.5, 0)
  assert(
    coveredR ~= sandR2 or coveredG ~= sandG2 or coveredB ~= sandB2,
    "rising water covers the sand"
  )
  high:release()
  -- The pass writes the surface depth back for later layers and the lens.
  local format
  local formats = g.getCanvasFormats(true)
  for _, name in ipairs({ "depth24", "depth32f", "depth16" }) do
    if formats[name] and not format then
      format = name
    end
  end
  local depth = g.newCanvas(128, 128, { format = format, readable = true })
  local _, far = capture(camera, true, depth)
  local probe = g.newCanvas(128, 128)
  g.setCanvas(probe)
  g.clear(0, 0, 0, 1)
  g.setColor(1, 1, 1, 1)
  g.setBlendMode("replace")
  g.draw(depth)
  g.setBlendMode("alpha")
  g.setCanvas()
  local depths = probe:newImageData()
  local stored = at(depths, -3.6, 0)
  local surface, bed = (5 - pond:level()) / far, (5 + 0.9) / far
  assert(math.abs(stored - surface) < math.abs(stored - bed), "the depth holds the water surface")
  depths:release()
  -- From an angle, a post standing in deep water gets a ring of foam.
  local view = facingPlusZ({ projection = "perspective", fovY = math.rad(50) })
  view:setViewport(0, 0, 128, 128)
  view:lookAt({ x = -3, y = 3, z = 4 }, { x = -3, y = 0, z = 0 })
  local function foamNearPost()
    local pixels = capture(view, true)
    local center = view:project({ x = -3, y = pond:level(), z = 0 })
    local count = 0
    for y = math.max(0, math.floor(center.y) - 12), math.min(127, math.floor(center.y) + 12) do
      for x = math.max(0, math.floor(center.x) - 12), math.min(127, math.floor(center.x) + 12) do
        local r, green, b = pixels:getPixel(x, y)
        if math.min(r, green, b) > 0.85 then
          count = count + 1
        end
      end
    end
    pixels:release()
    return count
  end
  local open = foamNearPost()
  local post = world:addBox({
    center = { x = -3, y = 0, z = 0 },
    size = { x = 0.4, y = 3, z = 0.4 },
    color = { 0.1, 0.1, 0.1 },
  })
  assert(foamNearPost() > open, "foam rings a post")
  world:remove(post)
  -- A multisampled target cannot attach a readable depth, so the water draws as opaque.
  local smooth = g.newCanvas(128, 128, { msaa = 4 })
  if smooth:getMSAA() > 1 then
    world:draw(camera, "solid", submit, smooth)
    g.setCanvas(target)
    g.clear(0, 0, 0, 0)
    g.draw(smooth)
    g.setCanvas()
    local pixels = target:newImageData()
    assert(not foamBetween(pixels, -1, 1), "opaque water draws no shore foam")
    assert(math.abs(at(pixels, -2, 0) - deep) < 0.2, "opaque water hides the sand")
    pixels:release()
  end
  smooth:release()
  for _, shore in ipairs({
    { rise = 2 },
    { rise = -0.1 },
    { rise = 0.2, period = 0 },
    { rise = 0.2, foam = 0 },
    { rise = 0.2, clarity = -1 },
  }) do
    spec.shore = shore
    assert(not pcall(scene.waterSurface, spec), "invalid shore settings fail")
  end
  bare:release()
  probe:release()
  depth:release()
  target:release()
  pond:release()
  world:release()
end

local function verifyShadowSettings()
  local world = scene.world({ lighting = "daylight", shadowResolution = 16 })
  local heights = scene.heightfield({
    originX = -4,
    originZ = -4,
    cellsX = 1,
    cellsZ = 1,
    spacingX = 8,
    spacingZ = 8,
  }, { 0, 0, 0, 0 })
  world:addTerrain(heights, { color = { 1, 1, 1 } })
  local white = love.image.newImageData(1, 1)
  white:setPixel(0, 0, 1, 1, 1, 1)
  local texture = g.newImage(white)
  local up = { x = 0, y = 1, z = 0 }
  local post = scene.indexedMesh(texture, {
    { position = { x = -0.5, y = 0, z = -0.5 }, normal = up, u = 0.5, v = 0.5 },
    { position = { x = 0.5, y = 0, z = -0.5 }, normal = up, u = 0.5, v = 0.5 },
    { position = { x = 0.5, y = 0, z = 0.5 }, normal = up, u = 0.5, v = 0.5 },
    { position = { x = -0.5, y = 0, z = 0.5 }, normal = up, u = 0.5, v = 0.5 },
  }, { 1, 2, 3, 1, 3, 4 }, true)
  -- A raised square casts onto x from 0.5 to 2.5 under rays along (1, -1, 0).
  local model = world:addModel({ parts = { { mesh = post } } }, {
    position = { x = 0, y = 2, z = 0 },
  })
  world.sun:setDirection({ x = 1, y = -1, z = 0 })
  local camera = facingPlusZ({ projection = "orthographic", span = 10 })
  camera:setViewport(0, 0, 128, 128)
  camera:lookAt({ x = 0, y = 5, z = 0.001 }, { x = 0, y = 0, z = 0 })
  local target = g.newCanvas(128, 128)
  local function at(pixels, x, z)
    local screen = camera:project({ x = x, y = 0, z = z })
    return (pixels:getPixel(math.floor(screen.x), math.floor(screen.y)))
  end
  local function capture()
    world:draw(camera, "solid", nil, target)
    local pixels = target:newImageData()
    local lit, shaded = at(pixels, -2.5, 1.5), at(pixels, 1.5, 0)
    -- Count partly shaded pixels across the far shadow edge at x = 2.5.
    local blended = 0
    for step = 0, 20 do
      local value = at(pixels, 1.8 + step * 0.07, 0)
      if value > shaded + 0.04 and value < lit - 0.04 then
        blended = blended + 1
      end
    end
    pixels:release()
    return lit, shaded, blended
  end
  local lit, shaded, blended = capture()
  assert(lit > shaded + 0.2, "the soft filter shades the ground")
  assert(blended > 0, "the soft filter blends the shadow edge")
  world.sun:setShadows({ filter = "hard" })
  local hardLit, hardShaded, hardBlended = capture()
  assert(math.abs(hardLit - lit) < 0.01 and math.abs(hardShaded - shaded) < 0.01)
  assert(hardBlended == 0, "the hard filter leaves no partly shaded pixels")
  world.sun:setShadows({ enabled = false })
  local offLit, offShaded = capture()
  assert(math.abs(offLit - lit) < 0.01 and math.abs(offShaded - lit) < 0.01, "shadows turn off")
  world.sun:setShadows({ enabled = true, resolution = 64 })
  model:setCastShadow(false)
  local _, freeShaded = capture()
  assert(math.abs(freeShaded - lit) < 0.01, "a model that stops casting leaves no shadow")
  model:setCastShadow(true)
  local _, backShaded = capture()
  assert(math.abs(backShaded - shaded) < 0.02, "the shadow returns at the new resolution")
  world:release()
  target:release()
  post:release()
  texture:release()
  white:release()
end

-- Swells raise and lower the surface across the water and move with the
-- wind. The depth pass writes the raised surface, and the waterline moves
-- along the beach.
local function verifyShoreWaves()
  local world = scene.world()
  -- The bed rises 0.25 per unit along X and meets the resting level at x = 0.
  local beach = scene.heightfield({
    originX = -4,
    originZ = -4,
    cellsX = 1,
    cellsZ = 1,
    spacingX = 8,
    spacingZ = 8,
  }, { -1, 1, -1, 1 })
  world:addTerrain(beach, { color = { 1, 0.2, 0.2 } })
  local spec = {
    center = { x = 0, y = 0, z = 0 },
    size = { x = 16, z = 16 },
    terrain = beach,
    shore = {
      rise = 0,
      waves = {
        height = 0.6,
        length = 4,
        period = 2,
      },
    },
  }
  local pond = scene.waterSurface(spec)
  -- Still air leaves the water flat.
  pond:update(0.5)
  for _, x in ipairs({ -3, -1, 2 }) do
    assert(pond:level(x, 1) == pond:level(), "still air leaves the water flat")
  end
  assert(not pcall(pond.level, pond, 1), "a point needs both coordinates")
  -- A full wind raises swells within half the height of the resting level.
  local wind = { x = 2.5, z = 0 }
  pond:update(0, wind)
  local low, high, lowX, highX = math.huge, -math.huge, 0, 0
  for i = 0, 25 do
    local x = -4 + i * 0.1
    local level = pond:level(x, 0)
    if level < low then
      low, lowX = level, x
    end
    if level > high then
      high, highX = level, x
    end
  end
  assert(high <= 0.3 + 1e-9 and low >= -0.3 - 1e-9, "the swells stay within their height")
  assert(high - low > 0.25, "the swells rise and fall")
  assert(
    math.abs(pond:depthAt(-2, 0) - (pond:level(-2, 0) + 0.5)) < 1e-9,
    "the depth includes the waves"
  )
  local before = pond:level(-2, 0)
  pond:update(0.4, wind)
  assert(math.abs(pond:level(-2, 0) - before) > 0.01, "the swells move")
  local camera = facingPlusZ({ projection = "orthographic", span = 10 })
  camera:setViewport(0, 0, 128, 128)
  camera:lookAt({ x = 0, y = 5, z = 0.001 }, { x = 0, y = 0, z = 0 })
  local target = g.newCanvas(128, 128)
  local function capture(depthTarget)
    g.setCanvas(target)
    g.clear(0, 0, 0, 0)
    g.setCanvas()
    local far = world:draw(camera, "solid", function(frame)
      frame:water(pond)
    end, target, depthTarget)
    return target:newImageData(), far
  end
  local function at(pixels, x, z)
    local screen = camera:project({ x = x, y = 0, z = z })
    return pixels:getPixel(math.floor(screen.x), math.floor(screen.y))
  end
  -- Where the surface meets the bed in row z, from the swells.
  local function meets(z)
    local x = 1.6
    while x > -1.6 and pond:level(x, z) < x / 4 do
      x = x - 0.01
    end
    return x
  end
  -- The first foam walking down the beach from dry sand, in row z.
  local function waterline(pixels, z)
    for step = 0, 60 do
      local x = 1.6 - step * 0.05
      local r, green, b = at(pixels, x, z)
      if math.min(r, green, b) > 0.85 then
        return x
      end
    end
  end
  local function followsSwells()
    local pixels = capture()
    local nearest, farthest = math.huge, -math.huge
    for z = -3, 3 do
      local x, expected = waterline(pixels, z), meets(z)
      assert(
        x and math.abs(x - expected) < 0.15,
        ("the foam follows the swells in row %d: %s against %f"):format(z, tostring(x), expected)
      )
      nearest, farthest = math.min(nearest, expected), math.max(farthest, expected)
    end
    pixels:release()
    return farthest - nearest
  end
  assert(followsSwells() > 0.15, "the waterline rises and falls along the beach")
  local before = meets(0)
  pond:update(0.7, wind)
  assert(math.abs(meets(0) - before) > 0.1, "the waterline moves with the swells")
  followsSwells()
  -- The pass writes the raised surface into the depth.
  local formats = g.getCanvasFormats(true)
  local depthFormat, probeFormat
  for _, name in ipairs({ "depth24", "depth32f", "depth16" }) do
    depthFormat = depthFormat or (formats[name] and name)
  end
  for _, name in ipairs({ "r32f", "rgba32f", "rgba16f" }) do
    probeFormat = probeFormat or (g.getCanvasFormats()[name] and name)
  end
  if depthFormat and probeFormat then
    -- Find a crest and a trough in open water.
    low, high = math.huge, -math.huge
    for i = 0, 25 do
      local x = -4 + i * 0.1
      local level = pond:level(x, 0)
      if level < low then
        low, lowX = level, x
      end
      if level > high then
        high, highX = level, x
      end
    end
    local depth = g.newCanvas(128, 128, { format = depthFormat, readable = true })
    local _, far = capture(depth)
    local probe = g.newCanvas(128, 128, { format = probeFormat })
    g.setCanvas(probe)
    g.clear(0, 0, 0, 1)
    g.setColor(1, 1, 1, 1)
    g.setBlendMode("replace")
    g.draw(depth)
    g.setBlendMode("alpha")
    g.setCanvas()
    local depths = probe:newImageData()
    local crest, trough = at(depths, highX, 0), at(depths, lowX, 0)
    local expected = (high - low) / far
    assert(
      math.abs((trough - crest) - expected) < expected * 0.35,
      ("the depth holds the swells: %f against %f"):format(trough - crest, expected)
    )
    depths:release()
    probe:release()
    depth:release()
  end
  for _, waves in ipairs({
    { height = -1 },
    { height = 0.2, length = 0 },
    { height = 0.2, period = 0 },
    3,
  }) do
    spec.shore = {
      rise = 0,
      waves = waves,
    }
    assert(not pcall(scene.waterSurface, spec), "invalid wave settings fail")
  end
  -- getShore returns a copy with the defaults filled in.
  local settings = pond:getShore()
  assert(settings.period == 5 and settings.foam == 0.12 and settings.clarity == 0.6)
  assert(settings.waves.height == 0.6 and settings.waves.length == 4, "getShore keeps the waves")
  settings.waves.height = 5
  assert(pond:getShore().waves.height == 0.6, "getShore returns a copy")
  -- Without waves the surface is flat again, and its waterline runs straight
  -- across the beach where the bed meets the resting level.
  pond:setShore({ rise = 0 })
  assert(pond:getShore().waves == nil, "setShore can remove the waves")
  pond:update(0.1, wind)
  for _, x in ipairs({ -3, -1, 2 }) do
    assert(pond:level(x, 0) == pond:level(), "without waves the surface is flat")
  end
  local pixels = capture()
  for z = -3, 3 do
    local x = waterline(pixels, z)
    assert(
      x and math.abs(x) < 0.15,
      ("the flat waterline meets the bed in row %d: %s"):format(z, tostring(x))
    )
  end
  pixels:release()
  -- Invalid settings fail and leave the water as it was.
  for _, shore in ipairs({
    { rise = 2 },
    { rise = 0, foam = 0 },
    { rise = 0, waves = { height = -1 } },
    3,
  }) do
    assert(not pcall(pond.setShore, pond, shore), "invalid shore settings fail")
  end
  assert(pond:getShore().rise == 0 and pond:getShore().waves == nil)
  -- The swells come back where they left off.
  pond:setShore({
    rise = 0,
    waves = {
      height = 0.6,
      length = 4,
      period = 2,
    },
  })
  pond:update(0, wind)
  low, high = math.huge, -math.huge
  for i = 0, 80 do
    local level = pond:level(-4 + i * 0.1, 0)
    low, high = math.min(low, level), math.max(high, level)
  end
  assert(high - low > 0.25, "setShore can add swells")
  followsSwells()
  -- Changing the foam leaves the wash where it was.
  pond:setShore({ rise = 0.2, period = 4 })
  pond:update(1.3, wind)
  local washed = pond:level()
  pond:setShore({ rise = 0.2, period = 4, foam = 0.3 })
  assert(pond:level() == washed, "a new setting keeps the wash in place")
  -- Water created without a shore has none to change.
  local plain = scene.waterSurface({
    center = { x = 0, y = 0, z = 0 },
    size = { x = 4, z = 4 },
  })
  assert(plain:getShore() == nil, "water without a shore has no shore settings")
  assert(not pcall(plain.setShore, plain, { rise = 0 }), "setShore needs a shore")
  plain:release()
  target:release()
  pond:release()
  world:release()
end

function love.load()
  local ok, message = pcall(function()
    verifyBackground()
    verifyReadableDepth()
    verifyDirectCanvas()
    verifyGradientFog()
    verifyLineBatch()
    verifyIndexedMesh(false)
    verifyIndexedMesh(true)
    verifyDirectional()
    verifyWater()
    verifyShoreWater()
    verifyShoreWaves()
    verifyEffects()
    verifyDaylightTerrain()
    verifyGroundPaint()
    verifyShadowSettings()
    verifyLiveGeometry()
    verifyPaint()
    verifyPlane()
    verifyTerrain()
    verifyCustomDepth()
    verifyBillboardBatches()
    verifyTexturedMaterial(false)
    verifyTexturedMaterial(true)
    verifyTilt()
    verifyRampMaterial(0)
    verifyRampMaterial(math.pi)
    for _, options in ipairs({
      { projection = "perspective", fovY = math.pi / 2 },
      { projection = "orthographic", span = 5 },
    }) do
      verify(options, near, far)
      verify(options, far, near)
      verifyFoliage(options)
      verifySprite(options)
      verifyStack(options)
    end
  end)
  if not ok then
    print(message)
  else
    print("Depth and viewport readbacks passed for both camera modes and draw orders")
  end
  love.filesystem.setIdentity("tua-scene3d-readback")
  local renderer, version, vendor, device = love.graphics.getRendererInfo()
  local result = ok and "PASS" or tostring(message)
  love.filesystem.write(
    "scene3d-readback.txt",
    table.concat({
      result,
      renderer,
      version,
      vendor,
      device,
    }, "\n")
  )
  love.event.quit(ok and 0 or 1)
end
