"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const { pointerTools } = require("./shader-wiring");

module.exports = async function shaderNotes(fixtures, { graphViews, openReference, captureEvidence }) {
  const sample = path.resolve(__dirname, "../../../../../examples/features/src/assets/astronaut.glsl");
  const original = await fs.readFile(sample, "utf8");
  await fs.writeFile(fixtures.shaderGraphWave, original);
  const reference = await vscode.workspace.openTextDocument(fixtures.shaderGraphReference);
  const file = await vscode.workspace.openTextDocument(fixtures.shaderGraphWave);
  await openReference(reference, "wave.glsl");
  const [view] = await graphViews("vec2(0.5, 0.39)");
  const { browser, run, frames, click, wait } = await pointerTools(view);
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
    const search = async text => {
      await find();
      await run(`
        const field = document.querySelector("#find-query");
        field.value = ${JSON.stringify(text)};
        field.dispatchEvent(new Event("input", { bubbles: true }));
      `);
      await frames();
      await click("#find-results [aria-current=true]");
      await frames();
    };
    await search("p");
    if (await run("return document.querySelector('#inspector').hidden")) await click("#details");
    await wait("!!document.querySelector('.inspect-notes')", "details on compact subtraction");
    const edit = (selector, value) => run(`
      const field = document.querySelector(${JSON.stringify(selector)});
      field.focus();
      field.value = ${JSON.stringify(value)};
      field.dispatchEvent(new Event("input", { bubbles: true }));
    `);
    const label = "Sprite offset";
    const description = "Center the astronaut.\nKeep <uv> & crop aligned.";
    await edit(".inspect-notes input", label);
    await edit(".inspect-notes textarea", description);
    await click(".inspect-notes button");
    const card = ".node[aria-pressed=true]";
    await wait(`document.querySelector('${card} strong')?.textContent === "Sprite offset"`, "custom title on card");
    const layout = path.join(path.dirname(fixtures.configPath), "shader-graphs", "wave.glsl.tuashader");
    const saved = JSON.parse(await fs.readFile(layout, "utf8"));
    assert.deepEqual(Object.values(saved.annotations), [{ label, description }]);
    assert.equal(file.isDirty, false);
    assert.equal(file.getText(), original);
    assert.equal(await fs.readFile(fixtures.shaderGraphWave, "utf8"), original);
    await click("#close-inspector");
    await search("crop aligned");
    await click(card + " .node-note");
    await wait("document.activeElement.matches('.inspect-notes textarea')", "description shortcut opens Inspector");
    assert.equal(await run("return document.activeElement.value"), description);
    assert.equal(await run("return document.querySelector('.inspect-notes input').value"), label);
    if (process.env.TUA_TEST_SHADER_SCREENSHOT) await captureEvidence(file);
    console.log("SHADER_NOTES passed card title, note button, Find, layout persistence and unchanged source");
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    await openReference(reference, "wave.glsl");
    const current = await vscode.workspace.openTextDocument(fixtures.shaderGraphWave);
    await vscode.commands.executeCommand("vscode.openWith", current.uri, "tua.shaderGraph", vscode.ViewColumn.Three);
    const splits = await graphViews("vec2(0.5, 0.39)", 2);
    try {
      for (const split of splits) {
        await waitFor(() => split.evaluate("!!document.querySelector('.node-note')"), "note restored on reopen");
      }
      await splits[0].evaluate(`(() => {
        document.querySelector(".node-note").click();
        const group = document.querySelector(".inspect-notes");
        group.querySelector("input").value = "";
        group.querySelector("textarea").value = "";
        group.querySelector("textarea").dispatchEvent(new Event("input", { bubbles: true }));
        group.querySelector("button").click();
      })()`);
      for (const split of splits) {
        await waitFor(() => split.evaluate("!document.querySelector('.node-note')"), "clear in both splits");
      }
      assert.equal(JSON.parse(await fs.readFile(layout, "utf8")).annotations, undefined);
      assert.equal(current.isDirty, false);
      console.log("SHADER_NOTES_SPLITS passed reopen and clearing from a split");
    } finally {
      for (const split of splits) split.browser.dispose();
    }
  } catch (error) {
    console.log("SHADER_NOTES_FAILURE", await run(`
      return [document.activeElement.outerHTML.slice(0, 96), document.querySelector("#status").textContent,
        document.querySelector("#inspector-body").innerText.slice(0, 250),
        document.querySelector(".node[aria-pressed=true]")?.innerText];
    `).catch(() => "graph closed"));
    throw error;
  } finally {
    browser.dispose();
    view.browser.dispose();
  }
};
