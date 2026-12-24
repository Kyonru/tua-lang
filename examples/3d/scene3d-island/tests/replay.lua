-- Replay the island controls: walk and jump, turn and tilt the camera,
-- cycle the pixel view, toggle tilt-shift and depth of field, change how much
-- stays in focus, refocus with a click, page through the settings menu and
-- change the sea, orbit with a drag, change the lighting, hide the HUD and
-- move the sun, then talk to the keeper, take the boat out and step off at
-- sea. verify() also checks the menu, the sea settings, the conversation
-- and the boat, runs the hiker's moves in fresh islands and counts shadow
-- passes per profile.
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

-- The menu turns pages with wrapping, skips read-only rows and routes the
-- D-pad to the selected row.
local function verifyMenu()
  local Menu = require("menu")
  local log = {}
  local function item(label, kind)
    local row = {
      label = label,
      key = "",
      value = function()
        return label
      end,
      active = function()
        return true
      end,
    }
    if kind == "change" then
      row.change = function(step)
        log[#log + 1] = label .. step
      end
    elseif kind == "hold" then
      row.hold = function(amount)
        log[#log + 1] = label .. "~" .. amount
      end
    elseif kind == "press" then
      row.press = function()
        log[#log + 1] = label .. "!"
      end
    end
    return row
  end
  local menu = Menu.create({
    {
      title = "Play",
      items = {},
    },
    {
      title = "A",
      items = {
        item("info"),
        item("size", "change"),
        item("frame"),
        item("sun", "hold"),
      },
    },
    {
      title = "B",
      items = {
        item("quit", "press"),
      },
    },
  })
  assert(Menu.playing(menu) and Menu.current(menu) == nil, "the menu starts on play")
  Menu.change(menu, 1)
  Menu.accept(menu)
  assert(#log == 0, "play has no rows to change")
  Menu.turn(menu, -1)
  assert(menu.page == 3, "turning back from play wraps to the last page")
  Menu.turn(menu, 1)
  assert(menu.page == 1, "turning on from the last page wraps to play")
  Menu.turn(menu, 1)
  assert(Menu.current(menu).label == "size", "the cursor starts on the first row that changes")
  Menu.move(menu, 1)
  assert(Menu.current(menu).label == "sun", "moving skips read-only rows")
  Menu.move(menu, 1)
  assert(Menu.current(menu).label == "size", "moving wraps around the page")
  Menu.change(menu, -1)
  Menu.accept(menu)
  Menu.hold(menu, 0.5, 1 / 60)
  Menu.move(menu, -1)
  Menu.hold(menu, -1, 1 / 60)
  Menu.change(menu, 1)
  assert(table.concat(log, " ") == "size-1 size1 sun~-1", table.concat(log, " "))
  Menu.toggle(menu)
  assert(Menu.playing(menu), "Start returns to play")
  Menu.toggle(menu)
  assert(menu.page == 2 and Menu.current(menu).label == "sun", "Start reopens the last page")
  Menu.turn(menu, 1)
  Menu.accept(menu)
  assert(log[#log] == "quit!", "selecting a row runs its action")
  Menu.close(menu)
  assert(Menu.playing(menu), "back returns to play")
end

-- Run the hiker for some seconds. `intent` gives the input for each frame
-- number, and `check` sees the hiker after each update.
local function runFor(Hiker, hiker, sea, seconds, intent, check)
  for frame = 1, math.floor(seconds * 60) do
    Hiker.update(hiker, intent(frame, hiker), sea, 1 / 60)
    if check then
      check(hiker)
    end
  end
end

local function heading(x, z, jumpFrame, holdFrom)
  return function(frame)
    return {
      x = x,
      z = z,
      jump = frame == jumpFrame,
      hold = holdFrom ~= nil and frame >= holdFrom,
    }
  end
end

-- Walk straight toward a point and stop on it.
local function toward(x, z)
  return function(_, hiker)
    local dx, dz = x - hiker.feet.x, z - hiker.feet.z
    local length = math.sqrt(dx * dx + dz * dz)
    if length < 0.1 then
      return { x = 0, z = 0, jump = false, hold = false }
    end
    return { x = dx / length, z = dz / length, jump = false, hold = false }
  end
end

local function verifyHiker()
  local Hiker = require("hiker")
  local SeaGlass = require("seaglass")
  local island, sea
  local function fresh(feet, yaw)
    if island then
      island.water:release()
      island.world:release()
    end
    island = require("island").create()
    sea = island.water:level()
    return Hiker.create(island.world, island.hikerAssets, feet or island.start, yaw or 0)
  end
  local height = require("island").height
  local function ground(x, z, lift)
    return { x = x, y = height(x, z) + (lift or 0.2), z = z }
  end

  -- A jump rises about a unit and lands where it started. A press just
  -- before landing jumps again.
  local hiker = fresh()
  local start, top = hiker.feet, hiker.feet.y
  runFor(Hiker, hiker, sea, 1.5, heading(0, 0, 1), function(h)
    top = math.max(top, h.feet.y)
  end)
  assert(top - start.y > 0.9 and top - start.y < 1.2, ("a jump rises %f"):format(top - start.y))
  assert(hiker.mode == "ground" and math.abs(hiker.feet.y - start.y) < 0.02, "the hiker lands")
  local pressed = false
  runFor(Hiker, hiker, sea, 1.2, function(frame, h)
    local early = not pressed and frame > 1 and h.velocity.y < 0 and h.feet.y < start.y + 0.25
    pressed = pressed or early
    return { x = 0, z = 0, jump = frame == 1 or early, hold = false }
  end)
  assert(pressed and hiker.mode == "air", "an early press jumps again on landing")

  -- Holding jump on the way down glides several times longer than a fall.
  local times = {}
  for _, hold in ipairs({ false, true }) do
    hiker = fresh(ground(6, 2, 6))
    local frames = 0
    while hiker.mode ~= "ground" and frames < 900 do
      Hiker.update(hiker, { x = 0, z = 0, jump = false, hold = hold }, sea, 1 / 60)
      frames = frames + 1
    end
    times[#times + 1] = frames
  end
  assert(
    times[2] > times[1] * 3,
    ("gliding lasts %d frames, falling %d"):format(times[2], times[1])
  )

  -- South from the start, the hiker wades in and swims with the head above
  -- the water, stops before the terrain ends, and walks out again.
  hiker = fresh(ground(0.6, 7.3))
  runFor(Hiker, hiker, sea, 9, heading(0, 1), function(h)
    if h.mode == "swim" then
      assert(h.feet.y > sea - Hiker.FLOAT - 0.2, ("the swimmer stays afloat: %f"):format(h.feet.y))
    end
  end)
  assert(hiker.mode == "swim", "deep water starts a swim")
  assert(math.abs(hiker.feet.y - (sea - Hiker.FLOAT)) < 0.05, "the swimmer floats at its depth")
  assert(math.sqrt(hiker.feet.x ^ 2 + hiker.feet.z ^ 2) < 20.6, "the swimmer stops at the limit")
  runFor(Hiker, hiker, sea, 9, toward(0.6, 7.3))
  assert(hiker.mode == "ground" and hiker.feet.y > 0.5, "the hiker walks back out of the sea")

  -- From the end of the trail onto the dock, then off its far end.
  hiker = fresh(ground(9.3, 5.7))
  local ux, uz = math.cos(0.55), math.sin(0.55)
  runFor(Hiker, hiker, sea, 1.5, heading(ux, uz))
  local along = hiker.feet.x * ux + hiker.feet.z * uz
  assert(along > 11.5 and hiker.feet.y > 0.3, ("on the dock: %f %f"):format(along, hiker.feet.y))
  runFor(Hiker, hiker, sea, 4, heading(ux, uz))
  assert(hiker.mode == "swim", "walking off the dock ends in the sea")

  -- Pushing into the cabin wall climbs it onto the roof.
  local cabin = island.cabin
  local floor = cabin.y - 1.2
  hiker = fresh(ground(cabin.x + 0.6, cabin.z + 3))
  local climbed = false
  runFor(Hiker, hiker, sea, 5, toward(cabin.x, cabin.z), function(h)
    climbed = climbed or h.mode == "climb"
  end)
  assert(climbed and hiker.mode == "ground", "the hiker climbs the cabin wall")
  assert(hiker.feet.y > floor + 2.5, ("the hiker stands on the roof: %f"):format(hiker.feet.y))

  -- A push at an angle into the west end wall, close to a corner, still
  -- grabs it and climbs straight up onto the roof.
  local c, s = math.cos(0.35), math.sin(0.35)
  local function cabinGround(dx, dz)
    return ground(cabin.x + dx * c - dz * s, cabin.z + dx * s + dz * c)
  end
  hiker = fresh(cabinGround(-2.6, 1.6))
  local px, pz = math.cos(-0.6), math.sin(-0.6)
  local roof = false
  local grabbed
  climbed = false
  runFor(Hiker, hiker, sea, 3, heading(px * c - pz * s, px * s + pz * c), function(h)
    if h.mode == "climb" and not climbed then
      -- How far along the end wall from its middle, in the cabin's frame.
      grabbed = -(h.feet.x - cabin.x) * s + (h.feet.z - cabin.z) * c
    end
    climbed = climbed or h.mode == "climb"
    roof = roof or climbed and h.mode == "ground" and h.feet.y > floor + 2.1
  end)
  assert(grabbed and grabbed > 0.6, ("the hiker grabs near the corner: %s"):format(grabbed))
  assert(roof, "an angled push climbs the end wall onto the roof")

  -- The summit crag needs one pip more than the hiker starts with. A tired
  -- hiker waits for a full refill before grabbing again.
  local summit = height(2.5, -4)
  local highest, wasClimbing, wasTired, slipped = 0, false, false, false
  hiker = fresh(ground(1.6, -0.6))
  runFor(Hiker, hiker, sea, 8, toward(2.5, -4), function(h)
    if h.mode == "climb" and not wasClimbing and wasTired then
      assert(h.stamina >= h.staminaMax - 0.01, "a tired hiker rests before grabbing again")
    end
    slipped = slipped or h.tired
    highest = math.max(highest, h.feet.y)
    wasClimbing = h.mode == "climb"
    wasTired = h.tired
  end)
  assert(
    slipped and highest < summit - 0.5,
    ("two pips stop short of the summit: %f"):format(highest)
  )
  hiker = fresh(ground(1.6, -0.6))
  Hiker.addStamina(hiker)
  runFor(Hiker, hiker, sea, 8, toward(2.5, -4))
  assert(hiker.feet.y > summit - 0.3, ("three pips reach the summit: %f"):format(hiker.feet.y))

  -- Swim to the pillar out at sea and climb onto it.
  hiker = fresh(ground(-14, 7))
  runFor(Hiker, hiker, sea, 10, toward(-17, 7))
  assert(hiker.mode == "ground" and hiker.feet.y > 1.4, "the hiker climbs out onto the pillar")

  -- Walking onto sea glass collects it and adds a pip.
  hiker = fresh(ground(4, 10.5))
  local glass = SeaGlass.create(island.world, island.glassAsset, island.glassSpots)
  local spots = island.glassSpots
  local ridge = glass.pieces[2]
  local removed = glass.pieces[5]
  SeaGlass.settle(glass, { spots[2], spots[1], spots[3], spots[4] })
  assert(glass.total == 4 and glass.pieces[1] == ridge, "a reordered piece keeps its handles")
  assert(not pcall(island.world.remove, island.world, removed.model), "the old model is gone")
  assert(not pcall(island.world.remove, island.world, removed.sensor), "the old sensor is gone")
  SeaGlass.update(glass, Hiker.chest(hiker), 1 / 60)
  SeaGlass.settle(glass, spots)
  assert(glass.total == 5 and #glass.pieces == 5, "a new placement creates a pickup")
  local function collect(seconds, spot)
    runFor(Hiker, hiker, sea, seconds, toward(spot.x, spot.z), function(h)
      for _ = 1, SeaGlass.update(glass, Hiker.chest(h), 1 / 60) do
        Hiker.addStamina(h)
      end
    end)
  end
  collect(2, island.glassSpots[1])
  assert(glass.found == 1 and hiker.staminaMax == Hiker.START_STAMINA + 1, "the beach glass")
  Hiker.update(hiker, { x = 0, z = 0, jump = false, hold = false }, sea, 1 / 60)
  island.world:remove(hiker.body)
  island.world:remove(hiker.model)
  local staminaMax = hiker.staminaMax
  hiker = Hiker.create(island.world, island.hikerAssets, ground(cabin.x + 0.6, cabin.z + 3), 0)
  hiker.staminaMax, hiker.stamina = staminaMax, staminaMax
  collect(6, island.glassSpots[3])
  assert(glass.found == 2 and #glass.pieces == 3, "the glass on the cabin roof")
  local extra = { id = "extra", x = 0, y = 18, z = 0 }
  SeaGlass.settle(glass, { extra, spots[3], spots[1], spots[2] })
  assert(glass.total == 4 and glass.found == 2, "collected IDs survive a reorder")
  assert(#glass.pieces == 2 and glass.pieces[2] == ridge, "only uncollected IDs have sensors")
  assert(SeaGlass.update(glass, extra, 1 / 60) == 1, "the inserted piece can be collected")
  SeaGlass.settle(glass, { spots[1], spots[2] })
  assert(glass.total == 2 and glass.found == 1, "a deleted pickup leaves the count")
  SeaGlass.settle(glass, {})
  assert(glass.found == 0 and glass.total == 0 and #glass.pieces == 0)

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
  local hiker = Hiker.create(island.world, island.hikerAssets, island.start, island.startYaw)
  local sea = island.water:level()
  local camera = Scene3D.camera({ projection = "perspective", fovY = 0.6 })
  camera:setViewport(0, 0, 320, 180)
  camera:lookAt({ x = 0, y = 20, z = 25 }, { x = 0, y = 0, z = 0 })
  local canvas = love.graphics.newCanvas(320, 180)
  local sun = island.world.sun
  local function passesWhileWalking(direction)
    island.world:draw(camera, "solid", nil, canvas)
    local before = sun.shadowUpdates
    for _ = 1, 30 do
      Hiker.update(hiker, { x = direction, z = 0, jump = false, hold = false }, sea, 1 / 60)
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

-- The sea page's dials stop at either end, the wind blows toward its
-- heading, and the island's water follows the settings it is handed.
local function verifySea()
  local Sea = require("sea")
  local sea = Sea.defaults()
  local shore = Sea.shore(sea)
  assert(shore.waves and shore.waves.height == 0.35, "the sea starts with swells")
  assert(shore.rise == 0.06, "the swells run over a shallow wash")
  for _ = 1, 10 do
    Sea.step(sea, "wind", 1)
  end
  assert(sea.dials.wind == 2.5, "the wind stops at its strongest")
  for _ = 1, 10 do
    Sea.step(sea, "wind", -1)
  end
  assert(sea.dials.wind == 0, "the wind stops at calm")
  Sea.step(sea, "wind", 1)
  sea.heading = math.pi / 2
  local wind = Sea.wind(sea)
  assert(math.abs(wind.x) < 1e-9 and math.abs(wind.z - 0.5) < 1e-9, "the wind follows its heading")
  Sea.turn(sea, 2 * math.pi)
  assert(math.abs(sea.heading - math.pi / 2) < 1e-9, "a full turn keeps the heading")

  local island = require("island").create()
  local water = island.water
  local function span()
    local low, high = math.huge, -math.huge
    for i = 0, 100 do
      local level = water:level(-30 + i * 0.6, 20)
      low, high = math.min(low, level), math.max(high, level)
    end
    return high - low
  end
  sea = Sea.defaults()
  water:update(0.5, Sea.wind(sea))
  assert(span() > 0.1, "the island's sea starts with swells")
  sea.swells = false
  Sea.apply(water, sea)
  water:update(0.5, Sea.wind(sea))
  assert(span() == 0, "turning the swells off leaves a flat sea")
  assert(water:getShore().rise == 0.06, "the wash stays on")
  sea.swells = true
  Sea.step(sea, "height", 1)
  Sea.step(sea, "foam", 1)
  Sea.apply(water, sea)
  water:update(0.5, Sea.wind(sea))
  local settings = water:getShore()
  assert(settings.waves and settings.waves.height == 0.5, "the water takes the new swell height")
  assert(settings.foam == 0.2, "the water takes the new foam band")
  assert(span() > 0.1, "the swells come back")
  for _ = 1, 10 do
    Sea.step(sea, "wind", -1)
  end
  water:update(0.5, Sea.wind(sea))
  assert(span() == 0, "a calm leaves the swells flat")
  water:release()
  island.world:release()
end

-- The keeper's conversation: a first press finishes revealing a line, the
-- replies wrap, declining keeps the boat, and asking how she handles still
-- leads to the offer. Later talks start at the offer or the greeting.
local function verifyTalk()
  local Talk = require("talk")
  local talk = Talk.create()
  local function settle()
    Talk.update(talk, 10)
  end
  Talk.start(talk)
  Talk.update(talk, 0.1)
  assert(talk.active and talk.shown < #talk.text, "a line reveals over time")
  Talk.confirm(talk)
  assert(talk.shown == #talk.text and talk.text:find("look after"), "a press finishes the line")
  assert(talk.speaker == "Odile", "the keeper speaks")
  Talk.confirm(talk)
  settle()
  assert(talk.text:find("take her out"), "the keeper offers the boat")
  Talk.confirm(talk)
  settle()
  local node = talk.player:snapshot().node
  assert(node and #node.options == 3 and node.options[1].id == "keeper.take")
  assert(talk.text:find("take her out"), "the offer stays above the replies")
  Talk.move(talk, -1)
  assert(talk.choice == 3, "the replies wrap")
  Talk.confirm(talk)
  settle()
  assert(talk.text:find("when you want her") and not talk.lent, "declining keeps the boat")
  Talk.confirm(talk)
  settle()
  assert(not talk.active, "the conversation ends")

  Talk.start(talk)
  settle()
  assert(talk.text:find("Changed your mind"), "a second talk returns to the offer")
  Talk.confirm(talk)
  settle()
  Talk.move(talk, 1)
  Talk.confirm(talk)
  settle()
  assert(talk.text:find("throttle"), "the keeper explains the boat")
  Talk.confirm(talk)
  settle()
  assert(talk.text:find("Cut the engine"))
  Talk.confirm(talk)
  settle()
  Talk.confirm(talk)
  settle()
  assert(talk.lent and talk.text:find("yours for the day"), "the keeper lends the boat")
  Talk.confirm(talk)
  settle()
  assert(not talk.active)
  Talk.start(talk)
  settle()
  assert(talk.text:find("Enjoying the sea"), "once lent, the keeper greets the sailor")
  Talk.close(talk)
  assert(not talk.active, "the conversation can be left early")
  Talk.release(talk)
end

-- The boat: an empty boat stays at anchor, full throttle settles at the top
-- speed, the engine off coasts to a stop and cannot turn, the rudder turns
-- an underway boat, the beach and the pillar stop it, it floats on the
-- swells, and its wake fades once it stops.
local function verifyBoat()
  local island = require("island").create()
  local Boat = require("boat")
  local Sea = require("sea")
  local water = island.water
  local calm = {
    x = 0,
    z = 0,
  }
  local breeze = Sea.wind(Sea.defaults())
  local boat = Boat.create(island.world, island.boatAsset, island.mooring, island.mooringYaw)
  local function run(intent, seconds, wind)
    for _ = 1, math.floor(seconds * 60 + 0.5) do
      water:update(1 / 60, wind)
      Boat.update(boat, intent, water, wind, 1 / 60)
    end
  end
  local function moveTo(x, z, heading)
    boat.x, boat.z, boat.heading, boat.vx, boat.vz, boat.turn = x, z, heading, 0, 0, 0
    boat.power = 0
  end
  run({
    aboard = false,
    throttle = 1,
    steer = 1,
  }, 3, breeze)
  local mooring = island.mooring
  assert(
    math.abs(boat.x - mooring.x) + math.abs(boat.z - mooring.z) < 1e-9,
    "an empty boat stays at anchor"
  )
  local ahead = {
    aboard = true,
    throttle = 1,
    steer = 0,
  }
  local top = 0
  for _ = 1, 240 do
    run(ahead, 1 / 60, calm)
    top = math.max(top, Boat.speed(boat))
  end
  assert(top <= Boat.MAX_SPEED + 1e-9, "the boat holds its top speed")
  assert(top > Boat.MAX_SPEED * 0.9, ("full throttle nears the top speed: %f"):format(top))
  Boat.toggleEngine(boat)
  run(ahead, 6, calm)
  assert(math.abs(Boat.speed(boat)) < 0.3, "with the engine off the boat coasts to a stop")
  local heading = boat.heading
  run({
    aboard = true,
    throttle = 0,
    steer = 1,
  }, 1, calm)
  assert(math.abs(boat.heading - heading) < 0.05, "without way on the rudder barely turns")
  Boat.toggleEngine(boat)
  run({
    aboard = true,
    throttle = 1,
    steer = 1,
  }, 1.5, calm)
  -- Steering right turns the bow clockwise seen from above, lowering the heading.
  local turned = (heading - boat.heading) % (2 * math.pi)
  assert(turned > 0.4 and turned < math.pi, ("the rudder turns the boat: %f"):format(turned))
  -- Running at the south beach, the hull stops in water, off the sand.
  moveTo(0, -30, 0)
  run(ahead, 10, calm)
  assert(island.height(boat.x, boat.z) < -0.2, "the hull stops before it runs aground")
  assert(boat.z < -10 and math.abs(Boat.speed(boat)) < 1, "the beach stops the boat")
  -- The pillar stands in deep water and stops the boat too.
  moveTo(-17, -2, 0)
  run(ahead, 4, calm)
  assert(boat.z < 7 - 0.8 - 0.4, ("the pillar stops the boat: %f"):format(boat.z))
  assert(#boat.wake.arms[1].marks > 0 and boat.wake.count > 0, "an underway boat leaves a wake")
  -- Stopped in calm water it only rocks a little; the wake fades.
  local sea = Sea.defaults()
  sea.swells = false
  Sea.apply(water, sea)
  moveTo(-25, 0, 0)
  local low, high, tilt = math.huge, -math.huge, 0
  for _ = 1, 180 do
    run({
      aboard = false,
      throttle = 0,
      steer = 0,
    }, 1 / 60, calm)
    low, high = math.min(low, boat.y), math.max(high, boat.y)
    tilt = math.max(tilt, math.abs(boat.pitch), math.abs(boat.roll))
  end
  assert(high - low > 0.01 and high - low < 0.15, "a still boat bobs gently")
  assert(tilt < 0.08, "a still boat in calm water barely tilts")
  assert(boat.wake.count == 0, "the wake fades once the boat stops")
  -- Leave the water still while the boat experiences a burst of slow frames.
  local idle = { aboard = false, throttle = 0, steer = 0 }
  for _ = 1, 30 do
    Boat.update(boat, idle, water, calm, 0.2)
    assert(math.abs(boat.y - water:level()) < 0.15, "the hull stays at the surface")
    assert(math.abs(boat.pitch) < 0.08 and math.abs(boat.roll) < 0.08, "the hull stays upright")
  end
  -- On swells the hull follows the water under it.
  sea.swells = true
  Sea.apply(water, sea)
  local apart = 0
  for _ = 1, 240 do
    run({
      aboard = false,
      throttle = 0,
      steer = 0,
    }, 1 / 60, breeze)
    apart = math.max(apart, math.abs(boat.y - water:level(boat.x, boat.z)))
  end
  assert(apart < 0.15, ("the hull rides the swells: %f"):format(apart))
  Boat.release(boat)
  water:release()
  island.world:release()
end

-- The running game, which main.tua returns for this test.
local function game()
  return package.loaded.__tua_replay_game
end

-- Stand the hiker on the dock, `along` units from the shore end.
local function standOnDock(along)
  local running = game()
  local c, s = math.cos(0.55), math.sin(0.55)
  local x, z = along * c, along * s
  local feet = {
    x = x,
    y = math.max(0.38, running.island.height(x, z)) + 0.05,
    z = z,
  }
  assert(running.hiker.body:place(feet), "the dock has room for the hiker")
  running.hiker.feet = running.hiker.body:shape().feet
end

-- The terrain page reshapes the running island. It starts with the terraces
-- painted in LDtk; even terraces and then none reshape it, and the drawn
-- ground, its collider, the water's depths and the sea glass follow, with
-- the hiker standing on the new ground. Turning terraces off restores the
-- painted slopes exactly, and the paint can color whole facets.
local function verifyReshape()
  local Menu = require("menu")
  local Hiker = require("hiker")
  local Island = require("island")
  local running = game()
  local island, hiker, menu, glass = running.island, running.hiker, running.menu, running.glass
  local world, water = island.world, island.water
  local ONLY_GROUND = {
    mask = {
      ground = true,
    },
  }
  local function collider(x, z)
    local hit = world:raycast({
      origin = { x = x, y = 30, z = z },
      direction = { x = 0, y = -1, z = 0 },
    }, 60, ONLY_GROUND)
    return hit and hit.point.y
  end
  local samples = {}
  for x = -16, 16, 2 do
    for z = -16, 16, 2 do
      samples[#samples + 1] = {
        x = x + 0.3,
        z = z + 0.7,
        y = Island.height(x + 0.3, z + 0.7),
      }
    end
  end
  local function follows(label)
    for _, p in ipairs(samples) do
      local y = Island.height(p.x, p.z)
      assert(
        math.abs(collider(p.x, p.z) - y) < 1e-6,
        label .. ": the collider follows the ground at " .. p.x .. ", " .. p.z
      )
      local depth = math.max(0, water:level(p.x, p.z) - y)
      assert(
        math.abs(water:depthAt(p.x, p.z) - depth) < 1e-9,
        label .. ": the water measures the new ground at " .. p.x .. ", " .. p.z
      )
    end
    local byId = {}
    for _, spot in ipairs(island.glassSpots) do
      byId[spot.id] = spot
    end
    for _, piece in ipairs(glass.pieces) do
      assert(piece.spot == byId[piece.spot.id], label .. ": the sea glass moves to its new spot")
    end
    local beach = island.glassSpots[1]
    assert(
      math.abs(beach.y - Island.height(beach.x, beach.z) - 0.6) < 1e-9,
      label .. ": the beach glass"
    )
  end
  -- The hiker's capsule rests on the ground: a probe from half a unit up
  -- drops back to their feet.
  local function standing(label)
    local feet = hiker.feet
    local support = world:supportCapsule({
      feet = {
        x = feet.x,
        y = feet.y + 0.5,
        z = feet.z,
      },
      radius = Hiker.RADIUS,
      height = 1.75,
    }, 2, math.pi / 2, Hiker.FILTER)
    assert(hiker.mode == "ground", label .. ": the hiker stands")
    assert(
      support and math.abs(support.gap - 0.5) < 0.02,
      label .. ": the hiker stands on the new ground"
    )
  end
  local function changed()
    local count = 0
    for _, p in ipairs(samples) do
      if math.abs(Island.height(p.x, p.z) - p.y) > 0.05 then
        count = count + 1
      end
    end
    return count
  end

  assert(not Island.refresh(island), "without tua dev the images never change")
  local start = island.start
  assert(
    Hiker.leave(hiker, {
      x = start.x,
      y = Island.height(start.x, start.z) + 0.05,
      z = start.z,
    }, false),
    "the hiker walks back to the start"
  )
  local painted = island.layer
  local page
  for index, candidate in ipairs(menu.pages) do
    if candidate.title == "Terrain" then
      page = index
    end
  end
  assert(page, "the menu has a terrain page")
  menu.page = page
  local function select(label)
    for _ = 1, #menu.pages[page].items do
      if Menu.current(menu).label == label then
        return
      end
      Menu.move(menu, 1)
    end
    error("the terrain page has no " .. label .. " row")
  end
  select("Terraces")
  assert(Menu.current(menu).value() == "Painted in LDtk", "the painted terraces come first")
  follows("painted terraces")
  Menu.accept(menu)
  assert(Menu.current(menu).value() == "Even", "even terraces")
  assert(changed() > 20, "even terraces reshape the hillsides")
  assert(island.layer ~= painted, "the ground was placed again")
  assert(not pcall(world.remove, world, painted.placed[1]), "the old ground model is gone")
  assert(not pcall(world.remove, world, painted.placed[2]), "the old collider is gone")
  follows("terraces")
  standing("terraces")

  -- Hardness 1 sets every corner above the beach on a shelf. The 45 by 45
  -- map puts its corners on whole units.
  local shelves = island.layer
  select("Ramp hardness")
  for _ = 1, 4 do
    Menu.change(menu, 1)
  end
  assert(Menu.current(menu).value() == "1.0")
  assert(island.layer ~= shelves)
  follows("hard shelves")
  standing("hard shelves")
  for x = -12, 12 do
    for z = -12, 12 do
      local level = (Island.height(x, z) - 0.3) / 1.2
      assert(
        level < 0 or math.abs(level - math.floor(level + 0.5)) < 1e-6,
        "a corner lies on a shelf at " .. x .. ", " .. z
      )
    end
  end

  -- Settings the heightmap rejects leave the island as it was.
  local kept = island.layer
  local ok = pcall(Island.setTerraces, island, {
    mode = "even",
    step = -1,
    hardness = 0.5,
  })
  assert(not ok and island.layer == kept, "a rejected terrace keeps the ground")
  local mismatch = collider(start.x, start.z) - Island.height(start.x, start.z)
  assert(math.abs(mismatch) < 1e-6, "a rejected terrace keeps the collider")

  -- A swimmer in deep water stays where they are.
  local deep
  for _, p in ipairs(samples) do
    if not deep and p.y < water:level() - 2 then
      deep = p
    end
  end
  assert(deep, "the samples reach deep water")
  assert(
    Hiker.leave(hiker, {
      x = deep.x,
      y = water:level() - 0.6,
      z = deep.z,
    }, true),
    "the hiker swims out"
  )
  local swimmer = hiker.feet
  select("Terraces")
  Menu.accept(menu)
  assert(Menu.current(menu).value():find("^Off"), "terraces turned off")
  assert(hiker.mode == "swim" and hiker.feet == swimmer, "the swimmer stays in place")
  local level = require("generated.island.level")
  local slopes = require("tuascene3d").heightmap(level.heightMap.image, {
    low = level.heightMap.low,
    high = level.heightMap.high,
  })
  for _, p in ipairs(samples) do
    assert(Island.height(p.x, p.z) == slopes:surface(p.x, p.z), "the slopes match exactly")
  end
  follows("slopes")

  -- By pixel, the ground model draws the paint as a third part after the
  -- ground and the props; by facet, the ground's facets take the paint.
  select("Paint")
  assert(Menu.current(menu).value() == "By pixel")
  assert(#island.layer.placed[1].parts == 3, "the paint draws in its own layer")
  Menu.accept(menu)
  assert(Menu.current(menu).value() == "By facet")
  assert(#island.layer.placed[1].parts == 2, "the facets take the paint")
  Menu.accept(menu)
  assert(#island.layer.placed[1].parts == 3)
  follows("paint by pixel")

  -- Reproduce a disappearing floor by starting high above the deep bed.
  local high = { x = deep.x, y = water:level() + 2, z = deep.z }
  assert(Hiker.leave(hiker, high, false))
  select("Ramp hardness")
  for _ = 1, 4 do
    Menu.change(menu, -1)
  end
  assert(Menu.current(menu).value() == "0.6", "the ramps' hardness from maps/island.json")
  select("Terraces")
  Menu.accept(menu)
  assert(Menu.current(menu).value() == "Painted in LDtk")
  assert(changed() == 0, "the painted terraces come back exactly")
  assert(hiker.mode == "air", "a reshape cannot leave the hiker grounded in midair")
  local idle = { x = 0, z = 0, jump = false, hold = false }
  for _ = 1, 120 do
    Hiker.update(hiker, idle, water:level(), 1 / 60)
  end
  assert(hiker.mode == "swim", "the unsupported hiker falls into the water without input")
  Menu.accept(menu)
end

local function verify()
  local island = require("island")
  assert(island.height(0, 0) > 2, "the hill rises in the middle")
  assert(island.height(20, 20) < 0, "the corners are under water")
  -- The replayed keys talked to the keeper, took the boat out, cut the
  -- engine and stepped off into the sea.
  local running = game()
  assert(running.talk.lent and not running.talk.active, "the keeper lent the boat")
  assert(running.hiker.mode == "swim", "the hiker stepped off into the sea")
  local mooring = running.island.mooring
  local away = math.sqrt((running.boat.x - mooring.x) ^ 2 + (running.boat.z - mooring.z) ^ 2)
  assert(away > 5, "the boat left its mooring")
  assert(not running.boat.engine, "X turned the engine off")
  verifyLens()
  verifyMenu()
  verifySea()
  verifyTalk()
  verifyBoat()
  verifySun()
  verifyHiker()
  verifyProfiles()
  -- Last, because it moves the running game's hiker.
  verifyReshape()
end

-- Input polls once per update, so each tap holds its key for one frame,
-- and repeated taps leave a frame between them.
local TAPS = {
  -- Static profile while walking, then each lighting setting in turn.
  [40] = "l",
  [55] = "space",
  [80] = "2",
  [95] = "3",
  [110] = "4",
  [120] = "1",
  [130] = "f",
  [140] = "p",
  [142] = "[",
  [144] = "]",
  [150] = "t",
  -- Page Down opens the lens page. Pick tilt-shift and select it, turn to
  -- the light page and step the profile, then turn to the sea page.
  [170] = "pagedown",
  [172] = "down",
  [174] = "return",
  [176] = "pagedown",
  [178] = "right",
  [180] = "pagedown",
  -- On the sea page, turn the swells off, then pick the wind, calm it a
  -- step and raise it again before going back to play.
  [182] = "return",
  [184] = "down",
  [186] = "left",
  [188] = "return",
  [190] = "backspace",
  [240] = "1",
  [245] = "l",
  [250] = "h",
  [285] = "p",
  [287] = "p",
  [290] = "tab",
  -- Beside the keeper: talk, finish and continue two lines, look at the
  -- second reply, take the boat, and finish the conversation.
  [320] = "return",
  [330] = "return",
  [332] = "return",
  [334] = "return",
  [336] = "return",
  [338] = "down",
  [340] = "up",
  [342] = "return",
  [344] = "return",
  [346] = "return",
  -- At the end of the dock: board, drive out, cut the engine and step off.
  [370] = "return",
  [480] = "x",
  [560] = "return",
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
  elseif frame == 310 then
    standOnDock(10.3)
  elseif frame == 360 then
    standOnDock(16)
  elseif frame == 380 then
    context.key("up", true)
  elseif frame == 420 then
    context.key("right", true)
  elseif frame == 440 then
    context.key("right", false)
  elseif frame == 470 then
    context.key("up", false)
  end
end

return { verify = verify, beforeFrame = beforeFrame }
