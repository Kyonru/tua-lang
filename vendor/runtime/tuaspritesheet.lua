-- Constructor for source-ordered sprite configurations. Tua supplies the
-- animation and child declaration order when lowering the checked call.
-- The existing replaceable anim8 and player runtimes retain their contracts.
local anim8 = require("anim8")
local player = require("tuasprite")
local unpack = table.unpack or unpack

local function frameOf(config)
  return {
    width = config.width,
    height = config.height,
    left = config.left or 0,
    top = config.top or 0,
    border = config.border or 0,
  }
end

local function originOf(config)
  return { x = config and config.x or 0, y = config and config.y or 0 }
end

local function gridOf(frame, image)
  return anim8.newGrid(
    frame.width,
    frame.height,
    image:getWidth(),
    image:getHeight(),
    frame.left - frame.border,
    frame.top - frame.border,
    frame.border
  )
end

local function framesOf(grid, config)
  local selectors = {}
  for _, range in ipairs(config.frames or { config }) do
    local selector
    if range.column ~= nil then
      selector = range.column + 1
    elseif range.from == range.to then
      selector = range.from + 1
    else
      selector = tostring(range.from + 1) .. "-" .. tostring(range.to + 1)
    end
    selectors[#selectors + 1] = selector
    selectors[#selectors + 1] = (range.row or 0) + 1
  end
  return grid(unpack(selectors))
end

local function new(config, animationOrder, childOrder)
  assert(animationOrder and animationOrder[1], "sprite sheet requires an authored animation order")
  childOrder = childOrder or {}
  local image = love.graphics.newImage(config.image)
  local frame = frameOf(config.frame)
  local origin = originOf(config.origin)
  local grid = gridOf(frame, image)
  local sheet = {
    image = image,
    grid = grid,
    frame = frame,
    origin = origin,
    animations = {},
    animationOrder = animationOrder,
    origins = {},
    markers = {},
    __tuaMarkerFrames = {},
    frameMetadata = {},
    childOrder = childOrder,
    children = {},
    looping = {},
  }
  -- Match the static lowering: create every override grid before the
  -- animations, then construct the independent sheet metadata.
  local frames, grids = {}, {}
  for _, name in ipairs(animationOrder) do
    local spec = config.animations[name]
    frames[name] = spec.frame and frameOf(spec.frame) or frame
    grids[name] = spec.frame and gridOf(frames[name], image) or grid
  end
  for _, name in ipairs(animationOrder) do
    local spec = config.animations[name]
    local duration = spec.durations or (1 / spec.fps)
    local onLoop = spec.onLoop
    if onLoop == nil and spec.loop == false then
      onLoop = "pauseAtEnd"
    end
    sheet.animations[name] = anim8.newAnimation(framesOf(grids[name], spec), duration, onLoop)
    sheet.looping[name] = onLoop ~= "pauseAtEnd" and onLoop ~= "pauseAtStart" and onLoop ~= "pause"
    local animationOrigin = spec.origin and originOf(spec.origin) or origin
    sheet.origins[name] = originOf(animationOrigin)
    local markers = {}
    local markerFrames = {}
    for _, marker in ipairs(spec.markers or {}) do
      local index = marker.frame + 1
      markers[#markers + 1] = { frame = index, name = marker.name }
      local names = markerFrames[index]
      if not names then
        names = {}
        markerFrames[index] = names
      end
      names[#names + 1] = marker.name
    end
    sheet.markers[name] = markers
    if #markers > 0 then
      sheet.__tuaMarkerFrames[name] = markerFrames
    end
    local metadata = {}
    for _, entry in ipairs(spec.metadata or {}) do
      local registered = entry.origin and originOf(entry.origin) or animationOrigin
      metadata[#metadata + 1] = {
        originX = registered.x,
        originY = registered.y,
        trimX = entry.trimX or 0,
        trimY = entry.trimY or 0,
        sourceWidth = entry.sourceWidth or frames[name].width,
        sourceHeight = entry.sourceHeight or frames[name].height,
      }
    end
    sheet.frameMetadata[name] = metadata
  end
  for _, name in ipairs(childOrder) do
    local child = config.children[name]
    sheet.children[name] = {
      sheet = child.sheet,
      initial = child.initial,
      x = child.x or 0,
      y = child.y or 0,
      rotation = child.rotation or 0,
      scaleX = child.scaleX or 1,
      scaleY = child.scaleY or 1,
    }
  end
  function sheet:player(initial)
    return player.new(self, initial)
  end
  return sheet
end

return new
