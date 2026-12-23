-- Replay the island lens controls: cycle the pixel view, toggle tilt-shift
-- and depth of field, refocus with a click and orbit with a drag.
local function verify()
  local island = require("island")
  local lens = require("lens")
  assert(island.height(0, 0) > 2, "the hill rises in the middle")
  assert(island.height(20, 20) < 0, "the corners are under water")
  local settings = lens.defaults()
  local seen = {}
  for _ = 1, 4 do
    seen[lens.pixelHeight(settings)] = true
    lens.cyclePixels(settings)
  end
  assert(
    seen[180] and seen[240] and seen[360] and seen[0],
    "the pixel view cycles through every height"
  )
  assert(lens.pixelHeight(settings) == 240, "four presses return to the start")

  local Scene3D = require("tuascene3d")
  local camera = Scene3D.camera({ projection = "perspective", fovY = 0.6 })
  camera:setViewport(0, 0, 1280, 720)
  camera:lookAt({ x = 0, y = 10, z = 30 }, { x = 0, y = 0, z = 0 })
  local focus = camera:project({ x = 0, y = 0, z = 0 }).depth
  lens.apply(camera, settings, focus)
  assert(camera.lensHeight == 240 and camera.tiltShift, "the default lens is a tilted pixel view")
  assert(camera.depthOfField == nil, "depth of field starts off")
  settings.depthOfField = true
  settings.tiltShift = false
  lens.cyclePixels(settings)
  lens.cyclePixels(settings)
  lens.apply(camera, settings, focus)
  assert(camera.depthOfField.focus == focus, "depth of field focuses at the given distance")
  assert(camera.lensHeight == nil and camera.tiltShift == nil, "the full view has no tilt-shift")
end

local function press(context, key)
  context.key(key, true)
  context.key(key, false)
end

local function beforeFrame(context)
  local frame = context.frame
  if frame == 40 then
    press(context, "f")
  elseif frame == 80 then
    press(context, "p")
  elseif frame == 120 then
    press(context, "t")
  elseif frame == 160 then
    context.pointer(640, 300, true)
  elseif frame == 161 then
    context.pointer(640, 300, false)
  elseif frame == 200 then
    context.pointer(400, 360, true)
  elseif frame >= 201 and frame <= 230 then
    context.pointer(400 + (frame - 200) * 6, 360, true)
  elseif frame == 231 then
    context.pointer(580, 360, false)
  elseif frame == 260 then
    press(context, "p")
    press(context, "p")
  end
end

return { verify = verify, beforeFrame = beforeFrame }
