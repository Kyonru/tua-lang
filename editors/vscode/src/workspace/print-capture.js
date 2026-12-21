"use strict";

const { OutputLines } = require("./output-lines");
const MAX_CAPTURE_BYTES = 64 * 1024;
const MAX_HEADER_BYTES = 8192;

// An opt-in launch bootstrap brackets stock print output with byte-delimited
// call-site metadata. Remove only the current launch's markers, preserving
// the original byte stream (including partial lines and UTF-8).
class PrintCapture {
  constructor(token, emit) {
    this.prefix = Buffer.from("\x1eTUA_PRINT:" + token + ":");
    this.pending = Buffer.alloc(0);
    this.active = undefined;
    this.reader = new OutputLines(line => {
      emit(line, this.mixed ? undefined : this.location);
      this.mixed = false;
    });
  }

  forward(bytes, location) {
    if (!bytes.length) return;
    this.mixed = !!this.reader.pending || !!this.reader.decoder.lastNeed;
    this.location = location;
    this.reader.write(bytes);
    this.location = undefined;
  }

  data(bytes) {
    if (!bytes.length) return;
    const active = this.active;
    if (!active || active.overflow) {
      this.forward(bytes);
      return;
    }
    if (active.bytes + bytes.length > MAX_CAPTURE_BYTES) {
      this.forward(Buffer.concat(active.parts));
      active.parts = [];
      active.overflow = true;
      this.forward(bytes);
      return;
    }
    active.parts.push(bytes);
    active.bytes += bytes.length;
  }

  marker(payload) {
    const begin = /^B:([0-9a-f]{2,6144}):(\d+)$/.exec(payload);
    if (begin && begin[1].length % 2 === 0) {
      const source = Buffer.from(begin[1], "hex").toString("utf8");
      const line = Number(begin[2]);
      if (!Number.isSafeInteger(line) || line < 1 || /[\x00-\x1f]/.test(source)) return false;
      this.complete(false);
      this.active = { source, line, bytes: 0, parts: [] };
      return true;
    }
    if (payload === "E:OK" || payload === "E:RAW") {
      if (!this.active) return false;
      this.complete(payload === "E:OK");
      return true;
    }
    return false;
  }

  complete(verified) {
    const active = this.active;
    if (!active) return;
    this.active = undefined;
    if (!active.overflow) {
      const location = verified ? { source: active.source, line: active.line } : undefined;
      this.forward(Buffer.concat(active.parts), location);
    }
  }

  write(chunk) {
    let bytes = this.pending.length ? Buffer.concat([this.pending, Buffer.from(chunk)]) : Buffer.from(chunk);
    this.pending = Buffer.alloc(0);
    while (bytes.length) {
      const offset = bytes.indexOf(this.prefix);
      if (offset < 0) {
        // Retain a possible prefix split across the next pipe chunk.
        let keep = Math.min(bytes.length, this.prefix.length - 1);
        while (keep && !bytes.subarray(bytes.length - keep).equals(this.prefix.subarray(0, keep))) keep--;
        this.data(bytes.subarray(0, bytes.length - keep));
        this.pending = bytes.subarray(bytes.length - keep);
        return;
      }
      this.data(bytes.subarray(0, offset));
      bytes = bytes.subarray(offset);
      const end = bytes.indexOf(0x1f, this.prefix.length);
      if (end < 0 && bytes.length <= MAX_HEADER_BYTES) {
        this.pending = bytes;
        return;
      }
      if (end < 0 || end > MAX_HEADER_BYTES) {
        this.data(bytes.subarray(0, 1));
        bytes = bytes.subarray(1);
        continue;
      }
      if (!this.marker(bytes.subarray(this.prefix.length, end).toString("ascii"))) {
        this.data(bytes.subarray(0, end + 1));
      }
      bytes = bytes.subarray(end + 1);
    }
  }

  finish() {
    this.data(this.pending);
    this.pending = Buffer.alloc(0);
    this.complete(false);
    this.reader.finish();
  }
}

module.exports = { PrintCapture };
