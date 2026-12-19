"use strict";

const fs = require("node:fs/promises");
const path = require("node:path");
const { randomUUID } = require("node:crypto");
const { isPathInside, projectLayoutForUri } = require("../editor/project-layout");

const { cleanFrames, cleanRoutes } = require("./decorations");
const { cleanAnnotations } = require("./node-details");
const { cleanPreviews, cleanTestSets } = require("./preview-layout");

const emptyLayout = () => ({ version: 1, positions: {}, collapsed: [] });
const MAX_LAYOUT = 256 * 1024;

async function layoutLocation(uri, getClient) {
  const project = await projectLayoutForUri(uri, getClient);
  if (!project || !isPathInside(project.sourceDirectory, uri.fsPath)
      || !isPathInside(project.configDirectory, project.sourceDirectory)) return undefined;
  const relative = path.relative(project.sourceDirectory, uri.fsPath);
  return {
    root: project.configDirectory,
    file: path.join(project.configDirectory, "shader-graphs", relative + ".tuashader"),
  };
}

async function regularLayoutPath(location, create) {
  const root = await fs.realpath(location.root);
  const components = path.relative(location.root, location.file).split(path.sep);
  let current = root;
  for (const component of components.slice(0, -1)) {
    current = path.join(current, component);
    if (create) await fs.mkdir(current).catch(error => { if (error.code !== "EEXIST") throw error; });
    if (!(await fs.lstat(current)).isDirectory()) throw new Error("Shader layout has an invalid parent directory.");
  }
  const file = path.join(current, components.at(-1));
  const info = await fs.lstat(file).catch(error => {
    if (error.code !== "ENOENT") throw error;
  });
  if (info && (!info.isFile() || info.size > MAX_LAYOUT)) throw new Error("Invalid shader layout file.");
  return file;
}

function cleanLayout(data) {
  if (data?.version !== 1 || !data.positions || !Array.isArray(data.collapsed)) return emptyLayout();
  const positions = Object.fromEntries(Object.entries(data.positions).filter(([key, point]) =>
    key.length <= 512 && Number.isInteger(point?.x) && Number.isInteger(point?.y)
    && Math.abs(point.x) <= 2000 && Math.abs(point.y) <= 2000));
  const collapsed = [...new Set(data.collapsed.filter(key => typeof key === "string" && key.length <= 512))];
  return { version: 1, positions, collapsed, ...cleanAnnotations(data.annotations), ...cleanFrames(data.frames), ...cleanRoutes(data.routes),
    ...cleanPreviews(data.previews), ...cleanTestSets(data.testSets) };
}

async function readLayout(location) {
  if (!location) return emptyLayout();
  try {
    const file = await regularLayoutPath(location, false);
    return cleanLayout(JSON.parse(await fs.readFile(file, "utf8")));
  } catch {
    return emptyLayout();
  }
}

async function writeLayout(location, data) {
  const file = await regularLayoutPath(location, true);
  const text = JSON.stringify(cleanLayout(data), null, 2) + "\n";
  if (Buffer.byteLength(text) > MAX_LAYOUT) throw new Error("Shader layout exceeds the size limit.");
  const temporary = file + "." + randomUUID() + ".tmp";
  try {
    await fs.writeFile(temporary, text, { flag: "wx" });
    await fs.rename(temporary, file);
  } finally {
    await fs.rm(temporary, { force: true });
  }
}

module.exports = { emptyLayout, layoutLocation, readLayout, writeLayout };
