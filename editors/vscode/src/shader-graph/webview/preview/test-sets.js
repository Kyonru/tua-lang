"use strict";

// Manual test sets for runtime inputs. Values come from the active set, then
// from a literal shader:send in game code, then from zero, as an unsent LÖVE
// uniform reads. Nothing here writes GLSL or talks to a running game.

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

// The value and origin of every editable input.
function resolveInputs(inputs, set, sends) {
  const result = [];
  for (const input of inputs || []) {
    if (!(input.type in WIDTHS)) continue;
    const own = set?.values?.[input.name];
    const sites = (sends || []).filter(send => send.name === input.name);
    const literal = sites.find(send => send.value != null && fits(input.type, send.value, send.color));
    let value;
    let origin;
    if (own !== undefined && fits(input.type, own)) {
      value = own;
      origin = { kind: "set", text: "Test set" };
    } else if (literal) {
      value = Array.isArray(literal.value) ? literal.value.slice(0, WIDTHS[input.type]) : literal.value;
      origin = { kind: "code", text: "From " + literal.site, site: literal.site };
    } else if (sites.length) {
      value = zero(input.type);
      origin = { kind: "dynamic", text: "Set in code at " + sites[0].site + " · not a literal", site: sites[0].site };
    } else {
      value = zero(input.type);
      origin = { kind: "default", text: "Not sent · LÖVE reads 0" };
    }
    // A swatch helps for vec3/vec4 colors: sent with sendColor, or named so.
    const color = (input.type === "vec3" || input.type === "vec4")
      && (sites.some(send => send.color) || /colou?r|tint|albedo|diffuse|emissive|fill|stroke/i.test(input.name));
    result.push({ ...input, value, origin, color });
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

// shader:send calls that reproduce the current values in game code. Image
// inputs with a chosen project image load it with love.graphics.newImage.
function luaCalls(resolved, variable = "shader", images = []) {
  const send = (name, value) => variable + ":send(" + JSON.stringify(name) + ", " + value + ")";
  return [
    ...resolved.map(input => send(input.name, luaValue(input.value))),
    ...images.filter(input => input.path).map(input => send(input.name, "love.graphics.newImage(" + JSON.stringify(input.path) + ")")),
  ].join("\n");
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

module.exports = { WIDTHS, fits, zero, resolveInputs, luaCalls, luaValue, uniqueName, toHex, fromHex };
