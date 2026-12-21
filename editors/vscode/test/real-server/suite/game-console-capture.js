"use strict";

const assert = require("node:assert/strict");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { waitFor } = require("../../webview/cdp");

async function verifyConsoleCapture(mainPath) {
  const document = await vscode.workspace.openTextDocument(mainPath);
  await vscode.window.showTextDocument(document, { preview: false });
  await vscode.commands.executeCommand("tua.console.open");
  let preview = await previewContext(process.env.TUA_REAL_SERVER_CDP_PORT, "Tua Game Console");
  const evaluate = async expression => preview.browser.evaluate(expression, await preview.browser.documentContext("Tua Game Console"));
  const wait = async (condition, label) => {
    try {
      return await waitFor(() => evaluate(condition), label, 25000);
    } catch (error) {
      console.error("Console capture state:", await evaluate("document.body.innerText").catch(() => "unavailable"));
      throw error;
    }
  };
  const rowWith = text => `[...document.querySelectorAll(".row")].find(row => row.textContent.includes(${JSON.stringify(text)}))`;
  try {
    assert(await vscode.commands.executeCommand("tua.runLoveProject", {
      console: true, title: "Custom handler", instances: [{ name: "Game", args: ["custom"] }],
    }));
    await wait(rowWith("CUSTOM_HANDLER_RECEIVED") + " != null", "the project error handler executed");
    await wait('document.getElementById("detail-title").textContent === "Runtime failure" && document.getElementById("message-text").textContent.includes("nil") && !document.getElementById("open-source").disabled', "original custom handler failure is inspectable");
    assert.equal(await evaluate('document.getElementById("stop").disabled'), false);
    await evaluate('document.getElementById("stop").click()');
    await wait('document.getElementById("session").selectedOptions[0].textContent.includes("Stopped")', "custom error loop stopped");
    await vscode.commands.executeCommand("tua.stopLoveProject");
    assert(await vscode.commands.executeCommand("tua.testProject"));
    await waitFor(() => !vscode.tasks.taskExecutions.some(execution => execution.task.name === "Run Unit Tests"), "Busted task completed", 25000);
    await vscode.commands.executeCommand("tua.console.open");
    preview.browser.dispose();
    preview = await previewContext(process.env.TUA_REAL_SERVER_CDP_PORT, "Tua Game Console");
    await wait('document.getElementById("session").selectedOptions[0].textContent.includes("Tests failed")', "Busted exit status");
    await wait('document.getElementById("detail-title").textContent === "Test failure" && document.getElementById("message-text").textContent.includes("failing assertion") && document.getElementById("message-text").textContent.includes("Expected objects") && document.getElementById("cause").textContent.includes("expected (number) 2") && document.getElementById("cause").textContent.includes("received (number) 1")', "structured assertion failure selected");
    await evaluate('document.getElementById("open-source").click()');
    await waitFor(() => vscode.window.activeTextEditor?.document.uri.fsPath.endsWith(path.join("tests", "logging_spec.tua")) &&
      vscode.window.activeTextEditor.selection.active.line === 3, "actual assertion line opens");
    await evaluate(`[...document.querySelectorAll(".row")].find(row => row.textContent.includes("reports an unexpected error") && row.querySelector(".level").textContent === "ERROR").click()`);
    await wait('document.getElementById("detail-title").textContent === "Test failure" && document.getElementById("message-text").textContent.includes("TEST_UNEXPECTED")', "unexpected Busted error is captured");
    await evaluate('document.getElementById("search").value = "TEST_OUTPUT_READY"; document.getElementById("search").dispatchEvent(new Event("input"))');
    await wait(rowWith("TEST_OUTPUT_READY") + " != null", "ordinary test print is retained and searchable");
    assert.equal(await evaluate('document.querySelector(".row .level").textContent'), "INFO");
  } finally {
    await vscode.commands.executeCommand("tua.stopLoveProject");
    preview.browser.dispose();
  }
  console.log("REAL_SERVER_GAME_CONSOLE_CAPTURE custom error handler, test print, assertion and unexpected error passed");
}

module.exports = { verifyConsoleCapture };
