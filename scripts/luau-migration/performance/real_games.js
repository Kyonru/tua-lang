#!/usr/bin/env node
"use strict";

// Match the frozen M0 real-game workload, not an invented microbenchmark.
// This measures protocol/server round trips; visible VS Code is separate.
const assert = require("node:assert/strict");
const crypto = require("node:crypto");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { execFile, spawnSync } = require("node:child_process");
const { parseArgs } = require("node:util");
const {
  LspClient, completionItems, pathToFileURL, positionAfter, statsForValues,
} = require("../../../editors/vscode/scripts/lsp-profile-common");

const coldRepeat = 5;
const warmRepeat = 20;
const cliRepeat = 5;
const memorySampleMs = 100;
const timeoutMs = 60_000;
const cases = [
  {
    project: "scene3d-salvage-yard",
    file: "game.tua",
    completion: "local yard = yardRules.",
    completionLabel: "create",
    hover: "local ball = yardRules.createB",
  },
  {
    project: "scene3d-relay-room",
    file: "main.tua",
    completion: "local run = session.",
    completionLabel: "get",
    hover: "local orbit = view.crea",
  },
  {
    project: "scene3d-windward-run",
    file: "main.tua",
    completion: "local exhaust = jetpack.",
    completionLabel: "create",
    hover: "local exhaust = jetpack.crea",
  },
];
const cliCases = [
  ["check", ["check"]],
  ["build-uncached", ["build", "--no-cache"]],
  ["build-cached", ["build"]],
];
const ignoredDirectories = new Set(["build", "dist", ".tua-cache"]);

function gameRoot(examples, name) {
  const grouped = path.resolve(examples, "3d", name);
  return fs.existsSync(grouped) ? grouped : path.resolve(examples, name);
}

function sha(file) {
  return crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");
}

function manifest(root) {
  const files = {};
  function visit(directory) {
    for (const entry of fs.readdirSync(directory, { withFileTypes: true })
      .sort((a, b) => a.name.localeCompare(b.name, "en"))) {
      const filename = path.join(directory, entry.name);
      if (entry.isDirectory() && !ignoredDirectories.has(entry.name)) {
        visit(filename);
      } else if (entry.isFile()) {
        files[path.relative(root, filename)] = sha(filename);
      } else if (!entry.isDirectory()) {
        throw new Error(`unsupported non-file input: ${filename}`);
      }
    }
  }
  visit(root);
  return files;
}

function sampleRSS(client, samples) {
  let pending;
  const sample = () => {
    if (pending) return;
    pending = new Promise((resolve) => {
      execFile("/bin/ps", ["-o", "rss=", "-p", String(client.child.pid)],
        { timeout: 1000 }, (error, stdout) => {
          if (!error && stdout.trim()) {
            const kib = Number(stdout.trim());
            if (Number.isFinite(kib)) samples.push(kib / 1024);
          }
          resolve();
        });
    }).finally(() => { pending = undefined; });
  };
  sample();
  const timer = setInterval(sample, memorySampleMs);
  return async () => {
    clearInterval(timer);
    await pending;
  };
}

function environment() {
  const env = { ...process.env };
  // Project markers, not research selectors, must choose the production path.
  delete env.TUA_LUAU_MIGRATION_SPIKE;
  delete env.TUA_PROFILE_STREAM;
  return env;
}

async function session(command, root, file, text, samples, work) {
  const client = new LspClient(command, root, {
    env: environment(), requestTimeoutMs: timeoutMs,
  });
  await client.start();
  const stopSampling = sampleRSS(client, samples);
  try {
    const rootUri = pathToFileURL(root).href;
    const uri = pathToFileURL(file).href;
    await client.request("initialize", {
      processId: process.pid, rootUri, capabilities: {},
      workspaceFolders: [{ uri: rootUri, name: path.basename(root) }],
    });
    client.notify("initialized", {});
    client.notify("textDocument/didOpen", {
      textDocument: { uri, languageId: "tua", version: 1, text },
    });
    return await work(client, uri);
  } finally {
    await stopSampling();
    if (client.child.exitCode === null && client.child.signalCode === null) {
      try {
        await client.request("shutdown", null);
        const done = client.done();
        client.notify("exit", null);
        await done;
      } catch (error) {
        client.child.kill();
        throw error;
      }
    }
  }
}

async function perform(client, uri, method, position, expected) {
  const start = performance.now();
  const response = await client.request(`textDocument/${method}`, {
    textDocument: { uri }, position,
  });
  const ms = performance.now() - start;
  if (method === "completion") {
    assert(completionItems(response).some((item) => item.label === expected),
      `completion missing ${expected}`);
  } else {
    assert(response !== null && response !== undefined, "hover unavailable");
  }
  return ms;
}

async function diagnostic(client, uri, text, version, code) {
  // Match M0 exactly: every overlay has a distinct invalid binding line.
  // A stale prior diagnostic cannot pass this workload.
  const marker = `_tuaM0Probe_${version}`;
  const added = `${"\n".repeat(version)}local ${marker}: number = "wrong"\n`;
  const lastTopLevelReturn = text.lastIndexOf("\nreturn ");
  const offset = lastTopLevelReturn >= 0 ? lastTopLevelReturn + 1 : text.length;
  const invalid = text.slice(0, offset) + added + text.slice(offset);
  const line = invalid.slice(0, invalid.indexOf(marker)).split("\n").length - 1;
  client.clearDiagnostics();
  const start = performance.now();
  const result = client.waitForDiagnostics(uri, {
    timeoutMs,
    predicate: (message) => (message.params?.diagnostics ?? []).some(
      (item) => String(item.code) === code && item.range.start.line === line),
  });
  client.notify("textDocument/didChange", {
    textDocument: { uri, version }, contentChanges: [{ text: invalid }],
  });
  await result;
  return performance.now() - start;
}

function stats(values) {
  return values.length ? statsForValues(values) : null;
}

function cli(command, root, args) {
  const start = performance.now();
  const result = spawnSync("/usr/bin/time", ["-l", command, ...args], {
    encoding: "utf8", cwd: root, timeout: 180_000, env: environment(),
  });
  const ms = performance.now() - start;
  if (result.error) throw result.error;
  assert.equal(result.status, 0, result.stderr || result.stdout);
  const rss = /^\s*(\d+)\s+maximum resident set size$/m.exec(result.stderr);
  assert(rss, "macOS time did not report peak RSS");
  return { ms, peakRssMiB: Number(rss[1]) / 1024 / 1024 };
}

function compareMetric(old, next, goal, field) {
  if (!old || !next || !old.runs || !next.runs || old.runs !== next.runs) {
    return { status: "unqualified", reason: "missing or unmatched sample counts" };
  }
  const baselineMs = old[field];
  const candidateMs = next[field];
  const changePercent = (candidateMs / baselineMs - 1) * 100;
  return {
    baselineMs, candidateMs, changePercent, metric: field,
    status: goal === null ? "informational" : (changePercent <= goal ? "within-budget" : "over-budget"),
    maxRegressionPercent: goal,
  };
}

function compare(old, next) {
  // Plan budget: +5% stable warm p95 and representative CLI check/build
  // medians. Cold and CLI p95 are separately visible, not substitutes.
  const rows = {};
  for (const [label] of cliCases) {
    rows[label] = compareMetric(old.cli[label]?.stats, next.cli[label]?.stats, 5, "p50Ms");
    rows[`${label}-p95`] = compareMetric(old.cli[label]?.stats, next.cli[label]?.stats, null, "p95Ms");
  }
  for (const method of ["completion", "hover"]) {
    rows[`cold-${method}`] = compareMetric(old.summaries.cold[method], next.summaries.cold[method], null, "p95Ms");
  }
  for (const method of ["completion", "hover", "diagnostics"]) {
    rows[`warm-${method}`] = compareMetric(old.summaries.warm[method], next.summaries.warm[method], 5, "p95Ms");
  }
  const baselineRssMiB = old.summaries.peakSampledRssMiB;
  const candidateRssMiB = next.summaries.peakSampledRssMiB;
  rows.rss = { baselineRssMiB, candidateRssMiB, status: "informational" };
  return rows;
}

async function main() {
  const { values } = parseArgs({ options: {
    tua: { type: "string" },
    projects: { type: "string" },
    out: { type: "string" },
    baseline: { type: "string" },
    language: { type: "string" },
    conditions: { type: "string" },
    revision: { type: "string" },
  } });
  assert(values.tua && values.projects && values.out && values.revision,
    "required: --tua PATH --projects EXAMPLES_DIR --out NEW_DIR --revision SOURCE_REVISION");
  assert(["legacy", "luau"].includes(values.language), "--language legacy|luau required");
  assert(["quiet", "discovery"].includes(values.conditions), "--conditions quiet|discovery required");
  assert.equal(process.platform, "darwin", "this matched RSS/time harness requires macOS (M0 host)");
  const command = path.resolve(values.tua);
  const output = path.resolve(values.out);
  fs.mkdirSync(output);
  const baseline = values.baseline ? JSON.parse(fs.readFileSync(values.baseline, "utf8")) : null;
  const report = {
    revision: values.revision,
    binarySha256: sha(command),
    harnessSha256: sha(__filename),
    language: values.language,
    diagnosticCode: values.language === "legacy" ? "TL1003" : "TL1100",
    conditions: values.conditions,
    host: {
      platform: process.platform, release: os.release(), arch: process.arch,
      cpu: os.cpus()[0]?.model, cpuCount: os.cpus().length,
      totalMemoryBytes: os.totalmem(),
    },
    command,
    inputProjects: path.resolve(values.projects),
    baselineSha256: baseline ? sha(values.baseline) : null,
    coldRepeat, warmRepeat, cliRepeat, memorySampleMs,
    definition: "Cold means fresh process, initialized workspace and one opened document; filesystem cache is not flushed. Warm LSP has 1 warmup per request. CLI workload uses prior generated assets, one warmup, then 5 timed processes each. Build --no-cache bypasses successful build cache, build uses prior output. RSS uses ps sample every 100ms; transient peaks can be missed. p95 nearest-rank. Protocol evidence, NOT visible-editor timing. Quiet conditions are a caller attestation; over-budget samples must be investigated/repeated in matched conditions.",
    projects: [],
  };
  const save = () => fs.writeFileSync(path.join(output, "report.json"), JSON.stringify(report, null, 2) + "\n");
  save();
  for (const game of cases) {
    const root = path.join(output, game.project);
    fs.cpSync(gameRoot(values.projects, game.project), root, {
      recursive: true,
      filter: (file) => !ignoredDirectories.has(path.basename(file)),
    });
    const file = path.join(root, "src", game.file);
    const text = fs.readFileSync(file, "utf8");
    const entry = {
      ...game, sourceSha256: sha(file), inputManifest: manifest(root),
      cli: {}, lsp: { cold: { completion: [], hover: [] }, warm: { completion: [], hover: [], diagnostics: [] } },
      rssMiB: [], failures: [],
    };
    report.projects.push(entry);
    save();
    // M0 check was run after asset qualification, so prime generated assets
    // in the disposable copy before measuring any commands here.
    try {
      entry.prebuild = cli(command, root, ["build", "--no-cache"]);
      entry.preparedManifest = manifest(root);
    } catch (error) {
      entry.failures.push(["prebuild", error.message]);
      save();
      continue;
    }

    for (const [label, args] of cliCases) {
      const samples = [];
      entry.cli[label] = { samples, stats: null };
      try {
        cli(command, root, args); // one warmup as in frozen M0
        for (let i = 0; i < cliRepeat; i++) {
          samples.push(cli(command, root, args));
        }
      } catch (error) {
        entry.failures.push([label, samples.length, error.message]);
      }
      entry.cli[label].stats = stats(samples.map((sample) => sample.ms));
      save();
      console.log(game.project, label, entry.cli[label].stats);
    }

    for (const method of ["completion", "hover"]) {
      const position = positionAfter(text, game[method]);
      for (let i = 0; i < coldRepeat; i++) {
        try {
          entry.lsp.cold[method].push(await session(command, root, file, text, entry.rssMiB,
            (client, uri) => perform(client, uri, method, position, game.completionLabel)));
        } catch (error) {
          entry.failures.push(["cold", method, i, error.message]);
        }
        save();
      }
      console.log(game.project, "cold", method, stats(entry.lsp.cold[method]));
    }

    try {
      await session(command, root, file, text, entry.rssMiB, async (client, uri) => {
        for (const method of ["completion", "hover"]) {
          const position = positionAfter(text, game[method]);
          await perform(client, uri, method, position, game.completionLabel);
          for (let i = 0; i < warmRepeat; i++) {
            entry.lsp.warm[method].push(await perform(client, uri, method, position, game.completionLabel));
          }
          save();
          console.log(game.project, "warm", method, stats(entry.lsp.warm[method]));
        }
        if (values.language === "luau") {
          // Measured requests above are unchanged. Report the exact
          // presentation memo counters separately from native solver state.
          const stats = await client.request("tua/cacheStats", null);
          entry.warmNativeHealth = stats.nativeLuau;
          entry.warmCompletionMemo = stats.nativeCompletionCache;
        }
        for (let i = 0; i < warmRepeat; i++) {
          const prefix = text + "\n".repeat(i + 1);
          entry.lsp.warm.diagnostics.push(await diagnostic(client, uri, prefix, i + 2, report.diagnosticCode));
          save();
        }
      });
    } catch (error) {
      entry.failures.push(["warm", error.message]);
    }
    assert.equal(sha(file), entry.sourceSha256, "editor overlay mutated disk");
    entry.summaries = {
      cold: Object.fromEntries(Object.entries(entry.lsp.cold).map(([key, value]) => [key, stats(value)])),
      warm: Object.fromEntries(Object.entries(entry.lsp.warm).map(([key, value]) => [key, stats(value)])),
      peakSampledRssMiB: entry.rssMiB.length ? Math.max(...entry.rssMiB) : null,
    };
    if (!entry.rssMiB.length) entry.failures.push(["rss", "no process RSS samples"]);
    if (baseline) {
      const previous = baseline.projects.find((item) => item.project === game.project);
      assert(previous && previous.failures.length === 0, `baseline project missing or failed: ${game.project}`);
      for (const key of ["file", "completion", "completionLabel", "hover"]) {
        assert.equal(previous[key], game[key], `baseline workload mismatch for ${key}`);
      }
      entry.comparison = compare(previous, entry);
    }
    save();
    console.log(game.project, "complete", JSON.stringify(entry.summaries));
  }
  report.budgetStatus = report.projects.some((entry) => entry.failures.length)
    ? "failed-workload"
    : report.projects.some((entry) => Object.values(entry.comparison || {})
      .some((row) => row.status === "over-budget" || row.status === "unqualified"))
      ? "budget-review-required" : baseline ? "within-budget" : "measured";
  report.status = values.conditions === "discovery" && report.budgetStatus !== "failed-workload"
    ? "discovery-only" : report.budgetStatus;
  save();
  if (report.budgetStatus === "failed-workload") process.exitCode = 1;
  else if (report.budgetStatus === "budget-review-required") process.exitCode = 2;
  console.log(report.status);
}

if (require.main === module) {
  main().catch((error) => {
    console.error(error.stack);
    process.exitCode = 1;
  });
}
module.exports = { cases, compare, diagnostic, manifest, gameRoot };
