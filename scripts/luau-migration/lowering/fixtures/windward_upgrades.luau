local flight = require("flight")

export type FlightStats = {
  speed: number,
  gravity: number,
  fuelSeconds: number,
  airJumps: number,
  jumpSpeed: number,
  rechargeSeconds: number,
  boostDelay: number,
  boostThrust: number,
  edgeGrace: number,
  jumpBuffer: number,
  fallSpeed: number,
  restCharge: boolean,
  landingRefund: number,
  skill: "none" | "dash" | "brake" | "dive",
}

export type UpgradeCard = {
  kind: string,
  title: string,
  benefit: string,
  cost: string,
  stats: FlightStats,
}

local HALF_DISPLAY_UNIT = 0.005

local function defaults(): FlightStats
  return {
    speed = 6.3,
    gravity = 17,
    fuelSeconds = 0.40,
    airJumps = 0,
    jumpSpeed = 6.5,
    rechargeSeconds = 2,
    boostDelay = 0.18,
    boostThrust = 32,
    edgeGrace = 0.08,
    jumpBuffer = 0.12,
    fallSpeed = 32,
    restCharge = false,
    landingRefund = 0,
    skill = "none",
  }
end

local function copy(stats: FlightStats): FlightStats
  return {
    speed = stats.speed,
    gravity = stats.gravity,
    fuelSeconds = stats.fuelSeconds,
    airJumps = stats.airJumps,
    jumpSpeed = stats.jumpSpeed,
    rechargeSeconds = stats.rechargeSeconds,
    boostDelay = stats.boostDelay,
    boostThrust = stats.boostThrust,
    edgeGrace = stats.edgeGrace,
    jumpBuffer = stats.jumpBuffer,
    fallSpeed = stats.fallSpeed,
    restCharge = stats.restCharge,
    landingRefund = stats.landingRefund,
    skill = stats.skill,
  }
end

local function draft(seed: number, level: number, stats: FlightStats): { UpgradeCard }
  local random = (seed + level * 7919) % 2147483646 + 1
  local function roll(count: number): number
    random = random * 48271 % 2147483647
    return math.floor(random / 2147483647 * count) + 1
  end

  local pool: { UpgradeCard } = {}
  local function add(
    kind: string,
    title: string,
    benefit: string,
    cost: string,
    changed: FlightStats
  )
    if not flight.balanced(changed) then
      return
    end
    table.insert(pool, {
      kind = kind,
      title = title,
      benefit = benefit,
      cost = cost,
      stats = changed,
    })
  end

  if stats.fuelSeconds < 0.68 - HALF_DISPLAY_UNIT then
    local next = copy(stats)
    next.fuelSeconds = math.min(0.68, next.fuelSeconds + 0.10)
    add(
      "fuel",
      "More fuel",
      string.format("+%.2f s of thrust", next.fuelSeconds - stats.fuelSeconds),
      "",
      next
    )
  end
  if stats.speed < 8.0 - HALF_DISPLAY_UNIT then
    local next = copy(stats)
    next.speed = math.min(8.0, next.speed + 0.60)
    add(
      "speed",
      "Faster movement",
      string.format("+%.2f units/s run speed", next.speed - stats.speed),
      "",
      next
    )
  end
  if stats.gravity > 12.5 + HALF_DISPLAY_UNIT then
    local next = copy(stats)
    next.gravity = math.max(12.5, next.gravity - 1.75)
    add(
      "gravity",
      "Less gravity",
      string.format("%.2f less gravity", stats.gravity - next.gravity),
      "",
      next
    )
  end

  if stats.airJumps == 0 then
    local drawbacks: { string } = {}
    if stats.fuelSeconds > 0.24 + HALF_DISPLAY_UNIT then
      table.insert(drawbacks, "fuel")
    end
    if stats.gravity < 21 - HALF_DISPLAY_UNIT then
      table.insert(drawbacks, "gravity")
    end
    if stats.speed > 5.1 + HALF_DISPLAY_UNIT then
      table.insert(drawbacks, "speed")
    end
    if #drawbacks > 0 then
      local next = copy(stats)
      local drawback = drawbacks[roll(#drawbacks)]
      local cost = ""
      if drawback == "fuel" then
        next.fuelSeconds = math.max(0.24, next.fuelSeconds - 0.08)
        cost = string.format("−%.2f s of thrust", stats.fuelSeconds - next.fuelSeconds)
      elseif drawback == "gravity" then
        next.gravity = math.min(21, next.gravity + 2)
        cost = string.format("+%.2f gravity", next.gravity - stats.gravity)
      else
        next.speed = math.max(5.1, next.speed - 0.60)
        cost = string.format("−%.2f units/s run speed", stats.speed - next.speed)
      end
      next.airJumps = next.airJumps + 1
      add("jump", "Extra jump", "+1 jump in midair", cost, next)
    end
  end

  if stats.jumpSpeed <= 8.35 and stats.gravity <= 20.35 then
    local next = copy(stats)
    next.jumpSpeed = next.jumpSpeed + 0.65
    next.gravity = next.gravity + 0.65
    add("high-jump", "Higher jump", "+0.65 takeoff speed", "+0.65 gravity", next)
  end
  if stats.rechargeSeconds >= 1.38 and stats.fuelSeconds >= 0.28 then
    local next = copy(stats)
    next.rechargeSeconds = next.rechargeSeconds - 0.28
    next.fuelSeconds = next.fuelSeconds - 0.04
    add("recharge", "Quick recharge", "0.28 s faster refill", "−0.04 s of thrust", next)
  end
  if stats.boostDelay >= 0.105 and stats.rechargeSeconds <= 3.02 then
    local next = copy(stats)
    next.boostDelay = next.boostDelay - 0.035
    next.rechargeSeconds = next.rechargeSeconds + 0.18
    add("ignition", "Quick ignition", "35 ms earlier boost", "+0.18 s refill time", next)
  end
  if stats.boostThrust <= 40 and stats.fuelSeconds >= 0.27 then
    local next = copy(stats)
    next.boostThrust = next.boostThrust + 4
    next.fuelSeconds = next.fuelSeconds - 0.03
    add("thrust", "Stronger thrust", "+4 boost acceleration", "−0.03 s of thrust", next)
  end
  if stats.edgeGrace <= 0.20 and stats.boostDelay <= 0.195 then
    local next = copy(stats)
    next.edgeGrace = next.edgeGrace + 0.04
    next.boostDelay = next.boostDelay + 0.025
    add("grace", "Edge grace", "40 ms more time to jump after an edge", "25 ms later boost", next)
  end
  if stats.jumpBuffer <= 0.24 and stats.rechargeSeconds <= 3.02 then
    local next = copy(stats)
    next.jumpBuffer = next.jumpBuffer + 0.06
    next.rechargeSeconds = next.rechargeSeconds + 0.18
    add("buffer", "Landing buffer", "Queue a jump 60 ms earlier", "+0.18 s refill time", next)
  end

  if stats.fallSpeed > 8 and stats.speed >= 5.4 then
    local next = copy(stats)
    next.fallSpeed = 8
    next.speed = next.speed - 0.30
    add("soft-fall", "Soft landing", "Cap fall speed at 8", "−0.30 units/s run speed", next)
  end
  if not stats.restCharge then
    local next = copy(stats)
    next.restCharge = true
    add(
      "rest-charge",
      "Rest charge",
      "38% faster refill while still",
      "18% slower refill while moving",
      next
    )
  end
  if stats.landingRefund == 0 and stats.rechargeSeconds <= 2.94 then
    local next = copy(stats)
    next.landingRefund = 0.12
    next.rechargeSeconds = next.rechargeSeconds + 0.26
    add(
      "landing-charge",
      "Landing charge",
      "Restore 12% fuel on landing",
      "+0.26 s refill time",
      next
    )
  end
  local replace = stats.skill ~= "none" and " · Replaces F skill" or ""
  if stats.skill ~= "dash" then
    local next = copy(stats)
    next.skill = "dash"
    add("dash", "Air dash", "F · Short burst forward in midair", "0.10 s of fuel" .. replace, next)
  end
  if stats.skill ~= "brake" then
    local next = copy(stats)
    next.skill = "brake"
    add("brake", "Air brake", "F · Slow your descent briefly", "0.10 s of fuel" .. replace, next)
  end
  if stats.skill ~= "dive" then
    local next = copy(stats)
    next.skill = "dive"
    add("dive", "Dive", "F · Drop quickly toward a landing", "0.06 s of fuel" .. replace, next)
  end

  if #pool == 0 then
    add("continue", "Continue", "Flight stats are maxed out", "", copy(stats))
  end

  local cards: { UpgradeCard } = {}
  for _ = 1, math.min(3, #pool) do
    local card = assert(table.remove(pool, roll(#pool)))
    table.insert(cards, card)
  end
  return cards
end

return { defaults = defaults, draft = draft }
