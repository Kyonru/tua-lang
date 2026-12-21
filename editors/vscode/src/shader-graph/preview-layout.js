"use strict";

const { cleanMotion } = require("./motions");

// Layout-only preview state in the optional .tuashader file. It never affects
// GLSL or packages.

// Which cards show a preview thumbnail, by layout key.
function cleanPreviews(previews) {
  if (!previews || typeof previews !== "object" || Array.isArray(previews)) return {};
  const entries = Object.entries(previews)
    .filter(([key, on]) => key.length <= 512 && typeof on === "boolean")
    .slice(0, 512);
  return entries.length ? { previews: Object.fromEntries(entries) } : {};
}

// A runtime input value: a number, a boolean, up to four numbers, an
// { image } path for an Image input, or a { motion } for a moving number.
function cleanValue(value) {
  if (typeof value === "boolean") return value;
  // A project image for an Image input, by path under the source folder.
  if (value && typeof value === "object" && !Array.isArray(value)) {
    if (value.motion !== undefined) return cleanMotion(value);
    const image = value.image;
    return typeof image === "string" && image.length <= 512 && !/[\x00-\x1f]|(^|\/)\.\.(\/|$)|^\//u.test(image)
      ? { image } : undefined;
  }
  if (typeof value === "number") return Number.isFinite(value) ? value : undefined;
  if (Array.isArray(value) && value.length >= 1 && value.length <= 4 && value.every(Number.isFinite)) return [...value];
  return undefined;
}

// Named manual test sets for runtime inputs, like Godot's per-material
// parameters. At most 16 sets of 64 values each.
function cleanTestSets(testSets) {
  if (!testSets || typeof testSets !== "object" || !Array.isArray(testSets.sets)) return {};
  const names = new Set();
  const sets = [];
  for (const set of testSets.sets) {
    const name = typeof set?.name === "string" ? set.name.trim().slice(0, 64) : "";
    if (!name || names.has(name) || sets.length >= 16) continue;
    names.add(name);
    const values = {};
    for (const [input, value] of Object.entries(set.values && typeof set.values === "object" ? set.values : {}).slice(0, 64)) {
      const clean = cleanValue(value);
      if (/^[A-Za-z_][A-Za-z0-9_]{0,127}$/.test(input) && clean !== undefined) values[input] = clean;
    }
    sets.push({ name, values });
  }
  if (!sets.length) return {};
  const active = names.has(testSets.active) ? testSets.active : sets[0].name;
  return { testSets: { active, sets } };
}

module.exports = { cleanPreviews, cleanTestSets, cleanValue };
