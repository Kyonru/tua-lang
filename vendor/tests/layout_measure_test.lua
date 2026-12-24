local Layout = require("tualayout")
local viewport = Layout.rect(0, 0, 240, 240)
local calls, words = 0, 12
local label = Layout.box({
  height = Layout.fit,
  padding = { left = 4, right = 6, top = 3, bottom = 7 },
  measure = function(width, height)
    assert(width and not height)
    calls = calls + 1
    local perLine = math.max(1, math.floor(width / 20))
    return math.min(perLine, words) * 20, math.ceil(words / perLine) * 15
  end,
})
local icon = Layout.box({ width = 20 })
local row = Layout.row({ height = Layout.fit, children = { icon, label }, gap = 10 })
local nextRow = Layout.box({ height = 15 })
local group = Layout.column({ height = Layout.fit, children = { row, nextRow }, gap = 4 })
assert(group:arrange(viewport))
assert(calls == 1 and label.bounds.width == 210 and nextRow.bounds.y == 44)
assert(group:arrange(Layout.rect(7, 10, 240, 100)))
assert(calls == 1 and nextRow.bounds.y == 54)
icon:setConstraints({ width = 120 })
assert(group:arrange(viewport))
assert(calls == 2 and nextRow.bounds.y == 59)
words = 4
label:invalidate()
assert(group:arrange(viewport))
assert(calls == 3 and nextRow.bounds.y == 29)
group:invalidate()
assert(group:arrange(viewport) and calls == 4)
row:setVisible(false)
assert(group:arrange(Layout.rect(0, 0, 120, 80)) and calls == 4)
row:setVisible(true)
local second = Layout.stack()
second:insert(row)
assert(group:arrange(viewport) and nextRow.bounds.y == 0)
assert(second:arrange(Layout.rect(0, 0, 180, 80)))
assert(calls == 5 and row.bounds.height == 40)
assert(not second:arrange(Layout.rect(0, 0, 100, 100)))
assert(calls == 6 and label.bounds.width == 0 and label.overflowX == 30)
assert(not second:arrange(Layout.rect(0, 0, 90, 95)) and calls == 6)
assert(not pcall(label.setContentSize, label, 10, 10))

-- Intrinsic widths settle before capped and weighted neighbors wrap.
local seenW, seenH
local function measure(w, h)
  seenW, seenH = w, h
  return 40, 10
end
local fit = Layout.box({ width = Layout.fit, height = Layout.fit, measure = measure })
row:remove(label)
local strip =
  Layout.row({ children = { fit, label, Layout.box({ width = Layout.fill(2), maxWidth = 100 }) } })
assert(strip:arrange(viewport))
assert(seenW == nil and seenH == nil and label.bounds.width == 100)
fit:setConstraints({ width = Layout.fit, maxWidth = 30, height = 25 })
assert(not strip:arrange(viewport))
assert(seenW == 30 and seenH == 25 and fit.overflowX == 10 and label.bounds.width == 110)
fit:setConstraints({})
strip:remove(fit)
local stack = Layout.column({ children = { fit, Layout.box({ height = 80 }) } })
assert(stack:arrange(viewport))
assert(seenW == 240 and seenH == 160)
assert(stack:arrange(Layout.rect(0, 0, 240, 100)))
assert(seenH == 20)
fit:setConstraints({ width = 120 })
assert(stack:arrange(viewport))
assert(seenW == 120 and seenH == 160)

-- Invalid results cannot poison the cache. A later attempt may succeed.
assert(not pcall(Layout.column, { measure = measure }))
assert(not pcall(Layout.box, { measure = 1 }))
local value = -1
local bad = Layout.box({
  height = Layout.fit,
  measure = function()
    return value, 10
  end,
})
assert(not pcall(bad.arrange, bad, viewport))
value = math.huge
assert(not pcall(bad.arrange, bad, viewport))
value = 25
assert(bad:arrange(viewport) and bad.bounds.height == 10)

-- A failed placement must not leave a cache hit for the previous viewport.
local leaf = Layout.box({
  measure = function(width)
    assert(width ~= 200)
    return 50, 10
  end,
})
local branch = Layout.stack({ children = { leaf } })
local root = Layout.column({ children = { branch } })
local original = Layout.rect(0, 0, 100, 100)
assert(root:arrange(original))
assert(not pcall(root.arrange, root, Layout.rect(0, 0, 200, 100)))
assert(root:arrange(original))
assert(root.bounds.width == 100 and branch.bounds.width == 100 and leaf.bounds.width == 100)

-- A sibling can throw after another renderer has cached new line breaks
-- with exactly the same measured dimensions. Retry at the original width.
local cachedWidth
local text = Layout.box({
  height = Layout.fit,
  measure = function(width)
    cachedWidth = width
    return 50, 10
  end,
})
local sibling = Layout.box({
  height = Layout.fit,
  measure = function(width)
    assert(width ~= 200)
    return 50, 10
  end,
})
local groupWithError = Layout.column({ children = { text, sibling } })
assert(groupWithError:arrange(original))
assert(not pcall(groupWithError.arrange, groupWithError, Layout.rect(0, 0, 200, 100)))
assert(cachedWidth == 200)
assert(groupWithError:arrange(original))
assert(cachedWidth == 100 and text.bounds.width == cachedWidth)
local retry = {}
assert(groupWithError:arrange(original, retry))
assert(retry.measured == 0 and retry.arranged == 0)

local font = {
  getWrap = function(_, text, limit)
    assert(text == "A B")
    if limit >= 30 then
      return 30, { text }
    end
    return 10, { "A", "B" }
  end,
  getHeight = function()
    return 12
  end,
  getLineHeight = function()
    return 1.5
  end,
}
local w, h = Layout.measureText(font, "A B")
assert(w == 30 and h == 18)
w, h = Layout.measureText(font, "A B", 20, 14)
assert(w == 10 and h == 28)
