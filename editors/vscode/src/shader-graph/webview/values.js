"use strict";

const { templates } = require("../presets");
const { floatValue } = require("../drafts");

const families = [
  ["Float", "float", "gain"], ["Vector 2", "vec2", "offset"], ["Vector 3", "vec3", "direction"],
  ["Vector 4", "vec4", "weights"], ["Color", "vec4", "tintColor"], ["Boolean", "bool", "enabled"],
  ["Mask · 0 or 1", "float", "mask"], ["Time", "float", "time"], ["Resolution", "vec2", "resolution"], ["Sprite quad", "vec4", "spriteQuad"],
  ["Image", "Image", "detailMap"], ["Noise", "Image", "noiseMap"],
];

function declarationName(parts, value) {
  if (parts?.length === 3 && parts[1].kind === "identifier" && parts[2] === value) return parts[1].label;
}

function derive({ nodes, values, sourceText }) {
  const args = new Map();
  for (const node of nodes) {
    if (nodes[node.parent]?.kind !== "argument_list" || node.kind === "comment") continue;
    const index = args.get(node.parent) || 0;
    args.set(node.parent, index + 1);
    const call = nodes[nodes[node.parent].parent];
    const fn = nodes[call?.callee];
    const port = fn?.function?.ports?.[index];
    if (port?.role === "control" && (node.numeric || node.kind === "bool_literal")) {
      node.recipe = { label: fn.function.name + " · " + port.name, reset: port.default };
      continue;
    }
    const recipe = templates.get(fn?.function?.name);
    const key = fn?.function?.inputs[index];
    if (!recipe || sourceText.slice(fn.start, fn.end).replaceAll("\r\n", "\n") !== recipe.helper) continue;
    fn.presetDefinition = true;
    call.preset ??= { recipe, args: [] };
    call.preset.args.push(node);
    if (!recipe.controls.has(key)) continue;
    const bounded = key === "opacity" || key === "strength" && ["Hit Flash", "Lab Complementary"].includes(recipe.name);
    node.recipe = { label: recipe.name + " · " + key, reset: recipe.controls.get(key),
      ...(bounded ? { min: 0, max: 1, step: 0.01 } : {}) };
  }
  for (const value of values) {
    const node = nodes[value.node];
    node.control = { ...value, tokens: value.parts.map(i => nodes[i].label), ids: value.parts.map(i => nodes[i].id) };
  }
}

// A whole number stays one, so a loop bound or an array length keeps its type.
function checkedInt(text) {
  const token = text.trim();
  if (!/^-?(0|[1-9]\d{0,9})$/.test(token) || Number(token) !== (Number(token) | 0)) throw Error("Enter a whole number such as 8.");
  return token;
}

function checked(text, recipe) {
  const token = floatValue(text.trim());
  if (recipe?.step) {
    const n = Number(token);
    const ticks = (n - recipe.min) / recipe.step;
    if (n < recipe.min || n > recipe.max || Math.abs(Math.round(ticks) - ticks) > 1e-7) {
      throw Error("Choose " + recipe.min + " to " + recipe.max + " in steps of " + recipe.step + ".");
    }
  }
  return token;
}

// The number a field would commit, or undefined while it is unfinished.
function liveNumber(text, recipe) {
  try {
    return Number(checked(text, recipe));
  } catch {
    return undefined;
  }
}

function rgb(tokens) {
  return "#" + tokens.slice(0, 3).map(token => {
    const value = Math.min(1, Math.max(0, parseFloat(token)));
    return Math.round(255 * value).toString(16).padStart(2, "0");
  }).join("");
}

// Picker channels are quantized. Preserve original spellings, HDR and alpha
// whenever a channel's displayed byte hasn't changed.
function recolor(tokens, color) {
  const before = rgb(tokens);
  return tokens.map((_, i) => {
    const byte = text => text.slice(1 + i * 2, 3 + i * 2);
    return i >= 3 || byte(before) === byte(color) ? null : floatValue(String(parseInt(byte(color), 16) / 255));
  });
}

function binding(name, ty, tokens = [], family) {
  if (!tokens.length && (family === "Sprite quad" || (ty === "vec4" && /quad/i.test(name)))) {
    return "local x, y, w, h = quad:getViewport()\nlocal sheetW, sheetH = quad:getTextureDimensions()\n"
      + 'shader:send("' + name + '", { x / sheetW, y / sheetH, w / sheetW, h / sheetH })';
  }
  const values = tokens.map(s => s.replace(/[fF]$/, ""));
  let value = values.length > 1 ? "{ " + values.join(", ") + " }" : values[0];
  if (!value) {
    if (ty === "Image") value = "image";
    else if (family === "Time" || (ty === "float" && name === "time")) value = "love.timer.getTime()";
    else if (family === "Resolution" || (ty === "vec2" && name === "resolution")) value = "{ love.graphics.getDimensions() }";
    else if (ty === "vec2" && name === "passDirection") value = "{ 1, 0 }";
    else if (family === "Runtime") value = "value";
    else if (family?.startsWith("Mask")) value = "enabled and 1 or 0";
    else if (ty === "bool") value = "true";
    else if (ty === "float") value = "1.0";
    else value = "{ " + Array(Number(ty.at(-1))).fill("1.0").join(", ") + " }";
  }
  return 'shader:send("' + name + '", ' + value + ')';
}

function textureBinding(name, path) {
  const load = "love.graphics.newImage(" + JSON.stringify(path) + ")";
  return name ? 'shader:send("' + name + '", ' + load + ')' : "local sprite = " + load + "\nlove.graphics.draw(sprite)";
}

// One number that fills a vector appears once per channel. Tell them apart.
function laneKey(ids, i) {
  const lane = ids.slice(0, i).filter(id => id === ids[i]).length;
  return lane ? ids[i] + "#" + lane : ids[i];
}

// Show a color being picked. Channels the pick leaves alone keep their value.
function liveColor(live, { ids, tokens }, field) {
  live.tune(ids, field);
  recolor(tokens, field.value).forEach((value, i) => live.adjust(laneKey(ids, i), value == null ? undefined : Number(value)));
}

module.exports = { declarationName, derive, families, checked, checkedInt, liveNumber, liveColor, laneKey, rgb, recolor, binding, textureBinding };
