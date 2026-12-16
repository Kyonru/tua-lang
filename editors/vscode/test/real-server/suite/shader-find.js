"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const { pointerTools } = require("./shader-wiring");

module.exports = async function shaderFind(fixtures, { graphViews, openReference, captureEvidence }) {
  const sample = path.resolve(__dirname, "../../../../../examples/features/src/assets/astronaut.glsl");
  const original = await fs.readFile(sample, "utf8");
  await fs.writeFile(fixtures.shaderGraphWave, original);
  const reference = await vscode.workspace.openTextDocument(fixtures.shaderGraphReference);
  const file = await vscode.workspace.openTextDocument(fixtures.shaderGraphWave);
  await openReference(reference, "wave.glsl");
  const [view] = await graphViews("vec2(0.5, 0.39)");
  const { browser, run, frames, click, wait } = await pointerTools(view);
  const type = async text => {
    await run(`
      const query = document.querySelector("#find-query");
      query.focus();
      query.value = ${JSON.stringify(text)};
      query.dispatchEvent(new Event("input", { bubbles: true }));
    `);
    await frames();
  };
  const key = async (key, code, windowsVirtualKeyCode, modifiers = 0) => {
    for (const type of ["keyDown", "keyUp"]) {
      await browser.send("Input.dispatchKeyEvent", { type, key, code, windowsVirtualKeyCode, modifiers });
    }
    await frames();
  };
  const location = () => run("return document.querySelector('#find-results [aria-current=true]')?.innerText");
  const viewport = () => run("return document.querySelector('.react-flow__viewport').style.transform");
  const selected = () => run("return document.querySelector('.node[aria-pressed=true]')?.dataset.node");
  const find = async () => {
    await click("#find-nodes");
    await wait("document.activeElement.id === 'find-query'", "keyboard focus in Find");
  };
  try {
    await vscode.commands.executeCommand("workbench.action.closeSidebar");
    await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
    await vscode.commands.executeCommand("vscode.setEditorLayout", {
      orientation: 0, groups: [{ size: 0.3 }, { size: 0.7 }],
    });
    await frames();
    if (await run("return !document.querySelector('#palette').hidden")) await click("#close-palette");
    await click("#fit");
    await frames();
    const start = await viewport();
    const previous = await selected();
    await key("f", "KeyF", 70, process.platform === "darwin" ? 4 : 2);
    await wait("document.activeElement.id === 'find-query'", "Ctrl/Cmd+F opens Find in Graph");
    await type("Wave");
    assert.match(await location(), /Wave · sky\s*effect · L22/);
    await wait("document.querySelectorAll('[data-find=match]').length === 1", "other Wave highlighted");
    assert.notEqual(await viewport(), start);
    await key("Enter", "Enter", 13);
    assert.match(await location(), /Wave · reflection\s*effect · L29/);
    assert(await run(`
      const panel = document.querySelector("#graph-find").getBoundingClientRect();
      const card = document.querySelector("[data-find=active] .node").getBoundingClientRect();
      const graph = document.querySelector("#graph").getBoundingClientRect();
      return card.left >= graph.left && card.right <= graph.right && card.top >= panel.bottom && card.bottom <= graph.bottom;
    `), "current match visible below Find");
    await key("Enter", "Enter", 13, 8);
    assert.match(await location(), /sky/);
    await key("Enter", "Enter", 13, 8);
    assert.match(await location(), /reflection/);
    await key("Escape", "Escape", 27);
    await wait("document.querySelector('#graph-find').hidden", "Escape closes Find");
    assert.equal(await viewport(), start);
    assert.equal(await selected(), previous);
    assert.equal(file.isDirty, false);
    await find();
    await type("p");
    assert.match(await location(), /Subtract · p\s*effect · L18/);
    await click('#find-results [aria-current=true]');
    await wait("document.querySelector('.node[aria-pressed=true] .result-field')?.value === 'p'", "select p");
    await find();
    await type("Wave");
    await click("#find-next");
    if (process.env.TUA_TEST_SHADER_SCREENSHOT) await captureEvidence(file);
    await click("#find-source");
    const expression = "tuaPresetWave(image, (center + (reflected * 0.22)), time, 0.006, 180.0, 0.015)";
    await waitFor(() => vscode.window.visibleTextEditors.some(editor =>
      editor.document === file && file.getText(editor.selection) === expression), "exact reflection call in GLSL");
    await find();
    await type("reflection");
    const edit = new vscode.WorkspaceEdit();
    for (const hit of original.matchAll(/\breflection\b/g)) {
      const start = file.positionAt(hit.index);
      edit.replace(file.uri, new vscode.Range(start, file.positionAt(hit.index + hit[0].length)), "lakeSample");
    }
    assert(await vscode.workspace.applyEdit(edit));
    await wait("document.querySelector('#find-count').textContent === 'No matches'", "invalidate stale result");
    assert.equal(await run("return document.querySelectorAll('[data-find]').length"), 0);
    await type("lakeSample");
    assert.match(await location(), /Wave · lakeSample/);
    await click("#find-close");
    await vscode.window.showTextDocument(file, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => file.getText() === original, "search added no undo steps");
    assert.equal(await fs.readFile(file.uri.fsPath, "utf8"), original);
    await wait("[...document.querySelectorAll('.node .result-field')].some(field => field.value === 'reflection')", "undo repaints the shader");
    await find();
    await type("time");
    assert.match(await location(), /time\s*Global · L1/);
    await type("uv");
    assert.match(await location(), /uv\s*effect · L14/);
    await click("#find-close");
    await click("#show-palette");
    await run(`
      document.querySelector("[aria-label='Add Cosine at center']").click();
    `);
    await wait("!!document.querySelector('.draft[data-label=Cosine]')", "Cosine draft");
    await find();
    await type("cosine draft");
    assert.match(await location(), /Cosine\s*Draft/);
    assert(await run("return document.querySelector('#find-source').hidden"));
    await click("#find-close");
    await run(`document.querySelector('.draft [aria-label="Discard draft"]').click()`);
    await wait("!document.querySelector('.draft')", "discard draft");
    assert.equal(file.isDirty, false);
    console.log("SHADER_FIND passed shortcut, repeated Wave, exact source, editable p, refresh, camera, parameter, draft and undo");
    await vscode.commands.executeCommand("vscode.openWith", file.uri, "tua.shaderGraph", vscode.ViewColumn.Three);
    const splits = await graphViews("vec2(0.5, 0.39)", 2);
    try {
      const [left, right] = splits;
      const add = new vscode.WorkspaceEdit();
      const helpers = Array.from({ length: 45 }, (_, i) =>
        "float custom" + i + "(float x) { return cos(x * " + (i + 1) + ".0) + sin(x); }");
      add.insert(file.uri, file.positionAt(original.length), "\n" + helpers.join("\n"));
      assert(await vscode.workspace.applyEdit(add));
      for (const split of splits) {
        await waitFor(() => split.evaluate("parseInt(document.querySelector('#status').textContent) > 250"), "virtualized graph");
      }
      const camera = "document.querySelector('.react-flow__viewport').style.transform";
      const other = await right.evaluate(camera);
      assert(!await left.evaluate(`!!document.querySelector('.node[data-label="cos(x * 45.0)"]')`));
      await left.evaluate(`(() => {
        document.querySelector("#find-nodes").click();
        const field = document.querySelector("#find-query");
        field.value = "cos(x * 45.0)";
        field.dispatchEvent(new Event("input"));
      })()`);
      await waitFor(() => left.evaluate(`!!document.querySelector('[data-find=active] .node[data-label="cos(x * 45.0)"]')`),
        "offscreen result mounts");
      assert.match(await left.evaluate("document.querySelector('#find-results [aria-current=true]').innerText"), /custom44/);
      assert(await left.evaluate(`(() => {
        const panel = document.querySelector("#graph-find");
        return panel.scrollWidth <= panel.clientWidth && panel.getBoundingClientRect().right <= innerWidth;
      })()`), "Find fits in a narrow split");
      assert(await right.evaluate("document.querySelector('#graph-find').hidden"));
      assert.equal(await right.evaluate(camera), other);
      await left.evaluate("document.querySelector('#find-close').click()");
      await vscode.window.showTextDocument(file, { viewColumn: vscode.ViewColumn.One, preview: false });
      await vscode.commands.executeCommand("undo");
      await waitFor(() => file.getText() === original, "no new undo entries in splits");
      console.log("SHADER_FIND_SPLITS passed virtualized offscreen search, narrow panel and independent camera");
    } finally {
      for (const split of splits) split.browser.dispose();
    }
  } catch (error) {
    console.log("SHADER_FIND_FAILURE", await run(`
      return [document.activeElement.id, document.querySelector("#graph-find").innerText,
        document.querySelector("#status").textContent, document.querySelector(".react-flow__viewport").style.transform];
    `));
    throw error;
  } finally {
    browser.dispose();
    view.browser.dispose();
  }
};
