---
icon: lucide/arrow-down-0-1
---

# Priority queues

`PriorityQueue` holds items with a number each and hands back the item with
the lowest number first. Use it for turn order by initiative or speed,
events scheduled for a game time, and searches of your own. Items with equal
priorities leave in the order they were added, so ties stay predictable.
`PriorityQueue` works in ordinary Lua and LÖVE games, and Tua bundles its
runtime only when referenced.

Use a [bounded queue](bounded-queues.md) when work should leave in arrival
order with a hard limit, and a [timer group](../timers.md) to run functions after
a delay in seconds.

## Create a typed queue

Annotate the variable with the item type. The checker then rejects items of
another type, and `pop` and `peek` return that type:

```luau
type Event = {
  name: string,
  target: number,
}

local events: PriorityQueue<Event> = PriorityQueue.new()
events:push({
  name = "explode",
  target = 7,
}, 2.5)
events:push({
  name = "heal",
  target = 3,
}, 1)

local event, time = events:pop() -- the heal event, 1
```

Without the annotation the queue accepts any item, and `pop` returns values
of type `any`.

## Take turns in order of time

A unit that acts goes back into the queue at the current time plus its delay.
Faster units come around more often, and units that share a time act in the
order they were queued:

```luau
type Unit = {
  name: string,
  delay: number,
}

local turns: PriorityQueue<Unit> = PriorityQueue.new()
local clock = 0

local function startBattle(units: { Unit })
  turns:clear()
  for _, unit in ipairs(units) do
    turns:push(unit, 0)
  end
end

-- Call when the active unit has finished its action.
local function nextTurn(active: Unit): Unit?
  turns:push(active, clock + active.delay)
  local unit, time = turns:pop()
  clock = time or clock
  return unit
end
```

To show who acts after the active unit, `turns:peek()` returns the next item
without removing it.

## Change or cancel an entry

A queue cannot change an item's priority or remove one from the middle. Push
the item again with its new priority, and skip entries that are out of date
when they come out:

```luau
type Order = {
  unit: number,
  version: number,
}

local orders: PriorityQueue<Order> = PriorityQueue.new()
local currentVersion: { [number]: number } = {}

local function schedule(unit: number, time: number)
  local version = (currentVersion[unit] or 0) + 1
  currentVersion[unit] = version
  orders:push({
    unit = unit,
    version = version,
  }, time)
end

local function nextOrder(): Order?
  while orders:count() > 0 do
    local order = orders:pop()
    if order and order.version == currentVersion[order.unit] then
      return order
    end
  end
  return nil
end
```

[Square](../square-grids.md) and [hex](../hex-grids.md) searches skip stale
entries the same way inside their own queue.

## API reference

For plain Lua, `local PriorityQueue = require("tuapriorityqueue")` imports
the same optional runtime. Queue methods use colon calls.

| Function | Result |
| --- | --- |
| `PriorityQueue.new()` | A new, empty queue |
| `queue:push(item, priority)` | Adds an item |
| `queue:pop()` | Removes the item with the lowest priority and returns it with its priority; `nil, nil` when empty |
| `queue:peek()` | Returns the item with the lowest priority and its priority without removing it; `nil, nil` when empty |
| `queue:count()` | Number of items in the queue |
| `queue:clear()` | Removes every item |

Items can be any value except `nil`, including `false`. Priorities can be any
number except NaN, including `math.huge` for items that should wait behind
every other. Invalid items and priorities raise an error at the calling line.
`pop` and `clear` release the queue's references to removed items. A queue
that has grown to its largest size allocates nothing for later pushes and
pops.

## Try it

The [grid tactics example](../square-grids.md#try-it) takes turns with a
priority queue. The
[feature tour](https://github.com/Kyonru/tua-lang/blob/main/examples/features/src/priority_queue.tua)
orders two units by delay.
