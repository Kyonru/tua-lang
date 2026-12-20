"use strict";

const fs = require("node:fs/promises");
const path = require("node:path");
const crypto = require("node:crypto");
const { promisify } = require("node:util");
const { execFile } = require("node:child_process");
const vscode = require("vscode");
const { COMMANDS } = require("../constants");
const { projectLayoutForUri, isPathInside } = require("../editor/project-layout");
const { formatError } = require("../shared/errors");
const { dialogueSetupHtml } = require("./setup-presentation");
const { SPELL_CHECKER, DICTIONARIES, spellingConfig, addImport } = require("./spellcheck");

async function exists(file) {
  try { await fs.stat(file); return true; }
  catch (error) {
    if (error.code === "ENOENT") return false;
    throw error;
  }
}

async function writeNew(file, text) {
  await fs.mkdir(path.dirname(file), { recursive: true });
  await fs.writeFile(file, text, { flag: "wx" });
}

async function readDocument(file) {
  const uri = vscode.Uri.file(file);
  const open = vscode.workspace.textDocuments.find(document => document.uri.toString() === uri.toString());
  if (open?.isDirty) return open;
  if (!await exists(file)) return undefined;
  return vscode.workspace.openTextDocument(uri);
}

async function replaceDocument(document, before, after) {
  if (document.getText() !== before) throw new Error("The file changed. Reload settings and try again.");
  if (before === after) return;
  const dirty = document.isDirty;
  const edit = new vscode.WorkspaceEdit();
  edit.replace(document.uri, new vscode.Range(document.positionAt(0), document.positionAt(before.length)), after);
  if (!await vscode.workspace.applyEdit(edit)) throw new Error("The configuration could not be edited.");
  if (!dirty && !await document.save()) throw new Error("The configuration could not be saved.");
}

async function confined(root, file) {
  if (!isPathInside(root, file)) throw new Error("Choose a path inside the project workspace.");
  let ancestor = file;
  while (!await exists(ancestor)) ancestor = path.dirname(ancestor);
  if (!isPathInside(await fs.realpath(root), await fs.realpath(ancestor))) {
    throw new Error("The selected path resolves outside the project workspace.");
  }
}

async function owningConfig(uri, getClient) {
  const folder = vscode.workspace.getWorkspaceFolder(uri);
  if (!folder || folder.uri.scheme !== "file") throw new Error("Open a local project folder first.");
  let directory = path.dirname(uri.fsPath);
  while (isPathInside(folder.uri.fsPath, directory)) {
    const config = path.join(directory, "tua.toml");
    if (await exists(config)) return { file: config, folder, initial: "" };
    if (directory === folder.uri.fsPath) break;
    directory = path.dirname(directory);
  }
  const layout = await projectLayoutForUri(uri, getClient);
  const root = folder.uri.fsPath;
  const source = layout?.sourceDirectory && isPathInside(root, layout.sourceDirectory)
    ? layout.sourceDirectory : await exists(path.join(root, "src")) ? path.join(root, "src") : root;
  const relative = path.relative(root, source).replaceAll("\\", "/") || ".";
  return {
    file: path.join(root, "tua.toml"), folder,
    initial: `language = "luau"\nsource = ${JSON.stringify(relative)}\n`,
  };
}

// Preserve the existing config search order, including embedded package settings
// and the supported JSON, YAML, executable and TOML configuration filenames.
const CSPELL_CONFIGS = [...new Set([
  "package.json", ".cspell.json", "cspell.json", ".cSpell.json", "cSpell.json",
  ".cspell.jsonc", "cspell.jsonc", ".vscode/cspell.json", ".vscode/cSpell.json",
  ".vscode/.cspell.json", ".cspell.config.json", ".cspell.config.jsonc",
  ".cspell.config.yaml", ".cspell.config.yml", "cspell.config.json",
  "cspell.config.jsonc", "cspell.config.yaml", "cspell.config.yml",
  ...["cspell.config", ".cspell.config"].flatMap(base => [
    "json", "jsonc", "yaml", "yml", "mjs", "cjs", "js", "toml", "mts", "ts", "cts",
  ].map(extension => base + "." + extension)),
  ".cspell.yaml", ".cspell.yml", "cspell.yaml", "cspell.yml",
  ".config/.cspell.json", ".config/cspell.json", ".config/.cSpell.json",
  ".config/cSpell.json", ".config/.cspell.jsonc", ".config/cspell.jsonc",
  ...[".config/cspell.config", ".config/.cspell.config"].flatMap(base => [
    "json", "jsonc", "yaml", "yml", "mjs", "cjs", "js", "toml", "mts", "ts", "cts",
  ].map(extension => base + "." + extension)),
  ".config/cspell.yaml", ".config/cspell.yml",
])];

async function findSpellConfig(root, workspaceRoot) {
  for (let directory = root; isPathInside(workspaceRoot, directory); directory = path.dirname(directory)) {
    for (const name of CSPELL_CONFIGS) {
      const file = path.join(directory, name);
      if (!await exists(file)) continue;
      if (name === "package.json") {
        const document = await readDocument(file);
        if (!JSON.parse(document.getText()).cspell) continue;
      }
      return { file, directory, json: name !== "package.json" && /\.jsonc?$/i.test(name) };
    }
    if (directory === workspaceRoot) break;
  }
}

function spellingPaths(root) {
  const directory = path.join(root, ".vscode");
  return {
    fragment: path.join(directory, "tua-dialogue.cspell.json"),
    vocabulary: path.join(directory, "tua-dialogue-words.txt"),
  };
}

async function configureSpelling(project, values, locales) {
  const root = path.dirname(project.file);
  const { fragment, vocabulary } = spellingPaths(root);
  const existing = await findSpellConfig(root, project.folder.uri.fsPath);
  const workspaceImport = existing?.directory === root && !existing.json;
  const projectRelative = path.relative(project.folder.uri.fsPath, root).replaceAll("\\", "/");
  const scopedDictionary = workspaceImport
    ? "tua-dialogue-words" + (projectRelative ? "-" + crypto.createHash("sha256").update(projectRelative).digest("hex").slice(0, 12) : "")
    : undefined;
  const config = spellingConfig(values, locales, scopedDictionary);
  for (const file of [fragment, vocabulary]) await confined(project.folder.uri.fsPath, file);
  const document = await readDocument(fragment);
  const before = document?.getText();
  const text = JSON.stringify({ ...(before ? JSON.parse(before) : {}), ...config }, null, 2) + "\n";
  if (document) await replaceDocument(document, before, text);
  else await writeNew(fragment, text);
  if (!await exists(vocabulary)) await writeNew(vocabulary, "");
  if (workspaceImport) {
    const settings = vscode.workspace.getConfiguration("cSpell", project.folder.uri);
    const portableImport = "${workspaceFolder}/" + path.relative(project.folder.uri.fsPath, fragment).replaceAll("\\", "/");
    if (vscode.extensions.getExtension(SPELL_CHECKER)) {
      const target = vscode.workspace.workspaceFile || (vscode.workspace.workspaceFolders?.length || 0) > 1
        ? vscode.ConfigurationTarget.WorkspaceFolder : vscode.ConfigurationTarget.Workspace;
      const inspected = settings.inspect("import");
      const current = (target === vscode.ConfigurationTarget.WorkspaceFolder ? inspected?.workspaceFolderValue : inspected?.workspaceValue) || [];
      const imports = typeof current === "string" ? [current] : current;
      if (!Array.isArray(imports)) throw new Error("Review the existing cSpell.import setting.");
      const next = [...new Set([...imports.filter(item => item !== fragment), portableImport])];
      if (JSON.stringify(next) !== JSON.stringify(imports)) await settings.update("import", next, target);
    } else {
      // VS Code only registers cSpell settings after the companion is installed.
      const file = path.join(project.folder.uri.fsPath, ".vscode/settings.json");
      await confined(project.folder.uri.fsPath, file);
      const settingsDocument = await readDocument(file);
      const before = settingsDocument?.getText() || "{}\n";
      const after = addImport(before, portableImport, "cSpell.import", fragment);
      if (settingsDocument) await replaceDocument(settingsDocument, before, after);
      else await writeNew(file, after);
    }
    return "Project spelling configured through cSpell.import. Existing CSpell file settings retain precedence.";
  }
  const file = existing?.directory === root ? existing.file : path.join(root, "cspell.json");
  await confined(project.folder.uri.fsPath, file);
  const importPath = target => {
    const relative = path.relative(path.dirname(file), target).replaceAll("\\", "/");
    return relative.startsWith("../") ? relative : "./" + relative;
  };
  const cspell = await readDocument(file);
  let configText = cspell?.getText() || '{\n  "version": "0.2"\n}\n';
  if (existing && existing.directory !== root) configText = addImport(configText, importPath(existing.file));
  const next = addImport(configText, importPath(fragment));
  if (cspell) await replaceDocument(cspell, configText, next);
  else await writeNew(file, next);
  return "Project spelling configured. Install missing dictionary extensions to use their languages.";
}

async function createDialogue(project, values, configText, request) {
  const root = path.resolve(path.dirname(project.file), values.source);
  const directory = path.join(root, values.dialogue.directory);
  await confined(project.folder.uri.fsPath, directory);
  const id = await vscode.window.showInputBox({ title: "Document identity", prompt: "Use a unique dialogue ID, such as harbor.welcome" });
  if (!id) return;
  const result = await request({ configText, starterId: id });
  await fs.mkdir(directory, { recursive: true });
  const selected = await vscode.window.showSaveDialog({
    title: "Create dialogue source", defaultUri: vscode.Uri.file(path.join(directory, id.replaceAll(".", "-") + ".tdialogue")),
    filters: { Dialogue: ["tdialogue"] },
  });
  if (!selected) return;
  if (selected.scheme !== "file" || path.extname(selected.fsPath) !== ".tdialogue" || !isPathInside(root, selected.fsPath)) {
    throw new Error("Choose a .tdialogue file inside the project source directory.");
  }
  await confined(project.folder.uri.fsPath, selected.fsPath);
  await writeNew(selected.fsPath, result.starterSource);
  await vscode.window.showTextDocument(selected);
  return selected;
}

async function createDialogueFromUri(uri, getClient) {
  const project = await owningConfig(uri, getClient);
  const config = await readDocument(project.file);
  if (!config || config.isDirty) throw new Error("Apply and save project settings in Dialogue Setup first.");
  const client = getClient();
  if (!client) throw new Error("Tua language server is not running.");
  const request = params => client.sendRequest("tua/dialogueSetup", params);
  const configText = config.getText();
  const { values } = await request({ configText });
  return createDialogue(project, values, configText, request);
}

async function editDialogueFonts(uri, typography, speakers, getClient) {
  const project = await owningConfig(uri, getClient);
  const document = await readDocument(project.file);
  if (!document || document.isDirty) throw new Error("Save tua.toml in Dialogue Setup before selecting fonts.");
  const client = getClient();
  if (!client) throw new Error("Tua language server is not running.");
  const text = document.getText();
  const { values } = await client.sendRequest("tua/dialogueSetup", { configText: text });
  const config = values.dialogue;
  const scopes = [
    { label: "Project default", field: "font", description: config.font || "Editor/game default" },
    { label: "This dialogue", field: "document_fonts", key: typography.documentKey, description: config.document_fonts[typography.documentKey] || "Inherit project" },
    { label: "Character…", field: "character_fonts", description: "Shared cast or local speaker" },
    { label: "Rich-text style…", field: "style_fonts", description: "Font for a named style" },
  ];
  const scope = await vscode.window.showQuickPick(scopes, { title: "Dialogue fonts", placeHolder: "Choose where to assign a font" });
  if (!scope) return false;
  if (scope.field === "character_fonts") {
    const characters = speakers.filter(speaker => speaker.fontKey).map(speaker => ({
      label: speaker.name || speaker.id, detail: speaker.id, key: speaker.fontKey,
      description: config.character_fonts[speaker.fontKey] || speaker.font || "Inherit dialogue",
    }));
    const speaker = await vscode.window.showQuickPick(characters, { title: "Character font" });
    if (!speaker) return false;
    scope.key = speaker.key;
  } else if (scope.field === "style_fonts") {
    const styles = [...new Set(["highlight", "underline", "strike", "thought", "whisper", "warning", "success", "radio", ...Object.keys(config.style_fonts)])];
    const selected = await vscode.window.showQuickPick([...styles.map(key => ({ label: key, key, description: config.style_fonts[key] || "Inherit" })), { label: "Other named style…", custom: true }], { title: "Rich-text style font" });
    if (!selected) return false;
    scope.key = selected.custom ? await vscode.window.showInputBox({ prompt: "Enter the authored rich-text style name", validateInput: key => /^[A-Za-z_][A-Za-z0-9_.-]{0,63}$/.test(key) ? undefined : "Enter a style identifier" }) : selected.key;
    if (!scope.key) return false;
  }
  const source = path.resolve(path.dirname(project.file), values.source);
  const root = await fs.realpath(source);
  const current = scope.key ? config[scope.field][scope.key] : config.font;
  const files = await vscode.workspace.findFiles(new vscode.RelativePattern(source, "**/*.{ttf,otf,TTF,OTF}"), "**/{node_modules,.git,.tua}/**", 300);
  const choices = [{ label: "Inherit font", font: "" }, { label: "Browse for a font…", browse: true }, ...files.map(file => {
    const font = path.relative(source, file.fsPath).replaceAll("\\", "/");
    return { label: path.basename(font), description: font === current ? font + " · Current" : font, font, file };
  }).sort((a, b) => a.label.localeCompare(b.label))];
  const selected = await vscode.window.showQuickPick(choices, { title: "Choose dialogue font", matchOnDescription: true });
  if (!selected) return false;
  let file = selected.file;
  if (selected.browse) {
    const result = await vscode.window.showOpenDialog({ defaultUri: vscode.Uri.file(source), filters: { "Font files": ["ttf", "otf"] }, canSelectMany: false });
    if (!result?.length) return false;
    file = result[0];
  }
  let font = "";
  if (file) {
    const resolved = await fs.realpath(file.fsPath);
    if (!isPathInside(root, resolved) || !/\.(ttf|otf)$/i.test(resolved)) throw new Error("Choose a font inside the project's source directory.");
    font = path.relative(root, resolved).replaceAll("\\", "/");
  }
  if (scope.key) {
    if (font) Object.defineProperty(config[scope.field], scope.key, { value: font, enumerable: true, configurable: true, writable: true });
    else delete config[scope.field][scope.key];
  } else config.font = font;
  const result = await client.sendRequest("tua/dialogueSetup", { configText: text, values });
  await replaceDocument(document, text, result.proposedText);
  // Synchronize the saved configuration before requesting a preview. File
  // watchers may deliver the change after the visual edit completes.
  if (!document.isDirty) await client.sendNotification("workspace/didChangeWatchedFiles", { changes: [{ uri: document.uri.toString(), type: 2 }] });
  return true;
}

function registerDialogueSetup({ getClient, getServerCommand }) {
  let panel;
  let project;
  let snapshot;
  let pending = false;

  async function request(params) {
    const client = getClient();
    if (!client) throw new Error("Tua language server is not running. Retry when it is ready.");
    return client.sendRequest("tua/dialogueSetup", params);
  }
  function post(message) { return panel?.webview.postMessage(message); }
  async function reload(status = "") {
    snapshot = undefined;
    if (!project) {
      await post({ model: { path: "Choose a project folder", values: null }, status });
      return;
    }
    const document = await readDocument(project.file);
    const text = document?.getText() ?? project.initial;
    try {
      const { values, explicitFields } = await request({ configText: text });
      snapshot = { text, exists: !!document, values };
      const fragment = await readDocument(spellingPaths(path.dirname(project.file)).fragment);
      let locales = values.i18n.default_locale;
      try {
        const spelling = JSON.parse(fragment?.getText() || "{}");
        locales = spelling.languageSettings?.find(item => item.languageId === "tdialogue")?.language
          || spelling.overrides?.find(item => typeof item.filename === "string" && item.filename.endsWith("*.tdialogue"))?.language
          || locales;
      }
      catch { /* The author can repair a malformed CSpell fragment. */ }
      await post({ model: {
        path: project.file, label: path.join(project.folder.name, path.relative(project.folder.uri.fsPath, project.file)), exists: !!document, values, explicitFields, locales,
        spellInstalled: !!vscode.extensions.getExtension(SPELL_CHECKER),
      }, status: status || (document?.isDirty ? "Using unsaved tua.toml changes." : "Ready") });
    } catch (error) {
      await post({ model: { path: project.file, exists: !!document, values: null }, status: formatError(error), error: true });
    }
  }
  async function selectProject() {
    const selected = await vscode.window.showOpenDialog({
      title: "Choose tua.toml", canSelectMany: false, filters: { "Tua configuration": ["toml"] },
    });
    if (!selected?.[0]) return;
    if (path.basename(selected[0].fsPath) !== "tua.toml") throw new Error("Select a tua.toml file.");
    project = await owningConfig(selected[0], getClient);
    await reload();
  }
  async function current() {
    if (!project || !snapshot) throw new Error("Load a valid project configuration first.");
    const document = await readDocument(project.file);
    if (!!document !== snapshot.exists || (document && document.getText() !== snapshot.text)) {
      throw new Error("tua.toml changed. Reload the project before continuing.");
    }
    return document;
  }
  async function apply(values) {
    await current();
    const result = await request({ configText: snapshot.text, values });
    const document = await current();
    await confined(project.folder.uri.fsPath, project.file);
    if (document) await replaceDocument(document, snapshot.text, result.proposedText);
    else await writeNew(project.file, result.proposedText);
    await reload(document?.isDirty ? "Settings edited in tua.toml. Save the document to use them." : "Project settings saved.");
  }
  async function savedValues() {
    const document = await current();
    if (!document || document.isDirty) throw new Error("Apply and save project settings first.");
    return snapshot.values;
  }
  async function newDialogue() {
    const values = await savedValues();
    await createDialogue(project, values, snapshot.text, request);
  }
  async function exportDialogue() {
    const values = await savedValues();
    if (!vscode.workspace.isTrusted) throw new Error("Trust the workspace before running the compiler.");
    const root = path.dirname(project.file);
    const directory = path.join(root, values.dialogue.export_directory);
    await confined(project.folder.uri.fsPath, directory);
    await fs.mkdir(directory, { recursive: true });
    const selected = await vscode.window.showSaveDialog({
      title: "Export saved dialogue source text", defaultUri: vscode.Uri.file(path.join(directory, "dialogue-source.json")),
      filters: { JSON: ["json"] },
    });
    if (!selected) return;
    const { stdout } = await promisify(execFile)(getServerCommand(), ["dialogue-extract"], {
      cwd: root, timeout: 60000, maxBuffer: 16 * 1024 * 1024, windowsHide: true,
    });
    JSON.parse(stdout);
    await vscode.workspace.fs.createDirectory(vscode.Uri.file(path.dirname(selected.fsPath)));
    await vscode.workspace.fs.writeFile(selected, Buffer.from(stdout));
    await post({ status: "Saved dialogue export to " + selected.fsPath });
  }
  async function installDictionaryExtensions() {
    const items = DICTIONARIES.map(slug => ({
      label: slug.split("-").map(word => word[0].toUpperCase() + word.slice(1)).join(" "),
      description: vscode.extensions.getExtension(SPELL_CHECKER + "-" + slug) ? "Installed" : "",
      id: SPELL_CHECKER + "-" + slug,
    }));
    const selected = await vscode.window.showQuickPick(items, { canPickMany: true, title: "Install language dictionaries" });
    if (!selected?.length) return;
    for (const id of [SPELL_CHECKER, ...selected.map(item => item.id)]) {
      if (!vscode.extensions.getExtension(id)) await vscode.commands.executeCommand("workbench.extensions.installExtension", id);
    }
  }
  async function handle(message) {
    switch (message.action) {
      case "ready": case "reload": return reload();
      case "chooseProject": return selectProject();
      case "openConfig":
        if (project && await exists(project.file)) await vscode.window.showTextDocument(vscode.Uri.file(project.file));
        else throw new Error("Apply project settings to create tua.toml.");
        return;
      case "preview":
        await current();
        return post({ proposedText: (await request({ configText: snapshot.text, values: message.values })).proposedText, status: "Review the proposed configuration." });
      case "apply": return apply(message.values);
      case "newDialogue": return newDialogue();
      case "export": return exportDialogue();
      case "openLocalization": return vscode.commands.executeCommand(COMMANDS.showLocalizationExplorer, vscode.Uri.file(project.file));
      case "previewSettings": return vscode.commands.executeCommand("workbench.action.openSettings", "@ext:solenodontelabs.tua preview");
      case "installSpell":
        if (!vscode.extensions.getExtension(SPELL_CHECKER)) await vscode.commands.executeCommand("workbench.extensions.installExtension", SPELL_CHECKER);
        return post({ spellInstalled: !!vscode.extensions.getExtension(SPELL_CHECKER), status: "Code Spell Checker installation requested." });
      case "installDictionaries":
        await installDictionaryExtensions();
        return post({ spellInstalled: !!vscode.extensions.getExtension(SPELL_CHECKER) });
      case "browseDictionaries": return vscode.commands.executeCommand("workbench.extensions.search", "@publisher:streetsidesoftware code-spell-checker-");
      case "configureSpell": {
        const status = await configureSpelling(project, await savedValues(), message.locales);
        if (vscode.extensions.getExtension(SPELL_CHECKER)) {
          await vscode.commands.executeCommand("cSpell.reload");
        }
        return post({ status });
      }
      case "openVocabulary": {
        const { vocabulary } = spellingPaths(path.dirname(project.file));
        if (!await exists(vocabulary)) throw new Error("Configure project spelling first.");
        return vscode.window.showTextDocument(vscode.Uri.file(vocabulary));
      }
    }
  }

  const command = vscode.commands.registerCommand(COMMANDS.setupDialogue, async requestedUri => {
    if (panel) { panel.reveal(); return; }
    const folders = vscode.workspace.workspaceFolders || [];
    const active = requestedUri instanceof vscode.Uri ? requestedUri : vscode.window.activeTextEditor?.document.uri;
    let uri = active && vscode.workspace.getWorkspaceFolder(active) ? active : undefined;
    if (!uri && folders.length) {
      const folder = folders.length === 1 ? folders[0] : await vscode.window.showWorkspaceFolderPick();
      if (!folder) return;
      uri = vscode.Uri.joinPath(folder.uri, "tua.toml");
    }
    project = undefined;
    try { if (uri) project = await owningConfig(uri, getClient); }
    catch (error) { void vscode.window.showErrorMessage(formatError(error)); }
    panel = vscode.window.createWebviewPanel("tuaDialogueSetup", "Dialogue Setup", vscode.ViewColumn.Active, { enableScripts: true, retainContextWhenHidden: true });
    panel.webview.onDidReceiveMessage(async message => {
      if (pending) return;
      pending = true;
      try { await handle(message); }
      catch (error) { await post({ error: true, status: formatError(error) }); }
      finally { pending = false; await post({ done: true }); }
    });
    panel.onDidDispose(() => { panel = undefined; snapshot = undefined; });
    panel.webview.html = dialogueSetupHtml(panel.webview);
  });
  const create = vscode.commands.registerCommand(COMMANDS.newDialogue, uri => createDialogueFromUri(uri, getClient));
  return vscode.Disposable.from(command, create, { dispose: () => panel?.dispose() });
}

module.exports = { registerDialogueSetup, confined, writeNew, editDialogueFonts };
