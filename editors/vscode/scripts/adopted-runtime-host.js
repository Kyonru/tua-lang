"use strict";

// Actual native-emitted game, original authored source maps, opt-in
// development launchers, and ordinary .love archive in a stock host.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawn, spawnSync } = require("node:child_process");
const { pathToFileURL } = require("node:url");
const { ActivityStore } = require("../src/workspace/activity-store");
const { InspectorSessions } = require("../src/inspector/sessions");
const { causalTraceNodes } = require("../src/inspector/causal-trace");
const { RuntimeOrigins } = require("../src/inspector/origins");
const { createProfileLauncher } = require("../src/profiler/launcher");
// These path/report helpers are also used outside the extension host.
const Module = require("node:module");
const originalLoad = Module._load;
Module._load = function (name, ...args) {
  return name === "vscode" ? {} : originalLoad.call(this, name, ...args);
};
const { parseReport, buildProfileModel } = require("../src/profiler/model");
const { loadSourceMapForGeneratedPath, loadSourceMapsFromDirectory } = require("../src/editor/source-maps");
Module._load = originalLoad;

const source = `local Position = ECS.component("Position", { x = "number", y = "number" })
local world = ECS.world()
world:add(world:create(), Position, { x = 2, y = 3 })
local movement = ECS.system(world, { Position }, function(_, position, dt)
  position.x += dt
end)
local game = store({ score = 0 })
local trace = store({
  inspectionKind = "causal-trace/v1",
  epoch = 1,
  enabled = true,
  overwritten = 0,
  events = {
    {
      sequence = 1,
      attackId = 1,
      parentId = 0,
      rootId = 1,
      phase = "processing",
      reason = "primary",
    },
    {
      sequence = 2,
      attackId = 2,
      parentId = 1,
      rootId = 1,
      phase = "suppressed",
      reason = "root_limit",
    },
  },
})
local watcherCalls = 0
local stopWatching = game:watch("score", function(current, previous, state)
  assert(current == previous + 1 and current == state.score)
  watcherCalls += 1
end)
local elapsed = 0
function love.load(args, unfilteredArgs)
  assert(args[1] == "qualification")
  assert(unfilteredArgs[#unfilteredArgs] == "qualification")
  local expected = os.getenv("TUA_TEST_OPENGL_DEVICE")
  if expected then
    local _, _, _, device = love.graphics.getRendererInfo()
    assert(string.find(device, expected, 1, true), device)
  end
end
function love.update(dt)
  movement:update(dt)
  game:update(function(state)
    state.score += 1
  end)
  if game:revision() == 1 then
    stopWatching()
  end
  -- Keep authored Lua on the stack through at least two 10 ms samples
  -- even when the host spends most of each frame presenting or sleeping.
  local sampleUntil = os.clock() + 0.025
  local sum = 0
  repeat
    for i = 1, 400000 do
      sum += i
    end
  until os.clock() >= sampleUntil
  assert(sum > 0)
  elapsed += dt
  if elapsed >= 1.6 then
    assert(game:get().score > 1)
    assert(watcherCalls == 1 and trace:get().epoch == 1)
    local marker = os.getenv("TUA_FUSED_RUNTIME_MARKER")
    if marker then
      local output = io.open(marker, "w")
      assert(output)
      local written = output:write("ADOPTED_RUNTIME_PASS")
      assert(written)
      local closed = output:close()
      assert(closed)
    end
    print("ADOPTED_RUNTIME_PASS")
    love.event.quit()
  end
end
jit.off(love.update, true)
function love.draw()
  love.graphics.print(tostring(game:get().score), 4, 4)
end
`;
const conf = `function love.conf(t)
  t.window.width = 160
  t.window.height = 120
  t.modules.audio = false
end
`;
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
const lua = process.env.TUA_BIN || path.resolve(__dirname, "../../../target/release/tua");
const love = process.env.TUA_LOVE || "/Applications/love.app/Contents/MacOS/love";

function command(command, args, cwd, env = process.env) {
  const result = spawnSync(command, args, { cwd, env, encoding: "utf8", timeout: 45000 });
  assert.equal(result.status, 0, result.stderr || result.stdout || result.error?.message);
  return result.stdout;
}

function archiveMembers(archive, root) {
  const python = process.platform === "win32" ? "python" : "python3";
  const list = `import json
import sys
from zipfile import ZipFile

with ZipFile(sys.argv[1]) as archive:
    print(json.dumps(archive.namelist()))
`;
  return JSON.parse(command(python, ["-c", list, archive], root));
}

function verifyFusedRuntime(root, distribution) {
  const target = { win32: "windows", darwin: "macos" }[process.platform];
  assert(target, "Fused qualification requires Windows or macOS");
  const name = "adopted-host";
  command(lua, ["package", "--target", target, "--love", distribution, "--name", name], root);
  const output = path.join(root, "dist", target);
  const executable = target === "windows"
    ? path.join(output, name, `${name}.exe`)
    : path.join(output, `${name}.app`, "Contents", "MacOS", "love");
  if (target === "macos") {
    command("codesign", ["--verify", "--deep", "--strict", path.join(output, `${name}.app`)], root);
  }
  const marker = path.join(root, "fused-runtime-marker.txt");
  command(executable, ["qualification"], root, { ...process.env, TUA_FUSED_RUNTIME_MARKER: marker });
  assert.equal(fs.readFileSync(marker, "utf8"), "ADOPTED_RUNTIME_PASS");
  return target;
}

function launch(directory, root) {
  let logs = "";
  const child = spawn(love, [directory, "qualification"], { cwd: root, stdio: ["ignore", "pipe", "pipe"] });
  child.stdout.on("data", data => { logs += data; });
  child.stderr.on("data", data => { logs += data; });
  const finished = new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("close", code => resolve({ code, logs }));
  });
  return { child, finished, logs: () => logs };
}

async function until(predicate, running, label) {
  for (let attempt = 0; attempt < 200; attempt++) {
    if (predicate()) return;
    if (running.child.exitCode !== null) throw new Error(label + ": " + running.logs());
    await sleep(40);
  }
  throw new Error(label + " timed out: " + running.logs());
}

async function main() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "tua-adopted-runtime-"));
  const activity = new ActivityStore();
  const origins = new RuntimeOrigins(loadSourceMapForGeneratedPath);
  const inspector = new InspectorSessions({
    activity, enabled: () => true,
    assetsDirectory: path.resolve(__dirname, "../assets/inspector"),
    describeObject: (entry, item) => origins.describe(entry, item),
    options: () => ({ updateInterval: 100 }),
    reportError: message => { throw Error(message); },
  });
  let running, profile;
  try {
    const src = path.join(root, "src");
    fs.mkdirSync(src);
    const authored = path.join(src, "main.luau");
    fs.writeFileSync(authored, source);
    fs.writeFileSync(path.join(src, "conf.tua"), conf);
    fs.writeFileSync(path.join(root, "tua.toml"),
      'language = "luau"\nsource = "src"\nout = "build"\nmain = "main.luau"\ntarget = "love11-luajit"\nemit_maps = true\n');
    command(lua, ["fmt"], root);
    command(lua, ["fmt", "--check"], root);
    command(lua, ["check"], root);
    command(lua, ["build"], root);
    const build = path.join(root, "build");
    const generated = path.join(build, "main.lua");
    const original = fs.readFileSync(generated);
    assert(!original.includes("position.x +="));

    const session = activity.begin({ title: "Native", kind: "run", cwd: root });
    const directory = await inspector.launch(session, build);
    assert(directory);
    running = launch(directory, root);
    const entry = inspector.entries.get(session.id);
    const object = (kind, name) => entry.snapshot?.objects.find(value => value.kind === kind && value.origin?.name === name);
    await until(() => object("stores", "game")?.data?.state?.score > 1 && object("ecs", "world") && object("stores", "trace"),
      running, "mapped live objects and Store updates");
    const game = object("stores", "game");
    const trace = object("stores", "trace");
    assert(game.data.updates > 1);
    assert.equal(game.data.watchers, 0);
    const causal = causalTraceNodes(trace.data.state, "adopted-native");
    assert.equal(causal.children[0].description, "2 attacks · 1 suppressed");
    assert.equal(causal.children[0].children[0].children[1].children[0].label, "suppressed: root_limit");
    for (const item of [game, object("ecs", "world"), trace]) {
      assert.equal(fs.realpathSync(item.origin.path), fs.realpathSync(authored));
      assert.equal(item.origin.generated, false);
    }
    let completed = await running.finished;
    assert.equal(completed.code, 0, completed.logs);
    assert.match(completed.logs, /ADOPTED_RUNTIME_PASS/);
    activity.finish(session, completed.code);
    assert(!fs.existsSync(directory));

    profile = createProfileLauncher(build, path.resolve(__dirname, "../assets/profiler/shim.lua"), 0.5, ["ecs"]);
    running = launch(profile.directory, root);
    await until(() => fs.existsSync(profile.reportPath), running, "profile report");
    const report = parseReport(fs.readFileSync(profile.reportPath, "utf8"));
    const model = buildProfileModel(report, loadSourceMapsFromDirectory(build), build);
    assert(report.sampleCount > 0);
    const authoredUrl = pathToFileURL(authored).href;
    assert(model.cpuProfile?.nodes.some(node => node.callFrame.url === authoredUrl),
      JSON.stringify({ expectedSource: authoredUrl, frameCount: report.frameCount, sampleCount: report.sampleCount,
        stacks: report.stacks.slice(0, 12), sampledSources: model.cpuProfile?.nodes.slice(0, 36).map(node => node.callFrame.url) }));
    assert(model.traces.some(trace => trace.kind === "ecs" && trace.source &&
      path.relative(authored, trace.source.sourcePath) === ""));
    completed = await running.finished;
    assert.equal(completed.code, 0, completed.logs);
    assert.deepEqual(fs.readFileSync(generated), original);
    profile.dispose();
    profile = undefined;

    command(lua, ["package", "--target", "love", "--name", "adopted-host"], root);
    const archives = fs.readdirSync(path.join(root, "dist")).filter(name => name.endsWith(".love"));
    assert.equal(archives.length, 1);
    const archive = path.join(root, "dist", archives[0]);
    const members = archiveMembers(archive, root);
    assert(members.includes("main.lua") && members.includes("tuaecs.lua") && members.includes("tuastore.lua"));
    assert(!members.some(name => /\.(?:tua|luau|map(?:\.json)?)$|inspector|profiler|tuahotreload/u.test(name)));
    const archiveOutput = command(love, [archive, "qualification"], root);
    assert.match(archiveOutput, /ADOPTED_RUNTIME_PASS/);
    const distribution = process.env.TUA_TEST_LOVE_DISTRIBUTION;
    const fusedTarget = distribution ? verifyFusedRuntime(root, distribution) : undefined;
    console.log(JSON.stringify({ status: "pass", frames: report.frameCount, samples: report.sampleCount,
      mappedRuntimeOrigins: ["game", "world", "trace"], causalTrace: "2 attacks, 1 suppressed",
      archive: archives[0], sourceSuffix: ".luau", fusedTarget }));
  } finally {
    if (running?.child.exitCode === null) running.child.kill();
    if (running) await running.finished.catch(() => {});
    profile?.dispose();
    inspector.dispose();
    activity.dispose();
    if (process.env.TUA_TEST_KEEP_TEMP === "1") console.log("Retained fixture:", root);
    else fs.rmSync(root, { recursive: true, force: true });
  }
}
main().catch(error => { console.error(error); process.exitCode = 1; });
