"use strict";

const vscode = require("vscode");

function previewGraphRoot(extensionUri) {
  return vscode.Uri.joinPath(extensionUri, "dist", "preview-graph");
}

function previewGraphAssets(webview, extensionUri) {
  if (!extensionUri) return undefined;
  const root = previewGraphRoot(extensionUri);
  const asset = name => webview.asWebviewUri(vscode.Uri.joinPath(root, name)).toString();
  return { script: asset("flow.js"), stylesheet: asset("flow.css") };
}

module.exports = { previewGraphRoot, previewGraphAssets };
