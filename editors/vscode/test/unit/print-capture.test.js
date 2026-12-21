"use strict";

const assert = require("node:assert/strict");
const test = require("node:test");
const { PrintCapture } = require("../../src/workspace/print-capture");

const token = "123456789abcdef012345678";
const marker = text => "\x1eTUA_PRINT:" + token + ":" + text + "\x1f";
const begin = marker("B:" + Buffer.from("nested/player.lua").toString("hex") + ":12");
const end = marker("E:OK");

test("print markers preserve split UTF-8, multiline output and preceding partial writes", () => {
  const lines = [];
  const capture = new PrintCapture(token, (line, location) => lines.push({ line, location }));
  const bytes = Buffer.from("partial " + begin + "hello 🌊\nsecond\n" + end + "ordinary\n");
  for (const byte of bytes) capture.write(Buffer.from([byte]));
  capture.finish();
  assert.deepEqual(lines, [
    { line: "partial hello 🌊", location: undefined },
    { line: "second", location: { source: "nested/player.lua", line: 12 } },
    { line: "ordinary", location: undefined },
  ]);
});

test("failed, nested, unclosed and oversized print captures retain original output without a guessed location", () => {
  const lines = [];
  const capture = new PrintCapture(token, (line, location) => lines.push({ line, location }));
  capture.write(begin + "bad partial" + marker("E:RAW") + " rest\n");
  capture.write(begin + "x".repeat(70000) + "\n" + end);
  capture.write(begin + "unfinished");
  capture.finish();
  assert.equal(lines[0].line, "bad partial rest");
  assert.equal(lines.slice(1, -1).map(line => line.line).join("").length, 70000);
  assert.equal(lines.at(-1).line, "unfinished");
  assert(lines.every(line => line.location === undefined));
});

test("a different launch's protocol-looking output is kept verbatim", () => {
  const lines = [];
  const capture = new PrintCapture(token, line => lines.push(line));
  const raw = "\x1eTUA_PRINT:other:B:6162:9\x1f";
  capture.write(raw + "\n");
  capture.finish();
  assert.deepEqual(lines, [raw]);
});
