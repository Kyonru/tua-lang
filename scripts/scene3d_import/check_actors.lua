-- Exercise the two-zombie example's real update, draw and input callbacks.
local function noop() end
local contacts
local uploads, disposals = 0, 0
local function release()
  disposals = disposals + 1
end
love = {
  graphics = {
    newMesh = function()
      uploads = uploads + 1
      return { setVertexMap = noop, setTexture = noop, release = release }
    end,
    newImage = function()
      return {
        typeOf = function()
          return true
        end,
        setWrap = noop,
        setFilter = noop,
        release = release,
      }
    end,
    getDimensions = function()
      return 800, 600
    end,
    print = function(label)
      contacts = tonumber(label:match("^Attack contacts: (%d+)$")) or contacts
    end,
  },
}
local scene = require("tuascene3d")
local submitted
scene.world = function()
  return {
    addPlane = noop,
    release = noop,
    draw = function(_, _, _, submit)
      submitted = {}
      submit({
        _modelMesh = function(_, mesh, pose, _, geometry)
          submitted[#submitted + 1] = { mesh = mesh, pose = pose, rows = geometry.rows }
        end,
      })
    end,
  }
end
require("main")
local function capture()
  love.draw()
  assert(#submitted == 2 and uploads == 1 and submitted[1].mesh == submitted[2].mesh)
  return submitted
end
local function close(actual, expected)
  assert(math.abs(actual - expected) < 0.00001)
end
local rest = capture()
assert(contacts == 0)
love.keypressed("p")
love.update(0.5)
local paused = capture()
assert(rest[2].rows == paused[2].rows and rest[1].rows ~= paused[1].rows)
love.keypressed("space")
love.update(0.5)
local attack = capture()
assert(contacts == 1)
local hands, feet = 0, 0
for i, row in ipairs(rest[2].rows) do
  local x, y, z = row[1], row[2], row[3]
  if attack[2].rows[i][1] > x + 0.3 then
    close(attack[2].rows[i][1], x + 0.4)
    close(attack[2].rows[i][2], y + 0.1)
    close(attack[2].rows[i][3], z - 0.2)
    hands = hands + 1
  end
  if paused[1].rows[i][2] > y + 0.15 then
    close(paused[1].rows[i][2], y + 0.2)
    feet = feet + 1
  end
  close(attack[1].rows[i][2], y)
end
assert(hands == 8 and feet == 8)
love.update(1)
local completed = capture()
love.update(0.25)
assert(capture()[2].rows == completed[2].rows)
assert(contacts == 1)
love.quit()
assert(disposals == 2)
print(
  "Packaged walkers and attackers share one mesh and preserve independent hand and foot motion."
)
