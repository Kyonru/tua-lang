"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const { pointerTools } = require("./shader-wiring");

module.exports = async function rewire(fixtures, { openReference, graphViews }) {
  const source = [
    "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)",
    "{",
    "    float a = sin(uv.x); // shared",
    "    float b = cos(uv.y);",
    "    float c = a - b;",
    "    return vec4(a, a, c, 1.0);",
    "}",
  ].join("\n");
  const samples = [];
  function capture(expression) {
    const expected = "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen) { return " + expression + "; }";
    samples.push({ actual: doc.getText(), expected });
  }
  const file = fixtures.shaderGraphWave;
  await fs.writeFile(file, source);
  const doc = await vscode.workspace.openTextDocument(file);
  await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
  const [view] = await graphViews("sin(uv.x)");
  const { run, frames, browser } = await pointerTools(view);
  const activate = async (selector, key) => {
    await run(`const el = document.querySelector(${JSON.stringify(selector)});
      if (!el) throw Error("Missing " + ${JSON.stringify(selector)});
      el.focus();
      ${key ? 'el.dispatchEvent(new KeyboardEvent("keydown", { bubbles: true, key: ' + JSON.stringify(key) + ' }))' : 'el.click()'}`);
    await frames();
  };
  const has = selector => run("return !!document.querySelector(" + JSON.stringify(selector) + ")");
  const marked = "#marked-output:not([hidden])";
  const mark = async () => {
    await activate('.node[data-label="vec2 uv"] .source[data-handleid=y]', "Enter");
    await activate("#wire-menu[open] > button:last-child");
    assert(await has(marked));
  };
  async function inspect(label) {
    await activate('.node[data-label="' + label + '"] strong');
    if (await has("#inspector[hidden]")) await activate("#details");
    await frames();
  }
  const position = label => run(`return document.querySelector('.node[data-label="${label}"]').closest(".react-flow__node").style.transform`);
  async function history(command, expected, label) {
    await vscode.window.showTextDocument(doc, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("workbench.action.focusFirstEditorGroup");
    await waitFor(() => browser.evaluate('!!document.activeElement?.closest(".monaco-editor")'), "editor focus");
    await frames();
    await vscode.commands.executeCommand(command);
    await waitFor(async () => doc.getText() === expected && await has('.node[data-label="' + label + '"]'), command + " " + label);
    await frames();
  }
  try {
    await mark();
    await activate(marked, "Escape");
    assert(!await has(marked));
    await mark();
    await run('const s = document.querySelector("#scope"); s.selectedIndex = 1; s.dispatchEvent(new Event("change"))');
    await frames();
    assert(!await has(marked));
    assert.equal(doc.getText(), source);
    await mark();
    await activate('.node[data-label="sin(uv.x)"] .target.connectable', " ");
    const connected = source.replace("sin(uv.x)", "sin(uv.y)");
    await waitFor(() => doc.getText() === connected, "finish marked connection");
    assert(!await has(marked));
    capture("vec4(sin(uv.y), sin(uv.y), sin(uv.y) - cos(uv.y), 1.0)");
    await history("undo", source, "sin(uv.x)");
    await mark();
    await history("redo", connected, "sin(uv.y)");
    assert(!await has(marked));
    await history("undo", source, "sin(uv.x)");
    console.log("SHADER_MARK passed keyboard completion, Escape, stale source, scope, split undo and redo");

    await inspect("sin(uv.x)");
    const initial = await position("sin(uv.x)");
    await activate('[aria-label="Move node right"]');
    await waitFor(async () => await position("sin(uv.x)") !== initial, "move shared operation");
    await frames();
    const moved = await position("sin(uv.x)");
    await run(`const select = document.querySelector(".inspect-rewire select");
      select.value = "cos";
      select.dispatchEvent(new Event("change"));`);
    assert.match(await run('return document.querySelector(".inspect-rewire").innerText'), /Angle → Angle/);
    await activate(".replace-operation");
    const replaced = source.replace("sin(uv.x)", "cos(uv.x)");
    await waitFor(async () => doc.getText() === replaced && await has('.node[data-label="cos(uv.x)"]')
      && await position("cos(uv.x)") === moved, "replace shared operation in place");
    await history("undo", source, "sin(uv.x)");
    assert.equal(await position("sin(uv.x)"), moved);
    await history("redo", replaced, "cos(uv.x)");
    assert.equal(await position("cos(uv.x)"), moved);
    capture("vec4(cos(uv.x), cos(uv.x), cos(uv.x) - cos(uv.y), 1.0)");
    await history("undo", source, "sin(uv.x)");
    console.log("SHADER_REPLACE passed port map, retained position, exact undo and redo");

    await inspect("a - b");
    await activate(".swap-inputs");
    const swapped = source.replace("a - b", "b - a");
    await waitFor(async () => doc.getText() === swapped && await has('.node[data-label="b - a"]'), "swap subtraction");
    capture("vec4(sin(uv.x), sin(uv.x), cos(uv.y) - sin(uv.x), 1.0)");
    await history("undo", source, "a - b");
    await history("redo", swapped, "b - a");
    await history("undo", source, "a - b");
    console.log("SHADER_SWAP passed exact subtraction, Undo and Redo");
    assert.equal(await fs.readFile(file, "utf8"), source);
    const love = process.env.TUA_LOVE_BIN || process.env.TUA_TEST_SHADER_LOVE;
    if (love) require("../../shader-rewire-love")(source, samples, love);
  } finally {
    browser.dispose();
    view.browser.dispose();
  }
};
