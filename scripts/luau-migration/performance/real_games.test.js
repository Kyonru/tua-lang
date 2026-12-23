"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const test = require("node:test");
const { cases, compare, diagnostic, manifest, gameRoot } = require("./real_games");

test("all frozen real-game source anchors retain actual authored candidate sites", () => {
  const root = path.resolve(__dirname, "../../../examples");
  for (const game of cases) {
    const source = fs.readFileSync(path.join(gameRoot(root, game.project), "src", game.file), "utf8");
    assert(source.includes(game.completion), game.project);
    assert(source.includes(game.hover), game.project);
  }
});

test("matched budgets use CLI medians and warm p95, never cold as a substitute", () => {
  const metric = (p50Ms, p95Ms, runs) => ({ p50Ms, p95Ms, runs });
  const report = (cli, warm, warmRuns = 20) => ({
    cli: Object.fromEntries(["check", "build-uncached", "build-cached"]
      .map((label) => [label, { stats: metric(cli, 999, 5) }])),
    summaries: {
      cold: { completion: metric(10, 100, 5), hover: metric(10, 100, 5) },
      warm: Object.fromEntries(["completion", "hover", "diagnostics"]
        .map((label) => [label, metric(1, warm, warmRuns)])),
      peakSampledRssMiB: 40,
    },
  });
  const baseline = report(100, 100);
  const rows = compare(baseline, report(104, 106));
  assert.equal(rows.check.status, "within-budget");
  assert.equal(rows["check-p95"].status, "informational");
  assert.equal(rows["cold-completion"].status, "informational");
  assert.equal(rows["warm-hover"].status, "over-budget");
  assert.equal(compare(baseline, report(100, 100, 19))["warm-diagnostics"].status, "unqualified");
});

test("diagnostic overlays use unique version lines, never rewrite the source return", async () => {
  let notify;
  let predicate;
  let release;
  const fake = {
    clearDiagnostics() {},
    waitForDiagnostics(uri, options) {
      assert.equal(uri, "file:///probe.tua");
      predicate = options.predicate;
      return new Promise((resolve) => { release = resolve; });
    },
    notify(method, params) {
      notify = params;
      assert.equal(method, "textDocument/didChange");
      const text = params.contentChanges[0].text;
      assert.match(text, /local _tuaM0Probe_3: number = "wrong"\nreturn value/);
      assert.equal(params.textDocument.version, 3);
      const line = text.slice(0, text.indexOf("_tuaM0Probe_3")).split("\n").length - 1;
      const notification = (code, row) => ({ params: { diagnostics: [{ code, range: { start: { line: row } } }] } });
      assert.equal(predicate(notification("TL1003", line)), false);
      assert.equal(predicate(notification("TL1100", line - 1)), false);
      assert.equal(predicate(notification("TL1100", line)), true);
      release();
    },
  };
  await diagnostic(fake, "file:///probe.tua", "local value = 7\nreturn value\n", 3, "TL1100");
  assert(notify);
});

test("disposable project manifest includes assets and source, not build or cache artifacts", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "tua-real-games-test-"));
  try {
    for (const [filename, text] of [
      ["src/main.tua", "return 7"],
      ["src/generated/asset.dat", "asset"],
      ["build/main.lua", "return 7"],
      [".tua-cache/check", "cache"],
    ]) {
      const file = path.join(root, filename);
      fs.mkdirSync(path.dirname(file), { recursive: true });
      fs.writeFileSync(file, text);
    }
    assert.deepEqual(Object.keys(manifest(root)), ["src/generated/asset.dat", "src/main.tua"]);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
