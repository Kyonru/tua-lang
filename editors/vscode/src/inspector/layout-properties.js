"use strict";
const fs = require("node:fs");
const path = require("node:path");
const { validTrial } = require("./connection");

const viewId = "tua.layoutProperties";

function live(entry) {
  return entry?.status === "connected" && entry.session.active &&
    entry.options?.categories.includes("layouts");
}

function token(entry) {
  const sample = entry?.snapshot?.layouts;
  if (live(entry) && sample?.selected && sample.detail?.target) {
    return JSON.stringify([entry.session.id, entry.connectionGeneration, sample.selected, sample.picked]);
  }
}

// The webview receives display names and measured values only. Resolve every
// action against the current session, never a path or command from the page.
function properties(entry) {
  const key = token(entry);
  const sample = entry?.snapshot?.layouts;
  if (!key) return { status: !live(entry) ? "offline" : sample?.picking ? "picking" : "empty" };
  const row = sample.rows.get(sample.selected);
  if (!row) return { status: "empty" };
  const names = [];
  for (let item = row; item && names.length < 24; item = sample.rows.get(item.parent)) {
    names.unshift(item.origin?.name || item.label || item.kind + " #" + item.id);
  }
  const origin = row.origin;
  return {
    key, names, kind: row.kind, paused: entry.paused === true,
    source: origin && path.basename(origin.file) + ":" + origin.line,
    detail: sample.detail, scrollOnly: row.scrollOnly === true, fits: row.fits,
    canApply: entry.canApplyLayout === true,
  };
}

function route(entry, message, action, goTo) {
  const key = token(entry);
  if (!key || message?.key !== key) return;
  const { selected, rows, detail } = entry.snapshot.layouts;
  const origin = rows.get(selected)?.origin;
  switch (message.type) {
    case "trial":
      if (detail.editable && validTrial(message.field, message.value)) {
        return entry.connection?.layout(message.field, selected, message.value);
      }
      break;
    case "source":
      if (origin) return goTo(origin);
      break;
    case "apply":
      if (!entry.canApplyLayout) return;
      // fall through
    case "reset":
    case "guides":
      return action("inspector:" + entry.session.id + ":layouts:" + entry.connectionGeneration, message.type, selected);
  }
}

function propertiesHtml(vscode, web, dir) {
  const asset = file => web.asWebviewUri(vscode.Uri.joinPath(dir, file)).toString();
  return fs.readFileSync(path.join(dir.fsPath, "index.html"), "utf8")
    .replaceAll("{{source}}", web.cspSource)
    .replace("{{css}}", asset("properties.css")).replace("{{js}}", asset("properties.js"));
}

function registerProperties(vscode, context, current, action) {
  let pane, previous, hover;
  function clearHover() {
    hover?.connection?.layout("hover", hover.id, 0);
    hover = undefined;
  }
  function update() {
    if (!pane?.visible) return;
    const model = properties(current());
    if (hover && model.key !== hover.key) clearHover();
    const signature = JSON.stringify(model);
    if (previous === signature) return;
    previous = signature;
    void pane.webview.postMessage(model);
  }
  const provider = vscode.window.registerWebviewViewProvider(viewId, {
    resolveWebviewView(view) {
      pane = view;
      const web = view.webview;
      const dir = vscode.Uri.file(path.join(context.extensionPath, "assets", "layout-properties"));
      web.options = { enableScripts: true, localResourceRoots: [dir] };
      const events = [
        web.onDidReceiveMessage(message => {
          if (view !== pane || !view.visible) return;
          if (message?.type === "ready") {
            previous = undefined;
            update();
            return;
          }
          const entry = current();
          if (!vscode.workspace.isTrusted || !entry) return;
          if (message?.field === "hover" && message.type === "trial" && message.key && token(entry) === message.key && validTrial("hover", message.value)) {
            hover = message.value ? { connection: entry.connection, id: entry.snapshot.layouts.selected, key: message.key } : undefined;
          }
          return route(entry, message, action, origin => vscode.commands.executeCommand("tua.inspector.goToSource", { origin }));
        }),
        view.onDidChangeVisibility(() => {
          if (view.visible) update();
          else clearHover();
        }),
        view.onDidDispose(() => {
          if (view === pane) {
            clearHover();
            pane = undefined;
          }
          for (const event of events) event.dispose();
        }),
      ];
      web.html = propertiesHtml(vscode, web, dir);
    },
  });
  function show(preserveFocus = true) {
    return vscode.commands.executeCommand(viewId + ".focus", { preserveFocus });
  }
  const open = vscode.commands.registerCommand("tua.inspector.properties", () => show(false));
  return {
    update,
    reveal() {
      if (!pane?.visible) void show().then(undefined, () => {});
    },
    dispose() {
      clearHover();
      open.dispose();
      provider.dispose();
    },
  };
}

module.exports = { properties, propertiesHtml, registerProperties, route };
