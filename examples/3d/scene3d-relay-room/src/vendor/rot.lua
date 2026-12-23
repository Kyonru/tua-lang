-- This entry point loads only the rotLove modules used by Relay Room.
local module = ...
local ROT = {
  Class = require(module .. ".class"),
  DIRS = {
    FOUR = { { 0, -1 }, { 1, 0 }, { 0, 1 }, { -1, 0 } },
    EIGHT = {
      { 0, -1 },
      { 1, -1 },
      { 1, 0 },
      { 1, 1 },
      { 0, 1 },
      { -1, 1 },
      { -1, 0 },
      { -1, -1 },
    },
  },
}
package.loaded[module] = ROT
ROT.FOV = require(module .. ".fov")
ROT.FOV.Precise = require(module .. ".fov.precise")
ROT.Path = require(module .. ".path")
ROT.Path.AStar = require(module .. ".path.astar")
return ROT
