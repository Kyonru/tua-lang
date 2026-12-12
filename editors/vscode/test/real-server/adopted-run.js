"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const net = require("node:net");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const { runTests } = require("@vscode/test-electron");
const { downloadVSCodeExecutable, localVSCodeExecutable, localVSCodeCliArgs } = require("../vscode-executable");

function writeRuntimeProject(project) {
  const root = path.join(project, "runtime-proof");
  const source = path.join(root, "src");
  fs.mkdirSync(source, { recursive: true });
  fs.writeFileSync(path.join(root, "tua.toml"), `language = "luau"
source = "src"
out = "build"
main = "main.luau"
target = "love11-luajit"
emit_maps = true
`);
  fs.writeFileSync(path.join(source, "conf.tua"), `function love.conf(t)
  t.window.width = 64
  t.window.height = 64
  t.modules.audio = false
end
`);
  fs.writeFileSync(path.join(source, "main.luau"), `local logger = Log.scope("qualifier")
function love.load(args)
  local marker = assert(args[1])
  assert(args[2] == "launch-argument")
  local file, openError = io.open(marker, "ab")
  assert(file, openError)
  local written, writeError = file:write("started\\n")
  assert(written, writeError)
  local closed, closeError = file:close()
  assert(closed, closeError)
  logger.info("NATIVE_LUAU_RUN", args[2])
  io.flush()
end

function love.draw()
  love.graphics.print("Running", 4, 4)
end
`);
}

async function main() {
  const vsix = process.env.TUA_TEST_VSIX;
  assert(vsix && fs.existsSync(vsix), "Set TUA_TEST_VSIX to the locally qualified native package");
  let executable = localVSCodeExecutable();
  if (!executable && process.env.TUA_TEST_DOWNLOAD_VSCODE === "1") {
    executable = await downloadVSCodeExecutable();
  }
  assert(executable, "Set VSCODE_EXECUTABLE_PATH to a local editor or explicitly prepare a test editor");
  const portServer = net.createServer();
  await new Promise((resolve, reject) => {
    portServer.once("error", reject);
    portServer.listen(0, "127.0.0.1", resolve);
  });
  const cdpPort = portServer.address().port;
  await new Promise(resolve => portServer.close(resolve));
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), "tua-adopted-vsix-"));
  try {
    const project = path.join(temp, "project");
    const source = path.join(project, "src");
    fs.mkdirSync(source, { recursive: true });
    fs.mkdirSync(path.join(project, ".vscode"));
    const settings = { "tua.preview.enabled": true };
    if (process.env.TUA_LOVE) {
      settings["tua.love.command"] = process.env.TUA_LOVE;
      writeRuntimeProject(project);
    }
    fs.writeFileSync(path.join(project, ".vscode/settings.json"), JSON.stringify(settings));
    const features = path.resolve(__dirname, "../../../../examples/features/src");
    fs.copyFileSync(path.join(features, "state_machine.tua"), path.join(source, "state_machine.tua"));
    fs.copyFileSync(path.join(features, "behavior_tree.tua"), path.join(source, "behavior_tree.luau"));
    fs.copyFileSync(path.join(features, "sprites.tua"), path.join(source, "sprites.luau"));
    fs.copyFileSync(path.join(features, "audio.tua"), path.join(source, "audio.luau"));
    fs.copyFileSync(path.join(features, "localization.tua"), path.join(source, "localization.tua"));
    fs.writeFileSync(path.join(source, "textures.luau"), `local texture = love.graphics.newImage("assets/player.png")
return texture
`);
    for (const asset of ["assets/player.png", "assets/jump.wav", "locales/en.lua", "locales/fr.lua"]) {
      const output = path.join(source, asset);
      fs.mkdirSync(path.dirname(output), { recursive: true });
      fs.copyFileSync(path.join(features, asset), output);
    }
    fs.writeFileSync(path.join(source, "assets/shader-uniforms.glsl"), "extern float strength;\n");
    fs.writeFileSync(path.join(source, "assets/qualification.glsl"), `#include "assets/shader-uniforms.glsl"
extern mat4 pose;
vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen) {
    return pose * color * float(strength);
}
`);
    fs.writeFileSync(path.join(source, "shader-qualification.luau"), `local shader = love.graphics.newShader("assets/qualification.glsl")
shader:send("strength", "0x10")
shader:send("pose", "column", love.math.newTransform())
`);
    fs.writeFileSync(path.join(project, "tua.toml"), `language = "luau"
source = "src"
out = "build"
target = "love11-luajit"

[format]
indent_width = 4

[i18n]
enabled = true
default_locale = "en"
fallback_locale = "en"

[[i18n.catalogs]]
locale = "en"
path = "locales/en.lua"

[[i18n.catalogs]]
locale = "fr"
path = "locales/fr.lua"
`);
    fs.writeFileSync(path.join(source, "factory.luau"),
      'local function create()\n  return { score = 4 }\nend\nreturn { create = create }\n');
    fs.writeFileSync(path.join(source, "components.luau"), `local Position = ECS.component("Position", { x = "number", y = "number" })
local Velocity = ECS.component("Velocity", { speed = "number" })
return { Position = Position, Velocity = Velocity }
`);
    fs.writeFileSync(path.join(source, "state.luau"), `local game = store({ score = 0, paused = false })
return { wrapped = { game = game } }
`);
    fs.writeFileSync(path.join(source, "profile.luau"), `local function open()
  return Save.contract({
    slot = "editor_profile",
    version = 1,
    schema = Save.record({
      score = Save.number(0),
      mode = Save.enum({ "ready", "paused" }, "ready"),
    }),
  })
end

return { open = open }
`);
    fs.writeFileSync(path.join(source, "persistence.tua"), `local Profile = require("./profile")
local profile = Profile.open()
local game = store({ saved = profile:defaults(), frames = 0 })

return profile:bind(game, {
  select = function(state)
    print(state.saved.score)
    return state.saved
  end,
})
`);
    fs.writeFileSync(path.join(source, "events.luau"), `local game = require("./state").wrapped.game
local Events = signal()
Events:emit("enemy.hit", 3)
game:watch("score", function(current, previous, state)
  Events:emit("score.changed", current - previous, state)
end)
return Events
`);
    fs.writeFileSync(path.join(source, "main.tua"), `local Factory = require("./factory")
local value = Factory.create()
local score: number = value.score
local Components = require("./components")
local Position = Components.Position
local Velocity = Components.Velocity
local world = ECS.world()
local system = ECS.system(world, { Position, Velocity }, function(_, position, velocity, dt)
  position.x += velocity.speed * dt
end)
local entity = world:create()
world:add(entity, Position, { x = 2, y = 3 })
world:add(entity, Velocity, { speed = 4 })
system:update(0.1)
local bullets = objectPool({
  create = function()
    return { x = 0, active = false }
  end,
  reset = function(bullet)
    bullet.x = 0
    bullet.active = false
  end,
})
local bullet = bullets:acquire()
local Events = require("./events")
Events:on("enemy.hit", function(damage)
  local score: number = damage
  print(score)
end)
Events:on("score.changed", function(change, state)
  local updated: number = state.score + change
  local paused: boolean = state.paused
  print(updated, paused)
end)
local game = require("./state").wrapped.game
game:watch("paused", function(current, previous, state)
  local paused: boolean = current
  print(paused, previous, state.score)
end)
`);
    const user = path.join(temp, "user");
    const extensions = path.join(temp, "extensions");
    const [cli, ...cliArgs] = localVSCodeCliArgs(executable);
    const installation = spawnSync(cli, [...cliArgs, "--user-data-dir", user, "--extensions-dir", extensions,
      "--install-extension", path.resolve(vsix), "--force"], { stdio: "inherit", timeout: 120000, shell: process.platform === "win32" });
    assert.equal(installation.status, 0, installation.error?.message);
    const entry = fs.readdirSync(extensions).find(name => name.toLowerCase().startsWith("solenodontelabs.tua-"));
    assert(entry, "native extension was not installed");
    delete process.env.TUA_SERVER_PATH;
    await runTests({
      vscodeExecutablePath: executable,
      extensionDevelopmentPath: path.join(extensions, entry),
      extensionTestsPath: path.join(__dirname, "adopted-surface-suite.js"),
      extensionTestsEnv: {
        TUA_EXPECTED_EXTENSION_PATH: path.join(extensions, entry),
        TUA_REAL_SERVER_CDP_PORT: String(cdpPort),
      },
      launchArgs: [project, "--disable-workspace-trust", "--disable-extensions",
        "--user-data-dir=" + user, "--extensions-dir=" + extensions,
        "--disable-updates", "--disable-telemetry", `--remote-debugging-port=${cdpPort}`],
      reuseMachineInstall: true,
    });
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
