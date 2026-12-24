-- Record the real presenter's draw calls without requiring a graphics context.
local function noop() end
local screenWidth, screenHeight = 640, 720
local widths, heights, wraps = 0, 0, 0
local printed, active = {}, nil
local function font(path, size)
  local unit = path == "wide.ttf" and 20 or 10
  return {
    name = path,
    release = noop,
    getWidth = function(_, text)
      widths = widths + 1
      return #text * unit
    end,
    getHeight = function()
      heights = heights + 1
      return size
    end,
    getWrap = function(_, text, width)
      wraps = wraps + 1
      local lines = {}
      for index = 1, math.ceil(#text * unit / width) do
        lines[index] = "line"
      end
      return math.min(width, #text * unit), lines
    end,
  }
end
package.loaded.portraits = {
  new = function()
    return { dispose = noop }
  end,
}
love = {
  graphics = {
    getDimensions = function()
      return screenWidth, screenHeight
    end,
    newFont = font,
    push = noop,
    pop = noop,
    setColor = noop,
    rectangle = noop,
    setLineWidth = noop,
    line = noop,
    polygon = noop,
    setFont = function(face)
      active = face.name
    end,
    intersectScissor = noop,
    setScissor = noop,
    print = noop,
    printf = function(text, x, y, width)
      printed[text] = { x = x, y = y, width = width, font = active }
    end,
  },
}
local presenter = require("presenter").new()
local first = string.rep("A", 30)
local reason = string.rep("B", 60)
local node = {
  text = "abc",
  presentation = {
    runs = { { firstCluster = 2, lastCluster = 3, styles = { "underline" }, font = "wide.ttf" } },
  },
  options = {
    { text = first, font = "wide.ttf", enabled = false, reason = reason },
    { text = "Leave" },
  },
}
local clusters = { { text = "a" }, { text = "b" }, { text = "c" } }
local function draw(visible, selected, scroll)
  printed = {}
  return presenter.draw(node, clusters, visible, "panel", false, true, selected, scroll or 0)
end
draw(0, 1)
assert(widths == 3 and wraps == 3)
local start = printed[first]
assert(presenter.pick(start.x, start.y, clusters) == 1)
assert(presenter.pick(start.x, printed.Leave.y - 10, clusters) == nil, "gap between choices")
assert(start.font == "wide.ttf" and start.width == 472)
assert(printed[reason].y == start.y + 2 * 29 + 5)
assert(printed.Leave.y == start.y + 2 * 29 + 20 + 2 * 18 + 6 + 6)
local initialHeightCalls = heights
for frame = 1, 120 do
  presenter.update(1 / 60)
  draw(math.min(3, frame), 1)
  assert(printed[first].y == start.y and printed[reason].y == start.y + 63)
end
assert(widths == 3 and wraps == 3 and heights == initialHeightCalls)
draw(3, 2)
assert(not printed[reason] and printed.Leave.y == start.y + 2 * 29 + 26)
draw(3, 1)
assert(wraps == 3, "reusing a hidden reason must not wrap it again")
screenWidth = 1024
draw(3, 1)
assert(wraps == 6 and widths == 3, "only the wrap width changed")
assert(printed[reason].y == printed[first].y + 29 + 5)
screenHeight = 420
local limit, offset = draw(3, 2)
assert(limit > 0 and offset > 0 and offset <= limit)
local _, manual = draw(3, 2, 0)
assert(manual == 0 and wraps == 6, "manual scrolling stays independent of focus")
-- A translation replaces the presentation, even with the same number of choices.
local previousClusters = clusters
node.options[2].text = "Partir"
node.text = "oui"
clusters = { { text = "o" }, { text = "u" }, { text = "i" } }
draw(1, 2)
assert(presenter.pick(printed.Partir.x, printed.Partir.y, clusters) == 2)
assert(presenter.pick(printed.Partir.x, printed.Partir.y, previousClusters) == nil)
assert(printed.Partir and not printed.Leave and widths == 6 and wraps == 8)
draw(2, 2)
assert(widths == 6 and wraps == 8)
-- The narrow, disabled first choice is taller than this viewport.
screenWidth, screenHeight = 640, 420
local tallLimit, tallScroll = draw(3, 1, 90)
assert(tallLimit > 0 and tallScroll == 32, "show the start of an oversized choice")
local last = printed[first]
assert(presenter.pick(last.x, last.y, clusters) == 1)
presenter.dispose()
assert(presenter.pick(last.x, last.y, clusters) == nil)

-- A history snapshot can be a new table on every draw. Only text and
-- available width affect the wrapped passage heights.
local transcript = require("transcript").new()
local before = wraps
local function history(text)
  return { { text = "First" }, { text = text, kind = "choice" } }
end
screenWidth, screenHeight = 1120, 720
transcript.draw(history("Second"), 0)
transcript.draw(history("Second"), 20)
assert(wraps == before + 2)
transcript.draw(history("Deuxième"), 0)
assert(wraps == before + 3)
screenWidth, screenHeight = 640, 480
assert(transcript.click(56, 380) == -1 and transcript.click(168, 412) == -1)
assert(transcript.click(472, 380) == 1 and transcript.click(584, 412) == 1)
assert(transcript.click(169, 380) == 0 and transcript.click(584, 413) == 0)
transcript.draw(history("Deuxième"), 0)
assert(wraps == before + 5)
local empty, reset = transcript.draw({}, 99)
assert(empty == 0 and reset == 0)
transcript.dispose()
print("SHOWCASE_LAYOUT_OK 120 reveal frames, no extra measurements, wrapped choices and focus")
