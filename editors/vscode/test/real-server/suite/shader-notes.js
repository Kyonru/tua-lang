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
    await wait("document.querySelector('.inspect-rename input')?.value === 'p'", "local GLSL name");
    await edit(".inspect-rename input", "center");
    await click(".inspect-rename button");
    await wait("document.querySelector('#status').textContent.includes('unused')", "reject existing name");
    assert.equal(file.getText(), original);
    await edit(".inspect-rename input", "relativeUV");
    await click(".inspect-rename button");
    const renamed = original.replace(/\bp\b/g, "relativeUV");
    await waitFor(() => file.getText() === renamed, "rename declaration and resolved reads together");
    await wait("document.querySelector('.node-note')?.closest('.node').querySelector('.result-field')?.value === 'relativeUV'",
      "note and label stay on the renamed calculation");
    assert.equal(await fs.readFile(fixtures.shaderGraphWave, "utf8"), original);
    async function undo() {
      await vscode.window.showTextDocument(file, { viewColumn: vscode.ViewColumn.One, preview: false });
      await vscode.commands.executeCommand("undo");
      await waitFor(() => file.getText() === original, "one undo restores exact source");
    }
    await undo();
    await wait("document.querySelector('.node-note')?.closest('.node').querySelector('.result-field')?.value === 'p'",
      "undo retains details");
    console.log("SHADER_RENAME passed name collision, local rename, unchanged disk, note retention and undo");
    await run(`
      if (document.querySelector("#palette").hidden) document.querySelector("#show-palette").click();
      document.querySelector("[aria-label='Add Float Constant at center']").click();
    `);
    await wait("!!document.querySelector('[aria-label=\"Draft result name\"]')", "draft name in Inspector");
    await edit(".inspect-rename input", "offsetAmount");
    await click(".inspect-rename button");
    await wait("document.querySelector('.draft .result-field')?.value === 'offsetAmount'", "named draft");
    assert.equal(file.getText(), original);
    await run('document.querySelector(".draft [aria-label=\'Discard draft\']").click()');
    await wait("!document.querySelector('.draft')", "draft discarded");
    const source = "extern number amount;\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 screen) { return c * amount; }";
    const editShader = new vscode.WorkspaceEdit();
    editShader.replace(file.uri, new vscode.Range(file.positionAt(0), file.positionAt(original.length)), source);
    await vscode.workspace.applyEdit(editShader);
    await wait("!!document.querySelector('[data-uniform=amount]')", "extern card");
    await run("document.querySelector('[data-uniform=amount]').click()");
    await wait("!!document.querySelector('.inspect-rename > button')", "rename binding offered");
    await click(".inspect-rename > button");
    await edit("#parameter-dialog input", "power");
    await click("#parameter-dialog .primary");
    await wait("document.querySelector('#parameter-dialog').innerText.includes('Shader:send')", "game-side warning");
    assert.equal(file.getText(), source);
    await click("#parameter-dialog .primary");
    await waitFor(() => file.getText() === source.replaceAll("amount", "power"), "confirm uniform rename");
    await vscode.window.showTextDocument(file, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => file.getText() === source, "undo extern rename");
    await undo();
    console.log("SHADER_RENAME passed draft naming and confirmed extern rename with game-side warning");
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
