#!/usr/bin/env node
"use strict";

// Installed graphical VS Code host, isolated profile, staged *real* extension.
// M0's command-to-DOM-visible workload, not an LSP round-trip approximation.
const assert = require("node:assert/strict");
const crypto = require("node:crypto");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const net = require("node:net");
const { spawnSync } = require("node:child_process");
const { parseArgs } = require("node:util");
const { cases, gameRoot } = require("./real_games");
const extensionTools = path.resolve(__dirname, "../../../editors/vscode");
const { runTests } = require(path.join(extensionTools, "node_modules/@vscode/test-electron"));
const { localVSCodeExecutable } = require(path.join(extensionTools, "test/vscode-executable"));

// Same network-isolation policy as the existing real editor replay. CDP
// loopback remains available; built-in host services cannot contact a
// remote model, account, telemetry or update endpoint.
const SANDBOX_EXEC = "/usr/bin/sandbox-exec";
const NETWORK_POLICY = '(version 1) (allow default) (deny network-outbound (require-not (remote ip "localhost:*")))';
function shellQuote(value) {
  return "'" + value.replaceAll("'", "'\"'\"'") + "'";
}

function sha(file) {
  return crypto.createHash("sha256").update(fs.readFileSync(file)).digest("hex");
}

async function freePort() {
  const server = net.createServer();
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

async function main() {
  const { values } = parseArgs({ options: {
    extension: { type: "string" },
    projects: { type: "string" },
    project: { type: "string", default: "scene3d-windward-run" },
    out: { type: "string" },
    revision: { type: "string" },
    conditions: { type: "string" },
    baseline: { type: "string" },
  } });
  assert(values.extension && values.projects && values.out && values.revision,
    "required: --extension STAGED_EXTENSION --projects EXAMPLES_DIR --out NEW_DIR --revision SOURCE_REVISION");
  assert(["quiet", "discovery"].includes(values.conditions), "--conditions quiet|discovery required");
  const game = cases.find((item) => item.project === values.project);
  assert(game, "unknown real-game project");
  const vscodeExecutablePath = localVSCodeExecutable();
  assert(vscodeExecutablePath, "installed VS Code executable required; do not download an unspecified host");
  assert(process.platform === "darwin" && fs.existsSync(SANDBOX_EXEC),
    "matched real-editor host requires macOS loopback-only sandbox isolation");
  const extensionDevelopmentPath = path.resolve(values.extension);
  const server = path.join(extensionDevelopmentPath, "bin", process.platform === "win32" ? "tua.exe" : "tua");
  const manifestPath = path.join(extensionDevelopmentPath, "package.json");
  const extensionManifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  const extensionMain = path.join(extensionDevelopmentPath, extensionManifest.main);
  assert(fs.statSync(server).isFile() && fs.statSync(extensionMain).isFile(),
    "staged extension's real compiler and compiled JS entrypoint required");
  const output = path.resolve(values.out);
  fs.mkdirSync(output);
  const reportPath = path.join(output, "report.json");
  const meta = {
    revision: values.revision,
    conditions: values.conditions,
    project: game.project,
    vscodeExecutablePath,
    networkIsolation: { mechanism: SANDBOX_EXEC, policy: NETWORK_POLICY },
    extensionId: `${extensionManifest.publisher}.${extensionManifest.name}`,
    extensionVersion: extensionManifest.version,
    extensionManifestSha256: sha(manifestPath),
    extensionMainSha256: sha(extensionMain),
    binarySha256: sha(server),
    harnessSha256: sha(__filename),
    suiteSha256: sha(path.join(__dirname, "visible_editor_suite.js")),
    // Caller must schedule this without competing compilers/renderers.
    quietConditionsAttestation: values.conditions === "quiet",
    host: { arch: process.arch, platform: process.platform, release: os.release(), cpu: os.cpus()[0]?.model },
  };

  const root = fs.mkdtempSync(path.join(os.tmpdir(), "tua-visible-"));
  try {
    const project = path.join(root, "project");
    fs.cpSync(gameRoot(values.projects, game.project), project, {
      recursive: true,
      filter: (file) => !["build", "dist", ".tua-cache"].includes(path.basename(file)),
    });
    const authored = path.join(project, "src", game.file);
    meta.sourceSha256 = sha(authored);
    // Do not allow a research environment selector to replace the adopted
    // project route or record a different timing path.
    delete process.env.TUA_LUAU_MIGRATION_SPIKE;
    delete process.env.TUA_PROFILE_STREAM;
    // M0 opens a project with previously generated assets. Generate those
    // in the isolated copy, not a real user's workspace.
    const build = spawnSync(server, ["build", "--no-cache"], {
      cwd: project, encoding: "utf8", timeout: 180_000,
    });
    fs.writeFileSync(path.join(output, "prebuild.log"), (build.stdout || "") + (build.stderr || ""));
    if (build.error) throw build.error;
    assert.equal(build.status, 0, "project prebuild failed; see prebuild.log");
    const user = path.join(root, "user");
    fs.mkdirSync(path.join(user, "User"), { recursive: true });
    // Match M0's actual settings: no automatic suggestion/hints, no word
    // suggestions, no inline/model requests. Same command-trigger UI path.
    fs.writeFileSync(path.join(user, "User", "settings.json"), JSON.stringify({
      "telemetry.telemetryLevel": "off",
      "workbench.startupEditor": "none",
      "editor.quickSuggestions": false,
      "editor.suggestOnTriggerCharacters": false,
      "editor.inlineSuggest.enabled": false,
      "editor.parameterHints.enabled": false,
      "editor.wordBasedSuggestions": "off",
      "tua.server.path": server,
      "update.mode": "none",
      "extensions.autoUpdate": false,
      "extensions.autoCheckUpdates": false,
    }));
    const port = await freePort();
    const launcher = path.join(root, "sandboxed-code");
    fs.writeFileSync(launcher,
      `#!/bin/sh\nexec ${shellQuote(SANDBOX_EXEC)} -p ${shellQuote(NETWORK_POLICY)} ${shellQuote(vscodeExecutablePath)} "$@"\n`,
      { mode: 0o700 });
    try {
      await runTests({
        extensionDevelopmentPath,
        extensionTestsPath: path.join(__dirname, "visible_editor_suite.js"),
        vscodeExecutablePath: launcher,
        reuseMachineInstall: true,
        extensionTestsEnv: {
          TUA_VISIBLE_CDP_PORT: String(port),
          TUA_VISIBLE_REPORT: reportPath,
          TUA_VISIBLE_GAME: JSON.stringify(game),
          TUA_VISIBLE_EXTENSION_ID: meta.extensionId,
        },
        launchArgs: [
          project, "--disable-extensions", "--disable-workspace-trust",
          "--disable-extension=github.copilot", "--disable-extension=github.copilot-chat",
          "--skip-welcome", "--skip-release-notes",
          `--user-data-dir=${user}`, `--extensions-dir=${path.join(root, "extensions")}`,
          `--remote-debugging-port=${port}`,
        ],
      });
      assert.equal(sha(authored), meta.sourceSha256, "UI overlay mutated disk");
    } catch (error) {
      meta.hostFailure = error.message;
      throw error;
    } finally {
      const actual = fs.existsSync(reportPath) ? JSON.parse(fs.readFileSync(reportPath, "utf8")) : null;
      const report = { ...meta, ...(actual || { failures: ["test host produced no report"] }) };
      if (values.baseline && actual) {
        const baseline = JSON.parse(fs.readFileSync(values.baseline, "utf8"));
        report.baselineSha256 = sha(values.baseline);
        assert.equal(baseline.vscode, report.vscode, "visible host version mismatch");
        assert.equal(baseline.conditions, report.conditions, "visible conditions must match");
        assert.deepEqual(baseline.host, report.host, "visible physical host/OS must match");
        assert.deepEqual(baseline.networkIsolation, report.networkIsolation, "visible network policy mismatch");
        assert.equal(baseline.harnessSha256, report.harnessSha256, "rerun baseline with the same harness");
        assert.equal(baseline.suiteSha256, report.suiteSha256, "rerun baseline with the same widget suite");
        for (const key of ["completionNeedle", "hoverNeedle", "repeat"]) {
          assert.equal(baseline[key], report[key], `visible workload mismatch: ${key}`);
        }
        assert.equal(baseline.failures.length, 0, "visible baseline contains failures");
        report.comparison = {};
        for (const label of ["completion", "hover"]) {
          const old = baseline[label + "Stats"];
          const next = report[label + "Stats"];
          if (!old || !next || old.runs !== next.runs) {
            report.comparison[label] = { status: "unqualified" };
          } else {
            const changePercent = (next.p95Ms / old.p95Ms - 1) * 100;
            report.comparison[label] = {
              baselineP95Ms: old.p95Ms, candidateP95Ms: next.p95Ms, changePercent,
              maxRegressionPercent: 5,
              status: changePercent <= 5 ? "within-budget" : "over-budget",
            };
          }
        }
      }
      report.status = report.failures.length || report.hostFailure ? "failed-workload"
        : values.conditions === "discovery" ? "discovery-only"
        : report.comparison && Object.values(report.comparison).some((row) => row.status !== "within-budget")
          ? "budget-review-required" : report.comparison ? "within-budget" : "measured";
      fs.writeFileSync(reportPath, JSON.stringify(report, null, 2) + "\n");
      if (report.comparison && Object.values(report.comparison).some((row) => row.status !== "within-budget")) {
        process.exitCode = 2;
      }
    }
  } catch (error) {
    if (!fs.existsSync(reportPath)) {
      fs.writeFileSync(reportPath, JSON.stringify({ ...meta, failures: [error.message] }, null, 2) + "\n");
    }
    throw error;
  } finally {
    // Only this process's disposable project/profile/extension directory.
    fs.rmSync(root, { recursive: true, force: true });
  }
}

main().catch((error) => {
  console.error(error.stack);
  process.exitCode = 1;
});
