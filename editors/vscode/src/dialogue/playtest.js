"use strict";

const vscode = require("vscode");
const { COMMANDS } = require("../constants");
const { displayUriPath, openLocationMessage } = require("../shared/locations");
const { playtestHtml } = require("./playtest-presentation");
const { projectLayoutForUri } = require("../editor/project-layout");
const { fontResources, addFontRoots } = require("./fonts");

function registerDialoguePlaytest(getClient) {
  const sessions = new Set();

  function invalidate(session, message = "Project source changed. Restart to play the updated dialogue.") {
    clearTimeout(session.refreshTimer);
    session.stale = true;
    session.serial++;
    session.token?.cancel();
    session.token?.dispose();
    session.token = undefined;
    void session.panel.webview.postMessage({ command:"stale", message });
  }
  function changed(uri) {
    const folder = vscode.workspace.getWorkspaceFolder(uri)?.uri.toString();
    for (const session of sessions) {
      if (folder && folder === session.workspace && session.input && !session.stale) {
        clearTimeout(session.refreshTimer);
        session.refreshTimer = setTimeout(() => checkInputs(session), 250);
      }
    }
  }
  async function checkInputs(session) {
    const client = getClient();
    const revision = session.revision;
    const serial = session.serial;
    if (!client || !sessions.has(session) || session.stale || revision === undefined) return;
    try {
      const document = await vscode.workspace.openTextDocument(session.uri);
      await client.sendRequest("tua/dialoguePlaytest", {
        textDocument: { uri: session.uri.toString() },
        documentVersion: document.version,
        analysisRevision: revision,
        describe: true,
      });
    } catch (error) {
      if (sessions.has(session) && client === getClient() && session.revision === revision && session.serial === serial && !session.stale) {
        invalidate(session, "Project source changed. Restart to play the updated dialogue.");
      }
    }
  }
  async function request(session, params) {
    const client = getClient();
    if (!client) throw new Error("Start the Tua language server first.");
    const document = await vscode.workspace.openTextDocument(session.uri);
    const current = ++session.serial;
    session.token?.cancel();
    session.token?.dispose();
    const token = new vscode.CancellationTokenSource();
    session.token = token;
    try {
      const response = await client.sendRequest("tua/dialoguePlaytest", {
        textDocument:{uri:session.uri.toString()}, documentVersion:document.version, ...params,
      },token.token);
      if (!sessions.has(session) || session.serial !== current || client !== getClient()) return undefined;
      if (response?.documentVersion !== document.version) throw new Error("Dialogue changed; restart the playtest.");
      return response;
    } catch (error) {
      if (session.serial !== current || !sessions.has(session)) return undefined;
      throw error;
    } finally {
      if (session.token === token) { session.token = undefined; token.dispose(); }
    }
  }

  async function describe(session) {
    clearTimeout(session.refreshTimer);
    session.stale = false;
    session.input = undefined; session.result = undefined; session.revision = undefined;
    const result = await request(session,{describe:true});
    if (!result || !sessions.has(session)) return;
    const paths = result.description.fonts || [];
    const layout = paths.length ? await projectLayoutForUri(session.uri, getClient) : undefined;
    const fonts = await fontResources(session.panel.webview, layout?.sourceDirectory, paths);
    if (!sessions.has(session) || session.stale) return;
    if (JSON.stringify(fonts) !== JSON.stringify(session.fonts)) {
      session.fonts = fonts;
      addFontRoots(session.panel.webview, fonts);
      session.panel.webview.html = playtestHtml(session.panel.webview, displayUriPath(session.uri.toString()), fonts);
      return;
    }
    const initial = session.initial;
    session.initial = undefined;
    if (initial && !result.description.entries.includes(initial.entry)) {
      await session.panel.webview.postMessage({ command: "description", description: result.description });
      await session.panel.webview.postMessage({ command: "error", message: "The selected section is no longer a playable entry. Choose another entry in Setup." });
      return;
    }
    await session.panel.webview.postMessage({command:"description",description:result.description, initial});
    if (initial) {
      await run(session, { entry: initial.entry, locale: initial.locale || result.description.defaultLocale, mock: initial.mock ?? result.description.defaultMock, steps: [] }, result.analysisRevision);
    }
  }

  async function run(session, input, revision) {
    const params = { input };
    if (revision !== undefined) params.analysisRevision = revision;
    const result = await request(session,params);
    if (!result) return;
    session.input = input;
    session.revision = result.analysisRevision;
    session.result = result;
    session.stale = false;
    await session.panel.webview.postMessage({command:"state",state:{...result,stepCount:input.steps.length}});
  }

  async function receive(session, message) {
    if (!sessions.has(session)) return;
    if (message.command === "ready" || message.command === "reload") return describe(session);
    if (message.command === "source" || message.command === "transcriptSource") {
      if (session.stale) return;
      const location = message.command === "source" ? session.result?.activeSource : session.result?.transcriptSources?.[message.id];
      if (location) await openLocationMessage({command:"openLocation",uri:location.uri,range:location.range},{besidePanel:session.panel});
      return;
    }
    if (message.command === "start") {
      if (typeof message.mock !== "string" || message.mock.length > 65536) throw new Error("Mock input is limited to 64 KiB.");
      session.stale = false;
      return run(session,{entry:message.entry||null,locale:message.locale||null,mock:message.mock,steps:[]});
    }
    if (message.command === "step") {
      if (session.stale || !session.input) throw new Error("Start a current playtest session first.");
      if (session.input.steps.length >= session.result.description.stepLimit) throw new Error("Playtest step limit reached; restart the session.");
      return run(session,{...session.input,steps:[...session.input.steps,message.step]},session.revision);
    }
  }

  const command = vscode.commands.registerCommand(COMMANDS.playtestDialogue,async (uri, options) => {
    if (!uri?.scheme) uri = vscode.window.activeTextEditor?.document.uri;
    if (!uri || !/\.tdialogue$/i.test(uri.fsPath)) {
      void vscode.window.showWarningMessage("Open a .tdialogue file to start a playtest.");
      return;
    }
    const column = Number.isInteger(options?.viewColumn) ? options.viewColumn : vscode.ViewColumn.Beside;
    const panel = vscode.window.createWebviewPanel("tuaDialoguePlaytest","Tua Dialogue Playtest",column,{
      enableScripts:true,retainContextWhenHidden:true,
    });
    const initial = typeof options?.entry === "string" ? { entry: options.entry,
      locale: typeof options.locale === "string" ? options.locale : undefined,
      mock: typeof options.mock === "string" ? options.mock : undefined } : undefined;
    const session = {panel,uri,workspace:vscode.workspace.getWorkspaceFolder(uri)?.uri.toString(),serial:0,stale:false,fonts:[],initial};
    sessions.add(session);
    panel.webview.onDidReceiveMessage(async message => {
      try { await receive(session,message); }
      catch (error) {
        const detail = String(error.message || error);
        if (/restart the playtest|project source changed/i.test(detail)) invalidate(session,detail);
        else if (sessions.has(session)) await panel.webview.postMessage({command:"error",message:detail});
      }
    });
    panel.onDidDispose(()=>{
      sessions.delete(session);
      clearTimeout(session.refreshTimer);
      session.serial++;
      session.token?.cancel();
      session.token?.dispose();
    });
    panel.webview.html=playtestHtml(panel.webview,displayUriPath(uri.toString()));
  });
  const watcher = vscode.workspace.createFileSystemWatcher("**/*.{tdialogue,tua,luau,lua,toml}");
  const change = vscode.workspace.onDidChangeTextDocument(event=>{
    if (["tdialogue","tua","luau","tua-luau","lua","toml"].includes(event.document.languageId)) changed(event.document.uri);
  });
  return vscode.Disposable.from(command,watcher,change,watcher.onDidChange(changed),watcher.onDidCreate(changed),watcher.onDidDelete(changed),{
    dispose(){for(const session of sessions)session.panel.dispose()},
  });
}

module.exports = { registerDialoguePlaytest };
