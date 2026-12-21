"use strict";

// Keeps one probe per document version and draws every visible preview from
// it: card thumbnails and the Preview tab. Cards only render a placeholder;
// this module fills it, so a probe arriving never re-renders the graph.

const { PreviewRenderer } = require("./renderer");
const { builtinSprite, paintBackground } = require("./sprites");
const { CHANNELS, placement, powerOfTwo } = require("./love-state");
const { passInput } = require("./test-sets");
const { withDefines } = require("./defines");
const { laneKey } = require("../values");
const { motionValue } = require("../../motions");

const THUMBNAIL = 96;
// Each end of a stage wire in the Inspector.
const WIRE = 128;
const PREVIEWABLE = new Set(["float", "vec2", "vec3", "vec4", "bool", "int", "Image"]);

// Cards whose value a probe can show. The probe makes the final decision and
// explains refusals; this only decides where the eye toggle appears.
function previewable(node, data, member = true) {
  if (data.boundary) return data.boundary === "pixel" || data.boundary === "vertex" && member;
  if (data.uniform) return PREVIEWABLE.has(data.uniform.type === "number" ? "float" : data.uniform.type);
  // Values in effect(), position() and their helpers have previews.
  if (!member) return false;
  if (node.kind === "local_declaration") return true;
  return PREVIEWABLE.has(node.socket?.type);
}

function defaultScene() {
  return {
    sprite: "sample", background: "checker", blend: "alpha", filter: "linear", wrap: "clamp", target: "screen",
    size: "fill", quad: undefined, mesh: "auto", passes: "finished",
    tint: [1, 1, 1, 1], inputs: {}, signed: false, range: false, channel: "all", canvas: 0, playing: false, speed: 1, time: 0,
  };
}

// Cells per side of the mesh a preview draws. A sprite has one, so "auto"
// keeps pixel values as love.graphics.draw shows them and gives vertex values
// enough vertices to see.
const VERTEX_CELLS = 16;
const meshCells = (mesh, vertex) => mesh === "auto" ? (vertex ? VERTEX_CELLS : 1) : Number(mesh);

function meshNote(cells) {
  return cells > 1 ? "Drawn as a " + cells + " × " + cells + " mesh. love.graphics.draw uses only a sprite's 4 corners." : "";
}

const STOPPED = "The GPU was reset while this preview was open. Edit the shader or select Refresh now to try again.";

// The compiler's first complaint, as "line 12: …" for the author's file.
function firstProblem(log) {
  const found = /ERROR:\s*\d+:(\d+):\s*([^\n]+)/.exec(log);
  if (found && /cannot initialize this type of qualifier/.test(found[2])) {
    return "line " + found[1] + ": an extern can't have a default value there. Remove it, and send the value with shader:send.";
  }
  if (found) return "line " + found[1] + ": " + found[2].trim();
  return log.replace(/^(Vertex|Pixel) preview: /, "").split("\n")[0];
}

// Whether every pixel has the same color, within rounding.
function oneColor(bytes) {
  for (let i = 4; i < bytes.length; i++) {
    if (Math.abs(bytes[i] - bytes[i & 3]) > 1) return false;
  }
  return true;
}

// The first array line that a `tuaProbe = -2` draw marks, or 0.
function outsideLine(bytes) {
  let first = 0;
  for (let i = 0; i < bytes.length; i += 4) {
    const line = bytes[i + 3] === 255 ? bytes[i] + bytes[i + 1] * 256 : 0;
    if (line && (!first || line < first)) first = line;
  }
  return first;
}

// Inputs that are 0 where the shader divides by them.
function zeroDivisors(inputs, playing) {
  return inputs.filter(({ name, divides, value, motion }) => {
    if (!divides || value === undefined || playing && (motion || name === "time")) return false;
    const values = [value].flat();
    const parts = [...divides.parts].map(part => ["xyzw", "rgba", "stpq"].map(set => set.indexOf(part)).find(i => i >= 0));
    return (parts.length ? parts.map(i => values[i]) : values).some(part => part === 0);
  }).map(({ name, divides }) => ({ name, line: divides.line }));
}

// What can make the running game differ from this preview, in plain words.
// WebGL starts variables at 0 and keeps indexes in range; LÖVE does neither.
function pitfalls({ unset = [], zeros = [], outside, tint, screenSize = [] }) {
  return [
    ...unset.map(item => "Line " + item.line + ": " + item.name + " has no starting value. It is 0 here, but can be anything in LÖVE. Write " + item.fix),
    ...zeros.map(item => "Line " + item.line + " divides by " + item.name + ", which is 0. The result can differ between graphics cards."),
    outside && "Line " + outside + " reads past the end of an array. The result can differ between graphics cards.",
    // Often intended, so it says when to leave it alone.
    tint && "Line " + tint.line + ": effect() never uses " + (tint.name ? tint.name + ", the drawing color" : "the drawing color")
      + ", so love.graphics.setColor does nothing. That's fine for a full-screen effect.",
    // A tip, not a fault: the game's value is right as long as it sends it.
    ...screenSize.map(item => "Line " + item.line + ": " + item.name + " holds the screen size, which LÖVE already has as love_ScreenSize.xy."
      + " Write that instead, and remove the shader:send for " + item.name + " from your game."),
  ].filter(Boolean);
}

// How long a thumbnail may lag behind an edit before it says so, in ms.
const PATIENCE = 250;

function createPreviews({ document, graph, send, switchedOff = () => undefined }) {
  // One renderer per GLSL language, created on first use.
  const renderers = new Map();
  let probe;
  let counter = 0;
  // The request in flight and what it was for. Only one at a time.
  let sent;
  let wanted = "";
  let version = -1;
  let frame;
  let clock;
  const scene = defaultScene();
  // The Preview tab: its canvas, status line and target, when visible.
  let panel;

  const spriteImage = () => scene.image || builtinSprite(document, scene.sprite);

  // WebGL 1 gives GLSL 1.00 shaders derivatives, but it repeats only images
  // with power-of-two sides. WebGL 2 repeats any image.
  function apiFor(probe) {
    if (probe.language === "glsl3" || probe.mobile) return "webgl2";
    const repeats = scene.wrap !== "clamp" && [spriteImage(), ...Object.values(scene.images || {})]
      .some(image => image && !(powerOfTwo(image.width) && powerOfTwo(image.height)));
    return repeats && !/\b(dFdx|dFdy|fwidth)\b/.test(probe.pixel) ? "webgl2" : "webgl";
  }

  function ensureRenderer(api) {
    let renderer = renderers.get(api);
    // After a reset the browser may never restore a context. Start a new one.
    if (!renderer || renderer.lost) {
      renderer = new PreviewRenderer(document, api);
      renderer.onChange(() => {
        // A shader that resets the GPU would do it again on the next draw.
        // Wait for an edit or Refresh.
        for (const item of [probe, tuning?.probe, held?.probe]) {
          if (renderer.lost && item?.renderer === renderer && item.entry) item.error = STOPPED;
        }
        schedule();
      });
      renderers.set(api, renderer);
    }
    return renderer;
  }

  function request() {
    sent = { request: ++counter, version, key: wanted };
    send("probe", { documentVersion: version, nodes: wanted ? wanted.split("\n") : [], request: sent.request });
  }

  // A number field being edited. Its literals are read from uniforms by a
  // second program, so every preview follows a drag without compiling. The
  // authored constants stay in the main program: LÖVE compiles those, and
  // drivers can fold them differently from a uniform.
  let tuning;
  // A committed value stays visible until its edited document arrives.
  let held;

  // Prepare a field's literals when it gains focus, before its value changes.
  function tune(ids, field) {
    if (!live || version < 0 || !(panel?.visible || document.querySelector("[data-preview-node]"))) return;
    if (tuning && tuning.field === field && tuning.ids.join("\n") === ids.join("\n")) return;
    tuning = { ids: [...ids], field, values: new Map() };
    requestTuning();
  }

  function requestTuning() {
    Object.assign(tuning, { request: ++counter, version, key: wanted, probe: undefined });
    send("probe", { documentVersion: version, nodes: wanted ? wanted.split("\n") : [], tune: tuning.ids, request: tuning.request });
  }

  // Show a literal's unsaved value; undefined returns to the authored one.
  function adjust(id, value) {
    if (!tuning) return;
    if (Number.isFinite(value)) tuning.values.set(id, value);
    else tuning.values.delete(id);
    schedule();
  }

  // The field is done. Keep a committed value on screen until the edit lands;
  // a rejected edit falls back to the saved value.
  function settle(committed) {
    if (!tuning) return;
    release();
    if (committed && tuning.probe && tuning.values.size) {
      const kept = held = tuning;
      kept.timer = setTimeout(() => {
        if (held !== kept) return;
        held = undefined;
        schedule();
      }, 2000);
    }
    tuning = undefined;
    schedule();
  }

  function release() {
    clearTimeout(held?.timer);
    held = undefined;
  }

  // The edited field's program, once it can draw this document version.
  function adjusted() {
    if (tuning && !tuning.field.isConnected) tuning = undefined;
    for (const item of [tuning, held]) {
      const next = item?.probe;
      if (!next?.entry || next.documentVersion !== version || item.key !== wanted) continue;
      if (!next.literals.some(literal => item.values.has(literal.node))) continue;
      if (!ready(next)) {
        compiling = true;
        continue;
      }
      if (!next.entry.error && !next.renderer.unavailable) return item;
    }
    return undefined;
  }

  // Ask for a probe whenever the document version or the shown values change.
  let cards = new Set();
  // Both ends of the selected stage wire, shown in the Inspector.
  let wire = [];
  // With live updates off, edits keep the last probe until Refresh.
  let live = true;
  // The document is incomplete, so no new probe can come.
  let broken = false;
  function incomplete() {
    broken = true;
    schedule();
  }

  function sync(documentVersion, ids) {
    broken = false;
    cards = new Set(ids);
    const all = new Set([...ids, ...wire]);
    if (panel?.visible && panel.target?.id && !panel.target.final) all.add(panel.target.id);
    const key = [...all].sort().join("\n");
    if (documentVersion !== version || key !== wanted) {
      if (documentVersion !== version) release();
      version = documentVersion;
      wanted = key;
      if (!sent && (live || !probe)) request();
      if (tuning) requestTuning();
    }
    schedule();
  }

  function setWire(ids) {
    if (ids.join("\n") === wire.join("\n")) return;
    wire = ids;
    if (version >= 0) sync(version, cards);
  }

  function setLive(on) {
    live = on;
    release();
    tuning = undefined;
    if (on) refresh();
    else schedule();
  }

  function refresh() {
    if (!sent && (!probe || probe.error || probe.renderer?.lost || probe.documentVersion !== version || probe.key !== wanted)) request();
    schedule();
  }

  function parse(data, key) {
    const tuned = (data.literals || []).map(literal => literal.node);
    return { ...data, serverError: data.error, key, literals: tuned.map((_, i) => ({ ...data.literals[i], node: laneKey(tuned, i) })),
      selectors: new Map((data.selectors || []).map(s => [s.node, s])),
      refusals: new Map((data.refusals || []).map(r => [r.node, r.reason])) };
  }

  function receive(data) {
    if (tuning && data.request === tuning.request) {
      if (!data.stale) {
        tuning.probe = parse(data, tuning.key);
        build(tuning.probe);
        schedule();
      }
      return;
    }
    if (!sent || data.request !== sent.request) return;
    const done = sent;
    sent = undefined;
    // The document or the shown cards changed while this probe was in flight.
    if (live && (done.version !== version || done.key !== wanted)) {
      request();
      return schedule();
    }
    if (data.stale || data.documentVersion !== done.version) return schedule();
    const next = parse(data, done.key);
    const show = () => {
      idle = undefined;
      // A newer edit already asked for its own.
      if (live && next.documentVersion !== version) return;
      probe = next;
      build(probe);
      followCall();
      panel?.onProbe?.(probe.inputs);
      animate();
      schedule();
    };
    // Splits of one shader share a thread. While typing, let the other one
    // show the new text before this one compiles its previews.
    cancelIdleCallback(idle);
    if (probe) idle = requestIdleCallback(show, { timeout: PATIENCE });
    else show();
  }
  let idle;

  // Checked preview defines; TUA_PREVIEW is always added.
  let defines = [];
  // Compile a probe with the current defines.
  function build(probe) {
    if (!probe) return;
    probe.entry = undefined;
    probe.mobile = undefined;
    probe.error = probe.serverError;
    if (probe.error || !probe.pixel) {
      probe.error ||= "This shader has no preview program.";
      return;
    }
    try {
      probe.api = apiFor(probe);
      probe.renderer = ensureRenderer(probe.api);
      probe.entry = probe.renderer.program({
        language: probe.language,
        pixel: withDefines(probe.pixel, defines),
        vertex: withDefines(probe.vertex, defines),
      });
    } catch (error) {
      probe.error = error.message || "The preview program could not be built.";
    }
  }

  // Compile another program, such as a proposed edit. Resolves to its first
  // problem, "" when it compiles, or undefined when that is unknown.
  async function check({ pixel, vertex }) {
    const language = pixel.startsWith("#version 300 es") ? "glsl3" : "glsl1";
    try {
      const renderer = ensureRenderer(language === "glsl3" ? "webgl2" : "webgl");
      const entry = renderer.program({ language, pixel, vertex });
      while (!renderer.settle(entry)) {
        if (renderer.lost) return undefined;
        await new Promise(resolve => setTimeout(resolve, 20));
      }
      return renderer.lost ? undefined : entry.error ? firstProblem(entry.error) : "";
    } catch {
      return undefined;
    }
  }

  // Whether a probe's program finished compiling. Shaders that only desktop
  // LÖVE accepts fail as GLES, and continue with their desktop program.
  // `mobile` then says why the shader won't compile on mobile or web.
  function ready(probe) {
    if (!probe.entry || !probe.renderer.settle(probe.entry)) return !probe.entry;
    if (!probe.entry.error || !probe.desktop || probe.mobile || probe.renderer.unavailable) return true;
    const strict = probe.entry;
    probe.mobile = firstProblem(strict.error);
    try {
      const renderer = ensureRenderer("webgl2");
      const entry = renderer.program({
        language: "glsl3",
        pixel: withDefines(probe.desktop.pixel, defines),
        vertex: withDefines(probe.desktop.vertex, defines),
      });
      Object.assign(probe, { api: "webgl2", renderer, entry });
    } catch {
      // No WebGL 2: the GLES error stays.
      return true;
    }
    return probe.renderer.settle(probe.entry);
  }

  function setDefines(names) {
    defines = [...names];
    build(probe);
    build(tuning?.probe);
    schedule();
  }

  function schedule() {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = undefined;
      draw();
    });
  }

  const moving = () => (probe?.inputs || []).some(input => scene.motions?.[input.name]);

  // Advance the clock only while playing, visible, and read by the program.
  function animate() {
    const needed = scene.playing && (probe?.entry?.time || probe?.entry && moving()) && document.visibilityState === "visible"
      && (panel?.visible || document.querySelector("[data-preview-node]"));
    if (!needed) {
      if (clock) cancelAnimationFrame(clock.frame);
      clock = undefined;
      return;
    }
    if (clock) return;
    clock = { last: performance.now() };
    const tick = now => {
      if (!clock) return;
      scene.time += (now - clock.last) / 1000 * scene.speed;
      clock.last = now;
      panel?.onTime?.(scene.time);
      draw();
      clock.frame = requestAnimationFrame(tick);
    };
    clock.frame = requestAnimationFrame(tick);
  }
  document.addEventListener("visibilitychange", animate);

  // Values inside a helper show one call: the first per pixel (or vertex), or
  // a chosen one. Calls and helpers are graph node ids.
  const callSites = new Map();
  // A call whose helper was opened before its probe arrived.
  let opened;

  // The calls that run a helper, directly or through others. Labels count
  // within one helper, as its picker does.
  const sitesFor = helper => (probe?.sites || []).filter(site => site.helpers.includes(helper))
    .map((site, i) => ({ ...site, label: "Call " + (i + 1) }));

  function callSite(helper) {
    const site = callSites.get(helper) ?? -1;
    return sitesFor(helper).some(item => item.site === site) ? site : -1;
  }

  function setCallSite(helper, site) {
    callSites.set(helper, site);
    panel?.onSite?.();
    schedule();
  }

  // Opening a helper from a call shows that call. Opening it from inside
  // another helper keeps the call that helper is showing.
  function openCall(call, helper, from) {
    opened = { call, helper, from };
    followCall();
  }

  function followCall() {
    if (!opened || !probe || probe.documentVersion !== version) return;
    const { call, helper, from } = opened;
    opened = undefined;
    setCallSite(helper, sitesFor(helper).find(site => site.node === call)?.site ?? (from ? callSite(from) : -1));
  }

  // What a target shows: a selector, or a reason it cannot be shown yet.
  function resolve(target, probe) {
    if (!probe) return broken ? { reason: "Incomplete GLSL. Finish the edit to see a preview." } : { waiting: "Updating…" };
    // Paused: keep showing the last probe, marked out of date.
    const stale = probe.documentVersion !== version;
    if (stale && live && !broken) return { waiting: "Updating…" };
    // A program still compiling keeps the last image, labeled Updating.
    if (!ready(probe)) {
      compiling = true;
      return { waiting: "Updating…" };
    }
    // A probe or renderer failure explains every target, Pixel Color too.
    const failure = probe.error || probe.renderer?.unavailable || probe.entry?.error;
    if (failure) return { reason: failure };
    if (target.final) {
      if (target.final === "vertex" && !probe.entry.uniforms.has("tuaProbeStage")) {
        return { reason: "This shader defines position() more than once. Choose one configuration in GLSL." };
      }
      if (target.final !== "vertex" && probe.entry.texture) {
        return { reason: "This shader draws " + (probe.entry.texture === "ArrayImage" ? "an " : "a ") + probe.entry.texture
          + ". A preview's sprite is one picture, so the result can't be previewed." };
      }
      return { selector: { index: -1 }, stale: stale || broken };
    }
    // An #if block that is off never calculates its values.
    const off = !stale && switchedOff(target.id);
    if (off) return { reason: off };
    const selector = probe.selectors.get(target.id);
    if (selector?.helper) return { selector: { ...selector, site: callSite(selector.helper) }, stale: stale || broken };
    if (!selector && broken) return { reason: "Incomplete GLSL. Finish the edit to see a preview." };
    if (!selector && stale) return { reason: "Live update is off. Refresh to preview this value." };
    if (!selector && sent && !probe.refusals.has(target.id)) return { waiting: "Updating…" };
    const reason = !selector && (probe.refusals.get(target.id) || "This value cannot be previewed yet.");
    return reason ? { reason } : { selector, stale: stale || broken };
  }

  // Vertex values, the Vertex Position card and both ends of a stage wire draw
  // a mesh with room around it for vertices that move.
  const onMesh = (target, selector) => !!target.view || target.final === "vertex" || selector.stage === "vertex";

  // Whether Pixel Color needs the two draws of a shader such as Bloom.
  function passes(target, edit) {
    const { inputs, entry } = edit?.probe || probe;
    return target.final === true && !!inputs?.some(passInput) && entry.uniforms.has("passDirection");
  }

  // Draw a scene; a chosen selector is always one draw.
  const render = (renderer, entry, drawn) => drawn.passes && drawn.selector === -1 ? renderer.drawPasses(entry, drawn) : renderer.draw(entry, drawn);

  // What the renderer needs for one draw of `size` device pixels.
  function sceneFor(target, selector, size, edit) {
    const { inputs, literals } = edit?.probe || probe;
    const image = spriteImage();
    const vertex = onMesh(target, selector);
    const mesh = meshCells(scene.mesh, vertex);
    const edge = vertex ? Math.round(size / 8) : 0;
    const placed = placement([image.width, image.height], scene.quad, scene.size, size - edge * 2);
    const longest = Math.max(placed.width, placed.height);
    const drawn = {
      ...placed, selector: selector.index, channel: CHANNELS[scene.channel] || 0,
      mesh, margin: !vertex ? 0 : scene.size === "fill" ? edge : Math.round(longest / 6),
      stage: selector.stage === "vertex" ? 1 : 0, lines: target.final === "vertex",
      points: target.view === "points" ? Math.max(2, Math.min(longest / 8, longest / mesh * 0.65)) : 0,
      site: selector.site ?? -1,
      canvas: scene.canvas < (edit?.probe || probe).canvases ? scene.canvas : 0,
      signed: scene.signed, range: scene.range, sprite: image, tint: scene.tint,
      blend: scene.blend, filter: scene.filter, wrap: scene.wrap, target: scene.target,
      // A chosen motion for `time` wins over the clock.
      time: scene.playing && !scene.motions?.time ? scene.time : undefined,
      literals: edit && literals.map(literal => [literal.name, edit.values.get(literal.node) ?? literal.value]),
      inputs: (inputs || []).map(input => {
        const motion = scene.motions?.[input.name];
        return { ...input, motion, image: scene.images?.[input.name],
          value: motion ? motionValue(motion, scene.time, input.type) : scene.inputs[input.name] };
      }),
    };
    if (passes(target, edit)) drawn.passes = scene.passes;
    // A sample screen size is the size of this draw. Two-draw effects use
    // half-size canvases.
    const whole = [drawn.width, drawn.height].map(side => drawn.passes ? Math.max(1, Math.floor(side / 2)) : side + drawn.margin * 2);
    for (const input of drawn.inputs) {
      const side = scene.screenInputs?.[input.name];
      if (side) input.value = side === "xy" ? whole : whole[side === "x" ? 0 : 1];
    }
    return drawn;
  }

  // Paint one target into a 2D canvas of `css` pixels. Returns a status.
  function paint(canvas, target, css, edit) {
    const program = edit?.probe || probe;
    const ratio = Math.min(2, window.devicePixelRatio || 1);
    const size = Math.round(css * ratio);
    if (canvas.width !== size) canvas.width = canvas.height = size;
    const context = canvas.getContext("2d");
    const { waiting, reason, selector, stale } = resolve(target, program);
    if (waiting) return { state: "updating", text: waiting };
    if (reason) {
      context.clearRect(0, 0, size, size);
      return { state: "unavailable", text: reason };
    }
    try {
      paintBackground(context, size, size, scene.background, ratio);
      const { renderer } = program;
      const prepared = sceneFor(target, selector, size, edit);
      const drawn = render(renderer, program.entry, prepared);
      const scale = Math.min(size / drawn.width, size / drawn.height);
      renderer.copy(context, drawn, (size - drawn.width * scale) / 2, (size - drawn.height * scale) / 2, scale);
      if (stale) {
        return broken ? { state: "stale", text: "Out of date", title: "The GLSL is incomplete. This is the last complete version." }
          : { state: "stale", text: "Out of date", title: "Live update is off. Refresh to show the latest edit." };
      }
      const chosen = selector.helper && sitesFor(selector.helper).find(item => item.site === selector.site)?.label;
      const call = selector.helper ? chosen || "First call" : "";
      const note = meshNote(meshCells(scene.mesh, onMesh(target, selector)));
      return {
        state: "ready", note, mobile: program.mobile, portable: program.portable, attributes: program.entry.attributes,
        tint: target.final === true ? program.tint : undefined, unset: program.unset, screenSize: program.screenSize, zeros: zeroDivisors(prepared.inputs, scene.playing),
        text: [call, selector.loop ? "First iteration" : ""].filter(Boolean).join(" · "),
        title: [selector.helper ? "Captured inside the helper at " + (chosen ? chosen.toLowerCase() : "its first call per " + selector.stage)
          : selector.loop ? "First loop iteration" : selector.branch ? "Shown where this branch runs" : "", note,
          program.mobile ? "Won't compile on mobile or web, " + program.mobile : ""].filter(Boolean).join(". "),
        branch: selector.branch,
      };
    } catch (error) {
      context.clearRect(0, 0, size, size);
      return { state: "unavailable", text: error.message };
    }
  }

  // Most edits replace a thumbnail within a few frames. Write "Updating…"
  // over it only when that takes longer, so typing does not restyle every card
  // twice.
  const waits = new WeakMap();
  let slow;
  function label(holder, status) {
    const ready = holder.dataset.state === "ready";
    holder.dataset.state = status.state;
    if (status.state !== "updating") waits.delete(holder);
    else if (ready || waits.has(holder)) {
      const now = performance.now();
      if (!waits.has(holder)) waits.set(holder, now);
      if (now - waits.get(holder) < PATIENCE) {
        slow ??= setTimeout(() => {
          slow = undefined;
          schedule();
        }, PATIENCE);
        return;
      }
    }
    holder.title = status.title || (status.state === "unavailable" ? status.text : "");
    let text = holder.querySelector(".node-preview-status");
    if (!status.text) {
      text?.remove();
      return;
    }
    if (!text) {
      text = document.createElement("span");
      text.className = "node-preview-status";
      holder.append(text);
    }
    text.textContent = status.text;
  }

  // Tell the author when Pixel Color has one color everywhere or reads past
  // an array. Reading pixels waits for the GPU, so check once after drawing
  // settles.
  let flat = false;
  let outside = 0;
  let flatTimer;
  function checkFlat(status) {
    clearTimeout(flatTimer);
    if (status.state !== "ready" || scene.playing || tuning || !(panel.target?.final === true || !panel.target)) {
      flat = false;
      outside = 0;
      return;
    }
    flatTimer = setTimeout(() => {
      if (!panel?.visible || scene.playing || tuning || document.visibilityState !== "visible") return;
      const drawn = drawPanel();
      const next = !!drawn && oneColor(drawn.renderer.pixels(drawn.size));
      const checked = drawn?.entry.indexes ? drawPanel({ selector: -2, blend: "alpha" }) : undefined;
      const line = checked ? outsideLine(checked.renderer.pixels(checked.size)) : 0;
      if (next === flat && line === outside) return;
      flat = next;
      outside = line;
      panel.onStatus({ ...status, flat, outside });
    }, 250);
  }

  // Draw the Preview tab's target offscreen, without a background.
  function drawPanel(changes) {
    const target = panel.target || { final: true };
    const edit = adjusted();
    const program = edit?.probe || probe;
    const { selector } = resolve(target, program);
    if (!selector) return undefined;
    const ratio = Math.min(2, window.devicePixelRatio || 1);
    const size = Math.round((panel.size || 256) * ratio);
    const { renderer, entry } = program;
    return { renderer, entry, size: render(renderer, entry, { ...sceneFor(target, selector, size, edit), ...changes }) };
  }

  // Thumbnails outside the view keep their last image and draw again when they
  // scroll back. A large graph keeps many more cards mounted than it shows.
  const offScreen = new WeakSet();
  const watched = new WeakSet();
  const watcher = new IntersectionObserver(entries => {
    let shown = false;
    for (const { target, isIntersecting } of entries) {
      if (!target.isConnected) {
        watcher.unobserve(target);
        watched.delete(target);
      } else if (!isIntersecting) offScreen.add(target);
      else if (offScreen.delete(target)) shown = true;
    }
    if (shown) schedule();
  });

  // Set while a program compiles in parallel; draw polls again next frame.
  let compiling = false;
  function draw() {
    compiling = false;
    const edit = adjusted();
    for (const note of document.querySelectorAll("[data-preview-note]")) note.textContent = meshNote(meshCells(scene.mesh, true));
    for (const holder of document.querySelectorAll("[data-preview-node]")) {
      // The Inspector keeps a stage wire's previews while another tab is open.
      if (!graph.contains(holder) && !holder.getClientRects().length) continue;
      if (!watched.has(holder)) {
        watched.add(holder);
        watcher.observe(holder);
      }
      if (offScreen.has(holder)) continue;
      let canvas = holder.querySelector("canvas");
      if (!canvas) {
        canvas = document.createElement("canvas");
        holder.prepend(canvas);
      }
      const { previewNode: id, previewFinal, previewView: view } = holder.dataset;
      const target = { id, view, final: previewFinal === "vertex" ? "vertex" : previewFinal === "true" };
      label(holder, paint(canvas, target, view ? WIRE : THUMBNAIL, edit));
    }
    if (panel?.visible && panel.canvas) {
      const status = paint(panel.canvas, panel.target || { final: true }, panel.size || 256, edit);
      checkFlat(status);
      panel.onStatus({ ...status, flat, outside });
    }
    if (compiling) schedule();
    // A program that just finished may drive `time`.
    else if (scene.playing && !clock) animate();
  }

  // Scene changes redraw without a new probe; only moving inputs need a clock.
  function setScene(changes) {
    Object.assign(scene, changes);
    for (const item of [probe, tuning?.probe, held?.probe]) {
      if (item?.renderer && item.api !== apiFor(item)) build(item);
    }
    animate();
    schedule();
  }

  function setPanel(next) {
    panel = next && { ...panel, ...next };
    // A new target may need a value the current probe does not include.
    if (version >= 0) sync(version, cards);
    animate();
  }

  return {
    sync, incomplete, setWire, receive, schedule, setScene, setPanel, scene, previewable, setLive, refresh, setDefines, check, tune, adjust, settle,
    sitesFor, callSite, setCallSite, openCall,
    // The sprite's size in pixels, as image:getDimensions() returns it.
    get spriteSize() { const image = spriteImage(); return [image.width, image.height]; },
    get live() { return live; },
    get probe() { return probe; },
    get version() { return version; },
    // Raw RGBA of the Preview tab's target, as a LÖVE Canvas would hold it:
    // no background, no browser color management. Base64 for postMessage.
    capture() {
      const result = panel?.canvas && drawPanel();
      if (!result) return undefined;
      const drawn = result.size;
      const bytes = result.renderer.pixels(drawn);
      let binary = "";
      for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
      return { width: drawn.width, height: drawn.height, data: btoa(binary) };
    },
  };
}

module.exports = { createPreviews, previewable, defaultScene, firstProblem, oneColor, outsideLine, zeroDivisors, pitfalls, meshCells, meshNote, THUMBNAIL };
