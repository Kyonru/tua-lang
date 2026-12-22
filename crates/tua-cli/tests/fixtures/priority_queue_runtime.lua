local PriorityQueue = require("tuapriorityqueue")

-- Errors name the calling line, not the runtime.
local function fails(fragment, call)
  local ok, message = pcall(call)
  assert(not ok, "expected an error containing " .. fragment)
  assert(message:find(fragment, 1, true), message)
  assert(
    message:find("priority_queue_runtime.lua", 1, true),
    "error points into the runtime: " .. message
  )
end

-- An empty queue returns nothing.
do
  local queue = PriorityQueue.new()
  assert(queue:count() == 0)
  local item, priority = queue:pop()
  assert(item == nil and priority == nil)
  item, priority = queue:peek()
  assert(item == nil and priority == nil)
  queue:clear()
  assert(queue:count() == 0)
end

-- The lowest priority leaves first; peek looks without removing.
do
  local queue = PriorityQueue.new()
  queue:push("ogre", 30)
  queue:push("bat", 5)
  queue:push("hero", 12)
  queue:push("rat", -2)
  queue:push("wall", math.huge)
  queue:push("ghost", -math.huge)
  assert(queue:count() == 6)
  local item, priority = queue:peek()
  assert(item == "ghost" and priority == -math.huge and queue:count() == 6)
  local order = {}
  while queue:count() > 0 do
    item, priority = queue:pop()
    order[#order + 1] = item .. "@" .. tostring(priority)
  end
  assert(
    table.concat(order, " ") == "ghost@-inf rat@-2 bat@5 hero@12 ogre@30 wall@inf",
    table.concat(order, " ")
  )
end

-- Equal priorities leave in the order they were added, including items that
-- arrive while others wait.
do
  local queue = PriorityQueue.new()
  for index = 1, 5 do
    queue:push("a" .. index, 1)
  end
  assert(queue:pop() == "a1")
  queue:push("b1", 1)
  queue:push("early", 0)
  assert(queue:pop() == "early")
  local names = {}
  while queue:count() > 0 do
    names[#names + 1] = queue:pop()
  end
  assert(table.concat(names, " ") == "a2 a3 a4 a5 b1", table.concat(names, " "))
end

-- Random pushes and pops match a sorted reference list.
do
  local seed = 7
  local function random(limit)
    seed = (seed * 1103515245 + 12345) % 2147483648
    return seed % limit
  end
  local queue = PriorityQueue.new()
  local reference = {}
  local added = 0
  local function insert(item, priority)
    added = added + 1
    local entry = {
      item = item,
      priority = priority,
      order = added,
    }
    local index = #reference + 1
    -- Keep the reference ordered by priority, then by insertion.
    while
      index > 1
      and (
        reference[index - 1].priority > priority
        or (reference[index - 1].priority == priority and reference[index - 1].order > added)
      )
    do
      reference[index] = reference[index - 1]
      index = index - 1
    end
    reference[index] = entry
  end
  for step = 1, 4000 do
    if random(5) < 3 then
      -- Few distinct priorities, so ties are common.
      local priority = random(12) / 2
      queue:push(step, priority)
      insert(step, priority)
    else
      local item, priority = queue:pop()
      local expected = table.remove(reference, 1)
      if expected == nil then
        assert(item == nil and priority == nil)
      else
        assert(item == expected.item and priority == expected.priority)
      end
    end
    assert(queue:count() == #reference)
    local top = queue:peek()
    assert(top == (reference[1] and reference[1].item))
  end
end

-- Popped and cleared items are released, so the queue keeps no references.
do
  local queue = PriorityQueue.new()
  local watch = setmetatable({}, { __mode = "k" })
  for index = 1, 20 do
    local item = { index = index }
    watch[item] = true
    queue:push(item, index % 4)
  end
  for _ = 1, 10 do
    queue:pop()
  end
  collectgarbage()
  collectgarbage()
  local alive = 0
  for _ in pairs(watch) do
    alive = alive + 1
  end
  assert(alive == 10, "popped items stayed alive: " .. alive)
  queue:clear()
  collectgarbage()
  collectgarbage()
  assert(next(watch) == nil and queue:count() == 0)
  -- A cleared queue starts again from equal standing.
  queue:push("first", 1)
  queue:push("second", 1)
  assert(queue:pop() == "first" and queue:pop() == "second")
end

-- Invalid items and priorities raise errors at the calling line.
do
  local queue = PriorityQueue.new()
  fails("priority queue items cannot be nil", function()
    queue:push(nil, 1)
  end)
  for _, priority in ipairs({ 0 / 0, "1", true }) do
    fails("priority queue priority must be a number", function()
      queue:push("item", priority)
    end)
  end
  assert(queue:count() == 0)
  -- false is an item like any other.
  queue:push(false, 1)
  local item, priority = queue:pop()
  assert(item == false and priority == 1)
end

-- A queue that has grown allocates nothing for later pushes and pops.
do
  local queue = PriorityQueue.new()
  local function cycle()
    for index = 1, 64 do
      queue:push(index, (index * 37) % 11)
    end
    while queue:count() > 0 do
      queue:pop()
    end
  end
  cycle()
  collectgarbage()
  collectgarbage("stop")
  cycle()
  local before = collectgarbage("count")
  for _ = 1, 200 do
    cycle()
  end
  local allocated = collectgarbage("count") - before
  collectgarbage("restart")
  assert(allocated == 0, "priority queue allocated " .. allocated .. " KiB")
end

print("priority queue runtime passed")
