"use strict";

// Manual test sets for runtime inputs. Values come from the active set, then
// from a literal shader:send in game code, then from the shader's default,
// then from a sample. LÖVE reads zero until the game sends a value, and with
// zeros most shaders draw a single color. Nothing here writes GLSL or talks to
// a running game.

const { cleanMotion, motionValue, motionLua, MOTIONS } = require("../../motions");

const WIDTHS = { float: 1, int: 1, bool: 1, vec2: 2, vec3: 3, vec4: 4 };

// Whether a value has the shape LÖVE accepts for this uniform type.
function fits(type, value, color = false) {
  if (type === "bool") return typeof value === "boolean";
  if (type === "float" || type === "int") return typeof value === "number";
  const width = WIDTHS[type];
  // sendColor accepts three or four components for vec3.
  return Array.isArray(value) && (value.length === width || (color && type === "vec3" && value.length === 4));
}

function zero(type) {
  if (type === "bool") return false;
  const width = WIDTHS[type] || 1;
  return width === 1 ? 0 : Array(width).fill(0);
}

const COLOR = /colou?r|tint|albedo|diffuse|emissive|fill|stroke/i;
const SIZE = /size|resolution|dimensions?|_res$/i;
const SCREEN = /screen|canvas|window|viewport|output|display|resolution/i;
const SIDE = /^(?:u_|i)?(?:screen|canvas|window)?_?(width|height)$/i;

// An input that holds the size of what the shader draws to. "x" and "y" name
// one side; previews fill it in for each size they draw.
function screenSide(input) {
  if (input.type === "vec2" && SCREEN.test(input.name) && (SIZE.test(input.name) || /^(screen|canvas|viewport)$/i.test(input.name))) return "xy";
  const side = input.type === "float" && SIDE.exec(input.name);
  return side ? (side[1].toLowerCase() === "width" ? "x" : "y") : undefined;
}

// An input that holds the part of the image being drawn, for Sprite UV and
// Sheet UV: x, y, width and height from 0 to 1.
const quadInput = input => input.type === "vec4" && /quad/i.test(input.name);

// The input a game sends before each of two draws, such as Bloom's.
const passInput = input => input.type === "vec2" && input.name === "passDirection";

// A value that usually shows what an input does.
function sample(input, color, sizes) {
  const screen = screenSide(input);
  if (screen) return screen === "xy" ? [...sizes.screen] : sizes.screen[screen === "x" ? 0 : 1];
  if (quadInput(input)) return sizes.quad.map(side => Math.round(side * 1e6) / 1e6);
  if (passInput(input)) return [1, 0];
  switch (input.type) {
    case "bool": return true;
    case "int": return 3;
    case "float": return /time/i.test(input.name) ? 1 : 0.6;
    case "vec2": return SIZE.test(input.name) ? [...sizes.sprite] : [0.4, 0.6];
    case "vec3": return color ? [1, 0.55, 0.15] : [0.9, 0.5, 0.2];
    default: return color ? [1, 0.55, 0.15, 1] : [0.9, 0.5, 0.2, 1];
  }
}

// The value and origin of every editable input. `sizes` are the sprite's and
// the preview's width and height in pixels, and the sprite's quad from 0 to 1.
function resolveInputs(inputs, set, sends, sizes = { sprite: [128, 128], screen: [256, 256], quad: [0, 0, 1, 1] }) {
  const result = [];
  for (const input of inputs || []) {
    if (!(input.type in WIDTHS)) continue;
    const own = set?.values?.[input.name];
    const sites = (sends || []).filter(send => send.name === input.name);
    const literal = sites.find(send => send.value != null && fits(input.type, send.value, send.color));
    // A name or sendColor tells a color from a position, for its sample value.
    const color = (input.type === "vec3" || input.type === "vec4") && (sites.some(send => send.color) || COLOR.test(input.name));
    const initial = input.default && (input.type === "bool" ? !!input.default[0] : input.default.length > 1 ? [...input.default] : input.default[0]);
    let value;
    let origin;
    let screen;
    const motion = input.type === "float" || input.type === "int" ? cleanMotion(own) : undefined;
    if (motion) {
      value = motionValue(motion, 0, input.type);
      origin = { kind: "set", text: MOTIONS[motion.motion] };
    } else if (own !== undefined && fits(input.type, own)) {
      value = own;
      origin = { kind: "set", text: "Test set" };
    } else if (literal) {
      value = Array.isArray(literal.value) ? literal.value.slice(0, WIDTHS[input.type]) : literal.value;
      origin = { kind: "code", text: "From " + literal.site, site: literal.site };
    } else if (sites.length) {
      value = sample(input, color, sizes);
      screen = screenSide(input);
      origin = { kind: "dynamic", text: "Sample · set in code at " + sites[0].site + ", not a literal", site: sites[0].site };
    } else if (initial !== undefined && fits(input.type, initial)) {
      value = initial;
      origin = { kind: "default", text: "Default in the shader" };
    } else {
      value = sample(input, color, sizes);
      screen = screenSide(input);
      origin = { kind: "sample", text: "Sample · LÖVE reads 0 until sent" };
    }
    result.push({ ...input, value, origin, color, motion, swatch: (input.type === "vec3" || input.type === "vec4") && !quadInput(input), screen });
  }
  return result;
}

function number(value) {
  const rounded = Math.round(value * 1e6) / 1e6;
  return Object.is(rounded, -0) ? "0" : String(rounded);
}

function luaValue(value) {
  if (typeof value === "boolean") return String(value);
  if (Array.isArray(value)) return "{ " + value.map(number).join(", ") + " }";
  return number(value);
}

// Draws a game through a shader that needs two draws and adds the result.
// The guide shows the same code.
const passLua = variable => `local width, height = love.graphics.getDimensions()
local scene = love.graphics.newCanvas(width, height)
local across = love.graphics.newCanvas(width / 2, height / 2)
local down = love.graphics.newCanvas(width / 2, height / 2)

local function drawBloom()
  love.graphics.push("all")
  love.graphics.reset()
  love.graphics.setCanvas(scene)
  love.graphics.clear(0, 0, 0, 1)
  drawGame()

  love.graphics.reset()
  love.graphics.setShader(${variable})
  ${variable}:send("passDirection", { 1, 0 })
  love.graphics.setCanvas(across)
  love.graphics.draw(scene, 0, 0, 0, 0.5)
  ${variable}:send("passDirection", { 0, 1 })
  love.graphics.setCanvas(down)
  love.graphics.draw(across)
  love.graphics.pop()

  love.graphics.draw(scene)
  love.graphics.setBlendMode("add")
  love.graphics.draw(down, 0, 0, 0, 2)
  love.graphics.setBlendMode("alpha")
end`;

// shader:send calls that reproduce the current values in game code. Image
// inputs with a chosen project image load it with love.graphics.newImage. A shader
// that draws twice also gets its Canvas code.
function luaCalls(resolved, variable = "shader", images = []) {
  const send = (name, value) => variable + ":send(" + JSON.stringify(name) + ", " + value + ")";
  const calls = [
    ...resolved.filter(input => !passInput(input)).map(input => send(input.name, input.motion ? motionLua(input.motion, input.type, number) : luaValue(input.value))),
    ...images.filter(input => input.path).map(input => send(input.name, "love.graphics.newImage(" + JSON.stringify(input.path) + ")")),
  ].join("\n");
  return [calls, resolved.some(passInput) && passLua(variable)].filter(Boolean).join("\n\n");
}

// "Set 2", "Set 3", … or "Warm copy", "Warm copy 2", …
function uniqueName(sets, base) {
  const taken = new Set(sets.map(set => set.name));
  if (!taken.has(base)) return base;
  for (let i = 2; ; i++) if (!taken.has(base + " " + i)) return base + " " + i;
}

// #rrggbb for <input type=color>, clamping each channel to 0…1.
function toHex(rgb) {
  return "#" + rgb.slice(0, 3).map(c => Math.round(Math.min(1, Math.max(0, Number(c) || 0)) * 255).toString(16).padStart(2, "0")).join("");
}

function fromHex(hex) {
  return hex.slice(1).match(/../g).map(part => Math.round(parseInt(part, 16) / 255 * 1000) / 1000);
}

module.exports = { WIDTHS, fits, zero, quadInput, passInput, resolveInputs, luaCalls, passLua, luaValue, uniqueName, toHex, fromHex };
