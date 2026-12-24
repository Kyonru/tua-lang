local session = require("session")
local layouts = require("layout")
local lifts = require("lifts")
local flight = require("flight")
local upgrades = require("upgrades")
local course = require("course")
local jetpackPhase = "start"
local jetpackStartTime
local ignitionTime
local touchdownTime
local releasedFuel

local function makeRoute()
  return { index = 1, phase = "center", readyAt = 0, hold = false, boosts = 0, drops = 0 }
end

local function direction(value)
  if math.abs(value) < 0.091 then
    return 0
  end
  return value > 0 and 1 or -1
end

local function bearing(run)
  local index = math.min(run.state.platform, #run.layout.decks - 1)
  local here, nextIsland = run.layout.decks[index], run.layout.decks[index + 1]
  local x = nextIsland.center.x - here.center.x
  local z = nextIsland.center.z - here.center.z
  local distance = math.sqrt(x * x + z * z)
  return x / distance, z / distance
end

local function steer(route, run, capture)
  local state, feet = run.state, run.feet()
  local index = route.index - run.layout.decks[1].sequence + 1
  local deck = run.layout.decks[index]
  local target = run.layout.decks[index + 1]
  if state.progress > route.index or (state.finished and target and target.layer == "finish") then
    if target.transfer == "boost" then
      assert(
        state.fuel >= 0.5 - 0.00001 and (run.perks > 0 or state.fuel < 0.65),
        ("boost must use at most half a tank, seed %d island %d fuel %.3f"):format(
          run.seed,
          route.index + 1,
          state.fuel
        )
      )
      route.boosts = route.boosts + 1
    else
      assert(state.fuel == 1, "ordinary jumps and drops must work without fuel")
      if target.transfer == "drop" then
        route.drops = route.drops + 1
      end
    end
    route.index = state.finished and #run.layout.decks or state.progress
    route.readyAt = state.seconds + 1.05
    route.phase = "center"
    route.hold = false
    if not state.finished then
      return 0, 0, false, false
    end
  end
  if state.finished then
    assert(route.index == #run.layout.decks)
    capture("summit")
    return 0, 0, false, false
  end
  if state.seconds < route.readyAt then
    return 0, 0, false, false
  end

  if route.phase ~= "transfer" and target then
    if state.fuel < 0.999 then
      return 0, 0, false, false
    end
    if
      (lifts.moving(deck.travel) or lifts.moving(target.travel))
      and lifts.dockRemaining(state.seconds) < target.dockTime
    then
      return 0, 0, false, false
    end
  end

  local sine, cosine = bearing(run)
  if route.phase == "center" then
    local x, z = deck.center.x - feet.x, deck.center.z - feet.z
    local right, forward = direction(z * sine - x * cosine), direction(x * sine + z * cosine)
    if target and right == 0 and forward == 0 then
      route.phase = "approach"
    end
    return right, forward, false, false
  elseif route.phase == "approach" then
    local radius = deck.size.x / (2 * math.max(math.abs(sine), math.abs(cosine)))
    local progress = (feet.x - deck.center.x) * sine + (feet.z - deck.center.z) * cosine
    if progress >= radius - 0.56 then
      assert(state.groundLayer == deck.layer, "take off from the current island")
      route.phase = "transfer"
      route.hold = target.transfer == "boost"
      route.airUsed = false
      return 0, 1, target.transfer ~= "drop", route.hold
    end
    return 0, 1, false, false
  end

  local stopFuel = run.perks > 0 and 0.50 + 1 / 60 / run.stats.fuelSeconds or 0.521
  if route.hold and state.fuel <= stopFuel + 0.000001 then
    route.hold = false
    if route.boosts == 0 then
      capture("half-tank-jump")
    end
  end
  local remaining = (target.center.x - feet.x) * sine + (target.center.z - feet.z) * cosine
  local airJump = target.airJump
    and not route.airUsed
    and not route.hold
    and not state.grounded
    and not state.rising
  if airJump then
    route.airUsed = true
  end
  return 0, remaining >= 0.08 and 1 or 0, airJump, route.hold
end

local function fly(run, capture)
  local state = run.state
  if jetpackPhase == "start" then
    assert(state.grounded and state.fuel == 1)
    jetpackStartTime = state.seconds
    jetpackPhase = "hold"
    return true
  elseif jetpackPhase == "hold" then
    if state.boosting then
      local held = state.seconds - jetpackStartTime
      assert(
        held >= run.stats.boostDelay and held <= run.stats.boostDelay + 0.04,
        "boost follows the configured hold"
      )
      ignitionTime = state.seconds
      jetpackPhase = "trail"
    else
      assert(state.fuel == 1, "charging the boost must not consume fuel")
    end
    return true
  elseif jetpackPhase == "trail" then
    assert(state.boosting and state.fuel < 1 and not state.grounded)
    if state.seconds - ignitionTime >= 0.24 then
      capture("jetpack-exhaust")
      jetpackPhase = "burn"
    end
    return true
  elseif jetpackPhase == "burn" then
    if not state.boosting then
      assert(state.fuel < 0.001 and run.feet().y > 2, "boost lifts higher and shuts off when empty")
      jetpackPhase = "empty"
    end
    return true
  elseif jetpackPhase == "empty" then
    assert(not state.boosting)
    if state.grounded then
      assert(
        state.groundLayer == "start" and state.fuel < 0.03,
        "land back at the launch point with an empty tank"
      )
      touchdownTime = state.seconds
      jetpackPhase = "refill"
    else
      assert(state.fuel < 0.001, "an empty pack must stay empty in the air")
    end
  elseif jetpackPhase == "refill" then
    assert(state.grounded and not state.boosting, "standing on a platform refills the pack")
    local elapsed = state.seconds - touchdownTime
    if elapsed < run.stats.rechargeSeconds - 0.10 then
      assert(state.fuel < 0.98, "fuel should refill gradually")
    elseif elapsed >= run.stats.rechargeSeconds then
      assert(state.fuel == 1)
      jetpackPhase = "release-early"
      print("WINDWARD_JETPACK_REFILL_OK air boost, fuel exhaustion, and grounded refill")
      return true
    end
  elseif jetpackPhase == "release-early" then
    if state.boosting then
      releasedFuel = state.fuel
      jetpackPhase = "released"
    else
      return true
    end
  elseif jetpackPhase == "released" then
    assert(not state.grounded and not state.boosting and state.fuel == releasedFuel)
    assert(state.fuel > 0, "releasing Space must preserve unused fuel")
    jetpackPhase = "verified"
    print("WINDWARD_JETPACK_RELEASE_OK releasing Space cuts thrust and preserves fuel")
  end
  return false
end

local function edgeGap(from, to)
  local x, z = to.center.x - from.center.x, to.center.z - from.center.z
  local distance = math.sqrt(x * x + z * z)
  local radii = (to.size.x + from.size.x) * distance / (2 * math.max(math.abs(x), math.abs(z)))
  return distance - radii
end

local function verifyLayout(run)
  local route = run.layout.decks
  if run.challenge then
    assert(#route <= 10, "Endless Challenge uses at most ten slots")
  else
    assert(#route == run.level + 4, "one more island per level")
  end
  local function axisClearance(a, b, axis)
    local aMin = a.center[axis] + math.min(a.travel[axis], 0) - a.size.x / 2
    local aMax = a.center[axis] + math.max(a.travel[axis], 0) + a.size.x / 2
    local bMin = b.center[axis] + math.min(b.travel[axis], 0) - b.size.x * 1.15 / 2
    local bMax = b.center[axis] + math.max(b.travel[axis], 0) + b.size.x * 1.15 / 2
    return aMin > bMax or bMin > aMax
  end
  local parts = {}
  for index, deck in ipairs(route) do
    if index > 1 then
      local previous = route[index - 1]
      local gap = edgeGap(previous, deck)
      if (run.perks or 0) > 0 then
        local rise = deck.center.y - previous.center.y
        assert(gap + 1.02 <= flight.range(run.stats, rise, deck.transfer, deck.airJump) + 0.001)
      else
        local bounds = { jump = { 1.05, 2.94 }, boost = { 2.10, 5.50 }, drop = { 0.56, 1.66 } }
        assert(
          gap >= bounds[deck.transfer][1] and gap <= bounds[deck.transfer][2],
          "gap outside the doubled range"
        )
      end
    end
    for otherIndex = index + 1, #route do
      local other = route[otherIndex]
      assert(
        axisClearance(deck, other, "x") or axisClearance(deck, other, "z"),
        "islands must have disjoint footprints throughout their trajectories"
      )
    end
    parts[index] = ("%.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f"):format(
      deck.center.x,
      deck.center.y,
      deck.center.z,
      deck.size.x,
      deck.travel.x,
      deck.travel.y,
      deck.travel.z,
      deck.travelSeconds
    )
  end
  return table.concat(parts, "|")
end

local function verifySlots(run, handles)
  assert(run.state.revealed == #run.layout.decks)
  for i, island in ipairs(run.layout.decks) do
    local progress = run.state.liftProgress[island.layer] or 0
    local track = island.travel
    local hit = run.world:raycast({
      origin = {
        x = island.center.x + track.x * progress,
        y = island.center.y + track.y * progress + 1.5,
        z = island.center.z + track.z * progress,
      },
      direction = { x = 0, y = -1, z = 0 },
    }, 2, { mask = { [island.layer] = true } })
    if i == 1 and run.state.retireAt >= 0 then
      assert(not hit, "retiring art must have no collider at the old location")
    else
      assert(hit, "active island must have a collider")
      assert(
        math.abs(hit.point.y - island.center.y - island.size.y / 2 - track.y * progress) < 0.0001
      )
      if handles[island.layer] then
        assert(handles[island.layer] == hit.instance, "the same slot must reuse its box handle")
      end
      handles[island.layer] = hit.instance
    end
  end
end

local function ignoreCapture() end

local function assertStats(actual, expected)
  for name, value in pairs(expected) do
    assert(actual[name] == value, "unexpected modifier for " .. name)
  end
end

local function verifyRide()
  local distances, speeds = {}, {}
  for seed = 71, 103 do
    for _, island in ipairs(layouts.create(seed, 3, false).decks) do
      if lifts.moving(island.travel) then
        local track = island.travel
        local distance = math.sqrt(track.x ^ 2 + track.y ^ 2 + track.z ^ 2)
        local peak = 1.5 * distance / island.travelSeconds
        assert(peak <= 3.2 and lifts.progress(0, island.travelSeconds) == 0)
        assert(
          math.abs(lifts.progress(3.5 + island.travelSeconds, island.travelSeconds) - 1) < 0.00001
        )
        distances[string.format("%.2f", distance)] = true
        speeds[string.format("%.2f", peak)] = true
      end
    end
  end
  local function size(values)
    local count = 0
    for _ in pairs(values) do
      count = count + 1
    end
    return count
  end
  assert(
    size(distances) >= 10 and size(speeds) >= 10,
    "tracks should vary in distance and peak speed"
  )
  for _, endless in ipairs({ false, true }) do
    for _, seed in ipairs({ 71, 72, 73 }) do
      local run = course.create(seed, 1, endless)
      local route = makeRoute()
      for _ = 1, 700 do
        local sine, cosine = bearing(run)
        local right, forward, jump, hold = steer(route, run, ignoreCapture)
        local x, z = forward * sine - right * cosine, forward * cosine + right * sine
        run.step({ x = x, z = z, jump = jump, holdJump = hold }, 1 / 120)
        run.step({ x = x, z = z, jump = false, holdJump = hold }, 1 / 120)
        if run.state.progress == 2 then
          break
        end
      end
      assert(run.state.progress == 2 and run.state.grounded)
      local island = run.layout.decks[2]
      local track = island.travel
      local horizontal = track.x ~= 0 or track.z ~= 0
      assert(
        horizontal == (seed ~= 72) and (track.y ~= 0) == (seed ~= 71),
        "expected all three motion axes"
      )
      local initial = run.state.liftProgress[island.layer] or 0
      local start = run.feet()
      local reachedEnd, returned = false, false
      for _ = 1, 1000 do
        run.step({ x = 0, z = 0, jump = false, holdJump = false }, 1 / 120)
        local progress = run.state.liftProgress[island.layer] or 0
        assert(
          run.state.grounded and run.state.groundLayer == island.layer,
          "the lift must carry a stationary rider"
        )
        local feet = run.feet()
        for _, axis in ipairs({ "x", "y", "z" }) do
          assert(
            math.abs(feet[axis] - start[axis] - track[axis] * (progress - initial)) < 0.001,
            "rider feet must follow the movement on " .. axis
          )
        end
        reachedEnd = reachedEnd or progress > 0.999
        if reachedEnd and progress < 0.0001 then
          returned = true
          verifySlots(run, {})
          break
        end
      end
      assert(
        reachedEnd and returned,
        "the authored jump endpoint must be on the platform trajectory"
      )
      run.world:release()
    end
  end
  print(
    "WINDWARD_LIFTS_OK varied distances and speeds, shared dock window, and riders on all three track types"
  )
end

local function verifyUpgrades()
  local base = upgrades.defaults()
  local cards, penalties = {}, {}
  for seed = 1, 64 do
    local options = upgrades.draft(seed * 42101, 1, base)
    local same = upgrades.draft(seed * 42101, 1, base)
    assert(#options == 3)
    local seen = {}
    for index, option in ipairs(options) do
      assert(
        not seen[option.kind]
          and option.kind == same[index].kind
          and option.cost == same[index].cost
      )
      seen[option.kind] = true
      cards[option.kind] = option.stats
      if option.kind ~= "fuel" and option.kind ~= "speed" and option.kind ~= "gravity" then
        assert(option.cost ~= "", "the special modifier must disclose its cost")
      end
      if option.kind == "jump" then
        local after = option.stats
        assert(after.airJumps == 1 and option.cost ~= "")
        local fuel = after.fuelSeconds < base.fuelSeconds and 1 or 0
        local gravity = after.gravity > base.gravity and 1 or 0
        local speed = after.speed < base.speed and 1 or 0
        assert(fuel + gravity + speed == 1, "an air jump must carry exactly one drawback")
        penalties[option.cost] = true
      end
    end
  end
  local count = 0
  for _ in pairs(penalties) do
    count = count + 1
  end
  assert(count == 3 and cards.fuel and cards.speed and cards.gravity and cards.jump)
  assert(
    cards["high-jump"]
      and cards.recharge
      and cards.ignition
      and cards.thrust
      and cards.grace
      and cards.buffer
  )
  assert(
    cards["soft-fall"]
      and cards["rest-charge"]
      and cards["landing-charge"]
      and cards.dash
      and cards.brake
      and cards.dive
  )

  local function measure(stats, movement, jump, boost, ticks)
    local run = course.create(71, 1, false, stats)
    local firing = 0
    for tick = 1, ticks do
      run.step({ x = movement, z = 0, jump = jump and tick == 1, holdJump = boost }, 1 / 120)
      firing = firing + (run.state.boosting and 1 or 0)
    end
    local feet = run.feet()
    run.world:release()
    return feet, firing
  end

  local normalRun = measure(base, 1, false, false, 20)
  local fastRun = measure(cards.speed, 1, false, false, 20)
  assert(fastRun.x > normalRun.x)
  local normalJump = measure(base, 0, true, false, 36)
  local lightJump = measure(cards.gravity, 0, true, false, 36)
  assert(lightJump.y > normalJump.y)
  local highJump = measure(cards["high-jump"], 0, true, false, 36)
  assert(highJump.y > normalJump.y)
  local _, normalThrust = measure(base, 0, true, true, 90)
  local _, extraThrust = measure(cards.fuel, 0, true, true, 90)
  assert(extraThrust >= normalThrust + 11)
  local _, normalStart = measure(base, 0, true, true, 20)
  local _, earlierStart = measure(cards.ignition, 0, true, true, 20)
  assert(normalStart == 0 and earlierStart > 0)
  local normalBoost = measure(base, 0, true, true, 38)
  local strongerBoost = measure(cards.thrust, 0, true, true, 38)
  assert(strongerBoost.y > normalBoost.y)

  local function rechargeDuration(stats)
    local run = course.create(71, 1, false, stats)
    local landed
    for tick = 1, 500 do
      run.step({ x = 0, z = 0, jump = tick == 1, holdJump = tick <= 95 }, 1 / 120)
      if tick > 95 and run.state.grounded then
        landed = landed or run.state.seconds
        if run.state.fuel == 1 then
          local elapsed = run.state.seconds - landed
          run.world:release()
          return elapsed
        end
      end
    end
    error("the jetpack did not recharge")
  end
  assert(rechargeDuration(cards.recharge) < rechargeDuration(base) - 0.25)

  local function jumpAfterEdge(stats)
    local run = course.create(71, 1, false, stats)
    for _ = 1, 100 do
      run.step({ x = -1, z = 0, jump = false, holdJump = false }, 1 / 120)
      if not run.state.grounded then
        break
      end
    end
    assert(not run.state.grounded)
    for _ = 1, 11 do
      run.step({ x = 0, z = 0, jump = false, holdJump = false }, 1 / 120)
    end
    run.step({ x = 0, z = 0, jump = true, holdJump = false }, 1 / 120)
    local rising = run.state.rising
    run.world:release()
    return rising
  end
  assert(not jumpAfterEdge(base) and jumpAfterEdge(cards.grace))

  local function bufferHeight(stats)
    local run = course.create(71, 1, false, stats)
    for tick = 1, 100 do
      run.step({ x = 0, z = 0, jump = tick == 1 or tick == 72, holdJump = false }, 1 / 120)
    end
    local height = run.feet().y
    run.world:release()
    return height
  end
  assert(bufferHeight(cards.buffer) > bufferHeight(base) + 0.2)

  local jumper = course.create(71, 1, false, cards.jump)
  local function jumpTick(jump)
    jumper.step({ x = 0, z = 0, jump = jump, holdJump = false }, 1 / 120)
  end
  jumpTick(true)
  for _ = 1, 44 do
    jumpTick(false)
  end
  assert(not jumper.state.grounded and jumper.state.airJumps == 1)
  local before = jumper.feet().y
  jumpTick(true)
  assert(jumper.state.airJumps == 0 and jumper.state.rising and jumper.feet().y > before + 0.04)
  for _ = 1, 150 do
    jumpTick(false)
  end
  assert(jumper.state.grounded and jumper.state.airJumps == 1)
  jumper.world:release()

  local falling = flight.vertical(-14, base.gravity, cards["soft-fall"].fallSpeed, 1 / 120)
  assert(falling == -8 and cards["soft-fall"].speed < base.speed)

  local function refillAfterLanding(stats, stationary)
    local run = course.create(71, 1, false, stats)
    local fuelOnLanding
    for tick = 1, 350 do
      run.step({ x = 0, z = 0, jump = tick == 1, holdJump = tick <= 92 }, 1 / 120)
      if tick > 92 and run.state.grounded then
        fuelOnLanding = run.state.fuel
        break
      end
    end
    assert(fuelOnLanding)
    for tick = 1, 24 do
      local x = stationary and 0 or (tick <= 12 and 1 or -1)
      run.step({ x = x, z = 0, jump = false, holdJump = false }, 1 / 120)
    end
    local gain = run.state.fuel - fuelOnLanding
    run.world:release()
    return fuelOnLanding, gain
  end
  local landed, normalRefill = refillAfterLanding(base, true)
  local charged, _ = refillAfterLanding(cards["landing-charge"], true)
  local _, resting = refillAfterLanding(cards["rest-charge"], true)
  local _, moving = refillAfterLanding(cards["rest-charge"], false)
  assert(charged > landed + 0.11 and resting > normalRefill and moving < normalRefill)

  local function activate(stats, startTick, observation)
    local run = course.create(71, 1, false, stats)
    for tick = 1, startTick - 1 do
      run.step({ x = 0, z = 0, jump = tick == 1, holdJump = false }, 1 / 120)
    end
    for _ = 1, observation do
      run.step({ x = 0, z = 0, jump = false, holdJump = false, skill = true }, 1 / 120)
    end
    local feet, fuel = run.feet(), run.state.fuel
    if stats.skill ~= "none" then
      assert(
        not run.state.skillReady and not run.state.grounded,
        "the active skill has one airborne charge"
      )
      for _ = 1, 180 do
        run.step({ x = 0, z = 0, jump = false, holdJump = false }, 1 / 120)
      end
      assert(run.state.grounded and run.state.skillReady, "landing must restore the skill")
    end
    run.world:release()
    return feet, fuel
  end
  local dashed, dashFuel = activate(cards.dash, 24, 16)
  local braked, brakeFuel = activate(cards.brake, 72, 15)
  local dived, diveFuel = activate(cards.dive, 32, 6)
  local uncontrolled = activate(base, 72, 15)
  local regular = activate(base, 32, 6)
  assert(dashed.z > 1.4 and math.abs(dashFuel - 0.75) < 0.001)
  assert(braked.y > uncontrolled.y + 0.25 and math.abs(brakeFuel - 0.75) < 0.001)
  assert(dived.y < regular.y - 0.45 and math.abs(diveFuel - 0.85) < 0.001)
  print(
    "WINDWARD_UPGRADES_OK sixteen cards, named trade-offs, and three working once-per-landing skills"
  )
end

if not love then
  verifyUpgrades()
  verifyRide()
  local art = require("art")
  assert(art.popScale(0) < 0.15 and art.popScale(0.14) > 1.1 and art.popScale(0.55) == 1)
  assert(art.exitScale(0) == 1 and art.exitScale(0.14) < 0.6 and art.exitScale(0.28) < 0.02)

  local function clear(run, goal)
    local route = makeRoute()
    local handles = {}
    local revision, retireAt = -1, -2
    for _ = 1, goal * 310 do
      if
        run.challenge and (revision ~= run.state.layoutVersion or retireAt ~= run.state.retireAt)
      then
        verifyLayout(run)
        verifySlots(run, handles)
        revision, retireAt = run.state.layoutVersion, run.state.retireAt
      end
      local sine, cosine = bearing(run)
      local right, forward, jump, hold = steer(route, run, ignoreCapture)
      local x, z = forward * sine - right * cosine, forward * cosine + right * sine
      run.step({ x = x, z = z, jump = jump, holdJump = hold }, 1 / 120)
      run.step({ x = x, z = z, jump = false, holdJump = hold }, 1 / 120)
      if run.state.finished then
        steer(route, run, ignoreCapture)
        break
      elseif run.challenge and route.index >= goal and run.state.retireAt < 0 then
        local live = 0
        for _ in pairs(handles) do
          live = live + 1
        end
        assert(live == 10 and run.layout.decks[1].sequence > 1)
        break
      end
    end
    assert(
      (run.challenge and route.index == goal or run.state.finished) and run.state.retries == 0,
      ("level %d seed %d stopped at island %d (%s), feet %.2f %.2f %.2f, fuel %.3f, retries %d"):format(
        run.level,
        run.seed,
        route.index,
        route.phase,
        run.feet().x,
        run.feet().y,
        run.feet().z,
        run.state.fuel,
        run.state.retries
      )
    )
    return route
  end

  local samples, boosts, drops = 0, 0, 0
  local quadrants = {}
  for _, level in ipairs({ 1, 3, 8 }) do
    for index = 1, 24 do
      local seed = index == 1 and 2147483646 or index * 42101 + level
      session.restart(seed, level, false)
      local run = session.get()
      local checked = verifyLayout(run)
      assert(
        checked == verifyLayout({ level = level, layout = layouts.create(seed, level, false) })
      )
      for i = 2, #run.layout.decks do
        local from, to = run.layout.decks[i - 1].center, run.layout.decks[i].center
        quadrants[(to.x > from.x and 2 or 0) + (to.z > from.z and 1 or 0)] = true
      end
      local route = clear(run, #run.layout.decks)
      samples, boosts, drops = samples + 1, boosts + route.boosts, drops + route.drops
    end
  end
  assert(
    quadrants[0] and quadrants[1] and quadrants[2] and quadrants[3] and boosts > 0 and drops > 0
  )
  print(
    ("WINDWARD_RADIAL_OK %d wider courses, %d half-tank boosts and %d fuel-free drops"):format(
      samples,
      boosts,
      drops
    )
  )

  local strong = upgrades.defaults()
  strong.speed, strong.gravity, strong.fuelSeconds, strong.airJumps = 7.5, 15.25, 0.50, 1
  local traded = upgrades.defaults()
  traded.speed, traded.gravity, traded.fuelSeconds, traded.airJumps = 5.7, 19, 0.32, 2
  local totalBase, totalExpanded = 0, 0
  for seed = 21, 32 do
    local baseline = layouts.create(seed, 4, false).decks
    local expanded = course.create(seed, 4, false, strong, 5)
    verifyLayout(expanded)
    for index = 2, #baseline do
      totalBase = totalBase + edgeGap(baseline[index - 1], baseline[index])
      totalExpanded = totalExpanded
        + edgeGap(expanded.layout.decks[index - 1], expanded.layout.decks[index])
    end
    clear(expanded, #expanded.layout.decks)
    expanded.world:release()

    local tradedRun = course.create(seed, 4, false, traded, 2)
    verifyLayout(tradedRun)
    clear(tradedRun, #tradedRun.layout.decks)
    tradedRun.world:release()
  end
  assert(totalExpanded > totalBase * 1.18, "upgraded courses should place islands farther apart")
  print(
    "WINDWARD_PERK_REACH_OK 24 upgraded courses stay reachable with longer planned gaps and trade-offs"
  )

  local overpowered = upgrades.defaults()
  overpowered.speed, overpowered.gravity, overpowered.jumpSpeed = 11, 8, 12
  local underpowered = upgrades.defaults()
  underpowered.speed, underpowered.gravity, underpowered.fuelSeconds = 3.5, 21, 0.24
  assert(not flight.balanced(overpowered) and not flight.balanced(underpowered))
  for seed = 1, 12 do
    local stats = upgrades.defaults()
    for level = 1, 36 do
      local options = upgrades.draft(seed * 42101, level, stats)
      local chosen, extreme = nil, nil
      for _, option in ipairs(options) do
        assert(flight.balanced(option.stats), "a draft offered an unsafe stack")
        local reach = flight.range(option.stats, 1.5, "boost", option.stats.airJumps > 0)
        local rank = seed % 2 == 0 and reach or -reach
        if not extreme or rank > extreme then
          extreme, chosen = rank, option
        end
      end
      stats = assert(chosen).stats
    end
    local stacked = course.create(seed * 42101, 5, false, stats, 16)
    verifyLayout(stacked)
    clear(stacked, #stacked.layout.decks)
    stacked.world:release()
  end
  print(
    "WINDWARD_BALANCE_OK twelve 36-draft stress stacks stayed within bounds and cleared their courses"
  )

  for index = 1, 12 do
    session.restart(71 + index * 42101, 1, true)
    local run = session.get()
    clear(run, 65)
    assert(not run.state.finished and run.state.progress == 65 and #run.layout.decks == 10)
    run.respawn()
    assert(run.layout.decks[run.state.platform].sequence == 65 and run.state.grounded)
    assert(not run.state.finished and run.state.progress == 65)
  end
  print(
    "WINDWARD_ENDLESS_OK 12 seeds to island 65, ten stable collider handles, fresh landings and retry"
  )

  session.restart(20, 1, false)
  local shortcut = session.get()
  local star = shortcut.starPosition()
  local distance = math.sqrt(star.x * star.x + star.z * star.z)
  local x, z = star.x / distance, star.z / distance
  local edge = shortcut.layout.decks[1].size.x / (2 * math.max(math.abs(x), math.abs(z)))
  local jumped = false
  for _ = 1, 220 do
    local feet = shortcut.feet()
    local jump = not jumped and feet.x * x + feet.z * z >= edge - 0.55
    jumped = jumped or jump
    shortcut.step({ x = x, z = z, jump = jump, holdJump = false }, 1 / 120)
    if shortcut.state.finished then
      break
    end
  end
  assert(shortcut.state.finished and shortcut.state.platform == 1 and not shortcut.state.checkpoint)
  print("WINDWARD_SHORTCUT_OK Standard still lets Oopi jump straight to the star")

  session.restart(nil, 1, false)
  local held = false
  for _ = 1, 300 do
    local run = session.get()
    local nextHeld = fly(run, ignoreCapture)
    run.step({ x = 0, z = 0, jump = nextHeld and not held, holdJump = nextHeld }, 1 / 120)
    run.step({ x = 0, z = 0, jump = false, holdJump = nextHeld }, 1 / 120)
    held = nextHeld
  end
  assert(jetpackPhase == "verified")
  return
end

local function capture(name)
  local path = assert(os.getenv("TUA_REPLAY_OUTPUT")) .. "/" .. name .. ".png"
  love.graphics.captureScreenshot(function(data)
    local file = assert(io.open(path, "wb"))
    file:write(data:encode("png"):getString())
    file:close()
  end)
end

local route = makeRoute()
local completed = false
local advanced = false
local shuffled = false
local checkedAutoAim = false
local pickupFrame
local choiceFrame
local chosenStats
local swapFrame
local shuffleFrame
local heldHeading
local endlessRoute
local endlessHandles = {}
local exitFrame
local verifiedEndless = false
local revealFrame
local cameraOrigin
local liftCaptured = false
local skillChecked = false
local skillFrame
local skillFuel
local lastHeight

local function tap(context, key)
  context.key(key, true)
  context.key(key, false)
end

local function assertViewMovement(run, expected)
  local feet = run.feet()
  local heading = math.atan2(feet.x - cameraOrigin.x, feet.z - cameraOrigin.z)
  local delta = heading - expected
  assert(
    math.abs(math.atan2(math.sin(delta), math.cos(delta))) < 0.003,
    "W must follow the camera heading"
  )
end

local function beforeFrame(context)
  local run = session.get()
  local sine, cosine = bearing(run)
  local expected = math.atan2(sine, cosine)
  if context.frame == 1 then
    capture("start")
  elseif context.frame == 2 then
    tap(context, "c")
    local challenge = session.get()
    assert(challenge.challenge and challenge.seed == run.seed and challenge.level == run.level)
    verifySlots(challenge, {})
    capture("challenge-start")
  elseif context.frame == 4 then
    tap(context, "e")
  elseif context.frame == 64 then
    assert(run.feet().x == run.layout.start.x and run.feet().z == run.layout.start.z)
    capture("orbit-right")
    cameraOrigin = run.feet()
    context.key("w", true)
  elseif context.frame == 70 then
    context.key("w", false)
    assertViewMovement(run, expected - math.pi / 8)
    tap(context, "q")
  elseif context.frame == 130 then
    cameraOrigin = run.feet()
    context.key("w", true)
  elseif context.frame == 136 then
    context.key("w", false)
    assertViewMovement(run, expected)
    tap(context, "c")
    verifySlots(session.get(), {})
    assert(not session.get().challenge)
    print("WINDWARD_ORBIT_OK Q and E rotate the live movement frame by 22.5 degrees")
  end
  if context.frame <= 136 then
    return
  end
  if completed then
    if run.level == 1 and context.frame == pickupFrame + 2 then
      tap(context, "1")
      assert(session.get() == run, "cards cannot be selected during their entrance")
    elseif run.level == 1 and context.frame == pickupFrame + 15 then
      capture("upgrade-morph")
    elseif run.level == 1 and context.frame == pickupFrame + 48 then
      local options = session.options()
      local choice = 1
      for index, card in ipairs(options) do
        if card.kind ~= "jump" then
          choice = index
          break
        end
      end
      for index, card in ipairs(options) do
        if card.stats.skill ~= "none" then
          choice = index
          break
        end
      end
      chosenStats = options[choice].stats
      local width, height = love.graphics.getDimensions()
      local box = require("draft_view").bounds(width, height, #options, choice)
      capture("upgrade-cards")
      context.pointer(box.x + box.width / 2, box.y + box.height / 2, true)
      context.pointer(box.x + box.width / 2, box.y + box.height / 2, false)
      choiceFrame = context.frame
      tap(context, tostring(choice % #options + 1))
    elseif run.level == 1 and choiceFrame and context.frame == choiceFrame + 8 then
      capture("transition-out")
      tap(context, "n")
      assert(session.get() == run, "level change owns the controls during the fade")
    elseif not advanced and run.level == 2 then
      assert(#run.layout.decks == 6 and run.state.platform == 1)
      assert(not run.challenge)
      assertStats(run.stats, chosenStats)
      assert(run.perks == 1)
      print(
        "WINDWARD_DRAFT_OK star morphs into cards and exactly one click upgrades the next level"
      )
      verifySlots(run, {})
      assert(
        run.state.seconds == 0
          and run.feet().x == run.layout.start.x
          and run.feet().z == run.layout.start.z
      )
      swapFrame = context.frame
      advanced = true
      context.key("w", true)
    elseif advanced and context.frame == swapFrame + 12 then
      assert(
        run.state.seconds == 0
          and run.feet().x == run.layout.start.x
          and run.feet().z == run.layout.start.z
      )
      context.key("w", false)
      capture("transition-in")
    elseif advanced and context.frame == swapFrame + 35 then
      assert(run.level == 2 and run.state.grounded and run.state.groundLayer == "start")
      capture("level-two")
      print("WINDWARD_LEVEL_OK the fade swaps worlds once and places Oopi on the new start island")
    elseif advanced and context.frame > swapFrame + 35 and jetpackPhase ~= "verified" then
      context.key("space", fly(run, capture))
    elseif advanced and jetpackPhase == "verified" and not skillChecked then
      local current = run.feet().y
      if chosenStats.skill == "none" then
        skillChecked = true
      elseif skillFrame then
        assert(
          not run.state.skillReady and run.state.fuel < skillFuel,
          "F must spend the active skill charge and fuel"
        )
        capture("flight-skill")
        skillChecked = true
        print("WINDWARD_NATIVE_SKILL_OK selected card grants a working F ability")
      elseif
        not run.state.grounded
        and (chosenStats.skill ~= "brake" or lastHeight and current < lastHeight - 0.05)
      then
        skillFuel = run.state.fuel
        tap(context, "f")
        skillFrame = context.frame
      end
      lastHeight = current
    elseif advanced and jetpackPhase == "verified" and not shuffled then
      -- E turns the view right, which lowers the camera's yaw by an orbit step.
      heldHeading = expected - math.pi / 8
      tap(context, "tab")
      tap(context, "e")
      tap(context, "n")
      local nextRun = session.get()
      assert(nextRun.level == 2 and nextRun.seed ~= run.seed and #nextRun.layout.decks == 6)
      assert(nextRun.state.platform == 1 and nextRun.state.fuel == 1)
      assert(not nextRun.challenge)
      assertStats(nextRun.stats, chosenStats)
      verifySlots(nextRun, {})
      shuffleFrame = context.frame
      shuffled = true
    elseif shuffled and context.frame == shuffleFrame + 45 then
      cameraOrigin = run.feet()
      capture("auto-aim-off")
      context.key("w", true)
    elseif shuffled and context.frame == shuffleFrame + 51 then
      context.key("w", false)
      assertViewMovement(run, heldHeading)
      assert(math.abs(math.sin(expected - heldHeading)) > 0.1)
      tap(context, "tab")
    elseif shuffled and context.frame == shuffleFrame + 111 then
      cameraOrigin = run.feet()
      context.key("w", true)
    elseif shuffled and context.frame == shuffleFrame + 117 then
      context.key("w", false)
      assertViewMovement(run, expected)
      checkedAutoAim = true
      print(
        "WINDWARD_AUTO_AIM_OK manual aim stays fixed across new islands and Tab re-enables auto aim"
      )
      tap(context, "c")
      endlessRoute = makeRoute()
    end
    if not endlessRoute or not run.challenge or verifiedEndless then
      return
    end
    verifySlots(run, endlessHandles)
    assertStats(run.stats, upgrades.defaults())
    if run.state.retireAt >= 0 and not exitFrame then
      exitFrame = context.frame
    elseif exitFrame and context.frame == exitFrame + 11 then
      capture("island-pop-out")
    end
    if run.state.progress == 13 and run.state.retireAt < 0 then
      local count = 0
      for _ in pairs(endlessHandles) do
        count = count + 1
      end
      assert(#run.layout.decks == 10 and count == 10 and run.layout.decks[1].sequence > 1)
      assert(run.state.retries == 0 and not run.state.finished)
      capture("endless-island-13")
      verifiedEndless = true
      print("WINDWARD_NATIVE_ENDLESS_OK reached island thirteen while recycling ten boxes")
    end
  end
  local activeRoute = run.challenge and endlessRoute or route
  if not liftCaptured and (run.state.liftProgress[run.state.groundLayer] or 0) > 0.50 then
    capture("riding-a-lift")
    liftCaptured = true
  end
  if run.challenge and run.state.progress > activeRoute.index and run.state.progress == 2 then
    revealFrame = context.frame
    capture("spring-start")
  elseif revealFrame and context.frame == revealFrame + 9 then
    capture("spring-overshoot")
  end
  local right, forward, jump, hold = 0, 0, false, false
  if not verifiedEndless then
    right, forward, jump, hold = steer(activeRoute, run, capture)
  end
  context.key("d", right > 0)
  context.key("a", right < 0)
  context.key("w", forward > 0)
  context.key("s", forward < 0)
  if jump and not hold then
    context.key("space", true)
    context.key("space", false)
  else
    context.key("space", hold)
  end
  if not completed and run.state.finished then
    assert(route.boosts > 0 and route.drops > 0 and run.state.retries == 0)
    pickupFrame = context.frame
    completed = true
  end
end

local function verify()
  assert(
    completed
      and advanced
      and shuffled
      and checkedAutoAim
      and verifiedEndless
      and liftCaptured
      and skillChecked,
    ("desktop replay stopped at island %d (%s)"):format(route.index, route.phase)
  )
  assert(jetpackPhase == "verified")
end

return { beforeFrame = beforeFrame, verify = verify }
