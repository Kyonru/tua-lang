"use strict";

const { createHash } = require("node:crypto");
const path = require("node:path");
const { decodeSourceMap } = require("../editor/source-maps");
const { isPathInside } = require("../editor/project-layout");

const PREFIX = "[tua-dev-map:v1] ";
const MAX_MAP_BYTES = 512 * 1024;
const MAX_HISTORY_BYTES = 16 * 1024 * 1024;
const MAX_REVISIONS = 128;
const MAX_PARTS = Math.ceil(MAX_MAP_BYTES * 4 / 3 / 8192) + 1;

class DevSourceMaps {
  constructor(cwd, outputDirectory) {
    this.cwd = cwd;
    this.outputDirectory = outputDirectory;
    this.history = new Map();
    this.bytes = 0;
    this.pending = undefined;
  }

  // The game writes these bounded chunks before the tagged Lua chunk executes.
  // Accept only a complete, hash-checked map inside the current project.
  accept(line) {
    if (!line.startsWith(PREFIX)) return false;
    const match = /^\[tua-dev-map:v1\] ([a-f0-9]{32}) (\d+)\/(\d+) ([A-Za-z0-9+/=]{1,8192})$/.exec(line);
    if (!match) {
      this.pending = undefined;
      return false;
    }
    const [, id, part, total, encoded] = match;
    const index = Number(part);
    const count = Number(total);
    if (index === 1 && count > 0 && count <= MAX_PARTS) {
      this.pending = { id, count, parts: [] };
    }
    const pending = this.pending;
    if (!pending || pending.id !== id || pending.count !== count || index !== pending.parts.length + 1) {
      this.pending = undefined;
      return false;
    }
    pending.parts.push(encoded);
    if (index !== count) return true;
    this.pending = undefined;
    try {
      const bytes = Buffer.from(pending.parts.join(""), "base64");
      if (bytes.length > MAX_MAP_BYTES) return false;
      const hash = createHash("sha256").update(bytes).digest("hex");
      if (hash.slice(0, 32) !== id) return false;
      const parsed = JSON.parse(bytes.toString("utf8"));
      if (typeof parsed.source !== "string" || typeof parsed.generated !== "string") return false;
      const generated = path.resolve(this.cwd, parsed.generated);
      const source = path.resolve(this.cwd, parsed.source);
      if (!isPathInside(this.cwd, source) || !isPathInside(this.outputDirectory, generated)) return false;
      const map = decodeSourceMap(parsed, generated, generated + ".map.json", this.cwd);
      if (!map.sourceHash || !map.generatedHash || !map.lineMappings.length) return false;
      const old = this.history.get(id);
      if (old) {
        // A truncated ID collision cannot establish a unique source revision.
        if (old.hash !== hash) {
          this.bytes -= old.bytes;
          this.history.set(id, { hash: undefined, bytes: 0 });
        }
        return true;
      }
      map.generated = "tua-rev-" + id + ".lua";
      map.revisionStamp = { hash: map.sourceHash, size: map.sourceBytes };
      this.history.set(id, { map, hash, bytes: bytes.length });
      this.bytes += bytes.length;
      while (this.history.size > MAX_REVISIONS || this.bytes > MAX_HISTORY_BYTES) {
        const key = this.history.keys().next().value;
        this.bytes -= this.history.get(key).bytes;
        this.history.delete(key);
      }
      return true;
    } catch {
      return false;
    }
  }

  mapsFor(line, stable) {
    if (!line.includes("tua-rev-")) return stable;
    const revisions = [];
    const seen = new Set();
    for (const match of line.matchAll(/tua-rev-([a-f0-9]{32})\.lua/g)) {
      const id = match[1];
      const map = this.history.get(id)?.map;
      if (map && !seen.has(id)) {
        seen.add(id);
        revisions.push(map);
      }
    }
    return revisions.length ? [...stable, ...revisions] : stable;
  }
}

module.exports = { DevSourceMaps };
