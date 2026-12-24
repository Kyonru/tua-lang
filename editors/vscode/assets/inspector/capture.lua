-- Explicit development scenario. Run one deterministic frame in a private copy.
local case = ...
local function write(name, bytes)
  local file = assert(io.open(case.output .. "/" .. name, "wb"))
  assert(file:write(bytes))
  assert(file:close())
end

local function capture()
  local scenario = assert(love.filesystem.load("__layout_scenario.lua"))()
  local game, root, names = scenario(case, assert(love.filesystem.load("__layout_game.lua")))
  package.loaded.main = game
  if love.load then
    love.load({}, {})
  end
  if love.update then
    love.update(0)
  end
  local g = love.graphics
  g.origin()
  g.clear(g.getBackgroundColor())
  love.draw()
  local rows = {}
  local function visit(node, path, depth)
    if not node.visible then
      return
    end
    assert(depth <= 32 and #rows < 512, "layout capture exceeds 512 nodes or 32 levels")
    local facts = assert(node:describe(), "arrange the root before capturing")
    local label = names and names[node] or node.kind
    assert(type(label) == "string" and label:match("^[%w_-]+$") and #label <= 48, "invalid layout name")
    path = path .. label
    local b = facts.bounds
    rows[#rows + 1] = table.concat({
      path, b.x, b.y, b.width, b.height, facts.width.shortfall, facts.height.shortfall,
    }, "\t")
    if node.children then
      for i, child in ipairs(node.children) do
        visit(child, path .. "/" .. i .. "-", depth + 1)
      end
    end
  end
  visit(root, "", 1)
  assert(#rows > 0, "the captured root is hidden")
  write("bounds.tsv", table.concat(rows, "\n"))
  g.captureScreenshot(function(image)
    local png = image:encode("png")
    write("frame.png", png:getString())
    write("pixels.txt", love.data.encode("string", "hex", love.data.hash("sha256", image:getString())))
    png:release()
    image:release()
  end)
  g.present()
  if love.quit then
    love.quit()
  end
end

function love.run()
  local ok, message = xpcall(capture, debug.traceback)
  if not ok then
    io.stderr:write(message, "\n")
  end
  return function()
    return ok and 0 or 1
  end
end
