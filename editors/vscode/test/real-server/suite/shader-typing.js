"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const largeShader = require("../../shader-stress");

// Record the frame after the edited card is on screen. Request completion
// and even receipt of the snapshot can precede React Flow's DOM commit.
function observe() {
  const trace = window.shaderTrace = { frames: [], versions: [] };
  window.addEventListener("message", ({ data }) => {
    if (data.type === "snapshot") trace.versions.push(data.documentVersion);
  });
  function sample() {
    const bounds = document.querySelector("#graph").getBoundingClientRect();
    const card = document.querySelector('.node[data-label^="0.7"]');
    const rect = card?.getBoundingClientRect();
    if (rect?.width && rect.left >= bounds.left && rect.right <= bounds.right
        && rect.top >= bounds.top && rect.bottom <= bounds.bottom && card.dataset.label !== trace.last) {
      trace.last = card.dataset.label;
      const frame = { value: trace.last, version: trace.versions.at(-1) };
      requestAnimationFrame(() => trace.frames.push({ ...frame, time: Date.now() }));
    }
    requestAnimationFrame(sample);
  }
  sample();
}

module.exports = async function typing(fixtures, { graphViews, openReference, replace, clickNode }) {
  const file = await vscode.workspace.openTextDocument(fixtures.shaderGraphWave);
  const original = file.getText();
  await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
  await vscode.commands.executeCommand("vscode.openWith", file.uri, "tua.shaderGraph", vscode.ViewColumn.Three);
  const splits = await graphViews("0.01", 2);
  const { browser } = await require("./shader-wiring").pointerTools(splits[0]);
  try {
    for (const view of splits) {
      await view.evaluate("document.querySelector('#zoom-reset').click()");
      await clickNode(view, "0.01");
    }
    const large = largeShader(original, Number(process.env.TUA_TYPING_MACROS || 0));
    await replace(file, original, large);
    const editor = await vscode.window.showTextDocument(file, { viewColumn: vscode.ViewColumn.One, preview: false });
    for (const view of splits) {
      await waitFor(() => view.evaluate("Number(document.querySelector('#status').dataset.sourceNodes) >= 1000"), "large shader");
      // Opt-in M14H check: type while every effect() value of the 1,000-node
      // shader is previewed, so each edit builds and compiles a full probe.
      if (process.env.TUA_TYPING_PREVIEWS === "all") {
        await view.evaluate(`document.querySelector("#edit-selection").click();
          document.querySelector('[data-key="show-all-previews"]').click()`);
        await waitFor(() => view.evaluate("document.querySelectorAll('[data-preview-node][data-state=ready]').length >= 1"),
          "previews ready", 60000);
        // Zoom out until enough thumbnails are on screen at once, counting
        // both splits.
        const least = Math.ceil(Number(process.env.TUA_TYPING_VISIBLE || splits.length) / splits.length);
        const onScreen = () => view.evaluate(`(() => {
          const graph = document.querySelector("#graph").getBoundingClientRect();
          return [...document.querySelectorAll("[data-preview-node][data-state=ready]")].filter(item => {
            const box = item.getBoundingClientRect();
            return box.right > graph.left && box.left < graph.right && box.bottom > graph.top && box.top < graph.bottom;
          }).length;
        })()`);
        let steps = 0;
        for (; steps < 12 && await onScreen() < least; steps++) {
          await view.evaluate("document.querySelector('#zoom-out').click()");
          await new Promise(resolve => setTimeout(resolve, 1500));
        }
        const visible = await onScreen();
        console.log("SHADER_TYPING_PREVIEWS", JSON.stringify({ visible, steps, rendered: await view.evaluate("document.querySelectorAll('[data-preview-node]').length") }));
        assert(visible >= least, "only " + visible + " previews on screen");
      }
      // The same zoom without previews, to tell their cost from the cards'.
      for (let i = 0; i < Number(process.env.TUA_TYPING_ZOOM_OUT || 0); i++) {
        await view.evaluate("document.querySelector('#zoom-out').click()");
        await new Promise(resolve => setTimeout(resolve, 500));
      }
      await view.evaluate("(" + observe.toString() + ")()");
    }
    // A split can take focus while the large snapshot is being rendered.
    await vscode.commands.executeCommand("workbench.action.focusFirstEditorGroup");
    await browser.focusActiveTextEditor();
    assert.equal(vscode.window.activeTextEditor?.document, file);
    const start = large.indexOf("0.01");
    const samples = splits.map(() => []);
    const values = new Map();
    let current = "0.01";
    for (let burst = 0; burst < 13; burst++) {
      let sent;
      for (let i = 0; i < 5; i++) {
        editor.selection = new vscode.Selection(file.positionAt(start), file.positionAt(start + current.length));
        current = "0." + (700 + burst * 5 + i);
        const change = new Promise(resolve => {
          const listener = vscode.workspace.onDidChangeTextDocument(event => {
            if (event.document !== file || !event.contentChanges.length) return;
            listener.dispose();
            resolve(true);
          });
        });
        sent = Date.now();
        await vscode.commands.executeCommand("type", { text: current });
        await Promise.race([change, new Promise((_, reject) =>
          setTimeout(() => reject(Error("Typed value did not reach GLSL")), 3000))]);
        assert.equal(file.getText(), large.replace("0.01", current));
        values.set(file.version, current);
      }
      await Promise.all(splits.map(async (view, index) => {
        const frame = await waitFor(() => view.evaluate("shaderTrace.frames.at(-1)?.value === " +
          JSON.stringify(current) + " && shaderTrace.frames.at(-1)"), "visible " + current + " in split " + index);
        assert.equal(frame.version, file.version);
        if (burst) samples[index].push(frame.time - sent);
      }));
    }
    for (const [i, view] of splits.entries()) {
      const { versions, frames } = await view.evaluate("shaderTrace");
      assert.deepEqual(versions, [...versions].sort((a, b) => a - b));
      for (const frame of frames) assert.equal(frame.value, values.get(frame.version));
      const order = frames.map(f => f.version);
      assert.deepEqual(order, [...order].sort((a, b) => a - b));
      assert.equal(versions.at(-1), file.version);
      const times = samples[i].sort((a, b) => a - b);
      console.log("SHADER_TYPING", JSON.stringify({ split: i, final: file.version, median: (times[5] + times[6]) / 2,
        p95: times[11], times, versions, frames: order }));
    }
    assert.equal(await fs.readFile(file.uri.fsPath, "utf8"), original);
  } finally {
    browser.dispose();
    for (const view of splits) view.browser.dispose();
  }
};
