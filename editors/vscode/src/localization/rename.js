"use strict";

const vscode = require("vscode");
const { projectLayoutForUri } = require("../editor/project-layout");

async function localizationMetadataSnapshot(getClient, document) {
  if (!vscode.workspace.textDocuments.some(item => item.uri.path.endsWith("/dialogue-localization.json"))) return undefined;
  const layout = await projectLayoutForUri(document.uri, getClient);
  if (!layout) return undefined;
  const uri = vscode.Uri.joinPath(vscode.Uri.file(layout.configDirectory), "dialogue-localization.json");
  const metadata = vscode.workspace.textDocuments.find(item => item.uri.toString() === uri.toString());
  if (!metadata) return undefined;
  return { uri: uri.toString(), version: metadata.version, source: metadata.getText() };
}

// The server reads saved metadata itself. Only an open metadata buffer needs
// editor assistance because it is JSON and outside the language selector.
async function renameWithLocalizationMetadata(getClient, document, position, newName, token, next) {
  const client = getClient();
  if (!client || !vscode.workspace.textDocuments.some(item => item.uri.path.endsWith("/dialogue-localization.json"))) {
    return next(document, position, newName, token);
  }
  const layout = await projectLayoutForUri(document.uri, getClient);
  if (!layout) return next(document, position, newName, token);
  const uri = vscode.Uri.joinPath(vscode.Uri.file(layout.configDirectory), "dialogue-localization.json");
  const metadata = vscode.workspace.textDocuments.find(item => item.uri.toString() === uri.toString());
  if (!metadata) return next(document, position, newName, token);
  const version = metadata.version;
  const result = await client.sendRequest("textDocument/rename", {
    textDocument: client.code2ProtocolConverter.asTextDocumentIdentifier(document),
    position: client.code2ProtocolConverter.asPosition(position),
    newName,
    dialogueMetadata: { uri: uri.toString(), version, source: metadata.getText() },
  }, token);
  if (!result || token.isCancellationRequested) return null;
  const converted = await client.protocol2CodeConverter.asWorkspaceEdit(result, token);
  if (token.isCancellationRequested) return null;
  if (metadata.isClosed || metadata.version !== version || !client.validateWorkspaceEdit(result)) {
    throw new Error("The dialogue localization metadata changed. Retry the rename.");
  }
  return converted;
}

module.exports = { renameWithLocalizationMetadata, localizationMetadataSnapshot };
