"use strict";

// How a float or int input moves in previews. A motion is layout-only test
// data, such as { motion: "sine", from: 0, to: 1, seconds: 2 }. Curves have the
// names and formulas of Tween.easing, so a game can reproduce them.

const MOTIONS = {
  time: "Time",
  sine: "Sine wave",
  bounce: "There and back",
  loop: "Loop",
  pulse: "On and off",
};

const SHAPES = {
  quad: p => p * p,
  cubic: p => p ** 3,
  quart: p => p ** 4,
  quint: p => p ** 5,
  expo: p => 2 ** (10 * (p - 1)),
  sine: p => 1 - Math.cos(p * Math.PI / 2),
  circ: p => 1 - Math.sqrt(1 - p * p),
  back: p => p * p * (2.7 * p - 1.7),
  elastic: p => -(2 ** (10 * (p - 1)) * Math.sin((p - 1.075) * (Math.PI * 2) / 0.3)),
};

const CURVES = { linear: p => p };
for (const [name, shape] of Object.entries(SHAPES)) {
  CURVES[name + "in"] = shape;
  CURVES[name + "out"] = p => 1 - shape(1 - p);
  CURVES[name + "inout"] = p => p < 0.5 ? shape(p * 2) / 2 : 1 - shape(2 - p * 2) / 2;
}

// Motions that follow a curve between their ends.
const curved = motion => motion === "bounce" || motion === "loop";

function cleanMotion(value) {
  if (!Object.hasOwn(MOTIONS, value?.motion)) return undefined;
  const fixed = Number.isFinite(value.fixed) ? { fixed: value.fixed } : {};
  if (value.motion === "time") return { motion: "time", ...fixed };
  const { from, to, seconds, curve } = value;
  if (![from, to, seconds].every(Number.isFinite)) return undefined;
  return {
    motion: value.motion, from, to, seconds: Math.min(3600, Math.max(0.05, seconds)),
    ...(curved(value.motion) && { curve: Object.hasOwn(CURVES, curve) ? curve : "linear" }), ...fixed,
  };
}

// The value `time` seconds in. Every motion starts at `from`.
function motionValue(item, time, type = "float") {
  let value = time;
  if (item.motion !== "time") {
    const cycles = time / item.seconds;
    const p = cycles - Math.floor(cycles);
    const amount = item.motion === "sine" ? 0.5 - 0.5 * Math.cos(p * Math.PI * 2)
      : item.motion === "pulse" ? Number(p >= 0.5)
        : (CURVES[item.curve] || CURVES.linear)(item.motion === "bounce" ? 1 - Math.abs(2 * p - 1) : p);
    value = item.from + (item.to - item.from) * amount;
  }
  return type === "int" ? Math.floor(value + 0.5) : value;
}

// A motion to start from, around the value the input has now.
function newMotion(motion, value) {
  const fixed = Number(value) || 0;
  return cleanMotion({ motion, from: Math.min(0, fixed), to: fixed > 1 ? fixed : 1, seconds: 2, curve: "sineinout", fixed });
}

// The same motion as a Lua expression that reads LÖVE's clock.
function motionLua(item, type, number) {
  const clock = "love.timer.getTime()";
  const round = text => type === "int" ? "math.floor(" + text + " + 0.5)" : text;
  if (item.motion === "time") return round(clock);
  const p = clock + " / " + number(item.seconds) + " % 1";
  if (item.motion === "pulse") {
    const [from, to] = [item.from, item.to].map(value => number(type === "int" ? Math.floor(value + 0.5) : value));
    return p + " < 0.5 and " + from + " or " + to;
  }
  let amount = item.motion === "sine" ? "(0.5 - 0.5 * math.cos(" + clock + " / " + number(item.seconds) + " * 2 * math.pi))"
    : item.motion === "bounce" ? "(1 - math.abs(2 * (" + p + ") - 1))" : "(" + p + ")";
  if (curved(item.motion) && item.curve !== "linear") amount = "Tween.easing." + item.curve + amount;
  const span = Math.round((item.to - item.from) * 1e6) / 1e6;
  const scaled = span === 1 ? amount : number(span) + " * " + amount;
  return round(item.from ? number(item.from) + " + " + scaled : scaled);
}

module.exports = { MOTIONS, CURVES, curved, cleanMotion, motionValue, newMotion, motionLua };
