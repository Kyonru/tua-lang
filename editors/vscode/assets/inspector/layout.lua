-- Development launcher only. Read the last arrangement, never call inspect
-- or arrange to answer a request. Neither the registry nor selection owns nodes.
local M = {}
local function weak(mode)
  return setmetatable({}, { __mode = mode })
end
local records, nodes, roots, expanded = weak("k"), weak("v"), weak("v"), weak("k")
local modules = weak("k")
-- Repeated factories cannot safely be edited as one instance. Saturate the
-- count, and withhold source editing beyond the site budget.
local sites, siteCount = {}, 0
local function trackSite(info)
  if not info.source or not info.currentline then
    return
  end
  local key = info.source .. ":" .. info.currentline
  if sites[key] then
    sites[key] = 2
  elseif siteCount < 4096 then
    sites[key] = 1
    siteCount = siteCount + 1
  end
  return key
end
local serial, frame, picked = 0, 0, 0
local selected, picking, installed, pickLimited = nil, false, false, false
local request, override
local guides = 134
local waiting = weak("k")
local maxRoots, maxRows, maxDepth, maxVisits = 16, 80, 24, 512

local function trackRoot(node, record)
  if not node.visible then
    if roots[record.slot] == node then
      roots[record.slot] = nil
    end
    waiting[node] = nil
    return
  end
  if roots[record.slot] == node then
    return
  end
  for i = 1, maxRoots do
    if not roots[i] or roots[i].parent or not roots[i].visible then
      roots[i] = node
      record.slot = i
      waiting[node] = nil
      return
    end
  end
  waiting[node] = true
end

-- A retained screen may be hidden or collected without another arrangement.
-- Admit waiting roots without requiring the game to invalidate its layout.
local function refreshRoots()
  local slot = 1
  for _ = 1, maxRoots do
    local node = next(waiting)
    if not node then
      return false
    end
    if node.visible and not node.parent then
      while slot <= maxRoots do
        local root = roots[slot]
        if not root or root.parent or not root.visible then
          break
        end
        slot = slot + 1
      end
      if slot > maxRoots then
        return true
      end
      roots[slot] = node
      records[node].slot = slot
      slot = slot + 1
    end
    waiting[node] = nil
  end
  return next(waiting) ~= nil
end

local function arrange(self, viewport, stats)
  local record = records[self]
  local counters = stats or record.stats
  local fits = record.arrange(self, viewport, counters)
  trackRoot(self, record)
  record.frame = frame
  record.visited, record.measured, record.arranged =
    counters.visited, counters.measured, counters.arranged
  return fits
end

-- Remember the revision that actually entered the Lua loader. A mirrored
-- project can be rebuilt before a lazy require, or while a factory survives.
-- Never attach the current file's identity to an older function.
local revisions = {}
local function recordRevision(loader)
  local source = debug.getinfo(loader, "S").source
  if source:sub(1, 1) ~= "@" then
    return
  end
  local file = source:sub(2)
  local fs = love.filesystem
  if not file:match("%.lua$") or not fs.getInfo(file .. ".map.json", "file") then
    return
  end
  local bytes = fs.read(file, 2097153)
  if not bytes or #bytes > 2097152 then
    revisions[source] = false
    return
  end
  -- Compare compiled chunks, including their line tables, so a rebuild
  -- between the searcher and read cannot assign the wrong revision.
  local check = loadstring(bytes, source)
  local hash = check and string.dump(check) == string.dump(loader)
    and love.data.encode("string", "hex", love.data.hash("sha256", bytes))
  if not hash or (revisions[source] ~= nil and revisions[source] ~= hash) then
    revisions[source] = false
  else
    revisions[source] = hash
  end
end

if love and love.filesystem and love.data and debug and debug.getinfo and loadstring then
  local searchers = package.loaders or package.searchers
  for index, searcher in ipairs(searchers) do
    searchers[index] = function(name)
      local loader, extra = searcher(name)
      if type(loader) == "function" then
        pcall(recordRevision, loader)
      end
      return loader, extra
    end
  end
end

-- A successful game write owns the axis, even when it happens to assign
-- the trial width. Inspector writes call the recorded setter directly.
local function gameSetter(method)
  return function(node, ...)
    local record = records[node]
    record[method](node, ...)
    if override and override.id == record.id then
      override = nil
      M.changed = true
    end
  end
end
local setWidth = gameSetter("setWidth")
local setConstraints = gameSetter("setConstraints")

local function constructor(fn, kind)
  return function(...)
    local node = fn(...)
    if
      type(node) == "table"
      and rawget(node, "kind") == kind
      and type(node.arrange) == "function"
      and node.bounds
      and node.minWidth
      and not records[node]
    then
      local info = debug and debug.getinfo and debug.getinfo(2, "Sl") or {}
      serial = serial + 1
      records[node] = {
        id = serial,
        source = info.source,
        revision = revisions[info.source] or nil,
        site = trackSite(info),
        line = info.currentline,
        arrange = node.arrange,
        setWidth = node.setWidth,
        setConstraints = node.setConstraints,
        stats = {},
      }
      nodes[serial] = node
      node.arrange = arrange
      if node.setWidth then
        node.setWidth = setWidth
      end
      if node.setConstraints then
        node.setConstraints = setConstraints
      end
    end
    return node
  end
end

function M.instrument(module)
  if
    type(module) ~= "table"
    or modules[module]
    or type(module.inspect) ~= "function"
    or type(module.measureText) ~= "function"
  then
    return
  end
  modules[module] = true
  for _, kind in ipairs({ "row", "column", "stack", "box", "wrap", "grid", "fan", "arc" }) do
    if type(module[kind]) == "function" then
      module[kind] = constructor(module[kind], kind)
    end
  end
end

-- Optional game-owned screen rectangles. Only plain numeric fields are read.
local axes = { "x", "y", "width", "height" }
local function rectangle(value)
  if type(value) ~= "table" then
    return
  end
  for _, key in ipairs(axes) do
    local n = rawget(value, key)
    if type(n) ~= "number" or not (math.abs(n) < math.huge) then
      return
    end
  end
  return { x = value.x, y = value.y, width = value.width, height = value.height }
end

local function viewOf(node)
  local main = package.loaded.main
  local map = type(main) == "table" and rawget(main, "layoutPresentation")
  local view = type(map) == "table" and rawget(map, node)
  if type(view) == "table" then
    return view
  end
end

local function presentation(node)
  local view = viewOf(node)
  if view then
    local order = rawget(view, "order")
    return rectangle(rawget(view, "bounds")),
      rectangle(rawget(view, "clip")),
      type(order) == "number" and order or 0
  end
  return nil, nil, 0
end

local function pathTo(node, allowDirty)
  if not node then
    return
  end
  local path = {}
  while node and records[node] and node.visible and #path < maxDepth do
    path[#path + 1] = node
    if not node.parent then
      if roots[records[node].slot] == node
        and (type(node.fits) == "boolean" or (allowDirty and node.fits == nil)) then
        return path
      end
      break
    end
    node = node.parent
  end
end

-- Explicit edits are the only commands that can arrange a tree. Keep one
-- override, and never resurrect a value the game has since replaced.
local function reloadStamp()
  local fs = love and love.filesystem
  if package.loaded.tuahotreload and fs and fs.read then
    return fs.read(".tuahotreload", 4096)
  end
end

local function activeChange()
  local node = override and nodes[override.id]
  if node and node.weightX == 0 and node.minWidth == override.value and node.maxWidth == override.value then
    return node
  end
end

local function rearrange(node)
  local root = node
  while root.parent do
    root = root.parent
  end
  local record = records[root]
  if record and root.viewWidth and root.visible then
    record.arrange(root, { x = root.viewX, y = root.viewY, width = root.viewWidth, height = root.viewHeight })
  end
end

local function restore()
  local node = activeChange()
  local old = override
  override = nil
  if node then
    records[node].setWidth(node, old.size, old.minimum, old.maximum)
    pcall(rearrange, node)
  end
end

local function tryWidth(node, id, value)
  if selected ~= id or not node or not pathTo(node) or not node.setWidth
    or not value or value < 0 or value > 65535 or value % 1 ~= 0 then
    return false
  end
  if not activeChange() then
    local facts = node:describe()
    if not facts then
      return false
    end
    local axis = facts.width
    override = {
      id = id,
      size = axis.mode == "fill" and { weight = axis.weight } or axis.mode == "fit" and "fit" or axis.minimum,
      minimum = axis.minimum,
      maximum = axis.maximum,
      original = axis.assigned,
      mode = axis.mode,
      stamp = reloadStamp(),
      main = package.loaded.main,
    }
  end
  override.value = value
  records[node].setWidth(node, value)
  if not pcall(rearrange, node) then
    restore()
    M.editError = true
  end
  return true
end

function M.reset()
  restore()
  request = nil
  guides = 134
  selected, picking, M.changed = nil, false, false
  expanded = weak("k")
  pickLimited = false
end

function M.command(action, id, value)
  local node = nodes[id]
  M.editError = false
  if action == "width" then
    return tryWidth(node, id, value)
  elseif action == "reset" and override and override.id == id then
    restore()
    return true
  end
  if action ~= "open" and action ~= "close" then
    pickLimited = false
  end
  if action == "guides" and id >= 0 and id <= 255 then
    guides = id
  elseif action == "locate" then
    request = id
  elseif action == "clear" then
    restore()
    selected, picking = nil, false
  elseif action == "pick" then
    restore()
    selected, picking = nil, true
  elseif node and action == "open" then
    expanded[node] = true
  elseif node and action == "close" then
    expanded[node] = nil
    local current = nodes[selected]
    while current and current ~= node do
      current = current.parent
    end
    if current then
      restore()
      selected = nil
    end
  elseif node and action == "select" and pathTo(node) then
    local path = pathTo(node)
    for i = 2, #path do
      expanded[path[i]] = true
    end
    if selected ~= id then
      restore()
    end
    selected, picking = id, false
  else
    return false
  end
  return true
end

local function details(node, root)
  local record, bounds = records[root], node.bounds
  local facts = node.describe and node:describe()
  if not facts then
    return
  end
  local shown, clip = presentation(node)
  return {
    target = rectangle(bounds),
    unique = sites[records[node].site] == 1,
    editable = type(node.setWidth) == "function",
    editError = M.editError,
    original = override and override.original,
    originalMode = override and override.mode,
    temporary = override and override.value,
    presented = shown,
    clip = clip,
    availableWidth = facts.width.available,
    availableHeight = facts.height.available,
    width = facts.width,
    height = facts.height,
    minWidth = node.minWidth,
    minHeight = node.minHeight,
    maxWidth = node.maxWidth < math.huge and node.maxWidth or nil,
    maxHeight = node.maxHeight < math.huge and node.maxHeight or nil,
    requestedWidth = node.w,
    requestedHeight = node.h,
    overflowX = facts.width.shortfall,
    overflowY = facts.height.shortfall,
    left = node.left,
    top = node.top,
    right = node.right,
    bottom = node.bottom,
    gap = node.gap,
    anchorX = facts.anchorX,
    anchorY = facts.anchorY,
    measured = record.measured,
    arranged = record.arranged,
    visited = record.visited,
  }
end

function M.snapshot()
  M.changed = false
  local path = pathTo(nodes[selected])
  -- A parent may be invalidated between frames. Wait for the next
  -- arrangement without exposing stale geometry or losing the selection.
  if not path and selected and not pathTo(nodes[selected], true) then
    selected = nil
  end
  local rows, seen, visits, limited = {}, {}, 0, refreshRoots()
  -- Keep sibling order. Reserve enough space for any selected ancestors
  -- still outside the budget, even when a very wide branch comes first.
  local reserved = path and #path or 0
  local function add(node, arrangedAt)
    local meta = records[node]
    if seen[node] or not meta then
      return
    end
    if path and node == path[reserved] then
      reserved = reserved - 1
    end
    seen[node] = true
    local box = node.bounds
    local view = viewOf(node)
    local label = view and rawget(view, "label")
    rows[#rows + 1] = {
      id = meta.id,
      label = type(label) == "string" and #label <= 96 and label or nil,
      parent = node.parent and records[node.parent].id or nil,
      source = meta.source,
      revision = meta.revision,
      line = meta.line,
      kind = node.kind,
      frame = arrangedAt,
      width = box.width,
      height = box.height,
      fits = node.fits,
      localOverflow = node.overflowX > 0 or node.overflowY > 0,
      virtual = node.virtual and node.count or nil,
      scroll = node.virtual and node.kind == "grid" and node:scrollLimit() or nil,
      scrollOnly = node.virtual and node.kind == "grid" and node.overflowX == 0
        and node.overflowY > 0 and node.overflowY <= node:scrollLimit(),
      count = node.children and #node.children or 0,
      loaded = expanded[node] == true,
    }
  end
  local function visit(node, depth, arrangedAt)
    visits = visits + 1
    if #rows + reserved >= maxRows or visits > maxVisits or depth > maxDepth then
      limited = true
      return
    end
    if not node.visible or not records[node] then
      return
    end
    add(node, arrangedAt)
    if node.children and expanded[node] then
      for _, child in ipairs(node.children) do
        if visits >= maxVisits or #rows + reserved >= maxRows then
          limited = true
          break
        end
        visit(child, depth + 1, arrangedAt)
      end
    end
  end
  for i = 1, maxRoots do
    local root = roots[i]
    if root and not root.parent and root.visible and type(root.fits) == "boolean" then
      visit(root, 1, records[root].frame)
    end
  end
  if path then
    for i = reserved, 1, -1 do
      add(path[i], records[path[#path]].frame)
    end
  end
  -- One-shot lookup, independent of expanded branches. Never send game data.
  local lookup, catalogue, searchLimited = request, nil, false
  request = nil
  if lookup then
    catalogue = {}
    local count = 0
    local function scan(node, depth)
      if count >= maxVisits or #catalogue >= maxRows or depth > maxDepth then
        searchLimited = true
        return
      end
      count = count + 1
      local meta = records[node]
      if meta and node.visible and type(node.fits) == "boolean" then
        catalogue[#catalogue + 1] = { id = meta.id, line = meta.line, source = meta.source, revision = meta.revision, kind = node.kind }
        if node.children then
          for _, child in ipairs(node.children) do
            scan(child, depth + 1)
            if searchLimited then
              break
            end
          end
        end
      end
    end
    for i = 1, maxRoots do
      if roots[i] and not roots[i].parent then
        scan(roots[i], 1)
      end
    end
  end
  return {
    guides = guides,
    request = lookup,
    catalogue = catalogue,
    searchLimited = searchLimited,
    state = serial > 0 and "unarranged" or next(modules) and "rectangles" or "unused",
    rows = rows,
    frame = frame,
    selected = path and selected,
    picking = picking,
    picked = picked,
    limited = limited,
    pickLimited = pickLimited,
    detail = path and details(path[1], path[#path]),
  }
end

local function contains(r, x, y)
  return x >= r.x and x < r.x + r.width and y >= r.y and y < r.y + r.height
end

local function hit(x, y)
  local best, priority, visits = nil, -math.huge, 0
  local limited = refreshRoots()
  local function visit(node, depth)
    visits = visits + 1
    if depth > maxDepth then
      limited = true
      return
    end
    if not records[node] or not node.visible then
      return
    end
    local shown, clip, order = presentation(node)
    if clip and not contains(clip, x, y) then
      return
    end
    -- Visit frontmost descendants first. Equal draw order keeps the
    -- first hit, even when the visit budget runs out on a large stack.
    if node.children then
      for i = #node.children, 1, -1 do
        if visits >= maxVisits then
          limited = true
          break
        end
        visit(node.children[i], depth + 1)
      end
    end
    if order > priority and contains(shown or node.bounds, x, y) then
      best, priority = node, order
    end
  end
  for i = maxRoots, 1, -1 do
    local root = roots[i]
    if root and not root.parent and root.visible and type(root.fits) == "boolean" then
      if visits >= maxVisits then
        limited = true
        break
      end
      visit(root, 1)
    end
  end
  return best, limited
end

local function pick(x, y)
  local node
  node, pickLimited = hit(x, y)
  picking, M.changed = false, true
  local path = pathTo(node)
  if not path then
    return
  end
  for i = 2, #path do
    expanded[path[i]] = true
  end
  selected = records[node].id
  picked = picked + 1
end

local function enabled(flag)
  return guides % (flag * 2) >= flag
end

local function outline(g, node)
  local shown, clip = presentation(node)
  local bounds = node.bounds
  local r = enabled(128) and shown or bounds
  local dx, dy = r.x - bounds.x, r.y - bounds.y
  local function stroke(x, y, w, h, red, green, blue)
    -- A dark keyline keeps the guides visible against bright artwork.
    g.setLineWidth(4)
    g.setColor(0, 0, 0, 0.85)
    g.rectangle("line", x, y, w, h)
    g.setLineWidth(2)
    g.setColor(red, green, blue)
    g.rectangle("line", x, y, w, h)
  end
  local function scissor(rect)
    if rect then
      if enabled(32) then
        stroke(rect.x, rect.y, rect.width, rect.height, 1, 0.5, 1)
      end
      g.intersectScissor(rect.x, rect.y, rect.width, rect.height)
    end
  end
  local parent = node.parent
  while parent do
    local _, ancestor = presentation(parent)
    scissor(ancestor)
    parent = parent.parent
  end
  scissor(clip)
  local info = node.describe and node:describe()
  if info and enabled(1) then
    local w, h = info.width.available, info.height.available
    local p = node.parent
    if p and (p.kind == "row" or p.kind == "wrap") then
      w = bounds.width
    elseif p and p.kind == "column" then
      h = bounds.height
    end
    local ax = bounds.width > 0 and (info.anchorX - bounds.x) / bounds.width or 0
    local ay = bounds.height > 0 and (info.anchorY - bounds.y) / bounds.height or 0
    stroke(info.anchorX + dx - ax * w, info.anchorY + dy - ay * h, w, h, 0.5, 1, 0.6)
  end
  if enabled(2) then
    g.setColor(0.12, 0.78, 1, 0.18)
    g.rectangle("fill", r.x, r.y, r.width, r.height)
    stroke(r.x, r.y, r.width, r.height, 0.12, 0.78, 1)
  end
  if enabled(4) and info and node.top + node.left + node.right + node.bottom > 0 then
    local inner = info.inner
    stroke(inner.x + dx, inner.y + dy, inner.width, inner.height, 1, 0.76, 0.2)
  end
  if enabled(8) and node.gap > 0 and node.children then
    local prior
    g.setColor(1, 0.75, 0.25, 0.6)
    for i = 1, math.min(#node.children, maxVisits) do
      local child = node.children[i]
      if child.visible then
        local b = child.bounds
        if prior then
          if node.kind == "column" then
            g.rectangle("fill", r.x, b.y + dy - node.gap, r.width, node.gap)
          elseif node.kind == "row" or (node.kind == "wrap" and child.lineY == prior.lineY) then
            g.rectangle("fill", b.x + dx - node.gap, b.y + dy, node.gap, b.height)
          end
        end
        prior = child
      end
    end
  end
  if info and enabled(16) then
    stroke(info.anchorX + dx - 4, info.anchorY + dy - 4, 8, 8, 1, 1, 1)
  end
  if info and enabled(64) then
    local function mark(axis, horizontal)
      if axis.shortfall <= 0 then
        return
      end
      local start = axis.limit == "available" and axis.available or axis.assigned
      if horizontal then
        stroke(r.x + start, r.y, axis.shortfall, r.height, 1, 0.3, 0.25)
      else
        stroke(r.x, r.y + start, r.width, axis.shortfall, 1, 0.3, 0.25)
      end
    end
    mark(info.width, true)
    mark(info.height, false)
  end
end

-- Intercept only the pick gesture. LÖVE dispatches events before polling
-- in update, so mask the same primary press until its release as well.
local function install()
  local handlers, mouse, g = love.handlers, love.mouse, love.graphics
  if not handlers or not mouse or not g or not g.present then
    return
  end
  installed = true
  local press, release = handlers.mousepressed, handlers.mousereleased
  local down, present = mouse.isDown, g.present
  local held = false
  handlers.mousepressed = function(x, y, button, ...)
    if picking and button == 1 then
      held = true
      pick(x, y)
      return
    end
    return press(x, y, button, ...)
  end
  handlers.mousereleased = function(x, y, button, ...)
    if button == 1 and held then
      held = false
      return
    end
    return release(x, y, button, ...)
  end
  mouse.isDown = function(...)
    if not held and not picking then
      return down(...)
    end
    for i = 1, select("#", ...) do
      local button = select(i, ...)
      if button ~= 1 and down(button) then
        return true
      end
    end
    return false
  end
  g.present = function(...)
    if selected or picking then
      local node = nodes[selected]
      if picking then
        node = hit(mouse.getPosition())
      end
      if pathTo(node) then
        g.push("all")
        g.origin()
        g.setShader()
        g.setScissor()
        pcall(outline, g, node)
        g.pop()
      end
    end
    return present(...)
  end
end

function M.frame()
  frame = frame + 1
  if override and (not activeChange() or not pathTo(nodes[override.id], true)
    or package.loaded.main ~= override.main or reloadStamp() ~= override.stamp) then
    restore()
    M.changed = true
  end
  if not installed and love and next(modules) then
    install()
  end
end

return M
