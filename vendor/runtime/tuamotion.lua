-- Constructor families load independently. All ticking is explicit.
local Motion = {}

function Motion.spring(position, options)
  return require("tuaspring").new(position, options)
end

function Motion.spring2(x, y, options)
  return require("tuaspring").vec2(x, y, options)
end

function Motion.spring3(x, y, z, options)
  return require("tuaspring").vec3(x, y, z, options)
end

function Motion.constraints(options)
  return require("tuaverlet").new(options)
end

function Motion.rope(options)
  return require("tuamotion_shapes").rope(options)
end

function Motion.tail(options)
  return require("tuamotion_shapes").tail(options)
end

function Motion.hair(options)
  return require("tuamotion_shapes").hair(options)
end

function Motion.cloth(options)
  return require("tuamotion_shapes").cloth(options)
end

local function preset(name)
  return function(first, second)
    return require("tuamotion_effects").new(name, first, second)
  end
end

Motion.oscillate = preset("oscillate")
Motion.bob = preset("bob")
Motion.sway = preset("sway")
Motion.orbit = preset("orbit")
Motion.bounce = preset("bounce")
Motion.shake = preset("shake")
Motion.punch = preset("punch")
Motion.recoil = preset("recoil")
Motion.squash = preset("squash")
Motion.damp = preset("damp")
Motion.decay = preset("decay")

function Motion.group()
  return require("tuamotion_effects").group()
end

function Motion.update(dt)
  require("tuamotion_effects").default:update(dt)
end

function Motion.clear()
  require("tuamotion_effects").default:clear()
end

return Motion
