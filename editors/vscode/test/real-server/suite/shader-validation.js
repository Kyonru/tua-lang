"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");

module.exports = async function validation(fixtures, { graphViews, openReference, replace, clickNode, captureEvidence }) {
  const ref = await vscode.workspace.openTextDocument(fixtures.shaderGraphReference);
  const wave = await vscode.workspace.openTextDocument(fixtures.shaderGraphWave);
  const original = wave.getText();
  const previous = await vscode.env.clipboard.readText();
  await openReference(ref, "wave.glsl");
  const [graph] = await graphViews("0.01");
  const run = code => graph.evaluate("(() => {" + code + "})()");
  const wait = (condition, title) => waitFor(() => graph.evaluate(condition), title, 16000);
  try {
    await vscode.commands.executeCommand("workbench.action.closeSidebar");
    await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
    for (const stage of ["pixel", "vertex"]) {
      const bad = stage === "pixel" ? original.replace("Texel(texture, uv)", "invalidPixel(texture, uv)")
        : original + "\r\nvec4 position(mat4 m, vec4 p) {\r\n    return invalidVertex(m, p);\r\n}\r\n";
      await replace(wave, original, bad);
      const name = stage === "pixel" ? "invalidPixel" : "invalidVertex";
      const selector = '.node.diagnostic[data-label^="' + name + '"]';
      await wait(`document.querySelector('${selector} .caption')?.textContent.includes("LÖVE · ${stage}")`, "mark " + name);
      await run(`document.querySelector('${selector}').click()`);
      await wait('!!document.querySelector("#inspector:not([hidden]) .inspect-diagnostics button")', "open compiler details");
      await run('document.querySelector(".inspect-diagnostics button").click()');
      await waitFor(async () => (await vscode.env.clipboard.readText()).includes(name), "copy compiler line");
      const raw = await vscode.env.clipboard.readText();
      assert.match(raw, /^ERROR: \d+:\d+:/);
      assert(!raw.includes("shader does not compile") && !raw.includes("vec4 effect"));
      const line = bad.split("\n").findIndex(text => text.includes(name)) + 1;
      assert.equal(Number(raw.split(":")[2]), line);
      if (stage === "pixel") {
        await captureEvidence(wave);
        await run(`document.querySelector('${selector} .preview-code').click()`);
        await wait('[...document.querySelectorAll("button")].some(b => b.textContent === "Copy GLSL" && !b.disabled)', "preview source");
        await run('[...document.querySelectorAll("button")].find(b => b.textContent === "Copy GLSL").click()');
        await waitFor(async () => (await vscode.env.clipboard.readText()).replaceAll("\r", "") === bad.replaceAll("\r", ""), "independent GLSL copy");
        await run('document.querySelector(\'[aria-label="Remove preview"]\').click()');
      }
      assert.equal(wave.getText(), bad);
      const stillBad = bad.replace("20.0", "21.0");
      await replace(wave, bad, stillBad);
      await wait(`!!document.querySelector('[data-label="21.0"]') && !!document.querySelector('${selector}')`,
        "repeat the error on a newer document version");
      await replace(wave, stillBad, original);
      await wait('!document.querySelector(".node.diagnostic, .inspect-diagnostics") && !!document.querySelector(\'[data-label="0.01"]\')', "clear repaired stage");
      console.log("SHADER_VALIDATOR", stage, raw.split("\n")[0]);
    }
    assert.equal(await fs.readFile(wave.uri.fsPath, "utf8"), original);
    assert(await wave.save());
  } catch (error) {
    console.log("SHADER_VALIDATOR_FAILURE", await run(`return JSON.stringify([document.querySelector("#status").textContent,
      [...document.querySelectorAll(".diagnostic")].map(n => [n.dataset.label, n.title]), document.querySelector("#inspector-body").innerText.slice(0,320)])`));
    console.log("SHADER_PROBLEMS", vscode.languages.getDiagnostics(wave.uri).map(d => d.message));
    throw error;
  } finally {
    graph.browser.dispose();
    await vscode.env.clipboard.writeText(previous);
  }
  await vscode.commands.executeCommand("workbench.action.closeAllEditors");
  await openReference(ref, "macro.glsl");
  const macro = await vscode.workspace.openTextDocument(fixtures.shaderGraphMacro);
  const source = macro.getText();
  const invocation = "WAVE_GAIN(sin(uv.y * 20.0 + time))";
  const [view] = await graphViews(invocation);
  try {
    await clickNode(view, invocation, "function_call");
    await view.evaluate('[...document.querySelectorAll("#inspector button")].find(b => b.textContent === "Check Inline Macro").click()');
    await waitFor(() => view.evaluate('document.querySelector("#status").textContent.includes("Equivalent preprocessed tokens")'), "refuse varying macro");
    assert(!await view.evaluate('document.querySelector("#preview").open'));
    assert.equal(macro.getText(), source);
    assert(!macro.isDirty);
    console.log("SHADER_MACRO refused different desktop and GLES expansions");
  } finally {
    view.browser.dispose();
  }
};
