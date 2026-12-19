"use strict";

const vscode = require("vscode");
const { COMMANDS } = require("../constants");
const { activeFileUri, openLocationMessage } = require("../shared/locations");
const { createRenderGate } = require("../shared/render-gate");
const { previewGraphAssets, previewGraphRoot } = require("../shared/preview-graph/assets");
const { moduleGraphViewModel } = require("./view-model");
const {
  moduleGraphErrorHtml,
  moduleGraphHtml,
  moduleGraphLoadingHtml,
} = require("./template");

let graphPanel;
let graphFocus;
const renderGate = createRenderGate();

function registerModuleGraphFeature({ getClient, extensionUri }) {
  const showCommand = vscode.commands.registerCommand(COMMANDS.showModuleGraph, () =>
    showModuleGraph({ getClient, extensionUri, focusUri: activeFileUri(), initialTab: "overview" }),
  );
  const whyCommand = vscode.commands.registerCommand(COMMANDS.whyModuleIncluded, () =>
    showModuleGraph({ getClient, extensionUri, focusUri: activeFileUri(), initialTab: "why" }),
  );

  return vscode.Disposable.from(showCommand, whyCommand, {
    dispose() {
      renderGate.invalidate();
      graphPanel?.dispose?.();
      graphPanel = undefined;
      graphFocus = undefined;
    },
  });
}

async function showModuleGraph({ getClient, extensionUri, focusUri, initialTab }) {
  const client = getClient();

  if (!client) {
    await vscode.window.showWarningMessage("The Tua language server is not running.");
    return;
  }

  graphFocus = { uri: focusUri, initialTab };

  if (graphPanel) {
    graphPanel.reveal?.(vscode.ViewColumn.Beside, false);
  } else {
    graphPanel = vscode.window.createWebviewPanel(
      "tuaModuleGraph",
      "Tua Module Graph",
      vscode.ViewColumn.Beside,
      {
        enableScripts: true,
        retainContextWhenHidden: true,
        localResourceRoots: extensionUri ? [previewGraphRoot(extensionUri)] : [],
      },
    );
    graphPanel.onDidDispose?.(() => {
      renderGate.invalidate();
      graphPanel = undefined;
      graphFocus = undefined;
    });
    graphPanel.webview.onDidReceiveMessage?.((message) =>
      handleGraphMessage(message, { getClient, extensionUri }),
    );
  }

  await renderModuleGraph(graphPanel, client, graphFocus, extensionUri);
}

async function handleGraphMessage(message, { getClient, extensionUri }) {
  if (message?.command === "reload") {
    const client = getClient();

    if (client && graphPanel) {
      await renderModuleGraph(graphPanel, client, graphFocus, extensionUri);
    }
    return;
  }

  await openLocationMessage(message);
}

async function renderModuleGraph(panel, client, focus, extensionUri) {
  const request = renderGate.begin();
  panel.webview.html = moduleGraphLoadingHtml(panel.webview);

  try {
    const response = await client.sendRequest("tua/moduleGraph", null);
    if (!renderGate.isCurrent(request) || graphPanel !== panel) return;
    const viewModel = moduleGraphViewModel(response, focus);

    panel.webview.html = moduleGraphHtml(panel.webview, viewModel, previewGraphAssets(panel.webview, extensionUri));
  } catch (error) {
    if (!renderGate.isCurrent(request) || graphPanel !== panel) return;
    panel.webview.html = moduleGraphErrorHtml(panel.webview, error);
  }
}

module.exports = {
  registerModuleGraphFeature,
};
