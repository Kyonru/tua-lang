"use strict";

const LEVELS = new Set(["trace", "debug", "info", "warn", "error"]);
const PREFIX = "[tua-log:v1] ";
const MAX_BYTES = 16000;

// A marker identifies structured output even when the version or payload is
// invalid. Ordinary printed JSON remains ordinary console output.
function parseStructuredLog(line) {
  if (!line.startsWith("[tua-log:v")) return undefined;
  if (!line.startsWith(PREFIX) || Buffer.byteLength(line) > MAX_BYTES) return null;
  return parseJsonLogRecord(line.slice(PREFIX.length));
}

function parseJsonLogRecord(line) {
  if (Buffer.byteLength(line) > MAX_BYTES) return null;
  try {
    const record = JSON.parse(line);
    if (!record || record.v !== 1 || !Number.isSafeInteger(record.sequence) || record.sequence < 1 ||
        !LEVELS.has(record.level) || typeof record.scope !== "string" || !record.scope || record.scope.length > 384) return null;
    if (record.time !== undefined && (!Number.isSafeInteger(record.time) || record.time < 0 || record.time > 8640000000000000)) return null;
    const event = typeof record.event === "string" && record.event.length > 0 && record.event.length <= 384;
    if (event) {
      if (!record.fields || typeof record.fields !== "object" || Array.isArray(record.fields) ||
          !validFields(record.fields)) return null;
    } else if (typeof record.message !== "string" || record.message.length > 3072 || record.event !== undefined) {
      return null;
    }
    if (record.source !== undefined && (typeof record.source !== "string" || record.source.length > 3072 ||
        !Number.isSafeInteger(record.line) || record.line < 1 || /[\x00-\x1f\x7f]/.test(record.source))) return null;
    if (record.issues !== undefined && (!Array.isArray(record.issues) || record.issues.length > 16 ||
        record.issues.some(issue => typeof issue !== "string" || issue.length > 64))) return null;
    return record;
  } catch {
    return null;
  }
}

function validFields(fields) {
  let count = 0;
  function visit(value, depth) {
    if (value === null || typeof value === "boolean") return true;
    if (typeof value === "number") return Number.isFinite(value);
    if (typeof value === "string") return value.length <= 768;
    if (typeof value !== "object" || depth > 4) return false;
    for (const [key, child] of Object.entries(value)) {
      if (++count > 64 || key.length > 384 || !visit(child, depth + 1)) return false;
    }
    return true;
  }
  return visit(fields, 0);
}

function fieldRows(fields, prefix = "") {
  const rows = [];
  const array = Array.isArray(fields);
  for (const [key, value] of Object.entries(fields)) {
    let name;
    if (array) name = prefix + "[" + (Number(key) + 1) + "]";
    else if (/^[A-Za-z_][A-Za-z0-9_]*$/.test(key)) name = prefix ? prefix + "." + key : key;
    else name = prefix + "[" + JSON.stringify(key) + "]";
    if (value !== null && typeof value === "object" && Object.keys(value).length) {
      rows.push(...fieldRows(value, name));
    } else {
      const type = value === null ? "null" : Array.isArray(value) ? "array" : typeof value;
      rows.push({ name, type, value: JSON.stringify(value) });
    }
  }
  return rows;
}

function eventSummary(record) {
  if (!record.event) return record.message;
  const previews = Object.entries(record.fields).slice(0, 3).map(([key, value]) => {
    const text = value !== null && typeof value === "object"
      ? Array.isArray(value) ? "[" + value.length + "]" : "{…}"
      : typeof value === "string" ? JSON.stringify(value) : String(value);
    return key + "=" + text.slice(0, 80);
  });
  return previews.length ? record.event + "  " + previews.join("  ") : record.event;
}

// Sequence identifies a captured occurrence. Identical consecutive events can
// share one visible row while their original records remain in the buffer.
function duplicateKey(line) {
  return line.replace(/^((?:\[tua-log:v1\] )?\{"v":1,"sequence":)\d+(?:,"time":\d+)?/, "$1");
}

module.exports = { parseStructuredLog, parseJsonLogRecord, eventSummary, duplicateKey, fieldRows };
