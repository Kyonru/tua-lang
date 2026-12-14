#!/usr/bin/env node
"use strict";

// Actual production stdio LSP: the presentation memo must accelerate only
// exact already-checked requests and must not turn an edit into a cache hit.
const assert = require("node:assert/strict");
const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const { parseArgs } = require("node:util");
const {
  LspClient, completionItems, pathToFileURL, positionAfter, statsForValues,
} = require("../../../editors/vscode/scripts/lsp-profile-common");

async function main() {
  const { values } = parseArgs({ options: {
    tua: { type: "string" }, out: { type: "string" },
  } });
  assert(values.tua && values.out, "required --tua PATH --out NEW_DIRECTORY");
  const command = path.resolve(values.tua);
  const root = path.resolve(values.out);
  fs.mkdirSync(root);
  fs.mkdirSync(path.join(root, "src"));
  const mainPath = path.join(root, "src/main.luau");
  const depPath = path.join(root, "src/player.tua");
  const mainUri = pathToFileURL(mainPath).href;
  const depUri = pathToFileURL(depPath).href;
  const source = 'local player = require("./player")\n'
    + Array.from({ length: 41 }, (_, index) => `local row${index} = player.hp\n`).join("")
    + "return player.hp\n";
  const before = 'return { hp = 1, old = true }\n';
  const after = 'return { hp = "full", fresh = true }\n';
  fs.writeFileSync(mainPath, source);
  fs.writeFileSync(depPath, before);
  fs.writeFileSync(path.join(root, "tua.toml"),
    'language = "luau"\nsource = "src"\nout = "build"\ntarget = "luajit"\n');
  const env = { ...process.env };
  delete env.TUA_LUAU_MIGRATION_SPIKE;
  delete env.TUA_PROFILE_STREAM;
  const client = new LspClient(command, root, { env, requestTimeoutMs: 60_000 });
  const report = {
    scope: "Actual production protocol discovery, not quiet matched timing or visible UI",
    binarySha256: crypto.createHash("sha256").update(fs.readFileSync(command)).digest("hex"),
    operations: {}, failures: [],
  };
  const persist = () => fs.writeFileSync(path.join(root, "report.json"), JSON.stringify(report, null, 2) + "\n");
  async function health() {
    const response = await client.request("tua/cacheStats", null);
    const memo = response.nativeCompletionCache;
    const definition = response.nativeDefinitionCache;
    const inlay = response.nativeInlayCache;
    assert(memo && definition && inlay, "missing actual native presentation memo counters");
    for (const cache of [memo, definition, inlay]) {
      assert(cache.entries <= 32 && cache.approximateBytes <= 1024 * 1024, JSON.stringify(cache));
    }
    for (const key of ["parse", "hir", "scope", "typeEnvironment"]) {
      assert.equal(Number(response[key].hits) + Number(response[key].misses), 0);
    }
    return { memo, definition, inlay, native: response.nativeLuau };
  }
  async function query(text, index, expected, triggerKind = 1) {
    const start = performance.now();
    const result = await client.request("textDocument/completion", {
      textDocument: { uri: mainUri },
      position: positionAfter(text, `local row${index} = player.`),
      context: { triggerKind, ...(triggerKind === 2 ? { triggerCharacter: "." } : {}) },
    });
    const ms = performance.now() - start;
    assert.equal(result.isIncomplete, false);
    assert.equal(result.usageRankingLimited, false);
    const items = completionItems(result);
    const hp = items.find((item) => item.label === "hp");
    assert(hp && hp.detail === expected && hp.data?.tuaNativeCompletion === true, JSON.stringify(result));
    const previous = expected === "number";
    assert(items.some((item) => item.label === (previous ? "old" : "fresh")));
    assert(!items.some((item) => item.label === (previous ? "fresh" : "old")));
    return { result, ms, revision: hp.data.tuaNativeRevision };
  }
  await client.start();
  try {
    const rootUri = pathToFileURL(root).href;
    await client.request("initialize", {
      processId: process.pid, rootUri, capabilities: {},
      workspaceFolders: [{ uri: rootUri, name: path.basename(root) }],
    });
    client.notify("initialized", {});
    client.notify("textDocument/didOpen", {
      textDocument: { uri: mainUri, languageId: "luau", version: 1, text: source },
    });
    // Readiness is an actual uncached native cursor, not a fabricated hit.
    const hover = await client.request("textDocument/hover", {
      textDocument: { uri: mainUri }, position: positionAfter(source, "local row0 = player.h"),
    });
    assert(hover);
    const initial = await query(source, 0, "number");
    const beforeRepeat = await health();
    const repeated = [];
    for (let index = 0; index < 20; index++) {
      const sample = await query(source, 0, "number");
      assert.deepEqual(sample.result, initial.result);
      repeated.push(sample.ms);
    }
    const afterRepeat = await health();
    assert(afterRepeat.memo.hits >= beforeRepeat.memo.hits + 19, JSON.stringify(afterRepeat.memo));
    report.operations.repeated = { samples: repeated, stats: statsForValues(repeated), beforeRepeat, afterRepeat };

    const varied = [];
    for (let cursor = 1; cursor <= 40; cursor++) {
      varied.push((await query(source, cursor, "number")).ms);
    }
    const afterVaried = await health();
    assert(afterVaried.memo.misses >= afterRepeat.memo.misses + 40);
    const evicted = await query(source, 0, "number");
    assert.deepEqual(evicted.result, initial.result);
    const afterEviction = await health();
    assert.equal(afterEviction.memo.misses, afterVaried.memo.misses + 1);
    report.operations.varied = { samples: varied, stats: statsForValues(varied), afterVaried, afterEviction };

    client.notify("textDocument/didOpen", {
      textDocument: { uri: depUri, languageId: "tua", version: 1, text: after },
    });
    const dependencyEdit = await query(source, 0, "string");
    assert(dependencyEdit.revision > initial.revision);
    const afterDependency = await health();
    assert(afterDependency.memo.entries <= 1, JSON.stringify(afterDependency.memo));
    const repeatEdit = await query(source, 0, "string");
    assert.deepEqual(repeatEdit.result, dependencyEdit.result);
    const afterDependencyRepeat = await health();
    report.operations.dependencyEdit = {
      firstMs: dependencyEdit.ms, repeatMs: repeatEdit.ms, afterDependency, afterDependencyRepeat,
    };

    const editedSource = "-- actual authored overlay\n" + source;
    client.notify("textDocument/didChange", {
      textDocument: { uri: mainUri, version: 2 }, contentChanges: [{ text: editedSource }],
    });
    const sourceEdit = await query(editedSource, 0, "string");
    assert(sourceEdit.revision > dependencyEdit.revision);
    const afterSource = await health();
    assert(afterSource.memo.entries <= 1);
    // Full request context is part of memo identity, even when native
    // suggestions are identical for two different trigger kinds.
    const alternate = await query(editedSource, 0, "string", 2);
    const afterAlternate = await health();
    assert(afterAlternate.memo.misses >= afterSource.memo.misses + 1);
    const alternateRepeat = await query(editedSource, 0, "string", 2);
    assert.deepEqual(alternateRepeat.result, alternate.result);
    report.operations.sourceEdit = { firstMs: sourceEdit.ms, afterSource, afterAlternate, final: await health() };
    // The separate definition presentation cache retains only ordinary,
    // actual checked authored locations, not a domain-specialized guess.
    async function definition(cursor) {
      const start = performance.now();
      const result = await client.request("textDocument/definition", {
        textDocument: { uri: mainUri },
        position: positionAfter(editedSource, `local row${cursor} = player.h`),
      });
      assert.equal(result.uri, depUri);
      return { result, ms: performance.now() - start };
    }
    const firstDefinition = await definition(0);
    assert.equal(firstDefinition.result.range.start.line, 0);
    const beforeDefinitions = await health();
    const repeatedDefinitions = [];
    for (let index = 0; index < 20; index++) {
      const value = await definition(0);
      assert.deepEqual(value.result, firstDefinition.result);
      repeatedDefinitions.push(value.ms);
    }
    const afterDefinitions = await health();
    assert(afterDefinitions.definition.hits >= beforeDefinitions.definition.hits + 19);
    const variedDefinition = await definition(1);
    assert.deepEqual(variedDefinition.result, firstDefinition.result);
    const afterVariedDefinition = await health();
    assert(afterVariedDefinition.definition.misses >= afterDefinitions.definition.misses + 1);
    client.notify("textDocument/didChange", {
      textDocument: { uri: depUri, version: 2 },
      contentChanges: [{ text: "-- new declaration position\n\n" + after }],
    });
    const movedDefinition = await definition(0);
    assert.equal(movedDefinition.result.range.start.line, 2);
    const afterMove = await health();
    assert(afterMove.definition.entries <= 1);
    report.operations.definition = {
      repeatedSamplesMs: repeatedDefinitions, repeatedStats: statsForValues(repeatedDefinitions),
      variedMs: variedDefinition.ms, movedMs: movedDefinition.ms,
      beforeDefinitions, afterDefinitions, afterVariedDefinition, afterMove,
    };

    async function inlays(line, expected) {
      const start = performance.now();
      const result = await client.request("textDocument/inlayHint", {
        textDocument: { uri: mainUri },
        range: { start: { line, character: 0 }, end: { line: line + 1, character: 0 } },
      });
      assert(result.some((item) => item.label === expected && item.position.line === line), JSON.stringify(result));
      return { result, ms: performance.now() - start };
    }
    const firstInlay = await inlays(2, ": string");
    const beforeInlays = await health();
    const repeatedInlays = [];
    for (let index = 0; index < 20; index++) {
      const value = await inlays(2, ": string");
      assert.deepEqual(value.result, firstInlay.result);
      repeatedInlays.push(value.ms);
    }
    const afterInlays = await health();
    assert.equal(afterInlays.inlay.hits, beforeInlays.inlay.hits + 20);
    const otherRange = await inlays(3, ": string");
    const afterRange = await health();
    assert.equal(afterRange.inlay.misses, afterInlays.inlay.misses + 1);
    client.notify("textDocument/didChange", {
      textDocument: { uri: depUri, version: 3 },
      contentChanges: [{ text: "return { hp = false }\n" }],
    });
    const editedInlay = await inlays(2, ": boolean");
    const afterEdit = await health();
    assert.equal(afterEdit.inlay.misses, afterRange.inlay.misses + 1);
    assert.equal(afterEdit.inlay.entries, 1);
    report.operations.inlay = {
      firstMs: firstInlay.ms, repeatedSamplesMs: repeatedInlays, repeatedStats: statsForValues(repeatedInlays),
      otherRangeMs: otherRange.ms, editedMs: editedInlay.ms, afterInlays, afterRange, afterEdit,
    };
    assert.equal(fs.readFileSync(mainPath, "utf8"), source);
    assert.equal(fs.readFileSync(depPath, "utf8"), before);
    report.status = "passed";
  } catch (error) {
    report.failures.push(error.message);
    report.status = "failed";
    throw error;
  } finally {
    persist();
    await client.request("shutdown", null);
    const done = client.done();
    client.notify("exit", null);
    await done;
  }
  console.log("PASS exact completion, definition and inlay memo, varied misses, LRU eviction, dependency and source overlays");
}

main().catch((error) => {
  console.error(error.stack);
  process.exitCode = 1;
});
