"use strict";

// M13D–M13F: manage, build, trace and qualify stage wires in the graph.
// Starts from the linked stage-link sample (`expected`) left by shader-stages.

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const loveCompare = require("../../shader-stages-love");

module.exports = async function stageAuthoring(ctx) {
  const { doc, run, has, click, frames, browser, drag, history, replace, assertSplits, screenshot,
    setName, expected, love } = ctx;
  const modal = "#parameter-dialog[open]";
  const preview = modal + " button.primary";
  const cancel = modal + " .controls button:first-child";
  const reviewed = () => has(modal + " pre");
  const error = () => run('return document.querySelector("#parameter-dialog .parameter-error")?.textContent || ""');
  const wire = ".react-flow__edge.stage-wire";
  const text = selector => run("return document.querySelector(" + JSON.stringify(selector) + ")?.textContent || ''");
  const controlsTab = async () => {
    if (await has("#inspector[hidden]")) await click("#details");
    if (await has("#controls-body[hidden]")) await click("#controls-tab");
  };
  const focus = selector => run(`const el = document.querySelector(${JSON.stringify(selector)});
    if (!el) throw Error("Missing " + ${JSON.stringify(selector)});
    el.focus();`);
  const keys = { Enter: ["Enter", 13, "\r"], Escape: ["Escape", 27], " ": ["Space", 32, " "], ArrowLeft: ["ArrowLeft", 37] };
  const press = async key => {
    const [code, windowsVirtualKeyCode, typed] = keys[key];
    for (const type of ["keyDown", "keyUp"]) {
      await browser.send("Input.dispatchKeyEvent", { type, key, code, windowsVirtualKeyCode,
        ...(type === "keyDown" && typed ? { text: typed } : {}) });
    }
    await frames();
  };
  const pickWire = async name => {
    await run(`const edge = [...document.querySelectorAll(${JSON.stringify(wire)})]
        .find(e => e.textContent.includes(${JSON.stringify(name)}));
      if (!edge) throw Error("Missing stage wire ${name}");
      (edge.querySelector(".react-flow__edge-interaction") || edge.querySelector("path"))
        .dispatchEvent(new MouseEvent("click", { bubbles: true }));`);
    await waitFor(() => has('[data-stage-wire="' + name + '"]'), "inspect stage wire " + name);
  };
  const choose = (label, match) => run(`const select = document.querySelector('[aria-label="${label}"]');
    const option = [...select.options].find(o => o.value === ${JSON.stringify(match)} || o.text.includes(${JSON.stringify(match)}));
    if (!option) throw Error("No ${label} option " + ${JSON.stringify(match)} + ": " + [...select.options].map(o => o.text).join(" | "));
    select.value = option.value;
    select.dispatchEvent(new Event("change"));`);
  const options = label => run(`return [...document.querySelector('[aria-label="${label}"]').options].map(o => o.text)`);
  const geometry = () => run(`return {
    nodes: [...document.querySelectorAll(".react-flow__node")].map(el => el.dataset.id + "@" + el.style.transform).sort(),
    selected: [...document.querySelectorAll('.node[aria-pressed="true"]')].map(el => el.dataset.node),
    regions: [...document.querySelectorAll(".stage-region")].map(el => el.dataset.stage + "@" + el.getAttribute("style")),
  }`);
  const codePreview = async name => {
    await click('[data-preview-stage-wire="' + name + '"]');
    await waitFor(async () => (await text(".code-card .code-header strong")) === "Stage wire · " + name, "stage preview " + name);
    return run('return [...document.querySelectorAll(".stage-preview-part pre")].map(el => el.textContent)');
  };
  const closePreview = () => click('.code-card [aria-label="Remove preview"]');
  // The toast's kind and the one icon CSS shows for it.
  const toastKind = () => run(`const toast = document.querySelector("#toast");
    const icon = [...toast.querySelectorAll("svg[data-icon]")].find(svg => getComputedStyle(svg).display !== "none");
    return [toast.dataset.kind, icon?.dataset.icon];`);
  // Layout and theme changes can pause the webview's animation frames briefly.
  const settle = async label => {
    for (let attempt = 0; ; attempt++) {
      try {
        await waitFor(() => run('return document.visibilityState === "visible"'), label, 20000);
        await frames();
        return;
      } catch (error) {
        if (attempt === 4) throw error;
      }
    }
  };

  // The package check saves this graph-authored stage link (see the plan).
  if (process.env.TUA_TEST_STAGE_OUTPUT) await fs.writeFile(process.env.TUA_TEST_STAGE_OUTPUT, expected);

  // M13F · A reversed drag leaves positions, selection and GLSL unchanged.
  assertSplits(expected);
  await click('.node[data-label="float blue = 0.250;"] strong');
  const pixelOut = '.node[data-label="vec2 band = meshUV;"] .source[data-handleid="x"]';
  const vertexIn = '.target[data-input="0.73"]';
  await waitFor(async () => await has(pixelOut) && await has(vertexIn), "pixel output and vertex input");
  const steady = await geometry();
  await drag(pixelOut, vertexIn, false, async () => {
    assert(!await has(vertexIn + ".compatible"), "reversed Pixel → Vertex is not offered");
  });
  await frames();
  assert(!await has(modal));
  assert.deepEqual(await geometry(), steady, "rejected drag keeps positions and selection");
  assertSplits(expected);
  console.log("SHADER_STAGE_REJECT passed reversed drag with unchanged positions, selection and GLSL");

  // M13F · Keyboard-only: mark a vertex component, finish on a pixel input,
  // review and apply without the pointer. This adds a second stage wire.
  const component = '.node[data-kind="binary_expression"][data-label*=" + vec2("] .source[data-handleid="y"]';
  await focus(component);
  await press("Enter");
  await waitFor(() => has("#wire-menu[open]"), "connection menu by keyboard");
  assert.match(await text("#wire-menu[open]"), /Vertex stage/);
  assert.match(await text("#wire-menu[open] .stage-picker-hint"), /interpolated through a varying/);
  await focus("#wire-menu[open] > button:last-child");
  await press("Enter");
  await waitFor(() => has("#marked-output:not([hidden])"), "mark vertex output by keyboard");
  await focus('.target[data-input="0.250"]');
  await press(" ");
  await waitFor(reviewed, "keyboard stage preview");
  assert.deepEqual(await run('return [...document.querySelectorAll("#parameter-dialog pre")].map(el => el.textContent)'),
    ["varying float meshValue;", "meshValue = gradient.y;", "0.250 → meshValue"]);
  await frames();
  assert(await run("return document.activeElement === document.querySelector(" + JSON.stringify(preview) + ")"),
    "review keeps keyboard focus on Apply");
  assert(await run("return document.querySelector(" + JSON.stringify(preview) + ").getClientRects().length > 0"),
    "stage review is visible when started with the side panel closed");
  await press("Enter");
  const twoLinks = expected.replace("varying vec2 meshUV;", "varying float meshValue;\r\nvarying vec2 meshUV;")
    .replace("meshUV = gradient;", "meshUV = gradient;\r\n    meshValue = gradient.y;")
    .replace("float blue = 0.250;", "float blue = meshValue;");
  await waitFor(() => doc.getText() === twoLinks, "keyboard stage wire applied");
  await waitFor(async () => await run("return document.querySelectorAll(" + JSON.stringify(wire) + ").length") === 2,
    "two simultaneous stage wires");
  assertSplits(twoLinks);
  // Arrow keys follow the stage wire upstream and name the destination stage.
  await click('.node[data-label="vec2 band = meshUV;"] strong');
  await focus('.node[data-label="vec2 band = meshUV;"]');
  await click("#toast-close");
  const header = () => run('return document.querySelector("header").getBoundingClientRect().height');
  const toolbarHeight = await header();
  await focus('.node[data-label="vec2 band = meshUV;"]');
  await press("ArrowLeft");
  await waitFor(async () => /^Vertex stage · /.test(await text("#toast-text")), "announce the vertex stage");
  assert(await has('.node[data-stage="vertex"][aria-pressed="true"]'));
  // Messages are a toast over the bottom of the canvas. They never move the toolbar.
  assert.equal(await header(), toolbarHeight, "a message keeps the toolbar height");
  assert(await run(`const toast = document.querySelector("#toast").getBoundingClientRect();
    const canvas = document.querySelector("#viewport").getBoundingClientRect();
    return document.querySelector("#toast").dataset.open === "true" && toast.bottom <= canvas.bottom
      && toast.top > canvas.top + canvas.height / 2;`), "the toast sits at the bottom of the canvas");
  assert.deepEqual(await toastKind(), ["info", "info"], "navigation is an info toast with its icon");
  assert(await run(`const box = document.querySelector("#toast-text").getBoundingClientRect();
    const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    const close = document.querySelector("#toast-close").getBoundingClientRect();
    return !document.querySelector("#toast").contains(hit)
      && document.querySelector("#toast-close").contains(document.elementFromPoint(close.left + close.width / 2, close.top + close.height / 2));`),
  "the toast lets clicks reach the canvas; only × is clickable");
  await screenshot("toast");
  await click("#toast-close");
  assert.equal(await run('return document.querySelector("#toast").dataset.open'), "false");
  console.log("SHADER_STAGE_KEYBOARD passed mark, finish, review, apply and stage navigation without the pointer");

  // M13F · Code Preview traces each of the simultaneous links.
  await controlsTab();
  await focus('[data-select-wire="meshValue"]');
  await press("Enter");
  await waitFor(() => has('[data-stage-wire="meshValue"]'), "select stage wire from Controls by keyboard");
  let parts = await codePreview("meshValue");
  assert.deepEqual(parts, ["meshValue = gradient.y;", "varying float meshValue;", "float blue = meshValue;"]);
  assert.match(await text(".code-card"), /Interpolated · not recomputed per pixel/);
  assert.equal(await text(".code-card .code-header span"), "float");
  await pickWire("meshUV");
  parts = await codePreview("meshUV");
  assert.deepEqual(parts, ["meshUV = gradient;", "varying vec2 meshUV;", "vec2 band = meshUV;"]);
  // A completed action is a success toast with its own icon and color.
  await run('[...document.querySelectorAll(".stage-preview button")].find(b => b.textContent === "Copy Snippet").click()');
  await waitFor(async () => (await text("#toast-text")) === "Snippet copied", "copy the stage snippet");
  assert.deepEqual(await toastKind(), ["success", "success"]);
  assert(await run(`const toast = getComputedStyle(document.querySelector("#toast"));
    return toast.borderLeftColor !== getComputedStyle(document.querySelector("#toast-close")).color;`),
  "the success accent is colored");
  await screenshot("toast-success");
  await click('.stage-preview-part:first-child .stage-preview-head button');
  await waitFor(() => {
    const editor = vscode.window.visibleTextEditors.find(e => e.document === doc);
    return editor && doc.getText(editor.selection).startsWith("meshUV = gradient");
  }, "open the vertex write from Code Preview");
  await screenshot("stage-preview");
  await closePreview();
  console.log("SHADER_STAGE_TRACE passed Code Preview of two simultaneous wires and source navigation");

  // M13F · Validator diagnostics appear at the stage endpoint.
  const invalid = twoLinks.replace("float blue = meshValue;", "float blue = meshValue + vec2(1.0);");
  await replace(doc, twoLinks, invalid);
  await controlsTab();
  await waitFor(() => has('[data-varying="meshValue"] .varying-diagnostics li'), "validator diagnostic at pixel read", 20000);
  const diagnostic = await text('[data-varying="meshValue"] .varying-diagnostics li');
  assert.match(diagnostic, /L\d+/);
  await click('[data-varying="meshValue"] .varying-diagnostics button');
  await waitFor(() => vscode.window.visibleTextEditors.some(e => e.document === doc
    && doc.lineAt(e.selection.start.line).text.includes("float blue")), "navigate to diagnostic endpoint");
  await replace(doc, invalid, twoLinks);
  await waitFor(async () => !await has(".varying-diagnostics li"), "diagnostic clears");
  console.log("SHADER_STAGE_DIAGNOSTICS passed endpoint diagnostic and source navigation");

  // M13D/F · Follow endpoints from folded and focused stages.
  await pickWire("meshUV");
  await click('[aria-label="Collapse Vertex"]');
  await waitFor(async () => !await has('.node[data-stage="vertex"]'), "fold vertex before follow");
  await click('[data-stage-wire="meshUV"] [data-follow="writes"]');
  await waitFor(() => has('.node[data-stage="vertex"][aria-pressed="true"]'), "follow write unfolds vertex");
  await pickWire("meshUV");
  await click('[aria-label="Collapse Pixel"]');
  await waitFor(async () => !await has('.node[data-stage="pixel"]'), "fold pixel before follow");
  await click('[data-stage-wire="meshUV"] [data-follow="reads"]');
  await waitFor(() => has('.node[data-stage="pixel"][aria-pressed="true"]'), "follow read unfolds pixel");
  await click('[aria-label="Focus Pixel"]');
  await waitFor(() => has('[aria-label="Show both stages"]'), "focus pixel");
  await controlsTab();
  await click('[data-select-wire="meshUV"]');
  await waitFor(async () => await has('[data-stage-wire="meshUV"]') && await has('.stage-region[data-stage="vertex"]'),
    "select wire from a focused stage restores both");
  assertSplits(twoLinks);
  console.log("SHADER_STAGE_FOLDED passed follow from folded stages and selection from a focused stage");

  // M13F · Narrow split keeps the stage wire Inspector reachable.
  const layout = await vscode.commands.executeCommand("vscode.getEditorLayout");
  // Source navigation may have opened another split. Keep every group open
  // (closing one would dispose the graph) and narrow only the graph's group.
  const groups = vscode.window.tabGroups.all;
  const graphGroup = groups.findIndex(group => group.tabs.some(tab => tab.input?.viewType === "tua.shaderGraph"
    && tab.input.uri.toString() === doc.uri.toString()));
  assert(graphGroup >= 0 && layout.groups.length === groups.length, JSON.stringify(layout));
  try {
    await vscode.commands.executeCommand("vscode.setEditorLayout", { orientation: layout.orientation,
      groups: groups.map((_, i) => ({ size: i === graphGroup ? 0.26 : 0.74 / (groups.length - 1) })) });
    await settle("narrow split");
    await waitFor(() => run("return innerWidth <= 670"), "narrow graph split");
    await pickWire("meshUV");
    assert(await run(`const body = document.querySelector("#inspector-body");
      const card = body.querySelector("[data-stage-wire]").getBoundingClientRect();
      return body.scrollWidth <= body.clientWidth + 1 && card.width > 0 && card.right <= innerWidth;`),
    "stage wire Inspector fits a narrow split");
  } finally {
    await vscode.commands.executeCommand("vscode.setEditorLayout", layout);
    await settle("restore editor layout");
  }
  console.log("SHADER_STAGE_NARROW passed Inspector layout in a narrow split");


  // Return to one link for the management sequence.
  await replace(doc, twoLinks, expected);
  await waitFor(async () => await run("return document.querySelectorAll(" + JSON.stringify(wire) + ").length") === 1,
    "return to one stage wire");
  assertSplits(expected);

  // M13D · Change the producer, then undo exactly.
  await controlsTab();
  await waitFor(() => has('[data-change-producer="meshUV"]'), "producer action");
  await click('[data-change-producer="meshUV"]');
  await choose("Vertex producer", "pos.xy");
  await click(preview);
  await waitFor(reviewed, "preview producer change");
  assert.match(await text(modal), /meshUV = gradient; → meshUV = pos\.xy;/);
  await click(preview);
  const produced = expected.replace("meshUV = gradient;", "meshUV = pos.xy;");
  await waitFor(() => doc.getText() === produced, "change producer");
  assertSplits(produced);
  await history("undo");
  await waitFor(() => doc.getText() === expected, "undo producer change");
  assertSplits(expected);

  // M13D · Rename: refuse a shadowing name, cancel a preview, and drop a stale one.
  await waitFor(() => has('[data-rename-varying="meshUV"]'), "rename action");
  await click('[data-rename-varying="meshUV"]');
  await setName("band");
  await click(preview);
  await waitFor(async () => (await error()).length > 0, "refuse a name already in use");
  assertSplits(expected);
  await setName("sharedUV");
  await click(preview);
  await waitFor(reviewed, "preview rename");
  // Background webviews render few frames, so finish the fade before capturing.
  await run('document.getAnimations().forEach(animation => animation.finish())');
  await screenshot("dialog");
  await click(cancel);
  assert(!await has(modal));
  assertSplits(expected);
  // Escape from the focused Apply button also cancels without an edit.
  await click('[data-rename-varying="meshUV"]');
  await setName("sharedUV");
  await click(preview);
  await waitFor(reviewed, "preview rename for Escape");
  await focus(preview);
  await press("Escape");
  await waitFor(async () => !await has(modal), "Escape closes the review");
  assertSplits(expected);
  await click('[data-rename-varying="meshUV"]');
  await setName("sharedUV");
  await click(preview);
  await waitFor(reviewed, "preview rename again");
  const stale = expected.replace("0.250", "0.2500");
  await replace(doc, expected, stale);
  await waitFor(async () => !await has(modal), "stale rename preview closes");
  assertSplits(stale);
  await replace(doc, stale, expected);
  await waitFor(() => has('[data-rename-varying="meshUV"]'), "rename action after stale edit");
  console.log("SHADER_STAGE_MANAGE_GUARDS passed shadowing refusal, Cancel, Escape and stale preview");

  // M13D · Reuse an equivalent varying for a second consumer.
  const twoConsumers = expected.replace("vec2 band = meshUV;", "vec2 band = meshUV; // keep comment\r\n    vec2 other = uv;")
    .replace("return vec4(band,", "return vec4(band + other,");
  await replace(doc, expected, twoConsumers);
  await waitFor(() => has(".node[data-label=\"vec2 other = uv;\"]"), "second consumer");
  await controlsTab();
  await click("[data-pass-value]");
  await choose("Vertex value", "gradient");
  await choose("Pixel input", "other = uv");
  await waitFor(() => run('return !document.querySelector(\'[aria-label="Varying mode"]\').hidden'), "offer reuse");
  await choose("Varying mode", "meshUV");
  await click(preview);
  await waitFor(reviewed, "preview varying reuse");
  await click(preview);
  const reused = twoConsumers.replace("vec2 other = uv;", "vec2 other = meshUV;");
  await waitFor(() => doc.getText() === reused, "reuse meshUV for a second consumer");
  assertSplits(reused);
  await waitFor(async () => await run("return document.querySelectorAll(" + JSON.stringify(wire) + ").length") === 2,
    "one varying, two drawn consumers");

  // M13D · Rename updates the declaration, write and both reads, with exact undo and redo.
  await click('[data-rename-varying="meshUV"]');
  await setName("sharedUV");
  await click(preview);
  await waitFor(reviewed, "preview varying rename");
  await click(preview);
  const renamed = reused.replaceAll("meshUV", "sharedUV");
  await waitFor(() => doc.getText() === renamed, "rename both reads");
  assertSplits(renamed);
  await history("undo");
  await waitFor(() => doc.getText() === reused, "undo varying rename");
  assertSplits(reused);
  await history("redo");
  await waitFor(() => doc.getText() === renamed, "redo varying rename");
  assertSplits(renamed);

  // M13D · Replace one read, refuse an implicit cast, then remove only once unused.
  await pickWire("sharedUV");
  await click('[data-stage-wire="sharedUV"] [data-replace-read]');
  await run('document.querySelector("#parameter-dialog input").value = "0.5";');
  await click(preview);
  await waitFor(async () => /exactly the varying type/.test(await error()), "refuse a float for a vec2 read");
  assertSplits(renamed);
  await run('document.querySelector("#parameter-dialog input").value = "uv";');
  await click(preview);
  await waitFor(reviewed, "preview single read replace");
  await click(preview);
  const oneRead = renamed.replace("vec2 band = sharedUV;", "vec2 band = uv;");
  await waitFor(() => doc.getText() === oneRead, "replace only the first read");
  assertSplits(oneRead);
  await controlsTab();
  await waitFor(() => run(`return document.querySelectorAll('#controls-body [data-varying="sharedUV"] [data-replace-read]').length === 1
    && document.querySelector("#controls-body [data-remove-varying=sharedUV]").disabled`), "refuse removal while a read remains");
  await click('#controls-body [data-varying="sharedUV"] [data-replace-read]');
  await run('document.querySelector("#parameter-dialog input").value = "vec2(0.0)";');
  await click(preview);
  await waitFor(reviewed, "preview final read replace");
  await click(preview);
  const unused = oneRead.replace("vec2 other = sharedUV;", "vec2 other = vec2(0.0);");
  await waitFor(() => doc.getText() === unused, "replace the final read");
  await waitFor(() => run('return document.querySelector("#controls-body [data-remove-varying=sharedUV]")?.disabled === false'),
    "enable removal once unused");
  await click('#controls-body [data-remove-varying="sharedUV"]');
  await waitFor(reviewed, "confirm removal");
  assert.equal(await text(preview), "Remove varying");
  await click(cancel);
  assertSplits(unused);
  await click('#controls-body [data-remove-varying="sharedUV"]');
  await waitFor(reviewed, "confirm removal again");
  await click(preview);
  const removed = unused.replace("varying vec2 sharedUV;\r\n", "").replace("    sharedUV = gradient;\r\n", "");
  await waitFor(() => doc.getText() === removed, "remove unused declaration and write");
  assert(removed.includes("// keep comment"));
  assertSplits(removed);
  await history("undo");
  await waitFor(() => doc.getText() === unused, "undo removal");
  assertSplits(unused);
  await history("redo");
  await waitFor(() => doc.getText() === removed, "redo removal");
  assertSplits(removed);
  console.log("SHADER_STAGE_MANAGE passed producer, reuse, rename, single replace, cast refusal, confirmed removal and exact undo/redo");

  // M13E · Start pixel-only, add the vertex entry from the palette and rebuild the link.
  const pixelOnly = [
    "// Pixel-only start for the stage-link sample.",
    "#ifdef PIXEL",
    "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)",
    "{",
    "    vec2 band = uv;",
    "    float blue = 0.25;",
    "    return vec4(band, blue, 1.0) * color;",
    "}",
    "#endif",
    "",
  ].join("\r\n");
  await replace(doc, removed, pixelOnly);
  await waitFor(() => has("[data-add-vertex-stage]"), "offer a vertex stage on a pixel-only shader");
  if (await has("#palette[hidden]")) await click("#show-palette");
  await run(`const search = document.querySelector("#search-nodes");
    search.value = "Vertex Output";
    search.dispatchEvent(new Event("input", { bubbles: true }));`);
  await waitFor(() => has('#palette-items [data-item="vertexOutput"]'), "vertex output in the palette");
  await click('#palette-items [data-item="vertexOutput"]');
  await waitFor(reviewed, "preview the standard vertex entry");
  assert.match(await text(modal), /return transform \* pos;/);
  assertSplits(pixelOnly);
  await click(preview);
  const standard = pixelOnly.replace("#ifdef PIXEL", "#ifdef VERTEX\r\nvec4 position(mat4 transform, vec4 pos)\r\n{\r\n"
    + "    return transform * pos;\r\n}\r\n#endif\r\n\r\n#ifdef PIXEL");
  await waitFor(() => doc.getText() === standard, "insert the standard vertex entry");
  assertSplits(standard);
  await waitFor(() => has('.stage-region[data-stage="vertex"]'), "both stage regions");
  await controlsTab();
  await waitFor(() => has("[data-pass-value]"), "pass value after adding the vertex stage");
  await click("[data-pass-value]");
  await choose("Vertex value", "pos.xy");
  await choose("Pixel input", "band = uv");
  await setName("meshUV");
  await click(preview);
  await waitFor(reviewed, "preview the rebuilt stage link");
  assert.deepEqual(await run('return [...document.querySelectorAll("#parameter-dialog pre")].map(el => el.textContent)'),
    ["varying vec2 meshUV;", "meshUV = pos.xy;", "uv → meshUV"]);
  await click(preview);
  const rebuilt = standard.replace("#ifdef VERTEX", "varying vec2 meshUV;\r\n#ifdef VERTEX")
    .replace("    return transform * pos;", "    meshUV = pos.xy;\r\n    return transform * pos;")
    .replace("vec2 band = uv;", "vec2 band = meshUV;");
  await waitFor(() => doc.getText() === rebuilt, "rebuild the stage link through the graph");
  await waitFor(async () => /Interpolated across stages · pos\.xy/.test(await text('#controls-body [data-varying="meshUV"]')),
    "trace the rebuilt route");
  assert(await has('#controls-body [data-change-producer="meshUV"]'), "the rebuilt route can change producer");
  assertSplits(rebuilt);

  // M13E · vec3, vec4 and an explicit component, each compared with hand-written GLSL.
  const typed = [
    "#ifdef VERTEX",
    "vec4 position(mat4 transform, vec4 pos)",
    "{",
    "    vec3 tint = vec3(VertexTexCoord.x, VertexTexCoord.y, 0.6);",
    "    vec4 rgba = vec4(VertexTexCoord.y, 0.35, VertexTexCoord.x, 0.8);",
    "    return transform * pos;",
    "}",
    "#endif",
    "",
    "#ifdef PIXEL",
    "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)",
    "{",
    "    vec3 col = vec3(0.0);",
    "    vec4 glow = vec4(0.0);",
    "    float alpha = 1.0;",
    "    return vec4(col, alpha) * 0.5 + glow * 0.5;",
    "}",
    "#endif",
    "",
  ].join("\r\n");
  await replace(doc, rebuilt, typed);
  await waitFor(async () => await has("[data-pass-value]") && !await has('#controls-body [data-varying="meshUV"]'),
    "refresh Controls for vector types");
  const link = async (from, to, name) => {
    await click("[data-pass-value]");
    await choose("Vertex value", from);
    await choose("Pixel input", to);
    await setName(name);
    await click(preview);
    await waitFor(reviewed, "preview " + name);
    await click(preview);
    await waitFor(() => doc.getText().includes("varying ") && doc.getText().includes(name + " = " + from + ";"), "apply " + name);
    await waitFor(() => has('[data-varying="' + name + '"]'), "list " + name);
  };
  await click("[data-pass-value]");
  await choose("Vertex value", "tint");
  const vec3Inputs = (await options("Pixel input")).map(o => o.split(" · ")[1]);
  assert(vec3Inputs.includes("col = vec3(0.0)") && vec3Inputs.every(o => o.startsWith("col")),
    "a vec3 producer only offers vec3 inputs: " + vec3Inputs.join(" | "));
  await click(cancel);
  await link("tint", "col = vec3(0.0)", "meshTint");
  await link("rgba", "glow = vec4(0.0)", "meshGlow");
  await link("rgba.a", "alpha = 1.0", "meshAlpha");
  const typedLinked = doc.getText();
  assert.match(typedLinked, /varying vec3 meshTint;/);
  assert.match(typedLinked, /varying vec4 meshGlow;/);
  assert.match(typedLinked, /varying float meshAlpha;/);
  assert.match(typedLinked, /vec3 col = meshTint;/);
  assert.match(typedLinked, /vec4 glow = meshGlow;/);
  assert.match(typedLinked, /float alpha = meshAlpha;/);
  await waitFor(async () => await run("return document.querySelectorAll(" + JSON.stringify(wire) + ").length") === 3,
    "three typed stage wires");
  if (love) {
    loveCompare.compare(love, [
      {
        name: "rebuilt",
        actual: rebuilt,
        reference: `
varying float px;
varying float py;
#ifdef VERTEX
vec4 position(mat4 m, vec4 p) {
    px = p.x;
    py = p.y;
    return m * p;
}
#endif
#ifdef PIXEL
vec4 effect(vec4 c, Image t, vec2 uv, vec2 s) {
    return vec4(px, py, 0.25, 1.0) * c;
}
#endif
`,
      },
      {
        name: "vectors",
        actual: typedLinked,
        reference: `
varying float t0;
varying float t1;
varying float r0;
varying float r2;
#ifdef VERTEX
vec4 position(mat4 m, vec4 p) {
    t0 = VertexTexCoord.x;
    t1 = VertexTexCoord.y;
    r0 = VertexTexCoord.y;
    r2 = VertexTexCoord.x;
    return m * p;
}
#endif
#ifdef PIXEL
vec4 effect(vec4 c, Image t, vec2 uv, vec2 s) {
    vec3 col = vec3(t0, t1, 0.6);
    vec4 glow = vec4(r0, 0.35, r2, 0.8);
    return vec4(col, 0.8) * 0.5 + glow * 0.5;
}
#endif
`,
      },
    ]);
  }
  console.log("SHADER_STAGE_BUILD passed pixel-only palette vertex entry, rebuilt link, vec3/vec4/component wires and LÖVE comparison");

  // M13F · High contrast keeps the dashed stage wire distinct from the canvas.
  const settings = vscode.workspace.getConfiguration("workbench");
  const theme = settings.inspect("colorTheme").globalValue;
  try {
    await settings.update("colorTheme", "Default High Contrast", vscode.ConfigurationTarget.Global);
    await settle("high contrast theme");
    await waitFor(() => run('return document.body.classList.contains("vscode-high-contrast")'), "high contrast theme");
    const contrast = await run(`
      const pixel = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
      const paint = color => {
        pixel.clearRect(0, 0, 1, 1);
        pixel.fillStyle = color;
        pixel.fillRect(0, 0, 1, 1);
        return [...pixel.getImageData(0, 0, 1, 1).data].slice(0, 3);
      };
      const lum = rgb => {
        const [r, g, b] = rgb.map(v => v / 255).map(v => v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
        return r * 0.2126 + g * 0.7152 + b * 0.0722;
      };
      const path = getComputedStyle(document.querySelector("${wire} .react-flow__edge-path"));
      const a = lum(paint(path.stroke));
      const b = lum(paint(getComputedStyle(document.querySelector(".react-flow")).backgroundColor));
      return { ratio: (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05), dash: path.strokeDasharray };`);
    assert(contrast.ratio >= 3, JSON.stringify(contrast));
    assert.notEqual(contrast.dash, "none");
  } finally {
    await settings.update("colorTheme", theme, vscode.ConfigurationTarget.Global);
    await waitFor(() => run('return !document.body.classList.contains("vscode-high-contrast")'), "restore theme", 20000);
    await settle("restore theme");
  }
  console.log("SHADER_STAGE_CONTRAST passed dashed stage wire contrast in high contrast");
  return typedLinked;
};
