"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyGameConsole(mainPath) {
  const document = await vscode.workspace.openTextDocument(mainPath);
  await vscode.window.showTextDocument(document, { viewColumn: vscode.ViewColumn.One, preview: false });
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  await vscode.commands.executeCommand("tua.console.open");
  let preview = await previewContext(port, "Tua Game Console");
  const evaluate = async expression => preview.browser.evaluate(expression, await preview.browser.documentContext("Tua Game Console"));
  const wait = async (expression, label) => {
    try {
      return await waitFor(async () => {
        try { return await evaluate(expression); } catch { return false; }
      }, label, 25000);
    } catch (error) {
      const state = await evaluate("document.body.innerText").catch(() => "Console view unavailable");
      console.error("Game Console state:", state.slice(0, 6000));
      throw error;
    }
  };
  async function capture(name) {
    const shots = process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS;
    if (!shots) return;
    fs.mkdirSync(shots, { recursive: true });
    await vscode.commands.executeCommand("notifications.clearAll");
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = await BrowserSession.connect(targets.find(item => item.type === "page").webSocketDebuggerUrl);
    try {
      const result = await page.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(shots, name), Buffer.from(result.data, "base64"));
    } finally { page.dispose(); }
  }
  async function chooseSession(title) {
    await wait(`Array.from(document.getElementById("session").options).some(option => option.textContent.includes(${JSON.stringify(title)}))`, "session " + title);
    await evaluate(`(() => { const field = document.getElementById("session"); field.value = [...field.options].find(option => option.textContent.includes(${JSON.stringify(title)})).value; field.dispatchEvent(new Event("change")); })()`);
    await wait(`document.getElementById("session").selectedOptions[0].textContent.includes(${JSON.stringify(title)}) && document.getElementById("stop").title === "Stop " + document.getElementById("session").selectedOptions[0].textContent.split(" · ")[0]`, "session controls updated for " + title);
  }
  try {
    const launched = await vscode.commands.executeCommand("tua.runLoveProject", {
      console: true, title: "Console qualification",
      instances: [{ name: "Peer", args: ["peer"] }, { name: "Failure", args: ["fail"] }],
    });
    assert(launched, "managed LÖVE run starts");
    await wait('document.getElementById("detail-title").textContent.includes("failure") && document.getElementById("message-text").textContent.includes("nil") && document.querySelector("#frames button")', "runtime failure with mapped stack");
    await wait('document.getElementById("cause").textContent.includes("missing") && document.getElementById("action").textContent.includes("if missing ~= nil") && document.getElementById("failure-evidence").textContent.includes("Line 3")', "source-aware nil explanation and suggested guard");
    const selectedScope = await evaluate('document.getElementById("session").selectedOptions[0].textContent');
    assert.match(selectedScope, /Failure/);
    await evaluate('document.getElementById("search").value = "position.x"; document.getElementById("search").dispatchEvent(new Event("input"))');
    await wait('document.querySelector(".row")?.textContent.includes("enemy.spawned") && document.querySelector(".row .repeat")?.textContent === "×2"', "structured field search and duplicate collapse");
    await evaluate('document.querySelector(".row").click()');
    await wait('document.getElementById("detail-title").textContent === "DEBUG event" && !document.getElementById("event-fields").hidden && document.getElementById("fields-body").textContent.includes("position.x") && document.getElementById("fields-body").textContent.includes("12.5") && !document.getElementById("open-source").disabled', "typed fields and mapped event source");
    assert.equal(await evaluate('document.querySelectorAll("#fields-body [data-type=boolean]").length'), 1);
    await vscode.commands.executeCommand("workbench.action.toggleMaximizedPanel");
    await evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
    await capture("game-console-event.png");
    await vscode.commands.executeCommand("workbench.action.toggleMaximizedPanel");

    await evaluate('document.getElementById("search").value = "fallback texture"; document.getElementById("search").dispatchEvent(new Event("input"))');
    await wait('document.querySelector(".row")?.textContent.includes("fallback texture")', "search within failed session");
    await evaluate('document.getElementById("search").value = ""; document.getElementById("search").dispatchEvent(new Event("input"))');
    await wait('Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("nil"))', "failure returns after search clear");
    await evaluate('Array.from(document.querySelectorAll(".row")).find(row => row.textContent.includes("nil")).click()');
    await wait('!document.getElementById("open-source").disabled && document.querySelector("#source-lines .active")', "source excerpt");
    await capture("game-console-failure.png");
    await vscode.commands.executeCommand("workbench.action.toggleMaximizedPanel");
    await evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
    await capture("game-console-expanded.png");
    const config = vscode.workspace.getConfiguration("workbench");
    const previousTheme = config.inspect("colorTheme").workspaceValue;
    try {
      await config.update("colorTheme", "Light Modern", vscode.ConfigurationTarget.Workspace);
      await wait('document.body.classList.contains("vscode-light")', "light console");
      await capture("game-console-light.png");
      await config.update("colorTheme", "Default High Contrast", vscode.ConfigurationTarget.Workspace);
      await wait('document.body.classList.contains("vscode-high-contrast")', "high contrast console");
      await capture("game-console-high-contrast.png");
    } finally {
      await config.update("colorTheme", previousTheme, vscode.ConfigurationTarget.Workspace);
      await vscode.commands.executeCommand("workbench.action.toggleMaximizedPanel");
    }
    await evaluate('document.getElementById("open-source").click()');
    await waitFor(() => vscode.window.activeTextEditor?.document.uri.toString() === document.uri.toString() &&
      vscode.window.activeTextEditor.selection.active.line === 3, "jump to authored failing expression");
    const originalSource = document.getText();
    const replaceSource = async text => {
      const edit = new vscode.WorkspaceEdit();
      const end = document.positionAt(document.getText().length);
      edit.replace(document.uri, new vscode.Range(new vscode.Position(0, 0), end), text);
      assert(await vscode.workspace.applyEdit(edit));
      assert(await document.save());
    };
    try {
      await replaceSource("-- edited after launch\n" + originalSource);
      await evaluate('Array.from(document.querySelectorAll(".row")).find(row => row.textContent.includes("nil")).click()');
      await wait('document.getElementById("source-note").textContent.includes("changed since this run") && document.getElementById("open-source").textContent === "Open current source"', "changed source does not present stale line as exact");
      await capture("game-console-stale-source.png");
    } finally {
      await replaceSource(originalSource);
    }
    await vscode.commands.executeCommand("workbench.action.closePanel");
    await vscode.commands.executeCommand("tua.console.open");
    preview.browser.dispose();
    preview = await previewContext(port, "Tua Game Console");
    await wait('document.getElementById("session").selectedOptions[0].textContent.includes("Failure") && Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("nil"))', "panel reopens with retained failure");

    await evaluate('document.getElementById("stop").click()');
    await wait('document.getElementById("session").selectedOptions[0].textContent.includes("Stopped")', "stop failed player independently");
    await evaluate('(() => { const field = document.getElementById("session"); field.value = [...field.options].find(option => option.textContent.includes("Peer")).value; field.dispatchEvent(new Event("change")); })()');
    await wait('Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("GAME_CONSOLE_READY")) && !Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("attempt to index")) && !document.getElementById("stop").disabled', "peer output stays isolated");
    await vscode.commands.executeCommand("tua.stopLoveProject");
    await waitFor(() => vscode.tasks.taskExecutions.length === 0, "run processes closed", 15000);
    const dev = await vscode.commands.executeCommand("tua.runLoveProjectWithHotReload", { console: true, title: "Console Dev", instances: [{ name: "Failure", args: ["fail"] }] });
    assert(dev, "managed Dev session starts");
    await chooseSession("Console Dev: Failure");
    await wait('Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("GAME_CONSOLE_READY"))', "unbuffered managed Dev output");
    await wait('Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("enemy.spawned"))', "managed Dev structured event");
    await wait('document.getElementById("detail-title").textContent.includes("failure") && document.getElementById("message-text").textContent.includes("nil") && document.querySelector("#frames button")', "Dev failure with mapped stack");
    await chooseSession("Console Dev ·");
    await wait('document.getElementById("session").selectedOptions[0].textContent.startsWith("Console Dev ·") && !document.getElementById("stop").disabled', "Dev group selected");
    await evaluate('document.getElementById("stop").click()');
    await wait('document.getElementById("session").selectedOptions[0].textContent.includes("Stopped")', "Dev group stopped");
    await waitFor(() => !vscode.tasks.taskExecutions.some(execution => execution.task.name === "Console Dev"), "Dev task closed", 15000);
    const probePath = path.join(path.dirname(mainPath), "reload_probe.tua");
    const originalProbe = fs.readFileSync(probePath, "utf8");
    try {
      assert(await vscode.commands.executeCommand("tua.runLoveProjectWithHotReload", {
        console: true, title: "Console revision", instances: [{ name: "Player", args: ["reload"] }],
      }));
      await chooseSession("Console revision: Player");
      await wait('Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("PROBE_INITIAL") && row.querySelector(".source").dataset.available === "true")', "initial module has mapped source");
      fs.writeFileSync(probePath, "-- changed module revision\n" + originalProbe.replace("PROBE_INITIAL", "PROBE_CHANGED").replace("PROBE_CACHED", "PROBE_CURRENT"));
      await wait('Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("PROBE_CHANGED"))', "changed module emits after real hot reload");
      await evaluate('Array.from(document.querySelectorAll(".row")).find(row => row.textContent.includes("PROBE_CHANGED")).click()');
      await wait('document.getElementById("message-text").textContent.includes("PROBE_CHANGED") && !document.getElementById("open-source").disabled && document.querySelector("#source-lines .active")?.textContent.includes("PROBE_CHANGED")', "changed module maps to its exact new revision");
      await wait('Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("PROBE_CURRENT")) && Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("PROBE_CACHED"))', "old and new closures both emit after reload");
      await evaluate('Array.from(document.querySelectorAll(".row")).find(row => row.textContent.includes("PROBE_CACHED")).click()');
      await wait('document.getElementById("source-note").textContent.includes("changed since this run") && document.getElementById("open-source").textContent === "Open current source"', "cached closure uses its earlier source fingerprint");
      await evaluate('Array.from(document.querySelectorAll(".row")).find(row => row.textContent.includes("PROBE_CURRENT")).click()');
      await wait('document.querySelector("#source-lines .active")?.textContent.includes("PROBE_CURRENT") && document.getElementById("open-source").textContent === "Open source"', "new closure uses the updated line");
    } finally {
      try {
        await chooseSession("Console revision ·");
        await evaluate('document.getElementById("stop").click()');
        await waitFor(() => !vscode.tasks.taskExecutions.some(execution => execution.task.name === "Console revision"), "revision Dev task closed", 15000);
      } finally {
        fs.writeFileSync(probePath, originalProbe);
      }
    }
    if (vscode.extensions.getExtension("ismoh-games.second-local-lua-debugger-vscode") || vscode.extensions.getExtension("tomblind.local-lua-debugger-vscode")) {
      const debug = await vscode.commands.executeCommand("tua.debugLoveProject", {
        title: "Console Debug", instances: [{ name: "Exception", args: ["fail"] }],
      });
      assert(debug, "managed debug starts using installed adapter");
      await vscode.commands.executeCommand("tua.console.open");
      preview.browser.dispose();
      preview = await previewContext(port, "Tua Game Console");
      await chooseSession("Console Debug: Exception");
      await wait('document.getElementById("detail-title").textContent.includes("exception") || Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("nil"))', "debugger failure output");
      await evaluate('document.getElementById("search").value = "GAME_CONSOLE_READY"; document.getElementById("search").dispatchEvent(new Event("input"))');
      await wait('Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("GAME_CONSOLE_READY"))', "debugger output received");
      await evaluate('document.getElementById("search").value = "position.x"; document.getElementById("search").dispatchEvent(new Event("input"))');
      await wait('document.querySelector(".row")?.textContent.includes("enemy.spawned")', "debugger structured event");
      await evaluate('document.querySelector(".row").click()');
      await wait('!document.getElementById("event-fields").hidden && document.getElementById("fields-body").textContent.includes("position.x") && !document.getElementById("open-source").disabled', "debugger event details and source");
      await capture("game-console-debug-event.png");
      await evaluate('document.getElementById("search").value = ""; document.getElementById("search").dispatchEvent(new Event("input"))');
      await wait('Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("nil"))', "debugger failure returns after search clear");
      await evaluate('Array.from(document.querySelectorAll(".row")).find(row => row.textContent.includes("nil")).click()');
      await capture("game-console-debug.png");
      const active = vscode.debug.activeDebugSession;
      if (active) await vscode.debug.stopDebugging(active);
    }
    const configPath = path.join(path.dirname(path.dirname(mainPath)), "tua.toml");
    const originalConfig = fs.readFileSync(configPath, "utf8");
    try {
      fs.writeFileSync(configPath, originalConfig.replace("emit_maps = true", "emit_maps = false"));
      const unmapped = await vscode.commands.executeCommand("tua.runLoveProject", {
        console: true, title: "Console without maps", instances: [{ name: "Failure", args: ["fail"] }],
      });
      assert(unmapped, "run without maps starts");
      await vscode.commands.executeCommand("tua.console.open");
      preview.browser.dispose();
      preview = await previewContext(port, "Tua Game Console");
      await chooseSession("Console without maps: Failure");
      await wait('Array.from(document.querySelectorAll(".row")).some(row => row.textContent.includes("nil"))', "raw failure without maps");
      await evaluate('Array.from(document.querySelectorAll(".row")).find(row => row.textContent.includes("nil")).click()');
      await wait('document.getElementById("detail-title").textContent.includes("failure") && document.getElementById("open-source").disabled && document.getElementById("raw").textContent.includes("main.lua")', "missing map preserves generated traceback without guessing");
      await vscode.commands.executeCommand("tua.stopLoveProject");
    } finally {
      fs.writeFileSync(configPath, originalConfig);
    }
  } finally {
    const active = vscode.debug.activeDebugSession;
    if (active) await vscode.debug.stopDebugging(active);
    await vscode.commands.executeCommand("tua.stopLoveProject");
    preview.browser.dispose();
  }
  console.log("REAL_SERVER_GAME_CONSOLE real Run, Dev and available Debug output, failure, filters, source navigation and independent player stop passed");
}

module.exports = { verifyGameConsole };
