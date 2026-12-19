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
// VS Code sends the command to whatever has keyboard focus. The suites emulate
// focus in the graph as well, so a graph that repaints after its own edit can
// make its editor group active at any point here. The webview then consumes the
// command without changing the document, so show the text editor and try again.
module.exports = async function textHistory(doc, command = "undo") {
  const browser = await connect();
  const reason = vscode.TextDocumentChangeReason[command === "undo" ? "Undo" : "Redo"];
  const changes = [];
  const listener = vscode.workspace.onDidChangeTextDocument(event => {
    if (event.document === doc && event.contentChanges.length) changes.push(event);
  });
  const changed = () => changes.some(event => event.reason === reason);
  try {
    for (let attempt = 1; !changed(); attempt++) {
      if (attempt > 4) throw Error(command + " did not change the document, got " + await focusState(browser));
      if (!await focusDocument(browser, doc)) continue;
      await vscode.commands.executeCommand(command);
      await waitFor(changed, command + " to change the document", 2000).catch(() => {});
    }
  } finally {
    listener.dispose();
    // A stray edit here would make the caller's expected text unreachable.
    const stray = changes.filter(event => event.reason !== reason);
    if (stray.length) console.log("SHADER_STRAY_EDIT", command, JSON.stringify(stray.map(event => event.contentChanges)));
  }
};

// Whether the text editor of `doc` got keyboard focus and kept it.
async function focusDocument(browser, doc) {
  await vscode.window.showTextDocument(doc, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("workbench.action.focusFirstEditorGroup");
  let held = 0;
  return waitFor(async () => {
    const focused = vscode.window.activeTextEditor?.document === doc && await browser.focusTextEditor();
    held = focused ? held + 1 : 0;
    return held >= 3;
  }, "the text editor to keep keyboard focus", 2000).catch(() => false);
}

function focusState(browser) {
  return browser.evaluate(`(() => {
    const name = el => el && el.tagName + "." + [...el.classList].join(".");
    const group = document.querySelector(".editor-group-container.active");
    return JSON.stringify({ focused: document.hasFocus(), active: name(document.activeElement),
      group: group && [...group.querySelectorAll(".monaco-editor")].map(el => name(el) + " in " + name(el.parentElement)) });
  })()`);
}
