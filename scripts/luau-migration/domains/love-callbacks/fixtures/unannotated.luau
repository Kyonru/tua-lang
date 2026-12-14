function love.update(dt)
  print(dt)
end
local api = love
function api.keypressed(key, scan, repeated)
  print(key, scan, repeated)
end
love.update = function(dt)
  print(dt)
end
