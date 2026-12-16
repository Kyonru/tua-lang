"use strict";

const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");

module.exports = async function shaderHistory(doc, command, { browser, mouse, frames }) {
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
};
