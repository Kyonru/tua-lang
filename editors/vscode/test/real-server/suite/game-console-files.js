"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifySavedConsole(mainPath) {
  const root = path.dirname(path.dirname(mainPath));
  const document = await vscode.workspace.openTextDocument(mainPath);
  await vscode.window.showTextDocument(document, { preview: false });
  execFileSync(process.env.TUA_REAL_SERVER_PATH, ["build"], { cwd: root });
  const sourceLine = document.getText().split("\n").findIndex(line => line.includes('logger.event("debug", "enemy.spawned"')) + 1;
  const map = JSON.parse(fs.readFileSync(path.join(root, "build/main.lua.map.json"), "utf8"));
  const generatedLine = map.lineMappings.find(mapping => mapping.sourceLine === sourceLine).generatedLine;
  const logPath = path.join(root, "game.tua-00000001.jsonl");
  const time = Date.now() - 3600000;
  const fields = { enemyId: 42, health: 85, alive: true, position: { x: 12.5, y: 24 } };
  const record = { v: 1, sequence: 1, time, level: "debug", scope: "combat", event: "enemy.spawned", fields, source: "main.lua", line: generatedLine };
  fs.writeFileSync(logPath, [
    JSON.stringify(record),
    JSON.stringify({ v: 1, sequence: 2, time, level: "warn", scope: "game", message: "low health" }),
    '{"v":1,"sequence":3,"level":"error"',
  ].join("\n"));
  await vscode.commands.executeCommand("tua.console.openLog", vscode.Uri.file(logPath));
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const preview = await previewContext(port, "Tua Game Console");
  const evaluate = async expression => preview.browser.evaluate(expression, await preview.browser.documentContext("Tua Game Console"));
  const wait = (expression, label) => waitFor(async () => {
    try { return await evaluate(expression); } catch { return false; }
  }, label, 20000);
  try {
    await wait('document.getElementById("session").selectedOptions[0].textContent.includes("Saved log") && document.getElementById("saved-log-description").textContent.includes("Incomplete final record")', "saved log and incomplete record warning");
    await evaluate('document.getElementById("search").value = "position.x"; document.getElementById("search").dispatchEvent(new Event("input"))');
    await wait('document.querySelectorAll(".row").length === 1 && document.querySelector(".row")?.textContent.includes("enemy.spawned")', "search nested fields in imported file");
    await evaluate('document.querySelector(".row").click()');
    await wait('document.getElementById("fields-body").textContent.includes("12.5") && document.getElementById("source-note").textContent.includes("current project build") && document.getElementById("open-source").textContent === "Open current source"', "saved event details and qualified mapping");
    assert.equal(await evaluate('document.getElementById("stop").disabled'), true);
    assert.equal(await evaluate('document.getElementById("export-selected").disabled'), false);
    await evaluate('document.getElementById("search").value = ""; document.getElementById("search").dispatchEvent(new Event("input"))');
    await wait('document.querySelectorAll(".row").length === 3', "show all imported records");
    await vscode.commands.executeCommand("workbench.action.toggleMaximizedPanel");
    await evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
    const shots = process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS;
    if (shots) {
      fs.mkdirSync(shots, { recursive: true });
      await vscode.commands.executeCommand("notifications.clearAll");
      const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const page = await BrowserSession.connect(targets.find(item => item.type === "page").webSocketDebuggerUrl);
      try {
        const result = await page.send("Page.captureScreenshot", { format: "png" });
        fs.writeFileSync(path.join(shots, "game-console-saved-log.png"), Buffer.from(result.data, "base64"));
      } finally { page.dispose(); }
    }
    await vscode.commands.executeCommand("workbench.action.toggleMaximizedPanel");
    await evaluate('document.getElementById("open-source").click()');
    await waitFor(() => vscode.window.activeTextEditor?.document.uri.toString() === document.uri.toString() &&
      vscode.window.activeTextEditor.selection.active.line === sourceLine - 1, "open current event source");
    await vscode.commands.executeCommand("tua.console.openLog", vscode.Uri.file(logPath));
    await wait('document.getElementById("session").options.length === 2 && document.getElementById("search").value === ""', "reopening replaces saved session");
    await evaluate('document.getElementById("open-original").click()');
    await waitFor(() => vscode.window.activeTextEditor?.document.uri.fsPath === logPath, "open original log in editor");
  } finally {
    preview.browser.dispose();
  }
  console.log("REAL_SERVER_GAME_CONSOLE_FILES saved JSON Lines, incomplete record, field search, source, and original file passed");
}

module.exports = { verifySavedConsole };
