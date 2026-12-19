"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { previewContext } = require("./graph-previews");
const { BrowserSession, waitFor } = require("../../webview/cdp");

async function verifyDialogueLocalization(mainPath) {
  const source = await vscode.workspace.openTextDocument(path.join(path.dirname(mainPath), "scene.tdialogue"));
  await vscode.window.showTextDocument(source, { viewColumn: vscode.ViewColumn.One, preview: false });
  await vscode.commands.executeCommand("tua.showLocalizationExplorer", source.uri);
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  const webview = await previewContext(port, "Tua Localization");
  const evaluate = expression => webview.browser.evaluate(expression, webview.context);
  const wait = (expression, label) => waitFor(() => evaluate(expression), label, 20000);
  const select = (id, value) => evaluate(`(() => { const element = document.getElementById(${JSON.stringify(id)}); element.value = ${JSON.stringify(value)}; element.dispatchEvent(new Event('change')); })()`);
  const chooseRow = key => evaluate(`document.querySelector('[data-key=' + JSON.stringify(${JSON.stringify(key)}) + '] button').click()`);
  const edit = value => evaluate(`(() => { const field = document.querySelector('#details textarea'); field.value = ${JSON.stringify(value)}; field.dispatchEvent(new Event('input')); })()`);
  const clickText = label => evaluate(`Array.from(document.querySelectorAll('button')).find(button => button.textContent === ${JSON.stringify(label)}).click()`);
  async function screenshot(name) {
    if (!process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS) return;
    fs.mkdirSync(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS, { recursive: true });
    await vscode.commands.executeCommand("notifications.clearAll");
    await vscode.commands.executeCommand("workbench.action.closeSidebar");
    await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    const page = await BrowserSession.connect(targets.find(target => target.type === "page").webSocketDebuggerUrl);
    try {
      const shot = await page.send("Page.captureScreenshot", { format: "png" });
      fs.writeFileSync(path.join(process.env.TUA_DIALOGUE_AUTHORING_SCREENSHOTS, name), Buffer.from(shot.data, "base64"));
    } finally { page.dispose(); }
  }
  try {
    await wait('document.getElementById("summary").textContent.includes("6 keys")', "catalog coverage");
    await select("filter-locale", "fr");
    await select("filter", "missing");
    await wait('document.querySelectorAll("#table tbody tr").length === 1 && document.querySelector("#table tbody tr").dataset.key === "play.leave"', "missing French translation");
    await select("current-locale", "fr");
    await edit("Quitter.");
    await clickText("Save translation");
    await wait('document.getElementById("notice").textContent.includes("applied")', "translation proposal applied");
    const catalog = vscode.workspace.textDocuments.find(document => document.uri.fsPath.endsWith("locales/fr.lua"));
    assert(catalog?.getText().includes("Quitter."));
    await wait('document.getElementById("summary").textContent.includes("0 keys")', "missing filter updates after edit");
    await select("filter", "all");
    await wait('document.querySelectorAll("#table tbody tr").length === 6', "all translation keys");
    await chooseRow("play.hello");
    await select("current-locale", "fr");
    await wait('document.querySelector("#details textarea")?.value.includes("Bonjour")', "French translation editor");
    await wait('document.getElementById("details").textContent.includes("harbor.greeting")', "voice cue association");
    await wait('document.getElementById("details").textContent.includes("src/guide.wav")', "voice asset association");
    await screenshot("dialogue-localization-workspace.png");
    await clickText("Clear association");
    await wait('document.getElementById("details").textContent.includes("No asset associated")', "clear association refresh");
    await edit("Salut, %{name}. Visites : %{visits}.");
    await clickText("Save translation");
    await wait('document.getElementById("notice").textContent.includes("applied")', "editing existing translation");
    await waitFor(() => catalog.getText().includes("Salut, %{name}"), "catalog retains Unicode and placeholder edits");
    const metadata = vscode.workspace.textDocuments.find(document => document.uri.fsPath.endsWith("dialogue-localization.json"));
    assert(metadata && JSON.parse(metadata.getText()).reviewed["play.hello"].fr.includes("Hello"));
    await wait('document.querySelector("#details textarea")?.value.includes("Salut")', "reviewed translation refresh");
    const editSource = new vscode.WorkspaceEdit();
    const start = source.positionAt(source.getText().indexOf("Hello"));
    editSource.replace(source.uri, new vscode.Range(start, source.positionAt(source.getText().indexOf("Hello") + 5)), "Welcome");
    assert(await vscode.workspace.applyEdit(editSource));
    await select("filter", "changed");
    await wait('document.querySelectorAll("#table tbody tr").length === 1 && document.querySelector("#table tbody tr").dataset.key === "play.hello"', "source changed after translation review");
    await screenshot("dialogue-localization-changed.png");
    await clickText("Save translation");
    await wait('document.getElementById("summary").textContent.includes("0 keys")', "reviewing the updated source clears the locale filter");
    const metadataValue = JSON.parse(metadata.getText());
    metadataValue.associations["play.hello"] = { fr: { cue: "harbor.greeting", path: "src/guide.wav" } };
    const metadataEdit = new vscode.WorkspaceEdit();
    metadataEdit.replace(metadata.uri, new vscode.Range(metadata.positionAt(0), metadata.positionAt(metadata.getText().length)), JSON.stringify(metadataValue, null, 2) + "\n");
    assert(await vscode.workspace.applyEdit(metadataEdit));
    assert(metadata.isDirty, "rename uses the unsaved sidecar");
    const renamePosition = source.positionAt(source.getText().indexOf("play.hello") + 6);
    const rename = await vscode.commands.executeCommand("vscode.executeDocumentRenameProvider", source.uri, renamePosition, "welcome");
    assert(rename, "rename proposal");
    assert(await vscode.workspace.applyEdit(rename));
    assert(source.getText().includes("// @id play.welcome"));
    assert(catalog.getText().includes("welcome"));
    const renamed = JSON.parse(metadata.getText());
    assert.equal(renamed.associations["play.welcome"].fr.path, "src/guide.wav");
    assert(renamed.reviewed["play.welcome"].fr.includes("Welcome"));
    assert.equal(renamed.associations["play.hello"], undefined);
    await vscode.window.showTextDocument(source, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("undo");
    await waitFor(() => source.getText().includes("// @id play.hello") && JSON.parse(metadata.getText()).associations["play.hello"], "rename undo restores sidecar and script");
  } finally { webview.browser.dispose(); }
  console.log("REAL_SERVER_DIALOGUE_LOCALIZATION coverage, missing translations, conflict-checked edits, voice metadata and reviewed-source filtering passed");
}

module.exports = { verifyDialogueLocalization };
