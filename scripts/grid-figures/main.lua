-- Draws the hex and square grid figures for docs/assets/features/grids with
-- the shipped Hex and Grid runtimes. scripts/render-grid-figures.py runs it:
--
--   love scripts/grid-figures <output folder> <runtime folder> [figure]
--
-- Each still figure becomes <name>.png. Each animation becomes a folder of
-- numbered frames, which the Python script turns into <name>.gif.
local Hex
local Grid

local SQRT3 = math.sqrt(3)

local PAPER = { 0.106, 0.122, 0.153 }
local CELL = { 0.188, 0.212, 0.259 }
local CELL_LIGHT = { 0.278, 0.314, 0.380 }
local LINE = { 0.337, 0.380, 0.451 }
local INK = { 0.910, 0.925, 0.949 }
local MUTED = { 0.608, 0.655, 0.725 }
local BLUE = { 0.329, 0.643, 1.000 }
local ORANGE = { 1.000, 0.624, 0.282 }
local GREEN = { 0.400, 0.835, 0.565 }
local RED = { 1.000, 0.443, 0.443 }
local PURPLE = { 0.733, 0.584, 1.000 }
local YELLOW = { 1.000, 0.831, 0.431 }
local WATER = { 0.188, 0.396, 0.667 }
local STONE = { 0.541, 0.510, 0.471 }
local LIT = { 0.420, 0.475, 0.565 }

-- Terrain colors and costs for the search figures.
local PLAIN = { 0.345, 0.396, 0.357 }
local FOREST = { 0.220, 0.455, 0.300 }
local HILLS = { 0.553, 0.459, 0.298 }

local fonts = {}
local still = {}
local animated = {}

local seed = 1

local function reseed(value)
  seed = value
end

-- A small generator, so the figures do not depend on math.random.
local function random()
  seed = (seed * 1103515245 + 12345) % 2147483648
  return seed / 2147483648
end

local function color(rgb, alpha)
  love.graphics.setColor(rgb[1], rgb[2], rgb[3], alpha or 1)
end

-- Text centered on x, y.
local function write(text, x, y, rgb, font, alpha)
  font = font or fonts.label
  love.graphics.setFont(font)
  color(rgb, alpha)
  local left = math.floor(x - font:getWidth(text) / 2 + 0.5)
  local top = math.floor(y - font:getHeight() / 2 + 0.5)
  love.graphics.print(text, left, top)
end

-- Colored pieces of text, centered on x, y: { color, text, color, text, ... }.
local function writeParts(parts, x, y, font)
  font = font or fonts.label
  love.graphics.setFont(font)
  local text = ""
  local colored = {}
  for index = 1, #parts, 2 do
    local rgb = parts[index]
    text = text .. parts[index + 1]
    colored[#colored + 1] = { rgb[1], rgb[2], rgb[3], 1 }
    colored[#colored + 1] = parts[index + 1]
  end
  love.graphics.setColor(1, 1, 1, 1)
  local left = math.floor(x - font:getWidth(text) / 2 + 0.5)
  local top = math.floor(y - font:getHeight() / 2 + 0.5)
  love.graphics.print(colored, left, top)
end

-- A title, centered on the figure unless x is given.
local function title(text, x, y)
  write(text, x or love.graphics.getCanvas():getWidth() / 2, y or 22, INK, fonts.title)
end

local function caption(text, x, y)
  write(text, x, y, MUTED, fonts.small)
end

-- A row of color swatches and labels, centered on x.
local function legend(items, x, y)
  local font = fonts.small
  local widths = {}
  local total = 0
  for index, item in ipairs(items) do
    widths[index] = 16 + font:getWidth(item[2])
    total = total + widths[index] + (index > 1 and 22 or 0)
  end
  local left = x - total / 2
  love.graphics.setFont(font)
  for index, item in ipairs(items) do
    color(item[1], item[3] or 1)
    love.graphics.rectangle("fill", left, y - 5, 10, 10, 2, 2)
    color(MUTED)
    love.graphics.print(item[2], left + 16, math.floor(y - font:getHeight() / 2 + 0.5))
    left = left + widths[index] + 22
  end
end

local function arrow(x1, y1, x2, y2, rgb, width, head, alpha)
  head = head or 8
  color(rgb, alpha)
  love.graphics.setLineWidth(width or 2)
  local angle = math.atan2(y2 - y1, x2 - x1)
  local baseX = x2 - math.cos(angle) * head
  local baseY = y2 - math.sin(angle) * head
  love.graphics.line(x1, y1, baseX, baseY)
  local sideX = math.cos(angle + math.pi / 2) * head * 0.55
  local sideY = math.sin(angle + math.pi / 2) * head * 0.55
  love.graphics.polygon("fill", x2, y2, baseX + sideX, baseY + sideY, baseX - sideX, baseY - sideY)
end

local function dashed(x1, y1, x2, y2, dash)
  local length = math.sqrt((x2 - x1) ^ 2 + (y2 - y1) ^ 2)
  local pieces = math.max(1, math.floor(length / dash + 0.5))
  for piece = 0, pieces - 1, 2 do
    local from = piece / pieces
    local to = math.min(1, (piece + 1) / pieces)
    love.graphics.line(
      x1 + (x2 - x1) * from,
      y1 + (y2 - y1) * from,
      x1 + (x2 - x1) * to,
      y1 + (y2 - y1) * to
    )
  end
end

-- A thick line with round ends.
local function stroke(x1, y1, x2, y2, rgb, width, alpha)
  color(rgb, alpha)
  love.graphics.setLineWidth(width)
  love.graphics.line(x1, y1, x2, y2)
  love.graphics.circle("fill", x1, y1, width / 2)
  love.graphics.circle("fill", x2, y2, width / 2)
end

local function marker(x, y, rgb, label)
  color(PAPER)
  love.graphics.circle("fill", x, y, 8)
  color(rgb)
  love.graphics.circle("fill", x, y, 6)
  if label then
    write(label, x, y - 17, rgb, fonts.small)
  end
end

-- Hexagons --------------------------------------------------------------------

local function hexPoints(layout, q, r, scale)
  local points = { layout:corners(q, r) }
  local centerX, centerY = layout:toPixel(q, r)
  for index = 1, 12, 2 do
    points[index] = centerX + (points[index] - centerX) * scale
    points[index + 1] = centerY + (points[index + 1] - centerY) * scale
  end
  return points
end

local function fillHex(layout, q, r, rgb, alpha, scale)
  color(rgb, alpha)
  love.graphics.polygon("fill", hexPoints(layout, q, r, scale or 0.93))
end

local function outlineHex(layout, q, r, rgb, width, alpha, scale)
  color(rgb, alpha)
  love.graphics.setLineWidth(width or 1)
  love.graphics.polygon("line", hexPoints(layout, q, r, scale or 0.93))
end

local function rangeCells(q, r, radius)
  local cells = {}
  Hex.range(q, r, radius, function(cellQ, cellR)
    cells[#cells + 1] = { cellQ, cellR }
  end)
  return cells
end

local function offsetCells(options, columns, rows)
  local layout = Hex.layout(options)
  local cells = {}
  for row = 0, rows - 1 do
    for column = 0, columns - 1 do
      local q, r = layout:fromOffset(column, row)
      cells[#cells + 1] = { q, r, column, row }
    end
  end
  return cells
end

-- The layout from options, moved so the cells are centered on x, y.
local function fit(options, cells, x, y)
  local probe = Hex.layout(options)
  local minX, minY = math.huge, math.huge
  local maxX, maxY = -math.huge, -math.huge
  for _, cell in ipairs(cells) do
    local corners = { probe:corners(cell[1], cell[2]) }
    for index = 1, 12, 2 do
      minX = math.min(minX, corners[index])
      maxX = math.max(maxX, corners[index])
      minY = math.min(minY, corners[index + 1])
      maxY = math.max(maxY, corners[index + 1])
    end
  end
  local moved = {}
  for name, value in pairs(options) do
    moved[name] = value
  end
  moved.originX = (options.originX or 0) + x - (minX + maxX) / 2
  moved.originY = (options.originY or 0) + y - (minY + maxY) / 2
  return Hex.layout(moved)
end

local function routeOf(search, q, r)
  local route = {}
  search:path(q, r, function(cellQ, cellR)
    route[#route + 1] = { cellQ, cellR }
  end)
  return route
end

local function drawRoute(layout, route, rgb)
  local points = {}
  for _, cell in ipairs(route) do
    local x, y = layout:toPixel(cell[1], cell[2])
    points[#points + 1] = x
    points[#points + 1] = y
  end
  color(PAPER, 0.8)
  love.graphics.setLineWidth(6)
  love.graphics.line(points)
  color(rgb)
  love.graphics.setLineWidth(3)
  love.graphics.line(points)
end

still["hex-coordinates"] = {
  width = 760,
  height = 370,
  draw = function()
    for index, orientation in ipairs({ "pointy", "flat" }) do
      local centerX = index == 1 and 190 or 570
      local cells = rangeCells(0, 0, 2)
      local layout = fit({ size = 31, orientation = orientation }, cells, centerX, 180)
      title(index == 1 and "pointy (the default)" or "flat", centerX)
      for _, cell in ipairs(cells) do
        local q, r = cell[1], cell[2]
        fillHex(layout, q, r, (q == 0 and r == 0) and CELL_LIGHT or CELL)
        local x, y = layout:toPixel(q, r)
        writeParts({ GREEN, tostring(q), MUTED, ", ", BLUE, tostring(r) }, x, y)
      end
      -- The directions in which q and r grow, drawn as a small key.
      local baseX, baseY = centerX - 60, 322
      local qx, qy = layout:toPixel(1, 0)
      local rx, ry = layout:toPixel(0, 1)
      local ox, oy = layout:toPixel(0, 0)
      local qLength = math.sqrt((qx - ox) ^ 2 + (qy - oy) ^ 2)
      local rLength = math.sqrt((rx - ox) ^ 2 + (ry - oy) ^ 2)
      local tipQX = baseX + (qx - ox) / qLength * 30
      local tipQY = baseY + (qy - oy) / qLength * 30
      local tipRX = baseX + (rx - ox) / rLength * 30
      local tipRY = baseY + (ry - oy) / rLength * 30
      arrow(baseX, baseY, tipQX, tipQY, GREEN, 2, 7)
      arrow(baseX, baseY, tipRX, tipRY, BLUE, 2, 7)
      write("q", tipQX + (tipQX - baseX) * 0.35, tipQY + (tipQY - baseY) * 0.35, GREEN)
      write("r", tipRX + (tipRX - baseX) * 0.35 + 8, tipRY + (tipRY - baseY) * 0.2, BLUE)
      writeParts({ MUTED, "s = -", GREEN, "q", MUTED, " - ", BLUE, "r" }, centerX + 60, 334)
    end
  end,
}

still["hex-directions"] = {
  width = 760,
  height = 380,
  draw = function()
    for index, orientation in ipairs({ "pointy", "flat" }) do
      local centerX = index == 1 and 190 or 570
      local cells = rangeCells(0, 0, 2)
      local layout = fit({ size = 33, orientation = orientation }, cells, centerX, 180)
      title(orientation, centerX)
      for _, cell in ipairs(cells) do
        fillHex(layout, cell[1], cell[2], CELL)
      end
      fillHex(layout, 0, 0, CELL_LIGHT)
      for direction = 1, 6 do
        local q, r = Hex.neighbor(0, 0, direction)
        fillHex(layout, q, r, BLUE, 0.32)
        local x, y = layout:toPixel(q, r)
        write(tostring(direction), x, y, BLUE, fonts.big)
        q, r = Hex.diagonal(0, 0, direction)
        fillHex(layout, q, r, ORANGE, 0.28)
        x, y = layout:toPixel(q, r)
        write(tostring(direction), x, y, ORANGE, fonts.big)
      end
      local corners = { layout:corners(0, 0) }
      local centerQX, centerQY = layout:toPixel(0, 0)
      for corner = 1, 6 do
        local x, y = corners[corner * 2 - 1], corners[corner * 2]
        color(YELLOW)
        love.graphics.circle("fill", x, y, 3.5)
        write(
          tostring(corner),
          centerQX + (x - centerQX) * 0.64,
          centerQY + (y - centerQY) * 0.64,
          YELLOW,
          fonts.small
        )
      end
    end
    legend({
      { BLUE, "Hex.neighbor(q, r, d)" },
      { ORANGE, "Hex.diagonal(q, r, d)" },
      { YELLOW, "layout:corners(q, r) order" },
    }, 380, 358)
  end,
}

still["hex-edges"] = {
  width = 760,
  height = 380,
  draw = function()
    for index, orientation in ipairs({ "pointy", "flat" }) do
      local centerX = index == 1 and 190 or 570
      local cells = rangeCells(0, 0, 1)
      local layout = fit({ size = 46, orientation = orientation }, cells, centerX, 186)
      title(orientation, centerX)
      for _, cell in ipairs(cells) do
        fillHex(layout, cell[1], cell[2], CELL, 1, 1)
        outlineHex(layout, cell[1], cell[2], PAPER, 2, 1, 1)
      end
      fillHex(layout, 0, 0, CELL_LIGHT, 1, 1)
      local x0, y0 = layout:toPixel(0, 0)
      for direction = 1, 6 do
        local x1, y1, x2, y2 = layout:edge(0, 0, direction)
        local ownerQ, ownerR, side = Hex.unkeyEdge(Hex.edgeKey(0, 0, direction))
        local labelX = x0 + ((x1 + x2) / 2 - x0) * 0.7
        local labelY = y0 + ((y1 + y2) / 2 - y0) * 0.7
        if ownerQ == 0 and ownerR == 0 then
          stroke(x1, y1, x2, y2, GREEN, 5)
          write(tostring(direction), labelX, labelY, GREEN, fonts.big)
        else
          local q, r = Hex.neighbor(0, 0, direction)
          assert(ownerQ == q and ownerR == r)
          color(MUTED)
          love.graphics.setLineWidth(2)
          dashed(x1, y1, x2, y2, 6)
          write(tostring(direction), labelX, labelY, MUTED, fonts.big)
          local x, y = layout:toPixel(q, r)
          write("owns " .. side, x, y, MUTED, fonts.small)
        end
      end
    end
    legend({
      { GREEN, "edges the cell owns: directions 2, 3 and 4" },
      { MUTED, "edges a neighbor owns" },
    }, 380, 356)
  end,
}

still["hex-river"] = {
  width = 760,
  height = 380,
  draw = function()
    local options = { size = 22 }
    local columns, rows = 14, 8
    local cells = offsetCells(options, columns, rows)
    local layout = fit(options, cells, 380, 190)
    local columnOf = {}
    for _, cell in ipairs(cells) do
      columnOf[Hex.key(cell[1], cell[2])] = cell[3]
    end
    -- The river runs along every edge between columns 6 and 7.
    local rivers = {}
    for _, cell in ipairs(cells) do
      if cell[3] <= 6 then
        for direction = 1, 6 do
          local q, r = Hex.neighbor(cell[1], cell[2], direction)
          local column = columnOf[Hex.key(q, r)]
          if column and column >= 7 then
            rivers[Hex.edgeKey(cell[1], cell[2], direction)] = true
          end
        end
      end
    end
    local bridgeQ, bridgeR = layout:fromOffset(6, 1)
    local bridge = Hex.edgeKey(bridgeQ, bridgeR, 1)
    assert(rivers[bridge])
    local function enter(q, r, fromQ, fromR)
      if not columnOf[Hex.key(q, r)] then
        return nil
      end
      local edge = Hex.edgeKey(fromQ, fromR, Hex.direction(fromQ, fromR, q, r))
      if rivers[edge] and edge ~= bridge then
        return 7
      end
      return 1
    end
    local startQ, startR = layout:fromOffset(1, 5)
    local goalQ, goalR = layout:fromOffset(12, 5)
    local search = Hex.search()
    assert(search:find(startQ, startR, goalQ, goalR, math.huge, enter))
    title("Rivers on edges, with a bridge")
    for _, cell in ipairs(cells) do
      fillHex(layout, cell[1], cell[2], PLAIN)
    end
    for key in pairs(rivers) do
      local q, r, direction = Hex.unkeyEdge(key)
      local x1, y1, x2, y2 = layout:edge(q, r, direction)
      stroke(x1, y1, x2, y2, WATER, 7)
    end
    local q, r, direction = Hex.unkeyEdge(bridge)
    local nq, nr = Hex.neighbor(q, r, direction)
    local ax, ay = layout:toPixel(q, r)
    local bx, by = layout:toPixel(nq, nr)
    stroke(
      ax + (bx - ax) * 0.3,
      ay + (by - ay) * 0.3,
      ax + (bx - ax) * 0.7,
      ay + (by - ay) * 0.7,
      ORANGE,
      10
    )
    drawRoute(layout, routeOf(search, goalQ, goalR), GREEN)
    local sx, sy = layout:toPixel(startQ, startR)
    local gx, gy = layout:toPixel(goalQ, goalR)
    marker(sx, sy, YELLOW, "start")
    marker(gx, gy, YELLOW, "goal")
    legend({
      { WATER, "river edge: crossing costs 7" },
      { ORANGE, "bridge: costs 1" },
      { GREEN, string.format("route, cost %d", search:costTo(goalQ, goalR)) },
    }, 380, 356)
  end,
}

still["hex-rotate-reflect"] = {
  width = 760,
  height = 400,
  draw = function()
    local shape = { { 1, 0 }, { 2, 0 }, { 3, 0 }, { 3, -1 } }
    local cells = rangeCells(0, 0, 5)
    local turnColors = { ORANGE, YELLOW, GREEN, BLUE, PURPLE, RED }

    local left = fit({ size = 17 }, cells, 190, 196)
    title("Hex.rotate(q, r, turns)", 190)
    for _, cell in ipairs(cells) do
      fillHex(left, cell[1], cell[2], CELL)
    end
    for turns = 0, 5 do
      for index, cell in ipairs(shape) do
        local q, r = Hex.rotate(cell[1], cell[2], turns)
        fillHex(left, q, r, turnColors[turns + 1], 0.75)
        if index == #shape then
          local x, y = left:toPixel(q, r)
          write(tostring(turns), x, y, PAPER, fonts.label)
        end
      end
    end
    outlineHex(left, 0, 0, INK, 2)
    caption("turns 0 to 5 around the center, counterclockwise", 190, 376)

    local right = fit({ size = 17 }, cells, 570, 196)
    title("Hex.reflect(q, r, axis)", 570)
    for _, cell in ipairs(cells) do
      fillHex(right, cell[1], cell[2], CELL)
    end
    -- Each mirror runs through the cells the reflection keeps in place.
    local mirrors = {
      { "q", BLUE, 2, -1 },
      { "r", GREEN, -1, 2 },
      { "s", PURPLE, -1, -1 },
    }
    for _, mirror in ipairs(mirrors) do
      local reach = 2.75
      local x1, y1 = right:toPixel(-mirror[3] * reach, -mirror[4] * reach)
      local x2, y2 = right:toPixel(mirror[3] * reach, mirror[4] * reach)
      color(mirror[2], 0.7)
      love.graphics.setLineWidth(2)
      dashed(x1, y1, x2, y2, 7)
      write(mirror[1], x2 + (x2 - x1) * 0.04, y2 + (y2 - y1) * 0.04, mirror[2], fonts.title)
      for _, cell in ipairs(shape) do
        local q, r = Hex.reflect(cell[1], cell[2], mirror[1])
        fillHex(right, q, r, mirror[2], 0.7)
      end
    end
    for _, cell in ipairs(shape) do
      fillHex(right, cell[1], cell[2], ORANGE, 0.85)
    end
    outlineHex(right, 0, 0, INK, 2)
    legend({
      { ORANGE, "shape" },
      { BLUE, '"q"' },
      { GREEN, '"r"' },
      { PURPLE, '"s"' },
    }, 570, 376)
  end,
}

still["hex-offset"] = {
  width = 760,
  height = 520,
  draw = function()
    local panels = {
      { "pointy", "odd", "odd-r" },
      { "pointy", "even", "even-r" },
      { "flat", "odd", "odd-q" },
      { "flat", "even", "even-q" },
    }
    for index, panel in ipairs(panels) do
      local centerX = (index - 1) % 2 == 0 and 190 or 570
      local centerY = index <= 2 and 140 or 395
      local options = { size = 23, orientation = panel[1], stagger = panel[2] }
      local cells = offsetCells(options, 5, 4)
      local layout = fit(options, cells, centerX, centerY)
      title(
        string.format("%s, stagger = %q (%s)", panel[1], panel[2], panel[3]),
        centerX,
        centerY - 112
      )
      for _, cell in ipairs(cells) do
        local shoved
        if panel[1] == "pointy" then
          shoved = cell[4] % 2 == (panel[2] == "odd" and 1 or 0)
        else
          shoved = cell[3] % 2 == (panel[2] == "odd" and 1 or 0)
        end
        fillHex(layout, cell[1], cell[2], shoved and CELL_LIGHT or CELL)
        local x, y = layout:toPixel(cell[1], cell[2])
        write(string.format("%d, %d", cell[3], cell[4]), x, y, INK, fonts.small)
      end
    end
    legend({
      { CELL_LIGHT, "rows or columns shoved by half a cell" },
    }, 380, 504)
  end,
}

still["hex-search"] = {
  width = 780,
  height = 420,
  draw = function()
    reseed(23)
    local cells = rangeCells(0, 0, 6)
    local terrain = {}
    for _, cell in ipairs(cells) do
      local roll = random()
      local cost = 1
      if roll < 0.12 then
        cost = 0
      elseif roll < 0.3 then
        cost = 2
      elseif roll < 0.4 then
        cost = 3
      end
      terrain[Hex.key(cell[1], cell[2])] = cost
    end
    terrain[Hex.key(0, 0)] = 1
    terrain[Hex.key(-6, 3)] = 1
    terrain[Hex.key(6, -3)] = 1
    local fills = { [0] = WATER, PLAIN, FOREST, HILLS }
    local function enter(q, r)
      local cost = terrain[Hex.key(q, r)]
      if not cost or cost == 0 then
        return nil
      end
      return cost
    end
    local search = Hex.search()

    local left = fit({ size = 16 }, cells, 195, 198)
    title("search:range(q, r, 5, enter)", 195)
    search:range(0, 0, 5, enter)
    for _, cell in ipairs(cells) do
      local q, r = cell[1], cell[2]
      local reached = search:reached(q, r)
      fillHex(left, q, r, fills[terrain[Hex.key(q, r)]], reached and 1 or 0.25)
      if reached then
        local x, y = left:toPixel(q, r)
        write(tostring(search:costTo(q, r)), x, y, INK, fonts.small)
      end
    end
    outlineHex(left, 0, 0, YELLOW, 2)
    caption(string.format("%d cells cost 5 or less to reach", search:count()), 195, 372)

    local right = fit({ size = 16 }, cells, 585, 198)
    title("search:find(q, r, goalQ, goalR, ...)", 585)
    assert(search:find(-6, 3, 6, -3, math.huge, enter))
    for _, cell in ipairs(cells) do
      local q, r = cell[1], cell[2]
      fillHex(right, q, r, fills[terrain[Hex.key(q, r)]], search:reached(q, r) and 1 or 0.25)
    end
    drawRoute(right, routeOf(search, 6, -3), YELLOW)
    local sx, sy = right:toPixel(-6, 3)
    local gx, gy = right:toPixel(6, -3)
    marker(sx, sy, YELLOW)
    marker(gx, gy, YELLOW)
    caption(
      string.format(
        "route cost %d; the search reached %d of %d cells",
        search:costTo(6, -3),
        search:count(),
        #cells
      ),
      585,
      372
    )
    legend({
      { PLAIN, "plain 1" },
      { FOREST, "forest 2" },
      { HILLS, "hills 3" },
      { WATER, "water, blocked" },
    }, 390, 400)
  end,
}

animated["hex-walks"] = {
  width = 780,
  height = 310,
  fps = 5,
  prepare = function(self)
    local function collect(walk, ...)
      local cells = {}
      local args = { ... }
      args[#args + 1] = function(q, r)
        cells[#cells + 1] = { q, r }
      end
      walk(unpack(args))
      return cells
    end
    self.walks = {
      { "Hex.line(-3, 1, 3, -2)", collect(Hex.line, -3, 1, 3, -2), GREEN },
      { "Hex.ring(0, 0, 2)", collect(Hex.ring, 0, 0, 2), BLUE },
      { "Hex.range(0, 0, 2)", collect(Hex.range, 0, 0, 2), ORANGE },
    }
    self.frames = #self.walks[3][2] + 10
  end,
  draw = function(self, frame)
    local shown = math.min(frame, #self.walks[3][2])
    local cells = rangeCells(0, 0, 3)
    for index, walk in ipairs(self.walks) do
      local centerX = 130 + (index - 1) * 260
      local layout = fit({ size = 20 }, cells, centerX, 165)
      title(walk[1], centerX)
      for _, cell in ipairs(cells) do
        fillHex(layout, cell[1], cell[2], CELL)
      end
      if index == 1 then
        local first = walk[2][1]
        local last = walk[2][#walk[2]]
        local x1, y1 = layout:toPixel(first[1], first[2])
        local x2, y2 = layout:toPixel(last[1], last[2])
        color(INK, 0.45)
        love.graphics.setLineWidth(1.5)
        love.graphics.line(x1, y1, x2, y2)
      else
        outlineHex(layout, 0, 0, INK, 2, 0.8)
      end
      for order, cell in ipairs(walk[2]) do
        if order <= shown then
          fillHex(layout, cell[1], cell[2], walk[3], order == shown and 0.95 or 0.55)
          local x, y = layout:toPixel(cell[1], cell[2])
          write(tostring(order), x, y, order == shown and PAPER or INK, fonts.label)
        end
      end
    end
    caption("cells in the order each function visits them", 390, 292)
  end,
}

animated["hex-field-of-view"] = {
  width = 520,
  height = 450,
  fps = 4,
  prepare = function(self)
    reseed(31)
    local cells = rangeCells(0, 0, 7)
    local walls = {}
    local inside = {}
    for _, cell in ipairs(cells) do
      local key = Hex.key(cell[1], cell[2])
      inside[key] = true
      walls[key] = random() < 0.2 or nil
    end
    local startQ, startR, goalQ, goalR = -6, 3, 6, -3
    walls[Hex.key(startQ, startR)] = nil
    walls[Hex.key(goalQ, goalR)] = nil
    local search = Hex.search()
    assert(search:find(startQ, startR, goalQ, goalR, math.huge, function(q, r)
      local key = Hex.key(q, r)
      if inside[key] and not walls[key] then
        return 1
      end
      return nil
    end))
    self.cells = cells
    self.walls = walls
    self.path = routeOf(search, goalQ, goalR)
    -- The cells each step can see.
    self.sight = {}
    for index, cell in ipairs(self.path) do
      local visible = {}
      Hex.visible(cell[1], cell[2], 5, function(q, r)
        return walls[Hex.key(q, r)] == true
      end, function(q, r)
        visible[Hex.key(q, r)] = true
      end)
      self.sight[index] = visible
    end
    self.frames = #self.path + 4
    self.layout = fit({ size = 15 }, cells, 260, 212)
  end,
  draw = function(self, frame)
    local step = math.min(frame, #self.path)
    local layout = self.layout
    title("Hex.visible(q, r, 5, blocks, visit)", 260)
    local visible = self.sight[step]
    local seen = {}
    for index = 1, step - 1 do
      for key in pairs(self.sight[index]) do
        seen[key] = true
      end
    end
    for _, cell in ipairs(self.cells) do
      local key = Hex.key(cell[1], cell[2])
      local wall = self.walls[key]
      if visible[key] then
        fillHex(layout, cell[1], cell[2], wall and STONE or LIT)
      elseif seen[key] then
        fillHex(layout, cell[1], cell[2], wall and STONE or LIT, 0.45)
      else
        fillHex(layout, cell[1], cell[2], CELL, 0.4)
      end
    end
    local q, r = self.path[step][1], self.path[step][2]
    local x, y = layout:toPixel(q, r)
    color(PAPER)
    love.graphics.circle("fill", x, y, 8)
    color(ORANGE)
    love.graphics.circle("fill", x, y, 6)
    legend({
      { LIT, "visible now" },
      { LIT, "seen before", 0.45 },
      { STONE, "wall" },
    }, 260, 430)
  end,
}

animated["hex-flow"] = {
  width = 600,
  height = 380,
  fps = 12,
  prepare = function(self)
    reseed(7)
    local options = { size = 17 }
    local cells = offsetCells(options, 17, 10)
    local layout = fit(options, cells, 300, 190)
    local open = {}
    for _, cell in ipairs(cells) do
      open[Hex.key(cell[1], cell[2])] = random() >= 0.17
    end
    local targetQ, targetR = layout:fromOffset(8, 5)
    open[Hex.key(targetQ, targetR)] = true
    -- One search from the target. previous(q, r) is the next step toward it.
    local flow = Hex.search()
    flow:range(targetQ, targetR, math.huge, function(q, r)
      if open[Hex.key(q, r)] then
        return 1
      end
      return nil
    end)
    local starts = {}
    for _, cell in ipairs(cells) do
      local edge = cell[3] == 0 or cell[3] == 16 or cell[4] == 0 or cell[4] == 9
      if edge and flow:reached(cell[1], cell[2]) and random() < 0.3 then
        starts[#starts + 1] = cell
      end
    end
    self.units = {}
    local longest = 0
    for _, start in ipairs(starts) do
      local path = {}
      local q, r = start[1], start[2]
      while q do
        path[#path + 1] = { q, r }
        q, r = flow:previous(q, r)
      end
      longest = math.max(longest, #path)
      self.units[#self.units + 1] = path
    end
    self.cells = cells
    self.open = open
    self.flow = flow
    self.layout = layout
    self.target = { targetQ, targetR }
    self.stepFrames = 3
    self.frames = longest * self.stepFrames + 8
  end,
  draw = function(self, frame)
    local layout = self.layout
    title("One search from the target, many units")
    for _, cell in ipairs(self.cells) do
      local open = self.open[Hex.key(cell[1], cell[2])]
      fillHex(layout, cell[1], cell[2], open and CELL or STONE, open and 1 or 0.55)
    end
    for _, cell in ipairs(self.cells) do
      local nextQ, nextR = self.flow:previous(cell[1], cell[2])
      if nextQ then
        local x1, y1 = layout:toPixel(cell[1], cell[2])
        local x2, y2 = layout:toPixel(nextQ, nextR)
        arrow(
          x1 - (x2 - x1) * 0.2,
          y1 - (y2 - y1) * 0.2,
          x1 + (x2 - x1) * 0.25,
          y1 + (y2 - y1) * 0.25,
          MUTED,
          1.5,
          5,
          0.6
        )
      end
    end
    local tx, ty = layout:toPixel(self.target[1], self.target[2])
    fillHex(layout, self.target[1], self.target[2], YELLOW, 0.9)
    local colors = { ORANGE, BLUE, GREEN, PURPLE, RED }
    local progress = (frame - 1) / self.stepFrames
    for index, path in ipairs(self.units) do
      local at = math.min(math.floor(progress), #path - 1)
      local t = math.min(progress - at, 1)
      local from = path[at + 1]
      local to = path[math.min(at + 2, #path)]
      local x1, y1 = layout:toPixel(from[1], from[2])
      local x2, y2 = layout:toPixel(to[1], to[2])
      local x = x1 + (x2 - x1) * t
      local y = y1 + (y2 - y1) * t
      if at >= #path - 1 then
        x, y = tx, ty
      end
      color(PAPER)
      love.graphics.circle("fill", x, y, 7)
      color(colors[(index - 1) % #colors + 1])
      love.graphics.circle("fill", x, y, 5.5)
    end
    legend({
      { MUTED, "search:previous(q, r), the next step toward the target" },
      { YELLOW, "target" },
    }, 300, 362)
  end,
}

animated["hex-offset-bounds"] = {
  width = 640,
  height = 420,
  fps = 12,
  prepare = function(self)
    local options = { size = 11 }
    self.columns = 30
    self.rows = 20
    self.cells = offsetCells(options, self.columns, self.rows)
    self.layout = fit(options, self.cells, 320, 214)
    self.frames = 48
  end,
  draw = function(self, frame)
    local layout = self.layout
    title("layout:offsetBounds(x, y, width, height)", 320)
    local angle = (frame - 1) / self.frames * math.pi * 2
    local width, height = 170, 110
    local x = 320 + math.cos(angle) * 170 - width / 2
    local y = 214 + math.sin(angle * 2) * 75 - height / 2
    local firstColumn, firstRow, lastColumn, lastRow = layout:offsetBounds(x, y, width, height)
    for _, cell in ipairs(self.cells) do
      local column, row = cell[3], cell[4]
      local inside = column >= firstColumn
        and column <= lastColumn
        and row >= firstRow
        and row <= lastRow
      if inside then
        fillHex(layout, cell[1], cell[2], BLUE, 0.45)
      else
        fillHex(layout, cell[1], cell[2], CELL)
      end
    end
    color(ORANGE)
    love.graphics.setLineWidth(2.5)
    love.graphics.rectangle("line", x, y, width, height)
    caption(
      string.format(
        "columns %d to %d, rows %d to %d: %d of %d cells drawn",
        firstColumn,
        lastColumn,
        firstRow,
        lastRow,
        (lastColumn - firstColumn + 1) * (lastRow - firstRow + 1),
        #self.cells
      ),
      320,
      400
    )
  end,
}

-- Squares ---------------------------------------------------------------------

local function square(board, x, y)
  return board.x + x * board.size, board.y + y * board.size
end

local function squareCenter(board, x, y)
  return board.x + (x + 0.5) * board.size, board.y + (y + 0.5) * board.size
end

local function fillSquare(board, x, y, rgb, alpha)
  local left, top = square(board, x, y)
  local gap = math.max(1, board.size * 0.04)
  color(rgb, alpha)
  love.graphics.rectangle(
    "fill",
    left + gap,
    top + gap,
    board.size - gap * 2,
    board.size - gap * 2,
    2,
    2
  )
end

-- A board of columns x rows cells, starting at cell (firstX, firstY), centered on x, y.
local function board(columns, rows, size, x, y, firstX, firstY)
  return {
    size = size,
    x = x - columns * size / 2 - (firstX or 0) * size,
    y = y - rows * size / 2 - (firstY or 0) * size,
  }
end

local function drawSquareRoute(grid, route, rgb)
  local points = {}
  for _, cell in ipairs(route) do
    local x, y = squareCenter(grid, cell[1], cell[2])
    points[#points + 1] = x
    points[#points + 1] = y
  end
  color(PAPER, 0.8)
  love.graphics.setLineWidth(6)
  love.graphics.line(points)
  color(rgb)
  love.graphics.setLineWidth(3)
  love.graphics.line(points)
end

still["grid-directions"] = {
  width = 760,
  height = 360,
  draw = function()
    local left = board(5, 5, 54, 190, 186, -2, -2)
    title("Grid.neighbor(x, y, direction)", 190)
    for y = -2, 2 do
      for x = -2, 2 do
        fillSquare(left, x, y, (x == 0 and y == 0) and CELL_LIGHT or CELL)
      end
    end
    for direction = 1, 8 do
      local x, y = Grid.neighbor(0, 0, direction)
      local rgb = direction % 2 == 1 and BLUE or ORANGE
      fillSquare(left, x, y, rgb, 0.3)
      local centerX, centerY = squareCenter(left, x, y)
      write(tostring(direction), centerX, centerY - 7, rgb, fonts.big)
      write(string.format("%d, %d", x, y), centerX, centerY + 13, MUTED, fonts.small)
    end
    local centerX, centerY = squareCenter(left, 0, 0)
    write("0, 0", centerX, centerY, INK, fonts.small)

    local right = board(3, 3, 80, 570, 186, -1, -1)
    title("Grid.edgeKey(x, y, direction)", 570)
    for y = -1, 1 do
      for x = -1, 1 do
        fillSquare(right, x, y, (x == 0 and y == 0) and CELL_LIGHT or CELL)
      end
    end
    local x0, y0 = square(right, 0, 0)
    local x1, y1 = square(right, 1, 1)
    local edges = {
      { 3, x0, y0, x1, y0 },
      { 5, x0, y0, x0, y1 },
      { 1, x1, y0, x1, y1 },
      { 7, x0, y1, x1, y1 },
    }
    local middleX, middleY = squareCenter(right, 0, 0)
    for _, edge in ipairs(edges) do
      local direction = edge[1]
      local ownerX, ownerY, side = Grid.unkeyEdge(Grid.edgeKey(0, 0, direction))
      local labelX = middleX + ((edge[2] + edge[4]) / 2 - middleX) * 0.65
      local labelY = middleY + ((edge[3] + edge[5]) / 2 - middleY) * 0.65
      if ownerX == 0 and ownerY == 0 then
        stroke(edge[2], edge[3], edge[4], edge[5], GREEN, 5)
        write(tostring(direction), labelX, labelY, GREEN, fonts.big)
      else
        color(MUTED)
        love.graphics.setLineWidth(2)
        dashed(edge[2], edge[3], edge[4], edge[5], 6)
        write(tostring(direction), labelX, labelY, MUTED, fonts.big)
        local x, y = squareCenter(right, ownerX, ownerY)
        write("owns " .. side, x, y, MUTED, fonts.small)
      end
    end
    legend({
      { BLUE, "orthogonal" },
      { ORANGE, "diagonal" },
      { GREEN, "edges the cell owns: north (3) and west (5)" },
    }, 380, 340)
  end,
}

still["grid-movement"] = {
  width = 780,
  height = 330,
  draw = function()
    local columns, rows = 9, 8
    local walls = {}
    for y = 1, 3 do
      walls[Grid.key(4, y)] = true
    end
    for y = 4, 6 do
      walls[Grid.key(5, y)] = true
    end
    local function enter(x, y)
      if x < 0 or y < 0 or x >= columns or y >= rows or walls[Grid.key(x, y)] then
        return nil
      end
      return 1
    end
    local startX, startY, goalX, goalY = 1, 5, 7, 2
    local panels = {
      { "four-way", Grid.search() },
      { "diagonals = true", Grid.search({ diagonals = true }) },
      { "cutCorners = true", Grid.search({ diagonals = true, cutCorners = true }) },
    }
    for index, panel in ipairs(panels) do
      local centerX = 130 + (index - 1) * 260
      local grid = board(columns, rows, 25, centerX, 160)
      local search = panel[2]
      assert(search:find(startX, startY, goalX, goalY, math.huge, enter))
      title(panel[1], centerX)
      for y = 0, rows - 1 do
        for x = 0, columns - 1 do
          fillSquare(grid, x, y, walls[Grid.key(x, y)] and STONE or CELL)
        end
      end
      local route = {}
      search:path(goalX, goalY, function(x, y)
        route[#route + 1] = { x, y }
      end)
      drawSquareRoute(grid, route, GREEN)
      local sx, sy = squareCenter(grid, startX, startY)
      local gx, gy = squareCenter(grid, goalX, goalY)
      marker(sx, sy, YELLOW)
      marker(gx, gy, YELLOW)
      caption(
        string.format("%d steps, cost %.1f", #route - 1, search:costTo(goalX, goalY)),
        centerX,
        272
      )
    end
    caption("diagonal steps cost about 1.41; by default they do not pass a wall's corner", 390, 306)
  end,
}

still["grid-walls"] = {
  width = 560,
  height = 380,
  draw = function()
    local columns, rows = 12, 8
    local walls = {}
    local function wall(x, y, direction)
      walls[Grid.edgeKey(x, y, direction)] = true
    end
    for y = 0, rows - 1 do
      if y ~= 2 then
        wall(3, y, 1)
      end
      if y ~= 6 then
        wall(7, y, 1)
      end
    end
    for x = 0, 3 do
      if x ~= 1 then
        wall(x, 3, 7)
      end
    end
    for x = 8, 11 do
      if x ~= 10 then
        wall(x, 4, 3)
      end
    end
    local function enter(x, y, fromX, fromY)
      if x < 0 or y < 0 or x >= columns or y >= rows then
        return nil
      end
      if walls[Grid.edgeKey(fromX, fromY, Grid.direction(fromX, fromY, x, y))] then
        return nil
      end
      return 1
    end
    local search = Grid.search()
    local startX, startY, goalX, goalY = 1, 6, 10, 1
    assert(search:find(startX, startY, goalX, goalY, math.huge, enter))
    local grid = board(columns, rows, 36, 280, 186)
    title("Walls between cells, keyed by Grid.edgeKey")
    for y = 0, rows - 1 do
      for x = 0, columns - 1 do
        fillSquare(grid, x, y, CELL)
      end
    end
    for key in pairs(walls) do
      local x, y, direction = Grid.unkeyEdge(key)
      local left, top = square(grid, x, y)
      if direction == 3 then
        stroke(left, top, left + grid.size, top, STONE, 6)
      else
        stroke(left, top, left, top + grid.size, STONE, 6)
      end
    end
    local route = {}
    search:path(goalX, goalY, function(x, y)
      route[#route + 1] = { x, y }
    end)
    drawSquareRoute(grid, route, GREEN)
    local sx, sy = squareCenter(grid, startX, startY)
    local gx, gy = squareCenter(grid, goalX, goalY)
    marker(sx, sy, YELLOW)
    marker(gx, gy, YELLOW)
    caption(string.format("route through the doors: %d steps", #route - 1), 280, 360)
  end,
}

-- Output ----------------------------------------------------------------------

local function save(canvas, plain, path)
  love.graphics.setCanvas(plain)
  love.graphics.clear(0, 0, 0, 0)
  love.graphics.setColor(1, 1, 1, 1)
  love.graphics.setBlendMode("alpha", "premultiplied")
  love.graphics.draw(canvas)
  love.graphics.setBlendMode("alpha")
  love.graphics.setCanvas()
  local file = assert(io.open(path, "wb"))
  file:write(plain:newImageData():encode("png"):getString())
  file:close()
end

local function paint(canvas, draw, ...)
  love.graphics.setCanvas(canvas)
  love.graphics.clear(PAPER[1], PAPER[2], PAPER[3], 1)
  love.graphics.setLineStyle("smooth")
  love.graphics.setLineJoin("bevel")
  draw(...)
  love.graphics.setCanvas()
end

local function surfaces(width, height)
  return love.graphics.newCanvas(width, height, { msaa = 4 }),
    love.graphics.newCanvas(width, height)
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
  local output, runtime, only = positional[1], positional[2], positional[3]
  assert(output and runtime, "usage: love scripts/grid-figures <output> <runtime> [figure]")
  package.path = runtime .. "/?.lua;" .. package.path
  Hex = require("tuahex")
  Grid = require("tuagrid")
  fonts.small = love.graphics.newFont(11)
  fonts.label = love.graphics.newFont(13)
  fonts.title = love.graphics.newFont(15)
  fonts.big = love.graphics.newFont(18)

  local names = {}
  for name in pairs(still) do
    names[#names + 1] = name
  end
  for name in pairs(animated) do
    names[#names + 1] = name
  end
  table.sort(names)
  for _, name in ipairs(names) do
    if not only or only == name then
      local figure = still[name]
      if figure then
        local canvas, plain = surfaces(figure.width, figure.height)
        paint(canvas, figure.draw)
        save(canvas, plain, output .. "/" .. name .. ".png")
      else
        figure = animated[name]
        figure:prepare()
        local canvas, plain = surfaces(figure.width, figure.height)
        local folder = output .. "/" .. name
        assert(os.execute(string.format("mkdir -p %q", folder)) == 0)
        for frame = 1, figure.frames do
          paint(canvas, figure.draw, figure, frame)
          save(canvas, plain, string.format("%s/%04d.png", folder, frame))
        end
        print(string.format("FRAMES\t%s\t%d\t%d", name, figure.frames, figure.fps))
      end
      print("FIGURE\t" .. name)
    end
  end
  love.event.quit(0)
end

-- Print failures and exit instead of leaving LÖVE's error screen open.
function love.errorhandler(message)
  print("FIGURE_ERROR\n" .. debug.traceback(tostring(message), 2))
  return function()
    return 1
  end
end
