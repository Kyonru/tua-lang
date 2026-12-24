---Headless rectangles in logical viewport coordinates.
local Layout = {}
local Rect = {}
Rect.__index = Rect

local min = math.min
local huge = math.huge

local function finite(value, name)
  if type(value) ~= "number" or not (value > -huge and value < huge) then
    error("Layout " .. name .. " must be a finite number", 3)
  end
  return value
end

local function size(value, name)
  if finite(value, name) < 0 then
    error("Layout " .. name .. " must be nonnegative", 3)
  end
  return value
end

local function output(out)
  if out == nil then
    return setmetatable({}, Rect)
  end
  if getmetatable(out) ~= Rect then
    error("Layout output must be a Layout.rect", 3)
  end
  return out
end

local function write(rect, x, y, width, height)
  rect.x = x
  rect.y = y
  rect.width = width
  rect.height = height
  return rect
end

function Layout.rect(x, y, width, height, out)
  finite(x, "x")
  finite(y, "y")
  size(width, "width")
  size(height, "height")
  return write(output(out), x, y, width, height)
end

function Rect:unpack()
  return self.x, self.y, self.width, self.height
end

function Rect:center()
  return self.x + self.width * 0.5, self.y + self.height * 0.5
end

function Rect:contains(x, y)
  return x >= self.x and y >= self.y and x < self.x + self.width and y < self.y + self.height
end

-- Transforms map a local pivot to (x, y) in the parent's space. A clip is
-- expressed in the same local units as the target, before any transformation.
local function checkParents(transform)
  local slow, fast = transform, transform
  while fast and fast.parent do
    slow, fast = slow.parent, fast.parent.parent
    if slow == fast then
      error("Layout transform parent cycle", 3)
    end
  end
end

local function inverse(x, y, t)
  if t.parent then
    x, y = inverse(x, y, t.parent)
    if not x then
      return nil, nil
    end
  end
  local sx = t.scaleX or 1
  local sy = t.scaleY or sx
  if sx == 0 or sy == 0 then
    return nil, nil
  end
  x, y = x - (t.x or 0), y - (t.y or 0)
  if t.angle and t.angle ~= 0 then
    local c, s = math.cos(t.angle), math.sin(t.angle)
    x, y = x * c + y * s, y * c - x * s
  end
  x, y = x / sx + (t.pivotX or 0), y / sy + (t.pivotY or 0)
  if t.clip and not t.clip:contains(x, y) then
    return nil, nil
  end
  return x, y
end

function Layout.toLocal(x, y, transform)
  if transform.parent then
    checkParents(transform)
  end
  return inverse(x, y, transform)
end

local function available(target, index, eligible)
  local box = target.bounds
  return target.visible ~= false
    and box.width > 0
    and box.height > 0
    and (not eligible or eligible(index))
end

function Layout.pick(targets, x, y, eligible)
  for i = #targets, 1, -1 do
    local target = targets[i]
    if available(target, i, eligible) then
      local px, py = x, y
      if target.transform then
        px, py = Layout.toLocal(x, y, target.transform)
      end
      if px and target.bounds:contains(px, py) then
        return i
      end
    end
  end
  return nil
end

-- Navigation can reach items outside the current clip so the game can
-- reveal them. Transform centers forward, from the child to the root.
local function center(target)
  local x, y = target.bounds:center()
  local t = target.transform
  if t and t.parent then
    checkParents(t)
  end
  while t do
    local sx = t.scaleX or 1
    local sy = t.scaleY or sx
    if sx == 0 or sy == 0 then
      return nil, nil
    end
    x, y = (x - (t.pivotX or 0)) * sx, (y - (t.pivotY or 0)) * sy
    if t.angle and t.angle ~= 0 then
      local c, s = math.cos(t.angle), math.sin(t.angle)
      x, y = x * c - y * s, x * s + y * c
    end
    x, y = x + (t.x or 0), y + (t.y or 0)
    t = t.parent
  end
  return x, y
end

local function axis(direction)
  if direction == "left" then
    return true, -1
  elseif direction == "right" then
    return true, 1
  elseif direction == "up" then
    return false, -1
  elseif direction == "down" then
    return false, 1
  end
  error("Layout direction must be left, right, up or down", 3)
end

local function validLink(link, count)
  return type(link) == "number" and link % 1 == 0 and link >= 1 and link <= count
end

function Layout.neighbor(targets, index, direction, eligible, override)
  local horizontal, sign = axis(direction)
  if not validLink(index, #targets) then
    return nil
  end
  if override ~= nil then
    if
      validLink(override, #targets)
      and available(targets[override], override, eligible)
      and center(targets[override])
    then
      return override
    end
    return nil
  end
  local x, y = center(targets[index])
  if not x then
    return nil
  end
  local best, distance, drift = nil, huge, huge
  for i, target in ipairs(targets) do
    if i ~= index and available(target, i, eligible) then
      local px, py = center(target)
      if px then
        local dx, dy = px - x, py - y
        local ahead = horizontal and dx or dy
        if sign * ahead > 0 then
          local d = dx * dx + dy * dy
          local cross = math.abs(horizontal and dy or dx)
          if d < distance or (d == distance and cross < drift) then
            best, distance, drift = i, d, cross
          end
        end
      end
    end
  end
  return best
end

local function edge(value, name)
  if value == nil then
    return 0
  end
  return size(value, name)
end

-- If opposite insets meet, collapse the axis inside the source rectangle.
local function insetAxis(length, before, after)
  if after >= length - before then
    return math.max(0, min(length, length * 0.5 + (before - after) * 0.5)), 0
  end
  return before, length - before - after
end

local function insets(padding)
  local left, right, top, bottom
  if type(padding) == "table" then
    left = edge(padding.left, "left")
    right = edge(padding.right, "right")
    top = edge(padding.top, "top")
    bottom = edge(padding.bottom, "bottom")
  else
    left = size(padding, "padding")
    right, top, bottom = left, left, left
  end
  return left, right, top, bottom
end

function Rect:inset(padding, out)
  local left, right, top, bottom = insets(padding)
  local dx, width = insetAxis(self.width, left, right)
  local dy, height = insetAxis(self.height, top, bottom)
  return write(output(out), self.x + dx, self.y + dy, width, height)
end

local anchors = {
  topLeft = { 0, 0 },
  top = { 0.5, 0 },
  topRight = { 1, 0 },
  left = { 0, 0.5 },
  center = { 0.5, 0.5 },
  right = { 1, 0.5 },
  bottomLeft = { 0, 1 },
  bottom = { 0.5, 1 },
  bottomRight = { 1, 1 },
}

function Rect:align(width, height, anchor, out)
  size(width, "width")
  size(height, "height")
  if anchor == nil then
    anchor = "center"
  end
  local factors = anchors[anchor]
  if not factors then
    error("Layout.align expected a valid anchor", 2)
  end
  local x = self.x + (self.width - width) * factors[1]
  local y = self.y + (self.height - height) * factors[2]
  return write(output(out), x, y, width, height)
end

function Rect:split(axis, amount, gap, firstOut, restOut)
  if axis ~= "x" and axis ~= "y" then
    error("Layout.split axis must be 'x' or 'y'", 2)
  end
  if firstOut ~= nil and firstOut == restOut then
    error("Layout.split requires distinct outputs", 2)
  end
  -- Either destination may reuse the source. Read all fields before writing.
  local x, y, width, height = self:unpack()
  local length = axis == "x" and width or height
  local firstSize = min(size(amount, "amount"), length)
  local offset = min(firstSize + edge(gap, "gap"), length)
  local first = output(firstOut)
  local rest = output(restOut)
  if axis == "x" then
    write(first, x, y, firstSize, height)
    write(rest, x + offset, y, width - offset, height)
  else
    write(first, x, y, width, firstSize)
    write(rest, x, y + offset, width, height - offset)
  end
  return first, rest
end

-- Retained layout. Keep each result rectangle alive across edits and resizes.
local Node = {}
Node.__index = Node
local max = math.max

Layout.fit = "fit"

-- The game owns the font. No LÖVE dependency is needed to load Layout.
function Layout.measureText(font, text, width, lineHeight)
  local limit = width == nil and huge or size(width, "wrap width")
  local advance = lineHeight == nil and font:getHeight() * font:getLineHeight() or lineHeight
  local widest, lines = font:getWrap(text, limit)
  return widest, #lines * size(advance, "line height")
end

function Layout.fill(weight)
  if finite(weight, "fill weight") <= 0 then
    error("Layout fill weight must be positive", 2)
  end
  return { weight = weight }
end

-- A fill axis starts at its minimum. Fit uses the content measured below.
local function dimension(value, low, high, name)
  low = edge(low, "minimum")
  high = high == nil and huge or size(high, "maximum")
  if high < low then
    error("Layout minimum exceeds maximum for " .. name, 3)
  end
  if value == nil or value == Layout.fill then
    return low, high, 1
  elseif value == Layout.fit then
    return low, high, 0
  elseif type(value) == "table" then
    local weight = finite(value.weight, "fill weight")
    if weight <= 0 then
      error("Layout fill weight must be positive", 3)
    end
    return low, high, weight
  end
  local fixed = size(value, name)
  if fixed < low or fixed > high then
    error("Layout fixed " .. name .. " outside its limits", 3)
  end
  return fixed, fixed, 0
end

local function anchor(value)
  if value ~= nil and not anchors[value] then
    error("Layout expected a valid anchor", 3)
  end
  return anchors[value]
end

-- A boolean caches the whole subtree's fit result, including overflow.
-- Hidden branches have cleared bounds and need measuring when shown again.
local HIDDEN = {}
-- Remember a single edited branch when all siblings previously fit. If
-- that branch keeps its preferred size, the parent can reuse every slot.
-- Changes to visibility or weights must always redistribute the direct parent.
local function changed(node, redistribute)
  local child
  while node do
    if node.fits == nil then
      if redistribute and node.parent then
        node.parent.onlyChild = nil
      end
      if node.onlyChild ~= child then
        node.onlyChild = nil
      end
      return
    end
    redistribute = redistribute or node.fits == HIDDEN
    node.onlyChild = node.fits == true and child or nil
    node.fits = nil
    if redistribute then
      child = nil
      redistribute = false
    else
      child = node
    end
    node = node.parent
  end
end

local function constraints(node, opts)
  -- Validate both axes before changing either, even on an existing tree.
  local minW, maxW, weightX = dimension(opts.width, opts.minWidth, opts.maxWidth, "width")
  local minH, maxH, weightY = dimension(opts.height, opts.minHeight, opts.maxHeight, "height")
  if
    node.minWidth == minW
    and node.maxWidth == maxW
    and node.weightX == weightX
    and node.minHeight == minH
    and node.maxHeight == maxH
    and node.weightY == weightY
  then
    return
  end
  node.minWidth, node.maxWidth, node.weightX = minW, maxW, weightX
  node.minHeight, node.maxHeight, node.weightY = minH, maxH, weightY
  changed(node, true)
end

function Node:setConstraints(options)
  constraints(self, options)
end

-- A partial edit replaces just that axis, including its optional limits.
function Node:setWidth(value, minimum, maximum)
  local low, high, weight = dimension(value, minimum, maximum, "width")
  if self.minWidth ~= low or self.maxWidth ~= high or self.weightX ~= weight then
    self.minWidth, self.maxWidth, self.weightX = low, high, weight
    changed(self, true)
  end
end

function Node:setHeight(value, minimum, maximum)
  local low, high, weight = dimension(value, minimum, maximum, "height")
  if self.minHeight ~= low or self.maxHeight ~= high or self.weightY ~= weight then
    self.minHeight, self.maxHeight, self.weightY = low, high, weight
    changed(self, true)
  end
end

function Node:setPadding(padding)
  local left, right, top, bottom = insets(padding)
  if self.left ~= left or self.right ~= right or self.top ~= top or self.bottom ~= bottom then
    self.left, self.right, self.top, self.bottom = left, right, top, bottom
    changed(self)
  end
end

function Node:setGap(gap)
  if not self.children then
    error("Layout.setGap requires a group", 2)
  end
  gap = size(gap, "gap")
  if self.gap ~= gap then
    self.gap = gap
    if self.kind == "grid" then
      self.pitchX, self.pitchY = self.cellWidth + gap, self.cellHeight + gap
    end
    changed(self)
  end
end

local function invalidateSubtree(node)
  node.fits, node.onlyChild, node.measured = nil, nil, nil
  if node.children then
    for _, child in ipairs(node.children) do
      invalidateSubtree(child)
    end
  end
end

function Node:invalidate()
  changed(self.parent)
  invalidateSubtree(self)
end

-- Track branches that need allocated widths across moves, even while hidden. Ordinary
-- layouts never need the width pass for wrapped content.
local function track(node, count)
  if count == 0 then
    return
  end
  while node do
    node.widthDependents = node.widthDependents + count
    node = node.parent
  end
end

local function create(kind, options)
  local opts = options or {}
  local node = setmetatable({
    kind = kind,
    bounds = Layout.rect(0, 0, 0, 0),
    overflowX = 0,
    overflowY = 0,
    visible = opts.visible ~= false,
    anchor = anchor(opts.anchor),
    widthDependents = (kind == "wrap" or kind == "grid" or kind == "fan") and 1 or 0,
    contentWidth = 0,
    contentHeight = 0,
    gap = edge(opts.gap, "gap"),
  }, Node)
  constraints(node, opts)
  node.left, node.right, node.top, node.bottom = insets(opts.padding or 0)
  if opts.measure ~= nil then
    if kind ~= "box" or type(opts.measure) ~= "function" then
      error("Layout measure must be a function on a box", 3)
    end
    node.callback = opts.measure
    node.widthDependents = 1
  end
  if kind == "box" then
    if opts.children then
      error("Layout.box cannot have children", 3)
    end
    return node
  end
  node.align = anchor(opts.align) or anchors.topLeft
  node.children = {}
  -- Validate the whole list before taking ownership of any child.
  if opts.children then
    local seen = {}
    for i, child in ipairs(opts.children) do
      if getmetatable(child) ~= Node or child.parent or seen[child] then
        error("Layout children must be distinct unattached nodes", 3)
      end
      seen[child] = true
      node.children[i] = child
    end
    for _, child in ipairs(node.children) do
      node.widthDependents = node.widthDependents + child.widthDependents
      child.parent = node
      child.fits, child.onlyChild = nil, nil
    end
  end
  return node
end

function Layout.box(options)
  return create("box", options)
end

function Layout.row(options)
  return create("row", options)
end

function Layout.column(options)
  return create("column", options)
end

function Layout.stack(options)
  return create("stack", options)
end

function Layout.wrap(options)
  return create("wrap", options)
end

-- Vertical scrolling is a query. The game owns the offset and clip.
function Rect:scrollLimit(contentHeight)
  return max(0, size(contentHeight, "content height") - self.height)
end

local function offset(scroll, limit)
  return min(limit, max(0, scroll == nil and 0 or finite(scroll, "scroll")))
end

local function reveal(top, height, viewportHeight, limit, scroll)
  -- An oversized item cannot fit. Keep its beginning readable.
  local target = min(top, max(offset(scroll, limit), top + height - viewportHeight))
  return min(limit, max(0, target))
end

function Rect:reveal(item, contentHeight, scroll)
  return reveal(item.y - self.y, item.height, self.height, self:scrollLimit(contentHeight), scroll)
end

local floor, ceil = math.floor, math.ceil

local function itemCount(count)
  if size(count, "item count") % 1 ~= 0 then
    error("Layout item count must be an integer", 3)
  end
  return count
end

function Layout.grid(options)
  local width = size(options.cellWidth, "cell width")
  local height = size(options.cellHeight, "cell height")
  if width == 0 or height == 0 then
    error("Layout grid cell dimensions must be positive", 2)
  end
  local virtual = options.count ~= nil
  if virtual and options.children ~= nil then
    error("Layout.grid accepts either count or children", 2)
  end
  local count = virtual and itemCount(options.count) or 0
  local grid = create("grid", options)
  grid.cellWidth, grid.cellHeight = width, height
  grid.pitchX, grid.pitchY = width + grid.gap, height + grid.gap
  grid.virtual, grid.count = virtual, count
  grid.columns, grid.rows = 0, 0
  grid.viewport = Layout.rect(0, 0, 0, 0)
  return grid
end

-- A count keeps only the geometry. A retained group uses the same poses
-- to place visible children in unrotated slots.
local function poseGroup(kind, options, width, height)
  local virtual = options.count ~= nil
  if virtual and options.children ~= nil then
    error("Layout." .. kind .. " accepts either count or children", 3)
  end
  local count = virtual and itemCount(options.count) or 0
  local group = create(kind, options)
  group.itemWidth, group.itemHeight = width, height
  group.count, group.virtual = count, virtual
  return group
end

local turn = 2 * math.pi
function Layout.arc(options)
  local start = finite(options.startAngle or -math.pi / 2, "start angle")
  local sweep = finite(options.sweep or turn, "sweep")
  if math.abs(sweep) > turn then
    error("Layout arc sweep exceeds one turn", 2)
  end
  local radius = options.radius
  if radius ~= nil then
    size(radius, "radius")
  end
  local arc = poseGroup(
    "arc",
    options,
    edge(options.itemWidth, "item width"),
    edge(options.itemHeight, "item height")
  )
  arc.startAngle, arc.sweep, arc.radius = start, sweep, radius
  return arc
end

function Layout.fan(options)
  local width = size(options.itemWidth, "item width")
  local height = size(options.itemHeight, "item height")
  local spacing = size(options.spacing or width * 0.6, "spacing")
  local tilt = finite(options.tilt or math.pi / 12, "tilt")
  local curve = size(options.curve or height * 0.15, "curve")
  local spread = edge(options.spread, "spread")
  local lift = edge(options.lift, "lift")
  local fan = poseGroup("fan", options, width, height)
  fan.spacing, fan.tilt, fan.curve = spacing, tilt, curve
  fan.spread, fan.lift = spread, lift
  return fan
end

function Node:setFocus(item)
  if self.kind ~= "fan" then
    error("Layout.setFocus requires a fan", 2)
  end
  if item ~= nil then
    if self.virtual then
      if itemCount(item) < 1 or item > self.count then
        error("Layout focus index outside the fan", 2)
      end
    elseif getmetatable(item) ~= Node or item.parent ~= self then
      error("Layout focus requires a child of this fan", 2)
    end
  end
  if self.focus ~= item then
    self.focus = item
    changed(self)
  end
end

local function preparePoses(node, x, y, width, height)
  node.centerX, node.centerY = x + width / 2, y + height / 2
  if node.kind == "arc" then
    local diameter = min(width - node.itemWidth, height - node.itemHeight)
    node.distance = node.radius or max(0, diameter / 2)
    local closed = math.abs(node.sweep) == turn
    node.firstAngle = node.startAngle
    if node.count == 1 and not closed then
      node.firstAngle = node.startAngle + node.sweep / 2
    end
    node.step = node.sweep / max(1, closed and node.count or node.count - 1)
  else
    local gaps = node.count - 1
    local span = max(0, width - node.itemWidth)
    node.step = min(node.spacing, span / max(1, gaps))
    node.slack = max(0, span - gaps * node.step) / 2
    node.centerY = node.centerY + (node.lift - (gaps > 0 and node.curve or 0)) / 2
    if node.virtual then
      node.focusIndex = node.focus
    end
  end
end

-- Keep the focused center fixed. Spend the free margin first, then
-- borrow at most half of each remaining gap on that side of the hand.
local function fanOffset(node, index, focus)
  local left = index < focus
  local beyond = left and index - 1 or node.count - index
  local extra = min(node.spread, node.slack + beyond * node.step * 0.5)
  return left and -extra or extra
end

local function pose(node, index, resting)
  local x, y, angle = node.centerX, node.centerY, 0
  if node.kind == "arc" then
    angle = node.firstAngle + (index - 1) * node.step
    x = x + math.cos(angle) * node.distance
    y = y + math.sin(angle) * node.distance
  else
    local middle = (node.count + 1) / 2
    local t = node.count > 1 and (index - middle) / (middle - 1) or 0
    x = x + (index - middle) * node.step
    y = y + t * t * node.curve
    angle = t * node.tilt
    if node.focusIndex and not resting then
      if index == node.focusIndex then
        y, angle = y - node.lift, 0
      else
        x = x + fanOffset(node, index, node.focusIndex)
      end
    end
  end
  return x, y, angle, node.itemWidth / 2, node.itemHeight / 2
end

function Node:pose(index, resting)
  if
    not self.centerX
    or self.fits == HIDDEN
    or self.fits == nil
    or type(index) ~= "number"
    or index % 1 ~= 0
    or index < 1
    or index > self.count
  then
    error("Layout pose requires a valid index in an arranged fan or arc", 2)
  end
  return pose(self, index, resting)
end

function Node:setCount(count)
  if not self.virtual then
    error("Layout.setCount requires a group created with count", 2)
  end
  if self.count ~= itemCount(count) then
    self.count = count
    if self.focus and self.focus > count then
      self.focus = nil
    end
    changed(self)
  end
end

local function checkIndex(grid, index)
  if
    grid.columns == 0
    or type(index) ~= "number"
    or index % 1 ~= 0
    or index < 1
    or index > grid.count
  then
    error("Layout cell index outside the arranged grid", 3)
  end
end

local function cellOrigin(grid, index, scroll)
  local view = grid.viewport
  local i = index - 1
  return view.x + (i % grid.columns) * grid.pitchX,
    view.y + (floor(i / grid.columns) * grid.pitchY - scroll)
end

-- Never enumerate a virtual grid to find an adjacent item. Without a filter
-- each direction takes one lookup, including an incomplete last row.
function Node:neighbor(index, direction, eligible, override)
  local horizontal, sign = axis(direction)
  local columns, count = self.columns, self.count
  if not columns or columns == 0 or not validLink(index, count) then
    return nil
  end
  if override ~= nil then
    if validLink(override, count) and (not eligible or eligible(override)) then
      return override
    end
    return nil
  end
  local column = (index - 1) % columns
  local first = index - column
  if horizontal then
    local last = min(count, first + columns - 1)
    local i = index + sign
    while i >= first and i <= last do
      if not eligible or eligible(i) then
        return i
      end
      i = i + sign
    end
    return nil
  end
  first = first + sign * columns
  while first >= 1 and first <= count do
    local last = min(count, first + columns - 1)
    local nearest = min(first + column, last)
    if not eligible or eligible(nearest) then
      return nearest
    end
    for gap = 1, max(nearest - first, last - nearest) do
      if nearest - gap >= first and eligible(nearest - gap) then
        return nearest - gap
      end
      if nearest + gap <= last and eligible(nearest + gap) then
        return nearest + gap
      end
    end
    first = first + sign * columns
  end
  return nil
end

function Node:scrollLimit()
  return self.viewport:scrollLimit(self.contentHeight)
end

function Node:cell(index, scroll, out)
  checkIndex(self, index)
  local x, y = cellOrigin(self, index, offset(scroll, self:scrollLimit()))
  return write(output(out), x, y, self.cellWidth, self.cellHeight)
end

function Node:reveal(index, scroll)
  checkIndex(self, index)
  local top = floor((index - 1) / self.columns) * self.pitchY
  return reveal(top, self.cellHeight, self.viewport.height, self:scrollLimit(), scroll)
end

-- Division locates the candidate. At a fractional boundary, rounding can
-- put it one slot off. Compare with the same origins used to draw the cells.
local function axisIndex(point, origin, pitch, scroll)
  local index = floor((point - origin + scroll) / pitch)
  if point < origin + (index * pitch - scroll) then
    return index - 1
  end
  if point >= origin + ((index + 1) * pitch - scroll) then
    return index + 1
  end
  return index
end

function Node:indexAt(x, y, scroll)
  local view = self.viewport
  if self.columns == 0 or not view:contains(x, y) then
    return nil
  end
  local top = offset(scroll, self:scrollLimit())
  local col = axisIndex(x, view.x, self.pitchX, 0)
  local row = axisIndex(y, view.y, self.pitchY, top)
  local index = row * self.columns + col + 1
  if col >= self.columns or index > self.count then
    return nil
  end
  local left, start = cellOrigin(self, index, top)
  if x < left + self.cellWidth and y < start + self.cellHeight then
    return index
  end
  return nil
end

function Node:visibleRange(scroll)
  local view = self.viewport
  if self.columns == 0 or self.count == 0 or view.width == 0 or view.height == 0 then
    return 1, 0
  end
  local top = offset(scroll, self:scrollLimit())
  local first = axisIndex(view.y, view.y, self.pitchY, top)
  if view.y + (first * self.pitchY - top) + self.cellHeight <= view.y then
    first = first + 1
  end
  local bottom = view.y + view.height
  local last = axisIndex(bottom, view.y, self.pitchY, top)
  if view.y + (last * self.pitchY - top) < bottom then
    last = last + 1
  end
  if first >= last or first >= self.rows then
    return 1, 0
  end
  return first * self.columns + 1, min(self.count, last * self.columns)
end

function Node:setContentSize(width, height)
  if self.children or self.callback then
    error("Only Layout.box without a measure callback accepts a content size", 2)
  end
  size(width, "content width")
  size(height, "content height")
  if self.contentWidth ~= width or self.contentHeight ~= height then
    self.contentWidth, self.contentHeight = width, height
    changed(self)
  end
end

function Node:setVisible(visible)
  if type(visible) ~= "boolean" then
    error("Layout visibility must be boolean", 2)
  end
  if self.visible ~= visible then
    self.visible = visible
    changed(self, true)
  end
end

function Node:remove(child)
  if not self.children or getmetatable(child) ~= Node or child.parent ~= self then
    error("Layout.remove expected a child of this group", 2)
  end
  for i, current in ipairs(self.children) do
    if child == current then
      if self.focus == child then
        self.focus = nil
      end
      table.remove(self.children, i)
      track(self, -child.widthDependents)
      child.parent = nil
      child.fits, child.onlyChild = nil, nil
      changed(self)
      return
    end
  end
end

function Node:insert(child, index)
  if self.virtual or not self.children or getmetatable(child) ~= Node then
    error("Layout.insert requires a group and a child node", 2)
  end
  local parent = self
  while parent do
    if parent == child then
      error("Layout cannot insert a node into its own subtree", 2)
    end
    parent = parent.parent
  end
  local last = #self.children + (child.parent == self and 0 or 1)
  if index == nil then
    index = last
  elseif type(index) ~= "number" or index % 1 ~= 0 or index < 1 or index > last then
    error("Layout insertion index out of range", 2)
  end
  if child.parent == self then
    for i, current in ipairs(self.children) do
      if child == current then
        table.remove(self.children, i)
        table.insert(self.children, index, child)
        changed(self)
        return
      end
    end
  elseif child.parent then
    child.parent:remove(child)
  end
  table.insert(self.children, index, child)
  track(self, child.widthDependents)
  child.parent = self
  child.fits, child.onlyChild = nil, nil
  changed(self)
end

local function preferred(content, low, high, weight)
  if weight > 0 then
    return low
  end
  return min(high, max(low, content))
end

-- An uncapped fit axis has no limit. Zero is a real constraint.
local function measureContent(node, w, h)
  local width = w < huge and max(0, w - node.left - node.right) or nil
  local height = h < huge and max(0, h - node.top - node.bottom) or nil
  if node.measured and node.wrapWidth == width and node.wrapHeight == height then
    return false
  end
  local cw, ch = node.callback(width, height)
  size(cw, "measured width")
  size(ch, "measured height")
  node.measured, node.wrapWidth, node.wrapHeight = true, width, height
  local resized = cw ~= node.contentWidth or ch ~= node.contentHeight
  node.contentWidth, node.contentHeight = cw, ch
  return resized
end

-- Freeze children at their caps before giving out any fractional shares.
-- The unallocated remainder is used for alignment once all children are full.
local function distribute(children, spare, axis, weight, limit, start, finish)
  start, finish = start or 1, finish or #children
  -- Keep preferred dimensions intact. Most rows have at most one
  -- flexible slot, so handle them without extra passes for weights.
  local first = true
  repeat
    local total, largest = 0, 0
    local flexible, count = nil, 0
    for i = start, finish do
      local child = children[i]
      if child.visible then
        if first then
          child.share = child[axis]
        end
        if child[weight] > 0 and child.share < child[limit] then
          total = total + child[weight]
          largest = max(largest, child[weight])
          flexible = child
          count = count + 1
        end
      end
    end
    if spare <= 0 or count == 0 then
      return max(0, spare)
    end
    if count == 1 then
      local extra = min(spare, flexible[limit] - flexible.share)
      flexible.share = flexible.share + extra
      return spare - extra
    end
    first = false
    local scale = 1
    if total == huge then
      scale = largest
      total = 0
      for i = start, finish do
        local child = children[i]
        if child.visible and child.share < child[limit] then
          total = total + child[weight] / scale
        end
      end
    end

    local capped = false
    local available = spare
    for i = start, finish do
      local child = children[i]
      if child.visible and child[weight] > 0 and child.share < child[limit] then
        local share = available * (child[weight] / scale / total)
        local room = child[limit] - child.share
        if room <= share then
          child.share = child[limit]
          spare = spare - room
          capped = true
        end
      end
    end
    if not capped then
      for i = start, finish do
        local child = children[i]
        if child.visible and child[weight] > 0 and child.share < child[limit] then
          child.share = child.share + spare * (child[weight] / scale / total)
        end
      end
      return 0
    end
  until spare <= 0
  return 0
end

local function extent(count, pitch, cell)
  return count > 0 and (count - 1) * pitch + cell or 0
end

-- Allow a few units of floating-point roundoff in size comparisons only.
-- Keep point containment and cell boundaries exact.
local function excess(required, available)
  local difference = required - available
  return difference > available * 2 ^ -50 and difference or 0
end

local function gridSize(node, width)
  local columns = max(1, floor((width + node.gap) / node.pitchX))
  if columns > 1 and excess(extent(columns, node.pitchX, node.cellWidth), width) > 0 then
    columns = columns - 1
  elseif excess(extent(columns + 1, node.pitchX, node.cellWidth), width) == 0 then
    columns = columns + 1
  end
  local rows = ceil(node.count / columns)
  node.columns, node.rows = columns, rows
  return extent(min(columns, node.count), node.pitchX, node.cellWidth),
    extent(rows, node.pitchY, node.cellHeight)
end

-- Carry the rounding error to the next item so fractional sizes do not
-- accumulate into a spurious line break or overflow in a long row.
local function accumulate(total, correction, amount)
  local delta = amount - correction
  local sum = total + delta
  return sum, (sum - total) - delta
end

-- Pack preferred widths first. Each line distributes its own spare space
-- exactly like a row. Store placement on the children, without line tables.
local function wrapLines(node, width)
  local children = node.children
  local widest, height = 0, 0
  local start, used, tallest, correction = nil, 0, 0, 0
  for index = 1, #children + 1 do
    local child = children[index]
    if not child or child.visible then
      local nextWidth, nextCorrection
      if child then
        nextWidth, nextCorrection =
          accumulate(used, correction, (start and node.gap or 0) + child.w)
      end
      if start and (not child or excess(nextWidth, width) > 0) then
        local spare =
          distribute(children, width - used, "w", "weightX", "maxWidth", start, index - 1)
        local x = 0
        for i = start, index - 1 do
          local item = children[i]
          if item.visible then
            item.lineX = x + spare * node.align[1]
            item.lineY, item.lineHeight = height, tallest
            x = x + item.share + node.gap
          end
        end
        -- Distribution cannot exceed the budget unless an item was
        -- already too wide. Summing fractional shares again can drift.
        widest = max(widest, used, min(width, x - node.gap))
        height = height + tallest
        start, tallest = nil, 0
        if child then
          nextWidth, nextCorrection = child.w, 0
          height = height + node.gap
        end
      end
      if child then
        used, correction = nextWidth, nextCorrection
        start = start or index
        tallest = max(tallest, child.h)
      end
    end
  end
  return widest, height
end

-- Keep the trace private even when a caller supplies a defaulting stats table.
local traceKey = {}

-- Measure from leaves up. A fitted group sums its main axis, takes the
-- largest cross axis, and only charges gaps between participating children.
local function measure(node, stats)
  if stats then
    stats.measured = stats.measured + 1
    local trace = rawget(stats, traceKey)
    if trace then
      trace.measured[node] = (trace.measured[node] or 0) + 1
    end
  end
  local edited = node.onlyChild
  if edited then
    local oldW, oldH = edited.w, edited.h
    measure(edited, stats)
    if edited.w == oldW and edited.h == oldH then
      return
    end
    node.onlyChild = nil
  end
  -- Fit widths must be known before a row can divide the remaining space.
  if
    node.callback
    and node.weightX == 0
    and (node.weightY == 0 or node.minWidth ~= node.maxWidth)
  then
    measureContent(node, node.maxWidth, node.maxHeight)
  end
  local width, height = node.contentWidth, node.contentHeight
  if node.children then
    width, height = 0, 0
    local count, correction = 0, 0
    if node.kind == "fan" then
      node.focusIndex = nil
    end
    for _, child in ipairs(node.children) do
      if child.visible then
        if child ~= edited and (child.fits == nil or child.fits == HIDDEN) then
          measure(child, stats)
        end
        local gap = count > 0 and node.gap or 0
        if node.kind == "row" or node.kind == "wrap" then
          width, correction = accumulate(width, correction, gap + child.w)
        else
          width = max(width, child.w)
        end
        if node.kind == "column" then
          height, correction = accumulate(height, correction, gap + child.h)
        else
          height = max(height, child.h)
        end
        count = count + 1
        if child == node.focus then
          node.focusIndex = count
        end
      end
    end
    if node.itemWidth or node.kind == "grid" then
      if not node.virtual then
        node.count = count
      end
    end
    if node.kind == "fan" then
      width = extent(node.count, node.spacing, node.itemWidth)
      height = node.count > 0 and node.itemHeight + node.lift or 0
      if node.count > 1 then
        height = height + node.curve
      end
    elseif node.kind == "arc" then
      local diameter = (node.radius or 0) * 2
      width = node.count > 0 and node.itemWidth + diameter or 0
      height = node.count > 0 and node.itemHeight + diameter or 0
    elseif node.kind == "grid" then
      width = extent(node.count, node.pitchX, node.cellWidth)
    end
  end
  -- Fit width uses a single unbroken row. A resolved width can change
  -- the height and overflow, never the preferred width used by ancestors.
  node.w = preferred(width + node.left + node.right, node.minWidth, node.maxWidth, node.weightX)
  if node.kind == "grid" then
    width, height = gridSize(node, node.flowWidth or width)
  elseif node.kind == "fan" and node.flowWidth then
    width = min(width, max(node.itemWidth, node.flowWidth))
  elseif node.kind == "wrap" then
    width, height = wrapLines(node, node.flowWidth or width)
  end
  node.contentWidth, node.contentHeight = width, height
  node.requiredWidth = width + node.left + node.right
  node.requiredHeight = height + node.top + node.bottom
  node.h = preferred(node.requiredHeight, node.minHeight, node.maxHeight, node.weightY)
end

local function stretch(base, weight, limit, available)
  if weight > 0 then
    return max(base, min(available, limit))
  end
  return base
end

-- Width is independent of wrapped height. Use the same row shares and
-- caps as placement, then propagate changed heights before laying out columns.
local function resolveWidths(node, w)
  if node.fits ~= nil and node.fits ~= HIDDEN and node.bounds.width == w then
    return false
  end
  -- A single edit with unchanged preferred sizes keeps its previous slot.
  local edited = node.onlyChild
  if edited and node.bounds.width == w then
    return edited.widthDependents > 0 and resolveWidths(edited, edited.bounds.width)
  end
  if node.callback then
    if node.weightX > 0 and node.weightY == 0 and measureContent(node, w, node.maxHeight) then
      changed(node)
      return true
    end
    return false
  end
  local row = node.kind == "row"
  if row then
    distribute(node.children, w - node.requiredWidth, "w", "weightX", "maxWidth")
  end
  local _, width = insetAxis(w, node.left, node.right)
  local resized = false
  if
    (node.kind == "grid" or node.kind == "wrap" or node.kind == "fan") and node.flowWidth ~= width
  then
    node.flowWidth = width
    changed(node)
    resized = true
    if node.kind == "wrap" and node.widthDependents > 1 then
      wrapLines(node, width)
    end
  end
  if node.kind == "grid" then
    width = node.cellWidth
  elseif node.itemWidth then
    width = node.itemWidth
  end
  for _, child in ipairs(node.children) do
    if child.visible and child.widthDependents > 0 then
      local cw = (row or node.kind == "wrap") and child.share
        or stretch(child.w, child.weightX, child.maxWidth, width)
      if resolveWidths(child, cw) then
        resized = true
      end
    end
  end
  return resized
end

local function clear(node, stats)
  if stats then
    stats.visited = stats.visited + 1
  end
  if node.fits == HIDDEN then
    return
  end
  node.fits, node.onlyChild = HIDDEN, nil
  write(node.bounds, 0, 0, 0, 0)
  if node.kind == "grid" then
    write(node.viewport, 0, 0, 0, 0)
    node.rows, node.columns = 0, 0
    node.contentWidth, node.contentHeight = 0, 0
  end
  node.overflowX, node.overflowY = 0, 0
  if node.children then
    for _, child in ipairs(node.children) do
      clear(child, stats)
    end
  end
end

local function arrange(node, x, y, w, h, stats)
  if stats then
    stats.visited = stats.visited + 1
  end
  local bounds = node.bounds
  local edited = node.onlyChild
  node.onlyChild = nil
  if bounds.x == x and bounds.y == y and bounds.width == w and bounds.height == h then
    if node.parent and node.fits ~= nil and node.fits ~= HIDDEN then
      return node.fits
    end
    if edited then
      -- The old fit result guarantees that no other branch overflowed.
      node.fits = arrange(
        edited,
        edited.bounds.x,
        edited.bounds.y,
        edited.bounds.width,
        edited.bounds.height,
        stats
      )
      return node.fits
    end
  end
  if stats then
    stats.arranged = stats.arranged + 1
    local trace = rawget(stats, traceKey)
    if trace then
      trace.arranged[node] = true
    end
  end
  -- A callback may throw partway through placement. Never let a retry
  -- reuse a partially updated branch as if it still held its previous bounds.
  if node.widthDependents > 0 then
    node.fits = nil
  end
  -- With fill height and a fixed or flexible width, only overflow depends
  -- on content. Both dimensions are now known, including column shares.
  if
    node.callback
    and node.weightY > 0
    and (node.weightX > 0 or node.minWidth == node.maxWidth)
  then
    measureContent(node, w, h)
    node.requiredWidth = node.contentWidth + node.left + node.right
    node.requiredHeight = node.contentHeight + node.top + node.bottom
  end
  write(bounds, x, y, w, h)
  node.overflowX = excess(node.requiredWidth, w)
  node.overflowY = excess(node.requiredHeight, h)
  local fits = node.overflowX == 0 and node.overflowY == 0
  local children = node.children
  if not children then
    node.fits = fits
    return fits
  end

  local dx, width = insetAxis(w, node.left, node.right)
  local dy, height = insetAxis(h, node.top, node.bottom)
  x, y = x + dx, y + dy
  if node.itemWidth or node.kind == "grid" or node.kind == "wrap" then
    local grid = node.kind == "grid"
    if node.itemWidth then
      preparePoses(node, x, y, width, height)
    elseif grid then
      write(node.viewport, x, y, width, height)
    else
      y = y + max(0, height - node.contentHeight) * node.align[2]
    end
    local index = 0
    for _, child in ipairs(children) do
      if child.visible then
        index = index + 1
        local point = child.anchor or node.align
        local cx, cy, cw, slotHeight
        if grid or node.itemWidth then
          local slotWidth
          if grid then
            cx, cy = cellOrigin(node, index, 0)
            slotWidth, slotHeight = node.cellWidth, node.cellHeight
          else
            local px, py, _, ox, oy = pose(node, index)
            cx, cy = px - ox, py - oy
            slotWidth, slotHeight = node.itemWidth, node.itemHeight
          end
          cw = stretch(child.w, child.weightX, child.maxWidth, slotWidth)
          cx = cx + (slotWidth - cw) * point[1]
          if excess(cw, slotWidth) > 0 or excess(child.h, slotHeight) > 0 then
            fits = false
          end
        else
          cx, cy = x + child.lineX, y + child.lineY
          cw, slotHeight = child.share, child.lineHeight
        end
        local ch = stretch(child.h, child.weightY, child.maxHeight, slotHeight)
        cy = cy + (slotHeight - ch) * point[2]
        if not arrange(child, cx, cy, cw, ch, stats) then
          fits = false
        end
      else
        clear(child, stats)
      end
    end
    node.fits = fits
    return fits
  end
  local row, column = node.kind == "row", node.kind == "column"
  if row then
    local spare = distribute(children, w - node.requiredWidth, "w", "weightX", "maxWidth")
    x = x + spare * node.align[1]
  elseif column then
    local spare = distribute(children, h - node.requiredHeight, "h", "weightY", "maxHeight")
    y = y + spare * node.align[2]
  end

  for _, child in ipairs(children) do
    if child.visible then
      local anchorPoint = child.anchor or node.align
      local cx, cy = x, y
      local cw = row and child.share or child.w
      local ch = column and child.share or child.h
      if not row then
        cw = stretch(cw, child.weightX, child.maxWidth, width)
        cx = cx + (width - cw) * anchorPoint[1]
      end
      if not column then
        ch = stretch(ch, child.weightY, child.maxHeight, height)
        cy = cy + (height - ch) * anchorPoint[2]
      end
      if not arrange(child, cx, cy, cw, ch, stats) then
        fits = false
      end
      if row then
        x = x + cw + node.gap
      elseif column then
        y = y + ch + node.gap
      end
    else
      clear(child, stats)
    end
  end
  node.fits = fits
  return fits
end

function Node:arrange(viewport, stats)
  if self.parent then
    error("Layout.arrange requires the root of a tree", 2)
  end
  if stats then
    stats.visited, stats.measured, stats.arranged = 0, 0, 0
  end
  if not self.visible then
    clear(self, stats)
    return true
  end

  -- A failed pass can leave a renderer caching a new wrap width even
  -- when its measured size did not change. Retry the entire tree once.
  if self.incomplete then
    invalidateSubtree(self)
  end
  -- Compare values, since a caller may reuse and overwrite the same viewport.
  if
    self.fits ~= nil
    and self.fits ~= HIDDEN
    and self.viewX == viewport.x
    and self.viewY == viewport.y
    and self.viewWidth == viewport.width
    and self.viewHeight == viewport.height
  then
    if stats then
      stats.visited = 1
    end
    return self.fits
  end
  self.incomplete = true
  if self.fits == nil or self.fits == HIDDEN then
    measure(self, stats)
  end
  local w = stretch(self.w, self.weightX, self.maxWidth, viewport.width)
  if self.widthDependents > 0 and resolveWidths(self, w) then
    measure(self, stats)
  end
  local h = stretch(self.h, self.weightY, self.maxHeight, viewport.height)
  local point = self.anchor or anchors.topLeft
  local x = viewport.x + (viewport.width - w) * point[1]
  local y = viewport.y + (viewport.height - h) * point[2]
  local fits = arrange(self, x, y, w, h, stats)
  self.viewX, self.viewY = viewport.x, viewport.y
  self.viewWidth, self.viewHeight = viewport.width, viewport.height
  self.overflowX = max(self.overflowX, excess(w, viewport.width))
  self.overflowY = max(self.overflowY, excess(h, viewport.height))
  self.fits = fits and self.overflowX == 0 and self.overflowY == 0
  self.incomplete = false
  return self.fits
end

-- Explain one normal arrangement. Keep debug records off the nodes, including
-- on callback errors and when a later frame switches back to plain arrange.
local function axisInfo(low, high, weight, requested, available, required, assigned)
  local mode = weight > 0 and "fill" or low == high and "fixed" or "fit"
  local content = excess(required, assigned)
  local reservation = excess(requested, available)
  local limit = "available"
  if content > reservation then
    limit = mode == "fixed" and "fixed" or assigned == high and "maximum"
      or assigned < available and "share" or "assigned"
  end
  return {
    mode = mode,
    minimum = low,
    maximum = high < huge and high or nil,
    weight = weight,
    requested = requested,
    available = available,
    required = required,
    assigned = assigned,
    shortfall = max(content, reservation),
    limit = limit,
  }
end

-- Read one arranged node in constant time. Do not remeasure or walk siblings.
function Node:describe()
  local node, parent = self, self.parent
  if not node.visible or type(node.fits) ~= "boolean" then
    return nil
  end
  local width, height = node.viewWidth, node.viewHeight
  local point = node.anchor or (parent and parent.align) or anchors.topLeft
  local ax, ay = point[1], point[2]
  if parent then
    local inner = parent.bounds:inset(parent)
    width, height = inner.width, inner.height
    if parent.kind == "row" then
      width = max(0, width - (parent.contentWidth - node.w))
      ax = 0
    elseif parent.kind == "column" then
      height = max(0, height - (parent.contentHeight - node.h))
      ay = 0
    elseif parent.kind == "grid" then
      width, height = parent.cellWidth, parent.cellHeight
    elseif parent.itemWidth then
      width, height = parent.itemWidth, parent.itemHeight
    elseif parent.kind == "wrap" then
      width, height = min(width, node.share), node.lineHeight
      ax = 0
    end
  end
  local bounds = Layout.rect(node.bounds:unpack())
  return {
    node = node,
    kind = node.kind,
    bounds = bounds,
    inner = bounds:inset(node),
    gap = node.gap,
    anchorX = bounds.x + ax * bounds.width,
    anchorY = bounds.y + ay * bounds.height,
    width = axisInfo(node.minWidth, node.maxWidth, node.weightX, node.w, width, node.requiredWidth, bounds.width),
    height = axisInfo(node.minHeight, node.maxHeight, node.weightY, node.h, height, node.requiredHeight, bounds.height),
    overflowX = node.overflowX,
    overflowY = node.overflowY,
    measured = 0,
    arranged = false,
  }
end

local function describe(node, entries, trace, parentIndex)
  local entry = node:describe()
  if not entry then
    return
  end
  local index = #entries + 1
  entries[index] = entry
  entry.parentIndex = parentIndex
  entry.measured = trace.measured[node] or 0
  entry.arranged = trace.arranged[node] == true
  if node.children then
    for _, child in ipairs(node.children) do
      describe(child, entries, trace, index)
    end
  end
end

function Layout.inspect(root, viewport)
  local trace = { measured = {}, arranged = {} }
  local stats = { [traceKey] = trace }
  local fits = root:arrange(viewport, stats)
  stats[traceKey] = nil
  local entries = {}
  describe(root, entries, trace, nil)
  return { fits = fits, stats = stats, entries = entries }
end

return Layout
