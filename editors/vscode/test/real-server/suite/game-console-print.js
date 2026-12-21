"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { waitFor } = require("../../webview/cdp");

async function verifyPrintSources(mainPath) {
  const document = await vscode.workspace.openTextDocument(mainPath);
  await vscode.window.showTextDocument(document, { preview: false });
  const settings = vscode.workspace.getConfiguration("tua", document.uri);
  const previous = settings.inspect("console.printSource")?.workspaceValue;
  const configTarget = vscode.ConfigurationTarget.Workspace;
  await vscode.commands.executeCommand("tua.console.open");
  let preview = await previewContext(process.env.TUA_REAL_SERVER_CDP_PORT, "Tua Game Console");
  const evaluate = async expression => preview.browser.evaluate(expression, await preview.browser.documentContext("Tua Game Console"));
  const wait = async (condition, label) => {
    try { return await waitFor(() => evaluate(condition), label, 20000); }
    catch (error) {
      console.error("Print console state:", await evaluate("document.body.innerText").catch(() => "unavailable"));
      throw error;
    }
  };
  const row = text => `[...document.querySelectorAll(".row")].find(row => row.textContent.includes(${JSON.stringify(text)}))`;
  async function search(text) {
    await evaluate(`document.getElementById("search").value = ${JSON.stringify(text)}; document.getElementById("search").dispatchEvent(new Event("input"))`);
    await wait(row(text) + " != null", text + " captured");
  }
  async function run(command, title, enabled) {
    await settings.update("console.printSource", enabled, configTarget);
    assert(await vscode.commands.executeCommand(command, {
      console: true, title, instances: [{ name: "Game", args: [] }],
    }));
    await wait(`[...document.getElementById("session").options].some(option => option.textContent.startsWith(${JSON.stringify(title + " ·")}))`, "new print session");
    await evaluate(`(() => {
      const session = document.getElementById("session");
      session.value = [...session.options].find(option => option.textContent.startsWith(${JSON.stringify(title + " ·")})).value;
      session.dispatchEvent(new Event("change"));
    })()`);
    await wait(`document.getElementById("stop").title === ${JSON.stringify("Stop " + title)}`, "current print session controls");
    await search("PRINT_ARGS");
    const message = row("PRINT_ARGS");
    assert.match(await evaluate(message + ".textContent"), /converted\s+42/);
    assert.equal(await evaluate(message + '.querySelector(".source").dataset.available'), String(enabled));
    if (enabled) {
      await evaluate(message + ".click()");
      await wait('!document.getElementById("open-source").disabled && document.querySelector("#source-lines .active")?.textContent.includes("PRINT_ARGS")', "print call maps to the authored line");
      await search("SECOND_LINE");
      assert.equal(await evaluate(row("SECOND_LINE") + '.querySelector(".source").dataset.available'), "true");
    }
    await search("PRINT_MODULE");
    assert.equal(await evaluate(row("PRINT_MODULE") + '.querySelector(".source").dataset.available'), String(enabled));
    if (enabled) assert.match(await evaluate(row("PRINT_MODULE") + ".textContent"), /print_probe\.tua:1/);
    await search("PRINT_COUNT");
    assert.match(await evaluate(row("PRINT_COUNT") + ".textContent"), /PRINT_COUNT\s+1/);
    await search("PRINT_AFTER_PARTIAL");
    assert.match(await evaluate(row("PRINT_AFTER_PARTIAL") + ".textContent"), /partial PRINT_AFTER_PARTIAL/);
    assert.equal(await evaluate(row("PRINT_AFTER_PARTIAL") + '.querySelector(".source").dataset.available'), "false");
    await search("PRINT_CAUGHT");
    assert.match(await evaluate(row("PRINT_CAUGHT") + ".textContent"), /false\s+true/);
    await search("CUSTOM_OUTPUT");
    assert.match(await evaluate(row("CUSTOM_OUTPUT") + ".textContent"), /CUSTOM_OUTPUT PROJECT_OVERRIDE/);
    assert.equal(await evaluate(row("CUSTOM_OUTPUT") + '.querySelector(".source").dataset.available'), "false");
    assert(!await evaluate('document.body.innerText.includes("TUA_PRINT:")'));
    // The bootstrap must only exist in the launch directory.
    const builtConf = path.join(path.dirname(path.dirname(mainPath)), "build", "conf.lua");
    assert(!fs.readFileSync(builtConf, "utf8").includes("TUA_CONSOLE_PRINT_TOKEN"));
    await evaluate(`(() => {
      const session = document.getElementById("session");
      session.value = [...session.options].find(option => option.textContent.startsWith(${JSON.stringify(title + " ·")})).value;
      session.dispatchEvent(new Event("change"));
    })()`);
    await wait(`document.getElementById("stop").title === ${JSON.stringify("Stop " + title)} && !document.getElementById("stop").disabled`, "group stop ready");
    await evaluate('document.getElementById("stop").click()');
    await waitFor(() => !vscode.tasks.taskExecutions.some(execution => execution.task.name === title), title + " stopped", 15000);
    await vscode.commands.executeCommand("tua.console.open");
    preview.browser.dispose();
    preview = await previewContext(process.env.TUA_REAL_SERVER_CDP_PORT, "Tua Game Console");
  }
  try {
    await run("tua.runLoveProject", "Print source Run", true);
    await run("tua.runLoveProjectWithHotReload", "Print source Dev", true);
    await run("tua.runLoveProject", "Print source disabled", false);
  } finally {
    await settings.update("console.printSource", previous, configTarget);
    await vscode.commands.executeCommand("tua.stopLoveProject");
    preview.browser.dispose();
  }
  console.log("REAL_SERVER_GAME_CONSOLE_PRINT optional source links, print semantics, overrides, Run and Dev passed");
}

module.exports = { verifyPrintSources };
