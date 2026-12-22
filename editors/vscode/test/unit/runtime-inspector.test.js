"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const net = require("node:net");
const { once } = require("node:events");
const { listen, MAX_FRAME, validSnapshot } = require("../../src/inspector/connection");
const { createLauncher } = require("../../src/inspector/launcher");
const { InspectorSessions } = require("../../src/inspector/sessions");
const { ActivityStore } = require("../../src/workspace/activity-store");
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
async function until(predicate) { for (let i = 0; i < 250; i++) { if (predicate()) return; await delay(20); } assert.fail("Timed out"); }
const snapshot = { version: 1, sequence: 1, objects: [{ id: 1, kind: "states", label: "Player", data: { current: "idle" } }] };

test("inspector authenticates loopback connections, handles partial frames and rejects oversized input", async t => {
  const received = [], statuses = [];
  const endpoint = await listen({ onSnapshot: value => received.push(value), onStatus: value => statuses.push(value) });
  t.after(() => endpoint.dispose());
  const bad = net.connect(endpoint.port, "127.0.0.1");
  bad.on("error", () => {});
  const rejected = once(bad, "close");
  bad.write(JSON.stringify({ type: "hello", version: 1, token: "wrong" }) + "\n");
  await rejected;
  assert.equal(received.length, 0);
  const client = net.connect(endpoint.port, "127.0.0.1");
  t.after(() => client.destroy());
  let commands = ""; client.on("data", chunk => { commands += chunk; });
  client.on("error", () => {});
  const hello = JSON.stringify({ type: "hello", version: 1, token: endpoint.token }) + "\n";
  client.write(hello.slice(0, 10)); client.write(hello.slice(10));
  client.write(JSON.stringify(snapshot) + "\n");
  await until(() => received.length === 1);
  assert.deepEqual(received[0], snapshot);
  endpoint.setInterval(1000);
  await until(() => commands.includes("interval 1000\n"));
  endpoint.pause(true); endpoint.refresh();
  await until(() => commands.includes("pause\n") && commands.includes("snapshot\n"));
  const closed = once(client, "close");
  client.write("x".repeat(MAX_FRAME + 1));
  await closed;
  assert(statuses.includes("connected"));
});

function fixture(t) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "tua-inspector-test-"));
  const output = path.join(root, "build"); fs.mkdirSync(output);
  fs.writeFileSync(path.join(output, "main.lua"), "-- original game");
  fs.writeFileSync(path.join(output, "conf.lua"), "-- original config");
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  return output;
}

test("development launcher leaves build output untouched and follows new hot-reload files", async t => {
  const output = fixture(t);
  const before = fs.readdirSync(output).map(name => [name, fs.readFileSync(path.join(output, name), "utf8")]);
  const launcher = createLauncher(output, "/extension/assets/inspector", { port: 1234, token: "a".repeat(64) }, { storeHistory: true, dialogueHistory: true });
  t.after(() => launcher.dispose());
  assert.notEqual(launcher.directory, output);
  assert.equal(path.basename(launcher.directory), path.basename(output), "preserve default save identity");
  assert(fs.lstatSync(path.join(launcher.directory, "main.lua")).isFile());
  assert.match(fs.readFileSync(path.join(launcher.directory, "conf.lua"), "utf8"), /storeHistory = true/);
  assert.match(fs.readFileSync(path.join(launcher.directory, "conf.lua"), "utf8"), /dialogueHistory = true/);
  fs.writeFileSync(path.join(output, "new.lua"), "return 42");
  await until(() => fs.existsSync(path.join(launcher.directory, "new.lua")));
  for (const [name, data] of before) assert.equal(fs.readFileSync(path.join(output, name), "utf8"), data);
  launcher.dispose();
  assert(fs.existsSync(path.join(output, "main.lua")));
});

test("inspection is opt-in, player launchers are independent, disabling keeps running game files", async t => {
  const output = fixture(t); const activity = new ActivityStore(); let enabled = false;
  const inspector = new InspectorSessions({ activity, enabled: () => enabled, assetsDirectory: "/extension/assets/inspector" });
  t.after(() => { inspector.dispose(); activity.dispose(); });
  const a = activity.begin({ title: "Host" }); const b = activity.begin({ title: "Client" });
  assert.equal(await inspector.launch(a, output), undefined);
  assert.equal(inspector.entries.size, 0);
  enabled = true;
  const first = await inspector.launch(a, output); const second = await inspector.launch(b, output);
  assert.notEqual(first, second);
  assert.notEqual(inspector.entries.get(a.id).connection.token, inspector.entries.get(b.id).connection.token);
  inspector.disconnectAll();
  assert(fs.existsSync(path.join(first, "main.lua")), "disabling inspection must not break running games");
  activity.finish(a, 0);
  assert(!fs.existsSync(first)); assert(fs.existsSync(second));
  activity.finish(b, 0); assert(!fs.existsSync(second));
});

test("Lua snapshots bound large/cyclic data without retaining dead objects or invoking metamethods", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local inspect = assert(loadfile(arg[1]))()
local live = {}
local value = { text = string.rep("x", 10000) }; value.self = value
setmetatable(value, { __pairs = function() error("metamethod invoked") end })
inspect.register("ecs", live, function() return value end)
do local gone = {}; inspect.register("states", gone, function() return {} end) end
collectgarbage("collect")
io.write(inspect.snapshot(), "\\n")
local keep = {}
for i = 1, 128 do
  local object = {}; keep[i] = object
  inspect.register("pools", object, function()
    local data = {}
    for j = 1, 128 do data[string.rep("k", 240) .. j] = string.rep("v", 1000) end
    return data
  end)
end
io.write(inspect.snapshot(), "\\n")`;
  const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector/snapshot.lua")], { input: script, encoding: "utf8", maxBuffer: 2 * 1024 * 1024 });
  assert.equal(result.status, 0, result.stderr);
  const [small, large] = result.stdout.trim().split("\n").map(line => JSON.parse(line));
  assert.equal(small.objects.length, 1);
  assert.equal(small.objects[0].data.self, "<cycle>");
  assert(small.objects[0].data.text.length < 250);
  assert.equal(large.truncated, true);
  assert.equal(validSnapshot(large), true, "truncation must preserve each object envelope so the connection stays valid");
  assert(Buffer.byteLength(JSON.stringify(large)) < MAX_FRAME);
});

test("store shim preserves returns, errors, notifications and collection without adding subscriptions", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local assets, runtime = arg[1], arg[2]
package.path = runtime .. "/?.lua;" .. package.path
local originalLoadfile = loadfile
loadfile = function(filename)
  if filename == assets .. "/transport.lua" then return function() return function() return function() end end end end
  return originalLoadfile(filename)
end
local now = 10
love = { timer = { getTime = function() return now end } }
local inspect = assert(loadfile(assets .. "/shim.lua"))(assets, 1, "token")
local create = require("tuastore")
assert(require("tuastore") == create, "requiring twice must not wrap twice")
local store = create({ score = 0, nested = { health = 10 } })
assert(#store._listeners == 0 and next(store._watchers) == nil)
local notifications, watches = 0, 0
local unsubscribe = store:subscribe(function() notifications = notifications + 1 end)
local unwatch = store:watch("score", function() watches = watches + 1 end)
local nextState = { score = 1, nested = { health = 10 } }
assert(store:set(nextState) == nextState)
assert(store:update(function(state) state.score = 2 end) == nextState)
local ok, err = pcall(function() store:update(function() error("original error") end) end)
assert(not ok and err:match("original error"))
assert(notifications == 2 and watches == 2)
assert(#store._listeners == 1 and #store._watchers.score == 1)
do local dead = create({}); dead:update(function() end) end
collectgarbage("collect")
now = 12
io.write(inspect.snapshot(), "\\n")
unsubscribe(); unwatch()
store:get().nested.health = 5
io.write(inspect.snapshot(), "\\n")`;
  const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector"), path.resolve(__dirname, "../../../../vendor/runtime")], { input: script, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  const [first, second] = result.stdout.trim().split("\n").map(line => JSON.parse(line));
  assert.equal(first.objects.length, 1, "collected stores must disappear");
  assert.equal(first.objects[0].kind, "stores");
  assert.deepEqual(first.objects[0].data.state, { score: 2, nested: { health: 10 } });
  assert.equal(first.objects[0].data.updates, 2);
  assert.equal(first.objects[0].data.secondsSinceUpdate, 2);
  assert.equal(first.objects[0].data.subscribers, 1);
  assert.equal(first.objects[0].data.watchers, 1);
  assert.equal(first.objects[0].data.history, undefined, "history remains opt-in");
  assert.equal(second.objects[0].data.subscribers, 0);
  assert.equal(second.objects[0].data.watchers, 0);
  assert.equal(second.objects[0].data.state.nested.health, 5);
  assert.equal(second.objects[0].data.updates, 2, "direct mutations are not successful API calls");
});

test("opt-in store history retains only bounded post-update copies", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local assets, runtime = arg[1], arg[2]
package.path = runtime .. '/?.lua;' .. package.path
local originalLoadfile = loadfile
loadfile = function(filename)
  if filename == assets .. '/transport.lua' then return function() return function() return function() end end end end
  return originalLoadfile(filename)
end
local inspect = assert(loadfile(assets .. '/shim.lua'))(assets, 1, 'token', { categories = { stores = true }, storeHistory = true })
local store = require('tuastore')({ score = 0 })
for i = 1, 25 do store:update(function(state) state.score = i end) end
store:set({ score = 26 })
store:get().score = 99
io.write(inspect.snapshot())`;
  const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector"), path.resolve(__dirname, "../../../../vendor/runtime")], { input: script, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  const data = JSON.parse(result.stdout).objects[0].data;
  assert.equal(data.state.score, 99);
  assert.equal(data.updates, 26);
  const history = Object.values(data.history).sort((a, b) => b.sequence - a.sequence);
  assert.equal(history.length, 20);
  assert.deepEqual([history[0].operation, history[0].sequence, history[0].state], ["set", 26, '{"score":26}']);
  assert.equal(history[19].sequence, 7);
  assert.equal(history[19].state, '{"score":7}');
});

test("pool inspection records bounded lifetime pressure without changing pool behavior", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local assets, runtime = arg[1], arg[2]
package.path = runtime .. '/?.lua;' .. package.path
local originalLoadfile = loadfile
loadfile = function(filename)
  if filename == assets .. '/transport.lua' then return function() return function() return function() end end end end
  return originalLoadfile(filename)
end
local inspect = assert(loadfile(assets .. '/shim.lua'))(assets, 1, 'token', { categories = { pools = true } })
local create = require('tuaobjectpool')
local pool = create({ create = function() return {} end, initial = 1 })
local a, b = pool:acquire(), pool:acquire()
assert(pool:activeCount() == 2 and pool:capacity() == 2)
assert(pool:release({}) == false)
assert(pool:release(a) == true)
assert(pool:release(a) == false)
io.write(inspect.snapshot(), '\\n')
pool:clear()
assert(pool:activeCount() == 0 and pool:release(b) == false)
io.write(inspect.snapshot(), '\\n')`;
  const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector"), path.resolve(__dirname, "../../../../vendor/runtime")], { input: script, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  const [first, second] = result.stdout.trim().split("\n").map(line => JSON.parse(line).objects[0].data);
  assert.deepEqual([first.active, first.available, first.capacity, first.highWater, first.failedReleases], [1, 1, 2, 2, 2]);
  assert.deepEqual([second.active, second.available, second.capacity, second.highWater, second.failedReleases], [0, 0, 0, 2, 3]);
});

test("behavior runner inspection bounds history and leaves runtime results intact", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local assets, runtime = arg[1], arg[2]
package.path = runtime .. '/?.lua;' .. package.path
local originalLoadfile = loadfile
loadfile = function(filename)
  if filename == assets .. '/transport.lua' then return function() return function() return function() end end end end
  return originalLoadfile(filename)
end
local inspect = assert(loadfile(assets .. '/shim.lua'))(assets, 1, 'token', { categories = { behaviors = true } })
local BehaviorTree = require('tuabehavior')
local tree = BehaviorTree.new(BehaviorTree.sequence({ BehaviorTree.wait(100) }))
local runner = tree:instance({})
for i = 1, 25 do assert(runner:update(0) == 'running') end
io.write(inspect.snapshot(), '\\n')
runner:reset()
io.write(inspect.snapshot(), '\\n')`;
  const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector"), path.resolve(__dirname, "../../../../vendor/runtime")], { input: script, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  const [running, reset] = result.stdout.trim().split("\n").map(line => JSON.parse(line).objects[0].data);
  assert.equal(running.ticks, 25);
  assert.equal(running.lastStatus, "running");
  assert.deepEqual(Object.values(running.active), ["0 · sequence", "0.0 · wait"]);
  assert.equal(Object.keys(running.history).length, 20);
  assert.equal(running.history["1"].tick, 25);
  assert.equal(Object.keys(reset.active).length, 0);
});

test("audio inspection samples buses and active cue records without changing playback", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local assets, runtime = arg[1], arg[2]
package.path = runtime .. '/?.lua;' .. package.path
local originalLoadfile = loadfile
loadfile = function(filename)
  if filename == assets .. '/transport.lua' then return function() return function() return function() end end end end
  return originalLoadfile(filename)
end
local inspect = assert(loadfile(assets .. '/shim.lua'))(assets, 1, 'token', { categories = { audio = true } })
local source = { playing = false }
function source:clone() return self end
function source:setPitch(value) self.pitch = value end
function source:setLooping(value) self.looping = value end
function source:play() self.playing = true end
function source:isPlaying() return self.playing end
function source:setVolume(value) self.volume = value end
function source:stop() self.playing = false end
local audio = require('tuaaudio')({ buses = { sfx = { parent = 'master', volume = 0.5 } },
  cues = { jump = { source = source, bus = 'sfx', priority = 3 } } })
local voice, result = audio:play('jump')
assert(result == 'started' and voice:isPlaying() and source.looping == false)
audio:update(0.01)
io.write(inspect.snapshot())`;
  const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector"), path.resolve(__dirname, "../../../../vendor/runtime")], { input: script, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  const objects = JSON.parse(result.stdout).objects;
  assert.equal(objects.length, 1);
  const audio = objects[0].data;
  assert.equal(audio.activeVoices, 1);
  assert.equal(audio.buses.sfx.gain, 0.5);
  assert.equal(audio.voices["1"].cue, "jump");
  assert.equal(audio.voices["1"].bus, "sfx");
});

test("collection options exclude disabled wrappers and preserve enabled store inspection", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local assets, runtime = arg[1], arg[2]
package.path = runtime .. '/?.lua;' .. package.path
local store = require('tuastore')
local pool = require('tuaobjectpool')
local machine = require('tuastatemachine').create
local dialogue = require('tuadialogue').new
local actionHandle = require('tuadialogue').actionHandle
local original = loadfile
loadfile = function(file)
 if file:match('transport.lua$') then return function() return function(_, _, _, interval) assert(interval == 1000); return function() end end end end
 return original(file)
end
local inspect = assert(loadfile(assets .. '/shim.lua'))(assets, 1, 'test', { categories = { stores = true }, updateInterval = 1000 })
assert(require('tuaobjectpool') == pool)
assert(require('tuastatemachine').create == machine)
assert(require('tuadialogue').new == dialogue)
assert(require('tuadialogue').actionHandle == actionHandle)
assert(require('tuastore') ~= store)
local keep = require('tuastore')({ health = 100 })
keep:update(function(value) value.health = 80 end)
io.write(inspect.snapshot())`;
  const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector"), path.resolve(__dirname, "../../../../vendor/runtime")], { input: script, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  const value = JSON.parse(result.stdout);
  assert.equal(value.objects.length, 1); assert.equal(value.objects[0].kind, "stores");
  assert.equal(value.objects[0].data.state.health, 80);
});

test("empty categories skip launchers and intervals are clamped", async t => {
  const { normalizeOptions } = require("../../src/inspector/options");
  assert.deepEqual(normalizeOptions({ categories: ["stores", "unknown", "stores"], updateInterval: 1 }), { categories: ["stores"], updateInterval: 100, storeHistory: false, dialogueHistory: false });
  assert.equal(normalizeOptions({ storeHistory: true }).storeHistory, true);
  assert.equal(normalizeOptions({ updateInterval: 999999 }).updateInterval, 10000);
  const activity = new ActivityStore();
  const inspector = new InspectorSessions({ activity, enabled: () => true, options: () => ({ categories: [] }) });
  t.after(() => { inspector.dispose(); activity.dispose(); });
  assert.equal(await inspector.launch(activity.begin({ title: "No categories" }), "/unused"), undefined);
  assert.equal(inspector.entries.size, 0);
});

test("signal history reuses bounded slots while preserving newest-first snapshot order", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local inspect = assert(loadfile(arg[1]))()
local bus = {}
inspect.register('signals', bus, function() return { listeners = {} } end)
for i = 1, 1000 do inspect.signal(bus, 'event' .. i) end
io.write(inspect.snapshot(), '\\n')
inspect.signal(bus, 'last')
io.write(inspect.snapshot(), '\\n')`;
  const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector/snapshot.lua")], { input: script, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  const [first, second] = result.stdout.trim().split("\n").map(JSON.parse).map(value => value.objects[0]);
  assert.equal(Object.keys(first.data.recent).length, 20);
  assert.equal(first.data.recent["1"].sequence, 1000);
  assert.equal(first.data.recent["20"].sequence, 981);
  assert.equal(second.data.recent["1"].name, "last");
  assert.equal(second.id, first.id);
});

test("dialogue sampling is redacted, passive, weakly retained and covers typed constructors", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local assets, runtime = arg[1], arg[2]
package.path = runtime .. "/?.lua;" .. package.path
local originalLoadfile = loadfile
loadfile = function(filename)
  if filename == assets .. "/transport.lua" then
    return function() return function() return function() end end end
  end
  return originalLoadfile(filename)
end
local inspect = assert(loadfile(assets .. "/shim.lua"))(assets, 1, "token", { categories = { dialogues = true }, dialogueHistory = true })
local Dialogue = require("tuadialogue")
local create = Dialogue.new
assert(require("tuadialogue").new == create)
local player = Dialogue.new({
  schemaVersion = 9,
  documentId = "test",
  entry = "wait",
  nodes = {
    wait = { kind = "wait", duration = 10, next = "line" },
    line = { kind = "line", text = "SECRET dialogue text", next = "done" },
    done = { kind = "end" },
  },
})
player:start()
player:update(2, false)
player.snapshot = function() error("inspector must not copy full snapshots") end
player.facts = setmetatable({}, { __index = function() error("must not read facts") end })
io.write(inspect.snapshot(), "\\n")
player:update(8, false)
io.write(inspect.snapshot(), "\\n")
player:cancel()
io.write(inspect.snapshot(), "\\n")
player:dispose()
io.write(inspect.snapshot(), "\\n")
player = nil
collectgarbage("collect")
collectgarbage("collect")
io.write(inspect.snapshot(), "\\n")
local shape = require("tuasave_shape").register({}, {}, function(value) return value end)
local events = Dialogue.events({ noticed = shape })
local eventPlayer = events.new({
  schemaVersion = 5,
  events = events,
  entry = "done",
  nodes = { done = { kind = "end" } },
})
local context = Dialogue.context({ facts = shape, locals = shape })
local contextPlayer = context.new(
  {
    schemaVersion = 9,
    context = context,
    bindings = {},
    entry = "done",
    nodes = { done = { kind = "end" } },
  },
  {}
)
local actions = Dialogue.actions({ reward = { payload = shape, effect = "presentation" } })
local handle = Dialogue.actionHandle()
local actionPlayer = actions.new({
  schemaVersion = 9,
  documentId = "actions",
  actions = actions,
  entry = "act",
  nodes = {
    act = {
      kind = "action",
      id = "reward.id",
      name = "reward",
      payload = { secret = "SECRET payload" },
      success = "done",
      failure = "done",
    },
    done = { kind = "end" },
  },
}, { handlers = { reward = function() return handle end } })
actionPlayer:start()
io.write(inspect.snapshot(), "\\n")
actionPlayer:runAction()
io.write(inspect.snapshot(), "\\n")
handle:cancel()
actionPlayer:runAction()
io.write(inspect.snapshot(), "\\n")
assert(eventPlayer and contextPlayer)
`;
  const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector"), path.resolve(__dirname, "../../../../vendor/runtime")], { input: script, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  assert.doesNotMatch(result.stdout, /SECRET|facts|payload|message/);
  const frames = result.stdout.trim().split("\n").map(JSON.parse);
  assert.deepEqual(frames[0].objects[0].data.wait, { duration: 10, elapsed: 2, remaining: 8 });
  assert.equal(frames[1].objects[0].data.state, "awaiting_advance");
  assert.equal(frames[2].objects[0].data.state, "cancelled");
  assert.equal(frames[3].objects[0].data.state, "disposed");
  assert.equal(frames[4].objects.length, 0);
  assert.equal(frames[5].objects.length, 4);
  const action = frames[5].objects.find(object => object.data.action)?.data.action;
  assert.deepEqual(action, { id: "reward.id", name: "reward", handleAttached: false });
  assert.equal(frames[6].objects.find(object => object.data.action)?.data.action.handleAttached, true);
  assert.equal(frames[6].objects.find(object => object.data.action)?.data.action.handleId,
    frames[6].objects.find(object => object.data.actionHandle)?.data.handleId);
  assert.equal(frames[6].objects.find(object => object.data.action)?.data.history["1"].handleId,
    frames[6].objects.find(object => object.data.actionHandle)?.data.handleId);
  assert.equal(frames[7].objects.find(object => object.data.state === "faulted").data.issueCode, "action_cancelled");
});

test("dialogue sampled history is bounded, coalesces unchanged samples and releases players", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local assets, runtime = arg[1], arg[2]
package.path = runtime .. "/?.lua;" .. package.path
local originalLoadfile = loadfile
loadfile = function(filename)
  if filename == assets .. "/transport.lua" then
    return function() return function() return function() end end end
  end
  return originalLoadfile(filename)
end
local inspect = assert(loadfile(assets .. "/shim.lua"))(assets, 1, "token", {
  categories = { dialogues = true },
  dialogueHistory = arg[3] == "on",
})
local Dialogue = require("tuadialogue")
local longId = string.rep("n", 5000)
local player = Dialogue.new({
  schemaVersion = 9,
  entry = longId,
  nodes = {
    [longId] = { kind = "wait", duration = 100, next = "done" },
    done = { kind = "end" },
  },
})
player:start()
inspect.snapshot()
player:update(1, false)
io.write(inspect.snapshot(), "\\n")
for index = 1, 24 do
  player:start()
  inspect.snapshot()
end
io.write(inspect.snapshot(), "\\n")
player:cancel()
io.write(inspect.snapshot(), "\\n")
player = nil
collectgarbage("collect")
collectgarbage("collect")
io.write(inspect.snapshot(), "\\n")
`;
  for (const setting of ["off", "on"]) {
    const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector"), path.resolve(__dirname, "../../../../vendor/runtime"), setting], { input: script, encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    const frames = result.stdout.trim().split("\n").map(JSON.parse);
    const first = frames[0].objects[0].data;
    const repeated = frames[1].objects[0].data;
    if (setting === "on") {
      assert.equal(first.sampledChanges, 1, "elapsed wait time does not add history entries");
      assert.equal(repeated.sampledChanges, 25);
      assert.equal(Object.keys(repeated.history).length, 20);
      assert.equal(repeated.history["1"].sequence, 25);
      assert.equal(repeated.history["20"].sequence, 6);
      assert.equal(repeated.history["1"].nodeId.length, 240);
      assert.equal(repeated.history["1"].truncated, true);
      assert.equal(frames[2].objects[0].data.history["1"].state, "cancelled");
    } else {
      assert.equal(first.history, undefined);
      assert.equal(repeated.sampledChanges, undefined);
    }
    assert.equal(frames[3].objects.length, 0, "history must not retain the player");
  }
});

test("action diagnostics count ignored settlements, preserve validation and do not retain callback cycles", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local assets, runtime = arg[1], arg[2]
package.path = runtime .. "/?.lua;" .. package.path
local originalLoadfile = loadfile
loadfile = function(filename)
  if filename == assets .. "/transport.lua" then
    return function() return function() return function() end end end
  end
  return originalLoadfile(filename)
end
local inspect = assert(loadfile(assets .. "/shim.lua"))(assets, 1, "token", { categories = { dialogues = true } })
local Dialogue = require("tuadialogue")
local factory = Dialogue.actionHandle
assert(require("tuadialogue").actionHandle == factory)
local cancellations = 0
local cancelled
cancelled = Dialogue.actionHandle({
  cancel = function()
    cancellations = cancellations + 1
    assert(not cancelled:resolve(true))
    error("SECRET cancellation message")
  end,
})
assert(cancelled:cancel())
assert(not cancelled:cancel())
assert(cancellations == 1)
assert(not cancelled:reject("SECRET rejected value"))
assert(not pcall(function() cancelled:resolve("invalid") end))
cancelled.snapshot = function() error("must not invoke a replaced snapshot") end
local resolved = Dialogue.actionHandle()
assert(resolved:resolve(false))
assert(not resolved:resolve(true))
assert(not resolved:reject("SECRET duplicate"))
local rejected = Dialogue.actionHandle()
assert(rejected:reject("SECRET failure"))
assert(not rejected:resolve(true))
io.write(inspect.snapshot(), "\\n")
local function cycle()
  local handle
  handle = Dialogue.actionHandle({ cancel = function() assert(handle) end })
  return setmetatable({ handle }, { __mode = "v" })
end
local weak = cycle()
collectgarbage("collect")
collectgarbage("collect")
assert(weak[1] == nil)
io.write(inspect.snapshot(), "\\n")
cancelled, resolved, rejected = nil, nil, nil
collectgarbage("collect")
collectgarbage("collect")
io.write(inspect.snapshot(), "\\n")
`;
  const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector"), path.resolve(__dirname, "../../../../vendor/runtime")], { input: script, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  assert.doesNotMatch(result.stdout, /SECRET|payload|cancellationError/);
  const frames = result.stdout.trim().split("\n").map(JSON.parse);
  const status = value => frames[0].objects.find(object => object.data.status === value).data;
  assert.equal(status("cancelled").ignoredResolve, 1, "invalid arguments still raise instead of counting as ignored");
  assert.equal(status("cancelled").ignoredReject, 1);
  assert.equal(status("cancelled").ignoredAfterCancel, 2);
  assert.equal(status("cancelled").cancellationFailed, true);
  assert.equal(status("resolved").ignoredAfterCancel, 0);
  assert.equal(status("resolved").ignoredResolve, 1);
  assert.equal(status("resolved").ignoredReject, 1);
  assert.equal(status("rejected").ignoredResolve, 1);
  assert.equal(frames[1].objects.length, 3);
  assert.equal(frames[2].objects.length, 0);
});

test("dialogue translation inspection reads bounded runtime provenance without resolving again", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const result = spawnSync(lua, [path.resolve(__dirname, "../fixtures/dialogue-inspector-localization.lua"),
    path.resolve(__dirname, "../../assets/inspector"), path.resolve(__dirname, "../../../../vendor/runtime")], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr || result.stdout);
  assert.match(result.stdout, /dialogue localization inspection passed/);
});

test("resource managers expose loaded owners without acquiring or retaining assets", t => {
  const { spawnSync } = require("node:child_process");
  const lua = ["lua", "luajit"].find(command => spawnSync(command, ["-v"]).status === 0);
  if (!lua) return t.skip("Lua interpreter unavailable");
  const script = `local assets, runtime = arg[1], arg[2]
package.path = runtime .. '/?.lua;' .. package.path
local original = loadfile
loadfile = function(file)
  if file:match('transport.lua$') then return function() return function() return function() end end end end
  return original(file)
end
local inspect = assert(loadfile(assets .. '/shim.lua'))(assets, 1, 'test', { categories = { resources = true } })
local loads, releases = 0, 0
love = {
  filesystem = {
    getDirectoryItems = function() return { 'player.png' } end,
    getInfo = function(path, filter)
      if path == 'assets' then return { type = 'directory' } end
      if not filter then return { type = 'file' } end
    end,
  },
  graphics = { newImage = function()
    loads = loads + 1
    return { release = function() releases = releases + 1 end }
  end },
}
local root = require('tuaassets').open('assets')
local scope = require('tuascope').new()
local view = root:scope(scope, 'Level')
local image = view.player
assert(loads == 1)
io.write(inspect.snapshot(), '\\n')
assert(loads == 1 and releases == 0)
scope:close()
assert(releases == 1)
root:close()
io.write(inspect.snapshot(), '\\n')
root, view, scope, image = nil, nil, nil, nil
collectgarbage('collect')
io.write(inspect.snapshot())
`;
  const result = spawnSync(lua, ["-", path.resolve(__dirname, "../../assets/inspector"), path.resolve(__dirname, "../../../../vendor/runtime")], { input: script, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  const [held, closed, collected] = result.stdout.trim().split("\n").map(JSON.parse);
  const data = held.objects[0].data;
  assert.equal(data.resources["1"].path, "assets/player.png");
  assert.equal(data.resources["1"].owners, 1);
  assert.equal(data.resources["1"].ownerNames["1"], "Level");
  assert.equal(closed.objects[0].data.closed, true);
  assert.equal(collected.objects.length, 0);
});
