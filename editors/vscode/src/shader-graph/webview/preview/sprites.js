"use strict";

// Built-in preview sprites, drawn the way a LÖVE game would load a sprite
// image: a sample picture, and white shapes on transparent pixels. Custom
// assets are workspace images.

const SPRITES = ["sample", "square", "circle", "star", "rounded"];
const LABELS = { sample: "Sample picture", square: "Square", circle: "Circle", star: "Star", rounded: "Rounded square", custom: "Custom asset" };

function path(context, kind, size) {
  const c = size / 2;
  context.beginPath();
  if (kind === "circle") {
    context.arc(c, c, c - 1, 0, Math.PI * 2);
  } else if (kind === "star") {
    for (let i = 0; i < 10; i++) {
      const radius = i % 2 ? (c - 1) * 0.42 : c - 1;
      const angle = -Math.PI / 2 + i * Math.PI / 5;
      context[i ? "lineTo" : "moveTo"](c + radius * Math.cos(angle), c + radius * Math.sin(angle) + size * 0.05);
    }
    context.closePath();
  } else if (kind === "rounded") {
    const r = size * 0.18;
    context.moveTo(r, 0);
    context.arcTo(size, 0, size, size, r);
    context.arcTo(size, size, 0, size, r);
    context.arcTo(0, size, 0, 0, r);
    context.arcTo(0, 0, size, 0, r);
    context.closePath();
  } else {
    context.rect(0, 0, size, size);
  }
}

// A small scene with what shaders act on: several hues, a ramp from black to
// white, sharp edges, fine detail, and clear and half-clear areas.
function picture(context, size) {
  const at = part => Math.round(part * size);
  const block = (color, x, y, w, h) => {
    context.fillStyle = color;
    context.fillRect(at(x), at(y), at(x + w) - at(x), at(y + h) - at(y));
  };
  const shape = (color, draw) => {
    context.fillStyle = color;
    context.beginPath();
    draw();
    context.fill();
  };
  const disc = (color, x, y, r) => shape(color, () => context.arc(x * size, y * size, r * size, 0, Math.PI * 2));
  const peak = (color, points) => shape(color, () => points.forEach(([x, y], i) => context[i ? "lineTo" : "moveTo"](x * size, y * size)));

  // Clear corners around a rounded card.
  context.save();
  path(context, "rounded", size);
  context.clip();
  const sky = context.createLinearGradient(0, 0, 0, size * 0.7);
  sky.addColorStop(0, "#1d2b64");
  sky.addColorStop(0.55, "#4a90d9");
  sky.addColorStop(1, "#ffc48a");
  context.fillStyle = sky;
  context.fillRect(0, 0, size, size);
  disc("#ffe14d", 0.27, 0.27, 0.12);
  peak("#6b4a9e", [[0.3, 0.68], [0.62, 0.26], [0.95, 0.68]]);
  peak("#ffffff", [[0.54, 0.364], [0.62, 0.26], [0.7, 0.36], [0.62, 0.4]]);
  disc("#3fae5a", 0.15, 0.95, 0.4);
  disc("#1f7a4d", 0.8, 1.02, 0.42);
  // A house with hard edges.
  block("#d93a3a", 0.3, 0.58, 0.2, 0.2);
  peak("#5a1f2b", [[0.26, 0.58], [0.4, 0.45], [0.54, 0.58]]);
  block("#ffe9b0", 0.37, 0.66, 0.06, 0.12);
  // Single-pixel detail.
  const cell = Math.max(1, Math.round(size / 64));
  for (let y = at(0.62); y < at(0.78); y += cell) {
    for (let x = at(0.66); x < at(0.86); x += cell) {
      context.fillStyle = (x / cell + y / cell) % 2 < 1 ? "#101010" : "#f5f5f5";
      context.fillRect(x, y, cell, cell);
    }
  }
  const ramp = context.createLinearGradient(0, 0, size, 0);
  ramp.addColorStop(0, "#000000");
  ramp.addColorStop(1, "#ffffff");
  context.fillStyle = ramp;
  context.fillRect(0, at(0.86), size, size - at(0.86));
  // Half-clear glass with a clear center.
  context.globalCompositeOperation = "destination-out";
  disc("rgba(0, 0, 0, 0.5)", 0.8, 0.22, 0.12);
  disc("#000000", 0.8, 0.22, 0.05);
  context.restore();
}

const cache = new Map();

// A square canvas per kind and size, reused across previews.
function builtinSprite(document, kind = "square", size = 128) {
  const key = kind + ":" + size;
  if (cache.has(key)) return cache.get(key);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const context = canvas.getContext("2d");
  if (kind === "sample") {
    picture(context, size);
  } else {
    context.fillStyle = "#ffffff";
    path(context, kind, size);
    context.fill();
  }
  cache.set(key, canvas);
  return canvas;
}

// Checkerboard, dark, light or transparent backgrounds behind a preview, sized in CSS pixels.
function paintBackground(context, width, height, background = "checker", scale = 1) {
  // Transparent shows exactly what a LÖVE Canvas would hold.
  if (background === "none") {
    context.clearRect(0, 0, width, height);
    return;
  }
  if (background === "dark" || background === "light") {
    context.fillStyle = background === "dark" ? "#1e1e1e" : "#f3f3f3";
    context.fillRect(0, 0, width, height);
    return;
  }
  const cell = 8 * scale;
  for (let y = 0; y < height; y += cell) {
    for (let x = 0; x < width; x += cell) {
      context.fillStyle = ((x + y) / cell) % 2 ? "#8a8a8a" : "#b8b8b8";
      context.fillRect(x, y, cell, cell);
    }
  }
}

module.exports = { SPRITES, LABELS, builtinSprite, paintBackground };
