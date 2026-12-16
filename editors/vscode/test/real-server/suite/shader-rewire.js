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
  const { run, frames, browser, screenshot, mouse } = await pointerTools(view);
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
    await waitFor(() => vscode.window.activeTextEditor?.document === doc, "active shader document");
    // CDP keeps the webview focused even when the active editor changes.
    // Click the actual shader editor before dispatching the workbench command.
    const [x, y] = await waitFor(() => browser.evaluate(`(() => {
      const editor = document.activeElement?.closest(".monaco-editor");
      const box = editor?.querySelector(".view-lines")?.getBoundingClientRect();
      return box && [box.left + 10, box.top + 10];
    })()`), "text editor focus");
    await mouse("mousePressed", x, y, true);
    await mouse("mouseReleased", x, y, false);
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
    await waitFor(async () => doc.getText() === connected && await has('.node[data-label="sin(uv.y)"]'), "finish marked connection");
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

    await inspect("sin(uv.x)");
    await activate(".transfer-consumers");
    const boxes = "#wire-menu[open] .transfer-inputs input";
    assert.equal(await run(`return document.querySelectorAll("${boxes}").length`), 3);
    async function chooseOutput(label) {
      await run(`const select = document.querySelector("#wire-menu[open] select");
        select.selectedIndex = [...select.options].findIndex(option => option.text.startsWith(${JSON.stringify(label + " · ")}));
        if (select.selectedIndex < 0) throw Error("No matching output " + select.innerText);
        select.dispatchEvent(new Event("change"));`);
      await frames();
    }
    await chooseOutput("c");
    assert(await has(".confirm-transfer:disabled"));
    assert.match(await run('return document.querySelector("#wire-menu [role=status]").textContent'), /Cannot connect/);
    assert.equal(doc.getText(), source);
    await chooseOutput("b");
    await run(`const inputs = [...document.querySelectorAll("${boxes}")];
      const subtract = inputs.find(input => input.parentElement.textContent.includes("L5"));
      if (!subtract) throw Error(inputs.map(input => input.parentElement.textContent).join(", "));
      subtract.click();`);
    await frames();
    assert.match(await run('return document.querySelector("#wire-menu [role=status]").textContent'), /2 of 3/);
    const version = doc.version;
    await screenshot("transfer");
    await activate(".confirm-transfer");
    const transferred = source.replace("vec4(a, a,", "vec4(b, b,");
    await waitFor(() => doc.getText() === transferred, "move only the two checked uses");
    assert.equal(doc.version, version + 1);
    capture("vec4(cos(uv.y), cos(uv.y), sin(uv.x) - cos(uv.y), 1.0)");
    await history("undo", source, "a - b");
    await history("redo", transferred, "a - b");
    await history("undo", source, "a - b");
    console.log("SHADER_TRANSFER passed destination preview, cycle refusal and two of three consumers");

    const draftVersion = doc.version;
    async function place(name) {
      if (await has("#palette[hidden]")) await activate("#show-palette");
      await activate('[aria-label="Add ' + name + ' at center"]');
      await waitFor(() => has('.draft[data-label="' + name + '"]'), "place " + name);
    }
    await place("Sine");
    await inspect("Sine");
    await run('document.querySelector(".inspect-rewire select").value = "cos"');
    await activate(".replace-operation");
    await waitFor(() => has('.draft[data-label=Cosine]'), "replace Sine draft");
    await place("Subtract");
    await activate('.draft[data-label=Cosine] .source');
    await activate("#wire-menu[open] > button:last-child");
    await activate('.draft[data-label=Subtract] .target[data-input=a]');
    await waitFor(() => has('.draft [aria-label="Disconnect A"]'), "mark to draft input A");
    await inspect("Subtract");
    await activate(".swap-inputs");
    await waitFor(() => has('.draft [aria-label="Disconnect B"]'), "move wire to draft input B");
    await inspect("Cosine");
    await activate(".transfer-consumers");
    await chooseOutput("b");
    await activate(".confirm-transfer");
    await waitFor(async () => !await has(".transfer-consumers"), "transfer draft wire");
    await inspect("cos(uv.y)");
    assert(await run('return document.querySelector(".transfer-consumers:last-child")?.textContent.includes("draft")'));
    assert.equal(doc.version, draftVersion);
    assert.equal(doc.getText(), source);
    console.log("SHADER_REWIRE_DRAFT passed all four operations without document writes");
    assert.equal(await fs.readFile(file, "utf8"), source);
    const love = process.env.TUA_LOVE_BIN || process.env.TUA_TEST_SHADER_LOVE;
    if (love) require("../../shader-rewire-love")(source, samples, love);
  } catch (error) {
    console.log("SHADER_REWIRE_STATE", JSON.stringify({ text: doc.getText(), version: doc.version,
      graph: await run('return [...document.querySelectorAll(".node")].map(n => n.dataset.label)'),
      status: await run('return document.querySelector("#status").textContent') }));
    throw error;
  } finally {
    browser.dispose();
    view.browser.dispose();
  }
};
