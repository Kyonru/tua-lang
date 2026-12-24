-- Set the disposable identity before the game's own configuration runs.
io.stdout:setvbuf("no")
local identity = assert(os.getenv("TUA_REPLAY_IDENTITY"))
assert(identity:match("^tua%-replay%-[%w%-]+$"), "invalid replay identity")
local setIdentity = love.filesystem.setIdentity
setIdentity(identity)
love.filesystem.setIdentity = function()
  return setIdentity(identity)
end
local save = "TUA_REPLAY_SAVE\t" .. love.filesystem.getSaveDirectory()
local status = assert(io.open(assert(os.getenv("TUA_REPLAY_OUTPUT")) .. "/runtime.tsv", "wb"))
assert(status:write(save, "\n"))
assert(status:close())
print(save)
if love.filesystem.getInfo("__tua_replay_conf.lua") then
  require("__tua_replay_conf")
end
local configure = love.conf
function love.conf(settings)
  if configure then
    configure(settings)
  end
  settings.identity = identity
end
