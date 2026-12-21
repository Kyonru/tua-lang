"use strict";

// Search by LÖVE terminology even when the GLSL parameter is renamed.
const aliases = {
  mix: "linear interpolation interpolate between blend factor",
  lerpVec3: "linear interpolation interpolate mix blend",
  lerpVec4: "linear interpolation interpolate mix blend",
  sin: "sine wave oscillate radians",
  cos: "cosine wave oscillate radians",
  tan: "tangent radians",
  radians: "degrees to radians angle conversion",
  degrees: "radians to degrees angle conversion",
  oneMinus: "invert complement",
  fract: "fractional part wrap repeat",
  clamp: "limit constrain range",
  saturate: "clamp zero one",
  smoothstep: "smooth threshold feather transition",
  sampleTexture: "Texel read image pixel",
  splitVec2: "separate break components xy",
  combine2: "join compose vector xy",
  sDFBoolean: "signed distance union intersection subtract difference cutout",
  sDFSoftBoolean: "signed distance smooth union intersection subtract difference blend",
  sDFLine: "signed distance vertical band",
  sDFCircle: "signed distance disk",
  sDFRect: "signed distance box rounded corners",
  sDFPolygon: "signed distance regular sides",
  sDFSample: "signed distance coverage fill threshold",
  sDFSampleStrip: "signed distance stroke outline band",
  pixelPoint: "single dot",
  pixelPointGrid: "dotted lattice spacing",
  pixelRay: "infinite line direction",
  pixelRays: "parallel stripe spacing",
  pixelLine: "segment endpoints",
  pixelLines: "parallel segments",
  pixelCircle: "ring outline",
  pixelPolygon: "outline sides rotation",
  halftoneMono: "print screen dots monochrome circle smooth square",
  halftoneColor: "print screen RGB dots circle smooth square",
  patternZigZag: "triangle stripe chevron",
  patternSineWaves: "sin stripe undulate",
  patternRoundWaves: "arc stripe scallop",
  patternDots: "polka stagger grid",
  patternSpiral: "coil radial bands",
  patternWhirl: "pinwheel twist radial",
  simpleNoise: "hash grain",
  gradientNoise: "smooth value lattice",
  fBMNoise: "fractal brownian motion octaves",
  truchetTiles: "square triangle hexagon arc scroll",
  ripple: "sine distortion",
  voronoiCells: "cellular distance",
  checkerboard: "checker grid",
  randomIntegerRange: "seed discrete min max",
  randomCircle: "disk perimeter seed",
  randomSphere: "ball surface seed",
  randomRotation: "unit quaternion seed",
  randomColor: "RGB HSV hue saturation value seed",
  reflectionSymmetry: "mirror glide fold",
  rotationSymmetry: "radial kaleidoscope sectors",
  tilingSymmetry: "square hexagon triangle herringbone grid cells",
  quaternionFromEuler: "orientation degrees pitch yaw roll",
  quaternionFromAngleAxis: "rotation degrees",
  quaternionFromToRotation: "align directions",
  quaternionMultiply: "compose rotations",
  quaternionSlerp: "spherical interpolation shortest path",
  complexConjugate: "imaginary negate",
  complexReciprocal: "inverse",
  complexExp: "exponential",
  complexLog: "logarithm phase",
  complexPower: "exponent polar warp",
  spriteTextureSample: "clamp alpha image",
  billboardUV: "tilt perspective pivot mask depth",
  parallaxUV: "height view offset",
  fakeDepthShade: "lighting normal derivatives rim",
  atlasSliceUV: "spritesheet grid frame",
  "sample:bloom": "glow neon shine light blur",
  "sample:card-foil": "holographic holo shine gold rainbow trading card sheen",
  "sample:film-grain": "noise grain film cinematic static",
  "sample:tilt-shift": "miniature depth of field focus blur",
  "sample:sharpen": "unsharp crisp edges detail",
  "sample:color-blind-view": "colorblind color blindness deuteranopia protanopia tritanopia accessibility daltonism",
  spriteUV: "sprite sheet atlas quad local frame animation",
  sheetUV: "sprite sheet atlas quad frame animation",
  curvedUV: "crt barrel bulge screen curve television",
  scanlines: "crt television retro lines screen",
  normalLight: "normal map lighting bump light diffuse specular",
  distortionUV: "distortion map displacement shockwave heat haze offset",
  stackedSpriteSample: "sprite sheet atlas layers",
  opacity2D: "fade alpha",
  fresnel2D: "edge radial mask",
  outline2D: "border stroke thickness",
  waterNoiseUV: "texture noise scroll",
  waterDisplaceV2: "texture noise distortion",
  waveDistort: "animated ripple",
  hitFlash: "damage blink",
  chromaticAberration: "RGB split fringe",
  tilingOffset: "repeat pan scroll",
  rotateUV: "rotation radians pivot",
  twirlUV: "swirl vortex",
  polarCoordinates: "radius angle",
  zoomUV: "scale magnify",
  flipUV: "mirror horizontal vertical",
  compositeAlpha: "Porter Duff over in out atop xor alpha",
  effectMix: "opacity mask",
  alphaMask: "threshold transparency",
  lumaMask: "luminance brightness",
  colorKeyMask: "chroma key tolerance",
  paletteSwap: "replace remap recolor",
  maskCombine: "multiply add min max subtract",
  blendModes: "normal multiply screen overlay add difference",
  colorRamp: "gradient midpoint",
  labColorConvert: "linear RGB CIELAB LCH perceptual D65",
  labComplementary: "opposite perceptual",
  labSplitScheme: "triad degrees harmony LCH",
  labDualScheme: "tetrad degrees harmony LCH",
  desaturate: "gray grey grayscale luminance",
  hueShift: "rotate turns tint",
  gammaCorrect: "power exponent",
  sprite: "MainTex texture image",
  textureCoords: "UV texture_coords VaryingTexCoord",
  screenCoords: "love_PixelCoord screen_coords pixel coordinates",
  vertexColor: "VaryingColor tint color",
  vertexPosition: "VertexPosition",
  transformMatrix: "transform_projection",
  screenSize: "resolution width height dimensions viewport",
};

// Compatibility and visibility are decided by the caller before matching.
// Keep each candidate's own port label separate from its siblings' labels.
function matchOperation(query, op, title, extra = []) {
  if (!query) return 0;
  const name = title.toLowerCase();
  if (name === query || op?.id.toLowerCase() === query) return 0;
  if (name.startsWith(query)) return 1;
  if (name.includes(query)) return 2;
  const terms = [name, ...extra];
  if (op) {
    terms.push(op.id, op.title, aliases[op.id], op.love?.symbol, op.love?.alias);
    if (op.category === "LÖVE Inputs") terms.push("love", op.stage, "automatic");
  }
  const text = terms.join(" ").toLowerCase();
  if (query.split(/\s+/).every(word => text.includes(word))) return 2;
}

// Render text nodes only. A synonym highlights the whole operation name.
function highlight(element, title, query, synonym = true) {
  element.textContent = title;
  if (!query) return;
  const text = title.toLowerCase();
  const hits = new Set();
  for (const word of query.split(/\s+/).filter(Boolean)) {
    const start = text.indexOf(word);
    if (start >= 0) for (let i = start; i < start + word.length; i++) hits.add(i);
  }
  if (!hits.size && !synonym) return;
  element.replaceChildren();
  for (let i = 0; i < title.length;) {
    const start = i++;
    while (i < title.length && hits.has(start) === hits.has(i)) i++;
    const part = title.slice(start, i);
    if (hits.size && !hits.has(start)) element.append(part);
    else {
      const mark = document.createElement("mark");
      mark.textContent = part;
      element.append(mark);
    }
  }
}

function completion(input, title) {
  const term = input.value.trim().toLowerCase();
  const suggestion = term && title && term !== title.toLowerCase() ? title : "";
  input.dataset.completion = suggestion;
  const hint = suggestion ? "Tab to complete · " + suggestion : "";
  input.setAttribute("aria-description", hint);
  return hint;
}

function complete(event, input) {
  if (event.key !== "Tab" || event.shiftKey || event.metaKey || event.ctrlKey || event.altKey
      || event.isComposing || !input.dataset.completion) return false;
  event.preventDefault();
  input.value = input.dataset.completion;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  return true;
}

module.exports = { matchOperation, highlight, completion, complete };
