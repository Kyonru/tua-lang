"use strict";
const vscode = require("vscode");
const { COMMANDS } = require("../constants");
const { DEFAULT_CONFIGURATIONS, normalizeConfigurations } = require("./run-options");
const SELECTED = "tua.run.selectedConfiguration";
const MODES = { run: COMMANDS.runLoveProject, debug: COMMANDS.debugLoveProject, hotReload: COMMANDS.runLoveProjectWithHotReload, package: COMMANDS.packageGame };

function registerRunConfigurations(context, activity) {
  const changed = new vscode.EventEmitter();
  let configurations = [];
  let error;
  const selected = () => configurations.find(item => item.name === context.workspaceState.get(SELECTED) && item.mode !== "package") ||
    configurations.find(item => item.name === "Development" && item.mode === "run") ||
    configurations.find(item => item.mode === "run") || configurations.find(item => item.mode !== "package") || configurations[0];
  const activeRun = configuration => activity?.sessions.find(session => session.active && !session.groupId && session.configurationName === configuration?.name);
  const updateRunning = () => { void vscode.commands.executeCommand("setContext", "tua.selectedRunActive", Boolean(activeRun(selected()))); };
  const provider = {
    onDidChangeTreeData: changed.event,
    getChildren: () => configurations,
    getTreeItem(configuration) {
      const item = new vscode.TreeItem(configuration.name);
      item.id = configuration.name;
      item.description = configuration.mode === "hotReload" ? "hot reload" : configuration.mode;
      item.iconPath = new vscode.ThemeIcon(configuration === selected() ? "check" : "circle-outline");
      item.contextValue = "tuaRunConfiguration";
      item.command = { command: configuration.mode === "package" ? "tua.run.configuration" : "tua.run.selectConfiguration",
        title: configuration.mode === "package" ? "Package game" : "Select configuration", arguments: [configuration] };
      return item;
    },
  };
  const views = ["tua.run", "tua.debugRun"].map(id =>
    vscode.window.createTreeView(id, { treeDataProvider: provider }));
  const refresh = () => {
    try { configurations = normalizeConfigurations(vscode.workspace.getConfiguration("tua").get("run.configurations", DEFAULT_CONFIGURATIONS)); error = undefined; }
    catch (failure) { configurations = []; error = failure.message; }
    for (const view of views) {
      view.description = selected()?.name;
      view.message = error;
    }
    changed.fire();
    updateRunning();
  };
  const choose = async requested => {
    const picked = requested ? configurations.find(item => item.name === requested.name) : await vscode.window.showQuickPick(
      configurations.filter(item => item.mode !== "package").map(item => ({ ...item, label: item.name, description: item.mode, picked: item === selected() })),
      { title: "Tua run configuration", placeHolder: "Choose the action for the Run button" },
    );
    if (picked && picked.mode !== "package") { await context.workspaceState.update(SELECTED, picked.name); refresh(); }
    return picked;
  };
  const run = async requested => {
    const configuration = requested?.mode === "package" ? configurations.find(item => item.name === requested.name) : requested ? await choose(requested) : selected();
    if (!configuration) return vscode.window.showWarningMessage(error || "Choose a Tua run configuration first.");
    const running = activeRun(configuration);
    if (running) return vscode.commands.executeCommand("tua.activity.stop", { id: running.id });
    if (configuration.mode === "task") {
      const folder = vscode.window.activeTextEditor && vscode.workspace.getWorkspaceFolder(vscode.window.activeTextEditor.document.uri);
      const matches = (await vscode.tasks.fetchTasks()).filter(task =>
        task.name === configuration.task && (task.scope === vscode.TaskScope.Workspace ||
          (task.scope?.uri && (!folder || task.scope.uri.toString() === folder.uri.toString()))));
      if (matches.length !== 1) {
        return vscode.window.showErrorMessage(`Expected one workspace task named "${configuration.task}", found ${matches.length}.`);
      }
      return vscode.tasks.executeTask(matches[0]);
    }
    if (vscode.workspace.getConfiguration("tua").get("console.reveal", "launch") === "launch") await vscode.commands.executeCommand("tua.console.open");
    return vscode.commands.executeCommand(MODES[configuration.mode], { console: true, title: configuration.name, configurationName: configuration.name, ...(configuration.instances ? { instances: configuration.instances } : {}), ...(configuration.mode === "package" ? { target: configuration.packageTarget } : {}) });
  };
  refresh();
  return vscode.Disposable.from(changed, ...views,
    activity?.subscribe(updateRunning) || { dispose() {} },
    vscode.commands.registerCommand("tua.run.stopSelected", () => {
      const running = activeRun(selected());
      if (running) return vscode.commands.executeCommand("tua.activity.stop", { id: running.id });
    }),
    vscode.commands.registerCommand("tua.run.select", () => choose()),
    vscode.commands.registerCommand("tua.run.selectConfiguration", requested => choose(requested)),
    vscode.commands.registerCommand("tua.run.selected", () => run()),
    vscode.commands.registerCommand("tua.run.configuration", run),
    vscode.commands.registerCommand("tua.run.configure", () => vscode.commands.executeCommand("workbench.action.openSettings", "tua.run.configurations")),
    vscode.commands.registerCommand(COMMANDS.showRunOptions, () => vscode.commands.executeCommand("tua.debugRun.focus")),
    vscode.workspace.onDidChangeConfiguration(event => { if (event.affectsConfiguration("tua.run.configurations")) refresh(); }),
  );
}

module.exports = { registerRunConfigurations };
