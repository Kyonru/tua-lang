"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const textHistory = require("./text-history");
const { pointerTools } = require("./shader-wiring");

module.exports = async function organization(fixtures, { openReference, graphViews }) {
  const source = [
    "float helper(float x) { return x * x; }",
    "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)",
    "{",
    "    float shade = helper(uv.x);",
    "    return vec4(sin(uv.x), cos(uv.x), shade, uv.y);",
    "}",
  ].join("\n");
  const file = fixtures.shaderGraphWave;
  const layout = path.join(path.dirname(fixtures.configPath), "shader-graphs", "wave.glsl.tuashader");
  await fs.writeFile(file, source);
  const doc = await vscode.workspace.openTextDocument(file);
  const before = doc.version;
  let savedFrame, savedRoutes;
  await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
  const [view] = await graphViews("sin(uv.x)");
  const { run, frames, browser, screenshot, mouse, press, point, paletteDrop } = await pointerTools(view);
  const click = async selector => {
    await run("document.querySelector(" + JSON.stringify(selector) + ").click()");
    await frames();
  };
  const action = async key => {
    await click("#edit-selection");
    await click('[data-key="' + key + '"]');
  };
  const geometry = () => run(`return Object.fromEntries([...document.querySelectorAll(".node")].map(n =>
    [n.dataset.label, n.closest(".react-flow__node").style.transform]))`);
  const read = async () => JSON.parse(await fs.readFile(layout, "utf8").catch(() => "{}"));
  try {
    await click("#fit");
    const initial = await geometry();
    await click('.node[data-label="sin(uv.x)"]');
    await run(`document.querySelector('.node[data-label="cos(uv.x)"]').dispatchEvent(
      new MouseEvent("click", { bubbles: true, shiftKey: true }))`);
    await action("align-y");
    await waitFor(async () => Object.keys((await read()).positions || {}).length === 2, "aligned positions");
    await frames();
    await action("arrange");
    await waitFor(async () => (await geometry())["cos(uv.x)"] !== initial["cos(uv.x)"] ||
      (await geometry())["sin(uv.x)"] !== initial["sin(uv.x)"], "arranged selection");
    await frames();
    const arranged = await geometry();
    assert(initial["helper(uv.x)"]);
    assert.equal(arranged["helper(uv.x)"], initial["helper(uv.x)"]);
    await action("arrange");
    await frames();
    assert.deepEqual(await geometry(), arranged);
    console.log("SHADER_ARRANGE passed repeated selection layout beside a fixed helper");
    const submit = async label => {
      await run(`const input = document.querySelector(".decoration-label input");
        input.value = ${JSON.stringify(label)};
        input.form.querySelector("button:last-child").click();`);
      await frames();
    };
    const dragBy = async (selector, dx, dy) => {
      const [x, y] = await point(selector);
      await press(x, y);
      await mouse("mouseMoved", x + dx / 2, y + dy / 2, true);
      await frames();
      await mouse("mouseMoved", x + dx, y + dy, true);
      await mouse("mouseReleased", x + dx, y + dy, false);
      await frames();
    };
    await action("frame");
    await submit("Waves");
    await waitFor(() => run('return document.querySelector(".frame-move")?.textContent === "Waves"'), "labeled frame");
    await click("#fit");
    const positions = (await read()).positions;
    const zoom = await run('return new DOMMatrix(getComputedStyle(document.querySelector(".react-flow__viewport")).transform).a');
    await dragBy(".frame-move", 36, 24);
    await waitFor(async () => JSON.stringify((await read()).positions) !== JSON.stringify(positions), "frame move");
    const moved = (await read()).positions;
    for (const [key, p] of Object.entries(positions)) {
      assert(Math.abs(moved[key].x - p.x - 36 / zoom) < 2);
      assert(Math.abs(moved[key].y - p.y - 24 / zoom) < 2);
    }
    const frameWidth = () => run('return document.querySelector(".shader-frame")?.offsetWidth');
    const unresized = await frameWidth();
    await dragBy(".frame-resize", 28, 18);
    await waitFor(async () => (await read()).frames?.[0]?.extraX > 0, "frame resize");
    // The file is written first. Until the graph shows the new size, it would
    // ask to remove the old frame, and that is refused as out of date.
    await waitFor(async () => await frameWidth() > unresized, "the graph shows the resized frame");
    await screenshot("frame");
    savedFrame = (await read()).frames;
    await click('[aria-label="Remove frame"]');
    await waitFor(async () => !(await read()).frames, "frame removed");
    assert.deepEqual((await read()).positions, moved);
    assert.deepEqual(Object.keys(await geometry()), Object.keys(initial));
    console.log("SHADER_FRAMES passed pointer move once per member, resize and removal");
    const sine = '.node[data-label="sin(uv.x)"]';
    const key = async (selector, key) => {
      await run(`document.querySelector(${JSON.stringify(selector)}).dispatchEvent(new KeyboardEvent("keydown",
        { key: ${JSON.stringify(key)}, bubbles: true, cancelable: true }))`);
      await frames();
    };
    const wire = ".coordinate[data-trace=upstream]";
    const bent = ".react-flow__edge-routed";
    await click(sine);
    await frames();
    const original = await run(`return document.querySelector('${wire}').dataset.id`);
    await run(`const edge = document.querySelector('${wire}');
      const path = edge.querySelector("path");
      const p = path.getPointAtLength(path.getTotalLength() / 2).matrixTransform(path.getScreenCTM());
      edge.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, clientX: p.x, clientY: p.y }));`);
    const hasBend = () => run('return !!document.querySelector(".wire-bend")');
    await waitFor(hasBend, "double-click adds a bend");
    const route = async () => Object.values((await read()).routes || {})[0];
    // As with the frame, wait for the graph to catch up with the file.
    const bendShown = async () => {
      const { x, y } = (await route()).bend;
      await waitFor(() => run(`return document.querySelector(".wire-bend")?.style.transform.includes("translate(${x}px, ${y}px)")`),
        "the graph shows the saved bend");
    };
    const start = await route();
    await dragBy(".wire-bend", 0, -60);
    await waitFor(async () => (await route()).bend.y < start.bend.y - 30, "drag bend");
    await bendShown();
    await key(".wire-bend", "Delete");
    await waitFor(async () => !await hasBend(), "remove bend");
    await click(sine);
    await click("#trace-next");
    if (!await run(`return document.querySelector('${wire}')?.dataset.id === ${JSON.stringify(original)}`)) await click("#trace-next");
    await key("#graph", "b");
    await waitFor(hasBend, "keyboard bend");
    assert(await run('return document.activeElement.matches(".wire-bend")'));
    const pos = await route();
    await key(".wire-bend", "ArrowUp");
    await waitFor(async () => (await route()).bend.y === pos.bend.y - 8, "keyboard move");
    await bendShown();
    await click(sine);
    assert.equal(await run(`return document.querySelector('${bent}').dataset.id`), original);
    assert.equal(await run(`return document.querySelectorAll('${bent}').length`), 1);
    await dragBy(".wire-bend", 0, -72);
    await waitFor(async () => (await route()).bend.y < pos.bend.y - 38, "drag bend again");
    await bendShown();
    await screenshot("bend");
    assert.equal(doc.version, before);
    assert.equal(doc.isDirty, false);
    await click("#show-palette");
    await click("#fit");
    for (const segment of [1, 2]) {
      await paletteDrop('[data-item="preview"]', bent, true, undefined, undefined, segment);
      await waitFor(() => run('return document.querySelector(".code-card pre")?.textContent === "uv.x"'), "preview on segment");
      assert.equal(await run('return document.querySelector(".preview-out").dataset.id'), original);
      await click(".code-card [aria-label='Remove preview']");
      await paletteDrop('[data-item="cos"]', bent, true, undefined, undefined, segment);
      await waitFor(() => doc.getText() !== source, "insert on segment " + segment).catch(async error => {
        await screenshot("failed-insertion");
        console.log("SHADER_FAILURE", await run('return document.querySelector("#status").textContent'));
        throw error;
      });
      assert.equal(doc.getText(), source.replace("sin(uv.x)", "sin(cos(uv.x))"));
      await waitFor(() => run('return !!document.querySelector(\'.node[data-label="sin(cos(uv.x))"]\')'), "inserted card");
      await textHistory(doc);
      await waitFor(async () => doc.getText() === source && await hasBend(), "undo restores bend").catch(async error => {
        console.log("SHADER_UNDO_FAILURE", JSON.stringify({ segment, version: doc.version, text: doc.getText(),
          state: await run('return [document.querySelector("#status").textContent, ...[...document.querySelectorAll(".node")].map(n => n.dataset.label)]'),
          route: await route() }));
        await screenshot("failed-undo");
        throw error;
      });
    }
    await run('document.querySelector(".wire-bend").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))');
    await waitFor(async () => !await hasBend(), "pointer removes bend");
    console.log("SHADER_BENDS passed pointer and keyboard routing, trace, preview and exact insertion on both segments");
    await click("#close-palette");
    await click("#fit");
    await click(sine);
    await click("#trace-next");
    if (!await run(`return document.querySelector('${wire}')?.dataset.id === ${JSON.stringify(original)}`)) await click("#trace-next");
    await key("#graph", "r");
    await submit("Phase X");
    const folded = () => run('return document.querySelectorAll(".reroute").length');
    await waitFor(async () => await folded() === 2, "paired named endpoints");
    savedRoutes = await read();
    assert.equal((await route()).label, "Phase X");
    await screenshot("folded");
    const helper = '.node[data-label="x * x"]';
    await click(helper);
    await run(`const id = document.querySelector('.node[data-label="x * x"]').dataset.node;
      const edge = [...document.querySelectorAll('.react-flow__edge[data-trace="downstream"]')].find(n => n.dataset.id === id);
      edge.dispatchEvent(new MouseEvent("click", { bubbles: true }));`);
    await key("#graph", "r");
    await submit("Phase X");
    await waitFor(async () => await folded() === 4, "same name in two functions");
    await run(`const id = document.querySelector('.node[data-label="x * x"]').dataset.node;
      const item = [...document.querySelectorAll(".reroute.consumer")].find(endpoint => endpoint.dataset.peer === id);
      item.querySelector(".route-jump").click();`);
    await frames();
    assert.equal(await run('return document.querySelector(".node[aria-pressed=true]")?.dataset.label'), "x * x");
    await key("#graph", "r");
    await waitFor(async () => await folded() === 2, "unfold only helper wire");
    const chosen = () => run('return document.querySelector(".node[aria-pressed=true]")?.dataset.label');
    await click(".producer .route-jump");
    assert.equal(await chosen(), "sin(uv.x)");
    await click(".consumer .route-jump");
    assert.equal(await chosen(), "vec2 uv");
    await click(".consumer .route-uses");
    assert.equal(await run('return document.querySelectorAll(".route-use").length'), 3);
    await run('Array.from(document.querySelectorAll(".route-use")).find(b => b.textContent.includes("Cosine")).click()');
    await frames();
    assert.equal(await chosen(), "cos(uv.x)");
    await click(".producer .route-uses");
    await click(".rename-route");
    await submit("Phase");
    await waitFor(async () => (await route()).label === "Phase", "renamed route");
    await waitFor(() => run('return document.querySelector(".producer .route-jump")?.textContent === "Phase"'), "the graph shows the new name");
    await click(".producer .route-uses");
    await click(".restore-route");
    await waitFor(async () => await folded() === 0, "continuous wire");
    await click(sine);
    const direct = () => run(`return document.querySelector('${wire}')?.dataset.id`);
    assert.equal(await direct(), original);
    console.log("SHADER_REROUTE passed named endpoints, producer, individual uses, rename and restore");
    assert.equal(await fs.readFile(file, "utf8"), source);
  } finally {
    browser.dispose();
    view.browser.dispose();
  }
  const legacy = { version: 1, positions: {}, collapsed: [] };
  const organized = JSON.stringify({ ...savedRoutes, frames: savedFrame });
  for (const data of [organized, JSON.stringify(legacy), "{bad", undefined]) {
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    if (data === undefined) await fs.unlink(layout);
    else await fs.writeFile(layout, data);
    await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
    const [again] = await graphViews("sin(uv.x)");
    try {
      if (data === organized) {
        await waitFor(() => again.evaluate('document.querySelectorAll(".reroute").length === 2 && !!document.querySelector(".frame-move")'),
          "restore named wire and frame");
      } else {
        assert(!await again.evaluate('!!document.querySelector(".reroute, .wire-bend, .shader-frame")'));
        assert(await again.evaluate('document.querySelectorAll(".coordinate .react-flow__edge-path").length >= 3'));
      }
      assert.equal(await fs.readFile(layout, "utf8").catch(() => undefined), data);
      assert.equal(await fs.readFile(file, "utf8"), source);
    } finally {
      again.browser.dispose();
    }
  }
  console.log("SHADER_LAYOUT passed reopen with current, legacy, malformed and missing sidecars");
};
