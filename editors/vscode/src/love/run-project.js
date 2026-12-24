"use strict";

const childProcess = require("child_process");
const { createHash, randomInt, randomBytes } = require("node:crypto");
const fs = require("fs");
const path = require("path");
const vscode = require("vscode");
const { normalizeInstances } = require("../workspace/run-options");
const { COMMANDS } = require("../constants");
const {
  projectLayoutForUri,
  projectLayoutForWorkspaceRoot,
} = require("../editor/project-layout");
const { loadSourceMapsFromDirectory, remapTracebackLine } = require("../editor/source-maps");
const { runtimeOutputLocation, captureSourceStamps, sourceStampFor, retainStableSourceMaps } = require("../workspace/runtime-output-location");
const { OutputLines } = require("../workspace/output-lines");
const { PrintCapture } = require("../workspace/print-capture");
const { DevSourceMaps } = require("../workspace/dev-source-maps");
const { parseStructuredLog } = require("../workspace/structured-log");
const { runtimeLogEnvironment } = require("../workspace/runtime-log-settings");
const { formatError } = require("../shared/errors");
const { activeFileUri } = require("../shared/locations");
const { ProfileCapture } = require("../profiler/capture");
const { exportCpuProfile, showProfile } = require("../profiler/view");
const { createReplayLauncher } = require("../profiler/launcher");
const { createConsoleLauncher } = require("../inspector/launcher");

const TASK_TYPE = "tua";
const TASK_NAME = "Run LOVE Project";
const RUNNING_CONTEXT = "tua.loveProjectRunning";
const PROFILE_CONTEXT = "tua.loveProfileCapturing";

function registerLoveProjectRunner({ appendOutputLine, getClient, getServerCommand, activity, inspector, extensionPath }) {
  const activeExecutions = new Set();
  const terminals = new Set();
  const activeRunIds = new Map();
  const pendingRunIds = new Set();
  const runIdsByConfiguration = new Map();
  const endedTasks = new WeakSet();
  const endedProcesses = new WeakSet();
  let nextRun = 0;
  let shuttingDown = false;
  let lastRun = {};
  let currentCapture;
  let lastReplay;
  let lastCpuProfile, layoutBaseline, comparisonPanel, comparing = false;
  const disposables = [
    vscode.commands.registerCommand("tua.compareLayouts", async () => {
      if (!vscode.workspace.isTrusted) return vscode.window.showWarningMessage("Trust the workspace to run a layout scenario.");
      const layout = await activeProjectLayout(getClient);
      if (!layout) return vscode.window.showWarningMessage(projectSelectionMessage("comparing layouts in"));
      const cwd = layout.configDirectory;
      if (!["lua", "json"].every(ext => fs.existsSync(path.join(cwd, "tests", "layout-preview." + ext)))) {
        return vscode.window.showInformationMessage("Add tests/layout-preview.json and tests/layout-preview.lua. The Moonpost example includes both.");
      }
      if (comparing || shuttingDown) return;
      const { captureLayouts, captureHtml, compareLayouts, prepareComparison, dirtyInputs } = require("../inspector/layout-captures");
      try {
        comparing = true;
        const mode = await prepareComparison(vscode, layout);
        if (!mode || shuttingDown || !vscode.workspace.isTrusted) return;
        const captures = await vscode.window.withProgress({
          location: vscode.ProgressLocation.Notification, title: "Comparing layouts", cancellable: true,
        }, async (progress, token) => {
          const controller = new AbortController();
          const cancel = token.onCancellationRequested(() => controller.abort());
          try {
            return await captureLayouts({ cwd, outputDirectory: layout.outputDirectory, loveCommand: configuredLoveCommand(),
              tuaCommand: getServerCommand?.() || "tua", assetsDirectory: path.join(extensionPath, "assets", "inspector"),
              signal: controller.signal, progress: message => progress.report({ message }) });
          } finally { cancel.dispose(); }
        });
        if (shuttingDown) return;
        if (!comparisonPanel) {
          comparisonPanel = vscode.window.createWebviewPanel("tua.layoutComparison", "Layout comparison", vscode.ViewColumn.Beside,
            { enableScripts: false, localResourceRoots: [] });
          comparisonPanel.onDidDispose(() => { comparisonPanel = undefined; });
        } else {
          comparisonPanel.reveal(comparisonPanel.viewColumn);
        }
        const changes = layoutBaseline?.cwd === cwd ? compareLayouts(layoutBaseline.views, captures) : undefined;
        const savedOnly = mode === "disk" || dirtyInputs(vscode.workspace, layout).length > 0;
        comparisonPanel.webview.html = captureHtml(captures, changes, savedOnly);
        if (!changes) layoutBaseline = { cwd, views: captures.map(({ frame, ...facts }) => facts) };
      } catch (error) {
        if (error.name !== "AbortError") await vscode.window.showErrorMessage("Layout comparison failed. " + error.message.slice(0, 500));
      } finally { comparing = false; }
    }),
    vscode.commands.registerCommand("tua.runLayoutInspector", () =>
      runLoveProject({ getClient, getServerCommand, layouts: true }),
    ),
    vscode.commands.registerCommand(COMMANDS.runLoveProject, presentation =>
      runLoveProject({ getClient, getServerCommand, showConsole: presentation?.console === true, instances: presentation?.instances, title: presentation?.title, configurationName: presentation?.configurationName }),
    ),
    vscode.commands.registerCommand(COMMANDS.restartLoveProject, () =>
      runLoveProject({ getClient, getServerCommand, ...lastRun, restart: true }),
    ),
    vscode.commands.registerCommand(COMMANDS.stopLoveProject, () => stopLoveProject()),
    vscode.commands.registerCommand(COMMANDS.profileLoveProject, async () => {
      if (currentCapture && !currentCapture.completed) {
        vscode.window.showInformationMessage("A LÖVE performance capture is already running. Stop it before starting another.");
        return;
      }
      const choice = await vscode.window.showQuickPick([
        { label: "10 seconds", duration: 10 },
        { label: "30 seconds", duration: 30 },
        { label: "Until stopped", duration: 0 },
      ], { title: "Profile LÖVE Game", placeHolder: "Choose a short capture duration" });
      if (!choice) return;
      const categories = await vscode.window.showQuickPick([
        { label: "ECS systems", category: "ecs" },
        { label: "Behavior trees", category: "behaviors" },
        { label: "Signals", category: "signals" },
        { label: "Audio systems", category: "audio" },
        { label: "Asset and shader creation", category: "assets" },
        { label: "Record keyboard and mouse input for replay", recordInput: true },
      ], { title: "Optional named traces", placeHolder: "Select boundaries to time, or continue with none", canPickMany: true });
      if (!categories) return;
      const budgetText = await vscode.window.showInputBox({ title: "Frame budget", prompt: "Milliseconds per frame to mark as a spike", value: "16.67",
        validateInput: value => Number.isFinite(Number(value)) && Number(value) > 0 && Number(value) <= 1000 ? undefined : "Enter a number between 0 and 1000 ms." });
      if (budgetText === undefined) return;
      await runLoveProject({ getClient, getServerCommand, profileDuration: choice.duration, budgetMs: Number(budgetText),
        traceCategories: categories.filter(item => item.category).map(item => item.category),
        inputSeed: categories.some(item => item.recordInput) ? randomInt(1, 2147483647) : undefined,
        title: "Profile LOVE Project", showConsole: true });
    }),
    vscode.commands.registerCommand(COMMANDS.stopLoveProfile, () => {
      if (!currentCapture || currentCapture.completed) return vscode.window.showInformationMessage("No LÖVE performance capture is running.");
      currentCapture.stop();
      return vscode.window.showInformationMessage("Capture stop requested. The game will keep running.");
    }),
    vscode.commands.registerCommand(COMMANDS.replayLoveInput, async () => {
      if (!lastReplay) return vscode.window.showInformationMessage("Record keyboard or mouse input in a LÖVE performance capture first.");
      return runLoveProject({ getClient, getServerCommand, replayInput: lastReplay,
        title: "Replay LOVE Input", showConsole: true });
    }),
    vscode.commands.registerCommand(COMMANDS.saveCpuProfile, () => exportCpuProfile(lastCpuProfile)),
  ];

  void setRunningContext(false);
  void vscode.commands.executeCommand("setContext", PROFILE_CONTEXT, false);

  if (vscode.tasks?.onDidEndTask) {
    disposables.push(
      vscode.tasks.onDidEndTask((event) => {
        endedTasks.add(event.execution);
        activeRunIds.delete(event.execution);
        if (activeExecutions.delete(event.execution)) {
          void setRunningContext(activeExecutions.size > 0);
        }
      }),
    );
  }

  if (vscode.tasks?.onDidEndTaskProcess) {
    disposables.push(
      vscode.tasks.onDidEndTaskProcess((event) => {
        endedProcesses.add(event.execution);
        if (activeExecutions.delete(event.execution)) {
          void setRunningContext(activeExecutions.size > 0);
        }
      }),
    );
  }

  async function runLoveProject(options) {
    if (shuttingDown) return undefined;
    if (!vscode.workspace.isTrusted) {
      vscode.window.showWarningMessage("Trust this workspace before running LOVE project tasks.");
      return undefined;
    }

    if (!vscode.tasks?.executeTask) {
      vscode.window.showErrorMessage("This VS Code version does not support task execution.");
      return undefined;
    }

    const layout = options.projectRoot ? await projectLayoutForWorkspaceRoot(options.projectRoot, options.getClient) : await activeProjectLayout(options.getClient);
    if (shuttingDown) return undefined;
    if (!layout) {
      vscode.window.showWarningMessage(projectSelectionMessage("running"));
      return undefined;
    }
    if (options.replayInput && options.replayInput.projectRoot !== layout.configDirectory) {
      vscode.window.showWarningMessage("Open a file from the recorded Tua project before replaying its input.");
      return undefined;
    }

    let instances;
    try { instances = options.instances === undefined ? undefined : normalizeInstances(options.instances); }
    catch (error) { vscode.window.showErrorMessage(error.message); return undefined; }
    if (options.restart) await stopActiveRuns();
    if (shuttingDown) return undefined;
    lastRun = { layouts: options.layouts, configurationName: options.configurationName, instances, title: options.title, showConsole: options.showConsole };

    const capture = options.profileDuration === undefined ? undefined : new ProfileCapture({
      durationSeconds: options.profileDuration,
      budgetMs: options.budgetMs,
      traceCategories: options.traceCategories,
      inputSeed: options.inputSeed,
      context: { target: layout.target },
      assetsDirectory: path.join(extensionPath, "assets", "profiler"),
      onReport: model => {
        appendOutputLine?.(`[tua] Performance capture ready: ${model.frameCount} frames, ${model.sampleCount} CPU samples.`);
        lastCpuProfile = model;
        if (model.recordedInput && model.recordedInput.dropped === 0) {
          lastReplay = { projectRoot: layout.configDirectory, recording: model.recordedInput };
        }
        showProfile(model, lastReplay ? () => vscode.commands.executeCommand(COMMANDS.replayLoveInput) : undefined);
      },
      onError: error => { appendOutputLine?.(`[tua] Performance capture unavailable: ${error.message}`); void vscode.window.showWarningMessage(`Tua performance capture unavailable: ${error.message}`); },
      onDone: () => {
        if (currentCapture === capture) {
          currentCapture = undefined;
          void vscode.commands.executeCommand("setContext", PROFILE_CONTEXT, false);
        }
      },
    });
    if (capture) {
      currentCapture = capture;
      void vscode.commands.executeCommand("setContext", PROFILE_CONTEXT, true);
    }

    const loveCommand = configuredLoveCommand();
    const tuaCommand = options.getServerCommand?.() || "tua";
    const runKey = runTerminalKey({
      projectRoot: layout.configDirectory,
      outputDirectory: layout.outputDirectory,
      configurationName: options.configurationName,
      instances,
      title: options.title,
      showConsole: options.showConsole,
      loveCommand,
      tuaCommand,
      inspectorEnabled: options.layouts || inspector?.enabled(),
      profileDuration: options.profileDuration,
      budgetMs: options.budgetMs,
      traceCategories: options.traceCategories,
      inputSeed: options.inputSeed,
      replay: Boolean(options.replayInput),
    });
    let runIds = runIdsByConfiguration.get(runKey);
    if (!runIds) {
      runIds = [];
      runIdsByConfiguration.set(runKey, runIds);
    }
    const busyRunIds = new Set([...pendingRunIds, ...activeRunIds.values()]);
    let runId = runIds.find(id => !busyRunIds.has(id));
    if (!runId) {
      runId = runIds.length === 0 ? runKey : `${runKey}-${++nextRun}`;
      runIds.push(runId);
    }
    const task = createLoveProjectTask({
      onCreateTerminal(terminal) {
        terminals.add(terminal);
        const session = terminal.session;
        if (session && options.profileDuration === undefined && !options.replayInput) {
          session.restart = async () => {
            if (session.active) await session.stop?.();
            return runLoveProject({ ...options, instances, projectRoot: layout.configDirectory, restart: false });
          };
        }
        terminal.onDidClose(() => terminals.delete(terminal));
        if (shuttingDown) void terminal.close();
      },
      configurationName: options.configurationName,
      runId,
      instances,
      title: options.title,
      showConsole: options.showConsole,
      activity,
      inspector: options.layouts && inspector ? {
        launch: (session, directory) => inspector.launch(session, directory, true),
      } : inspector,
      capture,
      replay: options.replayInput,
      replayInputPath: path.join(extensionPath, "assets", "profiler", "input.lua"),
      appendOutputLine,
      layout,
      loveCommand,
      tuaCommand,
    });
    pendingRunIds.add(runId);

    let execution;
    try { execution = await vscode.tasks.executeTask(task); }
    catch (error) { capture?.finish(); throw error; }
    finally { pendingRunIds.delete(runId); }
    if (shuttingDown) { execution.terminate(); return undefined; }
    if (!endedTasks.has(execution)) activeRunIds.set(execution, runId);
    if (!endedTasks.has(execution) && !endedProcesses.has(execution)) activeExecutions.add(execution);
    await setRunningContext(activeExecutions.size > 0);

    return {
      outputDirectory: layout.outputDirectory,
      taskName: task.name,
      workspaceRoot: layout.configDirectory,
    };
  }

  async function stopLoveProject() {
    if (activeExecutions.size === 0 && terminals.size === 0) {
      await setRunningContext(false);
      vscode.window.showInformationMessage("No Tua LOVE project is currently running.");
      return false;
    }

    await stopActiveRuns();
    await setRunningContext(false);
    return true;
  }

  async function stopActiveRuns() {
    // Task termination is asynchronous. Stop owned terminals directly and wait
    // for child exit before restarting or disposing inspector launch files.
    const closing = [...terminals].map(terminal => terminal.close());
    for (const execution of activeExecutions) execution.terminate();
    activeExecutions.clear();
    await Promise.all(closing);
  }

  async function shutdown() {
    shuttingDown = true;
    comparisonPanel?.dispose();
    await stopActiveRuns();
  }

  const disposable = vscode.Disposable.from(...disposables, { dispose() {
    void shutdown();
    activeRunIds.clear();
    pendingRunIds.clear();
    runIdsByConfiguration.clear();
    void vscode.commands.executeCommand("setContext", PROFILE_CONTEXT, false);
  } });
  return { shutdown, dispose: () => disposable.dispose() };
}

function runTerminalKey(configuration) {
  return createHash("sha256").update(JSON.stringify(configuration)).digest("hex").slice(0, 16);
}

function createLoveProjectTask({ onCreateTerminal, appendOutputLine, layout, loveCommand, tuaCommand, activity, showConsole = false, instances, title = TASK_NAME, runId, configurationName, inspector, capture, replay, replayInputPath }) {
  const terminalOptions = {
    activity,
    inspector,
    capture,
    replay,
    replayInputPath,
    title,
    configurationName,
    instances,
    appendOutputLine,
    cwd: layout.configDirectory,
    loveCommand,
    outputDirectory: layout.outputDirectory,
    tuaCommand,
  };
  const execution = new vscode.CustomExecution(
    async () => {
      const terminal = new LoveProjectTerminal(terminalOptions);
      onCreateTerminal?.(terminal);
      return terminal;
    },
  );
  const task = new vscode.Task(
    {
      type: TASK_TYPE,
      command: "runLoveProject",
      projectRoot: layout.configDirectory,
      ...(runId === undefined ? {} : { runId }),
    },
    vscode.TaskScope.Workspace,
    title,
    "Tua",
    execution,
    [],
  );

  task.detail = `Build ${layout.configDirectory} and run LOVE from ${layout.outputDirectory}.`;
  task.presentationOptions = {
    clear: false,
    focus: !showConsole,
    panel: vscode.TaskPanelKind?.Dedicated,
    reveal: showConsole ? vscode.TaskRevealKind?.Never : vscode.TaskRevealKind?.Always,
  };

  if (vscode.TaskGroup?.Build) {
    task.group = vscode.TaskGroup.Build;
  }

  return task;
}

async function activeProjectLayout(getClient) {
  const uri = activeFileUri();
  if (uri) {
    const layout = await projectLayoutForUri(vscode.Uri.parse(uri), getClient);
    if (layout) {
      return layout;
    }
  }

  const workspaceFolders = (vscode.workspace.workspaceFolders || []).filter(
    (folder) => folder.uri?.scheme === "file",
  );
  if (workspaceFolders.length !== 1) {
    return undefined;
  }

  return projectLayoutForWorkspaceRoot(workspaceFolders[0].uri.fsPath, getClient);
}

function projectSelectionMessage(action) {
  const workspaceFolders = (vscode.workspace.workspaceFolders || []).filter(
    (folder) => folder.uri?.scheme === "file",
  );

  return workspaceFolders.length > 1
    ? `Open a file from the Tua project you want to use before ${action} LOVE.`
    : `Open a Tua project workspace before ${action} LOVE.`;
}

function configuredLoveCommand() {
  const configured = vscode.workspace.getConfiguration("tua").get("love.command", "love");
  const command = typeof configured === "string" && configured.trim() ? configured.trim() : "love";

  return resolveLoveCommand(command);
}

function resolveLoveCommand(command, options = {}) {
  const platform = options.platform || process.platform;
  const env = options.env || process.env;
  const fileExists = options.fileExists || executableFileExists;

  if (!isDefaultLoveCommand(command, platform)) {
    return command;
  }

  if (commandExistsOnPath(command, env, platform, fileExists)) {
    return command;
  }

  return (options.commonCommands || commonLoveCommands(platform)).find(fileExists) || command;
}

class LoveProjectTerminal {
  constructor({ appendOutputLine, cwd, loveCommand, outputDirectory, tuaCommand, activity, kind = "run", title, instances, args = [], groupId, configurationName, inspector, capture, replay, replayInputPath }) {
    this.closeEmitter = new vscode.EventEmitter();
    this.writeEmitter = new vscode.EventEmitter();
    this.onDidClose = this.closeEmitter.event;
    this.onDidWrite = this.writeEmitter.event;
    this.appendOutputLine = appendOutputLine;
    this.cwd = cwd;
    this.loveCommand = loveCommand;
    this.outputDirectory = outputDirectory;
    this.tuaCommand = tuaCommand;
    this.activeProcess = undefined;
    this.instances = instances;
    this.args = args;
    this.children = [];
    this.title = title;
    this.kind = kind;
    this.finished = false;
    this.outputLines = Object.fromEntries(["stdout", "stderr"].map(stream => [stream, new OutputLines(line => this.writeProcessLine(line, stream))]));
    this.sourceMaps = [];
    this.sourceStamps = new Map();
    this.devSourceMaps = kind === "dev" ? new DevSourceMaps(cwd, outputDirectory) : undefined;
    this.activity = activity;
    this.inspector = inspector;
    this.capture = capture;
    this.replay = replay;
    this.replayInputPath = replayInputPath;
    this.session = activity?.begin({ cwd, kind, title, configurationName, ...(groupId ? { groupId } : {}) });
    if (this.session) this.session.stop = () => this.close();
  }

  open() {
    if (!this.stopped && !this.finished) void this.run();
  }

  close() {
    if (this.closing) return this.closing;
    this.stopped = true;
    this.killActiveProcess();
    const children = this.children.map(child => child.close());
    // Give cooperative shutdown a chance, but do not leave detached games
    // behind when the editor reloads. Never delete launch files on this timer.
    const deadline = this.activeProcess ? setTimeout(() => this.killActiveProcess("SIGKILL"), 1000) : undefined;
    deadline?.unref();
    if (!this.activeProcess && !children.length) this.finish(1);
    this.closing = Promise.all([this.processCompletion, ...children]).then(() => {
      clearTimeout(deadline);
      this.finish(1);
    });
    return this.closing;
  }

  async run() {
    this.writeLine(`[tua] Building project in ${this.cwd}`);
    const buildCode = await this.runProcess(this.tuaCommand, ["build"]);

    if (this.finished || this.stopped) {
      return;
    }

    if (buildCode !== 0) {
      this.writeLine(`[tua] Build failed with exit code ${buildCode}.`);
      this.finish(buildCode);
      return;
    }

    if (this.instances) {
      const code = await this.runInstances();
      if (!this.finished) this.finish(code);
      return;
    }
    await this.runGame();
  }

  async runInstances() {
    // Build once, then give every player a process and an independently filterable console session.
    this.activity?.update(this.session, "running");
    this.children = this.instances.map(instance => new LoveProjectTerminal({
      appendOutputLine: line => this.appendOutputLine?.(`[${instance.name}] ${line}`),
      cwd: this.cwd, loveCommand: this.loveCommand, outputDirectory: this.outputDirectory,
      tuaCommand: this.tuaCommand, activity: this.activity, inspector: this.inspector,
      kind: this.kind, title: `${this.title}: ${instance.name}`, args: instance.args, groupId: this.session?.id,
    }));
    for (const [index, child] of this.children.entries()) {
      child.onDidWrite(text => this.writeEmitter.fire(`[${this.instances[index].name}] ${text}`));
    }
    const codes = await Promise.all(this.children.map(child => child.runGame()));
    if (this.children.every(child => child.stopped)) this.stopped = true;
    return codes.find((code, index) => code !== 0 && !this.children[index].stopped) || 0;
  }

  async runGame() {
    this.sourceMaps = this.loadSourceMaps();
    this.writeLine(`[tua] Starting LOVE from ${this.outputDirectory}`);
    let launchDirectory;
    try {
      this.replayLauncher = this.replay ? createReplayLauncher(this.outputDirectory, this.replayInputPath, this.replay.recording) : undefined;
      launchDirectory = this.capture?.launch(this.outputDirectory) || this.replayLauncher?.directory || await this.inspector?.launch(this.session, this.outputDirectory, false, this.devSourceMaps);
      const settings = vscode.workspace.getConfiguration("tua", vscode.Uri?.file?.(this.cwd));
      const liveOutput = settings.get("console.liveOutput", true);
      if (liveOutput && !launchDirectory && fs.existsSync(path.join(this.outputDirectory, "main.lua"))) {
        try {
          this.consoleLauncher = createConsoleLauncher(this.outputDirectory);
          launchDirectory = this.consoleLauncher.directory;
        } catch (error) {
          this.writeLine(`[tua] Live console launch unavailable: ${formatError(error)}. Running the original build.`);
        }
      }
      const mirrored = launchDirectory && !this.capture && !this.replayLauncher;
      if (mirrored && settings.get("console.printSource", false)) {
        this.printToken = randomBytes(12).toString("hex");
        this.outputLines.stdout = new PrintCapture(this.printToken, (line, location) =>
          this.writeProcessLine(line, "stdout", location || {}));
      }
      launchDirectory ||= this.outputDirectory;
    } catch (error) {
      this.writeLine(`[tua] Performance capture could not start: ${formatError(error)}`);
      this.finish(1);
      return 1;
    }
    if (this.finished || this.stopped) return 1;
    const loveCode = await this.runProcess(this.loveCommand, [launchDirectory, ...this.args], {
      onStart: () => this.activity?.update(this.session, "running"),
      env: { ...process.env, ...runtimeLogEnvironment(this.cwd), ...(this.kind === "dev" ? { TUA_DEV_SOURCE_MAPS: "1" } : {}), TUA_CONSOLE_PRINT_TOKEN: this.printToken || "" },
    });

    if (!this.finished) {
      this.finish(loveCode);
    }
    return loveCode;
  }

  runProcess(command, args, { onStart, env = process.env } = {}) {
    this.writeLine(`$ ${formatCommand(command, args)}`);

    return this.processCompletion = new Promise((resolve) => {
      let settled = false;
      let child;

      const settle = (code) => {
        if (settled) {
          return;
        }

        settled = true;
        this.flushOutputLine();
        if (this.activeProcess === child) {
          this.activeProcess = undefined;
        }
        resolve(code);
      };

      try {
        child = childProcess.spawn(command, args, {
          cwd: this.cwd,
          env,
          stdio: ["ignore", "pipe", "pipe"],
          windowsHide: true,
          detached: process.platform !== "win32",
        });
      } catch (error) {
        this.writeLine(`[tua] Failed to start ${command}: ${formatError(error)}`);
        settle(1);
        return;
      }

      this.activeProcess = child;
      child.once("spawn", () => onStart?.());
      child.stdout.on("data", (chunk) => this.writeProcessOutput(chunk));
      child.stderr.on("data", (chunk) => this.writeProcessOutput(chunk, "stderr"));
      child.once("error", (error) => {
        this.writeLine(`[tua] ${command} failed: ${formatError(error)}`);
        const hint = missingExecutableHint(command, error);
        if (hint) {
          this.writeLine(`[tua] ${hint}`);
        }
      });
      child.once("close", (code, signal) => {
        if (signal) {
          if (this.session) this.session.signal = signal;
          settle(1);
          return;
        }

        settle(Number.isInteger(code) ? code : 1);
      });
    });
  }

  writeProcessOutput(chunk, stream = "stdout") {
    if (this.finished) {
      return;
    }

    this.outputLines[stream].write(chunk);
  }

  flushOutputLine() {
    for (const reader of Object.values(this.outputLines)) reader.finish();
  }

  writeProcessLine(line, stream = "stdout", metadata = {}) {
    if (stream === "stdout" && this.devSourceMaps?.accept(line)) return;
    if (this.kind === "dev" && stream === "stdout") {
      const applying = line.match(/^\[tua dev\] applying source generation (\d+)$/);
      if (applying && Number(applying[1]) > (this.devMapGeneration || 0)) this.suspendDevSourceMaps();
    }
    this.activity?.line(this.session, line);
    this.writeTerminalLine(line);
    const record = parseStructuredLog(line);
    const mapInput = metadata.source ? line + " " + metadata.source : line;
    const maps = this.devSourceMaps?.mapsFor(mapInput, this.sourceMaps) || this.sourceMaps;
    const location = runtimeOutputLocation(line, this.cwd, maps, metadata.source, metadata.line, record);
    const mapped = record !== undefined ? (location && record?.source ?
      `${location.path}:${location.line + 1} (generated ${record.source}:${record.line})` : undefined) :
      maps.length ? remapTracebackLine(line, maps) : undefined;
    this.activity?.output(this.session, line, { stream, location, record,
      sourceStamp: sourceStampFor(location, this.sourceStamps),
      module: this.session?.phase === "building" ? "build" : undefined, ...metadata });
    if (mapped) for (const mappedLine of mapped.split("\n")) this.writeLine(`[tua] ${mappedLine}`, false);
  }

  suspendDevSourceMaps() {
    this.devTrustedMaps ??= this.sourceMaps;
    this.sourceMaps = [];
    this.sourceStamps = new Map();
  }

  reconcileDevSourceMaps(generation) {
    const previous = this.devTrustedMaps || this.sourceMaps;
    const fresh = this.loadSourceMaps();
    const stable = retainStableSourceMaps(previous, fresh);
    this.devTrustedMaps = stable;
    this.sourceMaps = stable;
    if (generation !== undefined) this.devMapGeneration = generation;
    if ((stable.length < previous.length || stable.length < fresh.length) && !this.devMapWarning) {
      this.devMapWarning = true;
      this.writeLine("[tua] Dev modules without a verified revision retain their generated locations.");
    }
  }

  loadSourceMaps() {
    try {
      const maps = loadSourceMapsFromDirectory(this.outputDirectory);
      if (maps.length === 0) {
        this.writeLine(
          `[tua] No source maps found in ${this.outputDirectory}; enable emit_maps for Tua traceback links.`,
        );
      }

      this.sourceStamps = captureSourceStamps(maps, this.cwd);
      return maps;
    } catch (error) {
      this.sourceStamps = new Map();
      this.writeLine(`[tua] Could not load source maps: ${formatError(error)}`);
      return [];
    }
  }

  writeLine(line, record = true) {
    if (this.finished) {
      return;
    }

    if (record) this.activity?.output(this.session, line, { module: "build" });
    this.appendOutputLine?.(line);
    this.writeTerminalLine(line);
  }

  writeTerminalLine(line) {
    if (this.finished) {
      return;
    }

    this.writeEmitter.fire(`${line}\r\n`);
  }

  killActiveProcess(signal = "SIGTERM") {
    if (!this.activeProcess) {
      return;
    }

    const child = this.activeProcess;
    if (Number.isInteger(child.pid) && process.platform !== "win32") {
      try { process.kill(-child.pid, signal); return; } catch { /* Already exited or not a process group. */ }
    }
    if (Number.isInteger(child.pid) && process.platform === "win32") {
      childProcess.execFile("taskkill", ["/pid", String(child.pid), "/T", "/F"], () => child.kill());
    } else child.kill(signal);
  }

  finish(code) {
    if (this.finished) {
      return;
    }

    this.finished = true;
    this.capture?.finish();
    this.replayLauncher?.dispose();
    this.consoleLauncher?.dispose();
    this.activity?.finish(this.session, code, this.stopped);
    this.closeEmitter.fire(code);
    this.closeEmitter.dispose();
    this.writeEmitter.dispose();
  }
}

function setRunningContext(running) {
  return vscode.commands.executeCommand("setContext", RUNNING_CONTEXT, running);
}

function formatCommand(command, args) {
  return [command, ...args.map((arg) => quoteCommandArg(String(arg)))].join(" ");
}

function quoteCommandArg(value) {
  if (!/[\s"'\\]/u.test(value)) {
    return value;
  }

  return `"${value.replace(/(["\\])/gu, "\\$1")}"`;
}

function missingExecutableHint(command, error) {
  if (error?.code !== "ENOENT" || !isLoveExecutableCommand(command)) {
    return undefined;
  }

  const macPath = "/Applications/love.app/Contents/MacOS/love";

  return `Could not find LOVE. Install LOVE, add it to PATH, or set \`tua.love.command\` to the full executable path such as \`${macPath}\`.`;
}

function isLoveExecutableCommand(command) {
  const normalized = path.basename(command).toLowerCase();

  return normalized === "love" || normalized === "love.exe";
}

function isDefaultLoveCommand(command, platform) {
  const normalized = command.toLowerCase();

  return normalized === "love" || (platform === "win32" && normalized === "love.exe");
}

function commandExistsOnPath(command, env, platform, fileExists) {
  if (!isBareCommand(command)) {
    return fileExists(command);
  }

  const pathValue =
    typeof env.PATH === "string" ? env.PATH : typeof env.Path === "string" ? env.Path : "";
  if (!pathValue) {
    return false;
  }

  const extensions =
    platform === "win32" && path.extname(command) === "" ? ["", ".exe", ".cmd", ".bat"] : [""];

  return pathValue
    .split(path.delimiter)
    .filter(Boolean)
    .some((directory) =>
      extensions.some((extension) => fileExists(path.join(directory, `${command}${extension}`))),
    );
}

function isBareCommand(command) {
  return !command.includes("/") && !command.includes("\\");
}

function commonLoveCommands(platform) {
  if (platform === "darwin") {
    return ["/Applications/love.app/Contents/MacOS/love"];
  }

  if (platform === "win32") {
    return [
      "C:\\Program Files\\LOVE\\love.exe",
      "C:\\Program Files (x86)\\LOVE\\love.exe",
    ];
  }

  return [];
}

function executableFileExists(filename) {
  try {
    return fs.existsSync(filename) && fs.statSync(filename).isFile();
  } catch {
    return false;
  }
}

module.exports = {
  LoveProjectTerminal,
  activeProjectLayout,
  configuredLoveCommand,
  createLoveProjectTask,
  projectSelectionMessage,
  registerLoveProjectRunner,
  resolveLoveCommand,
};
