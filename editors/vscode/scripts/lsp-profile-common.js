"use strict";

const childProcess = require("child_process");
const fs = require("fs");
const path = require("path");
const { pathToFileURL } = require("url");

class LspClient {
  constructor(command, root, options = {}) {
    this.command = command;
    this.root = root;
    this.env = options.env || process.env;
    this.buffer = Buffer.alloc(0);
    this.nextId = 1;
    this.pending = new Map();
    this.diagnostics = [];
    this.diagnosticWaiters = [];
    this.stderr = "";
    this.requestTimeoutMs = Number(
      options.requestTimeoutMs || this.env.TUA_LSP_REQUEST_TIMEOUT_MS || 10000,
    );
  }

  start() {
    this.child = childProcess.spawn(this.command, ["lsp"], {
      cwd: this.root,
      env: lspScriptEnv(this.env),
      stdio: ["pipe", "pipe", "pipe"],
      windowsHide: true,
    });

    this.child.stdout.on("data", (chunk) => {
      this.buffer = Buffer.concat([this.buffer, chunk]);
      this.readMessages();
    });
    this.child.stderr.on("data", (chunk) => {
      const text = chunk.toString("utf8");

      this.stderr += text;
      if (process.env.TUA_PROFILE_STREAM) {
        process.stderr.write(text);
      }
    });

    return new Promise((resolve, reject) => {
      this.child.once("spawn", resolve);
      this.child.once("error", reject);
    });
  }

  done() {
    return new Promise((resolve, reject) => {
      this.child.once("exit", (code) => {
        if (code === 0) {
          resolve();
        } else {
          reject(new Error(`LSP exited with ${code}${this.stderr ? `\n${this.stderr}` : ""}`));
        }
      });
    });
  }

  request(method, params) {
    const request = this.startRequest(method, params);

    return request.response.then((message) => {
      if (message.error) {
        const error = new Error(`${method} failed: ${JSON.stringify(message.error)}`);

        error.code = message.error.code;
        error.data = message.error.data;
        throw error;
      }

      return message.result;
    });
  }

  startRequest(method, params) {
    const id = this.nextId++;
    const sentAt = process.hrtime.bigint();
    let timeout;
    let rejectResponse;

    const response = new Promise((resolve, reject) => {
      rejectResponse = reject;
      timeout = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`${method} timed out after ${this.requestTimeoutMs}ms`));
      }, this.requestTimeoutMs);

      this.pending.set(id, (message) => {
        clearTimeout(timeout);
        resolve(message);
      });
    });

    try {
      this.send({ jsonrpc: "2.0", id, method, params });
    } catch (error) {
      clearTimeout(timeout);
      this.pending.delete(id);
      rejectResponse(error);
    }

    return { id, method, sentAt, response };
  }

  notify(method, params) {
    this.send({ jsonrpc: "2.0", method, params });
  }

  clearDiagnostics() {
    this.diagnostics = [];
  }

  waitForDiagnostics(uri, options = {}) {
    const timeoutMs = options.timeoutMs || 2000;
    const allowTimeout = Boolean(options.allowTimeout);
    const predicate = options.predicate || (() => true);
    const existingIndex = this.diagnostics.findIndex(
      (message) => diagnosticUri(message) === uri && predicate(message),
    );

    if (existingIndex !== -1) {
      const [message] = this.diagnostics.splice(existingIndex, 1);

      return Promise.resolve(message);
    }

    return new Promise((resolve, reject) => {
      const waiter = {
        uri,
        predicate,
        resolve,
        reject,
        allowTimeout,
        timer: null,
      };

      waiter.timer = setTimeout(() => {
        this.diagnosticWaiters = this.diagnosticWaiters.filter((item) => item !== waiter);
        if (allowTimeout) {
          resolve(null);
        } else {
          reject(new Error(`publishDiagnostics for ${uri} timed out`));
        }
      }, timeoutMs);

      this.diagnosticWaiters.push(waiter);
    });
  }

  send(message) {
    const body = JSON.stringify(message);
    const length = Buffer.byteLength(body, "utf8");

    this.child.stdin.write(`Content-Length: ${length}\r\n\r\n${body}`);
  }

  readMessages() {
    while (true) {
      const headerEnd = this.buffer.indexOf("\r\n\r\n");
      if (headerEnd === -1) {
        return;
      }

      const header = this.buffer.subarray(0, headerEnd).toString("ascii");
      const lengthMatch = /^Content-Length: (\d+)$/im.exec(header);
      if (!lengthMatch) {
        throw new Error(`missing Content-Length header:\n${header}`);
      }

      const bodyLength = Number(lengthMatch[1]);
      const bodyStart = headerEnd + 4;
      const bodyEnd = bodyStart + bodyLength;
      if (this.buffer.length < bodyEnd) {
        return;
      }

      const body = this.buffer.subarray(bodyStart, bodyEnd).toString("utf8");
      this.buffer = this.buffer.subarray(bodyEnd);
      this.handleMessage(JSON.parse(body));
    }
  }

  handleMessage(message) {
    if (message.method === "textDocument/publishDiagnostics") {
      this.handleDiagnostics(message);
      return;
    }

    const handler = this.pending.get(message.id);
    if (!handler) {
      return;
    }

    this.pending.delete(message.id);
    handler(message);
  }

  handleDiagnostics(message) {
    const uri = diagnosticUri(message);
    const waiter = this.diagnosticWaiters.find(
      (item) => item.uri === uri && item.predicate(message),
    );

    if (!waiter) {
      this.diagnostics.push(message);
      return;
    }

    clearTimeout(waiter.timer);
    this.diagnosticWaiters = this.diagnosticWaiters.filter((item) => item !== waiter);
    waiter.resolve(message);
  }
}

async function profileLspProject(options) {
  const command = options.command;
  const root = options.root;
  const sourceRoot = options.sourceRoot || path.join(root, "src");
  const repeat = options.repeat || 5;
  const warmup = options.warmup || 0;
  const perFile = Boolean(options.perFile);
  const includeDiagnostics = Boolean(options.includeDiagnostics);
  const client = new LspClient(command, root, { env: options.env || process.env });
  const files = sourceFiles(sourceRoot);
  const main = files.find((file) => ["main.tua", "main.luau"].includes(path.basename(file.path))) || files[0];

  if (!main) {
    throw new Error(`no .tua, .luau or .lua files found under ${sourceRoot}`);
  }

  await client.start();
  await client.request("initialize", {
    processId: process.pid,
    rootUri: pathToFileURL(root).href,
    capabilities: {},
    workspaceFolders: [{ uri: pathToFileURL(root).href, name: path.basename(root) }],
  });
  client.notify("initialized", {});

  for (const file of files) {
    client.notify("textDocument/didOpen", {
      textDocument: {
        uri: file.uri,
        languageId: file.path.endsWith(".lua") ? "lua" : "tua",
        version: 1,
        text: file.text,
      },
    });
  }

  await delay(20);
  client.clearDiagnostics();

  const requests = requestPlan(main, files, { perFile, sourceRoot });
  const timings = [];

  for (let round = 0; round < warmup; round += 1) {
    await profileRequestRound(client, requests, null);
  }

  for (let round = 0; round < repeat; round += 1) {
    await profileRequestRound(client, requests, timings);
  }

  if (includeDiagnostics && typedSource(main.path)) {
    for (let round = 0; round < warmup; round += 1) {
      await profileTypingDiagnostics(client, main, round + 2, null);
    }
    for (let round = 0; round < repeat; round += 1) {
      await profileTypingDiagnostics(client, main, warmup + round + 2, timings);
    }
  }

  const stats = await client.request("tua/cacheStats", null);

  await client.request("shutdown", null);
  client.notify("exit", null);
  await client.done();

  return {
    root,
    files,
    timings,
    stats,
    stderr: client.stderr,
  };
}

async function profileRequestRound(client, requests, timings) {
  for (const item of requests) {
    const params = item.fromCompletion
      ? await completionResolveParams(client, item.fromCompletion)
      : item.params;

    if (!params) {
      continue;
    }

    const started = process.hrtime.bigint();
    await client.request(item.method, params);
    const elapsedMs = Number(process.hrtime.bigint() - started) / 1_000_000;

    if (timings) {
      timings.push({ label: item.label, elapsedMs });
    }
  }
}

async function profileTypingDiagnostics(client, file, version, timings) {
  // An unchanged diagnostic set may be coalesced by the server. Introduce
  // a real, source-local type error at an alternating line so a stale
  // publication from the previous snapshot cannot satisfy this sample.
  const marker = `_tuaSpeedProfile_${version}`;
  const added = `${"\n".repeat(1 + version % 2)}local ${marker}: number = "wrong"\n`;
  const lastTopLevelReturn = file.text.lastIndexOf("\nreturn ");
  const offset = lastTopLevelReturn >= 0 ? lastTopLevelReturn + 1 : file.text.length;
  const edited = file.text.slice(0, offset) + added + file.text.slice(offset);
  const line = edited.slice(0, edited.indexOf(marker)).split("\n").length - 1;
  const predicate = (message) => (message.params?.diagnostics ?? []).some(
    (item) => item.severity === 1 && item.range.start.line === line,
  );

  client.clearDiagnostics();
  const started = process.hrtime.bigint();
  client.notify("textDocument/didChange", {
    textDocument: {
      uri: file.uri,
      version,
    },
    contentChanges: [{ text: edited }],
  });

  await client.waitForDiagnostics(file.uri, { timeoutMs: 2000, predicate });
  const firstMs = Number(process.hrtime.bigint() - started) / 1_000_000;

  if (timings) {
    timings.push({ label: "diagnostics:firstPublish", elapsedMs: firstMs });
  }

  const settled = await client.waitForDiagnostics(file.uri, {
    timeoutMs: 800,
    allowTimeout: true,
    predicate,
  });

  if (settled && timings) {
    const settledMs = Number(process.hrtime.bigint() - started) / 1_000_000;

    timings.push({ label: "diagnostics:settledPublish", elapsedMs: settledMs });
  }
}

async function completionResolveParams(client, source) {
  const response = await client.request("textDocument/completion", source.params);
  const items = completionItems(response);

  for (const label of source.preferredLabels || []) {
    const item = items.find((candidate) => candidate.label === label && candidate.data);

    if (item) {
      return item;
    }
  }

  return (
    items.find((item) => item.data) ||
    items[0] ||
    syntheticCompletionItem(source)
  );
}

function syntheticCompletionItem(source) {
  const label = (source.preferredLabels || [])[0];

  if (!label) {
    return null;
  }

  return {
    label,
    data: {
      uri: source.params.textDocument.uri,
      label,
      kind: "field",
      position: source.params.position,
    },
  };
}

function completionItems(response) {
  if (Array.isArray(response)) {
    return response;
  }

  if (response && Array.isArray(response.items)) {
    return response.items;
  }

  return [];
}

function requestPlan(main, files, options = {}) {
  const workspaceQuery = path.basename(main.path, path.extname(main.path));
  const hoverNeedle = firstNeedle(main.text, ["makePlayer", "createWorld", "player", "Player"]);
  const completionNeedle = firstNeedle(main.text, ["player.", "Player.", "World.", "world."]);
  const signatureNeedle = firstNeedle(main.text, [
    "setFilter(",
    "makePlayer(",
    "createWorld(",
    "spawnEnemy(",
  ]);
  const renamePosition = localBindingPosition(main.text);
  // The timing probe needs a navigable source position. Trusted host runtimes
  // can be imported without an authored module to navigate to.
  const sourcePaths = new Set(files.map(file => path.normalize(file.path)));
  const sourceRoot = options.sourceRoot || path.dirname(main.path);
  const authoredImport = [...main.text.matchAll(/\brequire\("([^"\n]+)"\)/g)].find(match => {
    const module = match[1];
    const stem = module.startsWith(".")
      ? path.resolve(path.dirname(main.path), module)
      : path.resolve(sourceRoot, module.replaceAll(".", "/"));
    return [".tua", ".luau", ".lua", "/init.tua", "/init.luau", "/init.lua"]
      .some(suffix => sourcePaths.has(path.normalize(stem + suffix)));
  });
  const definitionPosition = authoredImport ? positionAfter(main.text, authoredImport[0]) : renamePosition;
  if (authoredImport) definitionPosition.character -= authoredImport[1].length + 2;
  const rangeEnd = main.text.split("\n").length + 1;
  const plan = [
    {
      label: "documentSymbol",
      method: "textDocument/documentSymbol",
      params: { textDocument: { uri: main.uri } },
    },
    {
      label: "semanticTokens",
      method: "textDocument/semanticTokens/full",
      params: { textDocument: { uri: main.uri } },
    },
    {
      label: "workspaceSymbol",
      method: "workspace/symbol",
      params: { query: workspaceQuery },
    },
    {
      label: "documentLink",
      method: "textDocument/documentLink",
      params: { textDocument: { uri: main.uri } },
    },
    {
      label: "inlayHint",
      method: "textDocument/inlayHint",
      params: {
        textDocument: { uri: main.uri },
        range: {
          start: { line: 0, character: 0 },
          end: { line: rangeEnd, character: 0 },
        },
      },
    },
  ];

  if (hoverNeedle) {
    plan.push({
      label: "hover",
      method: "textDocument/hover",
      params: {
        textDocument: { uri: main.uri },
        position: positionAt(main.text, hoverNeedle),
      },
    });
  }

  if (completionNeedle) {
    const completionParams = {
      textDocument: { uri: main.uri },
      position: positionAfter(main.text, completionNeedle),
    };

    plan.push({
      label: "completion",
      method: "textDocument/completion",
      params: completionParams,
    });
    plan.push({
      label: "completionResolve",
      method: "completionItem/resolve",
      fromCompletion: {
        params: completionParams,
        preferredLabels: ["setFilter", "makePlayer", "createWorld", "spawnEnemy", "hp"],
      },
    });
  }

  if (signatureNeedle) {
    plan.push({
      label: "signatureHelp",
      method: "textDocument/signatureHelp",
      params: {
        textDocument: { uri: main.uri },
        position: positionAfter(main.text, signatureNeedle),
      },
    });
  }

  if (definitionPosition) {
    const definitionParams = {
      textDocument: { uri: main.uri },
      position: definitionPosition,
    };

    plan.push({
      label: "definition",
      method: "textDocument/definition",
      params: definitionParams,
    });
    plan.push({
      label: "definitionAgain",
      method: "textDocument/definition",
      params: definitionParams,
    });
  }

  if (renamePosition) {
    plan.push({
      label: "references",
      method: "textDocument/references",
      params: {
        textDocument: { uri: main.uri },
        position: renamePosition,
        context: { includeDeclaration: true },
      },
    });
    plan.push({
      label: "prepareRename",
      method: "textDocument/prepareRename",
      params: {
        textDocument: { uri: main.uri },
        position: renamePosition,
      },
    });
    plan.push({
      label: "rename",
      method: "textDocument/rename",
      params: {
        textDocument: { uri: main.uri },
        position: renamePosition,
        newName: "__tuaProfileRename",
      },
    });
  }

  if (options.perFile) {
    for (const file of files.filter((candidate) => typedSource(candidate.path))) {
      pushPerFileRequests(plan, file, options.sourceRoot);
    }
  } else {
    for (const file of files.filter((candidate) => typedSource(candidate.path)).slice(0, 2)) {
      plan.push({
        label: `symbols:${path.basename(file.path)}`,
        method: "textDocument/documentSymbol",
        params: { textDocument: { uri: file.uri } },
      });
    }
  }

  return plan;
}

function localBindingPosition(source) {
  // Anchor the benchmark at an authored local declaration. A substring
  // like "player" in a string or a table field is not a rename target.
  const locals = [...source.matchAll(/^local (?:function )?([A-Za-z_][A-Za-z0-9_]*)\b/gm)];
  const preferred = ["makePlayer", "createWorld", "player", "Player"];
  const selected = preferred.map((name) => locals.find((match) => match[1] === name))
    .find(Boolean) || locals[0];
  if (!selected) return undefined;
  const offset = selected.index + selected[0].length - selected[1].length;
  const lines = source.slice(0, offset).split("\n");
  return { line: lines.length - 1, character: lines.at(-1).length };
}

function pushPerFileRequests(plan, file, sourceRoot) {
  const label = relativeLabel(sourceRoot, file.path);
  const rangeEnd = file.text.split("\n").length + 1;

  plan.push({
    label: `documentSymbol:${label}`,
    method: "textDocument/documentSymbol",
    params: { textDocument: { uri: file.uri } },
  });
  plan.push({
    label: `semanticTokens:${label}`,
    method: "textDocument/semanticTokens/full",
    params: { textDocument: { uri: file.uri } },
  });
  plan.push({
    label: `inlayHint:${label}`,
    method: "textDocument/inlayHint",
    params: {
      textDocument: { uri: file.uri },
      range: {
        start: { line: 0, character: 0 },
        end: { line: rangeEnd, character: 0 },
      },
    },
  });
}

function typedSource(filename) {
  return filename.endsWith(".tua") || (filename.endsWith(".luau") && !filename.endsWith(".d.luau"));
}

function sourceFiles(src) {
  const files = [];

  walk(src, (filename) => {
    if (!typedSource(filename) && !filename.endsWith(".lua")) {
      return;
    }

    files.push({
      path: filename,
      uri: pathToFileURL(filename).href,
      text: fs.readFileSync(filename, "utf8"),
    });
  });

  files.sort((left, right) => left.path.localeCompare(right.path));
  return files;
}

function walk(dir, visit) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const filename = path.join(dir, entry.name);

    if (entry.isDirectory()) {
      walk(filename, visit);
    } else {
      visit(filename);
    }
  }
}

function timingsByLabel(timings) {
  const byLabel = new Map();

  for (const timing of timings) {
    const list = byLabel.get(timing.label) || [];

    list.push(timing.elapsedMs);
    byLabel.set(timing.label, list);
  }

  return byLabel;
}

function statsForValues(values) {
  const sorted = [...values].sort((left, right) => left - right);
  const avg = sorted.reduce((sum, value) => sum + value, 0) / sorted.length;

  return {
    avgMs: avg,
    p50Ms: percentile(sorted, 0.5),
    p95Ms: percentile(sorted, 0.95),
    p99Ms: percentile(sorted, 0.99),
    minMs: sorted[0],
    maxMs: sorted[sorted.length - 1],
    runs: sorted.length,
  };
}

function printRequestReport(root, timings, stats) {
  console.log(`\n# ${path.basename(root)} (${root})`);
  for (const [label, values] of timingsByLabel(timings)) {
    const metric = statsForValues(values);

    console.log(
      `${label.padEnd(32)} avg ${metric.avgMs.toFixed(2)}ms  ` +
        `p50 ${metric.p50Ms.toFixed(2)}ms  p95 ${metric.p95Ms.toFixed(2)}ms  ` +
        `p99 ${metric.p99Ms.toFixed(2)}ms  min ${metric.minMs.toFixed(2)}ms  ` +
        `max ${metric.maxMs.toFixed(2)}ms`,
    );
  }

  console.log(formatCacheStats(stats));
}

function formatCacheStats(stats) {
  const usageIndex = stats.usageIndex
    ? `, usageIndex h/m ${stats.usageIndex.hits}/${stats.usageIndex.misses}`
    : "";
  const completionContext = stats.completionContext
    ? `, completionContext h/m ${stats.completionContext.hits}/${stats.completionContext.misses}`
    : "";

  return (
    `cache parse h/m ${stats.parse.hits}/${stats.parse.misses}, ` +
    `hir h/m ${stats.hir.hits}/${stats.hir.misses}, ` +
    `scope h/m ${stats.scope.hits}/${stats.scope.misses}, ` +
    `types h/m ${stats.typeEnvironment.hits}/${stats.typeEnvironment.misses}, ` +
    `diagnostics h/m ${stats.diagnostics.hits}/${stats.diagnostics.misses}, ` +
    `symbols h/m ${stats.symbolIndex.hits}/${stats.symbolIndex.misses}, ` +
    `invalidations ${stats.invalidations}${usageIndex}${completionContext}`
  );
}

function profileSpans(stderr, prefix) {
  const spans = [];

  for (const line of (stderr || "").split(/\r?\n/)) {
    const match = /^\[tua-profile\] (.+) ([0-9.]+)ms$/.exec(line.trim());

    if (!match) {
      continue;
    }

    const name = match[1];

    if (prefix && !name.startsWith(prefix)) {
      continue;
    }

    spans.push({
      name,
      elapsedMs: Number(match[2]),
    });
  }

  return spans;
}

function spanStatsByName(spans) {
  const byName = new Map();

  for (const span of spans) {
    const values = byName.get(span.name) || [];

    values.push(span.elapsedMs);
    byName.set(span.name, values);
  }

  return [...byName.entries()].map(([name, values]) => ({
    name,
    stats: statsForValues(values),
  }));
}

function cacheHitRate(cacheStats) {
  if (!cacheStats) {
    return 0;
  }

  const hits = Number(cacheStats.hits || 0);
  const misses = Number(cacheStats.misses || 0);
  const total = hits + misses;

  return total === 0 ? 0 : hits / total;
}

function lspScriptEnv(env) {
  return {
    TUA_COMPLETION_STATS: "0",
    ...env,
  };
}

function percentile(sortedValues, percentileValue) {
  if (sortedValues.length === 0) {
    return 0;
  }

  const index = Math.ceil(sortedValues.length * percentileValue) - 1;

  return sortedValues[Math.max(0, Math.min(index, sortedValues.length - 1))];
}

function firstNeedle(source, needles) {
  return needles.find((needle) => source.includes(needle));
}

function positionAt(source, needle) {
  const offset = source.indexOf(needle);
  if (offset === -1) {
    throw new Error(`needle not found in source: ${needle}`);
  }

  const before = source.slice(0, offset);
  const lines = before.split("\n");

  return {
    line: lines.length - 1,
    character: lines[lines.length - 1].length,
  };
}

function positionAfter(source, needle) {
  const offset = source.indexOf(needle);
  if (offset === -1) {
    throw new Error(`needle not found in source: ${needle}`);
  }

  const before = source.slice(0, offset + needle.length);
  const lines = before.split("\n");

  return {
    line: lines.length - 1,
    character: lines[lines.length - 1].length,
  };
}

function relativeLabel(root, filename) {
  if (!root) {
    return path.basename(filename);
  }

  return path.relative(root, filename).replaceAll(path.sep, "/");
}

function diagnosticUri(message) {
  return message && message.params && message.params.uri;
}

function delay(ms) {
  return new Promise((resolve) => {
    setTimeout(resolve, ms);
  });
}

function resolveCommand(command) {
  const hasPathSeparator = command.includes(path.sep) || (path.sep === "\\" && command.includes("/"));
  if (!hasPathSeparator || path.isAbsolute(command)) {
    return command;
  }

  return path.resolve(command);
}

// The commit and dirty state a report was produced from, so the Phase 1 gate
// can reject evidence that no longer describes the code under review.
function repositoryState(root = path.resolve(__dirname, "..", "..", "..")) {
  const git = (args) => childProcess.spawnSync("git", args, { cwd: root, encoding: "utf8" });
  const head = git(["rev-parse", "HEAD"]);
  const status = git(["status", "--porcelain=v1", "--untracked-files=all"]);
  if (head.status !== 0 || status.status !== 0) {
    return null;
  }
  return { head: head.stdout.trim(), dirty: status.stdout.length > 0 };
}

module.exports = {
  LspClient,
  cacheHitRate,
  completionItems,
  completionResolveParams,
  delay,
  formatCacheStats,
  pathToFileURL,
  positionAfter,
  positionAt,
  printRequestReport,
  profileLspProject,
  profileSpans,
  repositoryState,
  requestPlan,
  resolveCommand,
  sourceFiles,
  spanStatsByName,
  statsForValues,
  timingsByLabel,
};
