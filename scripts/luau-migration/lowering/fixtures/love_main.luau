local compound = require("compound")
local drew = false

function love.load()
  assert(compound.bonus == 3)
  assert(compound.particles[1].age == 0.5)
  local stats = compound.tick(2)
  assert(stats.score == 5)
  local flight = require("flight")
  assert(package.loaded.upgrades == nil)
  local upgrades = require("upgrades")
  assert(flight == require("flight"))
  local defaults = upgrades.defaults()
  assert(flight.balanced(defaults))
  assert(#upgrades.draft(71, 1, defaults) == 3)
  love.window.setMode(320, 180)
end

function love.update(dt: number)
  if drew then
    print("LOVE lowered fixture passed: " .. jit.version)
    love.event.quit(0)
  end
end

function love.draw()
  love.graphics.rectangle("fill", compound.stats.score, 10, 32, 32)
  drew = true
end
