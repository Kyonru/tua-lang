-- Replay the island controls: walk, turn and tilt the camera, cycle the
-- pixel view, toggle tilt-shift and depth of field, change how much stays in
-- focus, refocus with a click, orbit with a drag, change the lighting, hide
-- the HUD and move the sun. verify() also
-- walks a hiker in a fresh island and counts shadow passes per profile.
local function verifyLens()
  local lens = require("lens")
  local settings = lens.defaults()
  local seen = {}
  for _ = 1, 6 do
    seen[lens.pixelHeight(settings, 720)] = true
    lens.cyclePixels(settings)
  end
  for _, height in ipairs({ 90, 120, 180, 240, 360, 0 }) do
    assert(seen[height], ("the pixel view cycles through %d lines"):format(height))
  end
  assert(lens.pixelHeight(settings, 720) == 240, "six presses return to the start")
  assert(lens.pixelHeight(settings, 480) == 160, "a 480-pixel window keeps square blocks")

  local Scene3D = require("tuascene3d")
  local camera = Scene3D.camera({ projection = "perspective", fovY = 0.6 })
  camera:setViewport(0, 0, 1280, 720)
  camera:lookAt({ x = 0, y = 10, z = 30 }, { x = 0, y = 0, z = 0 })
  local focus = camera:project({ x = 0, y = 0, z = 0 }).depth
  lens.apply(camera, settings, focus, 720)
  assert(camera.lensHeight == 240 and camera.tiltShift, "the default lens is a tilted pixel view")
  assert(camera.depthOfField == nil, "depth of field starts off")
  assert(lens.focusRangeName(settings) == "Medium" and camera.tiltShift.width == 0.3)

  -- The focus range stops at either end and scales the band and the depth
  -- range together.
  for _ = 1, 3 do
    lens.changeFocusRange(settings, -1)
  end
  settings.depthOfField = true
  lens.apply(camera, settings, focus, 720)
  assert(lens.focusRangeName(settings) == "Narrowest", "the focus range stops at its narrowest")
  local narrowBand, narrowDepth = camera.tiltShift.width, camera.depthOfField.range
  for _ = 1, 6 do
    lens.changeFocusRange(settings, 1)
  end
  lens.apply(camera, settings, focus, 720)
  assert(lens.focusRangeName(settings) == "Widest", "the focus range stops at its widest")
  assert(
    camera.tiltShift.width > narrowBand * 5 and camera.depthOfField.range > narrowDepth * 5,
    "a wider range keeps more of the view sharp"
  )
  assert(camera.tiltShift.width <= 0.9, "the sharp band leaves some blur")
  settings.tiltShift = false
  lens.cyclePixels(settings)
  lens.cyclePixels(settings)
  lens.apply(camera, settings, focus, 720)
  assert(camera.depthOfField.focus == focus, "depth of field focuses at the given distance")
  assert(camera.lensHeight == nil and camera.tiltShift == nil, "the full view has no tilt-shift")
end

local function walkFor(Hiker, hiker, dx, dz, seconds, check)
  for _ = 1, math.floor(seconds * 60) do
    Hiker.walk(hiker, dx, dz, 1 / 60)
    if check then
      check(hiker.feet)
    end
  end
end

local function verifyHiker()
  local island = require("island").create()
  local Hiker = require("hiker")
  local function onLand(feet)
    assert(feet.y >= Hiker.SHORE, ("the hiker stays out of the sea: %f"):format(feet.y))
  end

  -- South from the start reaches the beach and stops at the water.
  local hiker =
    Hiker.create(island.world, island.hikerAsset, island.blobAsset, island.start, island.startYaw)
  local start = hiker.feet
  walkFor(Hiker, hiker, 0, 1, 8, onLand)
  assert(hiker.feet.z > start.z + 2, "the hiker walks down to the beach")
  local beach = hiker.feet
  walkFor(Hiker, hiker, 0, 1, 1, onLand)
  assert(math.abs(hiker.feet.z - beach.z) < 0.05, "the shoreline stops the hiker")
  assert(math.abs(hiker.yaw) < 0.05, "the hiker turns to face the walk")

  -- Toward the cabin, the hiker stops outside its walls.
  island.world:remove(hiker.body)
  island.world:remove(hiker.model)
  hiker =
    Hiker.create(island.world, island.hikerAsset, island.blobAsset, island.start, island.startYaw)
  local cx, cz = island.cabin.x - hiker.feet.x, island.cabin.z - hiker.feet.z
  local length = math.sqrt(cx * cx + cz * cz)
  walkFor(Hiker, hiker, cx / length, cz / length, 6, onLand)
  local left = math.sqrt((hiker.feet.x - island.cabin.x) ^ 2 + (hiker.feet.z - island.cabin.z) ^ 2)
  assert(left > 1.3, ("the cabin blocks the hiker: %f"):format(left))
  assert(left < length - 3, "the hiker walks toward the cabin")

  -- From the end of the trail, the hiker steps onto the dock and stops at
  -- its far end.
  island.world:remove(hiker.body)
  island.world:remove(hiker.model)
  local trailEnd = { x = 9.3, y = island.height(9.3, 5.7) + 0.2, z = 5.7 }
  hiker = Hiker.create(island.world, island.hikerAsset, island.blobAsset, trailEnd, 0)
  local ux, uz = math.cos(0.55), math.sin(0.55)
  walkFor(Hiker, hiker, ux, uz, 1.5, onLand)
  local along = hiker.feet.x * ux + hiker.feet.z * uz
  assert(
    along > 11.5 and hiker.feet.y > 0.3,
    ("the hiker is on the dock: %f %f"):format(along, hiker.feet.y)
  )
  walkFor(Hiker, hiker, ux, uz, 3, onLand)
  along = hiker.feet.x * ux + hiker.feet.z * uz
  assert(
    along > 15.5 and along < 16.2 and hiker.feet.y > 0.35,
    ("the hiker stops at the end of the dock: %f"):format(along)
  )

  island.water:release()
  island.world:release()
end

-- Walk the hiker for half a second under each profile and count the
-- shadow passes the world draws.
local function verifyProfiles()
  local island = require("island").create()
  local Hiker = require("hiker")
  local Lighting = require("lighting")
  local Scene3D = require("tuascene3d")
  local hiker =
    Hiker.create(island.world, island.hikerAsset, island.blobAsset, island.start, island.startYaw)
  local camera = Scene3D.camera({ projection = "perspective", fovY = 0.6 })
  camera:setViewport(0, 0, 320, 180)
  camera:lookAt({ x = 0, y = 20, z = 25 }, { x = 0, y = 0, z = 0 })
  local canvas = love.graphics.newCanvas(320, 180)
  local sun = island.world.sun
  local function passesWhileWalking(direction)
    island.world:draw(camera, "solid", nil, canvas)
    local before = sun.shadowUpdates
    for _ = 1, 30 do
      Hiker.walk(hiker, direction, 0, 1 / 60)
      island.world:draw(camera, "solid", nil, canvas)
    end
    return sun.shadowUpdates - before
  end

  assert(Lighting.defaults(720).profile == 1, "a desktop window starts with dynamic shadows")
  assert(Lighting.defaults(480).profile == 3, "a 480-pixel screen starts with the handheld profile")
  local settings = Lighting.defaults(720)
  local expected = {
    Dynamic = 30,
    Static = 0,
    Handheld = 0,
    ["No shadows"] = 0,
  }
  for index, profile in ipairs(Lighting.PROFILES) do
    Lighting.choose(settings, index)
    Lighting.apply(island.world, hiker, settings)
    local count = passesWhileWalking(index % 2 == 0 and 1 or -1)
    assert(
      count == expected[profile.name],
      ("%s draws %d shadow passes in 30 walking frames"):format(profile.name, count)
    )
    local current = sun:getShadows()
    assert(current.enabled == profile.shadows.enabled and current.filter == profile.shadows.filter)
    assert(current.resolution == profile.shadows.resolution)
    assert(
      (hiker.blob == nil) == profile.hikerCasts,
      "the disc shows when the hiker casts no shadow"
    )
  end
  assert(sun.map == nil, "turning shadows off frees the map")

  -- The disc follows the feet.
  local blob = assert(hiker.blob)
  assert(math.abs(blob.pose.position.x - hiker.feet.x) < 1e-6)
  assert(math.abs(blob.pose.position.z - hiker.feet.z) < 1e-6)

  -- Single settings mark the profile as edited.
  Lighting.choose(settings, 2)
  Lighting.cycleResolution(settings)
  assert(settings.shadows.resolution == 512 and Lighting.name(settings) == "Custom")
  Lighting.toggleFilter(settings)
  Lighting.toggleHikerShadow(settings)
  Lighting.apply(island.world, hiker, settings)
  island.world:draw(camera, "solid", nil, canvas)
  assert(sun:getShadows().filter == "hard" and hiker.blob == nil)
  Lighting.nextProfile(settings)
  assert(Lighting.name(settings) == "Handheld")

  canvas:release()
  island.water:release()
  island.world:release()
end

local function verifySun()
  local Sunlight = require("sunlight")
  local sun = Sunlight.defaults()
  Sunlight.move(sun, 0, 10)
  assert(sun.elevation == Sunlight.HIGHEST, "the sun stops below the zenith")
  Sunlight.move(sun, 0, -10)
  assert(sun.elevation == Sunlight.LOWEST, "the sun stays above the horizon")
  Sunlight.move(sun, -7, 0)
  assert(sun.azimuth >= 0 and sun.azimuth < 2 * math.pi, "the sun circles the island")
end

local function verify()
  local island = require("island")
  assert(island.height(0, 0) > 2, "the hill rises in the middle")
  assert(island.height(20, 20) < 0, "the corners are under water")
  verifyLens()
  verifySun()
  verifyHiker()
  verifyProfiles()
end

-- Input polls once per update, so each tap holds its key for one frame,
-- and repeated taps leave a frame between them.
local TAPS = {
  -- Static profile while walking, then each lighting setting in turn.
  [40] = "l",
  [80] = "2",
  [95] = "3",
  [110] = "4",
  [120] = "1",
  [130] = "f",
  [140] = "p",
  [142] = "[",
  [144] = "]",
  [150] = "t",
  [240] = "1",
  [245] = "l",
  [250] = "h",
  [285] = "p",
  [287] = "p",
  [290] = "tab",
}

local function beforeFrame(context)
  local frame = context.frame
  if TAPS[frame - 1] then
    context.key(TAPS[frame - 1], false)
  end
  if TAPS[frame] then
    context.key(TAPS[frame], true)
  end
  if frame == 20 then
    context.key("up", true)
  elseif frame == 70 then
    context.key("up", false)
    context.key("q", true)
  elseif frame == 100 then
    context.key("q", false)
    context.key("left", true)
  elseif frame == 130 then
    context.key("left", false)
  elseif frame == 132 then
    -- Q and E together with the arrows tilt and orbit instead of walking.
    context.key("q", true)
    context.key("e", true)
    context.key("up", true)
    context.key("right", true)
  elseif frame == 138 then
    context.key("up", false)
    context.key("right", false)
    context.key("down", true)
  elseif frame == 146 then
    context.key("down", false)
    context.key("q", false)
    context.key("e", false)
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
  elseif frame == 250 then
    context.key("e", true)
  elseif frame == 265 then
    context.key("e", false)
    context.key("lshift", true)
    context.key("right", true)
    context.key("down", true)
  elseif frame == 285 then
    context.key("right", false)
    context.key("down", false)
    context.key("lshift", false)
  end
end

return { verify = verify, beforeFrame = beforeFrame }
