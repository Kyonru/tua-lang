"use strict";

const path = require("node:path");
const vscode = require("vscode");
const templates = require("../../snippets/dialogue-contracts.json");
const { COMMANDS } = require("../constants");
const { openLocationMessage } = require("../shared/locations");
const { createRenderGate } = require("../shared/render-gate");
const { createVisiblePreviewRefresh } = require("../shared/visible-preview-refresh");
const { previewGraphAssets, previewGraphRoot } = require("../shared/preview-graph/assets");
const { webviewDocument, escapeHtml } = require("../shared/webview");
const { isPathInside } = require("../editor/project-layout");
const { confined, writeNew } = require("./setup");
const { projectGraphHtml } = require("./project-presentation");

function registerDialogueProject({ getClient, extensionUri }) {
  let panel, anchor, model;
  let contracts = new Map();
  let pendingRevision, retryTimer, retries = 0;
  let lastChange = 0;
  const gate = createRenderGate();

  async function activeProject(uri) {
    if (uri?.scheme === "file" && vscode.workspace.getWorkspaceFolder(uri)) return uri;
    const active = vscode.window.activeTextEditor?.document.uri;
    if (active && vscode.workspace.getWorkspaceFolder(active)) return active;
    const folders = vscode.workspace.workspaceFolders || [];
    const folder = folders.length === 1 ? folders[0] : await vscode.window.showWorkspaceFolderPick();
    return folder && vscode.Uri.joinPath(folder.uri, "tua.toml");
  }
  async function request(uri, extra = {}) {
    const client = getClient();
    if (!client) throw new Error("Start the Tua language server first.");
    return client.sendRequest("tua/dialogueProject", { textDocument: { uri: uri.toString() }, ...extra });
  }
  async function render() {
    if (!panel || !anchor) return;
    const current = panel, revision = gate.begin();
    const source = anchor;
    try {
      const response = await request(source);
      if (!gate.isCurrent(revision) || current !== panel) return;
      if (model?.root === response.root && model.analysisRevision === response.analysisRevision) {
        if (pendingRevision === response.analysisRevision && retries < 5) {
          clearTimeout(retryTimer);
          retryTimer = setTimeout(() => { retryTimer = undefined; refresh.schedule(); }, Math.min(150 * 2 ** retries++,1200));
        }
        return;
      }
      if (pendingRevision !== undefined && response.analysisRevision !== pendingRevision) {
        pendingRevision = undefined; clearTimeout(retryTimer);
      }
      model = response;
      contracts = new Map();
      panel.webview.html = projectGraphHtml(panel.webview, model, previewGraphAssets(panel.webview, extensionUri));
    } catch (error) {
      if (!gate.isCurrent(revision) || current !== panel) return;
      panel.webview.html = webviewDocument(panel.webview, {
        title:"Dialogue Project",
        body:`<p>${escapeHtml(error.message || error)}</p><button id="reload">Reload</button>`,
        script:'document.getElementById("reload").onclick=()=>vscode.postMessage({command:"reload"});',
      });
    }
  }
  const refresh = createVisiblePreviewRefresh(() => panel, render, 250);
  function changed() {
    lastChange = Date.now();
    pendingRevision = model?.analysisRevision;
    retries = 0;
    clearTimeout(retryTimer);
    refresh.schedule();
  }

  async function createContract(project, templateName) {
    if (!project?.sourceRoot) throw new Error("Open a configured Tua project first.");
    const choices = Object.entries(templates).map(([label, template]) => ({ label, description: template.description, template }));
    const choice = templateName ? choices.find(item => item.label === templateName) :
      await vscode.window.showQuickPick(choices, { title: "Create a dialogue contract" });
    if (!choice) return;
    const root = vscode.Uri.parse(project.sourceRoot).fsPath;
    const name = choice.template.prefix.replace("dialogue-", "") + ".tua";
    const destination = await vscode.window.showSaveDialog({
      title: choice.label, defaultUri: vscode.Uri.file(path.join(root, name)),
      filters: { Tua: ["tua", "luau"] },
    });
    if (!destination) return;
    if (destination.scheme !== "file" || !/\.(tua|luau)$/.test(destination.fsPath) || !isPathInside(root, destination.fsPath)) {
      throw new Error("Choose a .tua or .luau file inside the project source directory.");
    }
    await confined(vscode.Uri.parse(project.root).fsPath, destination.fsPath);
    await writeNew(destination.fsPath, choice.template.body.join("\n") + "\n");
    await vscode.window.showTextDocument(destination);
    refresh.schedule();
    return destination;
  }
  async function handle(message) {
    if (message.command === "reload") { model = undefined; return render(); }
    if (message.command === "create") return createContract(model);
    const file = model?.documents.find(file => file.uri === message.uri);
    if (!file) return;
    if (message.command === "open") {
      const range = [...file.sections, ...file.routes].find(item => JSON.stringify(item.range) === JSON.stringify(message.range))?.range;
      return openLocationMessage({ command: "openLocation", uri: file.uri, range }, { besidePanel: panel });
    }
    if (message.command === "contracts") {
      const current = panel, prior = model;
      try {
        const result = await request(anchor, { inspectUri: file.uri });
        if (panel !== current || model !== prior) return;
        contracts.set(file.uri, result.imports || {});
        await panel.webview.postMessage({ command: "contracts", uri: file.uri, data: result });
      } catch (error) {
        if (panel === current && model === prior) await panel.webview.postMessage({ command: "contracts", uri: file.uri, error: String(error.message || error) });
      }
    }
    if (message.command === "openContract") {
      const uri = contracts.get(file.uri)?.[message.alias];
      if (uri) await openLocationMessage({ command: "openLocation", uri }, { besidePanel: panel });
    }
  }
  const show = vscode.commands.registerCommand(COMMANDS.showDialogueProject, async uri => {
    anchor = await activeProject(uri);
    if (!anchor) return;
    if (!panel) {
      panel = vscode.window.createWebviewPanel("tuaDialogueProject","Tua Dialogue Project",vscode.ViewColumn.Beside,{
        enableScripts:true,retainContextWhenHidden:true,localResourceRoots:[previewGraphRoot(extensionUri)],
      });
      panel.webview.onDidReceiveMessage(message => handle(message).catch(error => vscode.window.showErrorMessage(String(error.message || error))));
      panel.onDidChangeViewState(() => refresh.onVisible());
      panel.onDidDispose(() => { gate.invalidate(); refresh.cancel(); clearTimeout(retryTimer); panel=undefined;model=undefined;contracts.clear(); });
      panel.webview.html = webviewDocument(panel.webview,{title:"Dialogue Project",body:"<p>Reading dialogue project…</p>"});
    } else panel.reveal(panel.viewColumn,false);
    await render();
    if (model && Date.now() - lastChange < 1500) {
      pendingRevision = model.analysisRevision;
      refresh.schedule();
    }
  });
  const create = vscode.commands.registerCommand(COMMANDS.createDialogueContract, async (uri, templateName) => {
    try {
      const source = await activeProject(uri);
      if (source) return await createContract(await request(source), templateName);
    } catch (error) { await vscode.window.showErrorMessage(String(error.message || error)); }
  });
  const watcher = vscode.workspace.createFileSystemWatcher("**/*.{tdialogue,tua,luau,lua,toml}");
  const subscriptions = [
    show,create,watcher,watcher.onDidCreate(changed),watcher.onDidChange(changed),watcher.onDidDelete(changed),
    vscode.workspace.onDidChangeTextDocument(event => {
      if (["tdialogue","tua","luau","lua","toml"].includes(event.document.languageId)) changed();
    }),
    vscode.workspace.onDidCloseTextDocument(event => { if (["tdialogue","tua","luau","lua","toml"].includes(event.languageId)) changed(); }),
  ];
  return {
    refresh() { model = undefined; changed(); },
    dispose() { refresh.cancel(); clearTimeout(retryTimer); gate.invalidate(); subscriptions.forEach(item=>item.dispose()); panel?.dispose(); },
  };
}

module.exports = { registerDialogueProject };
