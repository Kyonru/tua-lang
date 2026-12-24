"use strict";
const fs = require("node:fs/promises");
const path = require("node:path");
const os = require("node:os");
const { promisify } = require("node:util");
const execute = promisify(require("node:child_process").execFile);
const { luaString } = require("./launcher");

function dirtyInputs(workspace, layout) {
  const cwd = layout.configDirectory;
  const files = [layout.configPath || path.join(cwd, "tua.toml"),
    path.join(cwd, "tests", "layout-preview.json"), path.join(cwd, "tests", "layout-preview.lua")];
  return workspace.textDocuments.filter(doc => {
    if (!doc.isDirty || doc.uri.scheme !== "file") return false;
    const file = doc.uri.fsPath;
    if (files.some(input => path.relative(input, file) === "")) return true;
    const relative = path.relative(layout.sourceDirectory, file);
    return !path.isAbsolute(relative) && relative !== ".." && !relative.startsWith(".." + path.sep);
  });
}

async function prepareComparison({ workspace, window }, layout) {
  const inputs = dirtyInputs(workspace, layout);
  if (!inputs.length) return "ready";
  const files = inputs.map(doc => path.relative(layout.configDirectory, doc.uri.fsPath)).join(", ");
  const answer = await window.showQuickPick([
    { label: "Save and compare", detail: files, action: "save" },
    { label: "Compare saved version", detail: "Exclude unsaved changes from this comparison.", action: "disk" },
    { label: "Cancel" },
  ], { title: "Compare Layouts", placeHolder: "Unsaved changes in " + files });
  if (answer?.action === "disk") return "disk";
  if (answer?.action !== "save") return;
  for (const doc of inputs) {
    if (doc.isDirty && (doc.isClosed || !await doc.save())) {
      window.showWarningMessage("Comparison cancelled. Could not save " + doc.uri.fsPath);
      return;
    }
  }
  if (dirtyInputs(workspace, layout).length) {
    window.showWarningMessage("Layout inputs changed during save. Compare again when ready.");
    return;
  }
  return "ready";
}

function validateCases(cases) {
  if (!Array.isArray(cases) || cases.length < 2 || cases.length > 8) throw Error("Provide 2 to 8 layout cases.");
  const ids = new Set();
  for (const c of cases) {
    if (typeof c?.id !== "string" || !/^[a-z][a-z0-9-]{0,39}$/.test(c.id) || ids.has(c.id) ||
        ![c.width, c.height].every(n => Number.isSafeInteger(n) && n >= 64 && n <= 2048) ||
        typeof c.locale !== "string" || !/^[a-zA-Z0-9_-]{1,24}$/.test(c.locale) ||
        !Number.isFinite(c.fontScale) || c.fontScale < 0.5 || c.fontScale > 4) {
      throw Error("Each case needs a unique lowercase id, width and height (64–2048), locale and fontScale (0.5–4).");
    }
    ids.add(c.id);
  }
  return cases;
}

async function bounded(file, limit) {
  const stat = await fs.lstat(file);
  if (!stat.isFile() || stat.size > limit) throw Error("Invalid or oversized capture file " + path.basename(file));
  return fs.readFile(file);
}

function parseBounds(text) {
  const lines = text.split("\n");
  if (lines.length > 512) throw Error("Layout capture too large");
  return lines.map(line => {
    const [name, ...numbers] = line.split("\t");
    const values = numbers.map(Number);
    if (!/^[A-Za-z0-9_/-]+$/.test(name) || values.length !== 6 || !values.every(Number.isFinite)) throw Error("Invalid layout bounds");
    const [x, y, width, height, dx, dy] = values;
    return { name, x, y, width, height, dx, dy };
  });
}

async function captureLayouts({ cwd, outputDirectory, loveCommand, tuaCommand, assetsDirectory, signal, progress }) {
  const spec = path.join(cwd, "tests", "layout-preview");
  const cases = validateCases(JSON.parse(await bounded(spec + ".json", 16384)));
  const scenario = await bounded(spec + ".lua", 128 * 1024);
  const captures = [];
  progress?.("Building the project");
  await execute(tuaCommand, ["build"], { cwd, timeout: 120000, signal });
  for (const c of cases) {
    progress?.(c.id);
    const root = await fs.mkdtemp(path.join(os.tmpdir(), "tua-layout-case-"));
    try {
      const game = path.join(root, "game");
      await fs.cp(outputDirectory, game, { recursive: true, filter: async file => {
        if ((await fs.lstat(file)).isSymbolicLink()) throw Error("Use a build without symbolic links for comparisons.");
        return true;
      } });
      await fs.rename(path.join(game, "main.lua"), path.join(game, "__layout_game.lua"));
      await fs.writeFile(path.join(game, "__layout_scenario.lua"), scenario);
      await fs.writeFile(path.join(game, "conf.lua"), `function love.conf(t)
  t.identity = ${luaString(path.basename(root))}
  t.window.width, t.window.height = ${c.width}, ${c.height}
  t.window.visible, t.window.vsync = false, 0
  t.modules.audio = false
end
`);
      const launcher = await fs.readFile(path.join(assetsDirectory, "capture.lua"), "utf8");
      const settings = `{ id = ${luaString(c.id)}, width = ${c.width}, height = ${c.height}, locale = ${luaString(c.locale)}, fontScale = ${c.fontScale}, output = ${luaString(root)} }`;
      await fs.writeFile(path.join(game, "main.lua"), launcher.replace("local case = ...", "local case = " + settings));
      await execute(loveCommand, [game], { cwd: root, timeout: 20000, signal });
      const nodes = parseBounds(String(await bounded(path.join(root, "bounds.tsv"), 1024 * 1024)));
      const pixels = String(await bounded(path.join(root, "pixels.txt"), 64));
      const frame = await bounded(path.join(root, "frame.png"), 8 * 1024 * 1024);
      if (!/^[0-9a-f]{64}$/.test(pixels) || frame.readUInt32BE(16) !== c.width || frame.readUInt32BE(20) !== c.height) {
        throw Error("Unexpected pixel dimensions. Use a 1× capture viewport.");
      }
      captures.push({ id: c.id, width: c.width, height: c.height, locale: c.locale, fontScale: c.fontScale, nodes, pixels, frame });
    } finally {
      await fs.rm(root, { recursive: true, force: true });
    }
  }
  return captures;
}

function compareLayouts(before, after) {
  const byId = new Map(before.map(view => [view.id, view]));
  const changes = [];
  for (const next of after) {
    const prior = byId.get(next.id);
    if (!prior) {
      changes.push({ id: next.id, added: true });
      continue;
    }
    byId.delete(next.id);
    const old = new Map(prior.nodes.map(node => [node.name, node]));
    const bounds = [];
    for (const node of next.nodes) {
      const original = old.get(node.name);
      if (!original || ["x", "y", "width", "height", "dx", "dy"].some(key => node[key] !== original[key])) {
        bounds.push({ name: node.name, before: original, after: node });
      }
      old.delete(node.name);
    }
    for (const node of old.values()) bounds.push({ name: node.name, before: node });
    const pixels = prior.pixels !== next.pixels;
    const settings = ["locale", "width", "height", "fontScale"].some(key => prior[key] !== next[key]);
    if (bounds.length || pixels || settings) changes.push({ id: next.id, bounds, pixels, settings });
  }
  for (const id of byId.keys()) changes.push({ id, removed: true });
  return changes;
}

function describeBox(node) {
  if (!node) return "absent";
  const bounds = [node.x, node.y, node.width, node.height].map(Number).join(", ");
  const overflow = [node.dx > 0 && "width +" + Number(node.dx), node.dy > 0 && "height +" + Number(node.dy)].filter(Boolean);
  return bounds + (overflow.length ? " (" + overflow.join(", ") + " px)" : "");
}

function captureHtml(captures, changes, savedOnly = false) {
  const views = captures.map(c => {
    const delta = changes?.find(change => change.id === c.id);
    const affected = (delta?.bounds || []).map(item => {
      const name = String(item.name).replace(/[^a-zA-Z0-9_/-]/g, "?");
      return "<li><code>" + name + "</code><br>" + describeBox(item.before) + " → " + describeBox(item.after) + "</li>";
    }).join("");
    const warnings = c.nodes.filter(node => node.dx > 0 || node.dy > 0);
    const description = `${c.width} × ${c.height} · ${c.locale} · ${c.fontScale}×`;
    const markers = warnings.map((n, i) => `<a href="#${c.id}-${i}" aria-label="Inspect ${n.name}" style="left:${n.x / c.width * 100}%;top:${n.y / c.height * 100}%;width:${n.width / c.width * 100}%;height:${n.height / c.height * 100}%"></a>`).join("");
    const messages = warnings.map((n, i) => `<li tabindex="-1" id="${c.id}-${i}"><code>${n.name}</code> · ${[n.dx && "width +" + n.dx, n.dy && "height +" + n.dy].filter(Boolean).join(", ")} px</li>`).join("");
    const rows = c.nodes.map(n => `<tr><td>${n.name}</td><td>${n.x}, ${n.y}</td><td>${n.width} × ${n.height}</td></tr>`).join("");
    return `<section id="view-${c.id}" tabindex="-1"><h2>${description}</h2><figure><img src="data:image/png;base64,${c.frame.toString("base64")}" alt="${c.id} · ${description}">${markers}</figure>
      ${messages ? "<ul>" + messages + "</ul>" : "<p>No local overflow</p>"}
      ${affected ? '<details open><summary>Changed boxes · x, y, width, height</summary><ul>' + affected + '</ul></details>' : ''}
      <details><summary>${c.nodes.length} boxes · ${c.id}</summary><table><tr><th>Path</th><th>Position</th><th>Size</th></tr>${rows}</table></details></section>`;
  });
  const summary = changes == null ? "" : changes.length === 0 ? "<p>Matches the baseline.</p>" :
    "<p>Changed since baseline</p><ul>" + changes.map(change => {
      const info = change.added ? "added" : change.removed ? "removed" : [
        change.settings && "settings", change.pixels && "pixels",
        change.bounds.length && change.bounds.length + (change.bounds.length === 1 ? " box" : " boxes"),
      ].filter(Boolean).join(" · ");
      const name = change.removed ? change.id : '<a href="#view-' + change.id + '">' + change.id + '</a>';
      return "<li>" + name + " · " + info + "</li>";
    }).join("") + "</ul>";
  return `<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'">
<style>body{padding:16px;color:var(--vscode-foreground)}main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,390px),1fr));gap:24px}
h2{font-size:1.1em}figure{position:relative;margin:0;overflow:hidden}img{display:block;width:100%}
section{min-width:0;scroll-margin-top:12px}a{color:var(--vscode-textLink-foreground,inherit)}figure a{position:absolute;outline:3px dashed #ff8f30;outline-offset:-4px;box-shadow:inset 0 0 0 5px #20180e}
:focus,:target{outline:2px solid var(--vscode-focusBorder,currentColor)}summary{cursor:pointer}ul{padding-left:16px}li,td{overflow-wrap:anywhere}
table{width:100%;text-align:left}td,th{padding:4px;border-bottom:1px solid var(--vscode-panel-border)}td+td{white-space:nowrap}</style></head>
<body>${savedOnly ? "<p><strong>Saved version only.</strong> Unsaved edits are excluded.</p>" : ""}${summary}<main>${views.join("")}</main></body></html>`;
}

module.exports = { prepareComparison, dirtyInputs, compareLayouts, captureLayouts, captureHtml, validateCases, parseBounds };
