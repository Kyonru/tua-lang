-- Draws the terrain figures for docs/assets/experimental-3d/terrain with the
-- shipped Scene3D runtime. scripts/render-terrain-figures.py runs it:
--
--   love scripts/terrain-figures <output folder> <runtime folder> <height PNG>
--
-- terrace-hardness.png shows one height map with terraces of three
-- hardnesses, each above a cross-section through the summit.
local Scene3D

local PAPER = { 0.106, 0.122, 0.153 }
local INK = { 0.910, 0.925, 0.949 }
local MUTED = { 0.608, 0.655, 0.725 }
local SEA = { 0.200, 0.455, 0.620 }
local SEA_FILL = { 0.200, 0.455, 0.620, 0.35 }
local GROUND = { 0.478, 0.690, 0.392 }
local GROUND_FILL = { 0.478, 0.690, 0.392, 0.55 }

-- The island example's height map: black is -2.4 and white is 10.8.
local LOW, HIGH = -2.4, 10.8
local TERRACE_STEP, TERRACE_BASE = 1.2, 0.3
local HARDNESS = { 0, 0.6, 1 }
-- The cross-section runs along X through the summit, framed on the land.
local SECTION_Z = -4
local SECTION_X0, SECTION_X1 = -17, 17
local SECTION_Y0, SECTION_Y1 = -1.5, 11

local PANEL_WIDTH, VIEW_HEIGHT, SECTION_HEIGHT = 420, 270, 150
local GAP, MARGIN, LABEL = 16, 20, 30

local fonts = {}

local function readImage(path)
  local file = assert(io.open(path, "rb"))
  local bytes = file:read("*a")
  file:close()
  return love.image.newImageData(love.filesystem.newFileData(bytes, "height.png"))
end

local function renderView(field, target)
  local world = Scene3D.world({ lighting = "daylight" })
  world.sun:setDirection({ x = 0.7, y = -0.5, z = 0.2 })
  world:addTerrain(field, { color = GROUND })
  world:addBox({
    center = { x = 0, y = -1.5, z = 0 },
    size = { x = 400, y = 3, z = 400 },
    color = SEA,
  })
  local camera = Scene3D.camera({ projection = "perspective", fovY = math.rad(34) })
  camera:setViewport(0, 0, PANEL_WIDTH, VIEW_HEIGHT)
  camera:lookAt({ x = 20, y = 24, z = 30 }, { x = -1.5, y = 0.5, z = -0.5 })
  love.graphics.setCanvas({ target, depthstencil = true })
  love.graphics.clear(PAPER[1], PAPER[2], PAPER[3], 1)
  love.graphics.setCanvas()
  world:draw(camera, "solid", nil, target)
  world:release()
end

local function sectionPoint(left, top, x, y)
  local u = (x - SECTION_X0) / (SECTION_X1 - SECTION_X0)
  local v = (y - SECTION_Y0) / (SECTION_Y1 - SECTION_Y0)
  return left + u * PANEL_WIDTH, top + SECTION_HEIGHT - v * SECTION_HEIGHT
end

local function section(field, left, top)
  local points = {}
  for step = 0, (SECTION_X1 - SECTION_X0) * 10 do
    local x = SECTION_X0 + step / 10
    local sx, sy = sectionPoint(left, top, x, (field:surface(x, SECTION_Z)))
    points[#points + 1] = sx
    points[#points + 1] = sy
  end
  return points
end

local function profile(field, left, top)
  local bottom = top + SECTION_HEIGHT
  local _, seaY = sectionPoint(left, top, 0, 0)
  love.graphics.setColor(SEA_FILL)
  love.graphics.rectangle("fill", left, seaY, PANEL_WIDTH, bottom - seaY)
  local points = section(field, left, top)
  love.graphics.setColor(GROUND_FILL)
  for index = 1, #points - 3, 2 do
    local ax, ay, bx, by = points[index], points[index + 1], points[index + 2], points[index + 3]
    love.graphics.polygon("fill", ax, ay, bx, by, bx, bottom, ax, bottom)
  end
  love.graphics.setColor(GROUND)
  love.graphics.setLineWidth(2)
  love.graphics.line(points)
end

local function paintedLine(field, left, top)
  love.graphics.setColor(MUTED[1], MUTED[2], MUTED[3], 0.8)
  love.graphics.setLineWidth(1)
  love.graphics.line(section(field, left, top))
end

local function save(canvas, path)
  local file = assert(io.open(path, "wb"))
  file:write(canvas:newImageData():encode("png"):getString())
  file:close()
end

local function terraceHardness(heights, output)
  local width = MARGIN * 2 + PANEL_WIDTH * #HARDNESS + GAP * (#HARDNESS - 1)
  local height = MARGIN * 2 + LABEL + VIEW_HEIGHT + GAP + SECTION_HEIGHT + LABEL
  local sheet = love.graphics.newCanvas(width, height, { msaa = 4 })
  local view = love.graphics.newCanvas(PANEL_WIDTH, VIEW_HEIGHT)
  local painted = Scene3D.heightmap(heights, { low = LOW, high = HIGH })
  for index, hardness in ipairs(HARDNESS) do
    local field = Scene3D.heightmap(heights, {
      low = LOW,
      high = HIGH,
      terrace = {
        step = TERRACE_STEP,
        hardness = hardness,
        base = TERRACE_BASE,
      },
    })
    renderView(field, view)
    local left = MARGIN + (index - 1) * (PANEL_WIDTH + GAP)
    love.graphics.setCanvas(sheet)
    if index == 1 then
      love.graphics.clear(PAPER[1], PAPER[2], PAPER[3], 1)
    end
    love.graphics.setColor(INK)
    love.graphics.setFont(fonts.title)
    love.graphics.print(("hardness = %s"):format(hardness), left, MARGIN)
    love.graphics.setColor(1, 1, 1, 1)
    love.graphics.draw(view, left, MARGIN + LABEL)
    local sectionTop = MARGIN + LABEL + VIEW_HEIGHT + GAP
    profile(field, left, sectionTop)
    paintedLine(painted, left, sectionTop)
    love.graphics.setColor(MUTED)
    love.graphics.setFont(fonts.label)
    love.graphics.print(
      "cross-section through the summit; thin line: painted",
      left,
      sectionTop + SECTION_HEIGHT + 8
    )
    love.graphics.setCanvas()
  end
  save(sheet, output .. "/terrace-hardness.png")
end

function love.load()
  local positional = {}
  local index = 2
  while arg[index] do
    local value = arg[index]
    if value:sub(1, 1) == "-" then
      index = index + 1
    else
      positional[#positional + 1] = value
    end
    index = index + 1
  end
  local output, runtime, heightPath = positional[1], positional[2], positional[3]
  assert(
    output and runtime and heightPath,
    "usage: love scripts/terrain-figures <output> <runtime> <height PNG>"
  )
  package.path = runtime .. "/tuascene3d/?.lua;" .. runtime .. "/?.lua;" .. package.path
  Scene3D = require("tuascene3d")
  fonts.title = love.graphics.newFont(16)
  fonts.label = love.graphics.newFont(12)
  terraceHardness(readImage(heightPath), output)
  love.event.quit()
end
