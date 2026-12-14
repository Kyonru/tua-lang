"use strict";

const fs = require("fs");
const path = require("path");
const { execFile } = require("child_process");
const {
  LspClient,
  cacheHitRate,
  completionItems,
  delay,
  pathToFileURL,
  positionAfter,
  profileSpans,
  repositoryState,
  resolveCommand,
  statsForValues,
} = require("./lsp-profile-common");
const {
  fixtureDefinitions,
  generateRepresentativeFixtures,
} = require("../../../scripts/generate-lsp-benchmarks");

const repoRoot = path.resolve(__dirname, "../../..");
const command = resolveCommand(process.argv[2] || "target/release/tua");
const fixtureRoot = path.resolve(
  process.env.TUA_REPRESENTATIVE_FIXTURE_ROOT ||
    path.join(repoRoot, "target", "tua-benchmarks", "lsp-representative"),
);
const outputPath = path.resolve(
  process.env.TUA_REPRESENTATIVE_PROFILE_OUT ||
    path.join(repoRoot, "target", "tua-speed", "representative-profile.json"),
);
const fixtureNames = stringListEnv(
  "TUA_REPRESENTATIVE_FIXTURES",
  fixtureDefinitions.map((fixture) => fixture.name),
);
const coldRepeat = numberEnv("TUA_REPRESENTATIVE_COLD_REPEAT", 2);
const warmRepeat = numberEnv("TUA_REPRESENTATIVE_WARM_REPEAT", 5);
const contentionRepeat = numberEnv("TUA_REPRESENTATIVE_CONTENTION_REPEAT", 3);
const backgroundBurst = numberEnv("TUA_REPRESENTATIVE_BACKGROUND_BURST", 32);
const contentionDelayMs = numberEnv("TUA_REPRESENTATIVE_CONTENTION_DELAY_MS", 10);
const requestTimeoutMs = numberEnv("TUA_LSP_REQUEST_TIMEOUT_MS", 60000);
const workspaceWarmTimeoutMs = numberEnv("TUA_REPRESENTATIVE_WARM_TIMEOUT_MS", 120000);
const completionP95BudgetMs = numberEnv(
  "TUA_REPRESENTATIVE_COMPLETION_P95_BUDGET_MS",
  10000,
);
const warmCompletionP95BudgetMs = numberEnv("TUA_REPRESENTATIVE_WARM_COMPLETION_P95_BUDGET_MS", completionP95BudgetMs);
const memoryBudgetMiB = numberEnv("TUA_REPRESENTATIVE_MEMORY_BUDGET_MIB", 2048);
// Opt in to per-phase RSS summaries when investigating a peak. The default
// report retains its existing compact memory shape.
const memoryPhases = booleanEnv("TUA_REPRESENTATIVE_MEMORY_PHASES", false);
const inlineServerP95BudgetMs = numberEnv(
  "TUA_REPRESENTATIVE_INLINE_SERVER_P95_BUDGET_MS",
  10000,
);
const inlineWorkerP95BudgetMs = numberEnv(
  "TUA_REPRESENTATIVE_INLINE_WORKER_P95_BUDGET_MS",
  20,
);
const inlineBackendP95BudgetMs = numberEnv(
  "TUA_REPRESENTATIVE_INLINE_BACKEND_P95_BUDGET_MS",
  20,
);
const inlineEndToEndP95BudgetMs = numberEnv(
  "TUA_REPRESENTATIVE_INLINE_E2E_P95_BUDGET_MS",
  10000,
);
const diagnosticsP95BudgetMs = numberEnv(
  "TUA_REPRESENTATIVE_DIAGNOSTICS_P95_BUDGET_MS",
  10000,
);
const baselineOnly = booleanEnv("TUA_REPRESENTATIVE_BASELINE_ONLY", false);
const fixtureLanguage = process.env.TUA_REPRESENTATIVE_LANGUAGE || (baselineOnly ? "legacy" : "luau");
if (!["legacy", "luau"].includes(fixtureLanguage)) {
  throw new Error("TUA_REPRESENTATIVE_LANGUAGE must be luau or legacy");
}
if (baselineOnly && fixtureLanguage !== "legacy") {
  throw new Error("baseline compatibility must use the explicit legacy fixtures");
}
const adopted = fixtureLanguage === "luau";
const diagnosticsOnly = booleanEnv("TUA_REPRESENTATIVE_DIAGNOSTICS_ONLY", false);
const inlineStatistical = booleanEnv("TUA_REPRESENTATIVE_INLINE_STATISTICAL", false);
// The client's local request timeout. When set, contended request age above it
// fails the delivery check: the editor would already have discarded the result.
const inlineDeliveryP95BudgetMs = optionalNumberEnv(
  "TUA_REPRESENTATIVE_INLINE_DELIVERY_P95_BUDGET_MS",
);
const minimumReturnedAtMostOneParseRate = 0.5;

(async () => {
  const manifest = generateRepresentativeFixtures(fixtureRoot, fixtureNames, { language: fixtureLanguage });
  const fixtures = [];

  console.log("# Tua representative LSP profile");
  console.log(`command: ${command}`);
  console.log(
    `mode: ${diagnosticsOnly ? "diagnostics-only" : "full"}` +
      `${baselineOnly ? " (baseline compatibility)" : ""}`,
  );
  console.log(`language: ${fixtureLanguage}`);
  console.log(`fixtures: ${fixtureNames.join(", ")}`);
  console.log(
    `cold: ${coldRepeat}, warm: ${warmRepeat}, contention: ${contentionRepeat}, ` +
      `background burst: ${backgroundBurst}`,
  );

  for (const fixture of manifest.fixtures) {
    const root = path.join(fixtureRoot, fixture.name);
    const startedAt = Date.now();
    console.log(`\nprofiling ${fixture.name}...`);
    const heartbeat = setInterval(() => {
      const elapsedSeconds = Math.round((Date.now() - startedAt) / 1000);
      console.log(`profiling ${fixture.name}... ${elapsedSeconds}s elapsed`);
    }, 30_000);
    heartbeat.unref();

    let result;
    try {
      result = await profileFixture(root, fixture);
    } catch (error) {
      // Preserve an explicit failed workload in the report; a timeout or
      // unsupported operation can never disappear as an empty passing set.
      result = { ...fixture, failure: { message: error.message, stack: error.stack } };
    } finally {
      clearInterval(heartbeat);
    }

    fixtures.push(result);
    if (result.failure) console.error(`${fixture.name}: ${result.failure.message}`);
    else printFixture(result);
  }

  const report = {
    schemaVersion: 2,
    command,
    repository: repositoryState(repoRoot),
    mode: diagnosticsOnly ? "diagnostics-only" : "full",
    baselineCompatibility: baselineOnly,
    configuration: {
      coldRepeat,
      warmRepeat,
      contentionRepeat,
      backgroundBurst,
      contentionDelayMs,
      requestTimeoutMs,
      workspaceWarmTimeoutMs,
      profileEnabled: !diagnosticsOnly,
      fixtureLanguage,
      inlineStatistical,
    },
    thresholds: {
      completionP95BudgetMs,
      warmCompletionP95BudgetMs,
      memoryBudgetMiB,
      inlineServerP95BudgetMs,
      inlineWorkerP95BudgetMs,
      inlineBackendP95BudgetMs,
      inlineEndToEndP95BudgetMs,
      inlineDeliveryP95BudgetMs,
      diagnosticsP95BudgetMs,
      minimumReturnedAtMostOneParseRate,
      maximumStaleResults: 0,
      maximumValidationFailures: 0,
    },
    fixtureManifest: manifest,
    fixtures,
  };
  report.checks = regressionChecks(report);
  report.passed = Object.values(report.checks).every((check) => check.passed);
  const failures = Object.values(report.checks).flatMap((check) => check.failures);

  fs.mkdirSync(path.dirname(outputPath), { recursive: true });
  fs.writeFileSync(outputPath, `${JSON.stringify(report, null, 2)}\n`, "utf8");
  console.log(`\nwrote ${outputPath}`);

  if (failures.length > 0) {
    throw new Error(`representative benchmark regression:\n- ${failures.join("\n- ")}`);
  }
})().catch((error) => {
  console.error(error.stack || error.message);
  process.exit(1);
});

function sampleMemory(pid) {
  const result = {
    peakKiB: 0,
    samples: 0,
    phases: {},
    phase: "open",
    setPhase(phase) { this.phase = phase; },
    stop: () => clearInterval(timer),
  };
  let pending = false;
  const sample = () => {
    if (pending) return;
    pending = true;
    const phase = result.phase;
    execFile("ps", ["-o", "rss=", "-p", String(pid)], { timeout: 1000 }, (error, stdout) => {
      pending = false;
      const value = Number(stdout.trim());
      if (!error && Number.isFinite(value) && value > 0) {
        result.samples += 1;
        result.peakKiB = Math.max(result.peakKiB, value);
        if (memoryPhases) {
          const entry = result.phases[phase] || { peakKiB: 0, firstKiB: value, lastKiB: value, samples: 0 };
          entry.peakKiB = Math.max(entry.peakKiB, value);
          entry.lastKiB = value;
          entry.samples += 1;
          result.phases[phase] = entry;
        }
      }
    });
  };
  const timer = setInterval(sample, 100);
  timer.unref();
  sample();
  return result;
}

async function profileFixture(root, fixture) {
  const coldValues = metricValues();
  const validationFailures = validationFailureCounts();

  for (let round = 0; !diagnosticsOnly && round < coldRepeat; round += 1) {
    for (const label of Object.keys(coldValues)) {
      const session = await openSession(root);

      try {
        const request = representativeRequestPlan(session.main).find(
          (candidate) => candidate.label === label,
        );
        const sample = await timedRequest(session.client, request);

        coldValues[request.label].push(sample.elapsedMs);
        validationFailures[request.label] += Number(!validResult(request.label, sample.result));
      } finally {
        await closeSession(session.client);
      }
    }
  }

  const warmValues = metricValues();
  const session = await openSession(root);
  const memory = sampleMemory(session.client.child.pid);
  let contention;
  let cacheStats;
  let health;
  let inlineProfile;
  let workspaceWarm;

  try {
    const plan = diagnosticsOnly ? [] : representativeRequestPlan(session.main);

    memory.setPhase("prime");
    for (const request of plan) {
      const sample = await timedRequest(session.client, request);

      validationFailures[request.label] += Number(!validResult(request.label, sample.result));
    }

    memory.setPhase("workspaceWarm");
    workspaceWarm = adopted
      ? await waitForNativeRetainedEntry(session.client, session.main, root, fixture)
      : await waitForWorkspaceWarm(session.client);

    memory.setPhase("warmRequests");
    for (let round = 0; round < warmRepeat; round += 1) {
      for (const request of plan) {
        const sample = await timedRequest(session.client, request);

        warmValues[request.label].push(sample.elapsedMs);
        validationFailures[request.label] += Number(!validResult(request.label, sample.result));
      }
    }

    memory.setPhase("contention");
    contention = await profileContention(session.client, session.main);
    memory.setPhase("final");
    validationFailures.contentionCompletion += contention.validationFailures;
    cacheStats = await currentCacheStats(session.client);
    health = baselineOnly ? null : await session.client.request("tua/health", null);
    inlineProfile = baselineOnly ? null : inlineProfileStats(session.client.stderr);
  } finally {
    memory.stop();
    await closeSession(session.client);
  }

  return {
    name: fixture.name,
    memory: {
      peakMiB: memory.peakKiB / 1024,
      samples: memory.samples,
      ...(memoryPhases ? { phases: Object.fromEntries(
        Object.entries(memory.phases).map(([name, phase]) => [name, {
          peakMiB: phase.peakKiB / 1024,
          firstMiB: phase.firstKiB / 1024,
          lastMiB: phase.lastKiB / 1024,
          samples: phase.samples,
        }]),
      ) } : {}),
    },
    kind: fixture.kind,
    ...(fixture.graphShape ? { graphShape: fixture.graphShape } : {}),
    sourceFileCount: fixture.sourceFileCount,
    sourceLineCount: fixture.sourceLineCount,
    contentHash: fixture.contentHash,
    latency: Object.fromEntries(
      Object.keys(coldValues).map((label) => [
        label,
        {
          cold: statsForValues(coldValues[label]),
          warm: statsForValues(warmValues[label]),
        },
      ]),
    ),
    rawSamples: {
      cold: coldValues,
      warm: warmValues,
      completionAfterChange: contention.completionRequestAges,
      background: contention.backgroundRequestAges,
      inline: contention.inlineRequestAges,
      diagnosticsAfterChange: contention.diagnosticsRequestAges,
    },
    requestAge: {
      completionAfterChange: statsForValues(contention.completionRequestAges),
      inlineAfterChange: baselineOnly
        ? null
        : statsForValues(contention.inlineSuccessfulRequestAges),
      inlineAllAfterChange: baselineOnly ? null : statsForValues(contention.inlineRequestAges),
      diagnosticsAfterChange: statsForValues(contention.diagnosticsRequestAges),
      background: statsForValues(contention.backgroundRequestAges),
    },
    cache: {
      hitRates: cacheHitRates(cacheStats),
      raw: cacheStats,
    },
    ...(adopted ? { nativeLuau: cacheStats.nativeLuau } : {}),
    inlineCompletion: baselineOnly
      ? null
      : {
          responses: contention.inlineResponses,
          requestErrors: contention.inlineRequestErrors,
          nonEmptyResponses: contention.inlineNonEmptyResponses,
          profile: inlineProfile,
          serverRequest: methodLatency(health, "tua/localInlineCompletion"),
          counters: cacheStats.inlineCompletion || null,
        },
    diagnostics: {
      firstPublishAfterChange: statsForValues(contention.diagnosticsRequestAges),
      samplesMs: contention.diagnosticsRequestAges,
    },
    health,
    workspaceWarm,
    contention: {
      rounds: contentionRepeat,
      backgroundRequests: contention.backgroundRequests,
      cancelledRequests: contention.cancelledRequests,
      contentModifiedResponses: contention.contentModifiedResponses,
      requestCancelledResponses: contention.requestCancelledResponses,
      cancellationRate:
        contention.backgroundRequests === 0
          ? 0
          : contention.cancelledRequests / contention.backgroundRequests,
      resultsAfterChange: contention.resultsAfterChange,
      staleResultCount: contention.staleResultCount,
      freshCompletionCount: contention.freshCompletionCount,
      validDocumentCompletionCount: contention.validDocumentCompletionCount,
      invalidDocumentCompletionCount: contention.invalidDocumentCompletionCount,
      invalidDocumentCompletionSuccesses: contention.invalidDocumentCompletionSuccesses,
    },
    validationFailures: {
      byRequest: validationFailures,
      total: Object.values(validationFailures).reduce((sum, count) => sum + count, 0),
    },
  };
}

async function waitForWorkspaceWarm(client) {
  const started = process.hrtime.bigint();
  const deadline = Date.now() + workspaceWarmTimeoutMs;
  let polls = 0;
  let stats;

  do {
    stats = await client.request("tua/cacheStats", null);
    polls += 1;
    const warm = stats.workspaceWarm || {};
    const discovered = Number(warm.discovered || 0);
    const finished = Number(warm.warmed || 0) + Number(warm.failed || 0);
    const queued = Number(warm.queuedHigh || 0) + Number(warm.queuedLow || 0);
    const snapshotFinished =
      warm.snapshotReadyRevision != null || warm.snapshotFailedRevision != null;

    if (finished >= discovered && queued === 0 && snapshotFinished) {
      return {
        completed: warm.snapshotReadyRevision != null && Number(warm.failed || 0) === 0,
        elapsedMs: elapsedMs(started, process.hrtime.bigint()),
        polls,
        state: warm,
      };
    }
    await delay(25);
  } while (Date.now() < deadline);

  return {
    completed: false,
    elapsedMs: elapsedMs(started, process.hrtime.bigint()),
    polls,
    state: stats?.workspaceWarm || null,
  };
}

async function waitForNativeRetainedEntry(client, main, root, fixture) {
  // Native analysis lazily retains only the actual requested dependency
  // closure. Do not invoke a legacy whole-project warm-up to fabricate the
  // old snapshotReady counters, or accept zero/missing metrics as readiness.
  const started = process.hrtime.bigint();
  const deadline = Date.now() + workspaceWarmTimeoutMs;
  let polls = 0;
  let state = null;
  const plan = representativeRequestPlan(main);
  const completion = plan.find((item) => item.label === "completion");
  const hover = plan.find((item) => item.label === "hover");
  do {
    const sample = await timedRequest(client, completion);
    if (!validNativeCompletion(sample.result)) {
      throw new Error(`${fixture.name}: no actual typed native completion at retained-entry probe`);
    }
    // The coordinator may now retain an exact already-published native
    // completion presentation. Verify that the underlying same-entry
    // Frontend is genuinely warm with a non-memoized upstream cursor.
    const nativeHover = await timedRequest(client, hover);
    if (!nativeHover.result) {
      throw new Error(`${fixture.name}: no actual native hover at retained-entry probe`);
    }
    const stats = await client.request("tua/cacheStats", null);
    polls += 1;
    const native = stats.nativeLuau;
    if (!native || native.error) {
      throw new Error(`${fixture.name}: adopted server omitted actual native health: ${JSON.stringify(native)}`);
    }
    if (native.busy) {
      await delay(25);
      continue;
    }
    state = native.sessions?.[root] || Object.values(native.sessions || {}).find((session) => session.entry === main.path);
    const metrics = state?.metrics;
    // All ordinary project fixtures import every provider module. Graph
    // fixtures may intentionally have disconnected type-only components.
    const minimumRetained = fixture.kind === "project" || fixture.kind === "single"
      ? fixture.sourceFileCount : 1;
    if (state?.revision === native.revision && state.entry === main.path && state.status === "checked"
        && metrics?.preparedSnapshotReused && metrics?.hostInputsReused
        && metrics.retainedModules >= minimumRetained && metrics.validatedModules === 0
        && metrics.checkedModules.length === 0 && !metrics.frontendRebuilt) {
      return {
        completed: true,
        strategy: "retained-native-entry-closure",
        elapsedMs: elapsedMs(started, process.hrtime.bigint()),
        polls, state,
      };
    }
    await delay(25);
  } while (Date.now() < deadline);
  return {
    completed: false,
    strategy: "retained-native-entry-closure",
    elapsedMs: elapsedMs(started, process.hrtime.bigint()),
    polls, state,
  };
}

function validNativeCompletion(result) {
  const label = completionItems(result).find((item) => item.label === "label");
  return Boolean(label && label.detail === "string" && label.data?.tuaNativeCompletion === true);
}

function endPosition(text) {
  const lines = text.split("\n");
  return { line: lines.length - 1, character: lines[lines.length - 1].length };
}

async function currentCacheStats(client) {
  const deadline = Date.now() + requestTimeoutMs;
  do {
    const stats = await client.request("tua/cacheStats", null);
    if (!adopted || !stats.nativeLuau?.busy) return stats;
    await delay(25);
  } while (Date.now() < deadline);
  throw new Error("native session health remained busy");
}

async function openSession(root) {
  const env = { ...process.env };
  delete env.TUA_LUAU_MIGRATION_SPIKE;
  const client = new LspClient(command, root, {
    env: {
      ...env,
      // Cross-version diagnostics comparisons must not make the candidate pay
      // for inline-only profile spans that do not exist in the baseline.
      TUA_PROFILE: diagnosticsOnly ? "0" : process.env.TUA_PROFILE || "1",
    },
    requestTimeoutMs,
  });
  const mainPath = path.join(root, "src", "main.tua");

  if (!fs.existsSync(mainPath)) {
    throw new Error(`${root}: generated fixture has no main.tua`);
  }
  const main = {
    path: mainPath,
    uri: pathToFileURL(mainPath).href,
    text: fs.readFileSync(mainPath, "utf8"),
  };

  await client.start();
  await client.request("initialize", {
    processId: process.pid,
    rootUri: pathToFileURL(root).href,
    capabilities: {},
    workspaceFolders: [{ uri: pathToFileURL(root).href, name: path.basename(root) }],
  });
  client.notify("initialized", {});
  if (!baselineOnly) {
    client.notify("workspace/didChangeConfiguration", {
      settings: {
        tua: {
          completion: {
            inline: {
              enabled: true,
              sources: { statistical: inlineStatistical },
            },
          },
        },
      },
    });
  }

  client.notify("textDocument/didOpen", {
    textDocument: {
      uri: main.uri,
      languageId: "tua",
      version: 1,
      text: main.text,
    },
  });

  const activeMain = {
    ...main,
    text: `${main.text}\n-- Representative benchmark active-document synchronization.\n`,
    version: 2,
  };

  client.notify("textDocument/didChange", {
    textDocument: { uri: main.uri, version: activeMain.version },
    contentChanges: [{ text: activeMain.text }],
  });

  return { client, main: activeMain };
}

async function closeSession(client) {
  await client.request("shutdown", null);
  const done = client.done();
  client.notify("exit", null);
  await done;
}

function representativeRequestPlan(main) {
  const textDocument = { uri: main.uri };
  const end = endPosition(main.text);

  return [
    {
      label: "completion",
      method: "textDocument/completion",
      params: {
        textDocument,
        position: positionAfter(main.text, "profile_completion_probe = profile_primary.la"),
        context: { triggerKind: 1 },
      },
    },
    {
      label: "hover",
      method: "textDocument/hover",
      params: {
        textDocument,
        position: positionAfter(main.text, "profile_hover_probe = "),
      },
    },
    {
      label: "definition",
      method: "textDocument/definition",
      params: {
        textDocument,
        position: positionAfter(main.text, "profile_definition_probe = "),
      },
    },
    {
      label: "inlayHint",
      method: "textDocument/inlayHint",
      params: {
        textDocument,
        range: {
          start: { line: 0, character: 0 },
          // Exact EOF is the same whole-document range as M0's oversized
          // request, without relying on a server-specific clamp.
          end,
        },
      },
    },
  ];
}

async function timedRequest(client, request) {
  const started = process.hrtime.bigint();
  const result = await client.request(request.method, request.params);

  return {
    result,
    elapsedMs: elapsedMs(started, process.hrtime.bigint()),
  };
}

async function profileContention(client, main) {
  const completionRequestAges = [];
  const inlineRequestAges = [];
  const inlineSuccessfulRequestAges = [];
  const diagnosticsRequestAges = [];
  const backgroundRequestAges = [];
  let currentText = main.text;
  let version = main.version;
  let backgroundRequests = 0;
  let cancelledRequests = 0;
  let contentModifiedResponses = 0;
  let requestCancelledResponses = 0;
  let resultsAfterChange = 0;
  let staleResultCount = 0;
  let freshCompletionCount = 0;
  let validDocumentCompletionCount = 0;
  let invalidDocumentCompletionCount = 0;
  let invalidDocumentCompletionSuccesses = 0;
  let validationFailures = 0;
  let inlineResponses = 0;
  let inlineRequestErrors = 0;
  let inlineNonEmptyResponses = 0;

  for (let round = 0; round < contentionRepeat; round += 1) {
    const background = [];
    const preEditBackground = Math.min(backgroundBurst, 8);

    const startBackground = (index, source, sentBeforeChange) => {
      const end = endPosition(source);
      const startLine = index % Math.max(1, Math.min(end.line, backgroundBurst));
      const handle = client.startRequest("textDocument/inlayHint", {
        textDocument: { uri: main.uri },
        range: {
          start: { line: startLine, character: 0 },
          end,
        },
      });

      background.push({ response: observeRequest(handle), sentBeforeChange });
    };
    for (let index = 0; index < preEditBackground; index += 1) {
      startBackground(index, currentText, true);
    }

    await delay(contentionDelayMs);

    version += 1;
    const probe = `profile_contention_probe_${String(round + 1).padStart(2, "0")}`;
    const diagnosticProbe = `profile_missing_diagnostic_${String(round + 1).padStart(2, "0")}`;
    const invalidProbe = `profile_invalid_syntax_${String(round + 1).padStart(2, "0")}`;
    const temporarilyInvalid = round === 0;
    const inlineComplete = "print(profile_primary, profile_primary)";
    const inlinePartialPrefix = "print(profile_primary, profile_pri";
    const inlinePartial = `${inlinePartialPrefix})`;
    const invalidLine = temporarilyInvalid ? `local ${invalidProbe} = )\n` : "";
    currentText = insertBeforeReturn(
      main.text,
      `local ${probe} = profile_primary.label\n` +
        `print(${diagnosticProbe})\n` +
        invalidLine +
        `${inlineComplete}\n${inlineComplete}\n${inlinePartial}\n`,
    );
    const invalidLineIndex = temporarilyInvalid
      ? lineIndexContaining(currentText, invalidProbe)
      : undefined;
    client.clearDiagnostics();
    const changedAt = process.hrtime.bigint();
    const diagnostics = client
      .waitForDiagnostics(main.uri, {
        timeoutMs: Math.min(requestTimeoutMs, 10000),
        predicate: (message) =>
          diagnosticsContain(message, diagnosticProbe) ||
          (temporarilyInvalid && diagnosticsTouchLine(message, invalidLineIndex)),
      })
      .then(() => elapsedMs(changedAt, process.hrtime.bigint()));
    client.notify("textDocument/didChange", {
      textDocument: { uri: main.uri, version },
      contentChanges: [{ text: currentText }],
    });

    const inline = baselineOnly
      ? null
      : observeRequest(
          client.startRequest("tua/localInlineCompletion", {
            textDocument: { uri: main.uri },
            position: positionAfterLast(currentText, inlinePartialPrefix),
            documentVersion: version,
          }),
        );
    const completion = observeRequest(
      client.startRequest("textDocument/completion", {
        textDocument: { uri: main.uri },
        position: positionAfter(currentText, `${probe} = profile_primary.la`),
        context: { triggerKind: 1 },
      }),
    );
    for (let index = preEditBackground; index < backgroundBurst; index += 1) {
      startBackground(index, currentText, false);
    }
    backgroundRequests += background.length;
    const [fresh, inlineResult, diagnosticsAge] = await Promise.all([
      completion,
      inline,
      diagnostics,
    ]);
    diagnosticsRequestAges.push(diagnosticsAge);
    const items = completionItems(fresh.message.result);
    const freshCompletion = !fresh.message.error && items.some((item) => item.label === "label"
      && (!adopted || (item.detail === "string" && item.data?.tuaNativeCompletion === true)));

    completionRequestAges.push(fresh.ageMs);
    freshCompletionCount += Number(freshCompletion);
    if (temporarilyInvalid) {
      invalidDocumentCompletionCount += 1;
      invalidDocumentCompletionSuccesses += Number(freshCompletion);
    } else {
      validDocumentCompletionCount += 1;
      validationFailures += Number(!freshCompletion);
    }
    if (inlineResult) {
      inlineRequestAges.push(inlineResult.ageMs);
      if (!inlineResult.message.error) {
        inlineSuccessfulRequestAges.push(inlineResult.ageMs);
      }
      inlineResponses += 1;
      inlineRequestErrors += Number(Boolean(inlineResult.message.error));
      inlineNonEmptyResponses += Number(
        Array.isArray(inlineResult.message.result?.items) &&
          inlineResult.message.result.items.length > 0,
      );
    }

    // A response received before the new-version completion may have already
    // left the server before it processed didChange. The validated completion
    // is the protocol barrier that proves the change has been observed.
    const responses = await Promise.all(
      background.map(async ({ response, sentBeforeChange }) => ({
        response: await response,
        sentBeforeChange,
      })),
    );
    for (const { response, sentBeforeChange } of responses) {
      backgroundRequestAges.push(response.ageMs);

      const code = response.message.error?.code;
      if (code === -32801) {
        contentModifiedResponses += 1;
        cancelledRequests += 1;
      } else if (code === -32800) {
        requestCancelledResponses += 1;
        cancelledRequests += 1;
      }

      if (
        sentBeforeChange &&
        response.message.result !== undefined &&
        response.receivedAt > fresh.receivedAt
      ) {
        resultsAfterChange += 1;
        staleResultCount += 1;
      }
    }
  }

  return {
    completionRequestAges,
    inlineRequestAges,
    inlineSuccessfulRequestAges,
    diagnosticsRequestAges,
    backgroundRequestAges,
    backgroundRequests,
    cancelledRequests,
    contentModifiedResponses,
    requestCancelledResponses,
    resultsAfterChange,
    staleResultCount,
    freshCompletionCount,
    validDocumentCompletionCount,
    invalidDocumentCompletionCount,
    invalidDocumentCompletionSuccesses,
    validationFailures,
    inlineResponses,
    inlineRequestErrors,
    inlineNonEmptyResponses,
  };
}

function insertBeforeReturn(source, insertion) {
  const returnStart = source.lastIndexOf("\nreturn {");

  if (returnStart === -1) {
    return `${source}\n${insertion}`;
  }

  return `${source.slice(0, returnStart + 1)}${insertion}${source.slice(returnStart + 1)}`;
}

function positionAfterLast(source, needle) {
  const offset = source.lastIndexOf(needle);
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

function lineIndexContaining(source, needle) {
  return source.slice(0, source.indexOf(needle)).split("\n").length - 1;
}

function diagnosticsContain(message, text) {
  return (message?.params?.diagnostics || []).some((diagnostic) =>
    JSON.stringify(diagnostic).includes(text),
  );
}

function diagnosticsTouchLine(message, line) {
  return (message?.params?.diagnostics || []).some(
    (diagnostic) => diagnostic?.range?.start?.line === line,
  );
}

function inlineProfileStats(stderr) {
  const exact = (name) =>
    statsForValues(
      profileSpans(stderr, name)
        .filter((span) => span.name === name)
        .map((span) => span.elapsedMs),
    );

  const coordinatorActive = {};
  for (const span of profileSpans(stderr, "inline.coordinator.active")) {
    const values = coordinatorActive[span.name] || [];
    values.push(span.elapsedMs);
    coordinatorActive[span.name] = values;
  }
  const coordinatorFinish = {};
  for (const span of profileSpans(stderr, "inline.coordinator.finish")) {
    const values = coordinatorFinish[span.name] || [];
    values.push(span.elapsedMs);
    coordinatorFinish[span.name] = values;
  }

  return {
    queue: exact("lsp.queue tua/localInlineCompletion"),
    preparation: exact("inline.request.prepare"),
    workerExecution: exact("lsp.request tua/localInlineCompletion"),
    coreBackend: exact("inline.request.core"),
    semantic: exact("inline.semantic"),
    recall: exact("inline.recall"),
    validation: exact("inline.validate"),
    coordinatorActive: Object.fromEntries(
      Object.entries(coordinatorActive).map(([name, values]) => [name, statsForValues(values)]),
    ),
    coordinatorFinish: Object.fromEntries(
      Object.entries(coordinatorFinish).map(([name, values]) => [name, statsForValues(values)]),
    ),
  };
}

function methodLatency(health, method) {
  return (
    health?.latency?.methods?.find((candidate) => candidate.method === method) || {
      count: 0,
      p95Ms: 0,
      maxMs: 0,
    }
  );
}

function observeRequest(handle) {
  return handle.response.then((message) => {
    const receivedAt = process.hrtime.bigint();

    return {
      message,
      receivedAt,
      ageMs: elapsedMs(handle.sentAt, receivedAt),
    };
  });
}

function metricValues() {
  return {
    completion: [],
    hover: [],
    definition: [],
    inlayHint: [],
  };
}

function validationFailureCounts() {
  return {
    completion: 0,
    hover: 0,
    definition: 0,
    inlayHint: 0,
    contentionCompletion: 0,
  };
}

function validResult(label, result) {
  switch (label) {
    case "completion":
      return adopted ? validNativeCompletion(result)
        : completionItems(result).some((item) => item.label === "label");
    case "hover":
      return Boolean(result && result.contents);
    case "definition":
      return Array.isArray(result) ? result.length > 0 : Boolean(result && result.uri);
    case "inlayHint":
      return Array.isArray(result) && result.length > 0;
    default:
      return false;
  }
}

function cacheHitRates(stats) {
  return {
    ...Object.fromEntries(
      [
        "parse",
        "hir",
        "scope",
        "typeEnvironment",
        "diagnostics",
        "moduleExports",
        "requireEdges",
        "symbolIndex",
        "usageIndex",
        "completionContext",
      ].map((name) => [name, cacheHitRate(stats[name])]),
    ),
    inlineCurrentFile: cacheHitRate(stats.inlineCompletion?.cachePeek),
  };
}

// Groups regression failures by the gate prerequisite they decide. A check
// appears only when this mode evaluates it, so a missing check never reads as
// a pass.
function regressionChecks(report) {
  const inlineEvaluated = !baselineOnly && !diagnosticsOnly;
  const names = ["general"];
  if (inlineEvaluated) {
    names.push(
      "inlineServerPerformance",
      "inlineClientNoStall",
      "inlineCachePeekObserved",
      "validationParseDistribution",
    );
    if (report.thresholds.inlineDeliveryP95BudgetMs !== null) {
      names.push("inlineContendedDelivery");
    }
  }
  const checks = Object.fromEntries(names.map((name) => [name, { passed: true, failures: [] }]));
  const fail = (name, message) => {
    checks[name].passed = false;
    checks[name].failures.push(message);
  };

  for (const fixture of report.fixtures) {
    if (fixture.failure) {
      fail("general", `${fixture.name}: workload failed: ${fixture.failure.message}`);
      continue;
    }
    const warmCompletionP95 = fixture.latency.completion.warm.p95Ms;
    const contentionCompletionP95 = fixture.requestAge.completionAfterChange.p95Ms;
    const diagnosticsP95 = fixture.diagnostics.firstPublishAfterChange.p95Ms;

    if (adopted) {
      const native = fixture.nativeLuau;
      if (!native || native.error || !Object.values(native.sessions || {}).some((session) =>
        session.revision === native.revision && session.status === "checked" && session.metrics?.retainedModules > 0)) {
        fail("general", `${fixture.name}: no actual completed current native session health`);
      }
      for (const legacy of ["parse", "hir", "scope", "typeEnvironment"]) {
        const raw = fixture.cache.raw[legacy];
        if (Number(raw?.hits || 0) + Number(raw?.misses || 0) !== 0) {
          fail("general", `${fixture.name}: adopted editor queried legacy ${legacy} engine`);
        }
      }
    }

    if (fixture.memory.samples === 0 || fixture.memory.peakMiB > report.thresholds.memoryBudgetMiB) {
      fail("general", `${fixture.name}: memory measurement missing or exceeds ${report.thresholds.memoryBudgetMiB} MiB (${fixture.memory.peakMiB.toFixed(1)} MiB)`);
    }
    if (!diagnosticsOnly && warmCompletionP95 > report.thresholds.warmCompletionP95BudgetMs) {
      fail("general", 
        `${fixture.name}: warm completion p95 ${warmCompletionP95.toFixed(2)}ms exceeds ` +
          `${report.thresholds.warmCompletionP95BudgetMs}ms`,
      );
    }
    if (contentionCompletionP95 > report.thresholds.completionP95BudgetMs) {
      fail("general", 
        `${fixture.name}: completion-under-contention p95 ` +
          `${contentionCompletionP95.toFixed(2)}ms exceeds ` +
          `${report.thresholds.completionP95BudgetMs}ms`,
      );
    }
    if (!baselineOnly && !diagnosticsOnly) {
      const inlineEndToEndP95 = fixture.requestAge.inlineAfterChange.p95Ms;
      const inlineServerP95 = fixture.inlineCompletion.serverRequest.p95Ms;
      const inlineWorkerP95 = fixture.inlineCompletion.profile.workerExecution.p95Ms;
      const inlineBackendP95 = fixture.inlineCompletion.profile.coreBackend.p95Ms;

      if (
        report.thresholds.inlineDeliveryP95BudgetMs !== null &&
        inlineEndToEndP95 > report.thresholds.inlineDeliveryP95BudgetMs
      ) {
        fail(
          "inlineContendedDelivery",
          `${fixture.name}: contended inline request-age p95 ${inlineEndToEndP95.toFixed(2)}ms ` +
            `exceeds the ${report.thresholds.inlineDeliveryP95BudgetMs}ms client timeout, so ` +
            `the editor discards most results under load`,
        );
      }
      if (inlineEndToEndP95 > report.thresholds.inlineEndToEndP95BudgetMs) {
        fail("inlineClientNoStall", 
          `${fixture.name}: inline end-to-end p95 ${inlineEndToEndP95.toFixed(2)}ms exceeds ` +
            `${report.thresholds.inlineEndToEndP95BudgetMs}ms`,
        );
      }
      if (inlineServerP95 > report.thresholds.inlineServerP95BudgetMs) {
        fail("inlineServerPerformance", 
          `${fixture.name}: inline server/request p95 ${inlineServerP95.toFixed(2)}ms exceeds ` +
            `${report.thresholds.inlineServerP95BudgetMs}ms`,
        );
      }
      if (inlineBackendP95 > report.thresholds.inlineBackendP95BudgetMs) {
        fail("inlineServerPerformance", 
          `${fixture.name}: inline core/backend p95 ${inlineBackendP95.toFixed(2)}ms exceeds ` +
            `${report.thresholds.inlineBackendP95BudgetMs}ms`,
        );
      }
      if (inlineWorkerP95 > report.thresholds.inlineWorkerP95BudgetMs) {
        fail("inlineServerPerformance", 
          `${fixture.name}: inline worker execution p95 ${inlineWorkerP95.toFixed(2)}ms exceeds ` +
            `${report.thresholds.inlineWorkerP95BudgetMs}ms`,
        );
      }
    }
    if (diagnosticsP95 > report.thresholds.diagnosticsP95BudgetMs) {
      fail("general", 
        `${fixture.name}: first diagnostics p95 ${diagnosticsP95.toFixed(2)}ms exceeds ` +
          `${report.thresholds.diagnosticsP95BudgetMs}ms`,
      );
    }
    if (!baselineOnly && fixture.inlineCompletion.requestErrors !== 0) {
      fail("general", 
        `${fixture.name}: ${fixture.inlineCompletion.requestErrors} inline request(s) failed`,
      );
    }
    if (
      !baselineOnly &&
      !diagnosticsOnly &&
      (fixture.inlineCompletion.serverRequest.count !== fixture.inlineCompletion.responses ||
        fixture.inlineCompletion.profile.queue.runs !== fixture.inlineCompletion.responses ||
        fixture.inlineCompletion.profile.preparation.runs !==
          fixture.inlineCompletion.responses ||
        fixture.inlineCompletion.profile.workerExecution.runs !==
          fixture.inlineCompletion.responses ||
        fixture.inlineCompletion.profile.coreBackend.runs !==
          fixture.inlineCompletion.responses)
    ) {
      fail("general", 
        `${fixture.name}: inline profile spans did not cover every request ` +
          `(responses ${fixture.inlineCompletion.responses}, server ` +
          `${fixture.inlineCompletion.serverRequest.count}, queue ` +
          `${fixture.inlineCompletion.profile.queue.runs}, prepare ` +
          `${fixture.inlineCompletion.profile.preparation.runs}, worker ` +
          `${fixture.inlineCompletion.profile.workerExecution.runs}, core ` +
          `${fixture.inlineCompletion.profile.coreBackend.runs})`,
      );
    }
    const inlineCounters = fixture.inlineCompletion?.counters;
    if (!baselineOnly && !diagnosticsOnly) {
      if (!inlineCounters || Number(inlineCounters.requests || 0) === 0) {
        fail("general", `${fixture.name}: no inline completion reached the core backend`);
      } else {
        const distribution = inlineCounters.candidateParseDistribution || {};
        const distributed =
          Number(distribution.zero || 0) +
          Number(distribution.one || 0) +
          Number(distribution.two || 0);
        if (distributed !== Number(inlineCounters.candidateAttempts || 0)) {
          fail("validationParseDistribution", 
            `${fixture.name}: inline parse distribution does not match candidate attempts`,
          );
        }
        const peek = inlineCounters.cachePeek || {};
        if (Number(peek.hits || 0) + Number(peek.misses || 0) === 0) {
          fail("inlineCachePeekObserved", `${fixture.name}: inline cache-peek counters were not observed`);
        }
        const returned = inlineCounters.returnedParseDistribution || {};
        const returnedZero = Number(returned.zero || 0);
        const returnedOne = Number(returned.one || 0);
        const returnedTwo = Number(returned.two || 0);
        const returnedTotal = returnedZero + returnedOne + returnedTwo;
        if (returnedTotal !== Number(inlineCounters.candidatesReturned || 0)) {
          fail("validationParseDistribution", 
            `${fixture.name}: returned parse distribution does not match returned candidates`,
          );
        }
        if (returnedZero !== 0) {
          fail("validationParseDistribution", `${fixture.name}: ${returnedZero} candidate(s) returned without parsing`);
        }
        if (returnedTotal > 0) {
          const atMostOneRate = (returnedZero + returnedOne) / returnedTotal;
          if (atMostOneRate < report.thresholds.minimumReturnedAtMostOneParseRate) {
            fail("validationParseDistribution", 
              `${fixture.name}: only ${(atMostOneRate * 100).toFixed(1)}% of returned candidates ` +
                `used at most one parse`,
            );
          }
          if (returnedTwo === 0) {
            fail("validationParseDistribution", 
              `${fixture.name}: temporarily-invalid scenario did not exercise a returned ` +
                `two-parse candidate`,
            );
          }
        }
      }
    }
    if (fixture.contention.staleResultCount > report.thresholds.maximumStaleResults) {
      fail("general", 
        `${fixture.name}: observed ${fixture.contention.staleResultCount} stale background results`,
      );
    }
    if (fixture.contention.invalidDocumentCompletionCount === 0) {
      fail("general", `${fixture.name}: temporarily-invalid contention round was not exercised`);
    }
    if (adopted && fixture.contention.invalidDocumentCompletionSuccesses !== fixture.contention.invalidDocumentCompletionCount) {
      fail("general", `${fixture.name}: recovered editor completion lost actual typed candidates on the temporarily-invalid document`);
    }
    if (fixture.contention.validDocumentCompletionCount === 0) {
      fail("general", `${fixture.name}: no valid-document contention completion was checked`);
    }
    if (fixture.validationFailures.total > report.thresholds.maximumValidationFailures) {
      fail("general", 
        `${fixture.name}: ${fixture.validationFailures.total} semantic result validations failed ` +
          `(${JSON.stringify(fixture.validationFailures.byRequest)})`,
      );
    }
    if (!fixture.workspaceWarm.completed) {
      fail("general", 
        `${fixture.name}: workspace did not finish warming within ` +
          `${report.configuration.workspaceWarmTimeoutMs}ms ` +
          `(${JSON.stringify(fixture.workspaceWarm.state)})`,
      );
    }
  }

  return checks;
}

function printFixture(fixture) {
  console.log(
    `\n## ${fixture.name} (${fixture.sourceFileCount} files, ${fixture.sourceLineCount} lines)`,
  );
  for (const [label, phases] of Object.entries(fixture.latency)) {
    if (phases.cold.runs === 0 && phases.warm.runs === 0) {
      continue;
    }
    console.log(
      `${label.padEnd(12)} cold p95 ${phases.cold.p95Ms.toFixed(2)}ms  ` +
        `warm p95 ${phases.warm.p95Ms.toFixed(2)}ms`,
    );
  }
  console.log(
    `contention completion p95 ` +
      `${fixture.requestAge.completionAfterChange.p95Ms.toFixed(2)}ms  ` +
      `cancelled ${fixture.contention.cancelledRequests}/` +
      `${fixture.contention.backgroundRequests}  stale ${fixture.contention.staleResultCount}`,
  );
  if (fixture.inlineCompletion && !diagnosticsOnly) {
    console.log(
      `inline e2e p95 ${fixture.requestAge.inlineAfterChange.p95Ms.toFixed(2)}ms  ` +
        `queue p95 ${fixture.inlineCompletion.profile.queue.p95Ms.toFixed(3)}ms  ` +
        `prepare p95 ${fixture.inlineCompletion.profile.preparation.p95Ms.toFixed(3)}ms  ` +
        `server/request p95 ${fixture.inlineCompletion.serverRequest.p95Ms.toFixed(2)}ms  ` +
        `worker p95 ${fixture.inlineCompletion.profile.workerExecution.p95Ms.toFixed(3)}ms  ` +
        `core p95 ${fixture.inlineCompletion.profile.coreBackend.p95Ms.toFixed(3)}ms`,
    );
  }
  console.log(
    `diagnostics after edit p95 ` +
      `${fixture.diagnostics.firstPublishAfterChange.p95Ms.toFixed(2)}ms  ` +
      (fixture.inlineCompletion
        ? `inline non-empty ${fixture.inlineCompletion.nonEmptyResponses}/` +
          `${fixture.inlineCompletion.responses}`
        : "inline skipped for baseline compatibility"),
  );
  console.log(
    `workspace warm ${fixture.workspaceWarm.completed ? "complete" : "incomplete"} in ` +
      `${fixture.workspaceWarm.elapsedMs.toFixed(2)}ms`,
  );
}

function elapsedMs(started, finished) {
  return Number(finished - started) / 1_000_000;
}

function numberEnv(name, fallback) {
  const value = Number(process.env[name] || fallback);

  if (!Number.isFinite(value) || value < 1) {
    throw new Error(`${name} must be a positive number`);
  }

  return value;
}

function optionalNumberEnv(name) {
  return process.env[name] ? numberEnv(name, 1) : null;
}

function booleanEnv(name, fallback) {
  const value = process.env[name];

  if (value == null || value === "") {
    return fallback;
  }
  if (value === "1" || value === "true") {
    return true;
  }
  if (value === "0" || value === "false") {
    return false;
  }
  throw new Error(`${name} must be 0, 1, false, or true`);
}

function stringListEnv(name, fallback) {
  const value = process.env[name];

  return value ? value.split(",").map((item) => item.trim()).filter(Boolean) : fallback;
}
