"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const { pointerTools } = require("./shader-wiring");

module.exports = async function organization(fixtures, { openReference, graphViews }) {
  const source = [
    "float helper(float x) { return x * x; }",
    "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)",
    "{",
    "    return vec4(sin(uv.x), cos(uv.x), helper(uv.x), uv.y);",
    "}",
  ].join("\n");
  const file = fixtures.shaderGraphWave;
  const layout = path.join(path.dirname(fixtures.configPath), "shader-graphs", "wave.glsl.tuashader");
  await fs.writeFile(file, source);
  const doc = await vscode.workspace.openTextDocument(file);
  const before = doc.version;
  await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
  const [view] = await graphViews("sin(uv.x)");
  const { run, frames, browser, screenshot, mouse, point } = await pointerTools(view);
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
      await mouse("mouseMoved", x, y, false);
      await mouse("mousePressed", x, y, true);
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
    await dragBy(".frame-resize", 28, 18);
    await waitFor(async () => (await read()).frames?.[0]?.extraX > 0, "frame resize");
    await screenshot("frame");
    await click('[aria-label="Remove frame"]');
    await waitFor(async () => !(await read()).frames, "frame removed");
    assert.deepEqual((await read()).positions, moved);
    assert.deepEqual(Object.keys(await geometry()), Object.keys(initial));
    console.log("SHADER_FRAMES passed pointer move once per member, resize and removal");
    assert.equal(doc.version, before);
    assert.equal(doc.isDirty, false);
    assert.equal(await fs.readFile(file, "utf8"), source);
  } finally {
    browser.dispose();
    view.browser.dispose();
  }
};
