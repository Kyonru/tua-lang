"use strict";

// LÖVE 11.5 draw state for previews, as plain data so it can be tested
// without a GPU. Each table cites the LÖVE function it mirrors.

// Graphics::setBlendMode. LÖVE switches the RGB source factor to SRC_ALPHA in
// the default "alphamultiply" mode whenever it would otherwise be ONE.
const BLENDS = {
  alpha: { equation: "FUNC_ADD", srcRGB: "ONE", dstRGB: "ONE_MINUS_SRC_ALPHA", srcA: "ONE", dstA: "ONE_MINUS_SRC_ALPHA" },
  add: { equation: "FUNC_ADD", srcRGB: "ONE", dstRGB: "ONE", srcA: "ZERO", dstA: "ONE" },
  subtract: { equation: "FUNC_REVERSE_SUBTRACT", srcRGB: "ONE", dstRGB: "ONE", srcA: "ZERO", dstA: "ONE" },
  multiply: { equation: "FUNC_ADD", srcRGB: "DST_COLOR", dstRGB: "ZERO", srcA: "DST_COLOR", dstA: "ZERO", premultiplied: true },
  lighten: { equation: "MAX", srcRGB: "ONE", dstRGB: "ZERO", srcA: "ONE", dstA: "ZERO", premultiplied: true },
  darken: { equation: "MIN", srcRGB: "ONE", dstRGB: "ZERO", srcA: "ONE", dstA: "ZERO", premultiplied: true },
  screen: { equation: "FUNC_ADD", srcRGB: "ONE", dstRGB: "ONE_MINUS_SRC_COLOR", srcA: "ONE", dstA: "ONE_MINUS_SRC_COLOR" },
  replace: { equation: "FUNC_ADD", srcRGB: "ONE", dstRGB: "ZERO", srcA: "ONE", dstA: "ZERO" },
};

function blendState(mode = "alpha", alphaMode = "alphamultiply") {
  const blend = BLENDS[mode];
  if (!blend) throw new Error("Unknown LÖVE blend mode: " + mode);
  if (blend.premultiplied && alphaMode !== "premultiplied") {
    throw new Error("The '" + mode + "' blend mode must be used with premultiplied alpha.");
  }
  const state = { ...blend };
  delete state.premultiplied;
  if (state.srcRGB === "ONE" && alphaMode === "alphamultiply") state.srcRGB = "SRC_ALPHA";
  return state;
}

// Shader::updateScreenParams: pixcoord.y = gl_FragCoord.y * z + w. Drawing to
// the screen flips y so love_PixelCoord starts at the top-left corner.
function screenSize(width, height, target = "screen") {
  return target === "canvas" ? [width, height, 1, 0] : [width, height, -1, height];
}

// LÖVE's 2D projection: ortho(0, w, h, 0) for the screen, so (0, 0) is the
// top-left corner. A Canvas uses ortho(0, w, 0, h): the image is stored
// bottom-up and love_ScreenSize flips love_PixelCoord back, so both targets
// see (0, 0) at the top-left. Column-major, ready for uniformMatrix4fv.
function orthographic(width, height, target = "screen", near = -10, far = 10) {
  const flip = target === "canvas" ? -1 : 1;
  return [
    2 / width, 0, 0, 0,
    0, -2 / height * flip, 0, 0,
    0, 0, -2 / (far - near), 0,
    -1, flip, -(far + near) / (far - near) || 0, 1,
  ];
}

function multiply(a, b) {
  const out = new Array(16).fill(0);
  for (let column = 0; column < 4; column++) {
    for (let row = 0; row < 4; row++) {
      for (let k = 0; k < 4; k++) out[column * 4 + row] += a[k * 4 + row] * b[column * 4 + k];
    }
  }
  return out;
}

const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];

// love.graphics.draw(image, x, y, 0, sx, sy) of a full image or one quad.
// LÖVE's Quad orders them down the left side, then down the right, which
// gl_VertexID shows. Each vertex: VertexPosition (xyzw), VertexTexCoord (stpq), VertexColor (rgba).
function sprite(width, height, region = [0, 0, 1, 1]) {
  const [u, v, uw, vh] = region;
  const vertex = (x, y, s, t) => [x, y, 0, 1, s, t, 0, 0, 1, 1, 1, 1];
  return new Float32Array([
    ...vertex(0, 0, u, v),
    ...vertex(0, height, u, v + vh),
    ...vertex(width, 0, u + uw, v),
    ...vertex(width, height, u + uw, v + vh),
  ]);
}

// The same rectangle as a love.graphics.newMesh of n x n cells, column by
// column.
// One cell has the sprite's vertices. Triangles split each cell along the
// sprite's diagonal. At most eight cells a side get lines, to stay readable.
function grid(width, height, region = [0, 0, 1, 1], n = 1) {
  const [u, v, uw, vh] = region;
  const vertices = [], triangles = [], lines = [];
  const at = (x, y) => x * (n + 1) + y;
  const step = Math.max(1, Math.ceil(n / 8));
  const ruled = i => i % step === 0 || i === n;
  for (let x = 0; x <= n; x++) {
    for (let y = 0; y <= n; y++) {
      const s = x / n, t = y / n;
      vertices.push(width * s, height * t, 0, 1, u + uw * s, v + vh * t, 0, 0, 1, 1, 1, 1);
      if (x < n && ruled(y)) lines.push(at(x, y), at(x + 1, y));
      if (y < n && ruled(x)) lines.push(at(x, y), at(x, y + 1));
      if (x < n && y < n) triangles.push(at(x, y), at(x, y + 1), at(x + 1, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1));
    }
  }
  return { vertices: new Float32Array(vertices), triangles: new Uint16Array(triangles), lines: new Uint16Array(lines) };
}

// love.graphics.draw(mesh, x, y): LÖVE sends this transform to the shader and
// position() sees the mesh's own coordinates.
const translation = (x, y) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, 0, 1];

// The size and texture region of love.graphics.draw(image, quad, 0, 0, 0, sx, sy).
// `quad` is newQuad's x, y, width and height in image pixels. `size` is "fill"
// (stretch over `fill` pixels), "native" (scale 1) or the longest side.
const MAX_SIZE = 2048;
function placement([imageWidth, imageHeight], quad, size = "fill", fill = 128) {
  const [x, y, w, h] = quad || [0, 0, imageWidth, imageHeight];
  const region = [x / imageWidth, y / imageHeight, w / imageWidth, h / imageHeight];
  if (size === "fill") return { width: fill, height: fill, region };
  const longest = Math.max(w, h);
  const scale = Math.min(size === "native" ? longest : Number(size), MAX_SIZE) / longest;
  return { width: Math.max(1, Math.round(w * scale)), height: Math.max(1, Math.round(h * scale)), region };
}

// newQuad arguments from text fields. Empty fields mean the rest of the image;
// a quad may reach past its edges, where the wrap mode decides.
function quadFrom(fields, [imageWidth, imageHeight]) {
  if (fields.every(text => !text.trim())) return undefined;
  const [x, y, w, h] = fields.map(text => text.trim() && Number.isFinite(Number(text)) ? Number(text) : undefined);
  const left = x ?? 0, top = y ?? 0;
  return [left, top, w > 0 ? w : Math.max(1, imageWidth - left), h > 0 ? h : Math.max(1, imageHeight - top)];
}

const powerOfTwo = n => n > 0 && (n & (n - 1)) === 0;

// love.graphics.setColor clamps each component before it becomes ConstantColor.
function constantColor(color = [1, 1, 1, 1]) {
  return [0, 1, 2, 3].map(i => Math.min(1, Math.max(0, Number(color[i] ?? 1))));
}

const CHANNELS = { all: 0, r: 1, g: 2, b: 3, a: 4 };

// Normalize a test-set value for uniform*fv. Unknown shapes fall back to zero,
// as an unsent LÖVE uniform does.
function uniformValue(type, value) {
  const width = { float: 1, int: 1, bool: 1, vec2: 2, vec3: 3, vec4: 4 }[type];
  if (!width) return undefined;
  const list = Array.isArray(value) ? value : [value];
  return Array.from({ length: width }, (_, i) => {
    const item = list[i];
    if (typeof item === "boolean") return item ? 1 : 0;
    const number = Number(item);
    return Number.isFinite(number) ? number : 0;
  });
}

module.exports = { BLENDS, blendState, screenSize, orthographic, multiply, IDENTITY, sprite, grid, translation, placement, quadFrom, powerOfTwo, constantColor, CHANNELS, uniformValue };
