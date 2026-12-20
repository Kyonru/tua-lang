"use strict";

const vscode = require("vscode");
const { draftDetails, extractedDetails, mappedDetails, connectedDetails } = require("./draft-details");
const { attachDiagnostics, rawErrors } = require("./diagnostics");
const { updateDetails } = require("./node-details");
const { assignKeys, migrateKeys } = require("./layout-keys");
const path = require("node:path");
const { randomBytes } = require("node:crypto");
const { emptyLayout, layoutLocation, readLayout, writeLayout } = require("./layout");
const { cleanTestSets } = require("./preview-layout");
const { encodePng } = require("./png");

const { toolbar, palette, inspector, modes, toast } = require("./toolbar");
const { parameterMessage, textureChoices, textureUri } = require("./parameters");
const { remove } = require("./removal");
const { encode, paste } = require("./fragments");
const { Drafts } = require("./drafts");
const VIEW = "tua.shaderGraph";
const isShader = uri => uri?.scheme === "file" && /\.glsl$/i.test(uri.path);
const vscodeRange = range => new vscode.Range(
  range.start.line, range.start.character, range.end.line, range.end.character,
);

function registerShaderGraph(context, { getClient }) {
  const documents = new Map();
  const watcher = vscode.workspace.createFileSystemWatcher("**/shader-graphs/**/*.tuashader");
  const provider = {
    resolveCustomTextEditor(document, panel) {
      const uri = document.uri.toString();
      let controller = documents.get(uri);
      if (!controller) {
        controller = new ShaderGraphDocument(document, getClient, context.workspaceState);
        documents.set(uri, controller);
      }
      controller.attach(panel, context.extensionUri, () => {
        if (controller.panels.size || (controller.drafts.items.size && !document.isClosed)) return;
        controller.dispose();
        documents.delete(uri);
      });
    },
  };
  const reloadLayout = changed => {
    for (const graph of documents.values()) {
      if (graph.location?.file === changed.fsPath) void graph.reloadLayout();
    }
  };
  const registration = vscode.Disposable.from(
    watcher,
    watcher.onDidCreate(reloadLayout),
    watcher.onDidChange(reloadLayout),
    watcher.onDidDelete(reloadLayout),
    vscode.workspace.onDidCloseTextDocument(document => {
      const uri = document.uri.toString();
      const graph = documents.get(uri);
      if (graph?.document === document) {
        graph.dispose();
        documents.delete(uri);
      }
    }),
    vscode.window.registerCustomEditorProvider(VIEW, provider, {
      supportsMultipleEditorsPerDocument: true,
      webviewOptions: { retainContextWhenHidden: true },
    }),
    vscode.workspace.onDidChangeTextDocument(({ document, contentChanges }) => {
      if (contentChanges.length) documents.get(document.uri.toString())?.changed(contentChanges);
    }),
    vscode.languages.onDidChangeDiagnostics(({ uris }) => {
      for (const uri of uris) documents.get(uri.toString())?.schedule(0);
    }),
    vscode.commands.registerCommand("tua.openShaderGraph", async () => {
      const editor = vscode.window.activeTextEditor;
      if (!editor) return;
      try {
        const { document, selection } = editor;
        let uri = document.uri;
        if (!isShader(uri)) {
          if (!/\.(tua|luau)$/i.test(uri.path)) return;
          const references = await vscode.commands.executeCommand(
            "vscode.executeDefinitionProvider", uri, selection.active,
          );
          const links = (references || []).map(link => link.targetUri || link.uri).filter(isShader);
          const targets = new Map(links.map(target => [target.toString(), target]));
          if (targets.size !== 1) {
            void vscode.window.showInformationMessage("Place the cursor on a statically resolved GLSL shader path.");
            return;
          }
          [uri] = targets.values();
        }
        // Open Source can put the text editor to the right of the graph.
        // In that case Beside would create another graph on every round trip.
        const controller = documents.get(uri.toString());
        const visible = controller && [...controller.panels.keys()].find(panel => panel.visible);
        if (visible) visible.reveal(visible.viewColumn);
        else await vscode.commands.executeCommand("vscode.openWith", uri, VIEW, vscode.ViewColumn.Beside);
        if (isShader(document.uri)) {
          documents.get(uri.toString())?.reveal(document.offsetAt(selection.start));
        }
      } catch (error) {
        void vscode.window.showErrorMessage("Shader Graph: " + error.message);
      }
    }),
  );
  return { dispose: () => registration.dispose(), refresh: () => {
    for (const graph of documents.values()) graph.schedule(0);
  } };
}

class ShaderGraphDocument {
  constructor(document, getClient, workspaceState) {
    this.document = document;
    this.getClient = getClient;
    this.workspaceState = workspaceState;
    this.panels = new Map();
    this.drafts = new Drafts();
    this.viewKey = "shaderGraph.flowView." + document.uri.toString();
    this.layout = emptyLayout();
    this.layoutAliases = new Map();
    this.busy = false;
    this.applying = false;
    this.needsRefresh = false;
    this.write = Promise.resolve();
    this.layoutReady = this.initializeLayout();
  }

  async initializeLayout() {
    try {
      this.location = await layoutLocation(this.document.uri, this.getClient);
      await this.reloadLayout(true);
    } catch {
      // Loose files and unavailable servers still get automatic layout.
    }
  }

  async reloadLayout(initial = false) {
    await this.write.catch(() => {});
    const layout = await readLayout(this.location);
    // Publish the initial layout capability even when there is no file.
    // Ignore the watcher echo of our own writes during a second drag.
    if (!initial && JSON.stringify(layout) === JSON.stringify(this.layout)) return;
    this.layout = layout;
    this.publish();
  }

  attach(panel, extensionUri, onDetach) {
    this.panels.set(panel, { ready: false });
    const assets = vscode.Uri.joinPath(extensionUri, "dist", "shader-graph");
    const csp = panel.webview.cspSource;
    const nonce = randomBytes(18).toString("base64");
    panel.webview.options = { enableScripts: true, localResourceRoots: [assets] };
    const asset = name => panel.webview.asWebviewUri(vscode.Uri.joinPath(assets, name));
    panel.webview.html = '<!doctype html><html lang="en"><head><meta charset="UTF-8">'
      + '<meta name="viewport" content="width=device-width, initial-scale=1.0">'
      + '<meta http-equiv="Content-Security-Policy" content="default-src \'none\'; style-src '
      + csp + '; script-src \'nonce-' + nonce + '\'">'
      + '<title>Shader Graph</title><link rel="stylesheet" href="' + asset("graph.css") + '"></head>'
      + '<body>' + toolbar
      + '<main><div id="viewport" aria-label="Shader nodes"><div id="graph"></div>'
      + '<div id="view-actions"><button hidden id="exit-isolation" title="Restore selection and camera (Escape)"><strong>Show all</strong> <span role="status"></span></button>'
      + '<button hidden id="restore-view" title="Restore view (Shift+F)" aria-keyshortcuts="Shift+F">Restore view</button>'
      + '<button hidden id="focus-selection" title="Center the selected node at 100% zoom">Focus selection</button></div>'
      + modes + palette + toast + '</div>'
      + '<dialog id="clear-confirm"><form method="dialog"><h2>Clear the shader?</h2>'
      + '<p>Remove all GLSL, including unsaved edits. Use Undo to restore it.</p>'
      + '<div class="controls"><button value="cancel" autofocus>Cancel</button><button value="clear">Clear shader</button></div></form></dialog>'
      + '<dialog id="extract"><form method="dialog"><h2>Create subgraph</h2>'
      + '<label>Function name<input name="symbol" required pattern="tua[A-Za-z0-9]+" maxlength="64"></label>'
      + '<p>Use a unique name starting with tua. The selected expression becomes a float function with one input and one output.</p>'
      + '<div class="controls"><button value="cancel" formnovalidate>Cancel</button><button class="primary" value="create">Create</button></div></form></dialog>'
      + inspector + '</main>'
      + '<dialog id="presets" aria-labelledby="presets-heading"><h2 id="presets-heading">Shader presets</h2>'
      + '<div class="preset-browser"><div class="preset-filters">'
      + '<input id="preset-search" type="search" aria-label="Find a preset" placeholder="Search presets…">'
      + '<select id="preset-category" aria-label="Category"><option value="">All categories</option></select>'
      + '<select id="preset-results" size="12" aria-label="Matching presets"></select></div>'
      + '<section><h3 id="preset-title"></h3><p id="preset-detail"></p>'
      + '<pre tabindex="0" aria-label="GLSL preview" id="preset-source"></pre></section></div>'
      + '<p id="preset-warning"></p>'
      + '<div class="controls"><button id="preset-cancel">Cancel</button>'
      + '<button id="preset-apply">Replace shader</button>'
      + '<button id="preset-draft">Place draft</button>'
      + '<button id="preset-stage" class="primary" hidden>Preview vertex insertion</button>'
      + '<button id="preset-sample" class="primary" hidden>Apply to Texel</button></div></dialog>'
      + '<dialog id="preview"><form method="dialog"><h2>Inline Macro Here</h2>'
      + '<p>Replace this invocation with its preprocessed tokens?</p>'
      + '<div id="patch"></div><div class="controls"><button value="cancel" autofocus>Cancel</button>'
      + '<button value="apply">Inline</button></div></form></dialog>'
      + '<script nonce="' + nonce + '" src="' + asset("graph.js") + '"></script></body></html>';
    const messages = panel.webview.onDidReceiveMessage(message => {
      void this.receive(panel, message).catch(error => {
        if (message?.type === "moveGroup") this.publish();
        this.post(panel, { type: "status", kind: "error", text: error.message, request: message?.request, presetError: message?.type === "previewStage", documentVersion: message?.documentVersion });
      });
    });
    panel.onDidDispose(() => {
      messages.dispose();
      this.panels.delete(panel);
      onDetach();
    });
  }

  dispose() {
    clearTimeout(this.timer);
    this.needsRefresh = false;
  }

  post(panel, message) {
    if (this.panels.has(panel)) void panel.webview.postMessage(message);
  }

  params(version) {
    return { textDocument: { uri: this.document.uri.toString() }, documentVersion: version };
  }

  changed(changes) {
    const edits = changes.map(({ rangeOffset, rangeLength, text }) => ({
      start: rangeOffset, end: rangeOffset + rangeLength, length: text.length,
    }));
    for (const [panel, state] of this.panels) {
      state.preview = undefined;
      state.parameter = state.bridge = state.removal = state.subgraph = undefined;
      this.post(panel, { type: "pending", edits });
    }
    this.schedule();
  }

  schedule(delay = 45) {
    this.needsRefresh = true;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.refresh(), delay);
  }

  async refresh() {
    if (this.busy || !this.panels.size || !this.needsRefresh) return;
    const client = this.getClient();
    this.busy = true;
    this.needsRefresh = false;
    const version = this.document.version;
    try {
      if (!client) throw new Error("Tua language server is unavailable.");
      const result = await client.sendRequest("tua/shaderGraph", { ...this.params(version), includeOperations: client !== this.catalogClient });
      if (this.getClient() !== client || result.documentVersion !== this.document.version) return;
      if (result.operations) {
        this.templates = result.templates || [];
        for (const op of [...result.operations, ...this.templates.map(t => t.op)]) {
          op.example = result.examples?.[op.id];
        }
        this.drafts.configure([...result.operations, ...this.templates.filter(t => t.op.stage === "pixel").map(t => t.op)]);
        this.catalogClient = client;
      }
      this.snapshot = result;
      this.publish();
    } catch (error) {
      if (version === this.document.version) {
        for (const panel of this.panels.keys()) this.post(panel, { type: "status", kind: "error", text: error.message });
      }
    } finally {
      this.busy = false;
      if (this.needsRefresh) this.schedule(0);
    }
  }

  publish(origin, placedParameter) {
    const snapshot = this.snapshot;
    if (!snapshot || snapshot.documentVersion !== this.document.version) return;
    const sourceText = this.document.getText();
    const nodes = snapshot.nodes.map(node => {
      const range = vscodeRange(node.range);
      const start = this.document.offsetAt(range.start);
      const end = this.document.offsetAt(range.end);
      const label = sourceText.slice(start, end).trimStart().split(/\r?\n/, 1)[0].slice(0, 120);
      return { ...node, start, end, label };
    });
    assignKeys(nodes, sourceText, this.layout, this.layoutAliases);
    migrateKeys(this.layout, this.layoutAliases);
    // An immediate undo can beat the next snapshot. Only attach notes to
    // the exact acknowledged source, including if it returns through redo.
    if (this.pendingNotes?.expected === sourceText && !snapshot.incomplete && !snapshot.truncated) {
      const changes = connectedDetails(nodes, this.pendingNotes.notes, this.pendingNotes);
      // Keep the previous keys for Undo. Only copy offsets after an exact
      // acknowledged edit with server-proven stable syntax slots.
      const moved = [];
      for (const [index, old] of this.pendingNotes.positions) {
        const key = nodes[index]?.key;
        if (key && key !== old) moved.push([old, key]);
      }
      this.pendingNotes = undefined;
      if (changes.size || moved.length) {
        void this.updateLayout(layout => {
          for (const [old, key] of moved) {
            if (layout.positions[old]) layout.positions[key] = layout.positions[old];
          }
          for (const [key, change] of changes) updateDetails(layout, key, change);
          return true;
        }).catch(error => {
          for (const panel of this.panels.keys()) this.post(panel, { type: "status", kind: "error", text: error.message });
        });
      }
    }
    const diagnostics = (snapshot.diagnostics || []).slice(0, 100).map(diagnostic => {
      const range = vscodeRange(diagnostic.range);
      const { validator, target, stage, raw, message } = diagnostic.data?.shader || {};
      const label = [validator, stage].filter(Boolean).join(" · ");
      return { start: this.document.offsetAt(range.start), end: this.document.offsetAt(range.end),
        line: range.start.line, text: message || diagnostic.message, label, target, raw };
    });
    attachDiagnostics(nodes, diagnostics);
    if (this.restoreDraftInputs) {
      const restore = this.restoreDraftInputs;
      this.restoreDraftInputs = undefined;
      if (!snapshot.incomplete && !snapshot.truncated) restore(nodes, snapshot.documentVersion);
    }
    this.currentNodes = nodes;
    for (const [panel, state] of this.panels) {
      if (state.ready && state.catalog !== this.catalogClient) {
        this.post(panel, { type: "catalog", templates: this.templates, operations: [...this.drafts.catalog.values()] });
        state.catalog = this.catalogClient;
      }
      if (state.ready) this.post(panel, {
        type: "snapshot",
        dirty: this.document.isDirty,
        sourceText,
        drafts: [...this.drafts.items.values()], epoch: this.drafts.epoch,
        documentVersion: snapshot.documentVersion,
        nodes,
        values: snapshot.controls || [],
        varyings: snapshot.varyings || [],
        stageLink: snapshot.stageLink,
        canAddVertex: !!snapshot.canAddVertex,
        sourceWires: snapshot.sourceWires || null,
        incomplete: snapshot.incomplete,
        truncated: snapshot.truncated,
        layout: this.layout,
        canSaveLayout: !!this.location && vscode.workspace.isTrusted,
        reveal: this.pendingReveal,
        placedParameter: panel === origin ? placedParameter : undefined,
      });
    }
    if ([...this.panels.values()].some(state => state.ready)) this.pendingReveal = undefined;
  }

  reveal(offset) {
    this.pendingReveal = offset;
    this.publish();
  }

  showSource(node) {
    const range = node ? vscodeRange(node.range) : undefined;
    const visible = vscode.window.visibleTextEditors.find(editor => editor.document === this.document);
    return vscode.window.showTextDocument(this.document, {
      viewColumn: visible?.viewColumn || vscode.ViewColumn.Beside,
      selection: range,
      preview: false,
    });
  }

  async apply(panel, patch, chain) {
    const range = vscodeRange(patch.range);
    if (this.applying || this.document.version !== patch.documentVersion
        || this.document.getText(range) !== patch.oldText) {
      throw new Error("The shader changed. Select the node again before editing.");
    }
    const start = this.document.offsetAt(range.start);
    const notes = chain ? draftDetails(chain, this.drafts.items, patch, start)
      : mappedDetails(this.currentNodes, patch) ?? extractedDetails(this.currentNodes, patch, start);
    const positions = new Map();
    if (patch.preserveSlots || patch.mappedNodes) {
      const destinations = new Map(patch.mappedNodes);
      this.currentNodes.forEach((node, index) => {
        const to = patch.preserveSlots ? index : destinations.get(index);
        if (to != null && node.key && this.layout.positions[node.key]) positions.set(to, node.key);
      });
    }
    const track = notes || positions.size;
    const before = track && this.document.getText();
    const expected = track && before.slice(0, start) + patch.newText + before.slice(this.document.offsetAt(range.end));
    this.applying = true;
    try {
      const workspaceEdit = new vscode.WorkspaceEdit();
      workspaceEdit.replace(this.document.uri, range, patch.newText);
      if (!await vscode.workspace.applyEdit(workspaceEdit)) throw new Error("VS Code rejected the shader edit.");
      if (track && this.document.getText() === expected) {
        this.pendingNotes = { expected, notes: notes || new Map(), positions, exact: !chain };
        if (this.snapshot?.documentVersion === this.document.version) this.publish();
        else this.schedule(0);
      }
      this.post(panel, { type: "status", kind: "success", text: "Shader edited" });
    } finally {
      this.applying = false;
    }
  }

  publishDrafts(origin, focus, selection, previewOutput, keepPanels) {
    for (const panel of this.panels.keys()) {
      this.post(panel, { type: "drafts", drafts: [...this.drafts.items.values()], epoch: this.drafts.epoch,
        keepPanels: panel === origin && keepPanels,
        previewOutput: panel === origin ? previewOutput : undefined,
        selection: panel === origin ? selection : undefined, focus: panel === origin ? focus : undefined });
    }
  }

  async fragment(message, client) {
    const items = message.items;
    if (!Array.isArray(items) || !items.length || items.length > 64) throw Error("Select 1 to 64 operations.");
    const ids = items.map(item => item.id).filter(id => !this.drafts.items.has(id));
    const version = message.documentVersion;
    const result = ids.length ? await client.sendRequest("tua/shaderGraph", { ...this.params(version), fragment: ids })
      : { documentVersion: version, fragment: [] };
    if (client !== this.getClient() || result.documentVersion !== version || this.document.version !== version) {
      throw Error("The selection changed. Copy it again.");
    }
    this.drafts.check(message.epoch);
    return encode(items, this.drafts, result.fragment, this.currentNodes, version);
  }

  async receive(panel, message) {
    const state = this.panels.get(panel);
    if (!state || !message || typeof message.type !== "string") return;
    // A reopened split belongs to its editor column. Keep the original
    // per-file key as a read-only fallback for existing workspaces.
    const cameraKey = this.viewKey + "#column=" + (panel.viewColumn ?? 1);
    if (message.type === "ready") {
      state.ready = true;
      state.catalog = undefined;
      this.post(panel, { type: "view", view: this.workspaceState.get(cameraKey) ?? this.workspaceState.get(this.viewKey),
        closed: this.workspaceState.get("shaderGraph.closedCategories", []) });
      this.publish();
      this.schedule(0);
      return;
    }
    if (message.type === "categories") {
      if (Array.isArray(message.closed) && message.closed.length <= 100
          && message.closed.every(name => typeof name === "string" && name.length <= 100)) {
        await this.workspaceState.update("shaderGraph.closedCategories", message.closed);
      }
      return;
    }
    if (message.type === "view") {
      const { zoom, left, top } = message;
      if ([zoom, left, top].every(Number.isFinite) && zoom >= 0.1 && zoom <= 2) {
        await this.workspaceState.update(cameraKey, { zoom, left, top });
      }
      return;
    }
    if (message.type === "openText") {
      await this.showSource();
      return;
    }
    if (message.type === "confirmMacro") {
      const preview = state.preview;
      if (!preview || preview.token !== message.token) return;
      state.preview = undefined;
      const { patch, params, client } = preview;
      if (this.document.version !== patch.documentVersion || client !== this.getClient()) {
        throw new Error("The shader changed. Review the edit again.");
      }
      const verified = await client.sendRequest("tua/shaderGraphEdit", params);
      if (!this.panels.has(panel)) return;
      if (verified.oldText !== patch.oldText || verified.newText !== patch.newText || client !== this.getClient()) {
        throw new Error("The shader or its macros changed. Review the edit again.");
      }
      await this.apply(panel, verified);
      return;
    }
    if (message.type === "cancelMacro") {
      if (state.preview?.token === message.token) state.preview = undefined;
      return;
    }
    if (message.type === "cancelRemoval") {
      if (state.removal?.request === message.token) state.removal = undefined;
      return;
    }
    if (message.type === "probe") {
      // Previews re-request after every edit. Answer stale requests quietly
      // instead of raising "the shader changed".
      const version = message.documentVersion;
      const reply = result => this.panels.has(panel) && this.post(panel, { type: "probe", request: message.request, ...result });
      const client = this.getClient();
      if (!client || version !== this.document.version) return reply({ documentVersion: version, stale: true });
      const nodes = Array.isArray(message.nodes) ? message.nodes.filter(id => typeof id === "string").slice(0, 256) : undefined;
      // Literals under a number field being edited, read from uniforms.
      const tune = Array.isArray(message.tune) ? message.tune.filter(id => typeof id === "string").slice(0, 8) : undefined;
      try {
        const result = await client.sendRequest("tua/shaderGraph", { ...this.params(version), probe: { ...(nodes && { nodes }), ...(tune?.length && { tune }) } });
        if (result.documentVersion !== this.document.version) return reply({ documentVersion: version, stale: true });
        reply(result);
      } catch (error) {
        reply({ documentVersion: version, error: error.message || "The language server could not build a preview." });
      }
      return;
    }
    if (message.type === "previewSends") {
      // Literal shader:send values in game modules seed preview inputs.
      const version = message.documentVersion;
      const reply = result => this.panels.has(panel) && this.post(panel, { type: "previewSends", ...result });
      const client = this.getClient();
      if (!client || version !== this.document.version) return reply({ documentVersion: version, stale: true });
      try {
        reply(await client.sendRequest("tua/shaderGraph", { ...this.params(version), sends: true }));
      } catch (error) {
        reply({ documentVersion: version, sends: [], error: error.message });
      }
      return;
    }
    if (message.type === "previewSets") {
      // Manual test sets are layout-only, like preview visibility.
      const { testSets } = cleanTestSets(message.testSets);
      return this.updateLayout(layout => {
        if (testSets) layout.testSets = testSets;
        else delete layout.testSets;
        return true;
      }, panel);
    }
    if (message.type === "previewImages") {
      // Project images for preview inputs and the sprite. Read-only, and
      // limited to images the asset inventory lists under the source folder.
      const reply = result => this.panels.has(panel) && this.post(panel, { type: "previewImages", request: message.request, ...result });
      const client = this.getClient();
      if (!client) return reply({ error: "The language server is not running." });
      if (message.path === undefined) return reply({ choices: await textureChoices(this, client) });
      const uri = await textureUri(this, client, message.path);
      if (!uri) return reply({ path: message.path, missing: true });
      const extension = path.extname(uri.fsPath).toLowerCase();
      const mime = { ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".bmp": "image/bmp", ".tga": undefined }[extension];
      if (!mime) return reply({ path: message.path, error: "Previews can load PNG, JPEG or BMP images." });
      const bytes = await vscode.workspace.fs.readFile(uri);
      if (bytes.length > 16 * 1024 * 1024) return reply({ path: message.path, error: "The image is larger than 16 MB." });
      // Raw bytes: the webview decodes them like LÖVE, without premultiplying.
      return reply({ path: message.path, mime, data: Buffer.from(bytes).toString("base64") });
    }
    if (message.type === "saveImage") {
      const { width, height, data } = message;
      if (typeof data !== "string" || data.length > 24 * 1024 * 1024) throw Error("The preview image is too large.");
      const png = encodePng(width, height, Buffer.from(data, "base64"));
      const folder = vscode.Uri.joinPath(this.document.uri, "..");
      const base = path.basename(this.document.uri.fsPath, path.extname(this.document.uri.fsPath));
      const target = await vscode.window.showSaveDialog({
        title: "Save Shader Graph preview",
        saveLabel: "Save PNG",
        defaultUri: vscode.Uri.joinPath(folder, base + "-preview.png"),
        filters: { "PNG images": ["png"] },
      });
      if (!target) return;
      await vscode.workspace.fs.writeFile(target, png);
      this.post(panel, { type: "status", kind: "success", text: "Preview saved to " + path.basename(target.fsPath) });
      return;
    }
    if (message.type === "copyLua") {
      if (typeof message.text !== "string" || !message.text || message.text.length > 16384) throw Error("Nothing to copy.");
      await vscode.env.clipboard.writeText(message.text);
      this.post(panel, { type: "status", kind: "success", text: "shader:send calls copied" });
      return;
    }
    if (message.type === "selectionChanged") {
      state.selection = message.selection;
      state.parameter = state.removal = state.subgraph = undefined;
      return;
    }
    const version = message.documentVersion;
    if (version !== this.document.version || version !== this.snapshot?.documentVersion) {
      throw new Error("The shader changed. Select the node again.");
    }
    if (message.type === "setPreviews") {
      // One layout write for many cards. Layout-only, never GLSL.
      const ids = new Set(Array.isArray(message.ids) ? message.ids.slice(0, 512) : []);
      const keys = this.currentNodes.filter(node => ids.has(node.id) && node.key).map(node => node.key);
      if (!keys.length || typeof message.on !== "boolean") return;
      return this.updateLayout(layout => {
        if (message.documentVersion !== this.document.version) return false;
        layout.previews = { ...layout.previews, ...Object.fromEntries(keys.map(key => [key, message.on])) };
        return true;
      }, panel);
    }
    const node = this.currentNodes.find(node => node.id === message.id);
    if (message.type === "previewChain") {
      const client = this.getClient();
      const { request, epoch } = message;
      const query = state.codeQuery = { request, epoch, version };
      const current = () => state.codeQuery === query && version === this.document.version
        && client === this.getClient() && epoch === this.drafts.epoch && this.panels.has(panel);
      try {
        if (!client) throw Error("Tua language server is unavailable.");
        const previewChain = this.drafts.proposal(message);
        const result = await client.sendRequest("tua/shaderGraph", { ...this.params(version), previewChain });
        if (!current() || result.documentVersion !== version) return;
        if (typeof result.text !== "string") throw Error("Update the Tua server to preview connections.");
        query.text = result.text;
        this.post(panel, { type: "chainText", request, text: result.text });
      } catch (error) {
        if (current()) this.post(panel, { type: "chainText", request, error: error.message });
      }
      return;
    }
    if (message.type === "copyChain") {
      const query = state.codeQuery;
      if (!query?.text || query.version !== version || query.epoch !== this.drafts.epoch
          || query.request !== message.request) throw Error("Preview the connection again.");
      await vscode.env.clipboard.writeText(query.text);
      this.post(panel, { type: "status", kind: "success", text: "Snippet copied" });
      return;
    }
    if (message.type === "subgraph") {
      if (message.selection !== state.selection) throw Error("The selection changed. Try again.");
      const client = this.getClient();
      if (!client) throw Error("Tua language server is unavailable.");
      const review = state.subgraph = { client };
      const patch = await client.sendRequest("tua/shaderGraphEdit", {
        ...this.params(version), node: node?.id, action: "subgraph", subgraph: message.subgraph,
      });
      if (state.subgraph !== review || !this.panels.has(panel)) return;
      if (patch.documentVersion !== version || client !== this.getClient() || this.document.version !== version) {
        throw Error("The shader changed. Preview the edit again.");
      }
      const token = randomBytes(12).toString("hex");
      const caller = this.currentNodes.find(n => n.id === message.subgraph.target)?.function?.name;
      Object.assign(review, { patch, token, subgraph: { ...message.subgraph, caller } });
      // Keep the exact patch for apply, but show complete lines and include
      // every existing call in an interface review, even unchanged arguments.
      const range = vscodeRange(patch.range);
      let last = range.end.line;
      if (message.subgraph.kind === "interface" && node) {
        const owner = node.callee ?? this.currentNodes.indexOf(node);
        for (const item of this.currentNodes) {
          if (item.callee === owner) last = Math.max(last, item.range.end.line);
        }
      }
      const prefix = this.document.lineAt(range.start.line).text.slice(0, range.start.character);
      const suffix = this.document.getText(new vscode.Range(range.end, this.document.lineAt(last).range.end));
      this.post(panel, { type: "subgraphPreview", documentVersion: version, request: message.request,
        token, oldText: prefix + patch.oldText + suffix, newText: prefix + patch.newText + suffix });
      return;
    }
    if (message.type === "confirmSubgraph") {
      const review = state.subgraph;
      state.subgraph = undefined;
      if (!review?.patch || review.token !== message.token || review.client !== this.getClient()) {
        throw Error("Preview the subgraph edit again.");
      }
      await this.apply(panel, review.patch);
      this.post(panel, { type: "paletteApplied", documentVersion: version + 1, subgraph: review.subgraph });
      return;
    }
    if (["parameter", "confirmParameter", "textures"].includes(message.type)) {
      return parameterMessage(this, panel, state, node, message);
    }
    if (message.type === "insertDraft") {
      if (this.applying) throw Error("Wait for the shader edit to finish.");
      const id = this.drafts.insertWire(message, this.currentNodes);
      this.publishDrafts(panel, undefined, [id]);
      return;
    }
    if (message.type === "transferDrafts") {
      if (this.applying) throw Error("Wait for the shader edit to finish.");
      this.drafts.transfer(message, this.currentNodes);
      return this.publishDrafts();
    }
    if (["place", "moveDraft", "editDraft", "nameDraft", "annotateDraft", "discard", "wireDraft", "unwireDraft", "replaceDraft", "swapDraft"].includes(message.type)) {
      if (this.applying) throw Error("Wait for the shader edit to finish.");
      if (message.attach || message.previewOutput) this.drafts.check(message.epoch);
      const focus = message.type === "wireDraft"
        ? this.drafts.wire(message, this.currentNodes) : this.drafts.change(message);
      if (focus && message.attach) {
        const { from, target, input, output } = message.attach;
        try {
          this.drafts.wire({ from: from || focus, target: target || focus, input, output,
            documentVersion: version, epoch: this.drafts.epoch }, this.currentNodes);
        } catch (error) {
          this.drafts.items.delete(focus);
          this.publishDrafts();
          throw error;
        }
      }
      this.publishDrafts(panel, focus, undefined, message.previewOutput, message.keepPanels);
      return;
    }
    if (["remove", "cut", "disconnect", "confirmRemoval"].includes(message.type)) {
      return remove(this, panel, message, vscode.env.clipboard);
    }
    if (["copy", "paste", "duplicate"].includes(message.type)) {
      const text = message.type === "paste" ? await vscode.env.clipboard.readText()
        : await this.fragment(message, this.getClient());
      this.drafts.check(message.epoch);
      if (!this.panels.has(panel) || this.applying || version !== this.document.version
          || message.selection !== state.selection) throw Error("The selection changed. Try again.");
      if (message.type === "copy") {
        await vscode.env.clipboard.writeText(text);
        this.post(panel, { type: "status", kind: "success", text: "Graph selection copied" });
      } else {
        const ids = paste(text, this.drafts, this.currentNodes, version, message.scope,
          message.type === "paste" ? message.center : undefined);
        this.publishDrafts(panel, ids.at(-1), ids);
      }
      return;
    }
    if (message.type === "route") {
      return this.updateLayout(layout => {
        if (version !== this.document.version || this.applying) return false;
        const keys = new Set(this.currentNodes.map(n => n.key));
        require("./decorations").changeRoute(layout, message.key, message.previous, message.next, keys);
        return true;
      });
    }
    if (message.type === "frame") {
      return this.updateLayout(layout => {
        if (version !== this.document.version || this.applying) return false;
        const keys = new Set(this.currentNodes.map(n => n.key));
        const { previous, next } = message;
        require("./decorations").changeFrame(layout, previous, next);
        if (!(next || previous).members.every(key => keys.has(key))) throw Error("The frame members changed.");
        return true;
      });
    }
    if (message.type === "moveGroup") {
      return this.moveGroup(message);
    }
    if (message.type === "confirmBridge") {
      const saved = state.bridge;
      state.bridge = undefined;
      if (!saved || message.token !== saved.token || this.getClient() !== saved.client) throw Error("Preview this connection again.");
      this.drafts.check(saved.epoch);
      await this.apply(panel, saved.patch, saved.chain);
      this.drafts.consume(saved.chain);
      this.publishDrafts();
      return;
    }
    if (message.type === "copyErrors") {
      const text = rawErrors(node);
      if (!text) throw Error("The selected node has no current compiler errors.");
      await vscode.env.clipboard.writeText(text);
      this.post(panel, { type: "status", kind: "success", text: "Raw errors copied" });
      return;
    }
    if (message.type === "copyGLSL" || (node && message.type === "copySnippet") || (Array.isArray(message.stageIds) && message.type === "copySnippet")) {
      const text = message.type === "copyGLSL" ? this.document.getText()
        : Array.isArray(message.stageIds)
          ? message.stageIds.slice(0, 3).map(id => this.currentNodes.find(n => n.id === id))
            .filter(Boolean).map(n => this.document.getText(vscodeRange(n.range))).join("\n")
          : this.document.getText(vscodeRange(node.range));
      await vscode.env.clipboard.writeText(text);
      this.post(panel, { type: "status", kind: "success", text: message.type === "copyGLSL" ? "GLSL copied" : "Snippet copied" });
      return;
    }
    const sample = message.type === "sample";
    const stage = message.type === "insertStage" || message.type === "previewStage";
    const replacing = message.type === "preset";
    const instance = message.type === "resetPreset" || message.type === "presetImage";
    const preset = sample || replacing || stage || instance ? this.templates?.find(item => item.op.id === message.preset) : undefined;
    if (sample && preset?.op.stage !== "pixel" || stage && preset?.op.stage !== "vertex") return;
    if (replacing && this.document.isDirty && !message.confirmed) throw Error("Confirm replacement of unsaved text.");
    if (replacing || stage ? !preset : !node && !["clear", "startFragment", "portable", "initialize", "applyTint"].includes(message.type)) return;
    if (message.type === "source") {
      await this.showSource(node);
    } else if (message.type === "select") {
      this.post(panel, { type: "selection", id: node.id, documentVersion: version,
        text: this.document.getText(vscodeRange(node.range)).slice(0, 128 * 1024) });
    } else if (message.type === "layout") {
      await this.saveLayout(node, message, panel);
    } else if (preset || ["chain", "clear", "startFragment", "replace", "renameResult", "reconnect", "link", "insert", "insertWire", "moveWire", "transferConsumers", "replaceOperation", "swapInputs", "extract", "inlineMacro", "portable", "initialize", "applyTint"].includes(message.type)) {
      const client = this.getClient();
      if (!client) throw new Error("Tua language server is unavailable.");
      state.preview = undefined;
      const move = message.type === "insertWire" && message.from != null ? this.drafts.movement(message) : undefined;
      const chain = move || message.type === "chain" ? this.drafts.proposal(message, move) : undefined;
      const params = {
        chain,
        ...this.params(version), node: node?.id,
        action: chain ? "chain" : sample ? "wrapPreset" : stage ? "insertStage" : replacing ? "replacePreset" : message.type,
        preset: preset?.op.id,
        transfer: message.type === "transferConsumers" ? message.transfer : undefined,
        operation: message.type === "replaceOperation" ? message.operation : undefined,
        port: typeof message.port === "string" ? message.port : undefined,
        text: typeof message.text === "string" ? message.text : undefined,
        from: typeof message.from === "string" ? message.from : undefined,
      };
      const patch = await client.sendRequest("tua/shaderGraphEdit", params);
      if (!this.panels.has(panel)) return;
      if (patch.documentVersion !== this.document.version || client !== this.getClient()) {
        throw new Error("The shader changed. Select the node again before editing.");
      }
      if (message.type === "previewStage") {
        state.stage = { patch, client, key: preset.op.id };
        this.post(panel, { type: "stagePreview", documentVersion: version, text: patch.newText, preset: preset.op.id });
        return;
      }
      if (stage) {
        const saved = state.stage;
        state.stage = undefined;
        if (saved?.client !== client || saved.key !== preset.op.id || saved.patch.documentVersion !== version
            || saved.patch.newText !== patch.newText) throw Error("Preview the vertex stage again.");
      }
      const inserting = message.type === "insertWire" || message.type === "moveWire";
      if (chain || inserting || message.type === "transferConsumers") this.drafts.check(message.epoch);
      if (chain?.bridge) {
        const token = randomBytes(12).toString("hex");
        state.bridge = { token, patch, client, chain, epoch: message.epoch };
        this.post(panel, { type: "bridgePreview", token, oldText: patch.oldText, newText: patch.newText, documentVersion: version });
      } else if (message.type === "inlineMacro") {
        const token = randomBytes(12).toString("hex");
        state.preview = { patch, params, client, token };
        this.post(panel, { type: "macroPreview", token, documentVersion: version,
          oldText: patch.oldText, newText: patch.newText });
      } else if (message.type === "portable") {
        const token = randomBytes(12).toString("hex");
        state.preview = { patch, params, client, token };
        const after = patch.newText.split("\n");
        const changes = patch.oldText.split("\n").map((before, i) => ({ line: patch.range.start.line + i + 1, before, after: after[i] }))
          .filter(change => change.before !== change.after);
        this.post(panel, { type: "portablePreview", token, documentVersion: version, changes, check: patch.check });
      } else {
        // A chain can insert declarations before the destination. The
        // beginning of its patch is not the socket the user dropped on.
        const range = vscodeRange(patch.range);
        const wired = chain || message.preview || inserting;
        const connectionEnd = wired && this.document.offsetAt(range.end) === node.end
          ? this.document.offsetAt(range.start) + patch.newText.length : undefined;
        const start = this.document.offsetAt(range.start);
        const restore = this.drafts.prepareBypass(move, this.currentNodes, version, start);
        const before = restore && this.document.getText();
        const expected = restore && before.slice(0, start) + patch.newText + before.slice(this.document.offsetAt(range.end));
        await this.apply(panel, patch, chain);
        if (chain && (move || message.operation == null)) {
          if (move) this.drafts.bypass(move);
          if (restore && this.document.version === version + 1 && this.document.getText() === expected) {
            if (this.snapshot?.documentVersion === this.document.version) restore(this.currentNodes, this.document.version);
            else this.restoreDraftInputs = restore;
          }
          this.drafts.consume(chain);
          this.publishDrafts();
        }
        if (wired && this.document.version === version + 1) {
          this.post(panel, { type: "wireApplied", documentVersion: this.document.version, connectionEnd,
            inserting, preview: message.preview });
        } else if ((preset && !instance || message.type === "insert" || message.type === "extract") && this.document.version === version + 1) {
          this.post(panel, { type: "paletteApplied", documentVersion: this.document.version,
            start: this.document.offsetAt(vscodeRange(patch.range).start)
              + (sample ? patch.newText.lastIndexOf(preset.symbol + "(") : 0),
            functionName: sample ? undefined : preset ? (preset.op.stage === "pixel" ? "effect" : "position") : message.type === "extract" ? params.text : undefined });
        }
      }
    }
  }

  async moveGroup({ ids, dx, dy, deltas, epoch, documentVersion }) {
    if (!Array.isArray(ids) || !ids.length || ids.length > 4096 || new Set(ids).size !== ids.length
        || (deltas && (!Array.isArray(deltas) || deltas.length !== ids.length))) throw Error("Invalid group move.");
    const shifts = new Map(ids.map((id, index) => {
      const step = deltas ? deltas[index] : { dx, dy };
      if (![step?.dx, step?.dy].every(n => Number.isInteger(n) && Math.abs(n) <= 1e7)) throw Error("Invalid group move.");
      return [id, step];
    }));
    const nodes = this.currentNodes.filter(n => shifts.has(n.id));
    const keys = nodes.map(n => n.key);
    const cards = ids.map(id => this.drafts.items.get(id)).filter(Boolean);
    if (keys.length + cards.length !== ids.length || keys.includes(undefined)) throw Error("Choose nodes with stable positions.");
    const check = () => {
      if (this.applying || documentVersion !== this.document.version) throw Error("The graph changed during the move.");
      if (cards.length) this.drafts.check(epoch);
    };
    const moved = ({ x, y }, limit, id) => {
      const { dx, dy } = shifts.get(id);
      if (Math.abs(x + dx) > limit || Math.abs(y + dy) > limit) throw Error("Move the group closer to its original position.");
      return { x: x + dx, y: y + dy };
    };
    const positions = cards.map(card => moved(card.position, 1e7, card.id));
    if (keys.length) {
      await this.layoutReady;
      if (!this.location || !vscode.workspace.isTrusted) throw Error("Shared layout is unavailable.");
      this.write = this.write.catch(() => {}).then(async () => {
        const layout = migrateKeys(await readLayout(this.location), this.layoutAliases);
        check();
        for (const { key, id } of nodes) layout.positions[key] = moved(layout.positions[key] || { x: 0, y: 0 }, 2000, id);
        await writeLayout(this.location, layout);
        this.layout = layout;
        this.publish();
      });
      await this.write;
    }
    if (cards.length) {
      check();
      cards.forEach((card, i) => {
        card.position = positions[i];
        card.revision++;
      });
      this.drafts.epoch++;
      this.publishDrafts();
    }
  }

  // Serialize a whole graph edit as one layout write. Re-read before
  // merging so another split's changes to unrelated cards survive.
  async updateLayout(edit, panel, placed) {
    await this.layoutReady;
    this.write = this.write.catch(() => {}).then(async () => {
      const shared = this.location && vscode.workspace.isTrusted;
      const layout = shared ? migrateKeys(await readLayout(this.location), this.layoutAliases) : structuredClone(this.layout);
      if (!edit(layout)) return;
      if (shared) await writeLayout(this.location, layout);
      this.layout = layout;
      this.publish(panel, placed?.documentVersion === this.document.version ? placed.id : undefined);
    });
    return this.write;
  }

  async saveLayout(node, message, panel) {
    await this.layoutReady;
    const shared = this.location && vscode.workspace.isTrusted;
    const parameter = node.uniform || (node.kind === "parameter_declaration" && node.socket);
    // Preview visibility is layout-only and also works without a layout file.
    if (typeof message.preview === "boolean") {
      if (!node.key) return;
      return this.updateLayout(layout => {
        if (message.documentVersion !== this.document.version) return false;
        layout.previews = { ...layout.previews, [node.key]: message.preview };
        return true;
      }, panel);
    }
    const annotate = message.details !== undefined;
    if (annotate && !node.detailKey) return;
    if (!annotate && (!node.key || (!shared && !parameter) || (message.placeParameter && !parameter))) return;
    const { x, y, collapsed } = message;
    return this.updateLayout(layout => {
      if (message.documentVersion !== this.document.version) return false;
      if (annotate) {
        updateDetails(layout, node.detailKey, message);
      } else if (typeof collapsed === "boolean") {
        const groups = new Set(layout.collapsed);
        if (collapsed) groups.add(node.key);
        else groups.delete(node.key);
        layout.collapsed = [...groups];
      } else if ([x, y].every(value => Number.isInteger(value) && Math.abs(value) <= 2000)) {
        layout.positions[node.key] = { x, y };
      } else return false;
      return true;
    }, panel, message.placeParameter ? message : undefined);
  }
}

module.exports = { registerShaderGraph };
