"use strict";

// Stand-in images for an Image input the game has not sent. LÖVE binds white,
// which makes a normal map, distortion map or palette look broken. The name of
// the input picks the sample; other names stay white.

const SIZE = 128;

const clamp = value => Math.min(1, Math.max(0, value));

// A round bump on a flat surface. Green points up.
function normalMap(x, y) {
  const [a, b] = [(x - 0.5) / 0.4, (y - 0.5) / 0.4];
  const flat = 1 - a * a - b * b;
  return flat > 0 ? [0.5 + a / 2, 0.5 - b / 2, 0.5 + Math.sqrt(flat) / 2] : [0.5, 0.5, 1];
}

// A ring that pushes pixels outward, like a shockwave.
function distortMap(x, y) {
  const [a, b] = [x - 0.5, y - 0.5];
  const radius = Math.hypot(a, b) || 1;
  const push = Math.exp(-(((radius - 0.3) / 0.08) ** 2)) / 2;
  return [0.5 + a / radius * push, 0.5 + b / radius * push, 0.5];
}

const STOPS = [[0.1, 0.05, 0.2], [0.45, 0.1, 0.4], [0.9, 0.3, 0.3], [1, 0.7, 0.3], [1, 0.97, 0.8]];

// Dark to light, from left to right.
function palette(x) {
  const at = x * (STOPS.length - 1);
  const index = Math.min(STOPS.length - 2, Math.floor(at));
  return STOPS[index].map((value, i) => value + (STOPS[index + 1][i] - value) * (at - index));
}

// Smooth noise that repeats, with a different pattern in each channel.
function noise(x, y) {
  const value = (cells, seed) => {
    const [a, b] = [x * cells, y * cells];
    const [i, j] = [Math.floor(a), Math.floor(b)];
    const corner = (di, dj) => {
      const n = Math.sin((i + di) % cells * 127.1 + (j + dj) % cells * 311.7 + seed * 74.7) * 43758.5453;
      return n - Math.floor(n);
    };
    const [u, v] = [a - i, b - j].map(t => t * t * (3 - 2 * t));
    const row = dj => corner(0, dj) * (1 - u) + corner(1, dj) * u;
    return row(0) * (1 - v) + row(1) * v;
  };
  return [1, 2, 3].map(seed => value(4, seed) * 0.55 + value(8, seed + 3) * 0.3 + value(16, seed + 6) * 0.15);
}

const SAMPLES = [
  { name: "normal map", matches: /normal/i, color: normalMap },
  { name: "distortion map", matches: /distort|displace|refract|glitch/i, color: distortMap },
  { name: "palette", matches: /palette|gradient|ramp|lut(?![a-z])/i, color: palette },
  { name: "noise", matches: /noise|perlin|simplex|cloud/i, color: noise },
];

function sampleFor(input) {
  return SAMPLES.find(sample => sample.matches.test(input));
}

// RGBA bytes, top row first.
function samplePixels(sample) {
  const bytes = new Uint8ClampedArray(SIZE * SIZE * 4);
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const color = sample.color((x + 0.5) / SIZE, (y + 0.5) / SIZE);
      bytes.set([...color.map(value => Math.round(clamp(value) * 255)), 255], (y * SIZE + x) * 4);
    }
  }
  return bytes;
}

const cache = new Map();

// A canvas for the input's sample, reused across previews, or nothing.
function sampleImage(document, input) {
  const sample = sampleFor(input);
  if (!sample) return undefined;
  if (!cache.has(sample)) {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = SIZE;
    canvas.getContext("2d").putImageData(new ImageData(samplePixels(sample), SIZE, SIZE), 0, 0);
    cache.set(sample, canvas);
  }
  return cache.get(sample);
}

module.exports = { SIZE, sampleFor, samplePixels, sampleImage };
