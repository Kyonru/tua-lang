"use strict";

// Drag a number field sideways to change it. The field stays an ordinary text
// input: a click still focuses it, a focused field still selects text, and the
// drag only writes the field's value. Its own handlers preview and commit.

const THRESHOLD = 4;
const PIXELS_PER_STEP = 2;
const MAX_DECIMALS = 8;

// A step one digit below the leading digit, so 20.0 moves by 1, 0.5 by 0.01
// and 0.01 by 0.001. Zero has no magnitude and moves by 0.01.
function stepFor(value, recipe) {
  if (recipe?.step) return recipe.step;
  const magnitude = value ? Math.floor(Math.log10(Math.abs(value))) : -1;
  return 10 ** Math.max(-6, magnitude - 1);
}

// Only plain float spellings drag. Integers, exponents and expressions do not.
function scrubbable(text) {
  return /^-?(?:\d+\.\d*|\.\d+)$/.test(String(text).trim());
}

// `text` moved by `steps`, spelled as a GLSL float without float noise.
function scrubbed(text, steps, recipe) {
  const start = Number(text);
  const step = stepFor(start, recipe);
  let value = start + (recipe?.step ? Math.round(steps) : steps) * step;
  if (recipe?.step) value = Math.min(recipe.max, Math.max(recipe.min, value));
  const decimals = Math.max((/\.(\d*)$/.exec(text.trim())?.[1] || "").length, Math.ceil(-Math.log10(step)) + 1, 1);
  const spelled = value.toFixed(Math.min(MAX_DECIMALS, decimals)).replace(/0+$/, "").replace(/\.$/, ".0");
  return spelled === "-0.0" ? "0.0" : spelled;
}

// Start from a pointerdown on `input`. Shift moves ten times faster, Alt ten
// times slower. Releasing commits; Escape is the field's own cancel.
function beginScrub(event, recipe) {
  const input = event.currentTarget;
  if (event.button !== 0 || input.ownerDocument.activeElement === input || !scrubbable(input.value)) return;
  const first = input.value;
  const start = event.clientX;
  let last = start;
  let steps = 0;
  let dragging = false;
  const write = text => {
    if (input.value === text) return;
    input.value = text;
    input.dispatchEvent(new Event("input", { bubbles: true }));
  };
  const stop = () => {
    input.classList.remove("scrubbing");
    for (const [type, handler] of handlers) input.ownerDocument.removeEventListener(type, handler, true);
    input.removeEventListener("blur", stop);
  };
  const handlers = [
    ["pointermove", move => {
      if (move.pointerId !== event.pointerId) return;
      if (!dragging) {
        if (Math.abs(move.clientX - start) < THRESHOLD) return;
        dragging = true;
        input.setPointerCapture?.(event.pointerId);
        input.classList.add("scrubbing");
      }
      move.preventDefault();
      steps += (move.clientX - last) / PIXELS_PER_STEP * (move.shiftKey ? 10 : move.altKey ? 0.1 : 1);
      last = move.clientX;
      // Whole steps, or tenths of one while Alt is held.
      write(scrubbed(first, move.altKey ? Math.round(steps * 10) / 10 : Math.round(steps), recipe));
    }],
    ["pointerup", up => {
      if (up.pointerId !== event.pointerId) return;
      stop();
      if (!dragging) return;
      input.dispatchEvent(new Event("change", { bubbles: true }));
      input.blur();
    }],
    ["pointercancel", cancel => {
      if (cancel.pointerId !== event.pointerId) return;
      stop();
      if (!dragging) return;
      write(first);
      input.blur();
    }],
  ];
  for (const [type, handler] of handlers) input.ownerDocument.addEventListener(type, handler, true);
  // Escape blurs the field, which ends the drag without committing it.
  input.addEventListener("blur", stop);
}

module.exports = { beginScrub, scrubbable, scrubbed };
