"use strict";

// The Preview tab: one larger preview that follows the selection or a pinned
// card, with LÖVE scene settings, the time clock and runtime inputs. Like
// Unity's Main Preview and Unreal's Start Previewing Node.

const { make } = require("../inspector");
const { SPRITES, LABELS } = require("./sprites");

const SIZE = 256;

function select(label, options, value, change) {
  const element = make("select");
  element.setAttribute("aria-label", label);
  for (const [key, text] of options) element.add(new Option(text, key));
  element.value = value;
  element.onchange = () => change(element.value);
  return element;
}

function row(label, ...controls) {
  const line = make("label", undefined, "preview-row");
  line.append(make("span", label), ...controls);
  return line;
}

function hex(rgb) {
  return "#" + rgb.slice(0, 3).map(c => Math.round(Math.min(1, Math.max(0, c)) * 255).toString(16).padStart(2, "0")).join("");
}

function createPreviewPanel({ document, body, tab, previews, jump }) {
  const scene = previews.scene;
  const FINAL = { final: true, label: "Pixel Color" };
  let target = FINAL;
  // The latest selection, so unpinning returns to it.
  let followed = FINAL;
  let pinned = false;
  let visible = false;

  const title = make("strong", "Pixel Color");
  const mode = make("small", "Following the selection");
  const pin = make("button", "Pin");
  pin.setAttribute("aria-pressed", "false");
  const reveal = make("button", "Show card");
  const header = make("div", undefined, "preview-header");
  const names = make("div");
  names.append(title, mode);
  header.append(names, pin, reveal);
  const canvas = make("canvas", undefined, "preview-canvas");
  canvas.setAttribute("role", "img");
  const status = make("p", "", "preview-status");
  status.setAttribute("role", "status");
  const disclaimer = make("small", "Preview · not the running game", "preview-disclaimer");

  const sceneGroup = make("section", undefined, "preview-section");
  sceneGroup.append(make("h3", "Scene"),
    row("Sprite", select("Sprite", SPRITES.map(key => [key, LABELS[key]]), scene.sprite, sprite => previews.setScene({ sprite }))),
    row("Background", select("Background", [["checker", "Checkerboard"], ["dark", "Dark"], ["light", "Light"]], scene.background,
      background => previews.setScene({ background }))),
    row("Tint", (() => {
      const input = make("input");
      input.type = "color";
      input.value = hex(scene.tint);
      input.setAttribute("aria-label", "Tint (love.graphics.setColor)");
      input.oninput = () => {
        const value = input.value.slice(1).match(/../g).map(part => parseInt(part, 16) / 255);
        previews.setScene({ tint: [...value, scene.tint[3]] });
      };
      return input;
    })()),
    row("Blend", select("Blend mode", [["alpha", "alpha"], ["add", "add"], ["subtract", "subtract"], ["screen", "screen"], ["replace", "replace"]],
      scene.blend, blend => previews.setScene({ blend }))),
    row("Filter", select("Filter", [["linear", "linear"], ["nearest", "nearest"]], scene.filter, filter => previews.setScene({ filter }))),
    row("Target", select("Target", [["screen", "Screen"], ["canvas", "Canvas"]], scene.target, target => previews.setScene({ target }))));

  const display = make("section", undefined, "preview-section");
  const signed = make("input");
  signed.type = "checkbox";
  signed.setAttribute("aria-label", "Signed: map −1…1 to 0…1");
  signed.onchange = () => previews.setScene({ signed: signed.checked });
  display.append(make("h3", "Display"),
    row("Channel", select("Channel", [["all", "All"], ["r", "R / X"], ["g", "G / Y"], ["b", "B / Z"], ["a", "A / W"]], scene.channel,
      channel => previews.setScene({ channel }))),
    row("Signed", signed));

  const clock = make("section", undefined, "preview-section");
  const play = make("button", "Play");
  play.setAttribute("aria-pressed", "false");
  const time = make("input");
  time.type = "number";
  time.step = "0.1";
  time.value = "0";
  time.setAttribute("aria-label", "Time in seconds");
  const speed = select("Speed", [["0.25", "¼×"], ["0.5", "½×"], ["1", "1×"], ["2", "2×"]], "1", value => previews.setScene({ speed: Number(value) }));
  play.onclick = () => {
    const playing = !scene.playing;
    play.textContent = playing ? "Pause" : "Play";
    play.setAttribute("aria-pressed", String(playing));
    previews.setScene({ playing });
  };
  time.onchange = () => previews.setScene({ time: Number(time.value) || 0 });
  clock.append(make("h3", "Time"), make("small", "Drives the time uniform while playing.", "preview-hint"), row("Clock", play, speed), row("Seconds", time));

  const inputs = make("section", undefined, "preview-section");

  body.append(header, canvas, status, disclaimer, sceneGroup, display, clock, inputs);

  // Typed editors for values a game sends with shader:send.
  function renderInputs(list) {
    inputs.replaceChildren(make("h3", "Runtime inputs"));
    const shown = (list || []).filter(input => input.type !== "Image");
    if (!shown.length) {
      inputs.append(make("small", "This shader has no externs or uniforms.", "preview-hint"));
      return;
    }
    inputs.append(make("small", "Values a game sends with shader:send. Not written to GLSL.", "preview-hint"));
    for (const input of shown) {
      const width = { vec2: 2, vec3: 3, vec4: 4 }[input.type] || 1;
      const current = [].concat(scene.inputs[input.name] ?? Array(width).fill(input.type === "bool" ? false : 0));
      const fields = make("div", undefined, "preview-fields");
      fields.dataset.input = input.name;
      if (input.type === "bool") {
        const box = make("input");
        box.type = "checkbox";
        box.checked = !!current[0];
        box.setAttribute("aria-label", input.name);
        box.onchange = () => previews.setScene({ inputs: { ...scene.inputs, [input.name]: box.checked } });
        fields.append(box);
      } else {
        for (let i = 0; i < width; i++) {
          const field = make("input");
          field.type = "number";
          field.step = input.type === "int" ? "1" : "0.01";
          field.value = String(current[i] ?? 0);
          field.setAttribute("aria-label", input.name + (width > 1 ? " " + "xyzw"[i] : ""));
          field.oninput = () => {
            const values = [...fields.querySelectorAll("input")].map(item => Number(item.value) || 0);
            previews.setScene({ inputs: { ...scene.inputs, [input.name]: width === 1 ? values[0] : values } });
          };
          fields.append(field);
        }
      }
      inputs.append(row(input.name + " · " + input.type, fields));
    }
  }

  function update() {
    title.textContent = target.label;
    mode.textContent = pinned ? "Pinned" : "Following the selection";
    pin.textContent = pinned ? "Unpin" : "Pin";
    pin.setAttribute("aria-pressed", String(pinned));
    reveal.disabled = target.final && !target.id;
    canvas.setAttribute("aria-label", "Preview of " + target.label);
    previews.setPanel({ visible, canvas, size: SIZE, target, onStatus, onProbe: renderInputs,
      onTime: seconds => { time.value = seconds.toFixed(2); } });
  }

  function onStatus(result) {
    status.textContent = result.text || (result.branch ? "Shown where this branch runs." : "");
    status.dataset.state = result.state;
  }

  pin.onclick = () => {
    pinned = !pinned;
    if (!pinned) target = followed;
    update();
  };
  reveal.onclick = () => jump(target);

  return {
    tab,
    // Follow the selection unless a card is pinned.
    follow(next) {
      followed = next || FINAL;
      if (pinned) return;
      target = followed;
      update();
    },
    pin(next) {
      target = next;
      pinned = true;
      update();
    },
    show(open) {
      visible = open;
      body.hidden = !open;
      tab.setAttribute("aria-pressed", String(open));
      if (open) renderInputs(previews.probe?.inputs);
      update();
    },
    get visible() { return visible; },
  };
}

module.exports = { createPreviewPanel };
