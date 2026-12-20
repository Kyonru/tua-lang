"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueWorkflow(mainPath) {
  const source = await vscode.workspace.openTextDocument(path.join(path.dirname(mainPath), "scene.tdialogue"));
  const otherPath = path.join(path.dirname(mainPath), "workflow-other.tdialogue");
  fs.writeFileSync(otherPath, "@dialogue 1\n@document workflow.other\n[start]\n// @id workflow.other.start\n: Another scene. (end)\n");
  const other = await vscode.workspace.openTextDocument(otherPath);
  await vscode.workspace.getConfiguration("tua").update("preview.enabled", true, vscode.ConfigurationTarget.Workspace);
  await vscode.window.showTextDocument(source, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("tua.previewDialogue");
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const preview = await previewContext(port, "Dialogue Preview");
  let context = preview.context;
  const evaluate = expression => preview.browser.evaluate(expression, context);
  const click = selector => evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);
  const set = (selector, value) => evaluate(`(() => { const field = document.querySelector(${JSON.stringify(selector)}); field.value = ${JSON.stringify(value)}; field.dispatchEvent(new Event("input", {bubbles:true})); field.dispatchEvent(new Event("change", {bubbles:true})); })()`);
  const wait = (expression, label) => waitFor(async () => {
    try { context = await preview.browser.documentContext("Dialogue Preview"); return await evaluate(expression); } catch { return false; }
  }, label, 20000);
  async function open(document) {
    await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("tua.previewDialogue");
    await wait(`document.querySelector(".workspace-header h1")?.textContent === ${JSON.stringify(path.basename(document.fileName))} && document.querySelector(".workspace-header").dataset.documentVersion === ${JSON.stringify(String(document.version))}`, "current preview");
    await wait('!!document.querySelector(".dialogue-node") || document.getElementById("flow-pane")?.hidden', "graph available");
    if (await evaluate('document.getElementById("flow-pane").hidden')) await click("#expand-dialogue");
    await wait('!!document.querySelector(".dialogue-node")', "flow cards");
    await evaluate('if (document.getElementById("dialogue-panel").hidden) document.getElementById("graph-toggle-tools").click()');
    await click('[data-graph-tab="write"]');
  }
  async function choose(label) {
    await evaluate(`(() => { const picker = document.getElementById("section-picker"); picker.value = [...picker.options].find(option => option.textContent === ${JSON.stringify(label)}).value; picker.dispatchEvent(new Event("change")); })()`);
    await wait(`document.getElementById("graph-selected").textContent === ${JSON.stringify(label)}`, "selected section " + label);
  }
  async function menu(label) {
    await click(`summary[aria-label=${JSON.stringify(label)}]`);
  }
  async function review(document, expected) {
    await wait('!document.getElementById("graph-proposal").hidden', "source proposal");
    await click("#graph-apply");
    await waitFor(() => expected.test(document.getText()), "applied source").catch(async error => {
      throw new Error(error.message + ": " + document.getText() + "\n" + await evaluate('document.getElementById("graph-edit-status").textContent'));
    });
    await wait(`document.querySelector(".workspace-header").dataset.documentVersion === ${JSON.stringify(String(document.version))}`, "refreshed source");
  }
  async function capture(name) {
    const dir = process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS;
    if (!dir) return;
    fs.mkdirSync(dir, { recursive: true });
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = await BrowserSession.connect(targets.find(target => target.type === "page").webSocketDebuggerUrl);
    try {
      await vscode.commands.executeCommand("notifications.clearAll");
      const result = await page.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(dir, name), Buffer.from(result.data, "base64"));
    } finally { page.dispose(); }
  }
  try {
    await open(source);
    await click(".authoring-problems > summary");
    await wait('document.querySelector(".authoring-problems[open] .source").textContent.includes("Warning · L") && !!document.getElementById("dialogue-open-problems")', "diagnostic severity, source location and Problems navigation");
    await capture("a11-problems.png");
    await click(".authoring-problems > summary");
    await choose("gate");
    await evaluate('document.querySelector(".dialogue-node[data-section-index=\\"1\\"] .node-header button").dispatchEvent(new MouseEvent("click", {bubbles:true, shiftKey:true}))');
    await wait('document.getElementById("map-selection-label").textContent === "2 selected"', "multi-selection");
    await evaluate('document.querySelector(".dialogue-node[data-section-index=\\"1\\"] .node-header button").dispatchEvent(new MouseEvent("click", {bubbles:true, shiftKey:true}))');
    await wait('document.getElementById("map-selection-label").textContent === "1 selected" && document.getElementById("graph-selected").textContent === "gate"', "deselection restores primary");
    await click('[data-graph-tab="layout"]');
    await set("#graph-color", "#a87546");
    await click("#graph-save-decoration");
    await evaluate('document.querySelector(".dialogue-node[data-section-index=\\"1\\"] .node-header button").dispatchEvent(new MouseEvent("click", {bubbles:true, shiftKey:true}))');
    await wait('document.getElementById("graph-color-state").textContent === "Mixed colors"', "mixed selection colors");
    await set("#graph-group", "Workflow");
    await click("#graph-save-decoration");
    await wait('document.querySelectorAll(".dialogue-node[data-selected=true][style*=\\"#a87546\\"]").length === 1', "group edit preserves distinct colors");
    await set("#graph-color", "#467da8");
    await click("#graph-save-decoration");
    await wait('document.querySelectorAll(".dialogue-node[data-selected=true][style*=\\"#467da8\\"]").length === 2', "shared group color");
    await click('[data-graph-tab="write"]');
    await click("#map-selection-label");
    await click("#map-fit-selection");
    const dragTargets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const dragPage = await BrowserSession.connect(dragTargets.find(target => target.type === "page").webSocketDebuggerUrl);
    try {
      await dragPage.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      await preview.browser.send("Emulation.setFocusEmulationEnabled", { enabled: true });
      await evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
      const positions = () => evaluate(`[...document.querySelectorAll(".dialogue-node[data-selected=true]")].map(node => new DOMMatrix(node.closest(".react-flow__node").style.transform)).map(matrix => [matrix.m41, matrix.m42])`);
      const before = await positions();
      assert.equal(before.length, 2);
      const origin = await dragPage.evaluate(`(() => {
        const frame = [...document.querySelectorAll("iframe")].find(frame => frame.src.startsWith("vscode-webview:") && frame.clientWidth);
        const box = frame.getBoundingClientRect();
        return [box.x, box.y];
      })()`);
      const point = await evaluate(`(() => {
        const box = document.querySelector(".dialogue-node[data-selected=true] .node-excerpts").getBoundingClientRect();
        return [box.left + box.width / 2, box.top + box.height / 2];
      })()`);
      const mouse = (type, dx, dy, pressed) => dragPage.send("Input.dispatchMouseEvent", {
        type, x: origin[0] + point[0] + dx, y: origin[1] + point[1] + dy,
        button: "left", buttons: pressed ? 1 : 0, clickCount: type === "mouseMoved" ? 0 : 1,
      });
      await mouse("mouseMoved", 0, 0, false);
      await mouse("mousePressed", 0, 0, true);
      await mouse("mouseMoved", 10, 12, true);
      await evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
      await mouse("mouseMoved", 30, 24, true);
      await mouse("mouseReleased", 30, 24, false);
      await waitFor(async () => {
        const after = await positions();
        if (after.length !== 2) return false;
        const dx = after[0][0] - before[0][0];
        const dy = after[0][1] - before[0][1];
        return Math.abs(dx) > 1 && Math.abs(dx - (after[1][0] - before[1][0])) < 1 && Math.abs(dy - (after[1][1] - before[1][1])) < 1;
      }, "selected cards move together");
    } finally { dragPage.dispose(); }
    await click("#map-fit-selection");
    await evaluate('document.getElementById("map-selection-label").scrollIntoView({block:"nearest"})');
    await evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
    await evaluate('if (!document.querySelector(".map-selection-menu").open) document.getElementById("map-selection-label").click()');
    await wait('(() => { const details = document.querySelector(".map-selection-menu"); const menu = details.querySelector("div").getBoundingClientRect(); return details.open && menu.width > 0 && menu.height > 0 && menu.left >= 0 && menu.right <= innerWidth && menu.top >= 0 && menu.bottom <= innerHeight; })()', "selection menu in viewport").catch(async error => {
      const state = await evaluate('(() => {const details = document.querySelector(".map-selection-menu"); const menu = details.querySelector("div"); return {open: details.open, bounds: menu.getBoundingClientRect().toJSON(), viewport: [innerWidth, innerHeight], trigger: details.querySelector("summary").getBoundingClientRect().toJSON(), style: menu.style.cssText}; })()');
      throw new Error(error.message + ": " + JSON.stringify(state));
    });
    await capture("a11-multi-selection.png");
    const config = vscode.workspace.getConfiguration("workbench");
    const previousTheme = config.inspect("colorTheme").workspaceValue;
    try {
      await config.update("colorTheme", "Light Modern", vscode.ConfigurationTarget.Workspace);
      await wait('document.body.classList.contains("vscode-light")', "light selection menu theme");
      await evaluate('if (!document.querySelector(".map-selection-menu").open) document.getElementById("map-selection-label").click()');
      await capture("a11-multi-selection-light.png");
      await config.update("colorTheme", "Default High Contrast", vscode.ConfigurationTarget.Workspace);
      await wait('document.body.classList.contains("vscode-high-contrast")', "high contrast selection menu theme");
      await evaluate('if (!document.querySelector(".map-selection-menu").open) document.getElementById("map-selection-label").click()');
      await capture("a11-multi-selection-high-contrast.png");
    } finally { await config.update("colorTheme", previousTheme, vscode.ConfigurationTarget.Workspace); }
    await evaluate('if (!document.querySelector(".map-selection-menu").open) document.getElementById("map-selection-label").click()');
    await click("#map-copy");
    await wait('document.getElementById("map-clipboard-status").textContent.includes("2 sections") && !document.getElementById("map-paste-quick").disabled', "visible clipboard feedback");
    await wait('!document.getElementById("map-paste").disabled', "clipboard ready");
    await click("#map-selection-label");
    await click("#map-paste");
    await review(source, /\[gate_copy\]\s*@branch context.open \[target:greeting_copy\] \[else:closed\]/);
    assert(source.getText().includes("[greeting_copy]"));
    assert(source.getText().includes("// @id playtest.harbor.greeting_copy.line"));
    await wait('document.querySelectorAll(".dialogue-node[style*=\\"#467da8\\"]").length === 4', "pasted nodes retain group color");
    await choose("greeting");
    await menu("Actions for dialogue line 1");
    await click('button[aria-label="Copy dialogue line 1"]');
    await wait('document.getElementById("writing-clipboard-status").textContent.includes("available to paste")', "line clipboard");
    await choose("done");
    await menu("Actions for dialogue line 1");
    await click('button[aria-label="Paste lines before line 1"]');
    await review(source, /\[done\][\s\S]*?\/\/ @id playtest\.harbor\.done\.line[\s\S]*?\/\/ @id play\.done/);
    await choose("done");
    await evaluate('document.querySelector(".writing-line-summary").dispatchEvent(new KeyboardEvent("keydown", {bubbles:true, key:"a", ctrlKey:true}))');
    await wait('document.getElementById("writing-selected-count").textContent === "2 lines selected" && !document.getElementById("writing-line-selection").hidden', "line selection feedback");
    await capture("a11-line-selection.png");
    await click("#writing-clear-lines");
    await choose("greeting");
    const line = '[data-line-id="play.hello"]';
    await click(line + " .writing-line-summary");
    await set(line + " > textarea", "Welcome, %{name}. Visits: %{visits}.");
    await click('button[aria-label="Review line 1 edit"]');
    await review(source, /Guide: Welcome, %\{name\}/);
    const metadata = vscode.workspace.textDocuments.find(document => document.uri.fsPath.endsWith("dialogue-localization.json"));
    const records = JSON.parse(metadata?.getText() || "{}");
    assert.equal(records.reviewed?.["play.hello"]?.fr, "Hello, %{name}. Visits: %{visits}.");
    assert.equal(records.associations?.["play.hello"]?.fr?.path, "src/guide.wav");
    await choose("greeting");
    await menu("Actions for choice 1");
    await click('button[aria-label="Remove choice 1"]');
    await wait('document.getElementById("graph-edit-status").textContent.includes("localization or recording metadata")', "localized identity protected from accidental removal");
    assert(source.getText().includes("// @id play.buy"));
    await choose("greeting");
    await click(line + " .writing-line-summary");
    await set(line + " > textarea", "Draft, %{name}. Visits: %{visits}.");
    await choose("closed");
    await menu("Actions for dialogue line 1");
    await click('button[aria-label="Copy dialogue line 1"]');
    await wait('document.getElementById("writing-clipboard-status").textContent.includes("available to paste")', "cross-file clipboard");
    await open(other);
    await menu("Actions for dialogue line 1");
    await click('button[aria-label="Paste lines before line 1"]');
    await review(other, /: Come back later\.\s*\/\/ @id workflow.other.start\n: Another scene\. \(end\)/);
    await open(source);
    await choose("greeting");
    await click(line + " .writing-line-summary");
    assert.equal(await evaluate(`document.querySelector(${JSON.stringify(line + " > textarea")}).value`), "Draft, %{name}. Visits: %{visits}.", "draft survives a cross-file workflow");
    await set("#reader-locale", "fr");
    await wait('document.getElementById("reader-locale").value === "fr" && document.querySelector(".dialogue-node[data-section-index=\\"1\\"]").textContent.includes("Bonjour")', "localized flow excerpt");
    await choose("closed");
    await click("#playtest");
    const playtest = await previewContext(port, "Dialogue Playtest");
    try {
      await waitFor(() => playtest.browser.evaluate('document.getElementById("text").textContent === "Revenez plus tard." && document.getElementById("entry").value === "closed" && document.querySelector(\'[data-pane="play"]\').getAttribute("aria-pressed") === "true"', playtest.context), "selected localized playtest", 20000);
      await capture("a11-playtest.png");
    } finally { playtest.browser.dispose(); }
    await open(source);
    await choose("greeting");
    await menu("Actions for dialogue line 1");
    await click('button[aria-label="Localize dialogue line 1"]');
    const localization = await previewContext(port, "Tua Localization");
    try {
      await waitFor(() => localization.browser.evaluate('document.getElementById("layout").classList.contains("coverage-hidden") && document.getElementById("progress").hidden && document.getElementById("selected").textContent === "play.hello" && document.getElementById("details").textContent.includes("Source changed") && document.getElementById("details").textContent.includes("src/guide.wav")', localization.context), "localized review and retained recording", 20000);
      await capture("a11-localization-review.png");
    } finally { localization.browser.dispose(); }
    await open(source);
    const files = vscode.workspace.getConfiguration("files");
    const previous = files.inspect("simpleDialog.enable").globalValue;
    const csv = path.join(path.dirname(path.dirname(mainPath)), "dialogue.csv");
    await files.update("simpleDialog.enable", true, vscode.ConfigurationTarget.Global);
    try {
      await click(".writing-section-menu > summary");
      await click("#writing-recording-export");
      await waitFor(async () => {
        if (fs.existsSync(csv) && fs.statSync(csv).size > 0) return true;
        await vscode.commands.executeCommand("workbench.action.acceptSelectedQuickOpenItem");
        return false;
      }, "recording sheet export", 20000);
      assert.match(fs.readFileSync(csv, "utf8"), /play\.hello/);
    } finally {
      await files.update("simpleDialog.enable", previous, vscode.ConfigurationTarget.Global);
    }
  } finally { preview.browser.dispose(); }
  console.log("REAL_SERVER_DIALOGUE_WORKFLOW multi-selection, copy/paste, retained drafts, localized playtest and production review passed");
}

module.exports = { verifyDialogueWorkflow };
