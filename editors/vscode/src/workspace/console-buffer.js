"use strict";
const fs = require("node:fs");
const path = require("node:path");
const { stripVTControlCharacters } = require("node:util");
const { parseStructuredLog, eventSummary, duplicateKey, fieldRows } = require("./structured-log");

const LEVELS = new Set(["trace", "debug", "info", "warn", "warning", "error", "fatal"]);
const MAX_TEXT = 16000;
const MAX_FRAMES = 64;

function classify(text, options) {
  const tagged = text.match(/^\[(trace|debug|info|warn|warning|error|fatal)\](?:\s*\[([^\]]+)\])?/i);
  const reversed = text.match(/^\[([^\]]+)\]\s*\[(trace|debug|info|warn|warning|error|fatal)\]/i);
  const explicit = options.severity || tagged?.[1]?.toLowerCase() || reversed?.[2]?.toLowerCase();
  const runtimeError = !tagged && !reversed && /^(?:Error:\s|(?:lua(?:jit)?(?:[0-9.]*)?:\s)?[^\n]*?\.(?:lua|tua|luau):\d+:\s*(?:attempt to |bad argument|module .*not found|assertion failed|unexpected symbol|cannot |invalid ))/i.test(text);
  const severity = LEVELS.has(explicit) ? explicit : runtimeError || (options.location && options.stream === "stderr") ? "error" :
    options.stream === "stderr" ? "warn" : "info";
  return {
    severity: severity === "warning" ? "warn" : severity === "fatal" ? "error" : severity,
    module: options.module || tagged?.[2] || reversed?.[1] || (options.stream === "console" ? "debugger" : "game"),
    runtimeError,
    summary: tagged || reversed ? text.slice((tagged || reversed)[0].length).trimStart() : text,
  };
}

function sameLocation(left, right) {
  return left?.path === right?.path && left?.line === right?.line &&
    left?.character === right?.character;
}

function sameRevision(left, right) {
  if (!left && !right) return true;
  return !!left && !!right && (left.hash || right.hash ? left.hash === right.hash :
    left.mtime === right.mtime && left.size === right.size);
}

class ConsoleBuffer {
  constructor(limit = 2000, byteLimit = 4 * 1024 * 1024) {
    this.limit = limit;
    this.byteLimit = byteLimit;
    this.sessionLimit = Math.min(limit, Math.max(1000, Math.ceil(limit / 2)));
    this.sessionBytes = Math.min(byteLimit, 2 * 1024 * 1024);
    this.usage = new Map();
    this.entries = [];
    this.serial = 0;
    this.bytes = 0;
    this.dropped = 0;
    this.traces = new Map();
  }

  append(session, raw, options = {}) {
    if (options.correlation && options.frames) {
      const entry = this.entries.find(item => item.session.id === session.id && item.correlation === options.correlation);
      if (!entry) return;
      entry.frames = options.frames.slice(0, MAX_FRAMES).map(frame => ({ ...frame, text: stripVTControlCharacters(frame.text).slice(0, MAX_TEXT) }));
      entry.location ||= options.location;
      entry.sourceStamp ||= options.sourceStamp;
      const size = Buffer.byteLength(entry.raw);
      const full = [entry.text, ...entry.frames.map(frame => frame.text)].join("\n");
      entry.raw = full.slice(0, MAX_TEXT);
      entry.truncated ||= full.length > entry.raw.length;
      const extra = Buffer.byteLength(entry.raw) - size;
      this.bytes += extra;
      this.usage.get(session.id).bytes += extra;
      entry.version++;
      this.trim(session.id);
      return entry;
    }
    const clean = stripVTControlCharacters(raw);
    const text = clean.slice(0, MAX_TEXT);
    if (!text.trim()) return;
    const key = session.id + ":" + (options.stream || "output");
    const record = options.record !== undefined ? options.record : parseStructuredLog(clean);
    const location = options.location || (record === undefined && session.cwd ? sourceLocation(text, session.cwd) : undefined);
    const pending = this.traces.get(key);
    const header = /^\s*(?:stack traceback:|Traceback:)\s*$/i.test(text);
    const frame = /^\s*(?:.+:\d+:\s*(?:in function|in main chunk|in local|in upvalue)|\[C\]:\s*in |\(tail call|\.\.\.)/.test(text);
    if (record === undefined && pending && this.entries.includes(pending.entry) && (header || pending.inTrace && frame)) {
      const entry = pending.entry;
      pending.inTrace ||= header;
      if (entry.frames.length < MAX_FRAMES && entry.raw.length + text.length + 1 <= MAX_TEXT) {
        entry.frames.push({ text, location, sourceStamp: options.sourceStamp });
        entry.raw += "\n" + text;
        const extra = Buffer.byteLength(text) + 1;
        this.bytes += extra;
        this.usage.get(session.id).bytes += extra;
      } else entry.truncated = true;
      entry.version++;
      // A recognized Lua error plus a traceback is stronger evidence than an
      // arbitrary print containing the word "error".
      if (header && pending.runtimeError && !entry.failure) entry.failure = "runtime";
      this.trim(session.id);
      return entry;
    }
    this.traces.delete(key);
    const { severity, module, runtimeError, summary } = record ? {
      severity: record.level, module: record.scope, runtimeError: false, summary: eventSummary(record),
    } : record === null ? { severity: "warn", module: "game", runtimeError: false, summary: "Invalid or unsupported structured log record" } : classify(text, options);
    const entry = {
      id: String(++this.serial), session, text: record ? record.event || record.message : text, summary, raw: text, severity, module,
      ...(record ? { record, duplicateKey: duplicateKey(text),
        fieldSearch: record.event ? fieldRows(record.fields).map(field => field.name + " " + field.value).join("\n").slice(0, MAX_TEXT) : "" } : {}),
      stream: options.stream, location, sourceStamp: options.sourceStamp,
      count: 1, time: options.time === undefined ? Date.now() : options.time, version: 1, frames: [], failure: options.failure, correlation: options.correlation,
      truncated: clean.length > text.length,
    };
    if (runtimeError || header) this.traces.set(key, { entry, runtimeError, inTrace: header });
    this.entries.push(entry);
    const bytes = Buffer.byteLength(entry.raw);
    this.bytes += bytes;
    const usage = this.usage.get(session.id) || { count: 0, bytes: 0 };
    usage.count++;
    usage.bytes += bytes;
    this.usage.set(session.id, usage);
    this.trim(session.id);
    return entry;
  }

  trim(sessionId) {
    const remove = index => {
      const [dropped] = this.entries.splice(index, 1);
      const bytes = Buffer.byteLength(dropped.raw);
      this.bytes -= bytes;
      const usage = this.usage.get(dropped.session.id);
      usage.count--;
      usage.bytes -= bytes;
      if (!usage.count) this.usage.delete(dropped.session.id);
      this.dropped++;
      for (const [key, trace] of this.traces) if (trace.entry === dropped) this.traces.delete(key);
    };
    while (this.entries.length > this.limit || this.bytes > this.byteLimit) remove(0);
    const usage = this.usage.get(sessionId);
    while (usage && (usage.count > this.sessionLimit || usage.bytes > this.sessionBytes)) {
      const index = this.entries.findIndex(entry => entry.session.id === sessionId);
      if (index < 0) break;
      remove(index);
    }
  }

  filtered({ severity, severities, module, session, search, collapse = true } = {}) {
    const query = search?.trim().toLowerCase();
    const matches = entry => (!severity || entry.severity === severity) &&
      (!severities || severities.includes(entry.severity)) &&
      (!module || entry.module === module) &&
      (!query || [entry.raw, entry.summary, entry.fieldSearch, entry.module, entry.location?.path, ...entry.frames.map(frame => frame.location?.path)].some(value => value?.toLowerCase().includes(query)));
    const results = [];
    let previous;
    for (const entry of this.entries) {
      // Output from another player must not split consecutive messages
      // in the explicitly selected session.
      if (session && entry.session.id !== session && entry.session.groupId !== session) continue;
      if (!matches(entry)) { previous = undefined; continue; }
      if (collapse && previous && !previous.failure && !entry.failure &&
          previous.session.id === entry.session.id && (previous.raw === entry.raw ||
            previous.record && entry.record && previous.duplicateKey === entry.duplicateKey) &&
          previous.severity === entry.severity && previous.module === entry.module &&
          previous.stream === entry.stream && sameLocation(previous.location, entry.location) &&
          sameRevision(previous.sourceStamp, entry.sourceStamp)) {
        const combined = { ...previous, count: previous.count + 1, lastTime: entry.time };
        results[results.length - 1] = combined;
        previous = combined;
      } else {
        results.push(entry);
        previous = entry;
      }
    }
    return results;
  }

  clear(session) {
    if (session) {
      this.entries = this.entries.filter(entry => entry.session.id !== session && entry.session.groupId !== session);
      this.usage.delete(session);
      for (const id of this.usage.keys()) if (!this.entries.some(entry => entry.session.id === id)) this.usage.delete(id);
      this.bytes = this.entries.reduce((sum, entry) => sum + Buffer.byteLength(entry.raw), 0);
      for (const [key, trace] of this.traces) if (trace.entry.session.id === session || trace.entry.session.groupId === session) this.traces.delete(key);
    } else {
      this.entries = [];
      this.bytes = 0;
      this.usage.clear();
      this.dropped = 0;
      this.traces.clear();
    }
  }
}

function sourceLocation(text, cwd) {
  const match = text.match(/(?:^|\s)((?:[A-Za-z]:[\\/]|\/|\.\.?\/|src\/)[^\n]*?\.(?:tua|luau)):(\d+)(?::(\d+))?/);
  if (!match) return undefined;
  return { path: projectSourcePath(path.resolve(cwd, match[1]), cwd), line: Math.max(0, Number(match[2]) - 1), character: Math.max(0, Number(match[3] || 1) - 1) };
}

function projectSourcePath(filePath, cwd) {
  if (!cwd) return filePath;
  const direct = path.relative(cwd, filePath);
  if (direct && direct !== ".." && !direct.startsWith(`..${path.sep}`) && !path.isAbsolute(direct)) {
    return filePath;
  }
  let realRoot;
  let realFile;
  try {
    realRoot = fs.realpathSync.native(cwd);
    realFile = path.join(fs.realpathSync.native(path.dirname(filePath)), path.basename(filePath));
  } catch { return filePath; }
  const relative = path.relative(realRoot, realFile);
  return relative && relative !== ".." && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative)
    ? path.join(cwd, relative)
    : filePath;
}

module.exports = { ConsoleBuffer, projectSourcePath, sourceLocation };
