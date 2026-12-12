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
  const events = await vscode.workspace.openTextDocument(path.join(root, "src/events.luau"));
  const originalMain = main.getText();
  async function view(command, title, target, validate, selector = "#detail .detail-header button", document = main) {
    await vscode.window.showTextDocument(document, { preview: false });
    await vscode.commands.executeCommand(command, target);
    return await renderedView(title, validate, selector);
  }
  async function renderedView(title, validate, selector) {
    return await waitFor(async () => {
      const result = await previewContext(port, title);
      try {
        const facts = await result.browser.evaluate(`({
          text: document.body.textContent,
          insights: document.getElementById("insight-count")?.textContent,
          payload: document.querySelector(".inspector-head code")?.textContent,
          source: !!document.querySelector(${JSON.stringify(selector)})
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
  const sourceAction = async ({ browser, context }, expected, needle, selector = "#detail .detail-header button") => {
    try {
      const line = position(expected, needle, "").line;
      await browser.evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`, context);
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

  const signalEmitter = ".call-row.role-emit";
  const showSignal = type => view("tua.showSignalGraph", "Signal Graph", { eventName: "enemy.hit" },
    facts => facts.source && facts.payload?.includes(": " + type) && facts.text.includes("events.luau"), signalEmitter);
  const signal = await showSignal("number");
  await sourceAction(signal, events, "Events:emit", signalEmitter);
  const originalEvents = events.getText();
  await replace(events, originalEvents.replace(", 3)", ", true)"));
  await eventually(() => vscode.languages.getDiagnostics(main.uri),
    result => result.some(item => String(item.code?.value ?? item.code) === "TL1100" &&
      item.message.includes("boolean") && item.message.includes("number")),
    "unannotated Signal callback observes the unsaved emitter type");
  const changedSignal = await showSignal("boolean");
  changedSignal.browser.dispose();
  await replace(events, originalEvents);
  const restoredSignal = await showSignal("number");
  restoredSignal.browser.dispose();
  assert.equal(fs.readFileSync(events.uri.fsPath, "utf8"), originalEvents, "Signal overlay modified disk");

  const moduleGraph = await view("tua.showModuleGraph", "Module Graph", undefined,
    facts => facts.source && facts.text.includes("events.luau"), ".module-node.selected");
  await moduleGraph.browser.evaluate(`Array.from(document.querySelectorAll(".tab"))
    .find(tab => tab.textContent === "Dependencies").click()`, moduleGraph.context);
  const eventImport = await moduleGraph.browser.evaluate(`(() => {
    const rows = Array.from(document.querySelectorAll(".dependency-row"));
    const index = rows.findIndex(row => row.querySelector(".row-title")?.textContent.endsWith("events.luau") &&
      row.classList.contains("resolved"));
    return index < 0 ? null : index + 1;
  })()`, moduleGraph.context);
  assert(eventImport, "Module Graph shows the resolved .tua to .luau import");
  await sourceAction(moduleGraph, main, 'require("./events")', `.rows .dependency-row:nth-child(${eventImport})`);

  const machine = await vscode.workspace.openTextDocument(path.join(root, "src/state_machine.tua"));
  const statePreview = "Tua State Machine Preview";
  const machineSource = 'button[title="Open state-machine declaration"]';
  const state = await view("tua.previewStateMachine", statePreview, undefined,
    facts => facts.source && facts.text.includes("green is initial") && facts.text.includes("warn"), machineSource, machine);
  state.browser.dispose();
  const originalMachine = machine.getText();
  await replace(machine, originalMachine.replace('name = "warn"', 'name = "caution"')
    .replace('"panic" | "warn"', '"panic" | "caution"').replace(":warn(", ":caution("));
  const updatedState = await renderedView(statePreview,
    facts => facts.source && facts.text.includes("caution") && !facts.text.includes("warn"), machineSource);
  await sourceAction(updatedState, machine, "local trafficLight", machineSource);
  await replace(machine, originalMachine);
  assert.equal(fs.readFileSync(machine.uri.fsPath, "utf8"), originalMachine, "state machine overlay modified disk");

  const behavior = await vscode.workspace.openTextDocument(path.join(root, "src/behavior_tree.luau"));
  const behaviorPreview = "Behavior Tree Preview";
  const waitNode = 'button.node[aria-label^="Open Wait "]';
  const tree = await view("tua.previewBehaviorTree", behaviorPreview, undefined,
    facts => facts.source && facts.text.includes("Condition") && facts.text.includes("Action"), waitNode, behavior);
  tree.browser.dispose();
  const originalBehavior = behavior.getText();
  await replace(behavior, originalBehavior.replace("BehaviorTree.wait(0.25)", "BehaviorTree.invert(BehaviorTree.wait(0.25))"));
  const invertNode = 'button.node[aria-label^="Open Invert "]';
  const changedTree = await renderedView(behaviorPreview,
    facts => facts.source && facts.text.includes("Wait"), invertNode);
  await sourceAction(changedTree, behavior, "BehaviorTree.invert", invertNode);
  await replace(behavior, originalBehavior);
  assert.equal(fs.readFileSync(behavior.uri.fsPath, "utf8"), originalBehavior, "behavior tree overlay modified disk");
  console.log("REAL_ADOPTED_GRAPH_PREVIEWS ECS, pool, Signal and module facts, source actions and unsaved refresh passed");
  console.log("REAL_ADOPTED_GAME_PREVIEWS State Machine and Behavior Tree source actions and unsaved refresh passed");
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
