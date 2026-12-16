"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const { pointerTools } = require("./shader-wiring");

module.exports = async function discovery(fixtures, { openReference, graphViews }) {
  const source = [
    "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)",
    "{",
    "    return vec4(sin(uv.x), cos(uv.x), abs(uv.x), uv.y);",
    "}",
  ].join("\n");
  await fs.writeFile(fixtures.shaderGraphWave, source);
  const doc = await vscode.workspace.openTextDocument(fixtures.shaderGraphWave);
  const before = doc.version;
  await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
  await vscode.commands.executeCommand("vscode.openWith", doc.uri, "tua.shaderGraph", vscode.ViewColumn.Three);
  const splits = await graphViews("sin(uv.x)", 2);
  const [view, other] = splits;
  const { run, frames, browser, screenshot } = await pointerTools(view);
  const click = async selector => {
    await run("document.querySelector(" + JSON.stringify(selector) + ").click()");
    await frames();
  };
  const key = async (selector, key) => {
    await run(`document.querySelector(${JSON.stringify(selector)}).dispatchEvent(
      new KeyboardEvent("keydown", { key: ${JSON.stringify(key)}, bubbles: true, cancelable: true }))`);
    await frames();
  };
  const geometry = split => split.evaluate(`[...document.querySelectorAll(".react-flow__viewport, .react-flow__node")]
    .map(n => [n.dataset.id, n.style.transform])`);
  try {
    await click("#fit");
    await click('.node[data-label="vec2 uv"]');
    let label;
    for (let i = 0; i < 4; i++) {
      await click("#trace-next");
      label = await view.evaluate("document.querySelector('#trace-detail span').textContent");
      if (label.includes("Sine")) break;
    }
    assert.match(label, /^uv\.X → Sine/);
    const saved = await geometry(view);
    const untouched = await geometry(other);
    await key("#graph", "i");
    await waitFor(() => view.evaluate("!document.querySelector('#exit-isolation').hidden"), "isolated path");
    assert.equal(await view.evaluate("document.querySelectorAll('.coordinate.react-flow__edge').length"), 1);
    assert.equal(await view.evaluate("document.querySelectorAll('.node[data-label$=\"(uv.x)\"]').length"), 1);
    assert.match(await view.evaluate("document.querySelector('#exit-isolation').textContent"), /[1-9] wires/);
    await screenshot("isolated");
    await click('.node[data-label$="(uv.x)"]');
    await click("#zoom-in");
    await key("#graph", "Escape");
    assert.equal(await view.evaluate("document.querySelector('.node[aria-pressed=true]').dataset.label"), "vec2 uv");
    assert.equal(await view.evaluate("document.querySelector('#trace-detail span').textContent"), label);
    assert.deepEqual(await geometry(view), saved);
    assert.deepEqual(await geometry(other), untouched);
    console.log("SHADER_ISOLATION passed one of three X uses, hidden wires, exact selection and two cameras");
    const search = async (selector, term) => {
      await run(`
        const input = document.querySelector(${JSON.stringify(selector)});
        input.focus();
        input.value = ${JSON.stringify(term)};
        input.dispatchEvent(new Event("input", { bubbles: true }));
      `);
      await frames();
    };
    await click("#show-palette");
    await search("#search-nodes", "linear interpolation");
    assert.equal(await view.evaluate("document.querySelector('#palette-items [data-item] mark').textContent"), "Lerp");
    await key("#search-nodes", "Tab");
    assert.equal(await view.evaluate("document.activeElement.value"), "Lerp");
    await click("#close-palette");
    await click('.node[data-label="vec2 uv"] .source[data-handleid=x]');
    await search("#wire-menu input", "linear interpolation");
    assert.equal(await view.evaluate("document.querySelector('#wire-menu section mark').textContent"), "Lerp");
    assert.deepEqual(await view.evaluate(`[...document.querySelectorAll('#wire-menu [data-operation=lerpVec3]')]
      .map(b => b.dataset.input)`), ["t"], "scalar cannot feed either vector operand");
    await key("#wire-menu input", "Tab");
    assert.equal(await view.evaluate("document.activeElement.value"), "Lerp");
    await screenshot("completion");
    await run("document.querySelector('#wire-menu').close()");
    assert.equal(await view.evaluate("document.querySelectorAll('.draft').length"), 0);
    console.log("SHADER_INTENT passed synonym, highlighted results, compatible ports and query-only Tab");
    assert.equal(doc.version, before);
    assert.equal(doc.isDirty, false);
    assert.equal(await fs.readFile(doc.uri.fsPath, "utf8"), source);
  } finally {
    browser.dispose();
    for (const split of splits) split.browser.dispose();
  }
};
