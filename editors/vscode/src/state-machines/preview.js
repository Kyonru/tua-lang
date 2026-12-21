"use strict";

const vscode = require("vscode");
const { COMMANDS } = require("../constants");
const { isStaleDocumentResponse } = require("../shared/documents");
const { displayUriPath, openLocationMessage } = require("../shared/locations");
const { ensureExperimentalPreviewEnabled } = require("../shared/preview-gate");
const { createVisiblePreviewRefresh } = require("../shared/visible-preview-refresh");
const { previewGraphAssets, previewGraphRoot } = require("../shared/preview-graph/assets");
const {
  stateMachinePreviewErrorHtml,
  stateMachinePreviewHtml,
  stateMachinePreviewLoadingHtml,
} = require("./template");
const { stateMachinePreviewViewModel } = require("./view-model");
const { liveStateMachineSnapshot } = require("./live");

const REFRESH_DELAY_MS = 180;

function registerStateMachinePreviewFeature({
  configurationTarget,
  extensionUri,
  getClient,
  inspector,
  isTuaDocument,
}) {
  let panel;
  let document;
  let renderSequence = 0;
  let liveTarget;

  const render = async ({ reveal = false, position, loading = false } = {}) => {
    const client = getClient();
    if (!panel || !document || !client) {
      return undefined;
    }

    const sequence = ++renderSequence;
    if (loading) {
      panel.webview.html = stateMachinePreviewLoadingHtml(panel.webview, document.uri.toString());
    }

    try {
      const inspection = await inspectStateMachines({ client, document, position });
      if (sequence !== renderSequence || client !== getClient()) {
        return undefined;
      }

      const viewModel = stateMachinePreviewViewModel(document, inspection);
      viewModel.sourceLabel = displayUriPath(document.uri.toString());
      viewModel.runtime = liveStateMachineSnapshot(inspector, liveTarget);
      if (viewModel.machines.length === 0) {
        panel.webview.html = stateMachinePreviewErrorHtml(
          panel.webview,
          document.uri.toString(),
          "No static stateMachine({...}) definitions were found.",
        );
        return undefined;
      }

      panel.webview.html = stateMachinePreviewHtml(panel.webview, viewModel, previewGraphAssets(panel.webview, extensionUri));
      if (reveal) {
        panel.reveal?.(vscode.ViewColumn.Beside, false);
      }
      return viewModel.summary;
    } catch (error) {
      if (sequence !== renderSequence || client !== getClient()) {
        return undefined;
      }

      panel.webview.html = stateMachinePreviewErrorHtml(
        panel.webview,
        document.uri.toString(),
        error instanceof Error ? error.message : String(error),
      );
      return undefined;
    }
  };

  const refresh = createVisiblePreviewRefresh(() => panel, () => render(), REFRESH_DELAY_MS);
  const sendLiveUpdate = () => {
    if (panel && panel.visible !== false && liveTarget) {
      void panel.webview.postMessage({ command: "tua/liveStateMachine", runtime: liveStateMachineSnapshot(inspector, liveTarget) });
    }
  };

  const show = async (target) => {
    if (
      !(await ensureExperimentalPreviewEnabled(
        configurationTarget,
        "Tua state-machine previews",
      ))
    ) {
      return undefined;
    }

    const editor = vscode.window.activeTextEditor;
    const activeDocument =
      editor?.document && isTuaDocument(editor.document) ? editor.document : document;

    if (!activeDocument) {
      vscode.window.showWarningMessage(
        "Open a Tua file with a static stateMachine({...}) definition to preview it.",
      );
      return undefined;
    }

    const client = getClient();
    if (!client) {
      vscode.window.showWarningMessage("The Tua language server is not running.");
      return undefined;
    }

    document = activeDocument;
    liveTarget = target?.runtime;
    refresh.cancel();
    if (!panel) {
      panel = createPanel(async (message) => {
        if (message?.command === "reload") {
          return render({ reveal: true });
        }
        return openLocationMessage(message);
      }, extensionUri);
      panel.onDidDispose?.(() => {
        panel = undefined;
        document = undefined;
        liveTarget = undefined;
        renderSequence += 1;
        refresh.cancel();
      });
      panel.onDidChangeViewState?.(() => {
        if (!refresh.onVisible()) sendLiveUpdate();
      });
    } else {
      panel.reveal?.(vscode.ViewColumn.Beside, false);
    }

    const position =
      target?.uri === document.uri.toString() && target.position
        ? target.position
        : editor?.selection?.active;
    return render({ position, loading: true });
  };

  const command = vscode.commands.registerCommand(COMMANDS.previewStateMachine, show);
  const reload = vscode.commands.registerCommand(COMMANDS.reloadStateMachinePreview, () =>
    render({ reveal: true }),
  );
  const changes = vscode.workspace.onDidChangeTextDocument?.((event) => {
    if (!panel || !document || event?.document?.uri?.toString() !== document.uri.toString()) {
      return;
    }

    refresh.schedule();
  });

  const liveUpdates = inspector?.subscribe(sendLiveUpdate);

  return vscode.Disposable.from(command, reload, changes, liveUpdates || { dispose() {} }, {
    dispose() {
      refresh.cancel();
      renderSequence += 1;
      panel?.dispose?.();
      panel = undefined;
      document = undefined;
      liveTarget = undefined;
    },
  });
}

function createPanel(onMessage, extensionUri) {
  const panel = vscode.window.createWebviewPanel(
    "tuaStateMachinePreview",
    "Tua State Machine Preview",
    vscode.ViewColumn.Beside,
    {
      enableScripts: true,
      retainContextWhenHidden: true,
      localResourceRoots: extensionUri ? [previewGraphRoot(extensionUri)] : [],
    },
  );

  panel.webview.onDidReceiveMessage?.(onMessage);
  return panel;
}

async function inspectStateMachines({ client, document, position }) {
  const params = {
    textDocument: {
      uri: document.uri.toString(),
    },
    kind: "stateMachine",
  };
  if (position) {
    params.position = {
      line: position.line,
      character: position.character,
    };
    params.fallbackToAll = true;
  }

  let response = await freshInspection(client, document, params);
  let items = stateMachineItems(response);

  if (position && items.length === 0 && response?.fallbackApplied !== true) {
    delete params.position;
    response = await freshInspection(client, document, params);
    items = stateMachineItems(response);
  }

  return {
    analysisRevision: response?.analysisRevision,
    documentVersion: response?.documentVersion,
    items,
  };
}

async function freshInspection(client, document, params) {
  let response = await client.sendRequest("tua/inspect", params);

  if (isStaleDocumentResponse(response, document)) {
    response = await client.sendRequest("tua/inspect", params);
  }
  if (isStaleDocumentResponse(response, document)) {
    throw new Error("State-machine inspection is stale. Reload after synchronization.");
  }

  return response;
}

function stateMachineItems(response) {
  return (Array.isArray(response?.items) ? response.items : []).filter(
    (item) => item?.kind === "stateMachine",
  );
}

module.exports = {
  inspectStateMachines,
  registerStateMachinePreviewFeature,
};
