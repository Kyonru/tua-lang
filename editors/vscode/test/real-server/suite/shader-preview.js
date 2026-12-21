"use strict";

// M14B–M14C: rendered previews draw LÖVE's own GLES program with WebGL.
// Compare thumbnails with values computed directly and with stock LÖVE.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const textHistory = require("./text-history");
const { pointerTools } = require("./shader-wiring");

const SOURCE = [
  "extern number time;",
  "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)",
  "{",
  "    float wave = sin(uv.x * 6.0 + time);",
  "    vec3 tint = vec3(uv.x, 0.5 + 0.5 * wave, 1.0 - uv.y);",
  "    return vec4(tint, 1.0) * color;",
  "}",
  "",
].join("\n");

// The shader's color at a pixel center of a size x size sprite, as 0–255.
function expected(x, y, size, frequency = 6) {
  const u = (x + 0.5) / size;
  const v = (y + 0.5) / size;
  const wave = Math.sin(u * frequency);
  return [u, 0.5 + 0.5 * wave, 1 - v].map(c => Math.round(Math.min(1, Math.max(0, c)) * 255));
}

const DESKTOP = `extern number strength = 0.75;
extern int rings;

vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    float sum = 0;
    for (int i = 0; i < rings + 1; i++) {
        sum += uv.x * i / 4;
    }
    vec4 base = Texel(image, uv);
    return vec4(mix(base.rgb, vec3(fract(sum), uv.y * 2 - 1, 1), strength), 1);
}
`;
// The same picture on desktop before and after the fix for mobile and web.
const WHOLE = `#define STEPS 4
vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    float shade = floor(uv.x * STEPS) / STEPS; // 4 steps
    return vec4(shade, uv.y * 2 - 1, 0.5f, 1);
}
`;
const PORTABLE = `#define STEPS 4
vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    float shade = floor(uv.x * float(STEPS)) / float(STEPS); // 4 steps
    return vec4(shade, uv.y * 2.0 - 1.0, 0.5, 1);
}
`;
const CANVASES = `void effect()
{
    vec2 uv = VaryingTexCoord.xy;
    love_Canvases[0] = vec4(uv, 0.0, 1.0);
    love_Canvases[1] = vec4(1.0 - uv.x, 0.25, uv.y, 1.0);
}
`;
// LÖVE compiles this only as a vertex stage, so it needs no #ifdef VERTEX.
const ATTRIBUTE = `attribute vec3 VertexNormal;
varying vec3 normal;
vec4 position(mat4 transform, vec4 vertex)
{
    normal = VertexNormal;
    return transform * (vertex + vec4(normal, 0.0));
}
`;
const ARRAY = `uniform ArrayImage MainTex;
void effect() { love_PixelColor = Texel(MainTex, vec3(VaryingTexCoord.xy, 0.0)); }
`;
const PITFALLS = `uniform float size = 0.0;
vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    float steps[2];
    steps[0] = 0.25;
    steps[1] = 0.5;
    float sum;
    for (int i = 0; i <= 2; i++) {
        sum += steps[i];
    }
    return vec4(sum, uv.y, uv.x / size, 1.0);
}
`;
const FLAT = `vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    vec3 base = vec3(0.2);
    return vec4(base.rg, 0.5, 1.0);
}
`;

// Draw the same shader with stock LÖVE and return the requested pixels.
// Options: blend mode, project images (sprite and Image inputs), filter, and
// target "canvas" (default, read back as RGBA) or "screen" (a window of
// `size` pixels without high-DPI scaling, read with captureScreenshot). A
// `quad` is drawn over a Canvas of `width` x `height` pixels. A `mesh` of
// `cells` x `cells` squares is drawn `margin` pixels from each edge. `passes`
// draws twice as the Bloom guide does and reads that step: "finished",
// "across" or "down". `copied` is Copy as Lua's code, run as the game's draw.
function lovePixels(love, source, size, points, rgba = false, blend = "alpha", assets = {}, { filter = "linear", target = "canvas", wrap = "clamp", quad, mesh, passes, copied, width = size, height = size } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "tua-preview-love-"));
  try {
    // Project images: a custom sprite and Image inputs, copied into the game.
    const copy = file => {
      const name = path.basename(file);
      fs.copyFileSync(file, path.join(dir, name));
      return JSON.stringify(name);
    };
    const sprite = assets.sprite ? copy(assets.sprite) : undefined;
    const sends = Object.entries(assets.images || {}).map(([name, file]) =>
      `shader:send(${JSON.stringify(name)}, image(${copy(file)}))`)
      .concat(Object.entries(assets.values || {}).map(([name, value]) =>
        `if shader:hasUniform(${JSON.stringify(name)}) then shader:send(${JSON.stringify(name)}, ${value}) end`)).join("\n    ");
    fs.writeFileSync(path.join(dir, "conf.lua"), `function love.conf(t)
    t.window.width = ${size}
    t.window.height = ${size}
    t.window.highdpi = false
    t.window.usedpiscale = false
end
`);
    fs.writeFileSync(path.join(dir, "main.lua"), `
local source = [==[${source}]==]
local points = { ${points.map(([x, y]) => `{${x}, ${y}}`).join(", ")} }
local g = love.graphics
local function image(file)
    local result = g.newImage(file)
    result:setFilter("${filter}", "${filter}")
    result:setWrap("${wrap}", "${wrap}")
    return result
end
local function report(data)
    local out = {}
    for _, p in ipairs(points) do
        local r, gr, b, a = data:getPixel(p[1], p[2])
        out[#out + 1] = string.format("%d,%d,%d${rgba ? ',%d' : ''}", math.floor(r * 255 + 0.5), math.floor(gr * 255 + 0.5), math.floor(b * 255 + 0.5)${rgba ? ", math.floor(a * 255 + 0.5)" : ""})
    end
    print("PIXELS " .. table.concat(out, ";"))
    love.event.quit(0)
end
local shader, sprite
local function grid(cells, side)
    local vertices, map = {}, {}
    for y = 0, cells do
        for x = 0, cells do
            vertices[#vertices + 1] = { side * x / cells, side * y / cells, x / cells, y / cells }
            if x < cells and y < cells then
                local a = y * (cells + 1) + x + 1
                local b = a + cells + 1
                for _, i in ipairs({ a, a + 1, b, b, a + 1, b + 1 }) do map[#map + 1] = i end
            end
        end
    end
    local mesh = g.newMesh(vertices, "triangles")
    mesh:setVertexMap(map)
    mesh:setTexture(sprite)
    return mesh
end
local function paint()
    g.setShader(shader)
    g.setBlendMode("${blend}")
    ${mesh ? `g.draw(grid(${mesh.cells}, ${size - mesh.margin * 2}), ${mesh.margin}, ${mesh.margin})` : quad ? `g.draw(sprite, g.newQuad(${quad.join(", ")}, sprite:getDimensions()), 0, 0, 0, ${width / quad[2]}, ${height / quad[3]})`
    : `g.draw(sprite, 0, 0, 0, ${size} / sprite:getWidth(), ${size} / sprite:getHeight())`}
    g.setShader()
    g.setBlendMode("alpha")
end
local function paintPasses(target)
    local scene = g.newCanvas(${width}, ${height})
    local across, down = g.newCanvas(${width} / 2, ${height} / 2), g.newCanvas(${width} / 2, ${height} / 2)
    g.setCanvas(scene)
    g.clear(0, 0, 0, 1)
    ${quad ? `g.draw(sprite, g.newQuad(${quad.join(", ")}, sprite:getDimensions()), 0, 0, 0, ${width / quad[2]}, ${height / quad[3]})`
    : `g.draw(sprite, 0, 0, 0, ${width} / sprite:getWidth(), ${height} / sprite:getHeight())`}
    g.setShader(shader)
    shader:send("passDirection", { 1, 0 })
    g.setCanvas(across)
    g.draw(scene, 0, 0, 0, 0.5)
    shader:send("passDirection", { 0, 1 })
    g.setCanvas(down)
    g.draw(across)
    g.setShader()
    g.setCanvas(target)
    if "${passes}" == "finished" then
        g.draw(scene)
        g.setBlendMode("add")
        g.draw(down, 0, 0, 0, 2)
        g.setBlendMode("alpha")
    else
        g.draw(${passes === "down" ? "down" : "across"}, 0, 0, 0, 2)
    end
end
function love.load()
    local white = love.image.newImageData(${size}, ${size})
    white:mapPixel(function() return 1, 1, 1, 1 end)
    shader = g.newShader(source)
    ${sends}
    sprite = ${sprite ? `image(${sprite})` : "image(white)"}
    if "${target}" == "canvas" then
        local canvas = g.newCanvas(${width}, ${height})
        g.setCanvas(canvas)
        g.clear(0, 0, 0, 0)
        ${passes ? "paintPasses(canvas)" : "paint()"}
        g.setCanvas()
        report(canvas:newImageData())
    end
end
${copied ? `function drawGame()
    ${quad ? `g.draw(sprite, g.newQuad(${quad.join(", ")}, sprite:getDimensions()), 0, 0, 0, ${width / quad[2]}, ${height / quad[3]})` : "paint()"}
end
local function copied()
${copied}
    return drawBloom
end
` : ""}
local captured = false
local drawCopied
function love.draw()
    g.clear(0, 0, 0, 1)
    ${copied ? "drawCopied = drawCopied or copied() drawCopied()" : "paint()"}
    if not captured then
        captured = true
        g.captureScreenshot(report)
    end
end
`);
    const args = process.platform === "darwin" ? [dir, "-ApplePersistenceIgnoreState", "YES"] : [dir];
    const result = spawnSync(love, args, { encoding: "utf8", timeout: 30000 });
    if (result.error) throw result.error;
    const line = result.stdout.split("\n").find(l => l.startsWith("PIXELS "));
    assert(line, result.stdout + result.stderr);
    return line.slice(7).split(";").map(item => item.split(",").map(Number));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

module.exports = async function preview(fixtures, { openReference, graphViews, replace }) {
  const file = fixtures.shaderGraphWave;
  const original = fs.readFileSync(file, "utf8");
  fs.writeFileSync(file, SOURCE);
  const doc = await vscode.workspace.openTextDocument(file);
  await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  const [view] = await graphViews("sin(uv.x * 6.0 + time)");
  const { run, frames, browser, screenshot, mouse, press, still, point } = await pointerTools(view);
  const has = selector => run("return !!document.querySelector(" + JSON.stringify(selector) + ")");
  const click = async selector => {
    await run("document.querySelector(" + JSON.stringify(selector) + ").click()");
    await frames();
  };
  // The undo command acts on the focused editor, not the graph webview.
  const undo = () => textHistory(doc);
  const final = '[data-preview-final="true"]';
  const sine = '.node[data-label="sin(uv.x * 6.0 + time)"]';
  // Thumbnails outside the graph's view wait, so zoom out until this one shows.
  const seen = holder => run(`
    const item = document.querySelector(${JSON.stringify(holder)});
    const graph = document.querySelector("#graph");
    if (!item || !graph.contains(item)) return;
    const [box, view] = [item.getBoundingClientRect(), graph.getBoundingClientRect()];
    if (box.left < view.left || box.right > view.right || box.top < view.top || box.bottom > view.bottom) {
      document.querySelector("#zoom-out").click();
    }`);
  const ready = async holder => {
    await seen(holder);
    return run(`return document.querySelector(${JSON.stringify(holder)})?.dataset.state === "ready"`);
  };
  // Thumbnail pixels at canvas coordinates, top row first.
  const pixels = async (holder, points) => {
    await seen(holder);
    return run(`
    const canvas = document.querySelector(${JSON.stringify(holder + " canvas")});
    const context = canvas.getContext("2d");
    return { size: canvas.width, values: ${JSON.stringify(points)}.map(([x, y]) => [...context.getImageData(x, y, 1, 1).data].slice(0, 3)) };`);
  };
  const grid = size => {
    const points = [];
    for (let i = 0; i < 8; i++) {
      for (let j = 0; j < 8; j++) points.push([Math.floor((i + 0.5) * size / 8), Math.floor((j + 0.5) * size / 8)]);
    }
    return points;
  };
  const close = (actual, want, label) => {
    for (let c = 0; c < 3; c++) {
      assert(Math.abs(actual[c] - want[c]) <= 2, label + " channel " + c + ": " + actual + " vs " + want);
    }
  };
  try {
    // M14C · Pixel Color previews by default and draws the finished shader.
    await waitFor(() => ready(final), "final output preview", 20000);
    const size = await run(`return document.querySelector(${JSON.stringify(final + " canvas")}).width`);
    const points = grid(size);
    // Cards read the literal `wave:send("time", 0)` before any tab opens.
    let shown;
    await waitFor(async () => {
      shown = await pixels(final, points);
      return Math.abs(shown.values[0][1] - expected(...points[0], size)[1]) <= 2;
    }, "the time that game code sends", 20000);
    points.forEach(([x, y], i) => close(shown.values[i], expected(x, y, size), "final " + x + "," + y));
    assert.equal(doc.getText(), SOURCE, "previews never edit GLSL");
    console.log("SHADER_PREVIEW_FINAL passed Pixel Color thumbnail against the shader's values at 64 pixels");

    // M14B · Fidelity: the thumbnail matches stock LÖVE drawing the same shader.
    const love = process.env.TUA_LOVE_BIN || process.env.TUA_TEST_SHADER_LOVE;
    if (love) {
      const reference = lovePixels(love, SOURCE, size, points);
      points.forEach((point, i) => close(shown.values[i], reference[i], "LÖVE " + point));
      console.log("SHADER_PREVIEW_FIDELITY passed 64 samples against stock LÖVE within 2/255");
    }

    // M14C · Opt in on a card: the thumbnail shows that value where it runs.
    await waitFor(() => has(sine + " .preview-toggle"), "eye toggle on the Sine card");
    assert(!await has(sine + " [data-preview-node]"));
    await click(sine + " .preview-toggle");
    const sineHolder = sine + " [data-preview-node]";
    await waitFor(() => ready(sineHolder), "Sine preview", 20000);
    const center = Math.floor(size / 2);
    const gray = u => Math.round(Math.min(1, Math.max(0, Math.sin(u * 6))) * 255);
    const probeValues = await pixels(sineHolder, [[center, center], [Math.floor(size / 8), center]]);
    close(probeValues.values[0], Array(3).fill(gray((center + 0.5) / size)), "Sine center");
    close(probeValues.values[1], Array(3).fill(gray((Math.floor(size / 8) + 0.5) / size)), "Sine left");
    assert.equal(await run(`return document.querySelector(${JSON.stringify(sine + " .preview-toggle")}).getAttribute("aria-pressed")`), "true");
    await screenshot("preview-thumbnails");
    console.log("SHADER_PREVIEW_CARD passed opt-in Sine thumbnail painting its value as gray");

    // An unsaved edit refreshes thumbnails, and undo restores them exactly.
    const edited = SOURCE.replace("uv.x * 6.0", "uv.x * 3.0");
    await replace(doc, SOURCE, edited);
    await waitFor(async () => {
      if (!await ready(final)) return false;
      const now = await pixels(final, [points[9]]);
      const want = expected(...points[9], size, 3);
      return now.values[0].every((c, i) => Math.abs(c - want[i]) <= 2);
    }, "preview follows the unsaved edit", 20000);
    await undo();
    await waitFor(async () => doc.getText() === SOURCE && await ready(final)
      && (await pixels(final, [points[9]])).values[0].every((c, i) => Math.abs(c - expected(...points[9], size)[i]) <= 2),
    "undo restores the preview", 20000);
    console.log("SHADER_PREVIEW_EDITS passed unsaved edit and undo refresh");

    // M14D · The Preview tab follows the selection, pins, and changes how the
    // value is shown without recompiling or editing GLSL.
    const panel = ".preview-canvas";
    const panelReady = () => run(`return document.querySelector(".preview-status")?.dataset.state === "ready"`);
    const panelPixels = points => run(`
      const canvas = document.querySelector(${JSON.stringify(panel)});
      const context = canvas.getContext("2d");
      return { size: canvas.width, values: ${JSON.stringify(points)}.map(([x, y]) => [...context.getImageData(x, y, 1, 1).data]) };`);
    await click("#preview-tab");
    await waitFor(() => run('return !document.querySelector("#preview-body").hidden && document.querySelector("#inspector-body").hidden'), "open the Preview tab");
    await click(sine + " strong");
    await waitFor(async () => await panelReady() && /Sine/.test(await run('return document.querySelector(".preview-header strong").textContent')),
      "the panel follows the selected Sine card", 20000);
    const big = await run(`return document.querySelector(${JSON.stringify(panel)}).width`);
    const mid = Math.floor(big / 2);
    let shownPanel = await panelPixels([[mid, mid]]);
    close(shownPanel.values[0], Array(3).fill(gray((mid + 0.5) / big)), "panel Sine center");
    await click(".preview-header button");
    assert.equal(await run('return document.querySelector(".preview-header small").textContent'), "Pinned");
    await click('.node[data-boundary="pixel"] strong');
    await frames();
    assert.match(await run('return document.querySelector(".preview-header strong").textContent'), /Sine/, "a pinned card stays");
    await click(".preview-header button");
    await waitFor(() => run('return document.querySelector(".preview-header strong").textContent === "Pixel Color"'), "unpinned panel follows Pixel Color");
    await waitFor(panelReady, "final output in the panel", 20000);
    // Channel G paints the green component as gray.
    await run(`const channel = document.querySelector('[aria-label="Channel"]'); channel.value = "g"; channel.dispatchEvent(new Event("change"));`);
    await waitFor(async () => {
      const value = (await panelPixels([[mid, mid]])).values[0];
      const want = expected(mid, mid, big)[1];
      return value.slice(0, 3).every(c => Math.abs(c - want) <= 2);
    }, "single-channel display");
    await run(`const channel = document.querySelector('[aria-label="Channel"]'); channel.value = "all"; channel.dispatchEvent(new Event("change"));`);
    // M14F · time starts from the literal send in the reference module.
    const origin = () => run(`return document.querySelector('#preview-body [data-input="time"]')?.closest(".preview-row")?.querySelector(".preview-origin")?.textContent`);
    await waitFor(async () => /^From shader-graph-reference\.luau:2$/.test(await origin() || ""), "seed time from wave:send", 20000);
    // A runtime input changes the preview immediately and never edits GLSL.
    await run(`const field = document.querySelector('#preview-body [data-input="time"] input'); field.value = "1"; field.dispatchEvent(new Event("input"));`);
    assert.equal(await origin(), "Test set");
    await waitFor(async () => {
      const value = (await panelPixels([[mid, mid]])).values[0];
      const u = (mid + 0.5) / big;
      const want = Math.round((0.5 + 0.5 * Math.sin(u * 6 + 1)) * 255);
      return Math.abs(value[1] - want) <= 2;
    }, "time = 1 from the runtime input");
    assert.equal(doc.getText(), SOURCE, "runtime inputs never edit GLSL");
    // The value is saved in the layout file's active test set.
    const layoutFile = path.join(path.dirname(fixtures.configPath), "shader-graphs", "wave.glsl.tuashader");
    const savedSets = async () => JSON.parse(fs.readFileSync(layoutFile, "utf8")).testSets;
    await waitFor(async () => fs.existsSync(layoutFile) && (await savedSets())?.sets?.[0]?.values?.time === 1, "save the test set");
    // Duplicate, change and switch back: each set keeps its own value.
    await click('[aria-label="Duplicate test set"]');
    await run(`const field = document.querySelector('#preview-body [data-input="time"] input'); field.value = "2.5"; field.dispatchEvent(new Event("input"));`);
    await waitFor(async () => {
      const sets = await savedSets();
      return sets?.active === "Default copy" && sets.sets.length === 2 && sets.sets[1].values.time === 2.5;
    }, "save the duplicated set");
    await run(`const picker = document.querySelector('[aria-label="Test set"]'); picker.value = "Default"; picker.dispatchEvent(new Event("change"));`);
    await waitFor(() => run(`return document.querySelector('#preview-body [data-input="time"] input').value === "1"`), "switch back to Default");
    await click('[aria-label="Copy as Lua shader:send calls"]');
    await waitFor(async () => await vscode.env.clipboard.readText() === 'shader:send("time", 1)', "copy the set as Lua");
    assert.equal(doc.getText(), SOURCE, "test sets never edit GLSL");
    console.log("SHADER_PREVIEW_SETS passed literal send seed, origin, saved sets, duplicate, switch and Copy as Lua");
    // Play advances the clock; pause stops it.
    await click('button[aria-pressed][aria-pressed="false"]:is(.preview-section button)');
    await waitFor(() => run('return Number(document.querySelector(\'[aria-label="Time in seconds"]\').value) > 0.1'), "the clock advances while playing");
    await click('.preview-section button[aria-pressed="true"]');
    // Tint is love.graphics.setColor: this shader multiplies by color, so red
    // keeps R and clears G and B. The sprite only matters when it is sampled.
    await run(`const tint = document.querySelector('[aria-label="Tint (love.graphics.setColor)"]'); tint.value = "#ff0000"; tint.dispatchEvent(new Event("input"));`);
    await waitFor(async () => {
      const value = (await panelPixels([[mid, mid]])).values[0];
      return Math.abs(value[0] - expected(mid, mid, big)[0]) <= 2 && value[1] <= 2 && value[2] <= 2;
    }, "a red tint multiplies the color like setColor");
    await run(`const sprite = document.querySelector('[aria-label="Sprite"]'); sprite.value = "circle"; sprite.dispatchEvent(new Event("change"));`);
    await frames();
    await waitFor(panelReady, "the circle sprite renders");
    await screenshot("preview-panel");
    // Inspector and Controls replace the Preview tab.
    await click("#inspect-tab");
    assert(await run('return document.querySelector("#preview-body").hidden && !document.querySelector("#inspector-body").hidden'));
    await click("#preview-tab");
    await click("#controls-tab");
    assert(await run('return document.querySelector("#preview-body").hidden && !document.querySelector("#controls-body").hidden'));
    console.log("SHADER_PREVIEW_PANEL passed follow, pin, channel, runtime input, play, tint, sprite and tab switching");

    // Turning the preview off removes the thumbnail and leaves GLSL alone.
    await click(sine + " .preview-toggle");
    await waitFor(async () => !await has(sineHolder), "hide the Sine preview");
    assert.equal(doc.getText(), SOURCE);
    console.log("SHADER_PREVIEW_TOGGLE passed layout-only hide without GLSL changes");

    // Selection actions show or hide every preview in one layout write.
    const previewable = await run('return document.querySelectorAll(".preview-toggle").length');
    await click("#edit-selection");
    await click('[data-key="show-all-previews"]');
    await waitFor(() => run(`return document.querySelectorAll("[data-preview-node]").length === ${previewable}`), "show every preview");
    await click("#edit-selection");
    await click('[data-key="hide-all-previews"]');
    await waitFor(() => run('return document.querySelectorAll("[data-preview-node]").length === 0'), "hide every preview");
    assert.equal(doc.getText(), SOURCE);
    console.log("SHADER_PREVIEW_ALL passed Show all and Hide all previews for " + previewable + " cards");

    // M14B · Fidelity gate: every example shader, drawn like LÖVE draws an
    // image to a Canvas, matches stock LÖVE at 64 RGBA samples.
    if (love) {
      const examples = path.resolve(__dirname, "../../../../../examples/features/src/assets");
      const choose = (label, value) => run(`const item = document.querySelector('[aria-label="${label}"]');
        item.value = ${JSON.stringify(value)}; item.dispatchEvent(new Event("change")); item.dispatchEvent(new Event("input"));`);
      await click("#preview-tab");
      // A new test set. Time moves the waves and shimmers away from their
      // start; other inputs keep the values the panel starts with.
      const clock = 1.7;
      await click('[aria-label="New test set"]');
      await waitFor(() => has('#preview-body [data-input="time"] input'), "the time input");
      // The panel's inputs as Lua values, for LÖVE to send.
      const shownInputs = () => run(`return Object.fromEntries([...document.querySelectorAll("#preview-body [data-input]")].map(fields => {
        const box = fields.querySelector('input[type="checkbox"]');
        const numbers = [...fields.querySelectorAll('input[type="number"]')].map(field => Number(field.value));
        return [fields.dataset.input, box ? String(box.checked) : numbers.length > 1 ? "{ " + numbers.join(", ") + " }" : String(numbers[0])];
      }))`);
      await run(`const field = document.querySelector('#preview-body [data-input="time"] input'); field.value = "${clock}"; field.dispatchEvent(new Event("input"));`);
      for (const [label, value] of [["Sprite", "square"], ["Background", "none"], ["Blend mode", "alpha"], ["Filter", "linear"],
        ["Target", "canvas"], ["Channel", "all"], ["Tint (love.graphics.setColor)", "#ffffff"]]) await choose(label, value);
      // Pin Pixel Color so selection changes between sources cannot move it.
      await run(`document.querySelector('.node[data-boundary="pixel"]').dispatchEvent(
        new MouseEvent("click", { bubbles: true, shiftKey: true, ctrlKey: true }))`);
      await waitFor(() => run(`return document.querySelector(".preview-header strong").textContent === "Pixel Color"
        && document.querySelector(".preview-header small").textContent === "Pinned"`), "pin Pixel Color");
      const width = await run(`return document.querySelector(${JSON.stringify(panel)}).width`);
      const grid = [];
      for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) grid.push([Math.floor((x + 0.5) * width / 8), Math.floor((y + 0.5) * width / 8)]);
      const status = () => run(`const s = document.querySelector(".preview-status"); return { state: s.dataset.state, text: s.textContent, version: s.dataset.version }`);
      let templates;
      const matched = [];
      const onWhite = [];
      const flat = [];
      const refused = [];
      // A project sprite with varied pixels: on a white image a blur, wave or
      // outline is white too, and the comparison would prove nothing.
      const player = path.join(path.dirname(fixtures.shaderGraphWave), "player.png");
      await choose("Sprite", "custom");
      await waitFor(() => run(`return [...document.querySelector('[aria-label="Sprite image"]').options].some(o => o.value === "player.png")`),
        "project images listed for the gate");
      await choose("Sprite image", "player.png");
      // color-tiles.glsl colors a tile with fract(sin(phase) * 43758.5453).
      // Whether a driver fuses the multiply-add in `phase` changes the random
      // value, so a few tiles legitimately differ from LÖVE's driver.
      const differs = name => name === "color-tiles.glsl" ? grid.length / 4 : 0;
      const varies = values => new Set(values.map(String)).size > 1;
      const mismatched = [];
      // Show `text` in the graph and compare the pinned Pixel Color preview.
      const compare = async (name, text, blend = "alpha") => {
        if (doc.getText() !== text) await replace(doc, doc.getText(), text);
        await choose("Blend mode", blend);
        await waitFor(async () => {
          const shown = await status();
          return shown.version === String(doc.version) && ["ready", "unavailable"].includes(shown.state);
        }, name + " inputs", 20000).catch(() => undefined);
        const values = await shownInputs();
        // Image inputs draw a project image here, so both sides read one file.
        const textures = await run('return [...document.querySelectorAll("#preview-body select[data-image]")].map(item => item.dataset.image)');
        for (const texture of textures) {
          await waitFor(() => run(`return [...(document.querySelector('[aria-label="${texture} image"]')?.options || [])].some(o => o.value === "player.png")`),
            "project images listed for " + texture);
          await choose(texture + " image", "player.png");
        }
        const images = Object.fromEntries(textures.map(texture => [texture, player]));
        const steps = { passes: /^extern vec2 passDirection;/m.test(text) ? "finished" : undefined };
        let want;
        try {
          want = lovePixels(love, text, width, grid, true, blend, { sprite: player, values, images }, steps);
          const white = !varies(want);
          if (white) {
            onWhite.push(name);
            want = lovePixels(love, text, width, grid, true, blend, { values, images }, steps);
            // Subtracting from a cleared Canvas leaves nothing, in LÖVE too.
            if (!varies(want) && blend !== "subtract") flat.push(name);
          }
          await choose("Sprite", white ? "square" : "custom");
        } catch (error) {
          refused.push(name + " (stock LÖVE could not draw it)");
          return;
        }
        let last;
        const same = async () => {
          if (doc.getText() !== text) return false;
          const shown = await status();
          // Judge only a status for this source, never the previous one.
          if (shown.version !== String(doc.version)) return false;
          if (shown.state === "unavailable") return (last = shown);
          if (shown.state !== "ready") return false;
          const got = (await panelPixels(grid)).values;
          last = { got };
          const matches = got.filter((value, i) => {
            const [r, g, b, a] = want[i];
            if (Math.abs(value[3] - a) > 2) return false;
            const tolerance = a >= 128 ? 2 : 6;
            return a < 16 || [r, g, b].every((c, k) => Math.abs(value[k] - c) <= tolerance);
          });
          return matches.length >= got.length - differs(name);
        };
        const ok = await waitFor(same, name, 20000).then(() => true, () => false);
        if (last?.state === "unavailable") refused.push(name + " (" + last.text + ")");
        else if (ok) matched.push(name);
        else {
          const far = (last?.got || []).flatMap((value, i) => value.some((c, k) => Math.abs(c - want[i][k]) > 2) ? [i] : []);
          mismatched.push(name + " at " + far.length + " samples: " + far.slice(0, 4).map(i =>
            grid[i] + " webview " + last.got[i] + " LÖVE " + want[i]).join("; "));
        }
      };
      for (const name of fs.readdirSync(examples).filter(file => file.endsWith(".glsl")).sort()) {
        await compare(name, fs.readFileSync(path.join(examples, name), "utf8"));
      }
      // LÖVE's blend modes on partly transparent output.
      const controls = fs.readFileSync(path.join(examples, "controls.glsl"), "utf8");
      for (const blend of ["add", "subtract", "screen", "replace"]) await compare("controls.glsl · " + blend, controls, blend);
      // Every preset's own shader, as the language server's catalog lists it.
      const { LspClient, pathToFileURL } = require("../../../scripts/lsp-profile-common");
      const root = fs.mkdtempSync(path.join(os.tmpdir(), "tua-preview-presets-"));
      const client = new LspClient(process.env.TUA_REAL_SERVER_PATH || path.resolve(__dirname, "../../../bin/tua"), root);
      try {
        fs.writeFileSync(path.join(root, "tua.toml"), 'source = "."\n');
        const fixture = "vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return Texel(tex, uv) * color;\n}\n";
        fs.writeFileSync(path.join(root, "fixture.glsl"), fixture);
        await client.start();
        await client.request("initialize", { rootUri: pathToFileURL(root).href, capabilities: {} });
        client.notify("initialized", {});
        const textDocument = { uri: pathToFileURL(path.join(root, "fixture.glsl")).href };
        client.notify("textDocument/didOpen", { textDocument: { ...textDocument, version: 1, languageId: "glsl", text: fixture } });
        ({ templates } = await client.request("tua/shaderGraph", { textDocument, documentVersion: 1, includeOperations: true }));
      } finally {
        client.child?.kill();
        fs.rmSync(root, { recursive: true, force: true });
      }
      assert.equal(templates.length, 50, "the preset catalog");
      for (const template of templates) await compare("preset " + template.op.id.slice(7), template.source);
      // Without a choice, an image input draws a sample that fits its name.
      const picked = async (title, name, sample) => {
        await replace(doc, doc.getText(), templates.find(t => t.op.title === title).source);
        const input = name + " image";
        await waitFor(() => has(`[aria-label="${input}"]`), input);
        const shown = () => run(`const item = document.querySelector('[aria-label="${input}"]');
          return [item.selectedOptions[0]?.text, item.closest(".preview-row").querySelector(".preview-origin").textContent]`);
        await waitFor(() => run(`return document.querySelector('[aria-label="${input}"]').options.length > 2`), "choices for " + input);
        await choose(input, "sample:");
        assert.deepEqual(await shown(), ["Sample " + sample, "Sample " + sample + " · LÖVE draws white until sent"]);
        await waitFor(async () => (await status()).version === String(doc.version) && (await status()).state === "ready", title + " with a sample");
        const before = (await panelPixels(grid)).values;
        assert(varies(before), title + " shows something");
        await screenshot("preset-" + name);
        await choose(input, "");
        await waitFor(async () => String((await panelPixels(grid)).values) !== String(before), title + " with white");
        assert.deepEqual(await shown(), ["White (LÖVE default)", "White · LÖVE's default for an unsent image"]);
      };
      await choose("Sprite", "sample");
      await picked("Normal Map Light", "normalTexture", "normal map");
      await picked("Image Distort", "distortTexture", "distortion map");
      await picked("Image Palette", "paletteTexture", "palette");
      for (const title of ["Blur", "Bloom", "CRT Screen", "Four Colors", "Light Rays", "Card Foil", "Film Grain", "Tilt Shift", "Sharpen", "Color Blind View"]) {
        await replace(doc, doc.getText(), templates.find(t => t.op.title === title).source);
        await waitFor(async () => (await status()).version === String(doc.version) && (await status()).state === "ready", title);
        await screenshot("preset-" + title.toLowerCase().replaceAll(" ", "-"));
      }
      console.log("SHADER_PREVIEW_SAMPLES passed sample images, white and the newer presets");
      // The advice for a cross-stage precision refusal must produce a shader
      // that links and matches stock LÖVE.
      const precision = refused.find(item => item.includes("used in both stages with different precision"));
      if (precision) {
        const template = templates.find(t => precision.startsWith("preset " + t.op.id.slice(7) + " "));
        assert(template?.source.includes("extern number time;"), precision);
        const before = matched.length;
        await compare("preset " + template.op.id.slice(7) + " · mediump time",
          template.source.replace("extern number time;", "extern mediump float time;"));
        assert.equal(matched.length, before + 1, "the suggested mediump declaration links and matches LÖVE");
      }
      await choose("Blend mode", "alpha");
      await choose("Sprite", "square");
      await replace(doc, doc.getText(), SOURCE);
      await doc.save();
      await waitFor(() => has('[aria-label="New test set"]'), "test sets of the restored shader");
      await click('[aria-label="New test set"]');
      assert.deepEqual(mismatched, [], "previews that differ from stock LÖVE");
      assert.deepEqual(flat, [], "comparisons of a single color, which prove nothing");
      assert(matched.length >= 50, "most shaders are previewable: " + matched.join(", "));
      // Desktop LÖVE turns whole numbers into floats and reads defaults; GLES
      // does neither. The preview draws what LÖVE draws and says so.
      await replace(doc, doc.getText(), DESKTOP);
      const advice = () => run('const note = document.querySelector(".preview-advice"); return note.hidden ? "" : note.textContent');
      await waitFor(async () => (await status()).version === String(doc.version) && /Won't compile on mobile or web, line \d+: /.test(await advice()),
        "the mobile note", 20000);
      const drawn = matched.length;
      await compare("desktop GLSL", DESKTOP);
      assert.equal(matched.length, drawn + 1, "desktop GLSL matches LÖVE: " + mismatched.join("; ") + refused.join("; "));
      assert.deepEqual(await shownInputs(), { strength: "0.75", rings: "3" }, "the shader's own default and a sample");
      await click('[aria-label^="Reset every value to zero"]');
      await waitFor(async () => Object.values(await shownInputs()).every(value => value === "0"), "reset to zero");
      console.log("SHADER_PREVIEW_DESKTOP passed whole numbers, defaults and a runtime loop against stock LÖVE");
      await choose("Sprite", "square");
      // The fix writes the conversions out after a review, as one undo step.
      const display = async source => {
        await replace(doc, doc.getText(), source);
        await waitFor(async () => {
          const shown = await status();
          return shown.version === String(doc.version) && ["ready", "unavailable"].includes(shown.state);
        }, "preview of the new source", 20000);
      };
      const outcome = () => run('return document.getElementById("preview").open ? document.querySelector("#patch p")?.textContent : ""');
      const fixButton = () => run(`const item = [...document.querySelectorAll("#preview-body button")].find(b => b.textContent.startsWith("Fix for mobile"));
        if (item.hidden) return false; item.click(); return true;`);
      await display(DESKTOP);
      await waitFor(fixButton, "the fix for DESKTOP", 20000);
      await waitFor(async () => /^Still won't compile on mobile or web after this, line 1: an extern can't have a default/.test(await outcome() || ""),
        "what the fix cannot change", 20000);
      await run(`document.querySelector('#preview button[value="cancel"]').click()`);
      assert.equal(doc.getText(), DESKTOP, "a review edits nothing");
      const matches = matched.length;
      await compare("whole numbers", WHOLE);
      assert(await fixButton(), "the fix for WHOLE");
      await waitFor(async () => /^Checked: the result follows/.test(await outcome() || ""), "the checked result", 20000);
      await screenshot("preview-mobile-fix");
      await run(`document.querySelector('#preview button[value="apply"]').click()`);
      await waitFor(() => doc.getText() === PORTABLE, "apply the fix");
      await waitFor(async () => (await status()).version === String(doc.version) && !/mobile/.test(await advice())
        && !await fixButton(), "no mobile note after the fix", 20000);
      await undo();
      assert.equal(doc.getText(), WHOLE, "one undo step");
      await compare("after the fix", PORTABLE);
      assert.equal(matched.length, matches + 2, "both match LÖVE: " + mismatched.join("; ") + refused.join("; "));
      await choose("Sprite", "square");
      console.log("SHADER_PREVIEW_PORTABLE passed review, compiler check, apply, undo and the same picture in stock LÖVE");

      // Another canvas of void effect(), a vertex attribute that a sprite
      // lacks, and a texture that a sprite cannot be.
      await display(CANVASES);
      const left = async () => (await panelPixels([[2, 2]])).values[0];
      assert((await left())[0] < 10, "the first canvas");
      await choose("Canvas", "1");
      await waitFor(async () => { const c = await left(); return c[0] > 245 && Math.abs(c[1] - 64) <= 2; }, "the second canvas");
      await display(ATTRIBUTE);
      await waitFor(async () => /^VertexNormal reads 0 here/.test(await advice()), "the attribute note", 20000);
      assert(await run(`return document.querySelector('[aria-label="Canvas"]').closest(".preview-row").hidden`), "one canvas needs no choice");
      await display(ARRAY);
      assert.match((await status()).text, /^This shader draws an ArrayImage/);
      console.log("SHADER_PREVIEW_LIMITS passed canvas choice, missing attribute and array image");

      // Code that the preview draws but that can differ in the running game.
      await display(PITFALLS);
      await waitFor(async () => /^Line 7: sum has no starting value.*\nLine 11 divides by size, which is 0.*\nLine 9 reads past the end of an array/.test(await advice()),
        "what can differ in LÖVE", 20000);
      const initialize = `const b = [...document.querySelectorAll("#preview-panel button, button")].find(b => /^Set starting value of sum$/.test(b.textContent) && !b.hidden);`;
      await run(initialize + "b.focus(); b.click();");
      await waitFor(() => doc.getText() === PITFALLS.replace("float sum;", "float sum = 0.0;"), "write the starting value");
      await waitFor(async () => !/no starting value/.test(await advice()) && !await run(initialize + "return !!b"), "no note after the fix", 20000);
      assert(await run("return document.activeElement !== document.body"), "focus stays in the panel");
      await undo();
      assert.equal(doc.getText(), PITFALLS, "one undo step");
      await display(PITFALLS.replace("size = 0.0", "size = 2.0").replace("float sum;", "float sum = 0.0;").replace("i <= 2", "i < 2"));
      await waitFor(async () => !/Line \d+[: ](?!.*mobile)/.test(await advice()), "no notes after fixing them", 20000);
      console.log("SHADER_PREVIEW_PITFALLS passed unset variables and their fix, division by 0 and indexes past an array");

      // A shader that ignores setColor says so, and one click adds the color.
      const plain = "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)\n{\n    return Texel(image, uv);\n}\n";
      const multiplied = plain.replace("uv);", "uv) * color;");
      const applyTint = `const b = [...document.querySelectorAll("button")].find(b => b.textContent === "Multiply by the drawing color" && !b.hidden);`;
      await display(plain);
      await waitFor(async () => /^Line 1: effect\(\) never uses color, the drawing color/.test(await advice()), "the drawing color note", 20000);
      await screenshot("preview-tint");
      await run(applyTint + "b.focus(); b.click();");
      await waitFor(() => doc.getText() === multiplied, "multiply by the drawing color");
      await waitFor(async () => !/drawing color/.test(await advice()) && !await run(applyTint + "return !!b"), "no note after adding the color", 20000);
      await undo();
      assert.equal(doc.getText(), plain, "one undo step");
      console.log("SHADER_PREVIEW_TINT passed the note, one-click color and one undo");
      // A screen size the game sends is a tip, and love_ScreenSize ends it.
      const sized = "extern vec2 resolution;\nvec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)\n{\n    return vec4(screen / resolution, 0.0, 1.0) * color;\n}\n";
      await display(sized);
      await waitFor(async () => (await advice()).includes("Line 1: resolution holds the screen size, which LÖVE already has as love_ScreenSize.xy."), "the screen size tip", 20000);
      await display(sized.replace("extern vec2 resolution;\n", "").replace("/ resolution", "/ love_ScreenSize.xy"));
      await waitFor(async () => (await status()).state === "ready" && !/love_ScreenSize/.test(await advice()), "no tip with love_ScreenSize", 20000);
      console.log("SHADER_PREVIEW_SCREEN_SIZE passed the tip and its absence after the change");

      // After a GPU reset the preview waits, and Refresh now starts again.
      await run(`const type = WebGLRenderingContext.prototype, link = type.linkProgram;
        type.linkProgram = function (...args) { window.tuaContext = this; type.linkProgram = link; return link.apply(this, args); };`);
      await display(FLAT.replace("0.2", "uv.x"));
      await run('window.tuaContext.getExtension("WEBGL_lose_context").loseContext()');
      await waitFor(async () => /^The GPU was reset/.test((await status()).text), "the reset message", 20000);
      await click('[aria-label="Refresh previews now"]');
      await waitFor(async () => (await status()).state === "ready" && (await left())[2] === 128, "draw again after a reset", 20000);
      console.log("SHADER_PREVIEW_RESET passed the message and recovery with a new context");
      // One color everywhere is explained, and clears with the next picture.
      await replace(doc, doc.getText(), FLAT);
      await waitFor(async () => /One color everywhere/.test(await advice()), "the one-color note", 20000);
      // Incomplete GLSL marks the last picture instead of passing for new.
      await replace(doc, doc.getText(), FLAT.replace("0.5, 1.0);", "0.5"));
      await waitFor(async () => (await status()).state === "stale" && /Out of date.*last complete version/.test((await status()).text), "stale while incomplete");
      // An error takes the image's place.
      await replace(doc, doc.getText(), FLAT.replace("vec3(0.2)", "vec3(missing)"));
      await waitFor(async () => (await status()).state === "unavailable" && /missing/.test((await status()).text)
        && await run('return document.querySelector(".preview-stage").hidden'), "an error in place of the image", 20000);
      await replace(doc, doc.getText(), SOURCE);
      await waitFor(async () => (await status()).state === "ready" && !await run('return document.querySelector(".preview-stage").hidden'), "recover", 20000);
      console.log("SHADER_PREVIEW_STATES passed one color, incomplete and error states");
      console.log("SHADER_PREVIEW_CATALOG passed " + matched.length + " examples, blend modes and presets against stock LÖVE within 2/255 on player.png; on white: "
        + (onWhite.join(", ") || "none") + "; refused: " + (refused.join("; ") || "none"));

      // M14D · Save image writes the exact Canvas pixels LÖVE would hold.
      await waitFor(async () => {
        const shown = await status();
        return shown.state === "ready" && shown.version === String(doc.version);
      }, "Pixel Color ready for Save image");
      // VS Code's own dialog, in the window instead of the system's, with the
      // name the extension suggests. Replacing the API here would not reach an
      // installed extension, which has its own copy.
      const imageFile = path.join(path.dirname(file), "wave-preview.png");
      fs.rmSync(imageFile, { force: true });
      const files = vscode.workspace.getConfiguration("files");
      await files.update("simpleDialog.enable", true, vscode.ConfigurationTarget.Global);
      try {
        await click('[aria-label="Save preview image"]');
        await waitFor(async () => {
          if (fs.existsSync(imageFile) && fs.statSync(imageFile).size > 0) return true;
          await vscode.commands.executeCommand("workbench.action.acceptSelectedQuickOpenItem");
          return false;
        }, "save the preview PNG");
      } finally {
        await files.update("simpleDialog.enable", undefined, vscode.ConfigurationTarget.Global);
      }
      const { decodePng } = require("../../../src/shader-graph/png");
      const image = decodePng(fs.readFileSync(imageFile));
      fs.rmSync(imageFile, { force: true });
      assert.equal(image.width, width);
      const want = lovePixels(love, SOURCE, width, grid, true);
      grid.forEach(([x, y], i) => {
        const got = [...image.rgba.subarray((y * width + x) * 4, (y * width + x) * 4 + 4)];
        assert(got.every((c, k) => Math.abs(c - want[i][k]) <= 2), "saved pixel " + x + "," + y + " " + got + " vs " + want[i]);
      });
      assert.equal(doc.getText(), SOURCE, "saving an image never edits GLSL");
      console.log("SHADER_PREVIEW_IMAGE passed Save image with 64 RGBA pixels equal to stock LÖVE");

      // Range check paints components above 1 orange and below 0 blue.
      const ranged = "vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return vec4(uv.x * 2.0 - 0.5, 0.5, 0.5, 1.0) * color;\n}\n";
      await replace(doc, doc.getText(), ranged);
      await run(`const box = document.querySelector('[aria-label^="Range check"]'); box.checked = true; box.dispatchEvent(new Event("change"));`);
      const row = Math.floor(width / 2);
      const columns = [Math.floor(width * 0.05), Math.floor(width * 0.5), Math.floor(width * 0.95)];
      await waitFor(async () => {
        const shown = await status();
        if (shown.state !== "ready" || shown.version !== String(doc.version)) return false;
        const [low, mid, high] = (await panelPixels(columns.map(x => [x, row]))).values;
        return low[0] === 0 && Math.abs(low[2] - 255) <= 1 && Math.abs(mid[0] - 128) <= 3
          && high[0] === 255 && Math.abs(high[1] - 115) <= 1 && high[2] === 0;
      }, "range check colors");
      await run(`const box = document.querySelector('[aria-label^="Range check"]'); box.checked = false; box.dispatchEvent(new Event("change"));`);
      await waitFor(async () => (await panelPixels([[columns[2], row]])).values[0][1] === 128, "range check off shows the value again");
      // Zoom magnifies without redrawing at another size.
      await choose("Zoom", "4");
      assert.equal(await run(`const c = document.querySelector(${JSON.stringify(panel)}); return c.classList.contains("zoomed") && c.style.width`), "1024px");
      assert.equal(await run(`return document.querySelector(${JSON.stringify(panel)}).width`), width);
      await choose("Zoom", "1");
      await replace(doc, doc.getText(), SOURCE);
      await doc.save();
      console.log("SHADER_PREVIEW_RANGE passed range check colors, off again, and 4× zoom");

      // Live update off keeps the last result, marked out of date, until
      // Refresh now; turning it back on follows edits again.
      const probePoint = [Math.floor(width * 0.3), Math.floor(width / 2)];
      const green = async () => (await panelPixels([probePoint])).values[0][1];
      const wantGreen = frequency => expected(...probePoint, width, frequency)[1];
      await waitFor(async () => (await status()).state === "ready" && Math.abs(await green() - wantGreen(6)) <= 2, "SOURCE before pausing");
      await run(`const box = document.querySelector('[aria-label="Live update while editing"]'); box.checked = false; box.dispatchEvent(new Event("change"));`);
      await replace(doc, SOURCE, SOURCE.replace("uv.x * 6.0", "uv.x * 3.0"));
      await waitFor(async () => (await status()).state === "stale", "paused preview is out of date");
      assert(Math.abs(await green() - wantGreen(6)) <= 2, "a paused preview keeps the last result");
      await click('[aria-label="Refresh previews now"]');
      await waitFor(async () => (await status()).state === "stale" && Math.abs(await green() - wantGreen(3)) <= 2
        || (await status()).state === "ready" && Math.abs(await green() - wantGreen(3)) <= 2, "Refresh now shows the edit");
      await run(`const box = document.querySelector('[aria-label="Live update while editing"]'); box.checked = true; box.dispatchEvent(new Event("change"));`);
      await replace(doc, doc.getText(), SOURCE);
      await waitFor(async () => (await status()).state === "ready" && Math.abs(await green() - wantGreen(6)) <= 2, "live updates follow edits again");
      await doc.save();
      console.log("SHADER_PREVIEW_LIVE passed pause, out-of-date label, Refresh now and resume");

      // M14F · Dragging a number updates previews before the edit, without
      // compiling during the drag. Releasing writes GLSL once.
      const field = 'input[data-scrub][value="6.0"]';
      await waitFor(() => has(field), "a draggable 6.0 on the canvas");
      await run(`const links = window.tuaLinks = { count: 0 };
        for (const type of [WebGLRenderingContext, WebGL2RenderingContext]) {
          const link = type.prototype.linkProgram;
          type.prototype.linkProgram = function (...args) { links.count++; return link.apply(this, args); };
        }`);
      const links = () => run("return window.tuaLinks.count");
      const showsGreen = (frequency, label) => waitFor(async () => Math.abs(await green() - wantGreen(frequency)) <= 2, label);
      const pressOn = async selector => {
        const at = await point(selector);
        await press(...at);
        await waitFor(() => run(`return document.activeElement === document.querySelector(${JSON.stringify(selector)})`), "press " + selector);
        return at;
      };
      const grab = async () => {
        const [x, y] = await pressOn(field);
        return async dx => {
          await mouse("mouseMoved", x + dx, y, true);
          await frames();
        };
      };
      // Center the card, so the pointer stays inside the graph while dragging.
      await run(`document.querySelector('${field}').closest(".node").click(); document.getElementById("focus-selection").click();`);
      await still();
      const before = doc.version;
      let move = await grab();
      await move(-10);
      await move(-60);
      await showsGreen(3, "the preview follows the drag to 3.0");
      const compiled = await links();
      for (const dx of [-50, -40, -20]) await move(dx);
      await showsGreen(5, "the preview follows the drag to 5.0");
      assert.equal(await run(`return document.querySelector("input.scrubbing").value`), "5.0");
      assert.equal(await links(), compiled, "dragging compiles nothing");
      assert.equal(doc.version, before, "dragging never edits GLSL");
      // Escape restores the authored value and leaves the document alone.
      await browser.send("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
      await browser.send("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
      await showsGreen(6, "Escape returns to the authored value");
      await move(-60);
      const [upX, upY] = await point(field);
      await mouse("mouseReleased", upX - 60, upY, false);
      await frames();
      assert.equal(doc.getText(), SOURCE, "a canceled drag commits nothing");
      // Releasing commits exactly one edit, and the preview never jumps back.
      move = await grab();
      for (const dx of [-10, -30, -60]) await move(dx);
      await showsGreen(3, "the second drag reaches 3.0");
      await run(`const seen = window.tuaSeen = [];
        const canvas = document.querySelector(${JSON.stringify(panel)});
        const sample = () => {
          seen.push(canvas.getContext("2d").getImageData(${probePoint[0]}, ${probePoint[1]}, 1, 1).data[1]);
          if (seen.length < 120) requestAnimationFrame(sample);
        };
        sample();`);
      const [endX, endY] = await point("input.scrubbing");
      await mouse("mouseReleased", endX - 60, endY, false);
      const dragged = SOURCE.replace("uv.x * 6.0", "uv.x * 3.0");
      await waitFor(() => doc.getText() === dragged, "releasing writes the literal");
      assert.equal(doc.version, before + 1, "one drag is one edit");
      await waitFor(() => run("return window.tuaSeen.length >= 120"), "watch the commit");
      const jumped = (await run("return window.tuaSeen")).filter(value => Math.abs(value - wantGreen(3)) > 2);
      assert.deepEqual(jumped, [], "the preview holds the released value until the edit lands");
      await undo();
      await waitFor(() => doc.getText() === SOURCE, "one undo restores the literal");
      await showsGreen(6, "undo restores the preview");
      // Typing previews too, and an unfinished number shows the saved value.
      const type = value => run(`const item = document.querySelector('${field}'); item.focus();
        item.value = ${JSON.stringify(value)}; item.dispatchEvent(new Event("input", { bubbles: true }));`);
      await waitFor(() => has(field), "the field after undo");
      await type("3.0");
      await showsGreen(3, "typing previews before Enter");
      await type("3.0 +");
      await showsGreen(6, "an unfinished number shows the saved value");
      await run(`const item = document.querySelector('${field}'); item.value = "6.0"; item.blur();`);
      assert.equal(doc.getText(), SOURCE);
      await doc.save();
      // The Controls field drives a card thumbnail the same way.
      // A toggle is a layout write, ignored while an edit is in flight. Click
      // until the card shows the wanted state instead of assuming it took.
      const showPixel = on => waitFor(async () => {
        if (await has(final) === on) return !on || await ready(final);
        await click('.node[data-boundary="pixel"] .preview-toggle');
        return false;
      }, (on ? "show" : "hide") + " the Pixel Color thumbnail");
      await showPixel(true);
      await click("#controls-tab");
      const mark = () => run(`const item = [...document.querySelectorAll("#controls-body input[data-scrub]")].find(i => i.value === "6.0");
        if (item) { item.id = "tua-drag"; item.scrollIntoView({ block: "center" }); } return !!item;`);
      await waitFor(mark, "a draggable 6.0 in Controls");
      const small = await run(`return document.querySelector(${JSON.stringify(final + " canvas")}).width`);
      const spot = [Math.floor(small * 0.3), Math.floor(small / 2)];
      const thumbnail = (frequency, label) => waitFor(async () =>
        Math.abs((await pixels(final, [spot])).values[0][1] - expected(...spot, small, frequency)[1]) <= 2, label);
      const [cx, cy] = await pressOn("#tua-drag");
      for (const dx of [-10, -30, -60]) {
        await mouse("mouseMoved", cx + dx, cy, true);
        await frames();
      }
      await thumbnail(3, "the thumbnail follows a Controls drag");
      assert.equal(doc.getText(), SOURCE, "a Controls drag edits nothing until release");
      await mouse("mouseReleased", cx - 60, cy, false);
      await waitFor(() => doc.getText() === dragged, "releasing in Controls writes the literal");
      await undo();
      await waitFor(() => doc.getText() === SOURCE, "one undo restores the Controls edit");
      await thumbnail(6, "the thumbnail follows undo");
      await doc.save();
      await showPixel(false);
      await click("#preview-tab");
      // The RGB swatch previews while its picker is open and commits once.
      const tinted = "vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    vec3 tint = vec3(0.2, 0.6, 1.0);\n    return vec4(tint, 1.0) * color;\n}\n";
      await replace(doc, SOURCE, tinted);
      const middle = [[Math.floor(width / 2), Math.floor(width / 2)]];
      const paints = (rgb, label) => waitFor(async () => {
        const [value] = (await panelPixels(middle)).values;
        return rgb.every((c, i) => Math.abs(value[i] - c) <= 2);
      }, label);
      await paints([51, 153, 255], "the authored tint");
      const pick = (event, value) => run(`const item = [...document.querySelectorAll('#controls-body input[type="color"]')][0];
        if (!item) return false; item.value = "${value}"; item.dispatchEvent(new Event("${event}", { bubbles: true })); return true;`);
      await showPixel(true);
      await click("#controls-tab");
      const tintVersion = doc.version;
      await waitFor(() => pick("input", "#ff9900"), "the RGB swatch");
      await waitFor(async () => {
        const [value] = (await pixels(final, [[Math.floor(small / 2), Math.floor(small / 2)]])).values;
        return [255, 153, 0].every((c, i) => Math.abs(value[i] - c) <= 2);
      }, "the thumbnail follows the swatch");
      assert.equal(doc.version, tintVersion, "an open picker edits nothing");
      await pick("change", "#ff9900");
      await waitFor(() => doc.getText().includes("vec3(1.0, 0.6, 0.0)"), "closing the picker writes the color");
      assert.equal(doc.version, tintVersion + 1);
      // A new source mounts a new thumbnail, which has no pixels at first.
      const middleOf = async () => await ready(final) && (await pixels(final, [[Math.floor(small / 2), Math.floor(small / 2)]])).values[0];
      const thumbShows = (rgb, label) => waitFor(async () => {
        const value = await middleOf();
        return value && rgb.every((c, i) => Math.abs(value[i] - c) <= 2);
      }, label + " (want " + rgb + ")").catch(async error => { throw Error(error.message + ", got " + await middleOf()); });
      await thumbShows([255, 153, 0], "the committed color");
      // The swatch on the card behaves the same way.
      const card = (event, value) => run(`const item = document.querySelector('.node input[type="color"][value="#ff9900"]');
        if (!item) return false; item.value = "${value}"; item.dispatchEvent(new Event("${event}", { bubbles: true })); return true;`);
      for (const color of ["#00ff99", "#3366ff"]) await waitFor(() => card("input", color), "the swatch on the card");
      await thumbShows([51, 102, 255], "the thumbnail follows the card swatch");
      assert.equal(doc.version, tintVersion + 1, "picking on a card edits nothing yet");
      await card("change", "#3366ff");
      await waitFor(() => doc.getText().includes("vec3(0.2, 0.4, 1.0)"), "closing the card's picker writes the color");
      assert.equal(doc.version, tintVersion + 2, "one pick is one edit");
      // One shared number, whole numbers and a calculated alpha get one too.
      for (const [before, shown, after] of [
        ["vec3(1.0), 1.0", "#ffffff", "vec3(0.2, 0.4, 1.0), 1.0"],
        ["vec3(1, 0, 0), 1.0", "#ff0000", "vec3(0.2, 0.4, 1.0), 1.0"],
        ["0.0, 0.0, 0.0, 0.5 + 0.5 * step(0.0, uv.x)", "#000000", "0.2, 0.4, 1.0, 0.5 + 0.5 * step(0.0, uv.x)"],
      ]) {
        const source = `vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return vec4(${before});\n}\n`;
        await replace(doc, doc.getText(), source);
        const picker = (event, value) => run(`const item = document.querySelector('.node input[type="color"][value="${shown}"]');
          if (!item) return false; item.value = "${value}"; item.dispatchEvent(new Event("${event}", { bubbles: true })); return true;`);
        const opened = doc.version;
        await waitFor(() => picker("input", "#3366ff"), "a swatch for " + before);
        await thumbShows([51, 102, 255], "the thumbnail follows the swatch of " + before);
        assert.equal(doc.version, opened, "an open picker edits nothing");
        await picker("change", "#3366ff");
        await waitFor(() => doc.getText() === source.replace(before, after), "the picked color in " + before);
        assert.equal(doc.version, opened + 1, "one pick is one edit");
      }
      // A runtime input gets a swatch whatever its name is.
      await replace(doc, doc.getText(), "extern vec3 glowAmount;\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return vec4(glowAmount, 1.0);\n}\n");
      await click("#preview-tab");
      await waitFor(() => run(`const item = document.querySelector('.preview-fields[data-input="glowAmount"] input[type="color"]');
        if (!item) return false; item.value = "#3366ff"; item.dispatchEvent(new Event("input", { bubbles: true })); return true;`), "a swatch for a vec3 input");
      await thumbShows([51, 102, 255], "the thumbnail follows an input's swatch");
      // A number input can move. Pausing holds it at the chosen second.
      const moving = "extern number amount;\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return vec4(vec3(amount), 1.0);\n}\n";
      const set = (label, value, event) => run(`const item = document.querySelector('[aria-label="${label}"]');
        item.value = "${value}"; item.dispatchEvent(new Event("${event}", { bubbles: true }));`);
      await replace(doc, doc.getText(), moving);
      await waitFor(() => has('[aria-label="amount motion"]'), "a motion picker for a number");
      await set("amount motion", "loop", "change");
      const seconds = () => run(`return Number(document.querySelector('[aria-label="Time in seconds"]').value)`);
      await waitFor(async () => await seconds() > 0.1, "choosing a motion plays it");
      assert.match(await run(`return document.querySelector('#preview-body [data-input="amount"]').closest(".preview-row").querySelector(".preview-origin").textContent`), /^Loop · 0\.\d\d$/);
      await screenshot("preview-motion");
      await click('.preview-section button[aria-pressed="true"]');
      await set("amount curve", "quadin", "change");
      await set("Time in seconds", "1", "change");
      await thumbShows([64, 64, 64], "half way through a quadin loop is 0.25");
      await set("amount to", "2", "input");
      await thumbShows([128, 128, 128], "To scales the motion");
      await click('[aria-label="Copy as Lua shader:send calls"]');
      await waitFor(async () => await vscode.env.clipboard.readText() === 'shader:send("amount", 2 * Tween.easing.quadin(love.timer.getTime() / 2 % 1))', "copy a motion as Lua");
      assert.equal(doc.getText(), moving, "a motion never edits GLSL");
      await set("amount motion", "fixed", "change");
      await waitFor(() => has('#preview-body [data-input="amount"] input[aria-label="amount"]'), "return to one value");
      console.log("SHADER_PREVIEW_MOTION passed play, pause, curve, range, Copy as Lua and fixed");
      await click("#controls-tab");
      await replace(doc, doc.getText(), tinted.replace("0.2, 0.6, 1.0", "0.2, 0.4, 1.0"));
      await thumbShows([51, 102, 255], "the thumbnail of the tint again");
      console.log("SHADER_PREVIEW_SWATCH passed picking in Controls and on a card with one edit each");

      // Drag the number `from` inside `root` by `dx`, checking the preview
      // before the release and the single edit after it.
      const dragNumber = async (root, from, dx, rgb, to) => {
        const text = doc.getText();
        const version = doc.version;
        await waitFor(() => run(`document.getElementById("tua-drag")?.removeAttribute("id");
          const item = [...document.querySelectorAll(${JSON.stringify(root + " input[data-scrub]")})].find(i => i.value === "${from}");
          if (item) { item.id = "tua-drag"; item.scrollIntoView({ block: "center" }); } return !!item;`), "a draggable " + from + " in " + root);
        const [x, y] = await pressOn("#tua-drag");
        for (const step of [Math.sign(dx) * 10, dx / 2, dx]) {
          await mouse("mouseMoved", x + step, y, true);
          await frames();
        }
        await thumbShows(rgb, from + " previews as " + to);
        assert.equal(doc.version, version, "dragging " + from + " edits nothing");
        await mouse("mouseReleased", x + dx, y, false);
        await waitFor(() => doc.getText() === text.replace(from, to), "releasing writes " + to);
        assert.equal(doc.version, version + 1);
        await thumbShows(rgb, to + " after the edit");
      };
      // Literals in position(), and in a helper both stages compile.
      const twoStage = "varying float lift;\nfloat shade(float x)\n{\n    return x * 0.5;\n}\n\n#ifdef VERTEX\nvec4 position(mat4 transform, vec4 pos)\n{\n    lift = 0.25;\n    return transform * pos;\n}\n#endif\n\n#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return vec4(lift, shade(1.0), 0.0, 1.0) * color;\n}\n#endif\n";
      await replace(doc, doc.getText(), twoStage);
      await thumbShows([64, 128, 0], "the two-stage shader");
      await dragNumber("#controls-body", "0.25", 50, [128, 128, 0], "0.5");
      await replace(doc, doc.getText(), twoStage);
      await thumbShows([64, 128, 0], "the two-stage shader again");
      await dragNumber("#controls-body", "0.5", -50, [64, 64, 0], "0.25");
      console.log("SHADER_PREVIEW_STAGES passed dragging position() and shared helper literals");

      // Preset controls in the Inspector: white flashes toward red.
      const flash = templates.find(t => t.op.id === "sample:hit-flash").source.replace("vec4(1.0, 1.0, 1.0, 1.0)", "vec4(1.0, 0.0, 0.0, 1.0)");
      assert(flash.includes("vec4(1.0, 0.0, 0.0, 1.0), 0.65"), flash);
      await replace(doc, doc.getText(), flash);
      await thumbShows([255, 89, 89], "the Hit Flash preset");
      await run(`document.querySelector('.node[data-kind="function_call"][data-label^="tuaPresetHitFlash("]').dispatchEvent(new MouseEvent("click", { bubbles: true }))`);
      await click("#inspect-tab");
      await dragNumber(".preset-field", "0.65", -50, [255, 153, 153], "0.4");
      const flashVersion = doc.version;
      const picker = event => run(`const item = document.querySelector('.preset-field input[type="color"]');
        if (!item) return false; item.value = "#0000ff"; item.dispatchEvent(new Event("${event}", { bubbles: true })); return true;`);
      await waitFor(() => picker("input"), "the preset color picker");
      await thumbShows([153, 153, 255], "the preset color previews");
      // A late selection reply redraws the Inspector. It must not replace an
      // open picker, or take focus from a field clicked in the meantime.
      const kept = await run(`const item = document.querySelector('.preset-field input[type="color"]');
        document.activeElement.blur();
        window.dispatchEvent(new MessageEvent("message", { data: { type: "selection", documentVersion: ${doc.version},
          id: document.querySelector('.node[aria-pressed="true"]').dataset.node, text: "late reply" } }));
        return [item.isConnected, document.querySelector(".inspect-source textarea")?.value];`);
      assert.deepEqual(kept, [true, "late reply"], "a late reply keeps the preset picker");
      await frames();
      await thumbShows([153, 153, 255], "the preset color still previews");
      assert.equal(doc.version, flashVersion);
      await picker("change");
      await waitFor(() => doc.getText().includes("vec4(0.0, 0.0, 1.0, 1.0), 0.4"), "closing the preset picker writes the color");
      assert.equal(doc.version, flashVersion + 1);
      // Focus a field between selecting its card and the reply for that card.
      const call = '.node[data-kind="function_call"][data-label^="tuaPresetHitFlash("]';
      await waitFor(() => run(`return !!document.querySelector(${JSON.stringify(call)})
        && !document.querySelector("#status").textContent.includes("Updating")`), "the edited preset call");
      const focused = await run(`const node = document.querySelector(${JSON.stringify(call)});
        document.querySelector('.node[data-label^="vec4("]').click();
        node.click();
        const field = document.querySelector(".preset-field input[data-scrub]");
        field.focus();
        const source = () => document.querySelector(".inspect-source textarea")?.value;
        const before = source();
        window.dispatchEvent(new MessageEvent("message", { data: { type: "selection", documentVersion: ${doc.version},
          id: node.dataset.node, text: "late reply" } }));
        const result = [before ?? null, source(), document.activeElement === field];
        field.blur();
        return result;`);
      assert.deepEqual(focused, [null, "late reply", true], "the reply leaves focus in the preset field");
      // Controls and Preview are drawn by now. Their hidden fields must not
      // catch the focus meant for the Inspector.
      await run(`const node = document.querySelector('.node[data-label="image"], .node[data-kind="parameter_declaration"]');
        node.click();
        node.focus();
        node.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));`);
      await waitFor(() => run('return !!document.activeElement.closest("#inspector-body")'), "Enter on a card moves into the Inspector");
      console.log("SHADER_PREVIEW_PRESET passed dragging a preset number and picking its color");
      await showPixel(false);
      await click("#preview-tab");
      await replace(doc, doc.getText(), SOURCE);
      await doc.save();
      console.log("SHADER_PREVIEW_DRAG passed dragging and typing a literal without compiling, cancel, one edit on release and undo");

      // M14E/M14F · Project images: a custom sprite and an Image input,
      // compared with stock LÖVE drawing the same files.
      const sourceDir = path.dirname(fixtures.shaderGraphWave);
      const controlsText = fs.readFileSync(path.join(examples, "controls.glsl"), "utf8");
      await replace(doc, doc.getText(), controlsText);
      await waitFor(() => run(`return [...(document.querySelector('[aria-label="noiseMap image"]')?.options || [])].some(o => o.value === "detail.png")`),
        "project images listed for noiseMap");
      await choose("noiseMap image", "detail.png");
      await choose("Sprite", "custom");
      await waitFor(() => run(`return [...document.querySelector('[aria-label="Sprite image"]').options].some(o => o.value === "player.png")`),
        "project images listed for the sprite");
      await choose("Sprite image", "player.png");
      const assets = { sprite: path.join(sourceDir, "player.png"), images: { noiseMap: path.join(sourceDir, "detail.png") } };
      // Compare the pinned Pixel Color with stock LÖVE; `rgb` skips alpha
      // for an opaque screenshot.
      const matchLove = async (label, text, options, rgbOnly = false, withAssets = assets) => {
        await waitFor(async () => (await status()).version === String(doc.version) && (await status()).state === "ready", label + " inputs", 20000);
        const want = lovePixels(love, text, width, grid, true, "alpha", { ...withAssets, values: await shownInputs() }, options);
        let last;
        const ok = await waitFor(async () => {
          const shown = await status();
          if (shown.state !== "ready" || shown.version !== String(doc.version)) return false;
          last = (await panelPixels(grid)).values;
          return last.every((value, i) => {
            const [r, g, b, a] = want[i];
            if (!rgbOnly && Math.abs(value[3] - a) > 2) return false;
            return (!rgbOnly && a < 16) || [r, g, b].every((c, k) => Math.abs(value[k] - c) <= (rgbOnly || a >= 128 ? 2 : 6));
          });
        }, label).then(() => true, () => false);
        assert(ok, label + ": webview " + JSON.stringify(last?.slice(0, 4)) + " LÖVE " + JSON.stringify(want.slice(0, 4)));
      };
      await matchLove("custom sprite and noiseMap, linear", controlsText);
      await choose("Filter", "nearest");
      await matchLove("custom sprite and noiseMap, nearest", controlsText, { filter: "nearest" });
      await choose("Filter", "linear");
      await click('[aria-label="Copy as Lua shader:send calls"]');
      await waitFor(async () => (await vscode.env.clipboard.readText()).includes('shader:send("noiseMap", love.graphics.newImage("detail.png"))'),
        "Copy as Lua loads the chosen image");
      assert.equal(doc.getText(), controlsText, "choosing images never edits GLSL");

      // M14E · A quad, sprite size and wrap mode match newQuad, the draw's
      // scale and setWrap. detail.png is 3 x 2, so it also covers repeating
      // an image whose sides are not powers of two.
      const tiled = "extern Image noiseMap;\nvec4 effect(vec4 color, Image sprite, vec2 uv, vec2 screen)\n{\n"
        + "    vec4 tile = Texel(noiseMap, screen / 29.0 + vec2(0.013));\n"
        + "    return vec4(mix(Texel(sprite, uv).rgb, tile.rgb, 0.5), 1.0);\n}\n";
      await replace(doc, doc.getText(), tiled);
      const setQuad = values => run(`const fields = [...document.querySelectorAll('input[aria-label^="Quad "]')];
        ${JSON.stringify(values)}.forEach((value, i) => { fields[i].value = value; });
        fields[0].dispatchEvent(new Event("input"));`);
      const quadNote = () => run('return document.querySelector(\'input[aria-label="Quad x"]\').closest(".preview-row").querySelector(".preview-origin").textContent');
      const matchQuad = async (wrap, quad, longest, drawnWidth, drawnHeight) => {
        await choose("Wrap", wrap);
        await choose("Sprite size", String(longest));
        await setQuad(quad);
        assert.match(await quadNote(), new RegExp("^" + quad[2] + " × " + quad[3] + " of 902 × 902 px, drawn at " + drawnWidth + " × " + drawnHeight));
        const samples = [];
        for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) samples.push([Math.floor((x + 0.5) * drawnWidth / 8), Math.floor((y + 0.5) * drawnHeight / 8)]);
        const want = lovePixels(love, tiled, width, samples, true, "alpha", assets, { wrap, quad, width: drawnWidth, height: drawnHeight });
        assert(new Set(want.map(String)).size >= 8, "the reference varies");
        // The panel centers the drawn pixels and enlarges them without smoothing.
        const scale = Math.min(width / drawnWidth, width / drawnHeight);
        const shownAt = samples.map(([x, y]) => [Math.floor((width - drawnWidth * scale) / 2 + (x + 0.5) * scale),
          Math.floor((width - drawnHeight * scale) / 2 + (y + 0.5) * scale)]);
        let last;
        await waitFor(async () => {
          const shown = await status();
          if (shown.state !== "ready" || shown.version !== String(doc.version)) return false;
          last = (await panelPixels(shownAt)).values;
          return last.every((value, i) => value.every((c, k) => Math.abs(c - want[i][k]) <= 2));
        }, wrap + " quad").catch(error => {
          throw Error(error.message + ": webview " + JSON.stringify(last?.slice(0, 4)) + " LÖVE " + JSON.stringify(want.slice(0, 4)));
        });
      };
      await matchQuad("repeat", [300, 250, 400, 200], 128, 128, 64);
      // One frame of a sheet: spriteQuad follows the Quad fields.
      const sheetText = fs.readFileSync(path.join(examples, "sprite-sheet.glsl"), "utf8");
      await replace(doc, doc.getText(), sheetText);
      await choose("Wrap", "clamp");
      const frameQuad = [129 * 3, 129, 128, 128];
      await setQuad(frameQuad);
      await waitFor(async () => (await shownInputs()).spriteQuad === "{ 0.429047, 0.143016, 0.141907, 0.141907 }", "spriteQuad follows the quad");
      await choose("Sprite size", "fill");
      await screenshot("preview-sheet");
      await matchLove("one frame of a sheet", sheetText, { quad: frameQuad }, false, { sprite: assets.sprite });
      console.log("SHADER_PREVIEW_SHEET passed spriteQuad following the quad and one frame against stock LÖVE");
      await replace(doc, doc.getText(), tiled);
      // Buttons keep their text on one line inside a narrow panel.
      const cut = await run(`const body = document.querySelector("#preview-body");
        return [...body.querySelectorAll("button")].filter(b => b.offsetParent && (b.scrollWidth > b.clientWidth + 1 || b.offsetHeight > 32
          || b.getBoundingClientRect().right > body.getBoundingClientRect().right)).map(b => b.textContent);`);
      assert.deepEqual(cut, [], "preview buttons fit their text");
      await run('document.querySelector(\'[aria-label="Quad x"]\').scrollIntoView({ block: "center" })');
      await screenshot("preview-quad");
      // Bloom draws twice. The preview adds it up, or shows one draw.
      const bloom = templates.find(t => t.op.title === "Bloom").source;
      const sheetOnly = { sprite: assets.sprite };
      const offscreen = () => run("return window.offscreenDraws");
      await run(`window.offscreenDraws = 0;
        for (const type of [WebGLRenderingContext.prototype, WebGL2RenderingContext.prototype]) {
          const bind = type.bindFramebuffer;
          type.bindFramebuffer = function (target, framebuffer) {
            if (framebuffer) window.offscreenDraws++;
            return bind.call(this, target, framebuffer);
          };
        }`);
      const passesShown = () => run(`return !document.querySelector('[aria-label="Passes"]').closest(".preview-row").hidden`);
      await choose("Wrap", "clamp");
      await choose("Sprite size", "fill");
      await setQuad(frameQuad);
      await replace(doc, doc.getText(), sheetText);
      await matchLove("one draw", sheetText, { quad: frameQuad }, false, sheetOnly);
      assert.equal(await passesShown(), false, "Passes is only for shaders that draw twice");
      assert.equal(await offscreen(), 0, "a shader without passDirection draws once");
      await replace(doc, doc.getText(), bloom);
      for (const passes of ["finished", "across", "down"]) {
        await waitFor(passesShown, "the Passes menu");
        await choose("Passes", passes);
        await matchLove("Bloom, " + passes, bloom, { quad: frameQuad, passes }, false, sheetOnly);
        await screenshot("preview-bloom-" + passes);
      }
      assert(await offscreen() > 0, "Bloom draws offscreen");
      await choose("Passes", "finished");
      await matchLove("Bloom, changed strength", await (async () => {
        const stronger = bloom.replace(/8\.0, 2\.0\)/, "8.0, 4.0)");
        assert.notEqual(stronger, bloom);
        await replace(doc, doc.getText(), stronger);
        return stronger;
      })(), { quad: frameQuad, passes: "finished" }, false, sheetOnly);
      // Copy as Lua is a working game loop for the same picture.
      await click('[aria-label="Copy as Lua shader:send calls"]');
      await waitFor(async () => (await vscode.env.clipboard.readText()).includes("local function drawBloom()"), "Copy as Lua draws twice");
      await matchLove("Bloom, copied Lua", doc.getText(), { quad: frameQuad, copied: await vscode.env.clipboard.readText(), target: "screen" }, true, sheetOnly);
      // Range check reads the finished picture, before LÖVE clamps it.
      await choose("Sprite", "square");
      const rangeBox = '[aria-label^="Range check"]';
      await click(rangeBox);
      await waitFor(async () => String((await panelPixels([[width / 2, width / 2]])).values[0].slice(0, 3)) === "255,115,0", "orange where the glow burns out");
      await click(rangeBox);
      await choose("Sprite", "custom");
      await choose("Sprite image", "player.png");
      await setQuad(frameQuad);
      console.log("SHADER_PREVIEW_BLOOM passed the finished glow, both draws, Copy as Lua and range check against stock LÖVE, with no extra draws elsewhere");
      await replace(doc, doc.getText(), tiled);
      await matchQuad("repeat", [-451, 0, 1804, 902], 64, 64, 32);
      await matchQuad("mirroredrepeat", [-451, 0, 902, 1804], 128, 64, 128);
      await matchQuad("clamp", [600, 600, 500, 500], 64, 64, 64);
      // Derivatives need WebGL 1, which cannot repeat this image. Say so.
      const derived = tiled.replace("vec2(0.013)", "fwidth(uv)");
      await replace(doc, doc.getText(), derived);
      await waitFor(async () => (await status()).state === "ready" && (await status()).version === String(doc.version), "clamp with derivatives");
      await choose("Wrap", "repeat");
      await waitFor(async () => /cannot repeat a 902 × 902 image/.test((await status()).text), "explain the repeat limit");
      await choose("Wrap", "clamp");
      await waitFor(async () => (await status()).state === "ready", "clamp recovers");
      assert.equal(doc.getText(), derived, "scene settings never edit GLSL");
      await choose("Sprite size", "fill");
      await choose("Sprite", "square");
      assert.equal(await quadNote(), "Whole image, 128 × 128 px, stretched to fill", "changing the sprite clears its quad");
      console.log("SHADER_PREVIEW_QUAD passed quads, sizes, repeat and mirrored repeat against stock LÖVE, and the derivative limit");
      await replace(doc, doc.getText(), SOURCE);
      await doc.save();
      console.log("SHADER_PREVIEW_ASSETS passed custom sprite and Image input against stock LÖVE with linear and nearest filters, and Copy as Lua");

      // Drawing to the screen flips love_PixelCoord back to the top-left,
      // like a Canvas. Shaders that read screen coordinates must agree.
      await choose("Target", "screen");
      for (const name of ["love-inputs.glsl", "screen-print.glsl"]) {
        const text = fs.readFileSync(path.join(examples, name), "utf8");
        await replace(doc, doc.getText(), text);
        await matchLove(name + " on the screen", text, { target: "screen" }, true, {});
      }
      await choose("Target", "canvas");
      await replace(doc, doc.getText(), SOURCE);
      await doc.save();
      console.log("SHADER_PREVIEW_SCREEN passed screen-coordinate shaders on the screen target against stock LÖVE");

      // M14G · TUA_PREVIEW is always defined; user macros are opt-in.
      const defined = "vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    vec3 shade = vec3(0.2);\n"
        + "#ifdef TUA_PREVIEW\n    shade.g = 0.6;\n#endif\n#ifdef FANCY\n    shade.b = 0.9;\n#endif\n"
        + "    return vec4(shade, 1.0) * color;\n}\n";
      await replace(doc, doc.getText(), defined);
      const center = [[Math.floor(width / 2), Math.floor(width / 2)]];
      const shows = async rgb => {
        const shown = await status();
        if (shown.state !== "ready" || shown.version !== String(doc.version)) return false;
        const [value] = (await panelPixels(center)).values;
        return rgb.every((c, k) => Math.abs(value[k] - c) <= 2);
      };
      await waitFor(() => shows([51, 153, 51]), "TUA_PREVIEW is defined in previews");
      await waitFor(() => run(`return !!document.querySelector('[aria-label="Define FANCY"]')`), "FANCY is offered");
      await run(`const box = document.querySelector('[aria-label="Define FANCY"]'); box.checked = true; box.dispatchEvent(new Event("change"));`);
      await waitFor(() => shows([51, 153, 230]), "a checked define changes the preview");
      assert.equal(doc.getText(), defined, "defines never edit GLSL");
      await run(`const box = document.querySelector('[aria-label="Define FANCY"]'); box.checked = false; box.dispatchEvent(new Event("change"));`);
      await waitFor(() => shows([51, 153, 51]), "unchecking restores the preview");
      await replace(doc, doc.getText(), SOURCE);
      await doc.save();
      console.log("SHADER_PREVIEW_DEFINES passed TUA_PREVIEW, an opt-in user define and unchanged GLSL");

      // M14G · Values inside a helper are captured at a chosen call site.
      const helperText = "float shade(float x)\n{\n    float lifted = x * 0.5 + 0.25;\n    return lifted;\n}\n\n"
        + "vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    float a = shade(uv.x);\n    float b = shade(uv.y);\n"
        + "    return vec4(a, b, 0.0, 1.0) * color;\n}\n";
      await replace(doc, doc.getText(), helperText);
      // Follow the selection again instead of the pinned Pixel Color.
      if (await run('return document.querySelector(".preview-header small").textContent === "Pinned"')) await click(".preview-header button");
      const lifted = '.node[data-label="x * 0.5 + 0.25"]';
      await waitFor(() => run(`return !!document.querySelector(${JSON.stringify(lifted)} + " .preview-toggle")`), "helper value offers a preview");
      await click(lifted + " strong");
      await waitFor(() => run('return !document.querySelector(\'[aria-label="Call site"]\').closest(".preview-row").hidden'), "call site picker");
      const at = [Math.floor(width * 0.25), Math.floor(width * 0.75)];
      const grayAt = value => Math.round((value * 0.5 + 0.25) * 255);
      const [u, v] = at.map(c => (c + 0.5) / width);
      const helperShows = async want => {
        const shown = await status();
        if (shown.state !== "ready" || shown.version !== String(doc.version)) return false;
        const [value] = (await panelPixels([at])).values;
        return Math.abs(value[0] - want) <= 2 && Math.abs(value[1] - want) <= 2;
      };
      await waitFor(() => helperShows(grayAt(u)), "first call captures shade(uv.x)");
      await choose("Call site", "1");
      await waitFor(() => helperShows(grayAt(v)), "call 2 captures shade(uv.y)");
      assert.match(await run('return document.querySelector(".preview-status").textContent'), /Call 2/);
      await choose("Call site", "0");
      await waitFor(() => helperShows(grayAt(u)), "call 1 captures shade(uv.x)");
      assert.equal(doc.getText(), helperText, "helper previews never edit GLSL");

      // A helper shared by both stages compiles into each, and shows only
      // its pixel calls: one is inside the return, and position() has one too.
      const tone = "float tone(float x)\n{\n    float warm = x * 0.5;\n    return warm;\n}\n\n";
      const sharedText = tone + helperText.replace("lifted = x * 0.5 + 0.25", "lifted = tone(x) + 0.25")
        .replace("vec4 effect", "float grow(float x)\n{\n    float more = x + 1.0;\n    return more;\n}\n\n#ifdef VERTEX\n"
          + "vec4 position(mat4 transform, vec4 pos)\n{\n    pos.x += shade(0.0) - 0.25 + grow(0.0) - 1.0;\n    return transform * pos;\n}\n#endif\n\n#ifdef PIXEL\nvec4 effect")
        .replace("    float b = shade(uv.y);\n    return vec4(a, b,", "    return vec4(a, shade(uv.y),") + "#endif\n";
      await replace(doc, doc.getText(), sharedText);
      const warm = '.node[data-label="x * 0.5"]';
      const sharedLifted = '.node[data-label="tone(x) + 0.25"]';
      await waitFor(() => has(sharedLifted + " .preview-toggle"), "a shared helper value offers a preview");
      assert(await has('.node[data-label="x + 1.0"]'), "position()'s helper is on the canvas");
      assert(await has('.node[data-label="x + 1.0"] .preview-toggle'), "position()'s helper offers a preview too");
      // Opening the helper from its second call shows that call, on the card
      // and in the Preview tab.
      await click('.node[data-label="shade(uv.y)"] .drill');
      await waitFor(async () => await has(sharedLifted) && !await has(warm), "shade() opened from its second call");
      await click(sharedLifted + " strong");
      await waitFor(() => helperShows(grayAt(v)), "the Preview tab shows the opened call");
      assert.equal(await run('return document.querySelector(\'[aria-label="Call site"]\').value'), "1");
      await click(sharedLifted + " .preview-toggle");
      const holder = sharedLifted + " [data-preview-node]";
      const cardShows = async want => {
        if (!await ready(holder)) return false;
        const side = await run(`return document.querySelector(${JSON.stringify(holder + " canvas")}).width`);
        const near = value => Math.round((Math.floor(side * value) + 0.5) / side * 0.5 * 255 + 0.25 * 255);
        const [value] = (await pixels(holder, [[Math.floor(side * 0.25), Math.floor(side * 0.75)]])).values;
        return Math.abs(value[0] - near(want)) <= 2;
      };
      await waitFor(() => cardShows(0.75), "the thumbnail shows the opened call");
      await choose("Call site", "0");
      await waitFor(async () => await helperShows(grayAt(u)) && await cardShows(0.25), "both follow the Call site picker");
      // A helper opened from this one keeps showing the same call.
      await choose("Call site", "1");
      await click('.node[data-label="tone(x)"] .drill');
      await waitFor(() => has(warm), "tone() opened from shade()");
      await click(warm + " strong");
      await waitFor(() => helperShows(Math.round(v * 0.5 * 255)), "the nested helper keeps the second call");
      assert.equal(doc.getText(), sharedText, "shared helper previews never edit GLSL");
      await run('const scope = document.querySelector("#scope"); scope.value = ""; scope.dispatchEvent(new Event("change"));');
      await replace(doc, doc.getText(), SOURCE);
      await doc.save();
      // M14G · position() values and shapes on a mesh, against a LÖVE Mesh.
      const bend = "sin(pos.y * 0.05) * 0.5 + 0.5";
      const vertexText = "varying vec2 meshUV;\n\n#ifdef VERTEX\nvec4 position(mat4 transform, vec4 pos)\n{\n"
        + "    float wave = " + bend + ";\n    vec2 half_uv = VertexTexCoord.xy * 0.5;\n    meshUV = half_uv;\n    pos.x += wave * 24.0;\n    return transform * pos;\n}\n#endif\n\n"
        + "#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    vec2 read = meshUV;\n    return vec4(read, 0.5, 1.0) * color;\n}\n#endif\n";
      const margin = Math.round(width / 8);
      const onMesh = { mesh: { cells: 16, margin } };
      await replace(doc, doc.getText(), vertexText);
      const waveCard = '.node[data-label="' + bend + '"]';
      await waitFor(() => has(waveCard + " .preview-toggle"), "a position() value offers a preview");
      await click(waveCard + " strong");
      await matchLove("position() value on a mesh", vertexText.replace("varying vec2 meshUV;", "varying vec2 meshUV; varying float shown;")
        .replace("    meshUV =", "    shown = wave;\n    meshUV =").replace("vec4(read, 0.5, 1.0) * color", "vec4(vec3(shown), 1.0)"), onMesh, false, {});
      const panelStatus = () => run('return document.querySelector(".preview-status").textContent');
      assert.match(await panelStatus(), /16 × 16 mesh\. love\.graphics\.draw uses only a sprite's 4 corners/);
      await choose("Mesh", "1");
      await matchLove("position() value on 4 corners", vertexText.replace("varying vec2 meshUV;", "varying vec2 meshUV; varying float shown;")
        .replace("    meshUV =", "    shown = wave;\n    meshUV =").replace("vec4(read, 0.5, 1.0) * color", "vec4(vec3(shown), 1.0)"), { mesh: { cells: 1, margin } }, false, {});
      assert.equal(await panelStatus(), "");
      await choose("Mesh", "auto");
      // Pixel Color stays a sprite unless a mesh is chosen.
      await click('.node[data-boundary="pixel"] strong');
      await matchLove("a sprite's 4 corners", vertexText, {}, false, {});
      await choose("Mesh", "16");
      await matchLove("Pixel Color on a mesh", vertexText, { mesh: { cells: 16, margin: 0 } }, false, {});
      await choose("Mesh", "auto");
      // Vertex Position shows the bent sprite with the mesh ruled over it.
      await click('.node[data-boundary="vertex"] strong');
      await waitFor(() => run('return document.querySelector(".preview-header strong").textContent === "Vertex Position"'), "the Preview tab follows Vertex Position");
      const column = y => Array.from({ length: width }, (_, x) => [x, y]);
      const ruled = value => Math.abs(value[0] - 77) < 4 && Math.abs(value[1] - 191) < 4 && value[2] > 250;
      await waitFor(async () => {
        const shown = await status();
        if (shown.state !== "ready" || shown.version !== String(doc.version)) return false;
        // Between two ruled rows, the left edge follows the shader's offset.
        const y = margin + Math.floor((width - margin * 2) * 0.3);
        const first = (await panelPixels(column(y))).values.findIndex(ruled);
        const want = margin + (Math.sin((y - margin) * 0.05) * 0.5 + 0.5) * 24;
        return Math.abs(first - want) <= 3;
      }, "mesh lines follow the bend");
      await click('.node[data-boundary="vertex"] .preview-toggle');
      await waitFor(() => ready('[data-preview-final="vertex"]'), "the Vertex Position thumbnail");
      await click(waveCard + " .preview-toggle");
      await screenshot("vertex-preview");
      // A stage wire shows its vertices beside what the pixel stage reads.
      await run(`const edge = document.querySelector(".react-flow__edge.stage-wire");
        (edge.querySelector(".react-flow__edge-interaction") || edge.querySelector("path")).dispatchEvent(new MouseEvent("click", { bubbles: true }));`);
      await waitFor(() => has('[data-stage-wire="meshUV"]'), "inspect the stage wire");
      await click("#inspect-tab");
      const [dots, read] = ["points", "mesh"].map(end => '[data-preview-view="' + end + '"]');
      await waitFor(async () => await ready(dots) && await ready(read), "both ends of the stage wire");
      const side = await run(`return document.querySelector(${JSON.stringify(read + " canvas")}).width`);
      const pad = Math.round(side / 8);
      const inner = side - pad * 2;
      // Vertex (8, 2) of the mesh, moved by the shader; then a cell's middle.
      const vertexAt = (i, j) => [pad + inner * i / 16 + (Math.sin(inner * j / 16 * 0.05) * 0.5 + 0.5) * 24, pad + inner * j / 16].map(Math.floor);
      const spots = [vertexAt(8, 2), vertexAt(8.5, 2.5)];
      const [atDots, atRead] = [(await pixels(dots, spots)).values, (await pixels(read, spots)).values];
      const uvNear = (value, i, j) => Math.abs(value[0] - i / 32 * 255) <= 6 && Math.abs(value[1] - j / 32 * 255) <= 6 && value[2] <= 2;
      assert(uvNear(atDots[0], 8, 2) && uvNear(atRead[0], 8, 2), "a vertex and the pixels on it agree: " + JSON.stringify([atDots, atRead]));
      assert(uvNear(atRead[1], 8.5, 2.5), "pixels between vertices read the blend: " + JSON.stringify(atRead));
      assert(!uvNear(atDots[1], 8.5, 2.5), "vertices leave gaps between them: " + JSON.stringify(atDots));
      assert.match(await run('return document.querySelector("[data-preview-note]").textContent'), /16 × 16 mesh/);
      await screenshot("stage-wire-preview");
      assert.equal(doc.getText(), vertexText, "vertex previews never edit GLSL");
      await click("#preview-tab");
      await replace(doc, doc.getText(), SOURCE);
      await doc.save();
      // Other directives beside the stage guards keep the graph and previews.
      const directives = "#define PI 3.14159\n#define SAT(v) clamp(v, 0.0, 1.0)\n\n#ifdef VERTEX\nvec4 position(mat4 transform, vec4 pos)\n{\n"
        + "    float lift = VertexTexCoord.y * PI;\n#ifdef WOBBLE\n    pos.x += 20.0;\n#endif\n    return transform * pos;\n}\n#endif\n\n"
        + "#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    vec3 tint = SAT(vec3(uv.x * PI, uv.y, 0.5));\n    return vec4(tint, 1.0) * color;\n}\n#endif\n";
      await replace(doc, doc.getText(), directives);
      for (const card of ['[data-boundary="pixel"]', '[data-boundary="vertex"]', '[data-label="VertexTexCoord.y * PI"]', '[data-label="uv.x * PI"]']) {
        await waitFor(() => has(".node" + card + " .preview-toggle"), card + " offers a preview beside #define");
      }
      await click('.node[data-boundary="pixel"] strong');
      await matchLove("Pixel Color beside #define and #ifdef", directives, {}, false, {});
      await screenshot("directives");
      assert(await has(".react-flow__handle.target.connectable"), "inputs accept a canvas connection");
      assert(await run('return document.querySelector(".preview-hidden").hidden'), "nothing is hidden");
      // A second position() cannot be read. Pixel previews stay, with a reason.
      const version = shift => "vec4 position(mat4 transform, vec4 pos)\n{\n    pos.x += " + shift + ";\n    return transform * pos;\n}\n";
      const wobbles = "#ifdef VERTEX\n#ifdef WOBBLE\n" + version("20.0") + "#else\n" + version("0.0") + "#endif\n#endif\n\n"
        + "#define PI 3.14159\n" + directives.slice(directives.indexOf("#define SAT"), directives.indexOf("#ifdef VERTEX"))
        + directives.slice(directives.indexOf("#ifdef PIXEL"));
      await replace(doc, doc.getText(), wobbles);
      await waitFor(() => run('return /^Lines 3, 9: position\\(\\) is inside a conditional block/.test(document.querySelector(".preview-hidden").textContent)'), "the Preview tab names the unread position()");
      await matchLove("Pixel Color beside a conditional position()", wobbles, {}, false, {});
      // Wires are shown but change only in GLSL.
      assert(await has(".react-flow__edge"), "wires are drawn");
      assert(!await has(".react-flow__handle.target.connectable"), "inputs accept no canvas connection");
      await click("#inspect-tab");
      await waitFor(() => run('return /connections in GLSL\\. Line 2, #ifdef WOBBLE, can replace a whole stage function/.test(document.querySelector(".inspect-source-wires")?.textContent)'), "the line that keeps wires in GLSL");
      await click("#preview-tab");
      assert.equal(doc.getText(), wobbles);
      await replace(doc, doc.getText(), SOURCE);
      await doc.save();
      console.log("SHADER_PREVIEW_DIRECTIVES passed both stages beside #define and #ifdef, editable and read-only wires, and the reason for an unread position()");
      console.log("SHADER_PREVIEW_VERTEX passed position() values and shapes against a LÖVE Mesh, 4 corners, and both ends of a stage wire");
      console.log("SHADER_PREVIEW_HELPERS passed helper capture at chosen calls, helpers shared by both stages, and opening a helper from a call");
    } else {
      console.log("SHADER_PREVIEW_CATALOG skipped: set TUA_LOVE_BIN to compare with stock LÖVE");
    }
  } finally {
    browser.dispose();
    view.browser.dispose();
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    fs.writeFileSync(file, original);
  }
};
