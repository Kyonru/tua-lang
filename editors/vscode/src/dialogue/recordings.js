"use strict";

const fs = require("node:fs/promises");
const path = require("node:path");

const MAX_AUDIO_BYTES = 8 * 1024 * 1024;
const MIME = new Map([
  [".wav", "audio/wav"],
  [".mp3", "audio/mpeg"],
  [".ogg", "audio/ogg"],
  [".opus", "audio/ogg"],
  [".flac", "audio/flac"],
  [".m4a", "audio/mp4"],
]);

function inside(root, candidate) {
  const relative = path.relative(root, candidate);
  return relative !== ".." && !relative.startsWith(".." + path.sep) && !path.isAbsolute(relative);
}

async function resolveAudio(root, relative, ownerRoot = root) {
  if (typeof relative !== "string" || !relative || path.isAbsolute(relative) ||
      /^[a-z]+:/i.test(relative) || relative.includes("\\")) {
    throw new Error("Choose a project-relative audio asset.");
  }
  const realOwner = await fs.realpath(ownerRoot);
  const realRoot = await fs.realpath(root);
  const candidate = path.resolve(realRoot, relative);
  if (!inside(realOwner, realRoot) || !inside(realRoot, candidate)) {
    throw new Error("Audio asset is outside the owning project.");
  }
  const resolved = await fs.realpath(candidate);
  if (!inside(realRoot, resolved)) throw new Error("Audio asset resolves outside the owning project.");
  if (!(await fs.stat(resolved)).isFile()) throw new Error("Choose a local audio file.");
  const mime = MIME.get(path.extname(resolved).toLowerCase());
  if (!mime) throw new Error("Unsupported audio format for audition.");
  return { resolved, mime };
}

async function loadAudioSample(root, relative, ownerRoot = root) {
  const { resolved, mime } = await resolveAudio(root, relative, ownerRoot);
  const file = await fs.open(resolved, "r");
  try {
    const stat = await file.stat();
    if (!stat.isFile() || stat.size <= 0 || stat.size > MAX_AUDIO_BYTES) {
      throw new Error("Audio audition supports local files up to 8 MiB.");
    }
    const buffer = Buffer.alloc(stat.size + 1);
    const { bytesRead } = await file.read(buffer, 0, buffer.length, 0);
    if (bytesRead !== stat.size) throw new Error("Audio file changed while loading. Retry.");
    return `data:${mime};base64,${buffer.subarray(0, bytesRead).toString("base64")}`;
  } finally {
    await file.close();
  }
}

function voiceRecordings(associations, prefix = "", lineId = "") {
  const rows = [];
  const entries = Object.entries(associations || {});
  if (lineId) {
    const current = entries.findIndex(([id]) => id === lineId);
    if (current > 0) entries.unshift(entries.splice(current, 1)[0]);
  }
  for (const [id, locales] of entries) {
    if (!locales || typeof locales !== "object" || Array.isArray(locales)) continue;
    for (const [locale, asset] of Object.entries(locales)) {
      if (typeof asset?.cue !== "string" || typeof asset.path !== "string" ||
          !asset.path || asset.path.length > 4096 || locale.length > 64 ||
          id.length > 4096 || asset.cue.length > 256) continue;
      if (id !== lineId && !asset.cue.startsWith(prefix)) continue;
      rows.push({ id, locale, cue: asset.cue, path: asset.path });
      if (rows.length >= 2048) return rows;
    }
  }
  return rows;
}

module.exports = { loadAudioSample, resolveAudio, voiceRecordings };
