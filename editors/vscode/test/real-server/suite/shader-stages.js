"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const { pointerTools } = require("./shader-wiring");

module.exports = async function stages(fixtures, { openReference, graphViews, replace }) {
  const source = [
    "// 🌊 Stage links",
    "varying vec2 flow;",
    "vec4 position(mat4 m, vec4 pos)",
    "{",
    "    flow = pos.xy;",
    "    return m * pos;",
    "}",
    "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)",
    "{",
    "    float wave = sin(uv.x);",
    "    return vec4(flow, wave, VaryingColor.a);",
    "}",
  ].join("\r\n");
  const file = fixtures.shaderGraphWave;
  await fs.writeFile(file, source);
  const doc = await vscode.workspace.openTextDocument(file);
  await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
  const [view] = await graphViews("sin(uv.x)");
  const { run, frames, browser, screenshot } = await pointerTools(view);
  const has = selector => run("return !!document.querySelector(" + JSON.stringify(selector) + ")");
  const click = async selector => {
    await run("document.querySelector(" + JSON.stringify(selector) + ").click()");
    await frames();
  };
  try {
    if (await has("#inspector[hidden]")) await click("#details");
    await click("#controls-tab");
    await waitFor(() => has("[data-varying=flow] [data-site=writes]"), "list a vertex write");
    assert.match(await run('return document.querySelector("[data-varying=VaryingColor]").textContent'), /Provided by LÖVE/);
    const renamed = source.replaceAll("flow", "waterUV");
    await replace(doc, source, renamed);
    await waitFor(() => has("[data-varying=waterUV] [data-site=reads]"), "unsaved renamed varying");
    assert(!await has("[data-varying=flow]"));
    for (const [key, line] of [["reads", 10], ["writes", 4], ["declarations", 1]]) {
      await click("[data-varying=waterUV] [data-site=" + key + "]");
      await waitFor(() => {
        const editor = vscode.window.activeTextEditor;
        return editor?.document === doc && editor.selection.start.line === line
          && doc.getText(editor.selection) === "waterUV";
      }, "select exact " + key + " token after rename");
      await vscode.commands.executeCommand("tua.openShaderGraph");
      await waitFor(() => has("[data-varying=waterUV] [data-site=" + key + "][aria-current]"), "reverse navigation from " + key);
    }
    await screenshot("varyings");
    const branches = renamed.replace("varying vec2 waterUV;",
      "#ifdef FIRST\r\nvarying vec2 waterUV;\r\n#else\r\nvarying float waterUV;\r\n#endif");
    await replace(doc, renamed, branches);
    await waitFor(() => has("[data-varying=waterUV] .varying-warning"), "conditional declarations");
    assert.equal(await run('return document.querySelectorAll("[data-varying=waterUV] [data-site=declarations]").length'), 2);
    assert.equal(doc.getText(), branches);
    assert.equal(await fs.readFile(file, "utf8"), source);
    console.log("SHADER_VARYINGS passed exact unsaved navigation, renamed sites, engine inputs and conditional declarations");
  } finally {
    browser.dispose();
    view.browser.dispose();
  }
};
