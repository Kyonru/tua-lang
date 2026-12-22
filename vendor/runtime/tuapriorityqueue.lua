---Priority queues: the lowest priority leaves first, and items with equal
---priorities leave in the order they were added.
local PriorityQueue = {}
local Queue = {}
Queue.__index = Queue

local floor = math.floor

local function describe(value)
  return type(value) == "number" and string.format("%.17g", value) or tostring(value)
end

function PriorityQueue.new()
  -- A binary heap in three parallel arrays. order records when each item was
  -- added, to keep equal priorities first in, first out.
  return setmetatable({
    items = {},
    priorities = {},
    order = {},
    size = 0,
    added = 0,
  }, Queue)
end

function Queue:push(item, priority)
  if item == nil then
    error("priority queue items cannot be nil", 2)
  end
  if type(priority) ~= "number" or priority ~= priority then
    error("priority queue priority must be a number, got " .. describe(priority), 2)
  end
  local items = self.items
  local priorities = self.priorities
  local order = self.order
  local added = self.added + 1
  self.added = added
  local index = self.size + 1
  self.size = index
  -- The new item was added last, so on equal priorities it stays below.
  while index > 1 do
    local parent = floor(index / 2)
    local parentPriority = priorities[parent]
    if parentPriority <= priority then
      break
    end
    items[index] = items[parent]
    priorities[index] = parentPriority
    order[index] = order[parent]
    index = parent
  end
  items[index] = item
  priorities[index] = priority
  order[index] = added
end

function Queue:pop()
  local size = self.size
  if size == 0 then
    return nil, nil
  end
  local items = self.items
  local priorities = self.priorities
  local order = self.order
  local topItem = items[1]
  local topPriority = priorities[1]
  local lastItem = items[size]
  local lastPriority = priorities[size]
  local lastOrder = order[size]
  -- Release the last slot, so the queue keeps no reference to a removed item.
  items[size] = nil
  priorities[size] = nil
  order[size] = nil
  size = size - 1
  self.size = size
  if size == 0 then
    self.added = 0
    return topItem, topPriority
  end
  local index = 1
  while true do
    local child = index * 2
    if child > size then
      break
    end
    local childPriority = priorities[child]
    if child < size then
      local rightPriority = priorities[child + 1]
      if
        rightPriority < childPriority
        or (rightPriority == childPriority and order[child + 1] < order[child])
      then
        child = child + 1
        childPriority = rightPriority
      end
    end
    if
      lastPriority < childPriority or (lastPriority == childPriority and lastOrder < order[child])
    then
      break
    end
    items[index] = items[child]
    priorities[index] = childPriority
    order[index] = order[child]
    index = child
  end
  items[index] = lastItem
  priorities[index] = lastPriority
  order[index] = lastOrder
  return topItem, topPriority
end

function Queue:peek()
  if self.size == 0 then
    return nil, nil
  end
  return self.items[1], self.priorities[1]
end

function Queue:count()
  return self.size
end

function Queue:clear()
  local items = self.items
  local priorities = self.priorities
  local order = self.order
  for index = self.size, 1, -1 do
    items[index] = nil
    priorities[index] = nil
    order[index] = nil
  end
  self.size = 0
  self.added = 0
end

return PriorityQueue
