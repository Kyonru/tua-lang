-- Run from the extracted scene3d-animation package.
local function noop() end
local uploaded, released = 0, 0
local function release()
  released = released + 1
end
love = {
  graphics = {
    newImage = function()
      return {
        typeOf = function(_, kind)
          return kind == "Image"
        end,
        setFilter = noop,
        setWrap = noop,
        setMipmapFilter = noop,
        release = release,
      }
    end,
    newMesh = function()
      uploaded = uploaded + 1
      return { setVertexMap = noop, setTexture = noop, release = release }
    end,
  },
}
local model = require("generated.rig.model").load()
local a, b = model:instance(), model:instance()
local function capture(instance)
  local items = {}
  instance:draw({
    _modelMesh = function(_, mesh, pose, node, geometry)
      items[#items + 1] = { mesh = mesh, pose = pose, node = node, geometry = geometry }
    end,
  }, { position = { x = 2, y = 0, z = 0 } })
  return items
end
local function close(actual, expected)
  assert(math.abs(actual - expected) < 0.00001, tostring(actual) .. " differs from " .. expected)
end
local names = model:clipNames()
assert(#names == 2 and model:clipDuration("open") == 1 and model:clipDuration("reach") == 1)
assert(model:clipDuration("missing") == nil)
names[1] = "changed"
assert(model:clipNames()[1] ~= "changed")
assert(a:playbackState() == "idle")
local rest = capture(a)
a:play("open", false)
b:play("reach")
a:update(0.5)
b:update(0.5)
local first, second = capture(a), capture(b)
assert(uploaded == 2 and first[1].mesh == second[1].mesh and first[2].mesh == second[2].mesh)
close(first[1].node[7], 0.15 * math.sqrt(0.5))
close(second[1].node[7], 0)
close(first[1].node[14], 1)
for i, row in ipairs(rest[2].geometry.rows) do
  close(first[2].geometry.rows[i][1], row[1])
  close(second[2].geometry.rows[i][1], row[1] + 0.375)
  close(second[2].geometry.rows[i][2], row[2])
end
b:pause()
assert(b:playbackState() == "paused" and a:playbackState() == "playing")
b:update(1)
assert(capture(b)[2].geometry == second[2].geometry)
b:resume()
b:update(0.75)
close(b.time, 0.25)
a:update(3)
close(a.time, 1)
assert(a:playbackState() == "finished" and b:playbackState() == "playing")
a:seek(0.5)
assert(a:playbackState() == "paused")
b:seek(0)
close(capture(b)[2].geometry.rows[1][1], rest[2].geometry.rows[1][1])
local base = rest[2].geometry.rows[1][1]
b:transitionTo("reach", 1)
b:update(0.5)
close(capture(b)[2].geometry.rows[1][1], base + 0.1875)
b:pause()
b:update(0.3)
close(capture(b)[2].geometry.rows[1][1], base + 0.1875)
b:transitionTo("open", 2, false)
close(capture(b)[2].geometry.rows[1][1], base + 0.1875)
b:update(1)
assert(b:playbackState() == "playing")
close(capture(b)[2].geometry.rows[1][1], base + 0.09375)
b:update(1)
close(capture(b)[2].geometry.rows[1][1], base)
assert(b:playbackState() == "finished")
a:play("reach")
a:update(0.5)
assert(a:markerCrossings("reach", 0.5) == 1 and a:markerCrossings("open", 0.5) == 0)
a:update(2.5)
assert(a:markerCrossings("reach", 0.5) == 2 and a:markerCrossings("reach", 1) == 3)
a:pause()
a:update(1)
assert(a:markerCrossings("reach", 1) == 0)
a:seek(1)
a:resume()
a:update(0.25)
assert(a:markerCrossings("reach", 1) == 0 and a:markerCrossings("reach", 0.25) == 1)
a:transitionTo("open", 0.5, false)
assert(a:markerCrossings("reach", 0.25) == 0)
a:update(3)
assert(a:markerCrossings("open", 1) == 1)
a:update(1)
assert(a:markerCrossings("open", 1) == 0)
assert(not pcall(a.markerCrossings, a, "open", 0))
model:release()
model:release()
assert(released == 3 and not pcall(capture, b))
assert(not pcall(b.playbackState, b) and not pcall(model.clipNames, model))
print("Shared meshes, hinge rotation, weighted hand, independent clips and disposal passed.")
