"use strict";

const fs = require("node:fs");
const path = require("node:path");
const { parseStructuredLog, parseJsonLogRecord } = require("./structured-log");

const MAX_BYTES = 2 * 1024 * 1024;
const MAX_LINES = 2000;

// Read a bounded snapshot of the tail, including a complete last record
// without a newline. A partial first line is discarded when seeking.
async function readSavedLog(filePath, byteLimit = MAX_BYTES, lineLimit = MAX_LINES) {
  const flags = fs.constants.O_RDONLY | (process.platform === "win32" ? 0 : fs.constants.O_NONBLOCK);
  const handle = await fs.promises.open(filePath, flags);
  try {
    const stats = await handle.stat();
    if (!stats.isFile()) throw new Error("Choose a regular log file.");
    const start = Math.max(0, stats.size - byteLimit);
    const bytes = Buffer.alloc(stats.size - start);
    let read = 0;
    while (read < bytes.length) {
      const result = await handle.read(bytes, read, bytes.length - read, start + read);
      if (!result.bytesRead) break;
      read += result.bytesRead;
    }
    let data = bytes.subarray(0, read);
    if (start) {
      const preceding = Buffer.alloc(1);
      await handle.read(preceding, 0, 1, start - 1);
      if (preceding[0] !== 10 && preceding[0] !== 13) {
        const newline = data.indexOf(10);
        data = newline < 0 ? Buffer.alloc(0) : data.subarray(newline + 1);
      }
    }
    const text = data.toString("utf8").replace(/^\uFEFF/, "");
    const finalLine = text.length > 0 && !/[\r\n]$/.test(text);
    const lines = text.split(/\r\n|\n|\r/);
    if (!finalLine) lines.pop();
    const limited = start > 0 || lines.length > lineLimit || read < bytes.length;
    const recent = lines.slice(-lineLimit);
    const jsonl = path.extname(filePath).toLowerCase() === ".jsonl";
    const entries = recent.map(line => {
      let record = parseStructuredLog(line);
      if (record === undefined && line.trimStart().startsWith("{")) {
        const parsed = parseJsonLogRecord(line);
        if (parsed || jsonl) record = parsed;
      } else if (record === undefined && jsonl && line.trim()) record = null;
      return { line, record };
    });
    const incomplete = finalLine && entries.at(-1)?.record === null;
    return { entries, limited, incomplete };
  } finally {
    await handle.close();
  }
}

module.exports = { readSavedLog };
