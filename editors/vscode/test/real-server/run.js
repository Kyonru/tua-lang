"use strict";

const fs = require("fs");
const net = require("net");
const os = require("os");
const path = require("path");
const { runTests } = require("@vscode/test-electron");
const { spawnSync } = require("child_process");
const { downloadVSCodeExecutable, localVSCodeExecutable, localVSCodeCliArgs } = require("../vscode-executable");

async function main() {
  const portServer = net.createServer();
  await new Promise((resolve) => portServer.listen(0, "127.0.0.1", resolve));
  const cdpPort = portServer.address().port;
  await new Promise((resolve) => portServer.close(resolve));
  let extensionDevelopmentPath = path.resolve(__dirname, "..", "..");
  const extensionTestsPath = path.resolve(__dirname, "suite", "index.js");
  let serverPath = path.resolve(
    process.env.TUA_REAL_SERVER_PATH ||
      path.join(extensionDevelopmentPath, "bin", process.platform === "win32" ? "tua.exe" : "tua"),
  );

  const vsix = process.env.TUA_TEST_VSIX;
  const installedPath = process.env.TUA_TEST_INSTALLED_EXTENSION;
  if (installedPath && vsix) throw new Error("Choose either TUA_TEST_INSTALLED_EXTENSION or TUA_TEST_VSIX");
  if (!vsix && !installedPath) assertRealServer(serverPath);

  const tempRoot = fs.mkdtempSync(path.join(os.tmpdir(), "tua-vsc-real-"));
  const workspacePath = path.join(tempRoot, "project");
  const fixtures = createProject(workspacePath);

  try {
    let vscodeExecutablePath = localVSCodeExecutable();
    if (vsix) {
      vscodeExecutablePath ||= await downloadVSCodeExecutable();
      const [cli, ...cliArgs] = localVSCodeCliArgs(vscodeExecutablePath);
      const installed = path.join(tempRoot, "extensions");
      const result = spawnSync(cli, [...cliArgs, "--user-data-dir", path.join(tempRoot, "user-data"),
        "--extensions-dir", installed, "--install-extension", path.resolve(vsix), "--force"],
        { stdio: "inherit", timeout: 120000, shell: process.platform === "win32" });
      if (result.error || result.status !== 0) throw result.error || new Error("VSIX installation failed");
      const entry = fs.readdirSync(installed).find(name => name.toLowerCase().startsWith("solenodontelabs.tua-"));
      if (!entry) throw new Error("installed Tua extension not found");
      extensionDevelopmentPath = path.join(installed, entry);
    }
    // Reuse one installed package across suites, each with a fresh profile and workspace.
    if (installedPath) extensionDevelopmentPath = path.resolve(installedPath);
    if (vsix || installedPath) {
      serverPath = path.join(extensionDevelopmentPath, "bin", process.platform === "win32" ? "tua.exe" : "tua");
      assertRealServer(serverPath);
      // Exercise bundled discovery, without a development server override.
      delete process.env.TUA_SERVER_PATH;
    }
    // Reuse explicitly selected optional companion extensions in the isolated profile.
    for (const companion of (process.env.TUA_TEST_COMPANION_EXTENSIONS || "").split(path.delimiter).filter(Boolean)) {
      const directory = path.join(tempRoot, "extensions");
      fs.mkdirSync(directory, { recursive: true });
      fs.cpSync(path.resolve(companion), path.join(directory, path.basename(companion)), { recursive: true });
    }
    // Expose the editor overflow menu to the browser test on hosts that
    // otherwise use a native OS context menu.
    const userSettings = path.join(tempRoot, "user-data", "User");
    fs.mkdirSync(userSettings, { recursive: true });
    fs.writeFileSync(path.join(userSettings, "settings.json"), JSON.stringify({
      "window.menuStyle": "custom",
      "window.customMenuBarAltFocus": false,
      "window.newWindowDimensions": "maximized",
      "workbench.startupEditor": "none",
      "chat.disableAIFeatures": true,
      ...(process.env.TUA_LOGGING_DOCS_LOVE ? { "tua.love.command": process.env.TUA_LOGGING_DOCS_LOVE } : {}),
    }));
    await runTests({
      extensionDevelopmentPath,
      extensionTestsPath,
      extensionTestsEnv: {
        TUA_REAL_SERVER_SUITE: process.env.TUA_REAL_SERVER_SUITE || "all",
        TUA_REAL_SERVER_FIXTURES: JSON.stringify(fixtures),
        TUA_REAL_SERVER_PATH: serverPath,
        TUA_REAL_SERVER_CDP_PORT: String(cdpPort),
        TUA_FORMATTING_SCREENSHOT: process.env.TUA_FORMATTING_SCREENSHOT || "",
        TUA_DIALOGUE_SETUP_SCREENSHOT: process.env.TUA_DIALOGUE_SETUP_SCREENSHOT || "",
        TUA_DIALOGUE_AUTHORING_SCREENSHOTS: process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS || "",
        TUA_LOGGING_DOCS_SCREENSHOTS: process.env.TUA_LOGGING_DOCS_SCREENSHOTS || "",
        ...(vsix || installedPath ? {} : { TUA_SERVER_PATH: serverPath }),
      },
      launchArgs: [
        workspacePath,
        "--disable-workspace-trust",
        // Chromium stops animation frames in a covered window, and the graph
        // and its pointer checks wait for them.
        "--disable-backgrounding-occluded-windows", "--disable-renderer-backgrounding", "--disable-background-timer-throttling",
        // Keep the isolated test workbench free of first-run views and AI
        // agent startup, which can take focus during native pointer gestures.
        "--skip-welcome", "--skip-release-notes",
        "--disable-extension=github.copilot-chat", "--disable-extension=github.copilot",
        `--user-data-dir=${path.join(tempRoot, "user-data")}`,
        `--extensions-dir=${path.join(tempRoot, "extensions")}`,
        `--remote-debugging-port=${cdpPort}`,
      ],
      reuseMachineInstall: true,
      vscodeExecutablePath,
    });
  } finally {
    if (process.env.TUA_TEST_KEEP_TEMP === "1") {
      console.log(`kept real-server VS Code test data at ${tempRoot}`);
    } else {
      fs.rmSync(tempRoot, { force: true, recursive: true });
    }
  }
}

function assertRealServer(serverPath) {
  const stats = fs.statSync(serverPath, { throwIfNoEntry: false });
  if (!stats?.isFile()) {
    throw new Error(
      `Real Tua server not found at ${serverPath}. Run \`make extension-server\` first or set TUA_REAL_SERVER_PATH.`,
    );
  }

  if (process.platform !== "win32") {
    fs.accessSync(serverPath, fs.constants.X_OK);
  }
}

function createProject(workspacePath) {
  const sourcePath = path.join(workspacePath, "src");
  const mainPath = path.join(sourcePath, "main.tua");
  const helperPath = path.join(sourcePath, "helper.lua");
  const contractsPath = path.join(sourcePath, "contracts.tua");
  const actorsPath = path.join(sourcePath, "actors.tua");
  const genericPath = path.join(sourcePath, "generic.tua");
  const genericClassPath = path.join(sourcePath, "generic_class.tua");
  const headerCompletionPath = path.join(sourcePath, "header_completion.tua");
  const protocolStubsPath = path.join(sourcePath, "protocol_stubs.tua");
  const graphPath = path.join(sourcePath, "graph_workflow.tua");
  const hoverActionsPath = path.join(sourcePath, "hover_actions.tua");
  const hoverGlobalsPath = path.join(sourcePath, "hover_globals.tua");
  const hoverBridgePath = path.join(sourcePath, "hover_bridge.tua");
  const fontPath = path.join(workspacePath, "assets", "sniglet.otf");
  const cyclicProtocolAPath = path.join(sourcePath, "cyclic_a.d.tua");
  const cyclicProtocolBPath = path.join(sourcePath, "cyclic_b.d.tua");
  const cyclicProtocolValuePath = path.join(sourcePath, "cyclic_value.tua");
  const cyclicProtocolUsePath = path.join(sourcePath, "cyclic_protocol_use.tua");
  const configPath = path.join(workspacePath, "tua.toml");

  fs.mkdirSync(sourcePath, { recursive: true });
  if (process.env.TUA_REAL_SERVER_SUITE === "game-console-print") {
    fs.writeFileSync(configPath, 'language = "luau"\nsource = "src"\nout = "build"\nmain = "main.tua"\ntarget = "love11-luajit"\nemit_maps = true\n');
    fs.writeFileSync(path.join(sourcePath, "conf.tua"), `function love.conf(t)
  t.window.width = 320
  t.window.height = 180
  t.modules.audio = false
end
`);
    fs.writeFileSync(path.join(sourcePath, "print_probe.tua"), `print("PRINT_MODULE")
return {}
`);
    fs.writeFileSync(mainPath, `function love.load()
  require("print_probe")
  local conversions = 0
  local value = setmetatable({}, {
    __tostring = function()
      conversions += 1
      return "converted"
    end,
  })
  print("PRINT_ARGS", value, 42)
  print("PRINT_COUNT", conversions)
  print("PRINT_MULTILINE\\nSECOND_LINE")
  io.write("partial ")
  print("PRINT_AFTER_PARTIAL")
  local bad = setmetatable({}, {
    __tostring = function()
      error("PRINT_EXPECTED_ERROR")
    end,
  })
  local ok, reason = pcall(print, bad)
  print("PRINT_CAUGHT", ok, string.find(tostring(reason), "PRINT_EXPECTED_ERROR", 1, true) ~= nil)
  local globals: any = _G
  globals.print = function(message)
    io.write("CUSTOM_OUTPUT ", tostring(message), "\\n")
    io.stdout:flush()
  end
  print("PROJECT_OVERRIDE")
end
`);
    return { mainPath, configPath };
  }
  if (process.env.TUA_REAL_SERVER_SUITE === "game-console-benchmark") {
    fs.writeFileSync(configPath, 'language = "luau"\nsource = "src"\nout = "build"\nmain = "main.tua"\ntarget = "love11-luajit"\nemit_maps = true\n');
    fs.writeFileSync(path.join(sourcePath, "conf.tua"), `function love.conf(t)
  t.window.width = 320
  t.window.height = 180
  t.modules.audio = false
end
`);
    fs.writeFileSync(mainPath, `local logger = Log.scope("benchmark")
local trigger = ""
local previous = ""
local elapsed = 0
function love.load(args)
  trigger = assert(args[1])
  print("BENCH_READY")
end
function love.update(dt)
  elapsed += dt
  if elapsed < 0.03 then
    return
  end
  elapsed = 0
  local file = io.open(trigger, "r")
  if not file then
    return
  end
  local token = file:read("*a") or ""
  file:close()
  if token == previous or token == "" then
    return
  end
  previous = token
  for index = 1, 1000 do
    if index % 10 == 0 then
      logger.event("info", "bench.target", { position = { x = index }, alive = true })
    elseif index % 5 == 0 then
      print("ordinary", index)
    else
      print("duplicate update")
    end
  end
  print("BENCH_END_" .. token)
end
`);
    return { mainPath, configPath };
  }
  if (["game-console", "game-console-files", "game-console-capture", "game-console-accessibility"].includes(process.env.TUA_REAL_SERVER_SUITE)) {
    fs.writeFileSync(configPath, 'language = "luau"\nsource = "src"\nout = "build"\nmain = "main.tua"\ntarget = "love11-luajit"\nemit_maps = true\n');
    fs.writeFileSync(path.join(sourcePath, "conf.tua"), `function love.conf(t)
  t.window.width = 320
  t.window.height = 180
  t.modules.audio = false
end
`);
    if (process.env.TUA_REAL_SERVER_SUITE === "game-console-capture") {
      fs.appendFileSync(configPath, '\n[test]\nsource = "tests"\n');
      const tests = path.join(workspacePath, "tests");
      fs.mkdirSync(tests);
      fs.writeFileSync(path.join(tests, "logging_spec.tua"), `describe("logging", function()
  it("prints before a failing assertion", function()
    print("TEST_OUTPUT_READY")
    assert.equals(2, 1)
  end)
  it("reports an unexpected error", function()
    error("TEST_UNEXPECTED")
  end)
end)
`);
    }
    fs.writeFileSync(path.join(sourcePath, "reload_probe.tua"), `Log.info("PROBE_INITIAL")
local function run()
  Log.info("PROBE_CACHED")
end
return { run = run }
`);
    fs.writeFileSync(mainPath, `local logger = Log.scope("combat")
local function crash()
  local missing: any = nil
  print(missing.value)
end
function love.load(args)
  print("GAME_CONSOLE_READY", args[1])
  logger.info("loaded player", args[1])
  Log.setScopeLevel("combat", "debug")
  for _ = 1, 2 do
    logger.event("debug", "enemy.spawned", {
      enemyId = 42,
      health = 85,
      alive = true,
      player = args[1],
      position = { x = 12.5, y = 24 },
      tags = { "elite", "boss" },
    })
  end
  Log.setScopeLevel("combat")
  logger.event("debug", "filtered.event")
  logger.warn("fallback texture")
  logger.error("handled error")
  if args[1] == "custom" then
    love.errorhandler = function(message)
      print("CUSTOM_HANDLER_RECEIVED")
      print("Error: " .. debug.traceback(message, 2))
      return function()
        love.timer.sleep(0.01)
      end
    end
    crash()
  elseif args[1] == "fail" then
    crash()
  elseif args[1] == "reload" then
    local probe = require("reload_probe")
    local cached = probe.run
    local reported = false
    love.update = function()
      if not reported and probe.run ~= cached then
        reported = true
        cached()
        probe.run()
      end
    end
  end
end
`);
    return { mainPath, configPath };
  }
  if (process.env.TUA_REAL_SERVER_SUITE === "dialogue-project") {
    const example = path.resolve(__dirname, "../../../../examples/dialogue/project/src");
    for (const name of fs.readdirSync(example)) {
      if (name !== "main.tua") fs.copyFileSync(path.join(example,name),path.join(sourcePath,name));
    }
  }
  if (["dialogue-playtest", "dialogue-localization", "dialogue-voice-authoring", "dialogue-workflow"].includes(process.env.TUA_REAL_SERVER_SUITE)) {
    const example = path.resolve(__dirname, "../../../../examples/dialogue/playtest");
    fs.cpSync(path.join(example,"src"),sourcePath,{recursive:true});
    fs.copyFileSync(path.join(example,"tua.toml"),configPath);
    if (process.env.TUA_REAL_SERVER_SUITE === "dialogue-playtest") {
      fs.copyFileSync(path.resolve(__dirname, "../../../../examples/dialogue/showcase/src/assets/fonts/manrope.ttf"), path.join(sourcePath, "body.ttf"));
      fs.copyFileSync(path.resolve(__dirname, "../../../../examples/dialogue/showcase/src/assets/fonts/lora.ttf"), path.join(sourcePath, "dialogue-font.ttf"));
      fs.writeFileSync(path.join(sourcePath, "cast.tua"), 'return { Guide = { name = "Guide", font = "dialogue-font.ttf" } }\n');
      const scene = path.join(sourcePath, "scene.tdialogue");
      fs.writeFileSync(scene, fs.readFileSync(scene, "utf8").replace('@character Guide "Guide"', '@characters Cast "cast"').replace(/^Guide:/m, 'Cast.Guide:'));
      fs.appendFileSync(configPath, '\n[dialogue]\nfont = "body.ttf"\n');
    }
    if (["dialogue-localization", "dialogue-voice-authoring", "dialogue-workflow"].includes(process.env.TUA_REAL_SERVER_SUITE)) {
      const catalog = path.join(sourcePath,"locales/fr.lua");
      fs.writeFileSync(catalog,fs.readFileSync(catalog,"utf8").replace('      leave = "Partir.",\n',""));
      const voice = path.join(sourcePath, "guide.wav");
      fs.copyFileSync(path.resolve(__dirname, "../../../../examples/dialogue/showcase/src/assets/guide.wav"), voice);
      fs.writeFileSync(path.join(workspacePath, "dialogue-localization.json"), JSON.stringify({ schemaVersion: 1, associations: { "play.hello": { fr: { cue: "harbor.greeting", path: "src/guide.wav" } } }, reviewed: {} }, null, 2));
    }
    if (process.env.TUA_REAL_SERVER_SUITE === "dialogue-voice-authoring") {
      fs.writeFileSync(configPath, fs.readFileSync(configPath, "utf8").replace('target = "lua51"', 'target = "love11-luajit"'));
      fs.writeFileSync(path.join(sourcePath, "voice-cues.tua"), 'return audioSystem({ cues = { typed_greeting = { source = love.audio.newSource("guide.wav", "static") } } })\n');
      const scene = path.join(sourcePath, "scene.tdialogue");
      fs.writeFileSync(scene, fs.readFileSync(scene, "utf8").replace('@character Guide "Guide"', '@characters Cast "voice_cast"').replace(/^Guide:/m, 'Cast.Guide:'));
      fs.writeFileSync(path.join(sourcePath, "voice_cast.tua"), 'return { Guide = { name = "Guide", speech = Dialogue.speechProfile({ sampleSet = "guide.chatter", pitchMin = 0.9, pitchMax = 1.1, variation = 0, gain = 0.8, minCueInterval = 0.05, cadence = "character" }) } }\n');
      fs.writeFileSync(path.join(sourcePath, "story_alias.tua"), 'return require("story")\n');
      fs.writeFileSync(path.join(sourcePath, "arrival.tdialogue"), '@dialogue 1\n@characters Cast "voice_cast"\n[start]\n// @id arrival.hello\nCast.Guide: Welcome aboard. (end)\n');
      fs.appendFileSync(configPath, '\n[dialogue]\ncharacters = "voice_cast"\ncontext = "story"\n');
    }
    return { mainPath };
  }
  fs.mkdirSync(path.dirname(fontPath), { recursive: true });
  fs.copyFileSync(path.resolve(__dirname, "../../../../examples/love/love-full/game/assets/sniglet.otf"), fontPath);
  fs.writeFileSync(
    configPath,
    ['language = "luau"', 'source = "src"', 'out = "build"', 'main = "main.tua"', ""].join("\n"),
  );
  fs.writeFileSync(
    helperPath,
    [
      "local helper = {}",
      "",
      "---@param name string",
      "---@return string",
      "function helper.greet(name)",
      '  return "Hello, " .. name',
      "end",
      "",
      "return helper",
      "",
    ].join("\n"),
  );
  fs.writeFileSync(graphPath, [
    'local Position = ecs.component("Position", { x = "number" })',
    'local world = ecs.world()',
    'local entity = world:create()',
    'world:add(entity, Position, { x = 1 })',
    'local movement = ecs.system(world, { Position }, function(_, position, dt)',
    '  position.x += dt',
    'end)',
    'local bullets = objectPool({',
    '  create = function()',
    '    return { x = 0 }',
    '  end,',
    '  reset = function(item)',
    '    item.x = 0',
    '  end,',
    '  initial = 1,',
    '})',
    'local bullet = bullets:acquire()',
    'bullets:release(bullet)',
    'local EnemyEvents = signal()',
    'EnemyEvents:declare("enemy.hit", function(damage: number) end)',
    'EnemyEvents:on("enemy.hit", function(damage: number) end)',
    'EnemyEvents:emit("enemy.hit", 3)',
    'return { movement = movement, bullets = bullets, events = EnemyEvents }',
    '',
  ].join("\n"));
  fs.writeFileSync(hoverGlobalsPath, "function loadAssets()\n  return true\nend\n");
  fs.writeFileSync(hoverBridgePath, 'require("hover_globals")\n');
  fs.writeFileSync(hoverActionsPath, [
    'require("hover_bridge")',
    "local metadata = { health = 3 }",
    "local health = metadata.health",
    "local typo = metadata.healht",
    "local image = love.graphics.newCanvas(16, 16)",
    "local methodTypo = image:getWidht()",
    "loadAssets()",
    "",
  ].join("\n"));
  fs.writeFileSync(contractsPath, `export type Box<T> = { value: T }

export type Updatable = {
  --- advances the actor by one frame
  update: (self: Updatable, dt: number) -> (),
  draw: (self: Updatable) -> (),
}

return {}
`);
  fs.writeFileSync(actorsPath, `local Contracts = require("./contracts")
local Particle: Contracts.Updatable = {
  update = function(self, dt) end,
  draw = function(self) end,
}

return Particle
`);
  fs.writeFileSync(headerCompletionPath, `local Contracts = require("./contracts")
type GenericArgument = Contracts.Box<Contracts.Updatable>
type MethodOwner = Contracts.Updatable

return {}
`);
  fs.writeFileSync(
    genericPath,
    [
      "local function identity<T>(value: T): T",
      "  return value",
      "end",
      "",
      "return { identity = identity }",
      "",
    ].join("\n"),
  );
  fs.writeFileSync(genericClassPath, `export type BoxInstance<T> = {
  value: T,
  get: (self: BoxInstance<T>) -> T,
}

local function get<T>(self: BoxInstance<T>): T
  return self.value
end

local Box = {}

function Box.new<T>(value: T): BoxInstance<T>
  return { value = value, get = get }
end

export type NumberBoxInstance = BoxInstance<number>

local NumberBox = {}

function NumberBox.new(value: number): NumberBoxInstance
  return Box.new(value)
end

return {
  Box = Box,
  NumberBox = NumberBox,
}
`);
  fs.writeFileSync(protocolStubsPath, `local Contracts = require("./contracts")
local Actor: Contracts.Updatable = {
  update = function(self, dt) end,
}

return Actor
`);
  fs.writeFileSync(cyclicProtocolAPath, `export type A = {
  f: (self: A, value: B) -> (),
  next: (self: A) -> B,
}

export type B = {
  --- accepts the paired A record
  g: (self: B, value: A) -> (),
  previous: (self: B) -> A,
}

type Exports = { A: A, B: B }

local function types(): Exports
  error("declaration-only module")
end

return types()
`);
  fs.writeFileSync(cyclicProtocolBPath, `export type B = index<typeof(require("./cyclic_a")), "B">

type Exports = { B: B }

local function types(): Exports
  error("declaration-only module")
end

return types()
`);
  fs.writeFileSync(cyclicProtocolValuePath, `type A = index<typeof(require("./cyclic_a")), "A">
type B = index<typeof(require("./cyclic_b")), "B">

local function new(): A
  local a: A
  local b: B

  a = {
    f = function() end,
    next = function()
      return b
    end,
  }

  b = {
    g = function() end,
    previous = function()
      return a
    end,
  }

  return a
end

return { Value = { new = new } }
`);
  fs.writeFileSync(cyclicProtocolUsePath, `type B = index<typeof(require("./cyclic_b")), "B">
type A = index<typeof(require("./cyclic_a")), "A">
local ValueModule = require("./cyclic_value")
local a: A = ValueModule.Value.new()
local target: B = a:next()
local returned_a: A = target:previous()

local function consume(value: B, paired: A)
  value:g(paired)
end
`);
  fs.writeFileSync(
    mainPath,
    [
      'local Contracts = require("./contracts")',
      'local Generic = require("generic")',
      'local BoxModule = require("generic_class")',
      "type Player = {",
      "  health: number,",
      "  name: string,",
      "}",
      "",
      "local player: Player={health=100,name=\"Ada\"}",
      "local helper = require(\"helper\")",
      "local current_health = player.health",
      "local uppercase_name = string.upper(player.name)",
      "local greeting = helper.greet(player.name)",
      "local screen_width = love.graphics.getWidth()",
      "local score: Contracts.Box<number> = { value = 4 }",
      "local score_value = score.value",
      'local generic_text = Generic.identity("ready")',
      "local imported_box = BoxModule.Box.new(42)",
      "local typed_box: BoxModule.BoxInstance<number> = imported_box",
      "local specialized_box = BoxModule.NumberBox.new(42)",
      "local typed_specialized_box: BoxModule.NumberBoxInstance = specialized_box",
      "local imported_box_value: number = typed_box.value",
      "local imported_box_method: number = typed_box:get()",
      "local specialized_parent_value: number = typed_specialized_box.value",
      "local specialized_parent_method: number = typed_specialized_box:get()",
      "",
      "local function tick(value: Contracts.Updatable, dt: number)",
      "  value:update(dt)",
      "end",
      "",
      "return {",
      "  current_health = current_health,",
      "  uppercase_name = uppercase_name,",
      "  greeting = greeting,",
      "  screen_width = screen_width,",
      "  generic_text = generic_text,",
      "  imported_box_value = imported_box_value,",
      "  imported_box_method = imported_box_method,",
      "}",
      "",
    ].join("\n"),
  );

  const shaderGraphReference = path.join(sourcePath, "shader-graph-reference.luau");
  const shaderGraphWave = path.join(sourcePath, "wave.glsl");
  const shaderGraphMacro = path.join(sourcePath, "macro.glsl");
  const wave = fs.readFileSync(path.resolve(__dirname, "../../../../examples/features/src/assets/wave.glsl"), "utf8");
  fs.writeFileSync(shaderGraphWave, wave.replace(/\n/g, "\r\n"));
  fs.writeFileSync(shaderGraphMacro, "#define WAVE_GAIN(x) ((x) * 0.01)\n" +
    wave.replace("sin(uv.y * 20.0 + time) * 0.01", "WAVE_GAIN(sin(uv.y * 20.0 + time))"));
  if (["all", "shader-graph", "shader-preview"].includes(process.env.TUA_REAL_SERVER_SUITE || "all")) {
    for (const asset of ["player.png", "detail.png", "controls.glsl", "subgraphs.glsl"]) {
      fs.copyFileSync(path.resolve(__dirname, "../../../../examples/features/src/assets", asset), path.join(sourcePath, asset));
    }
  }
  fs.writeFileSync(shaderGraphReference,
    'local wave = love.graphics.newShader("wave.glsl")\nwave:send("time", 0)\nlocal macro = love.graphics.newShader("macro.glsl")\nreturn { wave, macro }\n');
  if (process.env.TUA_REAL_SERVER_SUITE === "shader-validation") {
    fs.appendFileSync(configPath, '\n[shaders]\nvalidate = "love"\ntargets = ["desktop", "gles"]\n');
    fs.copyFileSync(shaderGraphReference, path.join(sourcePath, "second-reference.tua"));
    fs.writeFileSync(shaderGraphMacro, "#ifdef GL_ES\n#define WAVE_GAIN(x) 0.02\n#else\n#define WAVE_GAIN(x) 0.01\n#endif\n" +
      wave.replace("sin(uv.y * 20.0 + time) * 0.01", "WAVE_GAIN(sin(uv.y * 20.0 + time))"));
  }
  if (process.env.TUA_TEST_SHADER_LOVE) {
    fs.mkdirSync(path.join(workspacePath, ".vscode"), { recursive: true });
    fs.writeFileSync(path.join(workspacePath, ".vscode", "settings.json"),
      JSON.stringify({ "tua.love.command": process.env.TUA_TEST_SHADER_LOVE }));
  }

  return {
    shaderGraphReference,
    shaderGraphWave,
    shaderGraphMacro,
    actorsPath,
    configPath,
    cyclicProtocolAPath,
    cyclicProtocolBPath,
    cyclicProtocolValuePath,
    cyclicProtocolUsePath,
    contractsPath,
    fontPath,
    genericPath,
    genericClassPath,
    graphPath,
    headerCompletionPath,
    helperPath,
    hoverActionsPath,
    hoverGlobalsPath,
    mainPath,
    protocolStubsPath,
    serverPath: process.env.TUA_REAL_SERVER_PATH,
  };
}

async function runSuites() {
  const selection = process.env.TUA_REAL_SERVER_SUITE || "all";
  const suites = selection === "all"
    ? ["all", "dialogue-formatting", "dialogue-authoring", "dialogue-reader", "dialogue-setup", "dialogue-graph-edit", "dialogue-control-authoring", "dialogue-entry-authoring", "dialogue-cast-authoring", "dialogue-voice-authoring", "dialogue-project", "dialogue-playtest", "dialogue-localization", "dialogue-workflow"]
    : [selection];
  const failures = [];
  for (const suite of suites) {
    process.env.TUA_REAL_SERVER_SUITE = suite;
    const attempts = process.env.CI === "true" ? 2 : 1;
    for (let attempt = 1; attempt <= attempts; attempt++) {
      try {
        await main();
        break;
      } catch (error) {
        console.error(error);
        if (attempt === attempts || error.constructor?.name !== "TestRunFailedError") {
          failures.push(new Error(`${suite}: ${error.message}`, { cause: error }));
          break;
        }
        console.warn(`Retrying native editor suite ${suite} in a fresh test profile after exit code ${error.code}.`);
      }
    }
  }
  if (failures.length) throw new AggregateError(failures, "Native extension suites failed");
}

runSuites().catch((error) => {
  console.error(error);
  process.exit(1);
});
