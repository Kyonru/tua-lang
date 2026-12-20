"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const test = require("node:test");
const { loadAudioSample, resolveAudio, voiceRecordings } = require("../../src/dialogue/recordings");

test("voice audition resolves only bounded project-local audio files", async () => {
  const folder = await fs.mkdtemp(path.join(os.tmpdir(), "tua-audition-"));
  const project = path.join(folder, "project");
  try {
    await fs.mkdir(project);
    await fs.writeFile(path.join(project, "voice.wav"), Buffer.from("sample"));
    assert.equal(await loadAudioSample(project, "voice.wav"), "data:audio/wav;base64,c2FtcGxl");
    await fs.writeFile(path.join(folder, "outside.wav"), "outside");
    await fs.symlink(path.join(folder, "outside.wav"), path.join(project, "escape.wav"));
    await assert.rejects(loadAudioSample(project, "../outside.wav"), /outside/);
    await assert.rejects(loadAudioSample(project, "escape.wav"), /outside/);
    await assert.rejects(loadAudioSample(project, "https://example.invalid/voice.wav"), /project-relative/);
    await fs.mkdir(path.join(project, "directory.wav"));
    await assert.rejects(resolveAudio(project, "directory.wav"), /local audio file/);
    const large = await fs.open(path.join(project, "large.wav"), "w");
    try { await large.truncate(8 * 1024 * 1024 + 1); } finally { await large.close(); }
    await assert.rejects(loadAudioSample(project, "large.wav"), /8 MiB/);
  } finally {
    await fs.rm(folder, { recursive: true, force: true });
  }
});

test("recording lookup keeps the selected line and cue prefix in scope", () => {
  const associations = {
    previous: { fr: { cue: "harbor.hello", path: "src/french.wav" } },
    selected: { en: { cue: "old", path: "src/old.wav" } },
    other: { en: { cue: "different", path: "src/other.wav" } },
  };
  assert.deepEqual(voiceRecordings(associations, "harbor", "selected"), [
    { id: "selected", locale: "en", cue: "old", path: "src/old.wav" },
    { id: "previous", locale: "fr", cue: "harbor.hello", path: "src/french.wav" },
  ]);
});
