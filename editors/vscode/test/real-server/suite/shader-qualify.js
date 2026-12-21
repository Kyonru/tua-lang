"use strict";

// M14H: many animated previews, rapid edits, splits, reopening and
// accessibility of the Preview tab.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const { pointerTools } = require("./shader-wiring");
const textHistory = require("./text-history");

const VALUES = 44;
// Values that read the one this many lines up, so cards form columns.
const COLUMN = 11;
const BUDGET = 4;
const FIXTURE = `extern float time;

vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    float level = 0.25;
${Array.from({ length: VALUES }, (_, i) => `    float v${i} = fract(${i < COLUMN ? "uv.x" : "v" + (i - COLUMN)} * ${i + 1}.0 + time);`).join("\n")}
    return vec4(level, uv.y, v${VALUES - 1}, 1.0);
}
`;

const level = value => FIXTURE.replace("level = 0.25", "level = " + value);

// Main-thread time of each animation frame, all callbacks together.
function timeFrames() {
  const original = window.requestAnimationFrame;
  const frames = window.tuaFrameTimes = new Map();
  window.requestAnimationFrame = callback => original.call(window, now => {
    const start = performance.now();
    callback(now);
    frames.set(now, (frames.get(now) || 0) + performance.now() - start);
  });
}

// Everything a keyboard user can reach in the Preview tab, with its name.
function controls() {
  const body = document.querySelector("#preview-body");
  return [...body.querySelectorAll("button, input, select")].filter(item => item.getClientRects().length).map(item => {
    const box = item.getBoundingClientRect();
    const outer = body.getBoundingClientRect();
    return {
      tag: item.tagName, tab: item.tabIndex, disabled: item.disabled,
      name: (item.getAttribute("aria-label") || item.labels?.[0]?.textContent || item.textContent || "").trim(),
      outside: Math.round(Math.max(outer.left - box.left, box.right - outer.right)),
    };
  });
}

module.exports = async function qualify(fixtures, { openReference, graphViews }) {
  const file = fixtures.shaderGraphWave;
  const original = fs.readFileSync(file, "utf8");
  fs.writeFileSync(file, FIXTURE);
  const doc = await vscode.workspace.openTextDocument(file);
  await openReference(await vscode.workspace.openTextDocument(fixtures.shaderGraphReference), "wave.glsl");
  await vscode.commands.executeCommand("workbench.action.closeSidebar");
  await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
  const opened = [];
  const connect = async count => {
    const views = await graphViews("fract(uv.x * 1.0 + time)", count);
    const tools = await Promise.all(views.map(pointerTools));
    opened.push(...views.map(view => view.browser), ...tools.map(tool => tool.browser));
    return tools;
  };
  const write = text => {
    const edit = new vscode.WorkspaceEdit();
    edit.replace(doc.uri, new vscode.Range(doc.positionAt(0), doc.positionAt(doc.getText().length)), text);
    return vscode.workspace.applyEdit(edit);
  };
  const panel = ({ run }) => run(`
    const status = document.querySelector(".preview-status");
    const canvas = document.querySelector(".preview-canvas");
    return { state: status.dataset.state, text: status.textContent, title: document.querySelector(".preview-header strong").textContent, version: Number(status.dataset.version),
      red: canvas.width ? canvas.getContext("2d").getImageData(canvas.width >> 1, canvas.height >> 1, 1, 1).data[0] : -1 };`);
  const shows = async (tool, value, label) => {
    let now;
    await waitFor(async () => {
      now = await panel(tool);
      return now.state === "ready" && now.version === doc.version && Math.abs(now.red - Math.round(value * 255)) <= 2;
    }, label, 20000).catch(error => { throw Error(error.message + ": " + JSON.stringify(now) + ", document " + doc.version); });
  };
  // Show Pixel Color in the Preview tab. Its card may start off screen.
  const openPanel = async tool => {
    await tool.run('document.querySelector("#preview-tab").click()');
    const card = '.node[data-boundary="pixel"] strong';
    for (let i = 0; i < 14 && !await tool.run(`return !!document.querySelector('${card}')`); i++) {
      await tool.run('document.querySelector("#zoom-out").click()');
      await new Promise(resolve => setTimeout(resolve, 300));
    }
    await tool.run(`document.querySelector('${card}').click()`);
    await waitFor(() => tool.run('return document.querySelector(".preview-header strong").textContent === "Pixel Color"'), "Pixel Color in the panel");
  };
  try {
    let [tool] = await connect(1);
    const { run, frames } = tool;
    await openPanel(tool);
    await shows(tool, 0.25, "Pixel Color");

    // Accessibility: names, keyboard reach, themes and narrow panels.
    const list = await run("return (" + controls + ")()");
    assert(list.length >= 15, "the tab's controls");
    assert.deepEqual(await run(`return [...document.querySelectorAll("#preview-body [hidden]")].filter(item => item.getClientRects().length)
      .map(item => item.textContent)`), [], "hidden controls that still show");
    for (const item of list) {
      assert(item.name, "unnamed control: " + JSON.stringify(item));
      assert(item.disabled || item.tab >= 0, "not reachable by keyboard: " + item.name);
    }
    const names = list.map(item => item.name);
    assert.deepEqual(names.filter((name, i) => names.indexOf(name) !== i), [], "two controls share a name");
    assert.equal(await run(`return document.querySelector(".preview-canvas").getAttribute("aria-label")`), "Preview of Pixel Color");
    assert.equal(await run(`return document.querySelector(".preview-status").getAttribute("role")`), "status");
    // Every width the panel can have, without a control cut off at its edge.
    for (const width of [320, 260, 220, 190]) {
      await run(`document.querySelector("#preview-body").style.width = "${width}px"`);
      await frames();
      const cut = (await run("return (" + controls + ")()")).filter(item => item.outside > 1);
      assert.deepEqual(cut.map(item => item.name + " by " + item.outside), [], "controls cut off at " + width + " px");
      assert(await run(`const body = document.querySelector("#preview-body"); return body.scrollWidth <= body.clientWidth + 1`), "sideways scrolling at " + width + " px");
    }
    await run(`document.querySelector("#preview-body").style.width = ""`);
    console.log("SHADER_QUALIFY_NAMES passed names, keyboard reach and narrow panels for " + list.length + " controls");

    // Tab and Space work with real key events.
    const page = tool.browser;
    const key = async (name, code, number, text) => {
      for (const type of ["keyDown", "keyUp"]) {
        await page.send("Input.dispatchKeyEvent", { type, key: name, code, windowsVirtualKeyCode: number, ...(type === "keyDown" && text && { text }) });
      }
      await frames();
    };
    await run(`document.querySelector('[aria-label="Speed"]').focus()`);
    const focused = () => run("const item = document.activeElement; return item.getAttribute('aria-label') || item.textContent");
    await key("Tab", "Tab", 9);
    assert.equal(await focused(), "Time in seconds", "Tab moves through the panel in order");
    const outline = await run("const style = getComputedStyle(document.activeElement); return [style.outlineStyle, style.outlineWidth, style.boxShadow]");
    assert(outline[0] !== "none" && outline[1] !== "0px" || outline[2] !== "none", "visible focus: " + outline);
    await run(`document.querySelector('[aria-label="Signed: map −1…1 to 0…1"]').focus()`);
    await key(" ", "Space", 32, " ");
    assert(await run("return document.activeElement.checked"), "Space toggles a checkbox");
    await key(" ", "Space", 32, " ");
    console.log("SHADER_QUALIFY_KEYBOARD passed Tab order, visible focus and Space");

    // Nothing moves until the author presses Play, with or without reduced motion.
    const session = opened[0];
    await session.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
    assert(await run(`return matchMedia("(prefers-reduced-motion: reduce)").matches`), "reduced motion is emulated");
    const clock = () => run(`return document.querySelector('[aria-label="Time in seconds"]').value`);
    const before = await clock();
    await new Promise(resolve => setTimeout(resolve, 500));
    assert.equal(await clock(), before, "previews stay still");
    assert.equal(await run(`return document.querySelector("#preview-body").getAnimations({ subtree: true }).length`), 0, "no CSS animation");
    await session.send("Emulation.setEmulatedMedia", { features: [{ name: "forced-colors", value: "active" }] });
    assert(await run(`return matchMedia("(forced-colors: active)").matches`), "forced colors are emulated");
    const edges = await run(`return [...document.querySelectorAll("#preview-body button, #preview-body select, .preview-canvas")].filter(item => item.getClientRects().length)
      .filter(item => { const style = getComputedStyle(item); return style.borderTopStyle === "none" || parseFloat(style.borderTopWidth) === 0; })
      .map(item => item.getAttribute("aria-label") || item.textContent)`);
    assert.deepEqual(edges, [], "controls without an edge in forced colors");
    await tool.screenshot("qualify-forced-colors");
    await session.send("Emulation.setEmulatedMedia", { features: [] });
    console.log("SHADER_QUALIFY_DISPLAY passed reduced motion and forced colors");

    // Rapid edits, then undo and redo all of them.
    const steps = 20;
    const editor = await vscode.window.showTextDocument(doc, { viewColumn: vscode.ViewColumn.One, preview: false });
    const replaceLevel = async (from, to) => {
      const start = doc.getText().indexOf("level = " + from) + 8;
      assert(await editor.edit(edit => edit.replace(new vscode.Range(doc.positionAt(start), doc.positionAt(start + from.length)), to),
        { undoStopBefore: true, undoStopAfter: true }));
    };
    let last = "0.25";
    for (let i = 1; i <= steps; i++) {
      const next = (0.25 + i * 0.03).toFixed(2);
      await replaceLevel(last, next);
      last = next;
    }
    await shows(tool, Number(last), "the last of " + steps + " edits");
    const history = async (command, count) => {
      for (let i = 0; i < count; i++) await textHistory(doc, command);
    };
    await history("undo", steps);
    assert.equal(doc.getText(), FIXTURE, "undo every edit");
    await shows(tool, 0.25, "the first version after undo");
    await history("redo", steps);
    assert.equal(doc.getText(), level(last), "redo every edit");
    await shows(tool, Number(last), "the last version after redo");
    for (let i = 0; i < 2; i++) {
      await history("undo", steps);
      await history("redo", steps);
    }
    await history("undo", steps);
    await shows(tool, 0.25, "the first version after " + 7 * steps + " undo and redo steps");
    console.log("SHADER_QUALIFY_HISTORY passed " + steps + " rapid edits and repeated undo and redo");

    // Two splits of one shader keep their own panel and both follow an edit.
    await vscode.commands.executeCommand("vscode.openWith", doc.uri, "tua.shaderGraph", vscode.ViewColumn.Three);
    const splits = await connect(2);
    for (const split of splits) await openPanel(split);
    for (const split of splits) await shows(split, 0.25, "a split's preview");
    await write(level("0.75"));
    await Promise.all(splits.map((split, i) => shows(split, 0.75, "split " + i + " follows the edit")));
    await write(FIXTURE);
    await Promise.all(splits.map((split, i) => shows(split, 0.25, "split " + i + " follows the second edit")));
    console.log("SHADER_QUALIFY_SPLITS passed two splits of one shader");

    // Closing and reopening starts again without leftover state.
    await vscode.window.showTextDocument(doc, { viewColumn: vscode.ViewColumn.One, preview: false });
    const reopened = 6;
    for (let i = 0; i < reopened; i++) {
      const tabs = vscode.window.tabGroups.all.flatMap(group => group.tabs)
        .filter(tab => tab.input instanceof vscode.TabInputCustom && tab.input.viewType === "tua.shaderGraph");
      assert(tabs.length, "open graph tabs");
      await vscode.window.tabGroups.close(tabs);
      await waitFor(() => !vscode.window.tabGroups.all.flatMap(group => group.tabs).some(tab => tab.input?.viewType === "tua.shaderGraph"), "close the graphs");
      await vscode.commands.executeCommand("vscode.openWith", doc.uri, "tua.shaderGraph", vscode.ViewColumn.Two);
      [tool] = await connect(1);
      await openPanel(tool);
      await shows(tool, 0.25, "preview after reopening " + (i + 1));
    }
    console.log("SHADER_QUALIFY_REOPEN passed closing and reopening " + reopened + " times");

    // 40 animated thumbnails within the frame budget.
    const last40 = tool;
    await last40.run(`document.querySelector("#edit-selection").click(); document.querySelector('[data-key="show-all-previews"]').click();`);
    const count = () => last40.run(`
      const graph = document.querySelector("#graph").getBoundingClientRect();
      return [...document.querySelectorAll("#graph [data-preview-node][data-state=ready]")].filter(item => {
        const box = item.getBoundingClientRect();
        return box.right > graph.left && box.left < graph.right && box.bottom > graph.top && box.top < graph.bottom;
      }).length;`);
    await waitFor(async () => await count() > 0, "thumbnails", 30000);
    for (let i = 0; i < 14 && await count() < 40; i++) {
      await last40.run('document.querySelector("#zoom-out").click()');
      await new Promise(resolve => setTimeout(resolve, 700));
    }
    const visible = await count();
    const mounted = await last40.run('return document.querySelectorAll("#graph [data-preview-node]").length');
    await last40.run("(" + timeFrames + ")()");
    await last40.run(`[...document.querySelectorAll("#preview-body button")].find(item => item.textContent === "Play").click()`);
    await new Promise(resolve => setTimeout(resolve, 1000));
    await last40.run("window.tuaFrameTimes.clear()");
    await new Promise(resolve => setTimeout(resolve, 4000));
    const times = (await last40.run("return [...window.tuaFrameTimes.values()]")).filter(time => time > 0.05).sort((a, b) => a - b);
    await last40.run(`[...document.querySelectorAll("#preview-body button")].find(item => item.textContent === "Pause").click()`);
    const at = share => Number(times[Math.min(times.length - 1, Math.floor(times.length * share))]?.toFixed(2));
    console.log("SHADER_QUALIFY_FRAMES", JSON.stringify({ visible, mounted, seconds: 4, frames: times.length, median: at(0.5), p95: at(0.95), max: at(1) }));
    await last40.screenshot("qualify-forty");
    assert(visible >= 40, "only " + visible + " previews on screen");
    if (!process.env.TUA_QUALIFY_MEASURE) assert(at(0.95) <= BUDGET, "animated frames take " + at(0.95) + " ms");
  } finally {
    for (const browser of opened) browser.dispose();
    fs.writeFileSync(file, original);
  }
};
