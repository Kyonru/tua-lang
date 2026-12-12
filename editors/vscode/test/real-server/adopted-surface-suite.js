"use strict";

const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const vscode = require("vscode");
const { previewContext } = require("./suite/graph-previews");
const { waitFor } = require("../webview/cdp");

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

async function verifyAdoptedGraphs(main, root) {
  const port = process.env.TUA_REAL_SERVER_CDP_PORT;
  assert(port, "the adopted installed host must expose its local test CDP port");
  const components = await vscode.workspace.openTextDocument(path.join(root, "src/components.luau"));
  const originalMain = main.getText();
  async function view(command, title, target, validate) {
    await vscode.window.showTextDocument(main, { preview: false });
    await vscode.commands.executeCommand(command, target);
    return await waitFor(async () => {
      const result = await previewContext(port, title);
      try {
        const facts = await result.browser.evaluate(`({
          text: document.body.textContent,
          insights: document.getElementById("insight-count")?.textContent,
          source: !!document.querySelector("#detail .detail-header button")
        })`, result.context);
        if (validate(facts)) return result;
      } catch (error) {
        // VS Code can replace the webview between finding its title and
        // reading the checked facts. Acquire the current context on retry.
        if (error.message !== "Cannot find context with specified id") {
          result.browser.dispose();
          throw error;
        }
      }
      result.browser.dispose();
    }, "actual adopted " + title, 15000);
  }
  const sourceAction = async ({ browser, context }, expected, needle) => {
    try {
      const line = position(expected, needle, "").line;
      await browser.evaluate('document.querySelector("#detail .detail-header button").click()', context);
      await waitFor(() => {
        const editor = vscode.window.activeTextEditor;
        return editor?.document.uri.toString() === expected.uri.toString() && editor.selection.active.line === line;
      }, "graph source navigation to " + expected.fileName, 10000);
    } finally {
      browser.dispose();
    }
  };
  const ecs = await view("tua.showEcsExplorer", "ECS Explorer",
    { focusUri: main.uri.toString(), componentName: "Position" },
    facts => facts.source && facts.text.includes("Position") && facts.text.includes("system") && facts.text.includes("x"));
  await sourceAction(ecs, components, "local Position");
  await eventually(() => vscode.languages.getDiagnostics(main.uri),
    result => result.some(item => String(item.code?.value ?? item.code) === "TL5007"),
    "checked pool lifecycle warning");
  const pool = await view("tua.showObjectPoolExplorer", "Object Pool Explorer", { uri: main.uri.toString(), name: "bullets" },
    facts => facts.source && facts.text.includes("bullets") && facts.text.includes("acquire") &&
      facts.text.includes("active: boolean") && facts.insights === "1");
  // With an unreleased acquisition the default mode intentionally opens
  // Insights. Switch to the authored pool declaration before testing its
  // distinct Source action (the insight action navigates the acquisition).
  await pool.browser.evaluate(`document.querySelector('[data-mode="pools"]').click()`, pool.context);
  await waitFor(() => pool.browser.evaluate(
    'document.querySelector("#detail .detail-title")?.textContent === "bullets"', pool.context),
    "selected authored bullets declaration");
  await sourceAction(pool, main, "local bullets");
  await replace(main, originalMain + "bullets:release(bullet)\n");
  await eventually(() => vscode.languages.getDiagnostics(main.uri),
    result => !result.some(item => String(item.code?.value ?? item.code) === "TL5007"),
    "unsaved pool lifecycle cleanup");
  const changed = await view("tua.showObjectPoolExplorer", "Object Pool Explorer", { uri: main.uri.toString(), name: "bullets" },
    facts => facts.source && facts.text.includes("release") && facts.insights === "0");
  changed.browser.dispose();
  await replace(main, originalMain);
  assert.equal(fs.readFileSync(main.uri.fsPath, "utf8"), originalMain, "graph overlay modified disk");
  console.log("REAL_ADOPTED_GRAPH_PREVIEWS actual imported ECS/pool render, source navigation and unsaved lifecycle refresh");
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
  await verifyAdoptedGraphs(main, root);
  console.log("Installed VSIX native .tua/.luau completion, ECS context, definitions, overlay diagnostics and format passed");
}
module.exports = { run };
