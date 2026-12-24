"use strict";
const { createHash } = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const HELPERS = { stores: ["store", "__tua_store"], pools: ["objectPool", "__tua_object_pool"], signals: ["signal", "__tua_signal", "new"], states: ["stateMachine", "__tua_state_machine", "create"], ecs: ["world"], inputs: ["input", "__tua_input"], audio: ["audioSystem", "__tua_audio_system"] };

function inside(root, file) {
  if (!root) return false;
  const relative = path.relative(path.resolve(root), path.resolve(file));
  return relative === "" || (relative !== ".." && !relative.startsWith(".." + path.sep) && !path.isAbsolute(relative));
}

// Keep line/column offsets while excluding comments and strings from binding
// detection. This is intentionally conservative, not a Lua expression evaluator.
function maskSource(source) {
  const blank = text => text.replace(/[^\n]/g, " ");
  return source.replace(/--\[(=*)\[[\s\S]*?\]\1\]|\[(=*)\[[\s\S]*?\]\2\]|--[^\n]*|"(?:\\[\s\S]|[^"\\])*"|'(?:\\[\s\S]|[^'\\])*'/g, blank);
}

function bindingAtLine(source, line, kind, constructor) {
  const masked = maskSource(source);
  const starts = [0];
  for (let i = 0; i < masked.length; i++) if (masked[i] === "\n") starts.push(i + 1);
  if (line < 1 || line > starts.length) return undefined;
  const targetEnd = starts[line] ?? masked.length;
  const helpers = new Set([...(HELPERS[kind] || []), ...(typeof constructor === "string" ? [constructor] : [])]);
  const assignment = /(?:^|\n)[ \t]*(?:local[ \t]+)?([A-Za-z_]\w*(?:[ \t]*\.[ \t]*[A-Za-z_]\w*)*)[ \t]*(?::[^=\n]+)?=[ \t\r\n]*([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*)[ \t\r\n]*([({])/g;
  let match, result;
  while ((match = assignment.exec(masked))) {
    if (match.index >= targetEnd) break;
    const callee = match[2].split(".").at(-1);
    if (!helpers.has(callee) && !helpers.has(match[2])) continue;
    const opening = assignment.lastIndex - 1;
    const stack = [masked[opening]], pairs = { ")": "(", "}": "{", "]": "[" };
    let end = opening + 1;
    for (; end < masked.length && stack.length && end - opening < 65536; end++) {
      const char = masked[end];
      if ("({[".includes(char)) stack.push(char);
      else if (pairs[char]) { if (stack.pop() !== pairs[char]) break; }
    }
    if (stack.length) continue;
    const startLine = masked.slice(0, opening).split("\n").length;
    const endLine = masked.slice(0, end).split("\n").length;
    if (line < startLine || line > endLine) continue;
    // Nested calls to the same constructor or multiple calls on one line do
    // not establish which result owns a binding. Keep only the source link.
    const nested = masked.slice(opening + 1, end - 1).match(/[A-Za-z_]\w*(?=\s*\()/g) || [];
    if (nested.some(name => helpers.has(name))) continue;
    const name = match[1].replace(/\s/g, "");
    const nameOffset = match.index + match[0].indexOf(match[1]);
    const nameLine = masked.slice(0, nameOffset).split("\n").length;
    const candidate = { name, line: nameLine, character: nameOffset - starts[nameLine - 1] };
    if (result) return undefined;
    result = candidate;
  }
  return result;
}

// Keep original text local to the extension. Never put source into tree arguments.
const revisions = new WeakMap();
const digest = text => createHash("sha256").update(text).digest("hex");

function currentOrigin(origin, text, exact = false) {
  if (!revisions.has(origin)) return origin;
  const original = revisions.get(origin);
  if (original == null) return;
  if (original === text) return origin;
  if (exact || !origin.name) return;
  // Permit an unchanged, unique declaration shifted by inserted/deleted lines.
  // Don't guess through an edited line, duplicate binding, or masked comment.
  const before = original.split(/\r?\n/), after = text.split(/\r?\n/);
  const declaration = before[origin.line - 1];
  const index = after.indexOf(declaration);
  if (index < 0 || after.lastIndexOf(declaration) !== index ||
      before.indexOf(declaration) !== before.lastIndexOf(declaration)) return;
  const binding = bindingAtLine(text, index + 1, "layouts", origin.constructorName);
  if (binding?.name === origin.name && binding.line === index + 1) return { ...origin, ...binding };
}

// Limit write-back to a direct local with a simple literal table. This is
// a textual edit guard. Built-in identity is confirmed by the language server.
function literalWidth(origin, text, data) {
  if (!origin?.name || origin.generated || origin.hotReload || origin.ambiguous || !data?.unique ||
      data.originalMode !== "fixed" || !Number.isInteger(data.temporary) ||
      data.temporary < 0 || data.temporary > 65535 || data.temporary === data.original ||
      !revisions.has(origin) || !currentOrigin(origin, text, true)) return;
  const line = text.split(/\r?\n/)[origin.line - 1];
  const call = /^(\s*local\s+(\w+)\s*=\s*Layout\.(\w+)\s*\(\s*\{)([^{}]*)\}\s*\)\s*$/.exec(line);
  if (!call || call[2] !== origin.name || call[3] !== origin.constructorName) return;
  const fields = call[4].split(",");
  let column = call[1].length, literal;
  for (const field of fields) {
    const pair = /^(\s*(\w+)\s*=\s*)(\d+(?:\.\d+)?|true|false|"[A-Za-z]+")\s*$/.exec(field);
    if (!pair && field.trim()) return;
    if (pair?.[2] === "width") {
      if (literal || Number(pair[3]) !== data.original) return;
      literal = { line: origin.line - 1, start: column + pair[1].length, length: pair[3].length,
        member: call[1].lastIndexOf(".") + 1, value: String(data.temporary) };
    }
    if (pair?.[2] === "minWidth" || pair?.[2] === "maxWidth") return;
    column += field.length + 1;
  }
  return literal;
}

function matchesLaunch(origin, document) {
  if (!origin || !revisions.has(origin)) return;
  const text = revisions.get(origin);
  if (!text) return;
  if (document) return document.getText() === text ? text : undefined;
  try {
    if (fs.statSync(origin.path).size <= 2 * 1024 * 1024 && fs.readFileSync(origin.path, "utf8") === text) return text;
  } catch { /* Removed source. */ }
}

class RuntimeOrigins {
  capture(entry) {
    const files = new Map();
    let remaining = 8 * 1024 * 1024, visits = 2048;
    const collect = directory => {
      for (const file of fs.readdirSync(directory, { withFileTypes: true })) {
        if (--visits < 0 || remaining <= 0) return;
        const name = path.join(directory, file.name);
        if (file.isDirectory()) collect(name);
        if (!file.isFile() || !name.endsWith(".lua.map.json")) continue;
        try {
          const generated = name.slice(0, -9);
          const size = fs.statSync(name).size;
          if (size > remaining) continue;
          remaining -= size;
          const map = this.readMap(generated);
          if (!map?.sourcePath || !inside(fs.realpathSync(entry.session.cwd), fs.realpathSync(map.sourcePath))) continue;
          const bytes = fs.statSync(map.sourcePath).size;
          if (bytes > remaining || bytes > 2 * 1024 * 1024) continue;
          remaining -= bytes;
          const text = fs.readFileSync(map.sourcePath, "utf8");
          if (!map.sourceHash || digest(text) !== map.sourceHash || !map.generatedHash ||
              (map.generatedPath && map.generatedPath !== generated)) continue;
          const lua = fs.lstatSync(generated);
          if (!lua.isFile() || lua.size > remaining || lua.size > 2 * 1024 * 1024) continue;
          remaining -= lua.size;
          if (digest(fs.readFileSync(generated)) === map.generatedHash) files.set(generated, { map, text });
        } catch { /* Incomplete maps stay unavailable. */ }
      }
    };
    try { collect(entry.outputDirectory); } catch { /* Running without source links is safe. */ }
    entry.layoutFiles = files;
  }

  constructor(readMap = () => undefined) { this.readMap = readMap; this.cache = new WeakMap(); }
  describe(entry, object) {
    if (!entry.outputDirectory || typeof object.source !== "string" || !object.source.startsWith("@") || !Number.isSafeInteger(object.line) || object.line < 1) return undefined;
    let cache = this.cache.get(entry);
    if (!cache || cache.generation !== entry.connectionGeneration) {
      cache = { generation: entry.connectionGeneration, objects: new Map() }; this.cache.set(entry, cache);
    }
    const key = `${object.id}:${object.kind}:${object.source}:${object.line}:${object.revision || ""}`;
    if (cache.objects.has(key)) return cache.objects.get(key);
    if (cache.objects.size >= 512) cache.objects.clear();
    let result;
    try {
      const source = object.source.slice(1);
      let generated = path.resolve(entry.outputDirectory, source);
      if (!inside(entry.outputDirectory, generated) && inside(entry.launcher?.directory, generated)) {
        generated = path.join(entry.outputDirectory, path.relative(entry.launcher.directory, generated));
      }
      if (!inside(entry.outputDirectory, generated) || !generated.endsWith(".lua")) return undefined;
      let file = generated, line = object.line, mapped = false;
      const layout = object.kind === "layouts";
      const hotReload = layout && /^tua-rev-[a-f0-9]{32}\.lua$/.test(source);
      const tagged = hotReload && entry.devSourceMaps?.mapsFor(source, [])[0];
      if (hotReload && !tagged) return; // The console packet may still be in flight.
      const captured = layout && entry.layoutFiles?.get(tagged ? tagged.generatedPath : generated);
      const map = tagged || captured?.map || this.readMap(generated);
      if (layout && map && !tagged && (!captured || !object.revision || object.revision !== map.generatedHash)) return;
      if (tagged && !inside(fs.realpathSync(entry.session.cwd), fs.realpathSync(tagged.sourcePath))) return;
      const mapping = map?.lineMappings?.find(item => item.generatedLine === object.line);
      if (mapping && map.sourcePath && inside(entry.session.cwd, map.sourcePath) && fs.existsSync(map.sourcePath)) {
        file = map.sourcePath; line = mapping.sourceLine; mapped = true;
      }
      if (!Number.isSafeInteger(line) || line < 1 || fs.statSync(file).size > 2 * 1024 * 1024) return undefined;
      const original = mapped && captured && captured.map.sourceHash === map.sourceHash && captured?.map.sourcePath === file;
      const text = original ? captured.text : fs.readFileSync(file, "utf8");
      if (tagged && (!mapped || digest(text) !== tagged.sourceHash)) return;
      if (line > text.split("\n").length) return undefined;
      const binding = bindingAtLine(text, line, object.kind, object.constructor);
      result = { path: file, line: binding?.line || line, character: binding?.character || 0,
        name: binding?.name, generated: !mapped, file: path.relative(entry.session.cwd || entry.outputDirectory, file) };
      if (layout) {
        // Only another constructor of this kind can own the same runtime
        // row. Layout.fill and a nested box in a row are distinct calls.
        const calls = maskSource(text).split("\n")[line - 1].matchAll(/\bLayout\s*\.\s*(\w+)\s*[({]/g);
        result.constructorName = object.constructor;
        result.ambiguous = [...calls].filter(match => match[1] === object.constructor).length > 1;
        if (tagged) result.hotReload = true;
        revisions.set(result, result.ambiguous ? null : text);
      }
    } catch { /* Missing maps or sources must not interrupt live inspection. */ }
    cache.objects.set(key, result);
    return result;
  }
}
module.exports = { RuntimeOrigins, bindingAtLine, maskSource, currentOrigin, literalWidth, matchesLaunch };
