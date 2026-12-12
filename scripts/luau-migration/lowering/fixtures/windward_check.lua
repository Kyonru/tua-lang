-- Compare the real flight and draft functions against the frozen legacy output.
-- This harness intentionally exercises only those two modules, not Scene3D.
assert(package.loaded.flight == nil)
assert(package.loaded.upgrades == nil)
local flight = require("flight")
assert(package.loaded.upgrades == nil, "erased type import became a runtime load")
local upgrades = require("upgrades")
assert(rawequal(flight, require("flight")))
assert(rawequal(upgrades, require("upgrades")))

local base = upgrades.defaults()
assert(flight.balanced(base))

local function snapshot(stats)
  print(
    string.format(
      "%.17g %.17g %.17g %d %.17g %.17g %.17g %.17g %.17g %.17g %.17g %s %.17g %s",
      stats.speed,
      stats.gravity,
      stats.fuelSeconds,
      stats.airJumps,
      stats.jumpSpeed,
      stats.rechargeSeconds,
      stats.boostDelay,
      stats.boostThrust,
      stats.edgeGrace,
      stats.jumpBuffer,
      stats.fallSpeed,
      tostring(stats.restCharge),
      stats.landingRefund,
      stats.skill
    )
  )
end

local cards = {}
local drawbacks = {}
for seed = 1, 64 do
  local options = upgrades.draft(seed * 42101, 1, base)
  local repeatOptions = upgrades.draft(seed * 42101, 1, base)
  assert(#options == 3)
  local seen = {}
  for index, option in ipairs(options) do
    assert(not seen[option.kind])
    assert(option.kind == repeatOptions[index].kind and option.cost == repeatOptions[index].cost)
    seen[option.kind] = true
    cards[option.kind] = true
    if option.kind == "jump" then
      local stats = option.stats
      assert(stats.airJumps == 1)
      local fuel = stats.fuelSeconds < base.fuelSeconds and 1 or 0
      local gravity = stats.gravity > base.gravity and 1 or 0
      local speed = stats.speed < base.speed and 1 or 0
      assert(fuel + gravity + speed == 1)
      drawbacks[option.cost] = true
    end
    print(seed, index, option.kind, option.title, option.benefit, option.cost)
    snapshot(option.stats)
  end
end

local cardCount = 0
for _ in pairs(cards) do
  cardCount = cardCount + 1
end
assert(cardCount == 16)
local drawbackCount = 0
for _ in pairs(drawbacks) do
  drawbackCount = drawbackCount + 1
end
assert(drawbackCount == 3)

for seed = 1, 12 do
  local stats = upgrades.defaults()
  for level = 1, 36 do
    local options = upgrades.draft(seed * 42101, level, stats)
    local chosen, extreme
    for _, option in ipairs(options) do
      assert(flight.balanced(option.stats))
      local reach = flight.range(option.stats, 1.5, "boost", option.stats.airJumps > 0)
      local rank = seed % 2 == 0 and reach or -reach
      if not extreme or rank > extreme then
        extreme = rank
        chosen = option
      end
    end
    stats = assert(chosen).stats
    print(seed, level, chosen.kind, string.format("%.17g", extreme))
    snapshot(stats)
  end
end
print("Windward draft/flight slice passed")
