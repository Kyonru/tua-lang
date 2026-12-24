"use strict";
const path = require("node:path");
const vscode = require("vscode");
const { normalizeOptions, CATEGORIES } = require("./options");
const { InspectorSessions } = require("./sessions");
const { matchingInstances } = require("../editor/declaration-target");
const { RuntimeOrigins, currentOrigin } = require("./origins");
const { loadSourceMapForGeneratedPath } = require("../editor/source-maps");
const { valueNodes, storeNodes, presentObject } = require("./presentation");
const { layoutGroup, findLayout } = require("./layout");
const GROUPS = [["ecs", "Entities and components", "symbol-struct"], ["states", "State machines", "type-hierarchy"], ["signals", "Signal activity", "radio-tower"], ["pools", "Object pools", "database"], ["stores", "Stores", "symbol-variable"], ["inputs", "Input", "game"], ["behaviors", "Behavior runners", "type-hierarchy"], ["audio", "Audio systems", "unmute"], ["dialogues", "Dialogue players and actions", "comment-discussion"], ["resources", "Resource managers", "file-media"]];
const STATIC_VIEWS = {
  states: { label: "Open static state diagram", description: "Declared transitions", command: "tua.previewStateMachine" },
  signals: { label: "Open static signal graph", description: "Declared events and uses", command: "tua.showSignalGraph" },
  ecs: { label: "Open static ECS explorer", description: "Declared components and systems", command: "tua.showEcsExplorer" },
  pools: { label: "Open static pool explorer", description: "Declared pools and uses", command: "tua.showObjectPoolExplorer" },
  audio: { label: "Open static Audio Workbench", description: "Authored cues, buses, and scenes", command: "tua.showAudioExplorer" },
};

class InspectorTree {
  constructor(sessions) {
    this.sessions = sessions; this.changed = new vscode.EventEmitter();
    this.onDidChangeTreeData = this.changed.event;
  }
  entry() {
    return this.sessions.entries.get(this.selected) || [...this.sessions.entries.values()].find(entry => entry.session.active) || [...this.sessions.entries.values()].at(-1);
  }
  getParent(node) {
    function parentOf(items) {
      for (const item of items) {
        if (item.children?.some(child => child.id === node.id)) return item;
        if (item.children) {
          const parent = parentOf(item.children);
          if (parent) return parent;
        }
      }
    }
    return parentOf(this.getChildren());
  }
  getTreeItem(node) {
    const item = new vscode.TreeItem(node.label, node.expandable || node.children?.length ? (node.expanded ? vscode.TreeItemCollapsibleState.Expanded : vscode.TreeItemCollapsibleState.Collapsed) : vscode.TreeItemCollapsibleState.None);
    item.id = node.id; item.description = node.description;
    item.accessibilityInformation = { label: [node.label, node.description].filter(Boolean).join(", ") };
    item.tooltip = node.tooltip || node.description || node.label;
    if (node.origin) item.contextValue = "tuaRuntimeObject.source";
    if (node.icon) item.iconPath = new vscode.ThemeIcon(node.icon);
    if (node.command) item.command = { command: node.command, title: node.label, ...(node.arguments ? { arguments: node.arguments } : {}) };
    return item;
  }
  getChildren(node) {
    // VS Code can request children before sending the expansion event.
    // Request missing branches here so an empty first sample stays expandable.
    if (node?.expandable && !node.loaded) {
      this.requestLayout?.(node.layoutKey, "open", node.layoutId);
      return [...node.children, { id: node.id + "/pending", label: "Loading children…", icon: "loading" }];
    }
    if (node) return node.children || [];
    const entry = this.entry();
    if (!entry) return [];
    const prefix = `inspector:${entry.session.id}`;
    if (!entry.snapshot) return [{ id: prefix + ":waiting", label: entry.status === "unavailable" ? "Inspection could not start" : "Waiting for runtime connection", description: entry.session.title, icon: "info" }];
    const result = GROUPS.filter(([kind]) => entry.snapshot.objects.some(object => object.kind === kind)).map(([kind, label, icon]) => {
      const objects = entry.snapshot.objects.filter(object => object.kind === kind).sort((a, b) => a.id - b.id);
      return { id: prefix + ":" + kind, label, icon, expanded: true, description: String(objects.length),
        children: objects.map(object => {
          const id = prefix + ":object:" + object.id;
          const origin = object.origin;
          const { summary, children, details } = presentObject(object, id,
            entry.previousSnapshot?.objects.find(previous => previous.kind === kind && previous.id === object.id)?.data);
          if (kind === "ecs") {
            for (const entity of children) {
              for (const component of entity.children || []) {
                const match = /^(.*) #\d+$/.exec(component.label);
                if (!match) continue;
                component.children = [...(component.children || []), {
                  id: component.id + "/static", label: "Find static systems and queries",
                  description: match[1], icon: "type-hierarchy",
                  tooltip: `Show all indexed ECS components named ${match[1]} and their system and query relationships`,
                  command: "tua.showEcsExplorer", arguments: [{ componentName: match[1] }],
                }];
              }
            }
          }
          if (kind === "signals") {
            const recent = children.find(child => child.label === "Recent events");
            for (const event of recent?.children || []) {
              event.icon = "link-external";
              event.command = "tua.showSignalGraph";
              event.arguments = [{ eventName: event.label,
                busName: origin?.name,
                busUri: origin?.path && !origin.generated ? vscode.Uri.file(origin.path).toString() : undefined }];
              event.tooltip += "\nOpen declarations and handlers in the static Signal Graph";
            }
          }
          const name = origin?.name || object.label;
          const duplicate = objects.some(other => other.id !== object.id && (other.origin?.name || other.label) === name);
          if (origin) details.unshift({ id: id + ":source", label: "Creation site", description: `${origin.file}:${origin.line}`, tooltip: `${origin.path}:${origin.line}`, icon: "go-to-file", command: "tua.inspector.goToSource", arguments: [{ origin }] });
          if (STATIC_VIEWS[kind] && origin && !origin.generated) details.push({ id: id + ":static", label: STATIC_VIEWS[kind].label, description: STATIC_VIEWS[kind].description, tooltip: kind === "states" ? "Open the source-derived diagram with this inspected instance overlaid" : "Open the source-derived view; live values remain in this inspector", icon: "type-hierarchy", command: "tua.inspector.openStaticPreview", arguments: [{ origin, kind, ...(kind === "states" ? { runtime: { sessionId: entry.session.id, objectId: object.id } } : {}) }] });
          details.push({ id: id + ":runtimeId", label: "Runtime ID", description: String(object.id) });
          children.push({ id: id + ":details", label: "Details", icon: "info", children: details });
          return { id, label: duplicate ? `${name} #${object.id}` : name, origin,
            description: summary,
            tooltip: origin ? `${origin.name || object.label} (#${object.id})\nCreated at ${origin.path}:${origin.line}${origin.generated ? " (generated Lua; no source mapping available)" : ""}` : `${object.label}\nCreation source unavailable`,
            children };
        }),
      };
    });
    const layouts = layoutGroup(entry, prefix);
    if (layouts) result.unshift(layouts);
    if (!result.length) result.push({ id: prefix + ":empty", label: "No runtime objects yet", description: "Waiting for supported objects", icon: "info" });
    if (entry.snapshot.truncated) result.push({ id: prefix + ":limited", label: "Snapshot limits reached", description: "Large values are abbreviated", icon: "info" });
    return result;
  }
  dispose() { this.changed.dispose(); }
}

function inspectorToolbarState(entry) {
  return { canControl: Boolean(entry?.session.active && entry.connection && entry.status === "connected"), paused: Boolean(entry?.paused) };
}

function registerRuntimeInspector(context, activity) {
  const enabled = () => vscode.workspace.isTrusted && vscode.workspace.getConfiguration("tua").get("runtimeInspector.enabled", false);
  const options = () => { const config = vscode.workspace.getConfiguration("tua"); return normalizeOptions({ categories: config.get("runtimeInspector.categories"), updateInterval: config.get("runtimeInspector.updateInterval", 500), storeHistory: config.get("runtimeInspector.storeHistory", false), dialogueHistory: config.get("runtimeInspector.dialogueHistory", false) }); };
  const origins = new RuntimeOrigins(loadSourceMapForGeneratedPath);
  const sessions = new InspectorSessions({ activity, enabled, options, capture: entry => origins.capture(entry), describeObject: (entry, object) => origins.describe(entry, object),
    assetsDirectory: path.join(context.extensionPath, "assets", "inspector"),
    reportError: message => vscode.window.showWarningMessage(message),
  });
  const tree = new InspectorTree(sessions);
  const edits = require("./layout-edit").layoutEdits(vscode);
  const view = vscode.window.createTreeView("tua.inspector", { treeDataProvider: tree, showCollapseAll: true });
  let toolbarState, lastSelection, revealed;
  async function inspectLayout(target) {
    const players = [...sessions.entries.values()].filter(entry => entry.session.active &&
      entry.status === "connected" && entry.options.categories.includes("layouts"));
    if (!players.length) {
      const choice = await vscode.window.showInformationMessage("No connected player is inspecting layouts. Start a new run to enable it.", "Run with Layout Inspector");
      if (choice) await vscode.commands.executeCommand("tua.runLayoutInspector");
      return;
    }
    const document = await vscode.workspace.openTextDocument(vscode.Uri.file(target.path));
    const version = document.version;
    const results = await Promise.all(players.map(entry => sessions.locate(entry)));
    const choices = [];
    for (const result of results) {
      if (!result) continue;
      for (const item of result.sample.catalogue) {
        if (item.origin?.path !== target.path || item.origin.generated) continue;
        const site = currentOrigin(item.origin, document.getText());
        if (site?.name === target.name && site.line === target.line) {
          choices.push({ label: result.entry.session.title + " · " + target.name + " #" + item.id,
            description: site.file, result, id: item.id });
        }
      }
    }
    const limited = results.some(result => !result || result.sample.searchLimited || result.sample.limited);
    if (!choices.length) return vscode.window.showInformationMessage(limited
      ? "Layout search limited or disconnected. Use Pick in game to select the box."
      : "No visible arranged instance matches. Check source maps and restart after editing.");
    const choice = choices.length === 1 && !limited ? choices[0] : await vscode.window.showQuickPick(choices,
      { placeHolder: limited ? "Partial results · choose an instance" : "Choose a running layout" });
    if (!choice) return;
    const { entry, generation } = choice.result;
    if (document.version !== version || generation !== entry.connectionGeneration || entry.status !== "connected" || !entry.session.active) {
      return vscode.window.showInformationMessage("Source or player changed. Inspect again.");
    }
    if (tree.entry() !== entry) tree.entry()?.connection?.layout("clear");
    tree.selected = entry.session.id;
    lastSelection = undefined;
    await vscode.commands.executeCommand("tua.inspector.focus");
    if (!entry.connection?.layout("select", choice.id)) return vscode.window.showInformationMessage("Player disconnected.");
  }
  function singlePlayer(entry) {
    return ![...sessions.entries.values()].some(other => other !== entry && other.session.active &&
      other.status === "connected" && other.session.cwd === entry.session.cwd && other.options.categories.includes("layouts"));
  }
  async function layoutAction(key, action, id) {
    const entry = tree.entry();
    if (!entry || key !== `inspector:${entry.session.id}:layouts:${entry.connectionGeneration}`) return;
    if (entry.status === "connected" && entry.options.categories.includes("layouts")) {
      if (action === "apply") {
        return edits.apply(() => {
          const sample = entry.snapshot?.layouts;
          if (entry !== tree.entry() || !entry.session.active || entry.status !== "connected" ||
              key !== "inspector:" + entry.session.id + ":layouts:" + entry.connectionGeneration ||
              sample?.selected !== id || !sample.detail?.unique || !singlePlayer(entry)) return;
          return { origin: sample.rows.get(id)?.origin, data: sample.detail };
        });
      }
      if (action === "width") {
        const sample = entry.snapshot?.layouts;
        if (sample?.selected !== id || !sample.detail?.editable) return;
        const value = await vscode.window.showInputBox({ title: "Temporary width", prompt: "Fixed width in pixels for the selected box. Reset restores its sizing mode.",
          value: String(Math.round(sample.detail.target.width)),
          validateInput: text => /^\d+$/.test(text) && Number(text) <= 65535 ? undefined : "Enter a whole number from 0 to 65535." });
        if (value === undefined || entry !== tree.entry() || entry.snapshot?.layouts?.selected !== id ||
          key !== "inspector:" + entry.session.id + ":layouts:" + entry.connectionGeneration) return;
        return entry.connection?.layout("width", id, Number(value));
      }
      if (action === "guides") {
        const mask = entry.snapshot.layouts.guides;
        const labels = ["Parent slot", "Bounds", "Padding", "Gaps", "Anchor", "Clips", "Overflow", "Presented position"];
        const picked = await vscode.window.showQuickPick(labels.map((label, i) => ({
          label, flag: 1 << i, picked: Boolean(mask & (1 << i)),
        })), { title: "Layout guides", canPickMany: true, placeHolder: "Choose overlays for the selected box" });
        if (!picked || entry !== tree.entry() || key !== "inspector:" + entry.session.id + ":layouts:" + entry.connectionGeneration) return;
        id = picked.reduce((bits, option) => bits | option.flag, 0);
      }
      entry.connection?.layout(action, id);
    }
  }
  const properties = require("./layout-properties").registerProperties(vscode, context, () => tree.entry(), layoutAction);
  tree.requestLayout = layoutAction;
  const refresh = (updateTree = true) => {
    const fresh = [...sessions.entries.values()].find(item => item.layouts && !item.focused && item.session.active);
    if (fresh) {
      fresh.focused = true;
      tree.selected = fresh.session.id;
      void vscode.commands.executeCommand("tua.inspector.focus");
    }
    const entry = tree.entry();
    const nextState = inspectorToolbarState(entry);
    if (toolbarState?.canControl !== nextState.canControl) void vscode.commands.executeCommand("setContext", "tua.inspectorCanControl", nextState.canControl);
    if (toolbarState?.paused !== nextState.paused) void vscode.commands.executeCommand("setContext", "tua.inspectorPaused", nextState.paused);
    toolbarState = nextState;
    view.description = entry?.session.title;
    if (entry) {
      const age = entry.received ? Math.floor((Date.now() - entry.received) / 1000) : undefined;
      const status = !enabled() && !entry.layouts ? "Inspection disabled" : !entry.session.active ? "Ended · last snapshot" : entry.paused ? "Updates paused" : entry.status === "connected" ? "Live" : entry.status === "waiting" ? "Connecting" : entry.status;
      view.message = `${status}${age === undefined || (status === "Live" && age < 2) ? "" : ` · updated ${age}s ago`}`;
    } else view.message = enabled() ? (options().categories.length ? "Launch a Tua run to inspect live runtime objects." : "No inspection categories selected. Use Configure Runtime Inspection.") : undefined;
    const sample = entry?.snapshot?.layouts;
    if (entry) {
      const canApply = !!sample?.detail && singlePlayer(entry) && edits.available(sample?.rows.get(sample.selected)?.origin, sample?.detail);
      if (canApply !== entry.canApplyLayout) updateTree = true;
      entry.canApplyLayout = canApply;
    }
    properties.update();
    if (updateTree) tree.changed.fire();
    if (sample && entry.layouts && revealed !== entry) {
      revealed = entry;
      const group = layoutGroup(entry, "inspector:" + entry.session.id);
      void view.reveal(group, { expand: true, focus: false }).then(undefined, () => {});
    }
    const selection = nextState.canControl && sample?.selected
      ? `${entry.session.id}:${entry.connectionGeneration}:${sample.selected}:${sample.picked}` : undefined;
    if (selection && selection !== lastSelection) {
      if (sample.detail?.target) properties.reveal();
      const group = layoutGroup(entry, "inspector:" + entry.session.id);
      const node = findLayout(group, sample.selected);
      if (node) void view.reveal(node, { expand: true, select: true, focus: false }).then(undefined, () => {});
    }
    lastSelection = selection;
  };
  const timer = setInterval(() => { if (view.visible) refresh(false); }, 1000); timer.unref();
  const setEnabled = async value => {
    if (!vscode.workspace.isTrusted) return vscode.window.showWarningMessage("Trust this workspace before enabling runtime inspection.");
    await vscode.workspace.getConfiguration("tua").update("runtimeInspector.enabled", value,
      vscode.workspace.workspaceFolders?.length ? vscode.ConfigurationTarget.Workspace : vscode.ConfigurationTarget.Global);
    if (!value) sessions.disconnectAll();
    refresh();
  };
  const disposables = [tree, view, sessions, edits, properties, sessions.subscribe(refresh),
    vscode.commands.registerCommand("tua.inspector.layout", layoutAction),
    view.onDidChangeVisibility(({ visible }) => {
      const entry = tree.entry();
      if (!visible && entry?.snapshot?.layouts) entry.connection?.layout("clear");
    }),
    view.onDidCollapseElement(({ element }) => {
      if (element.layoutId) layoutAction(element.layoutKey, "close", element.layoutId);
    }),
    vscode.workspace.onDidChangeConfiguration(event => { if (event.affectsConfiguration("tua.runtimeInspector.updateInterval")) sessions.updateInterval(options().updateInterval); if (event.affectsConfiguration("tua.runtimeInspector.categories") || event.affectsConfiguration("tua.runtimeInspector.storeHistory") || event.affectsConfiguration("tua.runtimeInspector.dialogueHistory")) refresh(); if (event.affectsConfiguration("tua.runtimeInspector.enabled")) { if (!enabled()) sessions.disconnectAll(); refresh(); } }),
    vscode.commands.registerCommand("tua.inspector.configure", async () => {
      const current = options();
      const labels = Object.fromEntries(GROUPS.map(([key, label]) => [key, label]));
      labels.layouts = "Layouts · pick and inspect in game";
      const picked = await vscode.window.showQuickPick(CATEGORIES.map(kind => ({ label: labels[kind], kind, picked: current.categories.includes(kind) })), { canPickMany: true, title: "Runtime Inspector categories", placeHolder: "Only selected categories are instrumented in new runs" });
      if (!picked) return;
      const choices = [100, 200, 500, 1000, 2000, 5000, 10000];
      if (!choices.includes(current.updateInterval)) choices.push(current.updateInterval);
      const rate = await vscode.window.showQuickPick(choices.sort((a, b) => a - b).map(value => ({ label: `${value} ms · ${1000 / value} updates/s`, description: value === current.updateInterval ? "Current" : value === 500 ? "Default" : undefined, value })), { title: "Inspector update interval", placeHolder: "Applies to connected players immediately; faster updates cost more" });
      if (!rate) return;
      const history = await vscode.window.showQuickPick([
        { label: "Off", description: "No store history or extra state copies", value: false },
        { label: "On", description: "Keep the latest 20 successful store updates", value: true },
      ], { title: "Store change history", placeHolder: `Currently ${current.storeHistory ? "on" : "off"}; applies to new runs` });
      if (!history) return;
      const dialogueHistory = await vscode.window.showQuickPick([
        { label: "Off", description: "Current dialogue state only", value: false },
        { label: "On", description: "Keep the latest 20 sampled dialogue changes; not a full trace", value: true },
      ], { title: "Dialogue sampled history", placeHolder: `Currently ${current.dialogueHistory ? "on" : "off"}; applies to new runs` });
      if (!dialogueHistory) return;
      const scope = vscode.workspace.workspaceFolders?.length ? vscode.ConfigurationTarget.Workspace : vscode.ConfigurationTarget.Global;
      const config = vscode.workspace.getConfiguration("tua");
      await config.update("runtimeInspector.categories", picked.map(item => item.kind), scope);
      await config.update("runtimeInspector.updateInterval", rate.value, scope);
      await config.update("runtimeInspector.storeHistory", history.value, scope);
      await config.update("runtimeInspector.dialogueHistory", dialogueHistory.value, scope);
      await vscode.window.showInformationMessage("Inspection settings saved. Restart running games to apply categories and histories; update frequency applies immediately.");
    }),
    vscode.commands.registerCommand("tua.inspector.enable", () => setEnabled(true)),
    vscode.commands.registerCommand("tua.inspector.disable", () => setEnabled(false)),
    vscode.commands.registerCommand("tua.inspector.goToSource", async node => {
      if (!node?.origin?.path || !Number.isSafeInteger(node.origin.line) || node.origin.line < 1) return;
      try {
        const document = await vscode.workspace.openTextDocument(vscode.Uri.file(node.origin.path));
        const location = currentOrigin(node.origin, document.getText());
        if (!location) return vscode.window.showWarningMessage("Source changed since launch or the creation site is ambiguous. Run again with one constructor per line.");
        const line = Math.min(location.line - 1, document.lineCount - 1);
        const character = Math.min(node.origin.character || 0, document.lineAt(line).text.length);
        await vscode.window.showTextDocument(document, { preview: true, selection: new vscode.Range(line, character, line, character) });
      } catch { await vscode.window.showInformationMessage("The creation source is no longer available. Start a new run to refresh its location."); }
    }),
    vscode.commands.registerCommand("tua.inspector.openStaticPreview", async node => {
      const origin = node?.origin;
      const view = STATIC_VIEWS[node?.kind];
      if (!view || !origin?.path || origin.generated || !Number.isSafeInteger(origin.line) || origin.line < 1) return;
      try {
        const document = await vscode.workspace.openTextDocument(vscode.Uri.file(origin.path));
        const line = Math.min(origin.line - 1, document.lineCount - 1);
        const character = Math.min(origin.character || 0, document.lineAt(line).text.length);
        await vscode.window.showTextDocument(document, { preview: true, selection: new vscode.Range(line, character, line, character) });
        await vscode.commands.executeCommand(view.command, { uri: document.uri.toString(), position: { line, character }, ...(node.runtime ? { runtime: node.runtime } : {}) });
      } catch { await vscode.window.showInformationMessage("The runtime object's source is no longer available. Start a new run to refresh its location."); }
    }),
    vscode.commands.registerCommand("tua.inspector.forDeclaration", async target => {
      if (!target?.path || !target.kind) return;
      if (target.kind === "layouts" && vscode.workspace.isTrusted) return inspectLayout(target);
      if (!enabled()) {
        const action = await vscode.window.showInformationMessage("Runtime inspection is disabled. Enable it, then start a new Tua run to inspect this declaration.", "Enable Runtime Inspection");
        if (action) await setEnabled(true);
        await vscode.commands.executeCommand("tua.inspector.focus");
        return;
      }
      const matches = matchingInstances(sessions.entries, target);
      if (!matches.length) {
        await vscode.window.showInformationMessage(`No connected instance of ${target.name} matches this source location. Start or restart an inspected run with source maps enabled.`);
        return;
      }
      const selected = matches.length === 1 ? matches[0] : (await vscode.window.showQuickPick(matches.map(match => ({
        label: `${match.entry.session.title} · ${target.name} #${match.object.id}`, description: match.object.origin.file, match,
      })), { placeHolder: "Choose a runtime instance" }))?.match;
      if (!selected) return;
      // Recheck after the picker: the player may have stopped in the meantime.
      if (!matchingInstances(sessions.entries, target).some(match => match.entry === selected.entry && match.object.id === selected.object.id)) return;
      if (tree.entry() !== selected.entry) tree.entry()?.connection?.layout("clear");
      tree.selected = selected.entry.session.id;
      refresh();
      await vscode.commands.executeCommand("tua.inspector.focus");
      const node = tree.getChildren().flatMap(group => group.children || []).find(item => item.id === `inspector:${tree.selected}:object:${selected.object.id}`);
      if (node) await view.reveal(node, { select: true, focus: true, expand: true });
    }),
    vscode.commands.registerCommand("tua.inspector.open", () => vscode.commands.executeCommand("tua.inspector.focus")),
    vscode.commands.registerCommand("tua.inspector.select", async () => {
      const items = [...sessions.entries.values()].map(entry => ({ label: entry.session.title, description: entry.session.active ? entry.status : "Ended", entry }));
      if (!items.length) return vscode.window.showInformationMessage("Enable inspection, then launch a Tua run.");
      const picked = await vscode.window.showQuickPick(items, { placeHolder: "Choose a player to inspect" });
      if (picked) {
        if (tree.entry() !== picked.entry) tree.entry()?.connection?.layout("clear");
        tree.selected = picked.entry.session.id;
        refresh();
      }
    }),
    vscode.commands.registerCommand("tua.inspector.pause", () => sessions.pause(tree.entry()?.session.id, true)),
    vscode.commands.registerCommand("tua.inspector.resume", () => sessions.pause(tree.entry()?.session.id, false)),
    vscode.commands.registerCommand("tua.inspector.refresh", () => sessions.refresh(tree.entry()?.session.id)),
    { dispose() { clearInterval(timer); void vscode.commands.executeCommand("setContext", "tua.inspectorCanControl", false); void vscode.commands.executeCommand("setContext", "tua.inspectorPaused", false); } },
  ];
  refresh();
  return { sessions, dispose: () => vscode.Disposable.from(...disposables).dispose() };
}
module.exports = { InspectorTree, valueNodes, storeNodes, inspectorToolbarState, registerRuntimeInspector };
