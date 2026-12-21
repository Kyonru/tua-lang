"use strict";
const assert = require("node:assert/strict");
const test = require("node:test");
const yauzl = require("yauzl");
const { exportBytes, graphSvg, importChanges } = require("../../src/localization/production-exports");

const production = {
  locales: ["fr"],
  rows: [{ id: "harbor.hello", path: "scene.tdialogue", line: 3, section: "start", kind: "line", speaker: "Guide", source: '=SUM(1,2) — Zoé, "bonjour"', voice: { cue: "guide.hello", sourceLocale: "en", fallback: "silent" }, translations: { fr: { exact: "Salut, Zoé", value: "Salut, Zoé", editable: true, resolvedLocale: "fr" } } }],
  nodes: [{ id: "scene#start", path: "scene", section: "start" }, { id: "scene#end", path: "scene", section: "end" }],
  edges: [{ from: "scene#start", to: "scene#end", kind: "choice", label: "Continue <now>" }, { from: "scene#end", to: "scene#start", kind: "fallback", label: "Return" }],
};

function unpack(bytes) {
  return new Promise((resolve, reject) => yauzl.fromBuffer(bytes, { lazyEntries: true }, (error, zip) => {
    if (error) return reject(error);
    const files = new Map();
    zip.on("error", reject);
    zip.on("end", () => resolve(files));
    zip.on("entry", entry => zip.openReadStream(entry, (error, stream) => {
      if (error) return reject(error);
      const chunks = [];
      stream.on("error", reject);
      stream.on("data", chunk => chunks.push(chunk));
      stream.on("end", () => { files.set(entry.fileName, Buffer.concat(chunks).toString("utf8")); zip.readEntry(); });
    }));
    zip.readEntry();
  }));
}

test("production exports preserve Unicode, stable identity and safe spreadsheet text", async () => {
  const associations = { "harbor.hello": { fr: { cue: "guide.hello", path: "src/voice/fr/hello.ogg" } } };
  const csv = (await exportBytes("csv", production, associations)).toString();
  assert.match(csv, /"'=SUM\(1,2\) — Zoé, ""bonjour"""/);
  assert.match(csv, /src\/voice\/fr\/hello\.ogg/);
  const excel = await exportBytes("xlsx", production, associations);
  assert.deepEqual(excel, await exportBytes("xlsx", production, associations));
  const files = await unpack(excel);
  const sheet = files.get("xl/worksheets/sheet1.xml");
  assert.match(sheet, /t="inlineStr"/);
  assert.match(sheet, /=SUM\(1,2\) — Zoé, &quot;bonjour&quot;/);
  assert.doesNotMatch(sheet, /<f>/);
  assert.match(sheet, /harbor\.hello/);
  const json = JSON.parse(await exportBytes("json", production, associations));
  assert.equal(json.entries[0].voiceAsset, "src/voice/fr/hello.ogg");
  assert.equal(importChanges(JSON.stringify(json)).length, 0);
  json.entries[0].translation = "Bonjour Zoé";
  assert.deepEqual(importChanges(JSON.stringify(json)), [{ key: "harbor.hello", locale: "fr", expectedSource: production.rows[0].source, expected: "Salut, Zoé", value: "Bonjour Zoé" }]);
  json.entries.push(json.entries[0]);
  assert.throws(() => importChanges(JSON.stringify(json)), /Duplicate/);
});

test("production graph files retain authored routes, including return paths", async () => {
  const dot = (await exportBytes("dot", production)).toString();
  const mermaid = (await exportBytes("mermaid", production)).toString();
  assert.match(dot, /n1 -> n2/);
  assert.match(dot, /n2 -> n1/);
  assert.match(mermaid, /n1 -->\|"Continue #60;now#62;"\| n2/);
  const svg = graphSvg(production);
  assert.match(svg, /Continue &lt;now&gt;/);
  assert.match(svg, /Return/);
  assert.equal(svg, graphSvg(production));
});

test("interchange exports fit the import byte limit and changed batches fit the server limit", async () => {
  const locales = Array.from({ length: 64 }, (_, index) => `en-${String(index).padStart(3, "0")}`);
  const rows = Array.from({ length: 100 }, (_, index) => ({
    id: `scene.line${index}`, source: "é".repeat(600), path: "scene.tdialogue", line: index + 1,
    translations: Object.fromEntries(locales.map(locale => [locale, { editable: true, exact: null, value: null }])),
  }));
  await assert.rejects(exportBytes("json", { locales, rows }), /Select one dialogue file or locale/);
  const exportFile = await exportBytes("json", { locales: [locales[0]], rows });
  assert.deepEqual(importChanges(exportFile.toString("utf8")), []);
  const imported = JSON.parse(exportFile);
  for (const entry of imported.entries) entry.translation = "é".repeat(11000);
  assert.throws(() => importChanges(JSON.stringify(imported)), /2 MiB of changed translations/);
});
