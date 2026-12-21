"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueEntryAuthoring(mainPath) {
  const folder = path.dirname(mainPath);
  const harborPath = path.join(folder, "entry-harbor.tdialogue");
  const towerPath = path.join(folder, "entry-tower.tdialogue");
  fs.writeFileSync(harborPath, '@dialogue 1\n@document harbor\n[start]\n// @id harbor.arrive\n: Hello. (end)\n');
  fs.writeFileSync(towerPath, '@dialogue 1\n[start]\n// @id tower.closed\n: Closed. (end)\n[arrival]\n// @id tower.arrive\n: Welcome. (end)\n');
  const harbor = await vscode.workspace.openTextDocument(harborPath);
  const tower = await vscode.workspace.openTextDocument(towerPath);
  await vscode.workspace.getConfiguration("tua").update("preview.enabled", true, vscode.ConfigurationTarget.Workspace);
  await vscode.window.showTextDocument(tower, { viewColumn: vscode.ViewColumn.One, preview: false });
  await waitFor(() => vscode.languages.getDiagnostics(tower.uri).some(diagnostic => diagnostic.message.includes("unreachable")), "initial entry diagnostics");
  await vscode.commands.executeCommand("tua.previewDialogue");
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const webview = await previewContext(port, "Dialogue Preview");
  let context = webview.context;
  const evaluate = expression => webview.browser.evaluate(expression, context);
  const click = selector => evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);
  const set = (selector, value) => evaluate(`(() => {
    const input = document.querySelector(${JSON.stringify(selector)});
    input.value = ${JSON.stringify(value)};
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);
  const wait = (predicate, label) => waitFor(async () => {
    try {
      context = await webview.browser.documentContext("Dialogue Preview");
      return await evaluate(predicate);
    } catch { return false; }
  }, label, 15000);
  async function ready(document) {
    await wait(`(() => {
      const flow = document.getElementById("flow-pane");
      if (flow?.hidden) document.getElementById("expand-dialogue")?.click();
      return document.querySelector(".workspace-title h1")?.textContent === ${JSON.stringify(path.basename(document.fileName))} &&
        document.querySelector(".workspace-header")?.dataset.documentVersion === ${JSON.stringify(String(document.version))} &&
        !!document.querySelector(".dialogue-node");
    })()`, "current dialogue graph");
  }
  async function write(document, index, tab = "write") {
    await ready(document);
    await evaluate('if (document.getElementById("dialogue-panel").hidden) document.getElementById("graph-toggle-tools").click()');
    await click('[data-graph-tab="' + tab + '"]');
    if (index !== undefined) await set("#section-picker", String(index));
  }
  async function review(selector, predicate) {
    let requestedAt = 0;
    await waitFor(async () => {
      try {
        context = await webview.browser.documentContext("Dialogue Preview");
        if (await evaluate(predicate)) return true;
        const clicked = await evaluate(`(() => {
          const button = document.querySelector(${JSON.stringify(selector)});
          const status = document.getElementById("graph-edit-status");
          if (!button || button.disabled || button.closest("[hidden], [inert]") || (${requestedAt !== 0} && status.textContent)) return false;
          button.click();
          return true;
        })()`);
        if (clicked) requestedAt = Date.now();
        return false;
      } catch { return false; }
    }, "source review result", 15000).catch(async error => {
      throw new Error(error.message + ": " + await evaluate('document.getElementById("graph-edit-status")?.textContent'));
    });
  }
  async function apply(document, selector, expected) {
    await review(selector, '!document.getElementById("graph-proposal").hidden');
    await click("#graph-apply");
    await waitFor(() => expected.test(document.getText()), "source edit applied");
    await ready(document);
  }
  async function capture(name) {
    if (!process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS) return;
    fs.mkdirSync(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS, { recursive: true });
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = await BrowserSession.connect(targets.find(target => target.type === "page").webSocketDebuggerUrl);
    try {
      await vscode.commands.executeCommand("notifications.clearAll");
      const shot = await page.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS, name), Buffer.from(shot.data, "base64"));
    } finally { page.dispose(); }
  }
  try {
    await write(tower, 1, "document");
    assert.equal(await evaluate('document.getElementById("writing-entry-status").textContent'), "Private");
    assert(await evaluate('document.querySelector(".flow-issues").textContent.includes("unreachable")'));
    await set("#writing-document-id", "tower");
    await apply(tower, "#writing-document-review", /@document tower/);
    await write(tower, 1, "document");
    await apply(tower, "#writing-entry-toggle", /@entry arrival/);
    await write(tower, 1, "document");
    assert.equal(await evaluate('document.getElementById("writing-entry-status").textContent'), "Public");
    assert(await evaluate('!document.querySelector(".flow-issues")'));
    await capture("dialogue-public-entry.png");

    await vscode.window.showTextDocument(harbor, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("tua.previewDialogue");
    await write(harbor, 0);
    await click("#writing-add-choice");
    await set("#writing-choice-text", "Visit the tower");
    await wait('[...document.getElementById("writing-choice-target").options].some(option => option.value === "tower#arrival")', "public entry in compatible destination picker");
    await set("#writing-choice-target", "tower#arrival");
    await apply(harbor, "#writing-choice-insert", /Visit the tower \[target:tower#arrival\]/);
    await wait('!!document.querySelector(".node-route[data-external-flow]")', "cross-file route on graph card");
    await click("#dialogue-zoom-fit");
    await evaluate('document.querySelector(".node-route[data-external-flow]").scrollIntoView({ block: "center" })');
    await evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))");
    await capture("dialogue-cross-file-route.png");
    await click(".node-route[data-external-flow]");
    await ready(tower);
    await wait('document.getElementById("section-picker").value === "1"', "named destination opened in Flow");
    await write(tower, 1, "document");
    await review("#writing-entry-toggle", 'document.getElementById("graph-edit-status").textContent.includes("public entry") && document.getElementById("graph-proposal").hidden');
    assert(tower.getText().includes("@entry arrival"));

    await click('[data-graph-tab="write"]');
    await click("#writing-rename-section");
    await waitFor(() => vscode.window.activeTextEditor?.document.uri.toString() === tower.uri.toString() &&
      vscode.window.activeTextEditor.selection.active.line === tower.positionAt(tower.getText().indexOf("[arrival]") + 1).line, "linked rename opened on source");
    const renamed = await vscode.commands.executeCommand("vscode.executeDocumentRenameProvider", tower.uri,
      tower.positionAt(tower.getText().indexOf("[arrival]") + 1), "pier");
    assert.equal(renamed.entries().length, 2);
    await vscode.commands.executeCommand("cancelRenameInput").then(undefined, () => {});
    assert(await vscode.workspace.applyEdit(renamed));
    assert(harbor.getText().includes("tower#pier"));
    assert(tower.getText().includes("@entry pier"));

    await vscode.window.showTextDocument(harbor, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("tua.previewDialogue");
    const replaceTarget = async (before, after) => {
      const start = harbor.getText().indexOf(before);
      assert(start >= 0);
      const edit = new vscode.WorkspaceEdit();
      edit.replace(harbor.uri, new vscode.Range(harbor.positionAt(start), harbor.positionAt(start + before.length)), after);
      assert(await vscode.workspace.applyEdit(edit));
    };
    await replaceTarget("tower#pier", "tower#absent");
    await ready(harbor);
    await wait('document.querySelector(".flow-issues")?.textContent.includes("no public entry")', "unresolved cross-file route");
    await click(".node-route[data-edit-external-route]");
    await set("#graph-target", "tower#pier");
    await apply(harbor, "#graph-propose", /target:tower#pier/);
    await replaceTarget("tower#pier", "absent");
    await wait('document.getElementById("conversation-reader")?.textContent.includes("unknown target") && document.querySelector(".flow-issues [data-source]")', "invalid local target source diagnostics");
  } finally {
    webview.browser.dispose();
  }
  console.log("REAL_SERVER_DIALOGUE_ENTRY_AUTHORING document IDs, public entries, linked navigation, rename and route repair passed");
}

module.exports = { verifyDialogueEntryAuthoring };
