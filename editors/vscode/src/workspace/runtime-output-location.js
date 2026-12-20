"use strict";

const fs = require("node:fs");
const path = require("node:path");
const { isTypedSourcePath } = require("../shared/documents");

const { lookupSourceLocation, tracebackLocations } = require("../editor/source-maps");
const { projectSourcePath, sourceLocation } = require("./console-buffer");
const { parseStructuredLog } = require("./structured-log");

// Use the same source maps for task output and debugger output. A traceback
// line may mention several frames; the first mapped frame is the error site.
function runtimeOutputLocation(line, cwd, maps = [], source, sourceLine, record = parseStructuredLog(line)) {
  if (record !== undefined) {
    if (!record?.source) return undefined;
    source = isTypedSourcePath(record.source) && cwd ? path.resolve(cwd, record.source) : record.source;
    sourceLine = record.line;
  }
  if (isTypedSourcePath(source) && Number.isInteger(sourceLine) && sourceLine > 0) {
    return { path: projectSourcePath(source, cwd), line: sourceLine - 1, character: 0 };
  }
  if (source?.endsWith(".lua") && Number.isInteger(sourceLine) && sourceLine > 0) {
    const mapped = lookupSourceLocation(maps, source, sourceLine);
    if (mapped) return { path: projectSourcePath(mapped.sourcePath, cwd), line: mapped.sourceLine - 1, character: 0 };
  }
  if (record !== undefined) return undefined;
  const mapped = tracebackLocations(line, maps)[0];
  if (mapped) return { path: projectSourcePath(mapped.sourcePath, cwd), line: mapped.sourceLine - 1, character: 0 };
  return sourceLocation(line, cwd);
}

function sourceStamp(path) {
  try {
    const stat = fs.statSync(path);
    return { mtime: stat.mtimeMs, size: stat.size };
  } catch { return undefined; }
}

function captureSourceStamps(maps, cwd) {
  const stamps = new Map();
  for (const map of maps) {
    if (map.sourcePath) {
      const path = projectSourcePath(map.sourcePath, cwd);
      if (!stamps.has(path)) stamps.set(path, sourceStamp(path));
    }
  }
  return stamps;
}

function sourceStampFor(location, stamps) {
  return location && stamps?.get(location.path);
}

module.exports = { runtimeOutputLocation, captureSourceStamps, sourceStampFor, sourceStamp };
