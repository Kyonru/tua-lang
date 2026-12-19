"use strict";

const { ZipFile } = require("yazl");
const MAX_INTERCHANGE_BYTES = 8 * 1024 * 1024;
const MAX_TRANSLATION_BYTES = 2 * 1024 * 1024;
const MAX_TRANSLATION_CHANGES = 2048;

const FORMATS = [
  { label: "Recording sheet (CSV)", format: "csv", extension: "csv" },
  { label: "Recording sheet (Excel)", format: "xlsx", extension: "xlsx" },
  { label: "Localization interchange (JSON)", format: "json", extension: "json" },
  { label: "Mermaid graph", format: "mermaid", extension: "mmd" },
  { label: "Graphviz graph", format: "dot", extension: "dot" },
  { label: "Graph image (SVG)", format: "svg", extension: "svg" },
  { label: "Graph image (PNG)", format: "png", extension: "png" },
];

const columns = ["Text ID", "Document ID", "Source file", "Line", "Section", "Kind", "Speaker", "Expression", "Locale", "Source text", "Translation", "Resolved locale", "Translation status", "Voice cue", "Voice source locale", "Voice fallback", "Voice asset"];

function translationText(value) {
  return typeof value === "string" ? value : value ? JSON.stringify(value) : "";
}

function recordingRows(production, associations = {}) {
  const rows = [columns];
  for (const row of production.rows) {
    for (const locale of production.locales.length ? production.locales : [""]) {
      const translation = row.translations[locale];
      const voice = row.voice || {};
      const association = associations[row.id]?.[locale];
      rows.push([row.id, row.documentId, row.path, row.line, row.section, row.kind, row.speaker, row.expression,
        locale || "source", row.source, translationText(translation?.value), translation?.resolvedLocale,
        translation?.dynamic ? "dynamic" : translation?.exact !== null && translation?.exact !== undefined ? "translated" : translation?.value != null ? "fallback" : locale ? "missing" : "source",
        voice.cue, voice.sourceLocale, voice.fallback, association && association.cue === voice.cue ? association.path : ""]);
    }
  }
  return rows;
}

function safeCsvCell(value) {
  let text = String(value ?? "");
  // Prevent spreadsheet applications from interpreting authored prose as a formula.
  if (/^[\s\u0000-\u0020\u007F\uFEFF]*[=+\-@]/u.test(text) || /^[\t\r\n]/u.test(text)) text = "'" + text;
  return '"' + text.replaceAll('"', '""') + '"';
}

function csv(rows) {
  return Buffer.from("\uFEFF" + rows.map(row => row.map(safeCsvCell).join(",")).join("\r\n") + "\r\n", "utf8");
}

function xml(value) {
  return String(value ?? "").replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F\uFFFE\uFFFF]/gu, "\uFFFD")
    .replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replaceAll("'", "&apos;");
}

function xlsxText(value) {
  const text = String(value ?? "").replace(/_x[0-9a-f]{4}_/gi, match => "_x005F_" + match.slice(1))
    .replace(/[\u0000-\u0008\u000B-\u000D\u000E-\u001F\uFFFE\uFFFF]/gu, character => `_x${character.charCodeAt(0).toString(16).toUpperCase().padStart(4, "0")}_`);
  return xml(text);
}

function columnName(index) {
  let name = "";
  for (let number = index + 1; number; number = Math.floor((number - 1) / 26)) name = String.fromCharCode(65 + (number - 1) % 26) + name;
  return name;
}

async function xlsx(rows) {
  if (rows.length > 1_048_576 || rows.some(row => row.some(cell => String(cell ?? "").length > 32767))) throw new Error("Excel cell or row limit exceeded; use CSV or JSON for this export.");
  const zip = new ZipFile();
  const add = (name, contents) => zip.addBuffer(Buffer.from(contents, "utf8"), name, { mtime: new Date("1980-01-01T12:00:00Z"), compress: true });
  const header = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>';
  add("[Content_Types].xml", header + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>');
  add("_rels/.rels", header + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>');
  add("xl/workbook.xml", header + '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Dialogue" sheetId="1" r:id="rId1"/></sheets></workbook>');
  add("xl/_rels/workbook.xml.rels", header + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>');
  const data = rows.map((row, index) => `<row r="${index + 1}">${row.map((cell, column) => `<c r="${columnName(column)}${index + 1}" t="inlineStr"><is><t xml:space="preserve">${xlsxText(cell)}</t></is></c>`).join("")}</row>`).join("");
  add("xl/worksheets/sheet1.xml", header + `<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><cols><col min="1" max="9" width="22" customWidth="1"/><col min="10" max="11" width="56" customWidth="1"/><col min="12" max="17" width="24" customWidth="1"/></cols><sheetData>${data}</sheetData><autoFilter ref="A1:${columnName(columns.length - 1)}${rows.length}"/></worksheet>`);
  const chunks = [];
  const result = new Promise((resolve, reject) => { zip.outputStream.on("data", chunk => chunks.push(chunk)); zip.outputStream.on("error", reject); zip.outputStream.on("end", () => resolve(Buffer.concat(chunks))); });
  zip.end();
  return result;
}

function interchange(production, associations = {}) {
  const entries = production.rows.flatMap(row => production.locales.map(locale => {
    const cell = row.translations[locale] || {};
    const voice = associations[row.id]?.[locale];
    return { id: row.id, locale, source: row.source, path: row.path, line: row.line, kind: row.kind, speaker: row.speaker, voice: row.voice,
      voiceAsset: voice?.cue === row.voice?.cue ? voice?.path || null : null,
      editable: !!cell.editable, expected: cell.exact ?? null, translation: cell.exact ?? null, fallback: cell.value ?? null };
  }));
  const bytes = Buffer.from(JSON.stringify({ schemaVersion: 1, kind: "tua-dialogue-localization", entries }, null, 2) + "\n", "utf8");
  if (bytes.length > MAX_INTERCHANGE_BYTES) {
    throw new Error("Interchange export exceeds 8 MiB. Select one dialogue file or locale and export them separately.");
  }
  return bytes;
}

function importChanges(input) {
  if (Buffer.byteLength(input, "utf8") > MAX_INTERCHANGE_BYTES) throw new Error("Interchange file exceeds 8 MiB.");
  const model = JSON.parse(input);
  if (model.schemaVersion !== 1 || model.kind !== "tua-dialogue-localization" || !Array.isArray(model.entries)) throw new Error("Select a Tua dialogue localization interchange file.");
  const changes = [];
  const identities = new Set();
  const equal = (left, right) => JSON.stringify(typeof left === "object" && left !== null ? Object.fromEntries(Object.entries(left).sort()) : left) === JSON.stringify(typeof right === "object" && right !== null ? Object.fromEntries(Object.entries(right).sort()) : right);
  for (const entry of model.entries) {
    if (typeof entry.id !== "string" || typeof entry.locale !== "string" || typeof entry.source !== "string" || !Object.hasOwn(entry, "expected") || !Object.hasOwn(entry, "translation")) throw new Error("Interchange entry is incomplete.");
    const key = JSON.stringify([entry.id, entry.locale]);
    if (identities.has(key)) throw new Error(`Duplicate interchange identity: ${entry.id} (${entry.locale})`);
    identities.add(key);
    if (equal(entry.translation, entry.expected)) continue;
    if (!entry.editable || entry.translation === null) throw new Error(`Cannot replace a dynamic or remove an existing translation: ${entry.id}`);
    changes.push({ key: entry.id, locale: entry.locale, expectedSource: entry.source, expected: entry.expected, value: entry.translation });
  }
  if (changes.length > MAX_TRANSLATION_CHANGES) throw new Error("Import exceeds 2,048 changed translations; split the interchange file.");
  if (Buffer.byteLength(JSON.stringify(changes), "utf8") > MAX_TRANSLATION_BYTES) {
    throw new Error("Import exceeds 2 MiB of changed translations; split the interchange file.");
  }
  return changes;
}

const routeColors = { choice: "#3e7bc3", branchTrue: "#3b8d64", branchFalse: "#b58b32", fallback: "#9c6c2e", wait: "#8768b0", actionSuccess: "#3b8d64", actionFailure: "#b65b5b" };
function graphIds(production) { return new Map(production.nodes.map((node, index) => [node.id, "n" + (index + 1)])); }
function dot(production) {
  const ids = graphIds(production);
  const quote = value => JSON.stringify(String(value));
  const body = production.nodes.map(node => `  ${ids.get(node.id)} [label=${quote(node.section + "\n" + node.path)}, tooltip=${quote(node.id)}${node.external ? ', style=dashed' : ''}];`);
  for (const edge of production.edges) body.push(`  ${ids.get(edge.from)} -> ${ids.get(edge.to)} [label=${quote(edge.label)}, color="${routeColors[edge.kind] || "#737373"}"${edge.error ? `, style=dashed, tooltip=${quote(edge.error)}` : ""}];`);
  return Buffer.from('digraph Dialogue {\n  rankdir=LR;\n  node [shape=box, style=rounded];\n' + body.join("\n") + "\n}\n");
}
function mermaid(production) {
  const ids = graphIds(production);
  // Mermaid's entity syntax avoids syntax delimiters inside user-authored labels.
  const label = value => String(value).replace(/[&"<>|`\[\]{}#\\\r\n]/gu, ch => ch === "\n" || ch === "\r" ? " " : `#${ch.codePointAt(0)};`);
  const body = production.nodes.map(node => `  ${ids.get(node.id)}["${label(node.section + " · " + node.path)}"]`);
  for (const edge of production.edges) body.push(`  ${ids.get(edge.from)} ${edge.error ? '-.->' : '-->'}|"${label(edge.label)}"| ${ids.get(edge.to)}`);
  return Buffer.from("flowchart LR\n" + body.join("\n") + "\n");
}

function graphSvg(production) {
  // Directed breadth-first columns keep connected routes readable and retain
  // disconnected roots, loops and cross-file targets. Edge lanes are stable.
  const outgoing = new Map(production.nodes.map(node => [node.id, []]));
  const incoming = new Map(production.nodes.map(node => [node.id, 0]));
  for (const edge of production.edges) { outgoing.get(edge.from).push(edge.to); incoming.set(edge.to, incoming.get(edge.to) + 1); }
  const layers = new Map();
  const visit = (root, depth) => {
    const queue = [[root, depth]];
    for (let index = 0; index < queue.length; index++) {
      const [id, level] = queue[index];
      if (layers.has(id)) continue;
      layers.set(id, level);
      for (const target of outgoing.get(id)) if (!layers.has(target)) queue.push([target, level + 1]);
    }
  };
  for (const node of production.nodes.filter(node => !incoming.get(node.id))) visit(node.id, 0);
  for (const node of production.nodes) if (!layers.has(node.id)) visit(node.id, 0);
  const counts = new Map();
  const positions = new Map();
  const width = 220, height = 68, gapX = 180, gapY = 40, margin = 90;
  for (const node of production.nodes) {
    const column = layers.get(node.id); const row = counts.get(column) || 0; counts.set(column, row + 1);
    positions.set(node.id, { x: margin + column * (width + gapX), y: margin + row * (height + gapY), column });
  }
  const maxX = Math.max(margin + width, ...[...positions.values()].map(p => p.x + width));
  const maxY = Math.max(margin + height, ...[...positions.values()].map(p => p.y + height));
  let backIndex = 0;
  const viewWidth = maxX + margin;
  const shorten = (value, length) => Array.from(String(value)).length > length ? Array.from(String(value)).slice(0, length - 1).join("") + "…" : String(value);
  const edgeParts = production.edges.map((edge, index) => {
    const from = positions.get(edge.from), to = positions.get(edge.to);
    const sx = from.x + width, sy = from.y + height / 2, tx = to.x, ty = to.y + height / 2;
    const color = routeColors[edge.kind] || "#737373";
    const back = to.column <= from.column || to.column > from.column + 1;
    const laneY = back ? maxY + 20 + backIndex++ * 16 : 0;
    const mx = sx + 18 + (index % 7) * 10;
    const enter = tx - 18 - (index % 7) * 10;
    const points = back ? `M${sx} ${sy} H${mx} V${laneY} H${enter} V${ty} H${tx}` : `M${sx} ${sy} H${mx} V${ty} H${tx}`;
    const labelX = back ? Math.min(mx, enter) + 4 : sx + 8, labelY = back ? laneY - 4 : Math.min(sy, ty) - 5;
    return `<g><title>${xml(edge.label + (edge.error ? " · " + edge.error : ""))}</title><path d="${points}" fill="none" stroke="${color}" stroke-width="1.6" ${edge.error ? 'stroke-dasharray="5 4"' : ''} marker-end="url(#arrow)"/><text x="${labelX}" y="${labelY}" font-size="11" fill="${color}">${xml(shorten(edge.label, 26))}</text></g>`;
  });
  const nodeParts = production.nodes.map(node => {
    const { x, y } = positions.get(node.id);
    return `<g><title>${xml(node.id)}</title><rect x="${x}" y="${y}" width="${width}" height="${height}" rx="6" fill="#f6f8fa" stroke="#9ba7b5" ${node.external ? 'stroke-dasharray="5 4"' : ''}/><text x="${x + 12}" y="${y + 25}" font-size="14" font-weight="600" fill="#172635">${xml(shorten(node.section, 28))}</text><text x="${x + 12}" y="${y + 46}" font-size="11" fill="#415363">${xml(shorten(node.path, 33))}</text></g>`;
  });
  const viewHeight = maxY + margin + backIndex * 16;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${viewWidth}" height="${viewHeight}" viewBox="0 0 ${viewWidth} ${viewHeight}" font-family="sans-serif"><defs><marker id="arrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto"><path d="M0 0 L8 4 L0 8Z" fill="#687786"/></marker></defs><rect width="100%" height="100%" fill="#fff"/>${edgeParts.join("")}${nodeParts.join("")}</svg>`;
}

async function exportBytes(format, production, associations) {
  switch (format) {
    case "csv": return csv(recordingRows(production, associations));
    case "xlsx": return xlsx(recordingRows(production, associations));
    case "json": return interchange(production, associations);
    case "dot": return dot(production);
    case "mermaid": return mermaid(production);
    case "svg": return Buffer.from(graphSvg(production));
    default: throw new Error("Unknown export format.");
  }
}

module.exports = { FORMATS, exportBytes, graphSvg, importChanges, recordingRows };
