"use strict";

const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const vscode = require("vscode");

function position(document, text, prefix) {
  const offset = document.getText().indexOf(text);
  assert(offset >= 0, text);
  return document.positionAt(offset + prefix.length);
}

async function eventually(request, validate, label) {
  let latest;
  for (let i = 0; i < 80; i++) {
    try {
      latest = await request();
      if (validate(latest)) return latest;
    } catch (error) {
      latest = String(error);
    }
    await new Promise(resolve => setTimeout(resolve, 100));
  }
  throw new Error(label + ": " + JSON.stringify(latest));
}

function label(item) {
  return typeof item.label === "string" ? item.label : item.label.label;
}

async function replace(document, text) {
  const edit = new vscode.WorkspaceEdit();
  edit.replace(document.uri, new vscode.Range(document.positionAt(0), document.positionAt(document.getText().length)), text);
  assert(await vscode.workspace.applyEdit(edit));
}

async function run() {
  const extension = vscode.extensions.getExtension("SolenodonteLabs.tua");
  assert(extension);
  assert.equal(fs.realpathSync(extension.extensionPath), fs.realpathSync(process.env.TUA_EXPECTED_EXTENSION_PATH));
  await extension.activate();
  const root = vscode.workspace.workspaceFolders[0].uri.fsPath;
  const main = await vscode.workspace.openTextDocument(path.join(root, "src/main.tua"));
  const provider = await vscode.workspace.openTextDocument(path.join(root, "src/factory.luau"));
  assert.equal(main.languageId, "tua");
  assert.equal(provider.languageId, "tua");
  await vscode.window.showTextDocument(main);
  const completion = (doc, pos) => vscode.commands.executeCommand("vscode.executeCompletionItemProvider", doc.uri, pos, ".");
  const valuePosition = position(main, "value.score", "value.");
  await eventually(() => completion(main, valuePosition), result => result?.items?.some(item => label(item) === "score"), "native member completion");
  const bodyPosition = position(main, "position.x", "position.");
  await eventually(() => completion(main, bodyPosition), result => {
    const labels = result?.items?.map(label) || [];
    return labels.includes("x") && labels.includes("y");
  }, "unannotated ECS callback completion");
  const definitions = await eventually(
    () => vscode.commands.executeCommand("vscode.executeDefinitionProvider", main.uri, position(main, "Factory.create", "Factory.cr")),
    result => result?.some(location => (location.targetUri || location.uri)?.fsPath.endsWith("factory.luau")),
    "mixed-suffix definition"
  );
  assert(definitions.length > 0);
  const original = provider.getText();
  await replace(provider, original.replace("score = 4", 'score = "changed"'));
  await eventually(() => vscode.languages.getDiagnostics(main.uri),
    result => result.some(item => String(item.code?.value ?? item.code) === "TL1100" && item.severity === vscode.DiagnosticSeverity.Error),
    "native unsaved dependency type change");
  await replace(provider, original);
  await eventually(() => vscode.languages.getDiagnostics(main.uri),
    result => !result.some(item => String(item.code?.value ?? item.code) === "TL1100" && item.severity === vscode.DiagnosticSeverity.Error),
    "native restored dependency");
  assert.equal(fs.readFileSync(provider.uri.fsPath, "utf8"), original, "overlay modified disk");
  await replace(provider, original.replace("score = 4", "score=4"));
  await eventually(() => vscode.commands.executeCommand("vscode.executeFormatDocumentProvider", provider.uri, { tabSize: 2, insertSpaces: true }),
    result => result?.length > 0, "upstream syntax formatting under .luau");
  await replace(provider, original);
  console.log("Installed VSIX native .tua/.luau completion, ECS context, definitions, overlay diagnostics and format passed");
}
module.exports = { run };
