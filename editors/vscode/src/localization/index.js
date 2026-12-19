"use strict";

const crypto = require("crypto");
const path = require("node:path");
const fs = require("node:fs/promises");
const vscode = require("vscode");
const { COMMANDS } = require("../constants");
const { openLocationMessage } = require("../shared/locations");
const { createRenderGate } = require("../shared/render-gate");
const { localizationHtml } = require("./template");
const { FORMATS, exportBytes, graphSvg, importChanges } = require("./production-exports");

const metadataFile = "dialogue-localization.json";
const inside = (root, candidate) => {
  const relative = path.relative(root, candidate);
  return relative !== ".." && !relative.startsWith(".." + path.sep) && !path.isAbsolute(relative);
};

async function readMetadata(root) {
  if (!root) return { associations: {}, reviewed: {} };
  const uri = vscode.Uri.joinPath(vscode.Uri.parse(root), metadataFile);
  const document = vscode.workspace.textDocuments.find(document => document.uri.toString() === uri.toString());
  let source;
  try { source = document?.getText() ?? Buffer.from(await vscode.workspace.fs.readFile(uri)).toString("utf8"); }
  catch (error) {
    if (error.code === "FileNotFound" || error.code === "ENOENT") return { uri, associations: {}, reviewed: {}, source: undefined };
    throw error;
  }
  const data = JSON.parse(source);
  if (data.schemaVersion !== 1 || !data.associations || typeof data.associations !== "object" || Array.isArray(data.associations)) throw new Error("Invalid dialogue-localization.json; inspect the project localization metadata file.");
  return { uri, source, data, associations: data.associations, reviewed: data.reviewed || {} };
}

async function applyProposals(root, files) {
  if (!root || !Array.isArray(files)) throw new Error("Invalid localization edit proposal.");
  const rootPath = vscode.Uri.parse(root).fsPath;
  const realRoot = await fs.realpath(rootPath);
  const edits = new vscode.WorkspaceEdit();
  const documents = [];
  for (const file of files) {
    const uri = vscode.Uri.parse(file.uri);
    if (uri.scheme !== "file" || !inside(rootPath, uri.fsPath)) throw new Error("Catalog edit is outside the selected project.");
    const realTarget = await fs.realpath(file.source === undefined ? path.dirname(uri.fsPath) : uri.fsPath);
    if (!inside(realRoot, realTarget)) throw new Error("Catalog edit resolves outside the selected project.");
    const document = file.source === undefined ? undefined : await vscode.workspace.openTextDocument(uri);
    documents.push({ uri, document, file });
  }
  for (const { uri, document, file } of documents) {
    if (!document) {
      edits.createFile(uri, { overwrite: false, ignoreIfExists: false });
      edits.insert(uri, new vscode.Position(0, 0), file.proposedText);
      continue;
    }
    if (document.getText() !== file.source) throw new Error("A catalog changed while preparing this edit. Refresh and review the translation.");
    edits.replace(document.uri, new vscode.Range(document.positionAt(0), document.positionAt(file.source.length)), file.proposedText);
  }
  if (!await vscode.workspace.applyEdit(edits)) throw new Error("Could not apply catalog edits.");
}

function registerLocalizationExplorer({ getClient }) {
  let panel;
  let timer;
  let search = "";
  let filter = "all";
  let localeFilter = "";
  let dialogueOnly = false;
  let offset = 0;
  let sourceUri;
  let latestPage;
  let raster;
  const gate = createRenderGate();
  const notify = (message, error = false) => panel?.webview.postMessage({ type: error ? "error" : "notice", message });
  const clientRequest = (method, params) => {
    const client = getClient();
    if (!client) throw new Error("Start the Tua language server first.");
    return client.sendRequest(method, params);
  };
  async function refresh() {
    if (!panel?.visible) return;
    const request = gate.begin();
    try {
      const params = { search, offset };
      if (sourceUri) params.uri = sourceUri;
      if (filter !== "all") params.filter = filter;
      if (localeFilter) params.locale = localeFilter;
      if (dialogueOnly) params.dialogueOnly = true;
      let page = await clientRequest("tua/localizationCatalog", params);
      if (!gate.isCurrent(request) || !panel?.visible) return;
      if (page.root) {
        try {
          const metadata = await readMetadata(page.root);
          if (Object.keys(metadata.reviewed).length) {
            if (!gate.isCurrent(request)) return;
            page = await clientRequest("tua/localizationCatalog", { ...params, reviewed: metadata.reviewed });
          }
          page.associations = metadata.associations;
        } catch (error) { page.associationError = String(error.message || error); }
      }
      if (!gate.isCurrent(request) || !panel?.visible) return;
      latestPage = page;
      panel.webview.postMessage({ type: "page", page });
    } catch (error) {
      if (gate.isCurrent(request) && panel?.visible) notify(String(error.message || error), true);
    }
  }
  function scheduleRefresh() {
    if (!panel?.visible) return;
    clearTimeout(timer);
    timer = setTimeout(refresh, 400);
  }
  async function applyChanges(changes, root) {
    if (!root || latestPage?.root !== root) throw new Error("The selected project changed. Refresh before editing.");
    const result = await clientRequest("tua/localizationEdit", { uri: root, changes });
    if (latestPage?.root !== root) throw new Error("The selected project changed.");
    const files = [...result.files];
    const authored = changes.filter(change => typeof change.expectedSource === "string");
    if (authored.length) {
      const store = await readMetadata(root);
      const reviewed = { ...store.reviewed };
      for (const change of authored) {
        const previous = Object.hasOwn(reviewed, change.key) ? reviewed[change.key] : {};
        Object.defineProperty(reviewed, change.key, { value: { ...previous, [change.locale]: change.expectedSource }, writable: true, configurable: true, enumerable: true });
      }
      const proposedText = JSON.stringify({ ...store.data, schemaVersion: 1, associations: store.associations, reviewed }, null, 2) + "\n";
      files.push({ uri: store.uri.toString(), source: store.source, proposedText });
    }
    if (latestPage?.root !== root) throw new Error("The selected project changed.");
    await applyProposals(root, files);
    notify(`${changes.length} translation change${changes.length === 1 ? "" : "s"} applied to editor buffers. Save the catalogs and review metadata to keep them.`);
    scheduleRefresh();
  }
  async function associate(message) {
    const page = latestPage;
    if (!page?.root || page.root !== message.root) throw new Error("The selected project changed. Refresh before editing.");
    const row = page?.rows.find(row => row.key === message.id);
    const cue = row?.dialogue?.voice?.cue;
    if (!cue || !page.locales.includes(message.locale)) throw new Error("Select a dialogue line with a voice cue and configured locale.");
    const root = vscode.Uri.parse(page.root);
    let asset;
    if (!message.remove) {
      const selected = await vscode.window.showOpenDialog({ defaultUri: root, canSelectMany: false, filters: { Audio: ["wav", "ogg", "mp3", "flac", "m4a", "opus"] }, openLabel: "Associate voice asset" });
      if (!selected?.length) return;
      const file = selected[0];
      if (file.scheme !== "file" || !inside(await fs.realpath(root.fsPath), await fs.realpath(file.fsPath))) throw new Error("Choose an audio asset inside the project.");
      asset = { cue, path: path.relative(root.fsPath, file.fsPath).replaceAll("\\", "/") };
    }
    if (latestPage?.root !== page.root) throw new Error("The selected project changed.");
    const store = await readMetadata(page.root);
    const existing = { ...(Object.hasOwn(store.associations, row.key) ? store.associations[row.key] : {}) };
    if (message.remove) delete existing[message.locale];
    else existing[message.locale] = asset;
    const associations = { ...store.associations, [row.key]: existing };
    if (!Object.keys(existing).length) delete associations[row.key];
    const proposed = JSON.stringify({ ...store.data, schemaVersion: 1, associations, reviewed: store.reviewed }, null, 2) + "\n";
    await applyProposals(page.root, [{ uri: store.uri.toString(), source: store.source, proposedText: proposed }]);
    notify("Voice association applied. Save dialogue-localization.json to keep it.");
    await refresh();
  }
  async function rasterize(svg) {
    if (!panel || raster) throw new Error("Open the Localization Explorer to render a PNG export.");
    const id = crypto.randomUUID();
    return new Promise((resolve, reject) => {
      const timeout = setTimeout(() => { raster = undefined; reject(new Error("Graph image rendering timed out.")); }, 20000);
      raster = { id, resolve, reject, timeout };
      panel.webview.postMessage({ type: "rasterize", id, svg: Buffer.from(svg).toString("base64") });
    });
  }
  async function exportDialogue() {
    const format = await vscode.window.showQuickPick(FORMATS, { placeHolder: "Choose a dialogue production export" });
    if (!format) return;
    const page = latestPage || await clientRequest("tua/localizationCatalog", sourceUri ? { uri: sourceUri } : {});
    if (!page.root) throw new Error("Select a project before exporting.");
    const scopes = [{ label: "Entire project" }, ...(sourceUri?.endsWith(".tdialogue") ? [{ label: "Current dialogue file", file: sourceUri }] : []), { label: "Choose dialogue file…", choose: true }];
    const scope = await vscode.window.showQuickPick(scopes, { placeHolder: "Export scope" });
    if (!scope) return;
    if (scope.choose) {
      const files = await vscode.window.showOpenDialog({ defaultUri: vscode.Uri.parse(page.root), canSelectMany: false, filters: { Dialogue: ["tdialogue"] }, openLabel: "Export dialogue file" });
      if (!files?.length) return;
      scope.file = files[0].toString();
    }
    const graph = ["dot", "mermaid", "svg", "png"].includes(format.format);
    const choices = [{ label: "Authored source", source: true }, ...(graph ? [] : [{ label: "All configured locales" }]), ...page.locales.map(locale => ({ label: locale, locale }))];
    const language = page.locales.length ? await vscode.window.showQuickPick(format.format === "json" ? choices.filter(choice => !choice.source) : choices, { placeHolder: "Export locale" }) : { source: true };
    if (!language) return;
    if (format.format === "json" && !page.locales.length) throw new Error("Configure localization catalogs before exporting interchange data.");
    const params = { uri: page.root };
    if (scope.file) params.fileUri = scope.file;
    if (language.locale) params.locale = language.locale;
    const result = await clientRequest("tua/dialogueProduction", params);
    if (language.source) result.production.locales = [];
    const associations = graph ? {} : (await readMetadata(page.root)).associations;
    const bytes = format.format === "png" ? await rasterize(graphSvg(result.production)) : await exportBytes(format.format, result.production, associations);
    const target = await vscode.window.showSaveDialog({ defaultUri: vscode.Uri.joinPath(vscode.Uri.parse(page.root), `dialogue.${format.extension}`), filters: { [format.label]: [format.extension] }, saveLabel: "Export" });
    if (!target) return;
    await vscode.workspace.fs.writeFile(target, bytes);
    notify(`Exported ${format.label}.`);
    void vscode.window.showInformationMessage(`Dialogue export saved to ${target.fsPath}`);
  }
  async function importDialogue(root) {
    if (!root || latestPage?.root !== root) throw new Error("The selected project changed. Refresh before importing.");
    const files = await vscode.window.showOpenDialog({ canSelectMany: false, filters: { "Tua localization interchange": ["json"] }, openLabel: "Import translations" });
    if (!files?.length) return;
    const data = Buffer.from(await vscode.workspace.fs.readFile(files[0]));
    const changes = importChanges(data.toString("utf8"));
    if (!changes.length) { notify("The interchange contains no translation changes."); return; }
    await applyChanges(changes, root);
  }
  const exportCommand = vscode.commands.registerCommand(COMMANDS.exportDialogue, async uri => {
    try {
      await vscode.commands.executeCommand(COMMANDS.showLocalizationExplorer, uri);
      await exportDialogue();
    } catch (error) {
      notify(String(error.message || error), true);
    }
  });
  const show = vscode.commands.registerCommand(COMMANDS.showLocalizationExplorer, async projectUri => {
    const active = vscode.window.activeTextEditor?.document;
    sourceUri = projectUri?.scheme === "file" ? projectUri.toString() : active && /\.(?:tua|luau|lua|tdialogue)$/i.test(active.uri.path) ? active.uri.toString() : undefined;
    latestPage = undefined;
    if (!panel) {
      panel = vscode.window.createWebviewPanel("tuaLocalization", "Tua Localization", vscode.ViewColumn.Beside, { enableScripts: true, retainContextWhenHidden: true });
      panel.webview.html = localizationHtml(panel.webview, crypto.randomBytes(16).toString("base64"));
      panel.webview.onDidReceiveMessage(async message => {
        try {
          if (message?.type === "ready" || message?.type === "refresh") return refresh();
          if (message?.type === "search") { search = String(message.value || "").slice(0, 100); offset = 0; return refresh(); }
          if (message?.type === "filter") { filter = message.filter; localeFilter = message.locale || ""; dialogueOnly = !!message.dialogueOnly; offset = 0; return refresh(); }
          if (message?.type === "page") { offset = Math.max(0, Number(message.offset) || 0); return refresh(); }
          if (message?.type === "save") {
            const origin = panel;
            const result = { root: message.root, operation: message.operation, key: message.change.key, locale: message.change.locale };
            try {
              await applyChanges([message.change], message.root);
              if (panel === origin) origin.webview.postMessage({ type: "saved", ...result });
            } catch (error) {
              if (panel === origin) origin.webview.postMessage({ type: "saveFailed", ...result });
              throw error;
            }
            return;
          }
          if (message?.type === "associate") return await associate(message);
          if (message?.type === "export") return await exportDialogue();
          if (message?.type === "import") return await importDialogue(message.root);
          if (message?.type === "rasterized" && raster?.id === message.id) {
            const pending = raster; raster = undefined; clearTimeout(pending.timeout);
            if (message.error || typeof message.data !== "string" || message.data.length > 32 * 1024 * 1024) pending.reject(new Error(message.error || "Invalid graph image"));
            else {
            const bytes = Buffer.from(message.data, "base64");
            if (bytes.subarray(0, 8).toString("hex") !== "89504e470d0a1a0a") pending.reject(new Error("Invalid PNG image"));
            else pending.resolve(bytes);
          }
            return;
          }
          if (message?.command === "openLocation") return openLocationMessage(message, { besidePanel: panel });
        } catch (error) { notify(String(error.message || error), true); }
      });
      panel.onDidChangeViewState?.(() => { if (panel?.visible) refresh(); });
      panel.onDidDispose?.(() => {
        gate.invalidate(); clearTimeout(timer); latestPage = undefined; panel = undefined;
        if (raster) { clearTimeout(raster.timeout); raster.reject(new Error("Localization view closed.")); raster = undefined; }
      });
    } else { panel.reveal(vscode.ViewColumn.Beside, false); }
    await refresh();
  });
  const changed = vscode.workspace.onDidChangeTextDocument(event => {
    if (/\.(lua|tua|luau|tdialogue|toml)$|dialogue-localization\.json$/i.test(event.document.uri.path)) scheduleRefresh();
  });
  const saved = vscode.workspace.onDidSaveTextDocument(document => {
    if (/\.(lua|tua|luau|tdialogue|toml)$|dialogue-localization\.json$/i.test(document.uri.path)) scheduleRefresh();
  });
  return vscode.Disposable.from(show, exportCommand, changed, saved, { dispose() { gate.invalidate(); clearTimeout(timer); panel?.dispose(); } });
}

module.exports = { registerLocalizationExplorer };
