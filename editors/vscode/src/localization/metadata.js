"use strict";

const path = require("node:path");
const fs = require("node:fs/promises");
const vscode = require("vscode");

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

function voiceAssociationProposal(store, id, locale, asset) {
  const existing = { ...(Object.hasOwn(store.associations, id) ? store.associations[id] : {}) };
  if (asset) Object.defineProperty(existing, locale, { value: asset, enumerable: true, configurable: true, writable: true });
  else delete existing[locale];
  const associations = { ...store.associations, [id]: existing };
  if (!Object.keys(existing).length) delete associations[id];
  return { uri: store.uri.toString(), source: store.source,
    proposedText: JSON.stringify({ ...store.data, schemaVersion: 1, associations, reviewed: store.reviewed }, null, 2) + "\n" };
}

module.exports = { readMetadata, applyProposals, inside, voiceAssociationProposal };
