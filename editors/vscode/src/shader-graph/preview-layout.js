"use strict";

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

module.exports = { cleanPreviews };
