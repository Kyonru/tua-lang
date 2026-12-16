"use strict";

const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");

module.exports = async function shaderHistory(doc, command, { browser, mouse, frames, run }) {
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
  // Transferring consumers can leave every operation label unchanged.
  // Wait for the actual version before the next palette or wiring action.
  const previous = doc.version;
  await run(`if (!window.shaderHistoryTrace) {
    window.shaderHistoryTrace = {};
    window.addEventListener("message", ({ data }) => {
      if (data.type === "snapshot") window.shaderHistoryTrace.version = data.documentVersion;
    });
  }`);
  await vscode.commands.executeCommand(command);
  await waitFor(async () => doc.version > previous &&
    await run("return window.shaderHistoryTrace.version") === doc.version, command + " graph version");
  await frames();
};
