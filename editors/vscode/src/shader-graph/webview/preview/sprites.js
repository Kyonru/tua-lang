"use strict";

// Built-in preview sprites: white shapes on transparent pixels, drawn the way
// a LÖVE game would load a sprite image. Custom assets are workspace images.

const SPRITES = ["square", "circle", "star", "rounded"];
const LABELS = { square: "Square", circle: "Circle", star: "Star", rounded: "Rounded square", custom: "Custom asset" };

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

const cache = new Map();

// A square canvas per kind and size, reused across previews.
function builtinSprite(document, kind = "square", size = 128) {
  const key = kind + ":" + size;
  if (cache.has(key)) return cache.get(key);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const context = canvas.getContext("2d");
  context.fillStyle = "#ffffff";
  path(context, SPRITES.includes(kind) ? kind : "square", size);
  context.fill();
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
