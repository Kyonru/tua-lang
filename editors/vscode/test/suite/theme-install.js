"use strict";

const assert = require("node:assert/strict");
const vscode = require("vscode");
const { BrowserSession, waitFor } = require("../webview/cdp");

// The runner gives this test a disposable profile and empty extensions folder.
module.exports = async function verifyThemeInstall(port) {
  const targets = await (await fetch("http://127.0.0.1:" + port + "/json/list")).json();
  const browser = await BrowserSession.connect(targets.find(t => t.type === "page").webSocketDebuggerUrl);
  const installed = () => vscode.extensions.getExtension("SolenodonteLabs.indigo-carbon");
  const theme = () => vscode.workspace.getConfiguration("workbench").get("colorTheme");
  const before = theme();
  const command = vscode.commands.executeCommand;
  const open = async () => {
    const result = command("tua.setup.applyTheme");
    await waitFor(() => browser.evaluate(`document.querySelector(".quick-input-widget")?.innerText.includes("Install Only")`),
      "Indigo Carbon install choices");
    return { result };
  };
  try {
    assert(!installed(), "activating Tua and opening setup must not install Indigo Carbon");
    const cancel = await open();
    await command("workbench.action.closeQuickOpen");
    assert.equal(await cancel.result, false);
    assert(!installed());
    assert.equal(theme(), before);
    const approve = await open();
    await command("workbench.action.acceptSelectedQuickOpenItem");
    assert.equal(await approve.result, true, "install only succeeds");
    assert(installed()?.packageJSON.contributes.themes.some(item => item.label === "Indigo Carbon HC"));
    assert.equal(theme(), before, "install only preserves the current theme");
    console.log("THEME_INSTALL passed fresh profile, cancellation and install only");
  } finally {
    browser.dispose();
  }
};
