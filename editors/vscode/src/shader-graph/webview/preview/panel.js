"use strict";

// The Preview tab: one larger preview that follows the selection or a pinned
// card, with LÖVE scene settings, the time clock and runtime inputs. Like
// Unity's Main Preview and Unreal's Start Previewing Node.

const { make } = require("../inspector");
const { SPRITES, LABELS } = require("./sprites");
const { quadInput, passInput, resolveInputs, zero, luaCalls, uniqueName, toHex, fromHex } = require("./test-sets");
const { createImages, imageStatus } = require("./images");
const { sampleFor, sampleImage } = require("./sample-images");
const { PREVIEW, userMacros } = require("./defines");
const { placement, quadFrom } = require("./love-state");
const { pitfalls } = require("./controller");
const { MOTIONS, CURVES, curved, cleanMotion, motionValue, newMotion } = require("../../motions");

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

function button(text, click, label) {
  const element = make("button", text);
  if (label) element.setAttribute("aria-label", label);
  element.onclick = click;
  return element;
}

const DEFAULT_SETS = () => ({ active: "Default", sets: [{ name: "Default", values: {} }] });

function createPreviewPanel({ document, body, tab, previews, jump, send, lineOf = () => undefined, defined = () => {} }) {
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
  const saveImage = make("button", "Save image…");
  saveImage.setAttribute("aria-label", "Save preview image");
  saveImage.title = "Save the exact pixels a LÖVE Canvas would hold, as PNG";
  const header = make("div", undefined, "preview-header");
  const names = make("div");
  names.append(title, mode);
  header.append(names, pin, reveal, saveImage);
  const canvas = make("canvas", undefined, "preview-canvas");
  canvas.setAttribute("role", "img");
  const status = make("p", "", "preview-status");
  status.setAttribute("role", "status");
  // Facts about a preview that works: one color everywhere, desktop only.
  const advice = make("p", "", "preview-hint preview-advice");
  advice.setAttribute("role", "status");
  advice.hidden = true;
  const fix = button("Fix for mobile and web…", () => send("portable"));
  fix.hidden = true;
  fix.title = "Write out the whole-number conversions that desktop LÖVE makes by itself. You review the change first.";
  const initialize = button("", () => send("initialize"));
  initialize.hidden = true;
  initialize.title = "Write the starting value into the declaration. Undo restores your text.";
  const applyTint = button("Multiply by the drawing color", () => send("applyTint"));
  applyTint.hidden = true;
  applyTint.title = "Multiply the result by the color from love.graphics.setColor. Undo restores your text.";
  // Show or hide a fix, and keep keyboard focus when a used one goes away.
  const offer = (element, on) => {
    if (!on && element === document.activeElement) pin.focus();
    element.hidden = !on;
  };
  // Stages the shader defines where previews cannot read them.
  const hiddenNote = make("p", "", "preview-hint preview-hidden");
  hiddenNote.hidden = true;
  const disclaimer = make("small", "Preview · not the running game", "preview-disclaimer");

  // Project images: the custom sprite and Image inputs.
  const images = createImages(send, () => {
    applySprite();
    if (!inputs.contains(document.activeElement)) renderInputs();
    else apply();
  });
  // Number inputs of the shown shader. The sprite and its quad can fill them.
  let inputList = [];
  let spritePath = "";
  const spritePicker = make("select");
  spritePicker.setAttribute("aria-label", "Sprite image");
  spritePicker.onchange = () => {
    spritePath = spritePicker.value;
    wholeImage();
    applySprite();
  };
  const spriteNote = make("small", "", "preview-origin");
  const spriteAsset = row("Asset", spritePicker);
  spriteAsset.append(spriteNote);
  spriteAsset.hidden = true;
  function applySprite() {
    const custom = scene.sprite === "custom";
    const entry = custom ? images.get(spritePath) : undefined;
    spriteNote.textContent = custom ? (spritePath ? imageStatus(spritePath, entry) : "Choose a project image") : "";
    previews.setScene({ image: entry?.bitmap });
    applyQuad();
    // Sample values follow the sprite's size.
    if (inputList.length) renderInputs();
  }

  // How the sprite is drawn: love.graphics.newQuad and the draw's scale.
  const quadFields = ["x", "y", "width", "height"].map(name => {
    const field = make("input");
    field.type = "number";
    field.placeholder = name[0];
    field.title = "Quad " + name + " in image pixels";
    field.setAttribute("aria-label", "Quad " + name);
    field.oninput = () => applyQuad();
    return field;
  });
  const quadGroup = make("div", undefined, "preview-fields");
  quadGroup.append(...quadFields, button("Whole", () => wholeImage(), "Draw the whole image"));
  const quadNote = make("small", "", "preview-origin");
  const quadRow = row("Quad", quadGroup);
  quadRow.append(quadNote);
  function applyQuad() {
    const dimensions = previews.spriteSize;
    const quad = quadFrom(quadFields.map(field => field.value), dimensions);
    previews.setScene({ quad });
    const { width, height } = placement(dimensions, quad, scene.size, 0);
    // Inputs that hold the quad follow these fields.
    if (inputList.some(quadInput)) renderInputs();
    const part = quad ? quad[2] + " × " + quad[3] + " of " + dimensions.join(" × ") : "Whole image, " + dimensions.join(" × ");
    quadNote.textContent = part + " px, " + (scene.size === "fill" ? "stretched to fill" : "drawn at " + width + " × " + height);
  }
  function wholeImage() {
    for (const field of quadFields) field.value = "";
    applyQuad();
  }
  // The picker's choice for a sample image. Project paths have an extension.
  const SAMPLE = "sample:";

  // Fill a picker with project images, keeping `current` selected.
  // `sample` adds a built-in image above the empty choice.
  async function fillPicker(picker, current, empty, sample) {
    const choices = await images.list();
    picker.replaceChildren();
    if (sample) picker.add(new Option("Sample " + sample.name, SAMPLE));
    if (empty) picker.add(new Option(empty, ""));
    else if (!current) picker.add(new Option("Choose an image…", ""));
    for (const choice of choices) picker.add(new Option(choice, choice));
    if (current && current !== SAMPLE && !choices.includes(current)) picker.add(new Option(current + " (missing)", current));
    picker.value = current || "";
  }

  const sceneGroup = make("section", undefined, "preview-section");
  sceneGroup.append(make("h3", "Scene"),
    row("Sprite", select("Sprite", [...SPRITES, "custom"].map(key => [key, LABELS[key] + (key === "custom" ? "…" : "")]), scene.sprite, sprite => {
      spriteAsset.hidden = sprite !== "custom";
      previews.setScene({ sprite });
      if (sprite === "custom") fillPicker(spritePicker, spritePath);
      wholeImage();
      applySprite();
    })),
    spriteAsset,
    row("Size", select("Sprite size", [["fill", "Fill the preview"], ["native", "Image size"],
      ...[16, 32, 64, 128, 256, 512].map(size => [String(size), size + " px"])], scene.size, size => {
      previews.setScene({ size });
      applyQuad();
    })),
    quadRow,
    row("Mesh", select("Mesh", [["auto", "Automatic"], ["1", "4 corners, like a sprite"],
      ...[8, 16, 32].map(cells => [String(cells), cells + " × " + cells + " grid"])], scene.mesh, mesh => previews.setScene({ mesh }))),
    make("small", "Automatic draws pixel values on a sprite's 4 corners and vertex values on a 16 × 16 grid.", "preview-hint"),
    row("Background", select("Background", [["checker", "Checkerboard"], ["dark", "Dark"], ["light", "Light"], ["none", "Transparent"]], scene.background,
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
    row("Wrap", select("Wrap", [["clamp", "clamp"], ["repeat", "repeat"], ["mirroredrepeat", "mirroredrepeat"]], scene.wrap,
      wrap => previews.setScene({ wrap }))),
    row("Target", select("Target", [["screen", "Screen"], ["canvas", "Canvas"]], scene.target, target => previews.setScene({ target }))));

  applyQuad();

  const display = make("section", undefined, "preview-section");
  const signed = make("input");
  signed.type = "checkbox";
  signed.setAttribute("aria-label", "Signed: map −1…1 to 0…1");
  signed.onchange = () => previews.setScene({ signed: signed.checked });
  const range = make("input");
  range.type = "checkbox";
  range.setAttribute("aria-label", "Range check: orange above 1, blue below 0");
  range.onchange = () => previews.setScene({ range: range.checked });
  // Zoom magnifies the same pixels; it never changes what is drawn.
  const zoom = select("Zoom", [["1", "Fit"], ["2", "2×"], ["4", "4×"]], "1", value => {
    canvas.style.width = value === "1" ? "" : SIZE * Number(value) + "px";
    canvas.classList.toggle("zoomed", value !== "1");
  });
  display.append(make("h3", "Display"),
    row("Channel", select("Channel", [["all", "All"], ["r", "R / X"], ["g", "G / Y"], ["b", "B / Z"], ["a", "A / W"]], scene.channel,
      channel => previews.setScene({ channel }))),
    row("Signed", signed),
    row("Range check", range),
    make("small", "Orange: a component above 1. Blue: below 0. Magenta: NaN or infinite.", "preview-hint"),
    row("Zoom", zoom));

  const clock = make("section", undefined, "preview-section");
  const play = make("button", "Play");
  play.setAttribute("aria-pressed", "false");
  const time = make("input");
  time.type = "number";
  time.step = "0.1";
  time.value = "0";
  time.setAttribute("aria-label", "Time in seconds");
  const speed = select("Speed", [["0.25", "¼×"], ["0.5", "½×"], ["1", "1×"], ["2", "2×"]], "1", value => previews.setScene({ speed: Number(value) }));
  const setPlaying = playing => {
    play.textContent = playing ? "Pause" : "Play";
    play.setAttribute("aria-pressed", String(playing));
    previews.setScene({ playing });
  };
  play.onclick = () => setPlaying(!scene.playing);
  time.onchange = () => {
    previews.setScene({ time: Number(time.value) || 0 });
    showMotions();
  };
  clock.append(make("h3", "Time"), make("small", "Drives the time input, and every input that moves.", "preview-hint"), row("Clock", play, speed), row("Seconds", time));

  // Live update, as in Unreal: off keeps the last result until Refresh.
  const updates = make("section", undefined, "preview-section");
  const live = make("input");
  live.type = "checkbox";
  live.checked = true;
  live.setAttribute("aria-label", "Live update while editing");
  const refresh = button("Refresh now", () => previews.refresh(), "Refresh previews now");
  live.onchange = () => previews.setLive(live.checked);
  updates.append(make("h3", "Updates"), row("Live update", live), row("Previews", refresh),
    make("small", "Turn off for very large shaders; previews then show the last result as out of date.", "preview-hint"));

  // Preview-only defines for the shader's own #ifdef blocks.
  const definesGroup = make("section", undefined, "preview-section");
  let macros = [];
  const checked = new Set();
  function renderDefines() {
    definesGroup.replaceChildren(make("h3", "Defines"),
      make("small", PREVIEW + " is always defined in previews, never in the game.", "preview-hint"));
    for (const name of macros) {
      const box = make("input");
      box.type = "checkbox";
      box.checked = checked.has(name);
      box.setAttribute("aria-label", "Define " + name);
      box.onchange = () => {
        if (box.checked) checked.add(name);
        else checked.delete(name);
        previews.setDefines([...checked]);
        defined();
      };
      definesGroup.append(row(name, box));
    }
  }
  renderDefines();

  const inputs = make("section", undefined, "preview-section");

  // Helper values are captured at one call of their helper: the first per
  // pixel or vertex, or a chosen one. Card thumbnails show the same call.
  const sitePicker = make("select");
  sitePicker.setAttribute("aria-label", "Call site");
  const siteRow = row("Call site", sitePicker);
  siteRow.hidden = true;
  let siteHelper;
  sitePicker.onchange = () => previews.setCallSite(siteHelper, Number(sitePicker.value));
  function renderSite() {
    const probe = previews.probe;
    const helper = target.id && probe?.selectors?.get(target.id)?.helper;
    siteRow.hidden = !helper;
    if (!helper) return;
    siteHelper = helper;
    const sites = previews.sitesFor(helper).map(site => {
      const line = lineOf(site.node);
      return [site.label + (line ? " · line " + line : ""), String(site.site)];
    });
    const options = [["First call per " + probe.selectors.get(target.id).stage, "-1"], ...sites];
    if (JSON.stringify(options) !== JSON.stringify([...sitePicker.options].map(o => [o.text, o.value]))) {
      sitePicker.replaceChildren(...options.map(([text, value]) => new Option(text, value)));
    }
    sitePicker.value = String(previews.callSite(helper));
  }

  // void effect() can write several canvases; a preview shows one.
  const canvasPicker = select("Canvas", [], "", value => previews.setScene({ canvas: Number(value) }));
  const canvasRow = row("Canvas", canvasPicker);
  canvasRow.hidden = true;
  function renderCanvases() {
    const count = previews.probe?.canvases || 0;
    if (canvasPicker.options.length !== count) {
      canvasPicker.replaceChildren(...Array.from({ length: count }, (_, i) => new Option("love_Canvases[" + i + "]", i)));
      if (scene.canvas >= count) previews.setScene({ canvas: 0 });
      canvasPicker.value = String(scene.canvas);
    }
    canvasRow.hidden = count < 2 || target.final !== true;
  }

  // A shader that the game draws with twice, such as Bloom.
  const passPicker = select("Passes", [["finished", "Finished"], ["across", "First draw"], ["down", "Second draw"]], scene.passes, passes => {
    previews.setScene({ passes });
    renderInputs();
  });
  const passRow = row("Passes", passPicker);
  passRow.title = "The game draws with this shader across, then down, and adds the result to the picture.";
  passRow.hidden = true;

  const stage = make("div", undefined, "preview-stage");
  stage.append(canvas);
  body.append(header, siteRow, canvasRow, passRow, stage, status, advice, initialize, applyTint, fix, hiddenNote, disclaimer, clock, inputs, sceneGroup, display, updates, definesGroup);

  // Manual test sets live in the layout file. `saving` holds a pending
  // write, so a snapshot from before it does not undo the user's change.
  let testSets = DEFAULT_SETS();
  let saving;
  let imageInputs = [];
  let sends = [];
  let sendsKey;
  const activeSet = () => testSets.sets.find(set => set.name === testSets.active) || testSets.sets[0];

  function save() {
    clearTimeout(saving);
    saving = setTimeout(() => {
      saving = undefined;
      send("previewSets", { testSets });
    }, 400);
  }

  // Resolve values and hand them to every preview, visible or not.
  function apply() {
    const side = Math.round(SIZE * Math.min(2, window.devicePixelRatio || 1));
    const resolved = resolveInputs(inputList, activeSet(), sends, {
      sprite: previews.spriteSize, screen: [side, side], quad: placement(previews.spriteSize, scene.quad).region,
    });
    // Cards inside such a shader show the first draw, unless the second is chosen.
    for (const input of resolved) if (passInput(input)) input.value = scene.passes === "down" ? [0, 1] : [1, 0];
    const chosen = imageList();
    previews.setScene({
      inputs: Object.fromEntries(resolved.map(input => [input.name, input.value])),
      motions: Object.fromEntries(resolved.filter(input => input.motion).map(input => [input.name, input.motion])),
      screenInputs: Object.fromEntries(resolved.filter(input => input.screen).map(input => [input.name, input.screen])),
      images: Object.fromEntries(chosen.map(input => [input.name, input.sample ? sampleImage(document, input.name) : images.get(input.path)?.bitmap])),
    });
    return resolved;
  }

  // Image inputs and the project image the active set chose for each. An empty
  // path is white, and no choice is a sample when the name suggests one.
  function imageList() {
    return imageInputs.map(input => {
      const path = activeSet().values[input.name]?.image;
      return { ...input, path: path || "", sample: path === undefined ? sampleFor(input.name) : undefined };
    });
  }

  // Literal shader:send values only change with game code, so ask again
  // only when the shader's inputs change. Cards use these values too.
  function requestSends() {
    const key = inputList.map(input => input.name).join("\n");
    if (!inputList.length || key === sendsKey || previews.version < 0) return;
    sendsKey = key;
    send("previewSends", { documentVersion: previews.version });
  }

  function setBar() {
    const bar = make("div", undefined, "preview-sets");
    const picker = select("Test set", testSets.sets.map(set => [set.name, set.name]), testSets.active, name => {
      testSets.active = name;
      save();
      renderInputs();
    });
    const name = make("input");
    name.value = testSets.active;
    name.setAttribute("aria-label", "Test set name");
    name.onchange = () => {
      const next = name.value.trim().slice(0, 64);
      if (!next || next === testSets.active || testSets.sets.some(set => set.name === next)) {
        name.value = testSets.active;
        return;
      }
      activeSet().name = next;
      testSets.active = next;
      save();
      renderInputs();
    };
    const add = (base, values) => {
      if (testSets.sets.length >= 16) return;
      const set = { name: uniqueName(testSets.sets, base), values: structuredClone(values) };
      testSets.sets.push(set);
      testSets.active = set.name;
      save();
      renderInputs();
    };
    const remove = button("Delete", () => {
      testSets.sets = testSets.sets.filter(set => set !== activeSet());
      testSets.active = testSets.sets[0].name;
      save();
      renderInputs();
    }, "Delete test set");
    remove.disabled = testSets.sets.length < 2;
    const actions = make("div", undefined, "preview-set-actions");
    actions.append(
      button("New", () => add("Set", {}), "New test set"),
      button("Duplicate", () => add(activeSet().name + " copy", activeSet().values), "Duplicate test set"),
      remove,
      button("Reset to zero", () => {
        for (const input of inputList) activeSet().values[input.name] = zero(input.type);
        for (const input of imageInputs) activeSet().values[input.name] = { image: "" };
        save();
        renderInputs();
      }, "Reset every value to zero, as LÖVE reads them before the game sends any"),
      button("Copy as Lua", () => send("copyLua", { text: luaCalls(apply(), "shader", imageList()) }), "Copy as Lua shader:send calls"));
    bar.append(row("Set", picker), row("Name", name), actions);
    return bar;
  }

  // Moving inputs shown now, each with a function that marks its value.
  let motionRows = [];
  const showMotions = () => {
    for (const show of motionRows) show(scene.time);
  };

  // One cycle of a motion, with a dot at its current value.
  function motionGraph(type) {
    const draw = (name, attributes) => {
      const element = document.createElementNS("http://www.w3.org/2000/svg", name);
      for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
      return element;
    };
    const graph = draw("svg", { viewBox: "0 0 200 44", class: "preview-motion", "aria-hidden": "true" });
    const line = draw("polyline", { fill: "none" });
    const dot = draw("circle", { r: 3 });
    graph.append(line, dot);
    let place = () => [0, 0];
    return {
      graph,
      shape(item) {
        const steps = 100;
        const values = Array.from({ length: steps + 1 }, (_, i) => motionValue(item, Math.min(i / steps, 0.9999) * item.seconds, type));
        // Curves such as back and elastic pass their ends.
        const low = Math.min(...values), high = Math.max(...values);
        const y = value => high === low ? 22 : 40 - (value - low) / (high - low) * 36;
        line.setAttribute("points", values.map((value, i) => (4 + i / steps * 192).toFixed(1) + "," + y(value).toFixed(1)).join(" "));
        place = time => {
          const cycles = time / item.seconds;
          return [4 + (cycles - Math.floor(cycles)) * 192, y(motionValue(item, time, type))];
        };
      },
      mark(time) {
        const [x, y] = place(time);
        dot.setAttribute("cx", x.toFixed(1));
        dot.setAttribute("cy", y.toFixed(1));
      },
    };
  }

  // Fields for how a float or int input moves.
  function motionFields(input, origin, fields) {
    let item = input.motion;
    const line = item.motion === "time" ? undefined : motionGraph(input.type);
    const show = time => {
      const value = motionValue(item, time, input.type);
      origin.textContent = MOTIONS[item.motion] + " · " + (input.type === "int" ? value : value.toFixed(2));
      line?.mark(time);
    };
    const change = changes => {
      item = cleanMotion({ ...item, ...changes }) || item;
      activeSet().values[input.name] = item;
      line.shape(item);
      apply();
      save();
      show(scene.time);
    };
    if (line) {
      for (const [key, label] of [["from", "From"], ["to", "To"], ["seconds", "Seconds"]]) {
        const field = make("input");
        field.type = "number";
        field.step = key === "seconds" ? "0.1" : input.type === "int" ? "1" : "0.01";
        if (key === "seconds") field.min = "0.05";
        field.value = String(item[key]);
        field.setAttribute("aria-label", input.name + " " + key);
        field.oninput = () => {
          const value = field.valueAsNumber;
          if (Number.isFinite(value) && (key !== "seconds" || value > 0)) change({ [key]: value });
        };
        const name = make("label", undefined, "preview-motion-field");
        name.append(make("span", label), field);
        fields.append(name);
      }
      if (curved(item.motion)) {
        fields.append(select(input.name + " curve", Object.keys(CURVES).map(name => [name, name]), item.curve, curve => change({ curve })));
      }
      line.shape(item);
      fields.append(line.graph);
    }
    motionRows.push(show);
    show(scene.time);
  }

  // Choose whether an input keeps one value or moves.
  function motionPicker(input) {
    return select(input.name + " motion", [["fixed", "Fixed"], ...Object.entries(MOTIONS)], input.motion?.motion || "fixed", motion => {
      const values = activeSet().values;
      const fixed = input.motion ? input.motion.fixed ?? 0 : [...inputs.querySelectorAll("[data-input]")]
        .find(item => item.dataset.input === input.name).querySelector("input").valueAsNumber || 0;
      values[input.name] = motion === "fixed" ? fixed
        : input.motion && input.motion.from !== undefined && cleanMotion({ curve: "sineinout", ...input.motion, motion }) || newMotion(motion, fixed);
      save();
      renderInputs();
      [...inputs.querySelectorAll("select")].find(item => item.getAttribute("aria-label") === input.name + " motion")?.focus();
      // Choosing a motion is a request to see it move.
      if (motion !== "fixed" && !scene.playing) setPlaying(true);
    });
  }

  // Typed editors for values a game sends with shader:send.
  function renderInputs(list) {
    if (list) {
      inputList = list.filter(input => input.type !== "Image");
      imageInputs = list.filter(input => input.type === "Image");
    }
    passRow.hidden = !inputList.some(passInput);
    requestSends();
    const resolved = apply();
    inputs.replaceChildren(make("h3", "Runtime inputs"));
    motionRows = [];
    if (!resolved.length && !imageInputs.length) {
      inputs.append(make("small", "This shader has no externs or uniforms.", "preview-hint"));
      return;
    }
    inputs.append(make("small", "Values a game sends with shader:send. Saved in the layout file, never in GLSL.", "preview-hint"),
      setBar());
    for (const input of resolved) {
      if (passInput(input)) {
        const line = row(input.name + " · " + input.type, make("span", "1, 0 then 0, 1"));
        line.append(make("small", "Sent before each draw. Passes shows them one at a time.", "preview-origin"));
        inputs.append(line);
        continue;
      }
      const width = { vec2: 2, vec3: 3, vec4: 4 }[input.type] || 1;
      const current = [].concat(input.value);
      const fields = make("div", undefined, "preview-fields");
      fields.dataset.input = input.name;
      const origin = make("small", input.origin.text, "preview-origin");
      origin.dataset.origin = input.origin.kind;
      const store = value => {
        activeSet().values[input.name] = value;
        origin.textContent = "Test set";
        origin.dataset.origin = "set";
        apply();
        save();
      };
      if (input.motion) {
        fields.append(motionPicker(input));
        motionFields(input, origin, fields);
      } else if (input.type === "bool") {
        const box = make("input");
        box.type = "checkbox";
        box.checked = !!current[0];
        box.setAttribute("aria-label", input.name);
        box.onchange = () => store(box.checked);
        fields.append(box);
      } else {
        for (let i = 0; i < width; i++) {
          const field = make("input");
          field.type = "number";
          field.step = input.type === "int" ? "1" : "0.01";
          field.value = String(current[i] ?? 0);
          field.setAttribute("aria-label", input.name + (width > 1 ? " " + "xyzw"[i] : ""));
          field.oninput = () => {
            const values = [...fields.querySelectorAll('input[type="number"]')].map(item => Number(item.value) || 0);
            store(width === 1 ? values[0] : values);
          };
          fields.append(field);
        }
        if (input.swatch) {
          // A swatch edits RGB; alpha stays a number field.
          const swatch = make("input");
          swatch.type = "color";
          swatch.value = toHex(current);
          swatch.setAttribute("aria-label", input.name + " color");
          const numbers = [...fields.querySelectorAll('input[type="number"]')];
          swatch.oninput = () => {
            fromHex(swatch.value).forEach((c, i) => { numbers[i].value = String(c); });
            numbers[0].dispatchEvent(new Event("input"));
          };
          for (const field of numbers.slice(0, 3)) field.addEventListener("input", () => {
            swatch.value = toHex(numbers.map(item => Number(item.value) || 0));
          });
          fields.prepend(swatch);
        }
        if (width === 1) fields.append(motionPicker(input));
      }
      const line = row(input.name + " · " + input.type, fields);
      line.append(origin);
      inputs.append(line);
    }
    for (const input of imageList()) {
      const picker = make("select");
      picker.setAttribute("aria-label", input.name + " image");
      picker.dataset.image = input.name;
      const note = make("small", undefined, "preview-origin");
      const describe = () => {
        const { path, sample } = imageList().find(item => item.name === input.name);
        note.textContent = imageStatus(path, images.get(path), sample);
      };
      describe();
      picker.onchange = () => {
        if (picker.value === SAMPLE) delete activeSet().values[input.name];
        else activeSet().values[input.name] = { image: picker.value };
        describe();
        apply();
        save();
      };
      fillPicker(picker, input.sample ? SAMPLE : input.path, "White (LÖVE default)", sampleFor(input.name));
      const line = row(input.name + " · Image", picker);
      line.append(note);
      inputs.append(line);
    }
  }

  function renderHidden() {
    const hidden = previews.probe?.hidden || [];
    const reasons = new Map();
    for (const { node, reason } of hidden) reasons.set(reason, [...reasons.get(reason) || [], lineOf(node)]);
    hiddenNote.textContent = [...reasons].map(([reason, lines]) =>
      (lines.length > 1 ? "Lines " : "Line ") + lines.join(", ") + ": " + reason).join(" ");
    hiddenNote.hidden = !hidden.length;
  }

  function update() {
    renderSite();
    renderCanvases();
    renderHidden();
    title.textContent = target.label;
    mode.textContent = pinned ? "Pinned" : "Following the selection";
    pin.textContent = pinned ? "Unpin" : "Pin";
    pin.setAttribute("aria-pressed", String(pinned));
    reveal.disabled = target.final && !target.id;
    canvas.setAttribute("aria-label", "Preview of " + target.label);
    previews.setPanel({ visible, canvas, size: SIZE, target, onStatus, onSite: renderSite, onProbe: list => {
      renderInputs(list);
      renderCanvases();
      renderHidden();
      // A new probe may add or move call sites.
      renderSite();
    },
      onTime: seconds => {
        time.value = seconds.toFixed(2);
        showMotions();
      } });
  }

  function onStatus(result) {
    status.textContent = [result.state === "stale" ? result.text + ". " + result.title : result.text || (result.branch ? "Shown where this branch runs." : ""), result.note].filter(Boolean).join(" ");
    status.title = result.title || "";
    status.dataset.state = result.state;
    // An error takes the place of the image.
    stage.hidden = result.state === "unavailable";
    canvas.dataset.state = result.state;
    const missing = result.attributes || [];
    const facts = [missing.length && missing.join(", ") + (missing.length > 1 ? " read" : " reads") + " 0 here. Only a custom mesh can supply "
      + (missing.length > 1 ? "them." : "it."),
      ...pitfalls(result),
      result.flat && "One color everywhere. Try another sprite or change the inputs.",
      result.mobile && "Won't compile on mobile or web, " + result.mobile].filter(Boolean).join("\n");
    if (advice.textContent !== facts) advice.textContent = facts;
    advice.hidden = !facts;
    const unset = result.unset || [];
    if (unset.length) initialize.textContent = unset.length > 1 ? "Set " + unset.length + " starting values" : "Set starting value of " + unset[0].name;
    offer(initialize, unset.length);
    offer(applyTint, result.tint);
    offer(fix, result.mobile && result.portable);
    // The document version this status describes.
    status.dataset.version = String(previews.version);
  }

  pin.onclick = () => {
    pinned = !pinned;
    if (!pinned) target = followed;
    update();
  };
  reveal.onclick = () => jump(target);
  saveImage.onclick = () => {
    const image = previews.capture();
    if (!image) {
      status.textContent = "Nothing to save until the preview is ready.";
      return;
    }
    send("saveImage", { ...image, name: target.label });
  };

  return {
    tab,
    // The macros that previews define now.
    get defines() { return [...checked]; },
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
      update();
      if (open) renderInputs(previews.probe?.inputs || inputList);
    },
    // Test sets from the layout file, unless a local change is still saving.
    layout(next) {
      if (saving) return;
      const incoming = next?.sets?.length ? structuredClone(next) : DEFAULT_SETS();
      if (JSON.stringify(incoming) === JSON.stringify(testSets)) return;
      testSets = incoming;
      if (!inputs.contains(document.activeElement)) renderInputs();
      else apply();
    },
    // The shader's macros, from each snapshot's source text.
    source(text) {
      const next = userMacros(text);
      if (next.join("\n") === macros.join("\n")) return;
      macros = next;
      for (const name of [...checked]) if (!macros.includes(name)) checked.delete(name);
      previews.setDefines([...checked]);
      if (!definesGroup.contains(document.activeElement)) renderDefines();
    },
    images(data) {
      images.receive(data);
    },
    sends(data) {
      if (data.stale) {
        sendsKey = undefined;
        return;
      }
      sends = Array.isArray(data.sends) ? data.sends : [];
      if (!inputs.contains(document.activeElement)) renderInputs();
      else apply();
    },
    get visible() { return visible; },
  };
}

module.exports = { createPreviewPanel };
