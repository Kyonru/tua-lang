"use strict";

const vscode = require("vscode");
const { BrowserSession, waitFor } = require("../../webview/cdp");

// Focus emulation lasts as long as its session, so keep one for the run.
let workbench;
function connect() {
  workbench ??= (async () => {
    const port = process.env.TUA_REAL_SERVER_CDP_PORT;
    const targets = await (await fetch("http://127.0.0.1:" + port + "/json/list")).json();
    const page = targets.find(t => t.type === "page" && t.url.includes("workbench"));
    return BrowserSession.connect(page.webSocketDebuggerUrl);
  })();
  return workbench;
}

// Undo or redo one step in `doc` from its text editor, and wait for the edit.
// VS Code sends the command to whatever has keyboard focus. showTextDocument
// can return first, and a graph repaint can take focus back; a webview then
// consumes the command without changing the document.
module.exports = async function textHistory(doc, command = "undo") {
  await vscode.window.showTextDocument(doc, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("workbench.action.focusFirstEditorGroup");
  await waitFor(() => vscode.window.activeTextEditor?.document === doc, "active text editor before " + command);
  const browser = await connect();
  let held = 0;
  await waitFor(async () => {
    held = await browser.focusTextEditor() ? held + 1 : 0;
    return held >= 3;
  }, "the text editor to keep keyboard focus before " + command).catch(async error => {
    const state = await browser.evaluate(`(() => {
      const name = el => el && el.tagName + "." + [...el.classList].join(".");
      const group = document.querySelector(".editor-group-container.active");
      return JSON.stringify({ focused: document.hasFocus(), active: name(document.activeElement),
        group: group && [...group.querySelectorAll(".monaco-editor")].map(el => name(el) + " in " + name(el.parentElement)) });
    })()`);
    throw Error(error.message + ", got " + state);
  });
  const reason = vscode.TextDocumentChangeReason[command === "undo" ? "Undo" : "Redo"];
  const changes = [];
  const listener = vscode.workspace.onDidChangeTextDocument(event => {
    if (event.document === doc && event.contentChanges.length) changes.push(event);
  });
  try {
    await vscode.commands.executeCommand(command);
    await waitFor(() => changes.some(event => event.reason === reason), command + " to change the document");
  } finally {
    listener.dispose();
    // A stray edit here would make the caller's expected text unreachable.
    const stray = changes.filter(event => event.reason !== reason);
    if (stray.length) console.log("SHADER_STRAY_EDIT", command, JSON.stringify(stray.map(event => event.contentChanges)));
  }
};
