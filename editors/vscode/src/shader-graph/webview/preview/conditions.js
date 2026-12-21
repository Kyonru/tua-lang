"use strict";

const { PREVIEW, BUILTIN, userMacros } = require("./defines");

const LEVELS = [["||"], ["&&"], ["==", "!="], ["<", ">", "<=", ">="], ["+", "-"], ["*", "/", "%"]];

// The number an #if expression gives. It is undefined when a name that only
// LÖVE, GLSL or the driver knows decides it.
function evaluate(text, macros) {
  const tokens = text.match(/\w+|\|\||&&|[=!<>]=|\S/g) || [];
  let at = 0;
  function value(name, depth) {
    if (!macros.has(name)) return /^(GL_|LOVE_|__|love_)|^(PIXEL|VERTEX)$/.test(name) ? undefined : 0;
    const body = macros.get(name);
    if (body === undefined) return undefined;
    if (/^\d+$/.test(body)) return Number(body);
    return /^[A-Za-z_]\w*$/.test(body) && depth < 8 ? value(body, depth + 1) : undefined;
  }
  function operand() {
    const token = tokens[at++];
    if (token === "(") {
      const inner = level(0);
      if (tokens[at++] !== ")") throw new SyntaxError();
      return inner;
    }
    if (token === "!" || token === "-" || token === "+") {
      const right = operand();
      if (right === undefined) return undefined;
      return token === "!" ? Number(!right) : token === "-" ? -right : right;
    }
    if (token === "defined") {
      const wrapped = tokens[at] === "(";
      if (wrapped) at++;
      const name = tokens[at++];
      if (!/^[A-Za-z_]/.test(name || "") || wrapped && tokens[at++] !== ")") throw new SyntaxError();
      return defined(name, macros);
    }
    if (/^\d+$/.test(token || "")) return Number(token);
    if (/^[A-Za-z_]/.test(token || "")) return value(token, 0);
    throw new SyntaxError();
  }
  function level(index) {
    if (index === LEVELS.length) return operand();
    let left = level(index + 1);
    while (LEVELS[index].includes(tokens[at])) {
      const op = tokens[at++];
      left = apply(op, left, level(index + 1));
    }
    return left;
  }
  try {
    const result = level(0);
    return at === tokens.length ? result : undefined;
  } catch {
    return undefined;
  }
}

function apply(op, a, b) {
  // One side can settle a condition that the other leaves open.
  if (op === "&&") return a === 0 || b === 0 ? 0 : a === undefined || b === undefined ? undefined : 1;
  if (op === "||") return a || b ? 1 : a === undefined || b === undefined ? undefined : 0;
  if (a === undefined || b === undefined) return undefined;
  switch (op) {
    case "==": return Number(a === b);
    case "!=": return Number(a !== b);
    case "<": return Number(a < b);
    case ">": return Number(a > b);
    case "<=": return Number(a <= b);
    case ">=": return Number(a >= b);
    case "+": return a + b;
    case "-": return a - b;
    case "*": return a * b;
    default: return b ? op === "/" ? Math.trunc(a / b) : a % b : undefined;
  }
}

function defined(name, macros) {
  if (macros.has(name)) return macros.get(name) === undefined ? undefined : 1;
  return BUILTIN.test(name) || /^love_/.test(name) ? undefined : 0;
}

// The parts of a shader that its #if blocks leave out of a preview with these
// defines, as { start, end, reason }. A part that depends on LÖVE, the stage
// or the device is not listed.
function switchedOff(source = "", names = []) {
  // Keep every offset: blank the comments and join continued lines.
  const text = source.replace(/\/\*[\s\S]*?(?:\*\/|$)|\/\/(?:\\\r?\n|[^\n])*/g, part => part.replace(/[^\r\n]/g, " "))
    .replace(/\\\r?\n/g, part => " ".repeat(part.length));
  const toggles = new Set(userMacros(source));
  // A missing macro is not defined; one set to undefined may be.
  const macros = new Map([PREVIEW, ...names].map(name => [name, "1"]));
  const off = [];
  const open = [];
  const parts = /^[ \t]*#[ \t]*(\w+)([^\r\n]*)/gm;
  for (const match of text.matchAll(parts)) {
    const [whole, kind, rest] = match;
    const words = rest.trim();
    const name = /^[A-Za-z_]\w*/.exec(words)?.[0];
    const parent = open.at(-1);
    if (/^(if|ifdef|ifndef)$/.test(kind)) {
      open.push({ outer: parent ? parent.state : 1, taken: 0, state: 0, toggles: false });
    } else if (!parent && /^(elif|else|endif)$/.test(kind)) {
      return [];
    } else if (/^(elif|else|endif)$/.test(kind)) {
      if (parent.hidden) off.push({ start: parent.start, end: match.index, reason: parent.reason });
      if (kind === "endif") {
        open.pop();
        continue;
      }
    } else {
      const state = parent ? parent.state : 1;
      if (state === 0 || !name) continue;
      if (kind === "define") {
        const body = words.slice(name.length).trim();
        macros.set(name, state === 1 ? body : undefined);
      } else if (kind === "undef") {
        if (state === 1) macros.delete(name);
        else if (macros.has(name)) macros.set(name, undefined);
      }
      continue;
    }
    const block = open.at(-1);
    let test = 1;
    if (kind === "ifdef") test = defined(name, macros);
    else if (kind === "ifndef") test = apply("==", defined(name, macros), 0);
    else if (kind !== "else") test = evaluate(words, macros);
    const here = apply("&&", apply("==", block.taken, 0), test);
    block.taken = apply("||", block.taken, test);
    block.state = apply("&&", block.outer, here);
    block.toggles ||= (words.match(/\w+/g) || []).some(word => toggles.has(word));
    // A block inside one that is already off needs no reason of its own.
    block.hidden = here === 0 && block.outer !== 0;
    block.start = match.index + whole.length;
    block.reason = "Not in this preview: " + JSON.stringify(whole.trim().replace(/\s+/g, " ")) + " on line "
      + (source.slice(0, match.index + whole.search(/#/)).match(/\n/g)?.length + 1 || 1) + " is off."
      + (block.toggles ? " Change it in Preview → Defines." : "");
  }
  return open.length ? [] : off;
}

module.exports = { switchedOff };
