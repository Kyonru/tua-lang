# Relay Room Lua dependencies

- [Astray](https://github.com/SiENcE/astray/tree/1a557a8281a85d25767b324dc4a510bb57947609) at
  `1a557a8281a85d25767b324dc4a510bb57947609`. The `astray/` directory contains the upstream runtime with trailing whitespace trimmed and its Zlib license. The upstream `init.lua` is installed as `astray.lua` so the same dotted import works in LÖVE and standalone LuaJIT.
- [rotLove](https://github.com/paulofmandown/rotLove/tree/4e0d9bfcb5bbcd47bc9ac0b93acf17a62f33b70f) at
  `4e0d9bfcb5bbcd47bc9ac0b93acf17a62f33b70f`. The `rot/` directory contains the upstream class, FOV, and pathfinding modules with their license notices. A trailing blank line was removed from `rot/class.lua`. The local `rot.lua` entry point loads Precise Shadowcasting and A* without the display or map-generation modules.

Keep the included Lua sources and license notices together when updating them.
