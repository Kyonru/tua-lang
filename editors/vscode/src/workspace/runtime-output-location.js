"use strict";

const fs = require("node:fs");
const { createHash } = require("node:crypto");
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
    if (mapped) return { path: projectSourcePath(mapped.sourcePath, cwd), line: mapped.sourceLine - 1, character: 0, ...(mapped.revisionStamp ? { revisionStamp: mapped.revisionStamp } : {}) };
  }
  if (record !== undefined) return undefined;
  const mapped = tracebackLocations(line, maps)[0];
  if (mapped) return { path: projectSourcePath(mapped.sourcePath, cwd), line: mapped.sourceLine - 1, character: 0, ...(mapped.revisionStamp ? { revisionStamp: mapped.revisionStamp } : {}) };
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
      if (!stamps.has(path)) stamps.set(path, map.sourceHash ? { hash: map.sourceHash, size: map.sourceBytes } : sourceStamp(path));
    }
  }
  return stamps;
}

async function matchesSourceStamp(filePath, stamp, contents) {
  if (!stamp) return true;
  if (!stamp.hash) {
    const current = sourceStamp(filePath);
    return !!current && current.mtime === stamp.mtime && current.size === stamp.size;
  }
  try {
    if (contents !== undefined) return createHash("sha256").update(contents).digest("hex") === stamp.hash;
    const current = await fs.promises.stat(filePath);
    if (stamp.size !== undefined && current.size !== stamp.size) return false;
    const hash = createHash("sha256");
    for await (const chunk of fs.createReadStream(filePath)) hash.update(chunk);
    return hash.digest("hex") === stamp.hash;
  } catch {
    return false;
  }
}

// Hot reload can leave old closures alive beside new functions. Keep only
// maps whose compiler-authored and emitted revisions are unchanged since the
// session started. A changed basename can also make a fallback lookup
// ambiguous, so exclude its unchanged siblings.
function retainStableSourceMaps(previous, current) {
  const key = map => map.generatedPath || map.generated;
  const basename = map => String(key(map)).split(/[\\/]/).at(-1);
  const previousByPath = new Map(previous.map(map => [key(map), map]));
  const currentByPath = new Map(current.map(map => [key(map), map]));
  const unchanged = map => {
    const old = previousByPath.get(key(map));
    return !!old?.sourceHash && !!old.generatedHash && old.sourceHash === map.sourceHash &&
      old.generatedHash === map.generatedHash && old.sourcePath === map.sourcePath &&
      old.lineMappings.length === map.lineMappings.length &&
      old.lineMappings.every((line, index) => line.generatedLine === map.lineMappings[index].generatedLine &&
        line.sourceLine === map.lineMappings[index].sourceLine);
  };
  const uncertain = new Set(current.filter(map => !unchanged(map)).map(basename));
  for (const old of previous) if (!currentByPath.has(key(old))) uncertain.add(basename(old));
  return current.filter(map => unchanged(map) && !uncertain.has(basename(map)));
}

function sourceStampFor(location, stamps) {
  return location && (location.revisionStamp || stamps?.get(location.path));
}

module.exports = { runtimeOutputLocation, captureSourceStamps, sourceStampFor, sourceStamp, matchesSourceStamp, retainStableSourceMaps };
