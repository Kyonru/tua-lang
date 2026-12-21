"use strict";

const fs = require("node:fs/promises");
const path = require("node:path");
const { isPathInside } = require("../editor/project-layout");
const vscode = require("vscode");

// Resolve only the fonts actually referenced by a preview. Files remain local
// webview resources and Chromium caches them across refreshes.
async function fontResources(webview, sourceDirectory, paths) {
  const resources = [];
  if (!sourceDirectory) return resources;
  const root = await fs.realpath(sourceDirectory).catch(() => undefined);
  if (!root) return resources;
  const fonts = [...new Set(paths.filter(value => typeof value === "string" && value))].sort();
  for (const font of fonts.slice(0, 32)) {
    if (!/\.(?:ttf|otf)$/i.test(font) || path.isAbsolute(font) || /[:\\]/.test(font) || font.split("/").includes("..")) continue;
    try {
      const file = await fs.realpath(path.resolve(root, font));
      if (!isPathInside(root, file)) continue;
      const stat = await fs.stat(file);
      if (!stat.isFile() || stat.size > 16 * 1024 * 1024) continue;
      const resource = webview.asWebviewUri(vscode.Uri.file(file)).with({ query: String(stat.mtimeMs) });
      resources.push({ font, uri: resource.toString(), directory: path.dirname(file) });
    } catch { /* preview uses its fallback font */ }
  }
  return resources;
}

function fontPaths(typography) {
  if (!typography) return [];
  return [typography.base, ...Object.values(typography.styleFonts || {}), ...(typography.lines || []).flat()];
}

function addFontRoots(webview, resources, baseRoots = []) {
  const roots = [...new Set(resources.map(resource => resource.directory))].map(file => vscode.Uri.file(file));
  webview.options = { ...webview.options, localResourceRoots: [...baseRoots, ...roots] };
}

module.exports = { fontResources, fontPaths, addFontRoots };
