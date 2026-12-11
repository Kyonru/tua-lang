--!strict
local bridge = require("./bridge")
local game = bridge.nested.game
local menu = bridge.nested.menu

local function makeEnemy()
  return {
    hp = 4,
    damage = function(self: { hp: number }, amount: number): boolean
      self.hp -= amount
      return self.hp <= 0
    end,
  }
end
local enemy = makeEnemy()
local dead = enemy:damage(4)
game:emit("changed", dead, 4)
menu:emit("changed", "pause")
return dead
