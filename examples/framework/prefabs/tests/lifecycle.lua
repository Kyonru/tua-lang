-- Run against the emitted game from build/. No graphics context is needed.
local Depot = require("depot")
local Enemy = require("enemy")
local Fixtures = require("fixtures")
local ECS = require("tuaecs")
local Scope = require("tuascope")
local map = require("generated.depot.level")
local session = Scope.new()
local world = ECS.world()
local space = Fixtures.world()
local stencil = {}
local drones = world:query({ Enemy.Position, Enemy.Health })
local stats = world:reader(Enemy.Health)
local function empty()
  assert(space:inspect().colliders == 0 and drones:count() == 0)
  assert(not session:isClosed())
end

-- Fail after a registration, then cancel halfway through a different spawn.
local function partial(life)
  Fixtures.crate(life, space, { id = "crate", x = 1, y = 2 }, stencil)
  assert(space:inspect().colliders == 1)
  error("second collider failed")
end
local ok, err = pcall(session.spawn, session, partial)
assert(not ok and err:find("second collider failed"))
empty()
ok, err = pcall(session.spawn, session, function(life)
  Enemy.spawn(life, world, { id = "cancel", x = 2, y = 3 })
  life:close()
  return {}
end)
assert(not ok and err:find("cancelled"))
empty()

-- Individual crates and a static group can share a room without sharing cleanup.
local places = {
  { id = "one", x = 64, y = 80 },
  { id = "two", x = 96, y = 80 },
}
local solo = Fixtures.crate(session, space, places[1], stencil)
local batch = Fixtures.crates(session, space, places, stencil)
assert(#batch.items == 2 and batch.items[2].stencil == stencil)
solo.life:close()
assert(not space:contains(solo.body) and space:contains(batch.items[1].body))
batch.life:close()
empty()
local addBody = space.add
function space:add(spec)
  if spec.owner == "two" then
    error("second crate failed")
  end
  return addBody(self, spec)
end
ok, err = pcall(Fixtures.crates, session, space, places, stencil)
space.add = addBody
assert(not ok and err:find("second crate failed"))
empty()

-- Failure late in the second drone must release the entire half-loaded room.
local add = world.add
local added = 0
function world:add(entity, component, value)
  added = added + 1
  if added == 4 then
    error("second drone failed")
  end
  return add(self, entity, component, value)
end
ok, err = pcall(Depot.load, session, space, world, stencil)
world.add = add
assert(not ok and err:find("second drone failed"))
empty()

-- Each room samples its own fixtures. Only the world owner advances patrols.
local patrol = Enemy.patrol(world)
local position = world:reader(Enemy.Position)
local left = Depot.load(session, space, world, stencil)
local rightSpace = Fixtures.world()
local right = Depot.load(session, rightSpace, world, stencil)
local a = position(left.enemies[1].entity)
local b = position(right.enemies[1].entity)
local start = a.x
local dt = 1 / 120
patrol:update(dt)
left.step(dt)
right.step(dt)
assert(math.abs(a.x - start - 32 * dt) < 1e-9 and a.x == b.x)
left.life:close()
patrol:update(dt)
right.step(dt)
assert(math.abs(b.x - start - 64 * dt) < 1e-9)
right.life:close()
rightSpace:close()
empty()

local level = Depot.load(session, space, world, stencil)
assert(#level.crates == 10 and #level.plates == 2 and drones:count() == 2)
assert(space:inspect().colliders == 12)
for _, crate in ipairs(level.crates) do
  assert(crate.stencil == stencil and crate.update == nil)
end
local alpha, beta = level.enemies[1], level.enemies[2]
local slot = stats(alpha.entity)
assert(slot.health == 50 and stats(beta.entity).health == 80)
alpha.hit(7)
assert(slot.health == 43 and stats(beta.entity).health == 80)
assert(map:placements("enemy")[1].numbers.Health == 50)
local capacity = Enemy.capacity()
alpha.life:close()
assert(not stats(alpha.entity))
local replacement = Enemy.spawn(level.life, world, { id = alpha.id, x = 10, y = 10 })
assert(replacement.entity ~= alpha.entity and stats(replacement.entity) == slot)
alpha.hit(100)
alpha.life:close()
assert(slot.health == 40 and slot.speed == 24 and Enemy.capacity() == capacity)

-- Reuse the same slot across waves while keeping the original handle around.
local previous = replacement
for i = 1, 500 do
  previous.hit(40)
  assert(previous.life:isClosed())
  local fresh = Enemy.spawn(level.life, world, { id = tostring(i), x = i, y = 0 })
  previous.hit(5)
  assert(stats(fresh.entity) == slot and slot.health == 40)
  previous = fresh
end
assert(Enemy.capacity() == capacity and drones:count() == 2)

local plate = level.plates[1].pad
local gate = level.doors[map:placements("plate")[1].refs.Door]
local other = level.doors[map:placements("plate")[2].refs.Door]
local presses, releases = 0, 0
plate.events:on("changed", function(pressed)
  if pressed then
    presses = presses + 1
  else
    releases = releases + 1
  end
end)
local function enter(owner)
  return space:add({
    layer = "actor",
    owner = owner,
    x = plate.x,
    y = plate.y,
    width = 5,
    height = 5,
  })
end
local function step(count)
  level.step(1 / 120)
  assert(plate.occupants == count and gate.isOpen() == (count > 0))
  assert(not other.isOpen())
end
local foot = enter("first")
local hand = enter("first")
step(1)
local second = enter("second")
step(2)
space:remove(foot)
step(2)
space:remove(hand)
step(1)
space:remove(second)
step(0)
step(0)
assert(presses == 1 and releases == 1)
-- Keep an occupied doorway clear, even if its plate disappears. Reopening
-- while blocked must cancel the pending close when the doorway clears.
foot = enter("first")
step(1)
local parked = space:add({
  layer = "actor",
  owner = "second",
  x = gate.x - 10,
  y = gate.y - 10,
  width = 20,
  height = 20,
  collidesWith = { "solid" },
})
space:remove(foot)
level.step()
assert(gate.isOpen() and plate.occupants == 0)
space:move(parked, parked.x, parked.y)
assert(parked.x == gate.x - 10)
foot = enter("first")
step(1)
space:update(parked, gate.x + 10, gate.y)
step(1)
space:update(parked, gate.x, gate.y)
plate.life:close()
assert(gate.isOpen() and not plate.events:has("changed"))
space:remove(parked)
level.step()
assert(not gate.isOpen())

-- Remove a door before its snapshotted listener is reached.
local test = Fixtures.plate(level.life, space, { id = "test", x = plate.x, y = plate.y })
test.pad.events:once("changed", function()
  gate.life:close()
end)
Depot.connect(level.life, test, gate)
test.sample()
assert(gate.life:isClosed() and not test.pad.events:has("changed"))
space:remove(foot)
level.life:close()
level.life:close()
level.step(1 / 120)
empty()
local again = Depot.load(session, space, world, stencil)
assert(again.enemies[1].id == alpha.id and stats(again.enemies[1].entity).health == 50)
session:close()
assert(space:inspect().colliders == 0 and drones:count() == 0)
space:close()
print("Depot lifecycle passed")
