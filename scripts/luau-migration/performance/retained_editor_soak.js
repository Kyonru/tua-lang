#!/usr/bin/env node
"use strict";

// Production LSP session, source-versioned cross-module Signal inference,
// alternating edits and opened/removed module identities. Real native health,
// no VM execution. Resource-only when other workloads are active.
const assert = require("node:assert/strict");
const crypto = require("node:crypto");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const { parseArgs } = require("node:util");
const {
  LspClient, completionItems, delay, pathToFileURL, positionAfter, statsForValues,
} = require("../../../editors/vscode/scripts/lsp-profile-common");

const HUB = "local bus = signal()\nreturn {bus = bus}\n";
const MAIN = `local Hub = require("./hub")
local Emitter = require("./emitter")
Hub.bus:on("score", function(payload)
  local observed = payload.hp
  print(observed)
end)
return Emitter
`;
const emit = (value) => `local Hub = require("./hub")\nHub.bus:emit("score", {hp = ${value}})\nreturn {}\n`;
const config = 'language = "luau"\nsource = "src"\nout = "build"\ntarget = "love11-luajit"\n';

function sha(file) {
  return crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");
}
function rss(pid) {
  const output = execFileSync("/bin/ps", ["-o", "rss=", "-p", String(pid)], { encoding: "utf8", timeout: 1000 });
  const value = Number(output.trim()) / 1024;
  assert(Number.isFinite(value) && value > 0, "actual process RSS unavailable");
  return value;
}
function contents(value) {
  const contents = value?.contents;
  if (typeof contents === "string") return contents;
  if (Array.isArray(contents)) return contents.map((item) => typeof item === "string" ? item : item.value || "").join("\n");
  return contents?.value || "";
}

async function main() {
  const { values } = parseArgs({ options: {
    tua: { type: "string" },
    out: { type: "string" },
    conditions: { type: "string" },
    "discovery-seconds": { type: "string" },
  } });
  assert(values.tua && values.out, "required --tua PATH --out NEW_DIR");
  assert(["quiet", "resource-only"].includes(values.conditions), "--conditions quiet|resource-only required");
  const duration = values["discovery-seconds"] === undefined
    ? 600 : Number(values["discovery-seconds"]);
  assert(Number.isFinite(duration) && duration > 0 && duration <= 600);
  const discovery = values["discovery-seconds"] !== undefined;
  const interval = discovery ? Math.min(5, duration / 4) : 5;
  const command = path.resolve(values.tua);
  const root = path.resolve(values.out);
  fs.mkdirSync(root);
  const src = path.join(root, "src");
  fs.mkdirSync(src);
  fs.writeFileSync(path.join(root, "tua.toml"), config);
  fs.writeFileSync(path.join(src, "hub.luau"), HUB);
  fs.writeFileSync(path.join(src, "emitter.tua"), emit("7"));
  fs.writeFileSync(path.join(src, "main.tua"), MAIN);
  const mainPath = path.join(src, "main.tua");
  const emitterPath = path.join(src, "emitter.tua");
  const mainUri = pathToFileURL(mainPath).href;
  const emitterUri = pathToFileURL(emitterPath).href;
  const report = {
    scope: "One production retained LSP process, overlay freshness and sampled RSS. Resource-only is not quiet timing qualification. No project Lua execution.",
    conditions: values.conditions, discovery, durationSeconds: duration, intervalSeconds: interval,
    binarySha256: sha(command), harnessSha256: sha(__filename),
    host: { platform: process.platform, arch: process.arch, release: os.release(), cpu: os.cpus()[0]?.model },
    initialSources: Object.fromEntries(["hub.luau", "emitter.tua", "main.tua"].map((file) => [file, sha(path.join(src, file))])),
    resourceBudgets: { maximumRSSMiB: 1024, medianBandGrowth: "max(32 MiB, initial median * 10%)", minimumProductionCycles: 114 },
    cycles: [], failures: [],
  };
  const reportPath = path.join(root, "report.json");
  const save = () => fs.writeFileSync(reportPath, JSON.stringify(report, null, 2) + "\n");
  save();
  const env = { ...process.env };
  delete env.TUA_LUAU_MIGRATION_SPIKE;
  delete env.TUA_PROFILE_STREAM;
  const client = new LspClient(command, root, { env, requestTimeoutMs: 60000 });
  let version = 1;
  let priorRevision;
  async function verifyCursor(source, expected) {
    const hover = await client.request("textDocument/hover", {
      textDocument: { uri: mainUri },
      position: positionAfter(source, "local observed = payload.h"),
    });
    assert.match(contents(hover), new RegExp(`\\b${expected}\\b`), JSON.stringify(hover));
    const completion = await client.request("textDocument/completion", {
      textDocument: { uri: mainUri },
      position: positionAfter(source, "local observed = payload."),
    });
    const hp = completionItems(completion).find((item) => item.label === "hp");
    assert(hp && hp.detail === expected && hp.data?.tuaNativeCompletion === true,
      JSON.stringify(completion).slice(0, 2000));
  }
  async function health() {
    let stats;
    let native;
    for (let attempt = 0; attempt < 20; attempt++) {
      stats = await client.request("tua/cacheStats", null);
      native = stats.nativeLuau;
      assert(native && !native.error, JSON.stringify(native));
      if (!native.busy) break;
      await delay(25);
    }
    assert(!native.busy, "native health still busy");
    const session = Object.values(native.sessions || {}).find((item) => item.entry === mainPath);
    assert(session && session.revision === native.revision && session.status === "checked", JSON.stringify(native));
    for (const key of ["parse", "hir", "scope", "typeEnvironment"]) {
      assert.equal(Number(stats[key]?.hits || 0) + Number(stats[key]?.misses || 0), 0, `legacy ${key} requested`);
    }
    return session;
  }
  await client.start();
  try {
    const rootUri = pathToFileURL(root).href;
    await client.request("initialize", {
      processId: process.pid, rootUri, capabilities: {},
      workspaceFolders: [{ uri: rootUri, name: path.basename(root) }],
    });
    client.notify("initialized", {});
    for (const [uri, text] of [[mainUri, MAIN], [emitterUri, emit("7")]]) {
      client.notify("textDocument/didOpen", { textDocument: { uri, languageId: "tua", version, text } });
    }
    await verifyCursor(MAIN, "number");
    await verifyCursor(MAIN, "number");
    const initial = await health();
    report.initialHealth = initial;
    report.initialRSSMiB = rss(client.child.pid);
    assert(initial.metrics.retainedModules >= 3);
    const initialRetained = initial.metrics.retainedModules;
    priorRevision = initial.revision;
    const started = performance.now();
    while ((performance.now() - started) / 1000 < duration) {
      const cycleStart = performance.now();
      const cycle = report.cycles.length + 1;
      version += 1;
      const expected = cycle % 2 ? "string" : "number";
      const producer = emit(expected === "number" ? String(cycle) : JSON.stringify(`wave_${cycle}`));
      // Unique source line/version, so stale diagnostics from prior overlays
      // cannot satisfy this edit.
      const marker = `_soak_probe_${cycle}`;
      const source = MAIN.replace("return Emitter", `${"\n".repeat(cycle)}local ${marker}: number = "wrong"\nreturn Emitter`);
      const markerLine = source.slice(0, source.indexOf(marker)).split("\n").length - 1;
      client.clearDiagnostics();
      const diagnosticStart = performance.now();
      const diagnostic = client.waitForDiagnostics(mainUri, {
        timeoutMs: 60000,
        predicate: (message) => (message.params?.diagnostics || []).some((item) =>
          String(item.code) === "TL1100" && item.range.start.line === markerLine),
      });
      client.notify("textDocument/didChange", {
        textDocument: { uri: emitterUri, version }, contentChanges: [{ text: producer }],
      });
      client.notify("textDocument/didChange", {
        textDocument: { uri: mainUri, version }, contentChanges: [{ text: source }],
      });
      await diagnostic;
      const diagnosticMs = performance.now() - diagnosticStart;
      const queryStart = performance.now();
      await verifyCursor(source, expected);
      const queryMs = performance.now() - queryStart;
      await verifyCursor(source, expected);
      let row = await health();
      assert(row.revision > priorRevision, "fresh overlay did not advance native revision");
      assert.equal(row.metrics.retainedModules, initialRetained, "static retained module count changed");
      assert(row.metrics.preparedSnapshotReused && row.metrics.hostInputsReused, JSON.stringify(row.metrics));
      assert.equal(row.metrics.validatedModules, 0);
      assert.equal(row.metrics.checkedModules.length, 0);
      let churned = false;
      if (cycle % 10 === 0) {
        // A new unsaved module identity is actually queried, then removed.
        // The next checked main cannot retain arbitrarily many old modules.
        const scratch = path.join(src, `scratch_${cycle}.luau`);
        const uri = pathToFileURL(scratch).href;
        const text = "local scratch = { count = 9 }\nreturn scratch.count\n";
        client.notify("textDocument/didOpen", { textDocument: { uri, languageId: "luau", version: 1, text } });
        const hover = await client.request("textDocument/hover", {
          textDocument: { uri }, position: positionAfter(text, "return scratch.cou"),
        });
        assert.match(contents(hover), /\bnumber\b/);
        client.notify("textDocument/didClose", { textDocument: { uri } });
        await verifyCursor(source, expected);
        await verifyCursor(source, expected);
        row = await health();
        assert.equal(row.metrics.retainedModules, initialRetained, "removed module retained");
        assert(row.revision > priorRevision);
        churned = true;
      }
      priorRevision = row.revision;
      report.cycles.push({
        cycle, elapsedSeconds: (performance.now() - started) / 1000,
        version, expected, diagnosticMs, queryMs, rssMiB: rss(client.child.pid),
        retainedModules: row.metrics.retainedModules, revision: row.revision, churned,
        metrics: row.metrics,
      });
      save();
      if (cycle % 10 === 0) console.log(`cycle ${cycle}, RSS ${report.cycles.at(-1).rssMiB.toFixed(2)} MiB`);
      await delay(Math.max(0, interval * 1000 - (performance.now() - cycleStart)));
    }
    report.elapsedSeconds = (performance.now() - started) / 1000;
    if (!discovery) assert(report.elapsedSeconds >= 600 && report.cycles.length >= 114,
      "production soak did not cover 10 minutes and minimum edit count");
    const samples = report.cycles.map((row) => row.rssMiB);
    const band = Math.min(samples.length, 12);
    const first = statsForValues(samples.slice(0, band)).p50Ms;
    const last = statsForValues(samples.slice(-band)).p50Ms;
    report.resourceSummary = {
      initialRSSMiB: report.initialRSSMiB, peakRSSMiB: Math.max(...samples),
      firstBandMedianMiB: first, lastBandMedianMiB: last, growthMiB: last - first,
      modules: initialRetained, churnCycles: report.cycles.filter((row) => row.churned).length,
    };
    assert(report.resourceSummary.peakRSSMiB <= report.resourceBudgets.maximumRSSMiB);
    assert(last - first <= Math.max(32, first * 0.1), "retained RSS growth requires investigation");
    for (const [filename, digest] of Object.entries(report.initialSources)) {
      assert.equal(sha(path.join(src, filename)), digest, "LSP overlay mutated disk");
    }
    report.status = discovery ? "discovery-only" : "passed";
  } catch (error) {
    report.failures.push(error.message);
    report.status = "failed";
    throw error;
  } finally {
    save();
    if (client.child.exitCode === null && client.child.signalCode === null) {
      try {
        await client.request("shutdown", null);
        const done = client.done();
        client.notify("exit", null);
        await done;
      } catch {
        client.child.kill();
      }
    }
  }
}

main().catch((error) => {
  console.error(error.stack || error.message);
  process.exitCode = 1;
});
