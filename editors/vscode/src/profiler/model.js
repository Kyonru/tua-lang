"use strict";
const path = require("node:path");
const { createSourceMapLookup, lookupSourceLocation, tracebackLocations } = require("../editor/source-maps");
const { profileMetadata } = require("./metadata");
const { toCpuProfile } = require("./cpuprofile");

const MAX_REPORT_BYTES = 2 * 1024 * 1024;

function parseReport(text) {
  if (typeof text !== "string" || Buffer.byteLength(text) > MAX_REPORT_BYTES) throw new Error("profile report exceeds 2 MiB");
  const value = JSON.parse(text);
  if (value?.version !== 1 || !Array.isArray(value.frames) || value.frames.length > 2048 ||
      !Array.isArray(value.stacks) || value.stacks.length > 512 ||
      !Number.isSafeInteger(value.frameCount) || value.frameCount < 0 ||
      !Number.isSafeInteger(value.sampleCount) || value.sampleCount < 0) {
    throw new Error("invalid Tua profile report");
  }
  if (!value.frames.every(frame => Number.isSafeInteger(frame?.index) && frame.index > 0 &&
      Number.isFinite(frame.wallMs) && frame.wallMs >= 0 &&
      (frame.presentMs == null || Number.isFinite(frame.presentMs) && frame.presentMs >= 0)) ||
      !value.stacks.every(stack => typeof stack?.stack === "string" && stack.stack.length <= 1024 &&
      Number.isSafeInteger(stack.count) && stack.count >= 0) ||
      (value.sampleEvents !== undefined && (!Array.isArray(value.sampleEvents) || value.sampleEvents.length > 4096 ||
        !value.sampleEvents.every((event, index) => Number.isSafeInteger(event?.stackId) && event.stackId >= 1 && event.stackId <= value.stacks.length &&
          Number.isFinite(event.atMs) && event.atMs >= 0 && (index === 0 || event.atMs >= value.sampleEvents[index - 1].atMs) &&
          Number.isSafeInteger(event.count) && event.count >= 1))) ||
      (value.sampleEventsDropped !== undefined && (!Number.isSafeInteger(value.sampleEventsDropped) || value.sampleEventsDropped < 0)) ||
      !Array.isArray(value.traces || []) || (value.traces || []).length > 128 ||
      !Array.isArray(value.recentTraces || []) || (value.recentTraces || []).length > 32 ||
      !(value.traces || []).every(trace => validTrace(trace) && Number.isSafeInteger(trace.calls) && trace.calls >= 0 &&
        Number.isFinite(trace.totalMs) && trace.totalMs >= 0 && Number.isFinite(trace.worstMs) && trace.worstMs >= 0) ||
      !(value.recentTraces || []).every(trace => validTrace(trace) && Number.isFinite(trace.elapsedMs) && trace.elapsedMs >= 0) ||
      !validInput(value.input)) {
    throw new Error("invalid Tua profile data");
  }
  return value;
}

const INPUT_EVENTS = new Set(["keypressed", "keyreleased", "textinput", "mousemoved", "mousepressed", "mousereleased", "wheelmoved"]);
function validInput(input) {
  if (input == null) return true;
  return Number.isSafeInteger(input.seed) && input.seed >= 1 && input.seed <= 2147483647 &&
    Number.isSafeInteger(input.dropped) && input.dropped >= 0 &&
    Array.isArray(input.events) && input.events.length <= 4096 &&
    input.events.every((event, index) => INPUT_EVENTS.has(event?.name) && Number.isSafeInteger(event.frame) && event.frame >= 1 && event.frame <= 1000000 &&
      (index === 0 || event.frame >= input.events[index - 1].frame) &&
      Array.isArray(event.args) && event.args.length <= 8 && event.args.every(argument =>
        typeof argument === "boolean" || typeof argument === "number" && Number.isFinite(argument) ||
        typeof argument === "string" && Buffer.byteLength(argument) <= 128));
}

function validTrace(trace) {
  return typeof trace?.kind === "string" && trace.kind.length <= 32 &&
    typeof trace.name === "string" && trace.name.length <= 120 &&
    (trace.location === null || trace.location === undefined ||
      typeof trace.location === "string" && trace.location.length <= 1024);
}

function framePercentile(frames, fraction) {
  const values = frames.map(frame => frame.wallMs).sort((a, b) => a - b);
  return values.length ? values[Math.min(values.length - 1, Math.ceil(fraction * values.length) - 1)] : 0;
}

function stackLocation(stack, maps, outputDirectory, lookup = (generatedPath, generatedLine) => lookupSourceLocation(maps, generatedPath, generatedLine)) {
  for (const frame of stack.split("\n")) {
    const match = /^(.*\.lua):(\d+)$/u.exec(frame.trim());
    if (!match) continue;
    const generatedLine = Number(match[2]);
    const luaPath = match[1].replace(/^@/u, "");
    const generatedPath = path.isAbsolute(luaPath) ? luaPath : path.join(outputDirectory, luaPath);
    const source = lookup(generatedPath, generatedLine);
    if (source) return { sourcePath: source.sourcePath, sourceLine: source.sourceLine,
      generatedPath: source.generatedPath, generatedLine };
  }
  return undefined;
}

function buildStackTimeline(report, locate) {
  const events = report.sampleEvents;
  if (!events?.length) return undefined;

  const start = report.sampleEventsDropped ? events[0].atMs : 0;
  const duration = Number.isFinite(report.durationMs) ? report.durationMs : 0;
  const end = Math.max(duration, events.at(-1).atMs);
  const span = end - start;
  const binCount = Math.max(1, Math.min(48, Math.ceil(span / 25)));
  const boundaries = Array.from({ length: binCount + 1 }, (_, index) => start + span * (index / binCount));
  const rowsByStack = new Map();
  let peak = 0;

  for (const event of events) {
    let row = rowsByStack.get(event.stackId);
    if (!row) {
      const stack = report.stacks[event.stackId - 1].stack;
      row = { stackId: event.stackId, stack, location: locate(stack), total: 0, counts: new Map() };
      rowsByStack.set(event.stackId, row);
    }
    const bin = span === 0 ? 0 : Math.min(binCount - 1, Math.floor((event.atMs - start) / span * binCount));
    const count = (row.counts.get(bin) ?? 0) + event.count;
    row.counts.set(bin, count);
    row.total += event.count;
    peak = Math.max(peak, count);
  }

  const rows = [...rowsByStack.values()].sort((a, b) => b.total - a.total || a.stackId - b.stackId);
  return { boundaries, peak, rows };
}

function buildProfileModel(report, maps, outputDirectory, budgetMs = 16.67) {
  const lookup = createSourceMapLookup(maps);
  const locate = stack => stackLocation(stack, maps, outputDirectory, lookup);
  const frames = report.frames;
  const slowFrames = [...frames].sort((a, b) => b.wallMs - a.wallMs).slice(0, 20);
  const stacks = [...report.stacks].sort((a, b) => b.count - a.count).slice(0, 50)
    .map(item => ({ ...item, location: locate(item.stack),
      share: report.sampleCount ? item.count / report.sampleCount : 0 }));
  const failureLocations = report.errorTraceback ? tracebackLocations(report.errorTraceback, maps) : [];
  const traces = (report.traces || []).map(item => ({ ...item,
    source: item.location ? locate(item.location) : undefined }))
    .sort((a, b) => b.totalMs - a.totalMs);
  const recentTraces = (report.recentTraces || []).map(item => ({ ...item,
    source: item.location ? locate(item.location) : undefined }));
  return {
    reason: report.reason, durationMs: report.durationMs,
    metadata: profileMetadata(report.metadata),
    frameCount: report.frameCount, retainedFrames: frames.length,
    sampleCount: report.sampleCount, droppedSamples: report.droppedSamples,
    droppedCpuCallbacks: report.sampleEventsDropped || 0,
    profileError: report.profileError, errorMessage: report.errorMessage,
    traceError: report.traceError, droppedTraces: report.droppedTraces || 0,
    traces, recentTraces,
    inputError: report.inputError, recordedInput: report.input || undefined,
    failureLocation: failureLocations[0],
    p50: framePercentile(frames, 0.5), p95: framePercentile(frames, 0.95),
    worst: slowFrames[0]?.wallMs || 0, slowFrames, stacks,
    stackTimeline: buildStackTimeline(report, locate),
    cpuProfile: toCpuProfile(report, maps, outputDirectory, lookup),
    budgetMs, missedBudget: frames.filter(frame => frame.wallMs > budgetMs).length,
  };
}

module.exports = { MAX_REPORT_BYTES, parseReport, framePercentile, stackLocation, buildProfileModel };
