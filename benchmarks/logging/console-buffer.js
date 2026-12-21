"use strict";

const { performance } = require("node:perf_hooks");
const path = require("node:path");
const { ConsoleBuffer } = require("../../editors/vscode/src/workspace/console-buffer");
const count = Number(process.argv[2] || 50000);
const buffer = new ConsoleBuffer();
const sessions = ["host", "peer"].map(id => ({ id, title: id, cwd: path.resolve(".") }));
const timings = [];
const projection = [];
const search = [];
function percentile(values, p) {
  return values.slice().sort((a, b) => a - b)[Math.max(0, Math.ceil(values.length * p) - 1)];
}
global.gc?.();
const before = process.memoryUsage();
const start = performance.now();
for (let offset = 0; offset < count; offset += 500) {
  const ingestStart = performance.now();
  for (let index = offset; index < Math.min(offset + 500, count); index++) {
    const session = sessions[index % 2];
    const line = index % 10 === 0
      ? "[tua-log:v1] " + JSON.stringify({ v: 1, sequence: index + 1, time: 1780000000000,
        level: "debug", scope: "combat", event: "bench.target", fields: { position: { x: index % 50 }, alive: true } })
      : index % 4 < 2 ? "[info] [combat] repeated" : "[warn] [game] fallback";
    buffer.append(session, line, { stream: "stdout" });
  }
  timings.push(performance.now() - ingestStart);
  const projectionStart = performance.now();
  buffer.filtered({ session: "host" });
  projection.push(performance.now() - projectionStart);
  const searchStart = performance.now();
  buffer.filtered({ search: "position.x", collapse: false });
  search.push(performance.now() - searchStart);
}
const elapsed = performance.now() - start;
global.gc?.();
const after = process.memoryUsage();
const summarize = values => ({ medianMs: percentile(values, 0.5), p95Ms: percentile(values, 0.95) });
console.log(JSON.stringify({
  node: process.version, count, elapsedMs: elapsed, recordsPerSecond: count * 1000 / elapsed,
  retained: buffer.entries.length, dropped: buffer.dropped, rawBytes: buffer.bytes,
  ingestBatch500: summarize(timings), projection: summarize(projection), search: summarize(search),
  heapDeltaBytes: after.heapUsed - before.heapUsed, rssDeltaBytes: after.rss - before.rss,
}, null, 2));
