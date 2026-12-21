"use strict";

const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const vscode = require("vscode");
const { ConsoleBuffer } = require("./console-buffer");
const { fieldRows } = require("./structured-log");
const { consoleHtml } = require("./console-presentation");
const { sourceStamp, runtimeOutputLocation, matchesSourceStamp } = require("./runtime-output-location");
const { readSavedLog } = require("./saved-logs");
const { loadSourceMapsFromDirectory } = require("../editor/source-maps");
const { explainConsoleEntry } = require("./console-explanations");
const { isPathInside, projectLayoutForUri, projectLayoutForWorkspaceRoot } = require("../editor/project-layout");

const LEVELS = ["trace", "debug", "info", "warn", "error"];

function registerGameConsole(store, getClient) {
  const buffer = new ConsoleBuffer();
  const filters = { collapse: true };
  let timer, view, ready = false, selected, autoSelection, pinned = false, disposed = false;
  const known = new Map();
  const opened = new Set();
  const revealedFailures = new Set();
  const busyRestarts = new Set();
  const savedSessions = new Map();
  let savedSerial = 0;

  function find(id) { return buffer.entries.find(entry => entry.id === id); }
  function sessionFor(id) { return store.sessions.find(session => session.id === id) || savedSessions.get(id); }
  function currentSession() { return filters.session ? sessionFor(filters.session) : undefined; }
  function selectedEntries() { return buffer.filtered(filters); }
  function sourceLabel(location) { return location ? path.basename(location.path) + ":" + (location.line + 1) : ""; }

  function refresh(reset = false) {
    if (disposed || !ready || !view?.visible) return;
    reset ||= !!autoSelection;
    if (reset) known.clear();
    const entries = selectedEntries();
    const next = new Map(entries.map(entry => [entry.id, entry.version + ":" + entry.count + ":" + (entry.lastTime || 0)]));
    const removed = [...known.keys()].filter(id => !next.has(id));
    const rows = entries.filter(entry => known.get(entry.id) !== next.get(entry.id)).map(entry => ({
      id: entry.id, time: entry.time, severity: entry.severity, module: entry.module,
      text: (entry.summary || entry.text).slice(0, 3000), rawText: entry.text.slice(0, 3000), count: entry.count, source: sourceLabel(entry.location),
      session: entry.session.title || entry.session.kind, failure: entry.failure,
      version: entry.version, truncated: entry.truncated, event: !!entry.record?.event,
    }));
    known.clear();
    for (const [id, revision] of next) known.set(id, revision);
    const scopeEntries = buffer.filtered({ session: filters.session, collapse: false });
    const counts = Object.fromEntries(LEVELS.map(level => [level, 0]));
    for (const entry of scopeEntries) counts[entry.severity]++;
    if (selected && !next.has(selected)) selected = undefined;
    if (autoSelection && next.has(autoSelection)) selected = autoSelection;
    const focus = selected;
    buffer.selectedEntryId = focus;
    autoSelection = undefined;
    const target = currentSession();
    const sessions = new Map([...store.sessions, ...savedSessions.values()].map(session => [session.id, session]));
    for (const entry of buffer.entries) if (!sessions.has(entry.session.id)) sessions.set(entry.session.id, entry.session);
    void view.webview.postMessage({
      type: "records", reset, rows, removed, filters, counts, dropped: buffer.dropped, selected: focus,
      sessions: [...sessions.values()].map(session => ({ id: session.id, title: session.title || session.kind,
        label: session.label, cwd: session.cwd, active: session.active })),
      scopes: [...new Set(scopeEntries.map(entry => entry.module))].sort(),
      savedLog: target?.filePath ? { title: target.title, notice: target.importNotice } : undefined,
      target: target && { id: target.id, label: target.label, title: target.title || target.kind,
        canStop: target.active && !!target.stop, canRestart: !!target.restart && !busyRestarts.has(target.id) },
    });
  }

  function schedule() {
    if (!timer) timer = setTimeout(() => { timer = undefined; refresh(); }, 80);
  }

  async function show(preserveFocus = false) {
    if (view) view.show(preserveFocus);
    else await vscode.commands.executeCommand("tua.console.focus");
  }

  function preference(session) {
    return vscode.workspace.getConfiguration("tua", session.cwd ? vscode.Uri.file(session.cwd) : undefined).get("console.reveal", "launch");
  }

  function onOutput({ session, line, options }) {
    const entry = buffer.append(session, line, options);
    if (entry?.failure === "runtime" && session.active && session.phase !== "runtimeError" && entry.module !== "build") {
      store.update(session, "runtimeError");
    }
    if (entry?.failure && !revealedFailures.has(session.id)) revealFailure(session, entry);
    schedule();
  }

  function revealFailure(session, entry) {
    revealedFailures.add(session.id);
    if (preference(session) === "manual") return;
    filters.session = session.id;
    filters.severities = undefined;
    filters.module = undefined;
    filters.search = "";
    autoSelection = entry?.id;
    void show(true);
    schedule();
  }

  function onSessionChange(session) {
    if (session.phase === "building" && !pinned && !opened.has(session.id)) filters.session = session.groupId || session.id;
    if (session.phase === "running" && !opened.has(session.id)) {
      opened.add(session.id);
      if (!session.groupId && ["run", "dev", "debug"].includes(session.kind) && preference(session) === "launch") void show(true);
    }
    if (["runtimeError", "runtimeFailed", "failed", "exception", "testFailed"].includes(session.phase) && !revealedFailures.has(session.id)) {
      const childFailure = buffer.entries.some(item => item.session.groupId === session.id && item.failure);
      if (childFailure) revealedFailures.add(session.id);
      let entry = [...buffer.entries].reverse().find(item => item.session.id === session.id && item.failure);
      if (!childFailure && !entry && session.phase !== "exception") {
        entry = buffer.append(session, session.label + (session.signal ? " (" + session.signal + ")" : ""), { severity: "error", module: session.kind === "test" ? "test" : session.phase === "failed" ? "build" : "runtime", failure: session.kind === "test" ? "test" : "exit" });
      }
      if (!childFailure) revealFailure(session, entry);
    }
    // Pruned sessions may still have retained messages, so prune only IDs
    // which are absent from both the activity store and the buffer.
    const retained = new Set([...store.sessions.map(item => item.id), ...buffer.entries.map(item => item.session.id)]);
    for (const id of opened) if (!retained.has(id)) opened.delete(id);
    for (const id of revealedFailures) if (!retained.has(id)) revealedFailures.delete(id);
    schedule();
  }

  function ownedLocation(entry, location) {
    if (!entry?.session.cwd || !location?.path || !isPathInside(entry.session.cwd, location.path)) return false;
    try {
      return isPathInside(fs.realpathSync(entry.session.cwd), fs.realpathSync(location.path));
    } catch { return false; }
  }

  async function sourceDetail(entry, location, stamp) {
    if (!ownedLocation(entry, location)) return undefined;
    const currentStamp = sourceStamp(location.path);
    const uri = vscode.Uri.file(location.path);
    const open = vscode.workspace.textDocuments.find(document => document.uri.toString() === uri.toString());
    const small = currentStamp && currentStamp.size <= 1024 * 1024;
    const text = small && !open?.isDirty ? await fs.promises.readFile(location.path, "utf8") : undefined;
    const stale = !!open?.isDirty || !await matchesSourceStamp(location.path, stamp, text);
    if (stale) return { label: sourceLabel(location), note: "Source has changed since this run. The captured line refers to the earlier build.", stale: true };
    if (text === undefined) return { label: sourceLabel(location) };
    const lines = text.split(/\r?\n/);
    return {
      label: sourceLabel(location),
      verified: !!stamp?.hash && !entry.session.filePath,
      note: entry.session.filePath ? "Mapped using the current project build. The saved log may refer to an earlier revision." :
        stamp?.hash ? undefined : "Current source — exact captured revision unavailable.",
      lines: lines.slice(Math.max(0, location.line - 2), location.line + 3).map((text, index) => ({
        text: text.slice(0, 500), number: Math.max(0, location.line - 2) + index + 1,
        active: Math.max(0, location.line - 2) + index === location.line,
      })),
    };
  }

  async function detail(entry) {
    if (!entry) return;
    const location = entry.location || entry.frames.find(frame => frame.location)?.location;
    const originalFrame = entry.frames.find(frame => frame.location === location);
    const source = await sourceDetail(entry, location, entry.sourceStamp || originalFrame?.sourceStamp).catch(() => undefined);
    if (disposed || selected !== entry.id || !view?.visible) return;
    const diagnostics = location && ownedLocation(entry, location) ? vscode.languages.getDiagnostics(vscode.Uri.file(location.path)).filter(diagnostic =>
      diagnostic.range.start.line <= location.line && diagnostic.range.end.line >= location.line).slice(0, 5).map(diagnostic => diagnostic.message) : [];
    void view.webview.postMessage({ type: "detail", id: entry.id, raw: entry.raw, severity: entry.severity,
      module: entry.module, failure: entry.failure, source, sourceLabel: sourceLabel(location), canOpen: ownedLocation(entry, location),
      frames: entry.frames.map((frame, index) => ({ index, text: frame.text, source: sourceLabel(frame.location), canOpen: ownedLocation(entry, frame.location) })),
      event: entry.record?.event, sequence: entry.record?.sequence, imported: !!entry.session.filePath,
      fields: entry.record?.event ? fieldRows(entry.record.fields) : undefined, issues: entry.record?.issues,
      explanation: entry.record ? undefined : explainConsoleEntry(entry, source), diagnostics, truncated: entry.truncated, debug: !!entry.session.debugSessionId,
    });
  }

  async function openLocation(entry, frame, quickFix = false) {
    const location = Number.isInteger(frame) ? entry?.frames[frame]?.location : entry?.location || entry?.frames.find(frame => frame.location)?.location;
    if (!ownedLocation(entry, location)) return;
    const document = await vscode.workspace.openTextDocument(vscode.Uri.file(location.path));
    const position = document.validatePosition(new vscode.Position(location.line, location.character || 0));
    const stamp = Number.isInteger(frame) ? entry.frames[frame]?.sourceStamp : entry.sourceStamp || entry.frames.find(item => item.location === location)?.sourceStamp;
    const stale = document.isDirty || !await matchesSourceStamp(location.path, stamp, stamp?.hash ? document.getText() : undefined);
    const editor = await vscode.window.showTextDocument(document, { preview: true, ...(stale ? {} : { selection: new vscode.Range(position, position) }) });
    if (quickFix && !stale && !entry.session.filePath) await vscode.commands.executeCommand("editor.action.quickFix", editor.document.uri);
  }

  async function savedProject() {
    const target = currentSession();
    if (!getClient?.()) return undefined;
    try {
      if (target?.cwd) return await projectLayoutForWorkspaceRoot(target.cwd, getClient);
      const uri = vscode.window.activeTextEditor?.document.uri;
      if (uri?.scheme === "file") {
        const layout = await projectLayoutForUri(uri, getClient);
        if (layout) return layout;
      }
      const folders = vscode.workspace.workspaceFolders || [];
      if (folders.length === 1 && folders[0].uri.scheme === "file") {
        return await projectLayoutForWorkspaceRoot(folders[0].uri.fsPath, getClient);
      }
    } catch { /* A saved log can be inspected without a running language server. */ }
    return undefined;
  }

  function defaultLogDirectory() {
    const target = currentSession();
    if (target?.filePath) return path.dirname(target.filePath);
    const loveDirectory = process.platform === "darwin" ? path.join(os.homedir(), "Library", "Application Support", "LOVE") :
      process.platform === "win32" ? path.join(process.env.APPDATA || os.homedir(), "LOVE") :
      path.join(process.env.XDG_DATA_HOME || path.join(os.homedir(), ".local", "share"), "love");
    return fs.existsSync(loveDirectory) ? loveDirectory : target?.cwd || vscode.workspace.workspaceFolders?.[0]?.uri.fsPath || os.homedir();
  }

  async function openSavedLog(requested) {
    let uri;
    // Explicit URI commands support logs within the open workspace. All other
    // files require a user selection from the native file picker.
    if (requested?.scheme === "file" && vscode.workspace.getWorkspaceFolder(requested)) {
      const folder = vscode.workspace.getWorkspaceFolder(requested);
      const [root, file] = await Promise.all([fs.promises.realpath(folder.uri.fsPath), fs.promises.realpath(requested.fsPath)]);
      if (isPathInside(root, file)) uri = requested;
    }
    if (!uri) [uri] = await vscode.window.showOpenDialog({
      canSelectMany: false, canSelectFolders: false, canSelectFiles: true,
      openLabel: "Open in Game Console", defaultUri: vscode.Uri.file(defaultLogDirectory()),
      filters: { "Game logs": ["log", "jsonl", "txt"], "All files": ["*"] },
    }) || [];
    if (!uri || uri.scheme !== "file") return;
    const project = await savedProject();
    const result = await readSavedLog(uri.fsPath);
    if (disposed) return;
    let maps = [];
    if (project) {
      try { maps = loadSourceMapsFromDirectory(project.outputDirectory); } catch { /* Raw records remain usable. */ }
    }
    const prior = [...savedSessions.values()].find(session => session.filePath === uri.fsPath);
    const id = prior?.id || "file:" + ++savedSerial;
    buffer.clear(id);
    savedSessions.delete(id);
    const notices = [];
    if (result.limited) notices.push("Showing recent records only");
    if (result.incomplete) notices.push("Incomplete final record retained as a warning");
    if (maps.length) notices.push("Source links use current project maps");
    const session = {
      id, title: path.basename(uri.fsPath), kind: "file", label: "Saved log", active: false,
      filePath: uri.fsPath, cwd: project?.configDirectory, importNotice: notices.join(" · "),
    };
    savedSessions.set(id, session);
    while (savedSessions.size > 20) {
      const oldest = savedSessions.keys().next().value;
      buffer.clear(oldest);
      savedSessions.delete(oldest);
    }
    for (const { line, record } of result.entries) {
      const location = project ? runtimeOutputLocation(line, project.configDirectory, maps, undefined, undefined, record) : undefined;
      buffer.append(session, line, { stream: "file", location, record, time: record?.time ?? null });
    }
    filters.session = id;
    filters.search = "";
    filters.severities = undefined;
    filters.module = undefined;
    selected = undefined;
    autoSelection = undefined;
    pinned = true;
    await vscode.commands.executeCommand("setContext", "tua.hasSavedLog", true);
    await show();
    refresh(true);
    return id;
  }

  async function exportRecords(entries) {
    if (!entries.length) return;
    const target = currentSession();
    const directory = target?.filePath ? path.dirname(target.filePath) : target?.cwd || vscode.workspace.workspaceFolders?.[0]?.uri.fsPath || os.homedir();
    const uri = await vscode.window.showSaveDialog({
      filters: { "Log files": ["log", "txt"] },
      defaultUri: vscode.Uri.file(path.join(directory, "game-export.log")),
    });
    if (uri) await vscode.workspace.fs.writeFile(uri, Buffer.from(entries.map(entry => entry.raw).join("\n") + "\n"));
  }

  async function handle(message) {
    if (message.type === "ready") { ready = true; refresh(true); return; }
    if (message.type === "openLog") return openSavedLog();
    if (message.type === "openOriginal") {
      const target = currentSession();
      if (target?.filePath) return vscode.commands.executeCommand("vscode.open", vscode.Uri.file(target.filePath));
      return;
    }
    if (message.type === "filter") {
      const next = message.filters || {};
      filters.session = sessionFor(next.session) || buffer.entries.some(entry => entry.session.id === next.session) ? next.session : undefined;
      filters.module = typeof next.module === "string" ? next.module.slice(0, 256) || undefined : undefined;
      filters.search = typeof next.search === "string" ? next.search.slice(0, 256) : "";
      filters.severities = Array.isArray(next.severities) ? next.severities.filter(level => LEVELS.includes(level)) : undefined;
      filters.collapse = next.collapse !== false;
      if (message.pin) pinned = true;
      refresh(true);
      return;
    }
    if (message.type === "select") {
      const entry = find(message.id);
      selected = entry?.id;
      buffer.selectedEntryId = selected;
      if (entry) await detail(entry);
      return;
    }
    if (message.type === "clear") {
      buffer.clear(filters.session);
      selected = undefined; buffer.selectedEntryId = undefined;
      refresh(true);
      return;
    }
    if (message.type === "copyAll") {
      const text = buffer.filtered({ ...filters, collapse: false }).map(entry => entry.raw).join("\n");
      return vscode.env.clipboard.writeText(text);
    }
    if (message.type === "export") return exportRecords(buffer.filtered({ ...filters, collapse: false }));
    if (message.type === "exportSession" && filters.session) return exportRecords(buffer.filtered({ session: filters.session, collapse: false }));
    if (message.type === "exportSelected") {
      const entry = find(selected);
      if (entry) return exportRecords([entry]);
      return;
    }
    if (message.type === "stop" || message.type === "restart") {
      const target = currentSession();
      if (!target || message.session !== target.id) return;
      if (message.type === "stop" && target.active) return target.stop?.();
      if (message.type === "restart" && target.restart && !busyRestarts.has(target.id)) {
        busyRestarts.add(target.id);
        pinned = false;
        refresh();
        try { await target.restart(); } finally { busyRestarts.delete(target.id); refresh(); }
      }
      return;
    }
    const entry = find(message.id);
    if (!entry) return;
    if (message.type === "open" || message.type === "fix") return openLocation(entry, message.frame, message.type === "fix");
    if (message.type === "copy") return vscode.env.clipboard.writeText(entry.raw);
    if (message.type === "copyFields" && entry.record?.event) return vscode.env.clipboard.writeText(JSON.stringify(entry.record.fields, null, 2));
    if (message.type === "copyContext") {
      const earlier = buffer.entries.filter(item => item.session.id === entry.session.id && Number(item.id) < Number(entry.id)).slice(-12).map(item => item.raw);
      return vscode.env.clipboard.writeText([entry.session.title || entry.session.kind, ...earlier, entry.raw].join("\n").slice(-24000));
    }
    if (message.type === "problems") return vscode.commands.executeCommand("workbench.actions.view.problems");
    if (message.type === "apiReference" && entry.severity === "error") return vscode.commands.executeCommand("tua.openLoveApiReference");
    if (message.type === "debug") return vscode.commands.executeCommand("workbench.view.debug");
  }

  store.events.on("output", onOutput);
  store.events.on("change", onSessionChange);
  const provider = vscode.window.registerWebviewViewProvider("tua.console", {
    resolveWebviewView(next) {
      view = next;
      ready = false;
      view.webview.options = { enableScripts: true };
      view.webview.html = consoleHtml(view.webview);
      const listeners = [
        view.webview.onDidReceiveMessage(message => void handle(message).catch(error => vscode.window.showErrorMessage("Game Console: " + error.message))),
        view.onDidChangeVisibility(() => { if (view === next && view.visible) refresh(true); }),
      ];
      next.onDidDispose(() => { listeners.forEach(listener => listener.dispose()); if (view === next) { view = undefined; ready = false; } });
    },
  });
  const disposable = vscode.Disposable.from(provider,
    { dispose() { disposed = true; clearTimeout(timer); store.events.off("output", onOutput); store.events.off("change", onSessionChange); } },
    vscode.commands.registerCommand("tua.console.open", () => show()),
    vscode.commands.registerCommand("tua.console.openLog", uri => openSavedLog(uri)),
    vscode.commands.registerCommand("tua.console.export", () => handle({ type: "export" })),
    vscode.commands.registerCommand("tua.console.exportSession", () => handle({ type: "exportSession" })),
    vscode.commands.registerCommand("tua.console.exportSelected", () => handle({ type: "exportSelected" })),
    vscode.commands.registerCommand("tua.console.clear", () => handle({ type: "clear" })),
    vscode.commands.registerCommand("tua.console.copy", entry => handle({ type: "copy", id: entry?.id || selected })),
    vscode.commands.registerCommand("tua.console.level", async () => {
      const choice = await vscode.window.showQuickPick(["All levels", ...LEVELS], { title: "Console severity" });
      if (choice) { filters.severities = choice === "All levels" ? undefined : [choice]; refresh(true); }
    }),
    vscode.commands.registerCommand("tua.console.module", async () => {
      const choices = [{ label: "All modules", value: undefined }, ...[...new Set(buffer.entries.map(entry => entry.module))].sort().map(value => ({ label: value, value }))];
      const choice = await vscode.window.showQuickPick(choices, { title: "Console module" });
      if (choice) { filters.module = choice.value; refresh(true); }
    }),
    vscode.commands.registerCommand("tua.console.session", async () => {
      const choice = await vscode.window.showQuickPick([{ label: "All sessions" }, ...[...store.sessions, ...savedSessions.values()].map(session => ({ label: session.title || session.kind, description: session.label, id: session.id }))], { title: "Console session" });
      if (choice) { pinned = true; filters.session = choice.id; refresh(true); }
    }),
  );
  return { buffer, dispose: () => disposable.dispose() };
}

module.exports = { registerGameConsole };
