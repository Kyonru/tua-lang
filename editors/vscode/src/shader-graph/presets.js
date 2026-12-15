"use strict";

// Each template expands to ordinary shader source. Arguments stay editable
// on the call and Open leads to the implementation, even after a reload.
function preset(name, category, description, controls, body, options = {}) {
  const id = name.toLowerCase().replaceAll(" ", "-");
  const symbol = "tua" + name.replaceAll(" ", "");
  const vertex = category === "Vertex";
  const params = vertex ? ["vec4 point"] : ["Image tex", "vec2 uv"];
  const args = vertex ? ["vertex"] : ["image", "coords"];
  const lines = [];
  if (options.time) {
    lines.push("extern number time;", "");
    params.push("float clockTime");
    args.push("time");
  }
  for (const [key, value] of Object.entries(controls)) {
    params.push("float " + key);
    args.push(Number.isInteger(value) ? value.toFixed(1) : String(value));
  }
  const entry = vertex ? "position" : "effect";
  const call = symbol + "(" + args.join(", ") + ")";
  const helper = ["vec4 " + symbol + "(" + params.join(", ") + ")", "{",
    ...body.trim().split("\n").map(line => "    " + line.trimEnd()), "}"].join("\n");
  lines.push(helper, "",
    vertex ? "vec4 position(mat4 transformProjection, vec4 vertex)"
      : "vec4 effect(vec4 tint, Image image, vec2 coords, vec2 screenCoords)", "{",
    "    return " + (vertex ? "transformProjection * " + call : call + " * tint") + ";", "}", "");
  return { id, name, symbol, category, description, controls, bounds: options.bounds, entry, helper, arguments: args.slice(vertex ? 1 : 2).join(" "), source: lines.join("\n") };
}

const spin = `vec2 p = uv - 0.5;
float c = cos(angle);
float s = sin(angle);
vec2 q = mat2(c, s, -s, c) * p;`;
const mask = `vec4 color = Texel(tex, uv);
color.a *= 1.0 - smoothstep(-softness, softness, d);
return color;`;
const water = `vec2 p = uv * frequency;
float phase = clockTime * speed;
vec2 drift = vec2(sin(p.y + phase), cos(p.x * 1.3 - phase)) * strength;`;

const presets = [
  preset("Texture Pass", "Input", "Sample the sprite and retain its drawing tint.", {},
    "return Texel(tex, uv);"),
  preset("Wave", "UV", "Bend horizontal strips with a sine wave. Send time in seconds.", { strength: 0.025, frequency: 28, speed: 2 },
    `uv.x += sin(uv.y * frequency + clockTime * speed) * strength;
return Texel(tex, uv);`, { time: true }),
  preset("Fake 3D Billboard", "Fake 3D", "Tilt a flat sprite around its center with perspective and a soft shadow.",
    { tiltX: 0.28, tiltY: 0.18, perspective: 0.45, scale: 0.92, softness: 0.16 },
    `vec2 p = uv - 0.5;
vec2 tilt = vec2(tiltX, -tiltY);
vec2 q = p / max(0.01, scale + perspective * dot(p, tilt)) + tilt * p.y;
float edge = max(abs(q.x), abs(q.y));
vec4 front = Texel(tex, clamp(q + 0.5, 0.0, 1.0));
front.a *= 1.0 - step(0.5, edge);
float shadow = 1.0 - smoothstep(0.34, 0.34 + softness, length((p - vec2(0.0, 0.35)) * vec2(1.0, 4.0)));
return mix(vec4(0.0, 0.0, 0.0, shadow * 0.4), front, front.a);`),
  preset("Outline", "Effect", "Draw a colored border inside transparent sprite padding. Thickness uses UV units.",
    { thickness: 0.01, red: 1, green: 1, blue: 1 },
    `vec2 dx = vec2(thickness, 0.0);
float a = max(Texel(tex, uv - dx).a, Texel(tex, uv + dx).a);
float b = max(Texel(tex, uv - dx.yx).a, Texel(tex, uv + dx.yx).a);
vec4 base = Texel(tex, uv);
return vec4(mix(vec3(red, green, blue), base.rgb, base.a), max(base.a, max(a, b)));`),
  preset("Dissolve", "Noise", "Cut the sprite away in grainy patches with a warm leading edge.", { progress: 0.4, grain: 100, rim: 0.05 },
    `vec2 cell = floor(uv * grain);
float n = fract(sin(dot(cell, vec2(13.71, 51.29))) * 4123.31);
vec4 base = Texel(tex, uv);
base.rgb = mix(vec3(1.0, 0.48, 0.04), base.rgb, smoothstep(progress, progress + rim, n));
base.a *= step(progress, n);
return base;`),
  preset("Hit Flash", "Effect", "Tint visible pixels without changing the silhouette.", { strength: 0.8, red: 1, green: 1, blue: 1 },
    `vec4 base = Texel(tex, uv);
return vec4(mix(base.rgb, vec3(red, green, blue), strength), base.a);`, { bounds: { strength: { min: 0, max: 1, step: 0.01 } } }),
  preset("Alpha Composite", "Composite", "Place the sprite over a colored background using straight alpha.", { opacity: 0.7, red: 0.12, green: 0.24, blue: 0.5 },
    `vec4 front = Texel(tex, uv);
float back = (1.0 - front.a) * opacity;
float a = front.a + back;
return vec4((front.rgb * front.a + vec3(red, green, blue) * back) / max(a, 0.0001), a);`),
  preset("Lab Complementary", "Color", "Invert opponent colors in OKLab while keeping perceptual lightness.", { strength: 1 },
    `vec4 base = Texel(tex, uv);
vec3 rgb = pow(max(base.rgb, vec3(0.0)), vec3(2.2));
vec3 lms = mat3(0.41222, 0.21190, 0.08830, 0.53633, 0.68070, 0.28172, 0.05145, 0.10740, 0.62998) * rgb;
vec3 root = pow(lms, vec3(1.0 / 3.0));
float light = dot(root, vec3(0.21045, 0.79362, -0.00407));
root = mix(root, 2.0 * vec3(light) - root, strength);
rgb = mat3(4.07674, -1.26844, -0.00420, -3.30771, 2.60976, -0.70342, 0.23097, -0.34132, 1.70762) * (root * root * root);
return vec4(pow(clamp(rgb, 0.0, 1.0), vec3(1.0 / 2.2)), base.a);`),
  preset("Rim Glow", "Effect", "Light the inside edge of a cutout sprite.", { widthUV: 0.02, strength: 0.85 },
    `vec4 base = Texel(tex, uv);
vec2 d = vec2(widthUV, 0.0);
float coverage = Texel(tex, uv + d).a * Texel(tex, uv - d).a * Texel(tex, uv + d.yx).a * Texel(tex, uv - d.yx).a;
return vec4(base.rgb + vec3(0.2, 0.8, 1.0) * (1.0 - coverage) * strength, base.a);`),
  preset("Pixelate", "Pixel Perfect", "Snap samples to the centers of a rectangular grid.", { columns: 48, rows: 48 },
    `vec2 grid = max(vec2(columns, rows), vec2(1.0));
return Texel(tex, (floor(uv * grid) + 0.5) / grid);`),
  preset("Pixel Perfect Circle", "Pixel Perfect", "Clip a stepped circle on a square grid.", { size: 32, radius: 0.42 },
    `vec2 p = (floor(uv * size) + 0.5) / max(size, 1.0) - 0.5;
vec4 base = Texel(tex, uv);
base.a *= step(length(p), radius);
return base;`),
  preset("Chromatic Aberration", "Effect", "Split red and blue along the radial direction.", { strength: 0.04 },
    `vec2 d = (uv - 0.5) * strength;
vec4 base = Texel(tex, uv);
return vec4(Texel(tex, uv + d).r, base.g, Texel(tex, uv - d).b, base.a);`),
  preset("Posterize", "Color", "Reduce the number of levels per color channel.", { levels: 5 },
    `vec4 base = Texel(tex, uv);
float steps = max(1.0, levels - 1.0);
return vec4(floor(base.rgb * steps + 0.5) / steps, base.a);`),
  preset("Halftone Dots", "Halftone", "Map brightness to the area of ink dots.", { density: 48, softness: 0.03 },
    `vec4 base = Texel(tex, uv);
float luma = dot(base.rgb, vec3(0.2126, 0.7152, 0.0722));
float d = length(fract(uv * density) - 0.5) - sqrt(max(0.0, 1.0 - luma)) * 0.62;
return vec4(vec3(smoothstep(-softness, softness, d)), base.a);`),
  preset("Twirl Portal", "UV", "Twist the middle of the sprite with a radial falloff.", { turns: 0.7, radius: 0.5 },
    `float angle = turns * 6.283185 * (1.0 - smoothstep(0.0, radius, length(uv - 0.5)));
${spin}
return Texel(tex, q + 0.5);`),
  preset("Complex Power Warp", "Complex", "Raise centered UV coordinates to a complex-plane power.", { exponent: 2, scale: 1 },
    `vec2 p = 2.0 * uv - 1.0;
float a = atan(p.y, p.x + 0.00001) * exponent;
vec2 q = pow(max(length(p), 0.00001), exponent) * vec2(cos(a), sin(a));
return Texel(tex, q * scale * 0.5 + 0.5);`),
  preset("Rotating Texture", "UV", "Rotate a repeating sample around its midpoint over time.", { speed: 0.6 },
    `float angle = speed * clockTime;
${spin}
return Texel(tex, fract(q + 0.5));`, { time: true }),
  preset("Quaternion UV Rotate", "Quaternion", "Rotate the UV plane about a 3D axis and project back to XY.", { angle: 0.7, axisX: 0.4, axisY: 0.5, axisZ: 1 },
    `vec3 p = vec3(uv - 0.5, 0.0);
vec3 axis = vec3(axisX, axisY, axisZ);
vec3 v = axis * sin(angle * 0.5) / max(length(axis), 0.00001);
vec3 rotated = p + 2.0 * cross(v, cross(v, p) + cos(angle * 0.5) * p);
return Texel(tex, rotated.xy + 0.5);`),
  preset("Symmetry Kaleidoscope", "Symmetry", "Fold angular wedges into repeating mirrored samples.", { wedges: 8, rotation: 0.3 },
    `vec2 p = uv - 0.5;
float arc = 6.283185 / max(wedges, 1.0);
float a = abs(mod(atan(p.y, p.x + 0.00001) + rotation, arc) - arc * 0.5);
return Texel(tex, 0.5 + length(p) * vec2(cos(a), sin(a)));`),
  preset("Random Color Tiles", "Random", "Give each tile a deterministic tint.", { density: 12, seed: 3, strength: 0.7 },
    `vec2 cell = floor(uv * density);
float n = dot(cell, vec2(37.14, 15.72)) + seed;
vec3 paint = fract(sin(n + vec3(0.4, 2.3, 5.7)) * 3217.52);
vec4 base = Texel(tex, uv);
return vec4(mix(base.rgb, paint, strength), base.a);`, { bounds: { strength: { min: 0, max: 1, step: 0.01 } } }),
  preset("Checker Flash", "Pattern", "Pulse alternating squares to white.", { density: 8, speed: 4, strength: 0.8 },
    `vec2 cell = floor(uv * density);
float parity = mod(cell.x + cell.y, 2.0);
float flash = 0.5 + 0.5 * sin(clockTime * speed + parity * 3.14159);
vec4 base = Texel(tex, uv);
return vec4(mix(base.rgb, vec3(1.0), flash * strength), base.a);`, { time: true }),
  preset("Pattern Whirl", "Pattern", "Paint curved stripes around the center.", { arms: 6, twist: 30 },
    `vec2 p = uv - 0.5;
float stripe = sin(atan(p.y, p.x + 0.00001) * arms + length(p) * twist);
return vec4(mix(vec3(0.08, 0.15, 0.45), vec3(1.0, 0.65, 0.2), 0.5 + stripe * 0.5), Texel(tex, uv).a);`),
  preset("Voronoi Energy", "Noise", "Highlight moving cell boundaries with an electric blue glow.", { density: 7, speed: 1, glow: 14 },
    `vec2 p = uv * density;
float nearD = 8.0;
float farD = 8.0;
for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
        vec2 offset = vec2(float(x), float(y));
        vec2 cell = floor(p) + offset;
        vec2 seed = vec2(dot(cell, vec2(12.4, 7.9)), dot(cell, vec2(29.1, 89.2)));
        vec2 point = offset + 0.5 + 0.42 * sin(seed + clockTime * speed);
        float d = length(point - fract(p));
        farD = min(farD, max(nearD, d));
        nearD = min(nearD, d);
    }
}
float intensity = exp(-glow * (farD - nearD));
return vec4(vec3(0.08, 0.65, 1.0) * intensity, Texel(tex, uv).a);`, { time: true }),
  preset("Truchet Tiles", "Pattern", "Join randomly flipped quarter-circle paths across a grid.", { density: 10, thickness: 0.09 },
    `vec2 p = uv * density;
vec2 q = fract(p);
if (fract(sin(dot(floor(p), vec2(41.3, 7.1))) * 1853.7) > 0.5) q.x = 1.0 - q.x;
float d = abs(min(length(q), length(1.0 - q)) - 0.5);
return vec4(vec3(1.0 - smoothstep(thickness, thickness + 0.02, d)), Texel(tex, uv).a);`),
  preset("Tiled Offset", "UV", "Repeat a texture with an adjustable phase on each axis.", { tiles: 3, offsetX: 0.25, offsetY: 0.1 },
    "return Texel(tex, fract(uv * tiles + vec2(offsetX, offsetY)));"),
  preset("Texture Strength", "Color", "Fade the texture toward white while preserving alpha.", { strength: 0.65 },
    `vec4 base = Texel(tex, uv);
return vec4(mix(vec3(1.0), base.rgb, strength), base.a);`, { bounds: { strength: { min: 0, max: 1, step: 0.01 } } }),
  preset("Opacity Fade", "Composite", "Fade all visible pixels together.", { opacity: 0.5 },
    `vec4 base = Texel(tex, uv);
base.a *= opacity;
return base;`, { bounds: { opacity: { min: 0, max: 1, step: 0.01 } } }),
  preset("Vertex Wave", "Vertex", "Move vertices vertically. Use a subdivided mesh for a smooth wave.", { amplitude: 6, frequency: 0.05, speed: 2 },
    `point.y += amplitude * sin(point.x * frequency + clockTime * speed);
return point;`, { time: true }),
  preset("Water Shimmer", "Effect", "Ripple both sample axes with crossing waves.", { strength: 0.012, frequency: 32, speed: 2 },
    `${water}
return Texel(tex, uv + drift);`, { time: true }),
  preset("SDF Circle Mask", "SDF", "Apply a soft circular alpha mask.", { radius: 0.4, softness: 0.01 },
    `float d = length(uv - 0.5) - radius;
${mask}`),
  preset("SDF Rounded Rectangle", "SDF", "Cut a rectangle with rounded corners and a soft edge.", { halfX: 0.45, halfY: 0.35, radius: 0.08, softness: 0.01 },
    `vec2 q = abs(uv - 0.5) - vec2(halfX, halfY) + radius;
float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
${mask}`),
  preset("SDF Ring Glow", "SDF", "Add a luminous ring with adjustable falloff.", { radius: 0.32, thickness: 0.015, falloff: 36 },
    `float d = abs(length(uv - 0.5) - radius) - thickness;
float glow = exp(-max(d, 0.0) * falloff);
vec4 base = Texel(tex, uv);
return vec4(base.rgb + glow * vec3(0.3, 0.7, 1.0), max(base.a, glow));`),
  preset("SDF Hex Badge", "SDF", "Clip the image to a flat-topped hexagon.", { radius: 0.38, softness: 0.01 },
    `vec2 p = abs(uv - 0.5);
float d = max(dot(p, vec2(0.8660254, 0.5)), p.y) - radius;
${mask}`),
  preset("SDF Crescent", "SDF", "Subtract an offset circle from a larger disc.", { radius: 0.4, cutout: 0.35, offsetX: 0.18, softness: 0.01 },
    `vec2 p = uv - 0.5;
float d = max(length(p) - radius, cutout - length(p - vec2(offsetX, 0.0)));
${mask}`),
  preset("Masked Water Shimmer", "Effect", "Keep the top of the sprite still and ripple below a waterline.", { strength: 0.014, frequency: 32, speed: 2, waterline: 0.5 },
    `${water}
float wet = smoothstep(waterline - 0.03, waterline + 0.03, uv.y);
return Texel(tex, uv + drift * wet);`, { time: true }),
  preset("Texture Noise Water", "Noise", "Use a second scrolling sample of the same image as a distortion map.", { strength: 0.06, scale: 1.7, speed: 0.08 },
    `vec2 q = fract(uv * scale + clockTime * speed * vec2(0.6, 1.0));
vec2 noiseUV = Texel(tex, q).rg - 0.5;
return Texel(tex, uv + noiseUV * strength);`, { time: true }),
];

module.exports = { presets };
