"use strict";
// Run against the built playground in a private copy. Drive the actual LÖVE
// event queue and the editor's loopback commands without OS input automation.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawn } = require("node:child_process");
const { ActivityStore } = require("../src/workspace/activity-store");
const { InspectorSessions } = require("../src/inspector/sessions");
const { RuntimeOrigins } = require("../src/inspector/origins");
// The source-map reader imports project-layout, which also exports VS Code commands.
const Module = require("node:module");
const load = Module._load;
Module._load = function(id, ...args) {
  return id === "vscode" ? {} : load.call(this, id, ...args);
};
const { loadSourceMapForGeneratedPath } = require("../src/editor/source-maps");
Module._load = load;
const { layoutGroup, findLayout } = require("../src/inspector/layout");

const temp = fs.mkdtempSync(path.join(os.tmpdir(), "tua-layout-inspector-"));
const project = path.resolve(__dirname, "../../../examples/framework/layout-playground");
const output = path.join(temp, "build");
const activity = new ActivityStore();
const origins = new RuntimeOrigins(loadSourceMapForGeneratedPath);
const inspector = new InspectorSessions({
  capture: entry => origins.capture(entry),
  describeObject: (entry, object) => origins.describe(entry, object),
  activity, enabled: () => false, options: () => ({ categories: [], updateInterval: 100 }),
  assetsDirectory: path.resolve(__dirname, "../assets/inspector"),
});
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
let game, logs = "";
async function main() {
  fs.cpSync(path.join(project, "build"), output, { recursive: true });
  fs.cpSync(path.join(project, "src"), path.join(temp, "src"), { recursive: true });
  fs.appendFileSync(path.join(output, "conf.lua"), "\nlocal configure = love.conf\nfunction love.conf(t) configure(t) t.window.visible = false end\n");
  const source = path.join(output, "main.lua");
  const main = fs.readFileSync(source, "utf8");
  const at = main.lastIndexOf("\nreturn ");
  assert(at > 0);
  fs.writeFileSync(source, main.slice(0, at) + `
local update = love.update
local phase = 0
local function tap(key)
  love.event.push("keypressed", key, key, false)
  love.event.push("keyreleased", key, key)
end
function love.update(dt)
  update(dt)
  if phase == 0 then
    tap("d")
    phase = 1
  elseif phase == 1 and love.filesystem.getInfo("pick.test") then
    assert(not report, "guides must be off")
    local x, y = destination.bounds:center()
    love.event.push("mousepressed", x, y, 1, false, 1)
    love.event.push("mousereleased", x, y, 1, false, 1)
    phase = 2
  elseif phase == 2 then
    assert(not controls:pressed("press"), "picker leaked into game input")
    if love.filesystem.getInfo("widen.test") then
      tap("right")
      phase = 3
    end
  elseif phase == 3 then
    if width < 432 then
      tap("right")
    elseif love.filesystem.getInfo("quit.test") and image.bounds.width == 124 then
      love.event.quit()
    end
  end
end
` + main.slice(at));
  // The appended driver leaves every original constructor on its mapped line.
  const map = JSON.parse(fs.readFileSync(source + ".map.json", "utf8"));
  map.generatedHash = require("node:crypto").createHash("sha256").update(fs.readFileSync(source)).digest("hex");
  fs.writeFileSync(source + ".map.json", JSON.stringify(map));
  for (const file of ["main.lua", "tualayout.lua"]) {
    assert.doesNotMatch(fs.readFileSync(path.join(output, file), "utf8"), /tryWidth|activeChange|reloadStamp/);
  }
  const session = activity.begin({ title: "Layout", cwd: temp });
  assert.equal(await inspector.launch(session, output), undefined);
  const launch = await inspector.launch(session, output, true);
  const entry = inspector.entries.get(session.id);
  game = spawn(process.env.TUA_LOVE || "/Applications/love.app/Contents/MacOS/love", [launch], { cwd: temp });
  game.on("error", error => { logs += String(error); });
  game.stdout.on("data", chunk => { logs += chunk; });
  game.stderr.on("data", chunk => { logs += chunk; });
  const sample = () => entry.snapshot?.layouts;
  async function until(label, condition) {
    for (let i = 0; i < 200; i++) {
      if (condition()) return;
      if (game.exitCode != null) break;
      await sleep(40);
    }
    throw new Error(label + ": " + entry.status + " " + JSON.stringify([...sample()?.rows?.values() || []]) + logs);
  }
  await until("root", () => sample()?.rows.size === 1);
  const root = [...sample().rows.values()][0];
  assert.equal(root.origin?.name, "card");
  assert.equal(root.origin.generated, false);
  const lookup = await inspector.locate(entry);
  const match = lookup.sample.catalogue.find(item => item.origin?.name === "destination");
  assert(match && !lookup.sample.searchLimited);
  entry.connection.layout("select", match.id);
  await until("select collapsed", () => sample()?.selected === match.id && sample()?.rows.size === 3);
  entry.connection.layout("select", root.id);
  await until("card size", () => sample()?.detail?.width?.required === 432);
  assert.equal(sample().detail.width.shortfall, 64);
  assert.equal(entry.connection.layout("gap", root.id, -1), false);
  const gap = sample().detail.gap;
  entry.connection.layout("gap", root.id, gap + 4);
  entry.connection.layout("padding", root.id, 7);
  await until("group trial", () => sample()?.detail?.gap === gap + 4 && sample().detail.top === 7);
  assert.equal(sample().detail.inner.width, sample().detail.target.width - 14);
  entry.connection.layout("reset", root.id);
  await until("group reset", () => !sample()?.detail?.changes && sample()?.detail?.gap === gap);
  entry.connection.layout("open", root.id);
  await until("expand", () => sample()?.rows.size === 3);
  const destination = [...sample().rows.values()].find(row => row.origin?.name === "destination");
  assert(destination);
  entry.connection.layout("close", root.id);
  await until("collapse", () => sample()?.rows.size === 1);
  entry.connection.layout("pick");
  await until("picker", () => sample()?.picking);
  fs.writeFileSync(path.join(output, "pick.test"), "");
  await until("selection", () => sample()?.selected === destination.id);
  const data = sample().detail;
  assert.deepEqual([data.minWidth, data.availableWidth, data.overflowX], [260, 196, 64]);
  assert.equal(data.presented.width, 260);
  const selection = findLayout(layoutGroup(entry, "test"), destination.id);
  assert.match(selection.description, /^W \+64 px/);
  assert.equal(selection.children[0].label, "Width +64 px");
  assert.equal(selection.children[0].description, "260 min · 196 free");
  assert(selection.origin.path.endsWith("src/main.tua"));
  assert.equal(selection.children[1].label, "Creation site");
  assert.equal(selection.children[2].label, "Box model");
  entry.connection.layout("guides", 255);
  await until("all guides", () => sample()?.guides === 255);
  fs.writeFileSync(path.join(output, "widen.test"), "");
  await until("resize", () => sample()?.detail?.availableWidth === 260);
  assert.equal(sample().detail.overflowX, 0);
  assert.equal(sample().rows.get(root.id).width, 432);
  const image = [...sample().rows.values()].find(row => row.origin?.name === "image");
  entry.connection.layout("select", image.id);
  await until("image", () => sample()?.selected === image.id);
  assert.equal(entry.connection.layout("width", image.id, -1), false);
  entry.connection.layout("width", image.id, 144);
  await until("temporary width", () => sample()?.detail?.temporary === 144 && sample().rows.get(image.id).width === 144);
  assert.equal(sample().detail.original, 124);
  entry.connection.layout("reset", image.id);
  await until("restored", () => sample()?.detail?.temporary == null && sample().rows.get(image.id).width === 124);
  entry.connection.layout("clear");
  await until("clear", () => !sample()?.selected);
  entry.connection.layout("select", image.id);
  await until("reselect", () => sample()?.selected === image.id);
  entry.connection.layout("width", image.id, 100);
  await until("second trial", () => sample()?.detail?.temporary === 100);
  entry.connection.stop();
  await until("disconnect", () => entry.status === "disconnected");
  fs.writeFileSync(path.join(output, "quit.test"), "");
  await until("exit", () => game.exitCode === 0);
  console.log("Layout inspector passed: source maps, lazy expansion, picking, 260/196/64 px, resize, trial, reset and disconnect");
}
main().catch(error => { console.error(error); process.exitCode = 1; }).finally(() => {
  if (game && game.exitCode == null) game.kill();
  inspector.dispose();
  activity.dispose();
  fs.rmSync(temp, { recursive: true, force: true });
});
