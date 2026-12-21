"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const vscode = require("vscode");
const { waitFor } = require("../../webview/cdp");
const textHistory = require("./text-history");

// Rebuild the independent preset-layers example using public UI controls.
// Strings are wires, numbers/tuples are field edits. The last column opts
// into a named result. No shader text or server proposals enter this path.
const steps = [
  ["uv", "textureCoords"],
  ["center", "vec2Constant", { x: 0.5, y: 0.795 }, true],
  ["p", "subtractVec2", { a: "uv", b: [0.5, 0.39] }, true],
  ["offset", "subtract", { a: "uv.y", b: 0.64 }],
  ["stretch", "multiply", { a: "offset", b: 1.55 }],
  ["mirror", "subtract", { a: 0.25, b: "stretch" }],
  ["reflected", "combine2", { x: "p.x", y: "mirror" }, true],
  ["skyScale", "scaleVec2", { xy: "p", scale: 0.22 }],
  ["skyUV", "addVec2", { a: "center", b: "skyScale" }],
  ["sky", "sample:wave", { uv: "skyUV", strength: 0.0006, frequency: 16, speed: 0.12 }, true],
  ["waterScale", "scaleVec2", { xy: "reflected", scale: 0.22 }],
  ["waterUV", "addVec2", { a: "center", b: "waterScale" }],
  ["reflection", "sample:wave", { uv: "waterUV", strength: 0.006, frequency: 180, speed: 0.015 }, true],
  ["radius", "lengthVec2", { xy: "p" }],
  ["edge", "smoothstep", { edge0: 0.336, edge1: 0.34, x: "radius" }],
  ["sun", "oneMinus", { val: "edge" }, true],
  ["gradient", "smoothstep", { edge1: 0.72, x: "uv.y" }],
  ["dusk", "lerpVec3", { a: [0.08, 0.05, 0.22], b: [0.96, 0.35, 0.34], t: "gradient" }, true],
  ["disk", "lerpVec3", { a: [1, 0.93, 0.68], b: [1, 0.35, 0.16], t: "uv.y" }, true],
  ["backdrop", "lerpVec3", { a: "dusk", b: "disk", t: "sun" }, true],
  ["px", "abs", { x: "p.x" }],
  ["py", "abs", { x: "p.y" }],
  ["bounds", "max", { a: "px", b: "py" }],
  ["outside", "step", { edge: 0.29, x: "bounds" }],
  ["crop", "oneMinus", { val: "outside" }, true],
  ["skyAlpha", "multiply", { a: "sky.a", b: "crop" }],
  ["above", "lerpVec3", { a: "backdrop", b: "sky.rgb", t: "skyAlpha" }, true],
  ["frequency", "multiply", { a: "uv.y", b: 152 }],
  ["clock", "multiply", { a: "time", b: 2 }],
  ["phase", "subtract", { a: "frequency", b: "clock" }],
  ["oscillator", "sin", { angle: "phase" }],
  ["ripple", "multiply", { a: 0.012, b: "oscillator" }, true],
  ["rippleX", "add", { a: "p.x", b: "ripple" }],
  ["pathUV", "combine2", { x: "rippleX", y: "reflected.y" }],
  ["distance", "lengthVec2", { xy: "pathUV" }],
  ["shore", "smoothstep", { edge0: 0.33, edge1: 0.35, x: "distance" }],
  ["path", "oneMinus", { val: "shore" }, true],
  ["lake", "lerpVec3", { a: [0.12, 0.1, 0.35], b: [0.94, 0.37, 0.4], t: "path" }, true],
  ["rx", "abs", { x: "reflected.x" }],
  ["ry", "abs", { x: "reflected.y" }],
  ["extent", "max", { a: "rx", b: "ry" }],
  ["clip", "step", { edge: 0.27, x: "extent" }],
  ["surface", "oneMinus", { val: "clip" }, true],
  ["blue", "multiplyVec3", { a: "reflection.rgb", b: [0.8, 0.75, 1] }],
  ["alpha", "multiply", { a: "reflection.a", b: "surface" }],
  ["water", "lerpVec3", { a: "lake", b: "blue", t: "alpha" }, true],
  ["depth", "smoothstep", { edge0: 0.51, x: "uv.y" }],
  ["below", "lerpVec3", { a: "water", b: [0.02, 0.04, 0.17], t: "depth" }, true],
  ["waterline", "smoothstep", { edge0: 0.637, edge1: 0.643, x: "uv.y" }],
  ["scene", "lerpVec3", { a: "above", b: "below", t: "waterline" }],
  ["color", "rgba", { rgb: "scene" }],
  ["tint", "vertexColor"],
  ["final", "multiplyVec4", { a: "color", b: "tint" }],
];

// Run one card at a time in the webview. Wait for the shared document
// controller to echo each edit before beginning the next interaction.
async function buildCard([key, operation, inputs = {}, named], ids) {
  const query = selector => document.querySelector(selector);
  const all = selector => [...document.querySelectorAll(selector)];
  const until = async (check, label) => {
    const end = performance.now() + 3500;
    while (!check()) {
      if (performance.now() >= end) throw Error(key + " · " + label + " · " + query("#status").textContent);
      await new Promise(resolve => requestAnimationFrame(resolve));
    }
  };
  if (query("#palette").hidden) query("#show-palette").click();
  // The palette opens on Nodes; the scene uses effect presets too.
  query('[data-filter="all"]').click();
  const row = query('[data-item="' + operation + '"]');
  if (!row) throw Error("Palette entry missing for " + operation);
  row.closest("details").open = true;
  const seen = new Set(Object.values(ids));
  if (key === "uv") {
    // Drag the first card to exposed blank canvas with pointer events. This
    // function runs in the webview, so it cannot share the suite helpers.
    const bounds = query(".react-flow__pane").getBoundingClientRect();
    const spot = [[0.2, 0.35], [0.5, 0.5], [0.7, 0.35], [0.6, 0.7]]
      .map(([fx, fy]) => [Math.round(bounds.x + bounds.width * fx), Math.round(bounds.y + bounds.height * fy)])
      .find(([x, y]) => document.elementFromPoint(x, y)?.matches(".react-flow__pane"));
    if (!spot) throw Error("No blank canvas for " + operation);
    const start = row.getBoundingClientRect();
    const fire = (type, [x, y]) => row.dispatchEvent(new PointerEvent(type, {
      bubbles: true, pointerId: 1, pointerType: "mouse", button: 0,
      buttons: type === "pointerup" ? 0 : 1, clientX: x, clientY: y,
    }));
    fire("pointerdown", [start.left + 6, start.top + 6]);
    fire("pointermove", spot);
    fire("pointerup", spot);
  } else {
    row.closest(".palette-line").querySelector(".add-center").click();
  }
  const latest = () => all(".draft").find(n => !seen.has(n.dataset.node));
  await until(latest, "place " + operation);
  const id = latest().dataset.node;
  const card = () => query('[data-node="' + id + '"]');
  const enter = element => {
    element.focus();
    element.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  };
  const edit = async (field, value) => {
    if (field().value === value) return;
    field().value = value;
    enter(field());
    await until(() => field()?.defaultValue === value || field()?.defaultValue === value + ".0", "edit " + value);
  };
  if (named) await edit(() => card().querySelector(".result-field"), key);
  for (const [port, value] of Object.entries(inputs)) {
    const target = () => card().querySelector('[data-input="' + port + '"]');
    if (typeof value !== "string") {
      const field = () => [...card().querySelectorAll(".port")].find(row =>
        row.querySelector("span").textContent.toLowerCase().replaceAll(" ", "") === port)?.querySelector("input");
      if (!field()) throw Error(key + " has no editable " + port);
      await edit(field, [value].flat().join(" "));
      continue;
    }
    const [producer, channel = "out"] = value.split(".");
    const source = producer === "time" ? query(".node[data-uniform=time] .source")
      : query('[data-node="' + ids[producer] + '"] .source[data-handleid="' + channel + '"]');
    if (!source || !target()) throw Error("Missing socket " + value + " → " + key + "." + port);
    const label = target().getAttribute("aria-label").split(" · ")[0];
    enter(source);
    const button = all("#wire-menu[open] section button").find(b => b.textContent.startsWith("Connect · ")
      && b.textContent.endsWith(" · " + id + " · " + label));
    if (!button) throw Error("No compatible connection " + value + " → " + key + "." + port);
    button.click();
    await until(() => card().querySelector('[data-drop-input="' + id + ":" + port + '"] .unlink'), "wire " + port);
  }
  return id;
}

module.exports = async function astronaut(fixtures, { graphViews, openReference, captureEvidence }) {
  const reference = await vscode.workspace.openTextDocument(fixtures.shaderGraphReference);
  const doc = await vscode.workspace.openTextDocument(fixtures.shaderGraphWave);
  await openReference(reference, "wave.glsl");
  let [view] = await graphViews("0.01");
  const run = (fn, ...args) => view.evaluate("(" + fn + ")(..." + JSON.stringify(args) + ")");
  const click = selector => run(sel => document.querySelector(sel).click(), selector);
  const action = (scope, label) => run((scope, label) => [...document.querySelectorAll(scope + " button")]
    .find(b => b.textContent === label).click(), scope, label);
  try {
    await click("#clear-shader");
    await click("#clear-confirm [value=clear]");
    await waitFor(() => !doc.getText() && view.evaluate("!!document.querySelector('.starter:not([hidden])')"), "empty shader");
    await click(".starter .primary");
    await waitFor(() => view.evaluate("!!document.querySelector('[data-boundary=pixel]')"), "fragment starter");
    await run(() => {
      if (document.querySelector("#inspector").hidden) document.querySelector("#details").click();
      document.querySelector("#controls-tab").click();
    });
    await action("#controls-body", "+ Parameter");
    await run(() => {
      const family = document.querySelector("#parameter-dialog select");
      family.value = [...family.options].find(o => o.text === "Time").value;
      family.dispatchEvent(new Event("change"));
    });
    await action("#parameter-dialog", "Preview");
    await waitFor(() => view.evaluate("document.querySelector('#parameter-dialog').innerText.includes('Apply to GLSL')"), "time declaration preview");
    await action("#parameter-dialog", "Apply to GLSL");
    await waitFor(() => view.evaluate("!!document.querySelector('[data-uniform=time] .source')"), "time output");
    await click("#details");
    const start = doc.getText();
    const ids = {};
    for (const step of steps) {
      ids[step[0]] = await run(buildCard, step, ids);
      if (Object.keys(ids).length % 10 === 0) console.log("SHADER_BUILD", step[0], Object.keys(ids).length);
    }
    assert.equal(doc.getText(), start);
    await run(id => {
      document.querySelector('[data-node="' + id + '"] .source').click();
      [...document.querySelectorAll("#wire-menu[open] section button")]
        .find(b => b.textContent.startsWith("Connect · Fragment Output")).click();
    }, ids.final);
    await waitFor(() => doc.getText().includes("vec3 below =") && view.evaluate("!document.querySelector('.draft')"), "commit scene");
    const shader = doc.getText();
    const inspect = () => run(() => {
      const cards = [...document.querySelectorAll(".node")];
      return {
        names: cards.map(card => card.querySelector(".result-field")?.value).filter(Boolean).sort(),
        orphan: cards.filter(card => /^(p|reflected|sky|reflection|tuaWire[0-9]+)(\.[a-z]+)?$/.test(card.dataset.label))
          .map(card => card.dataset.label),
        ports: cards.filter(card => card.querySelector(".result-field")?.value === "p")
          .flatMap(card => [...card.querySelectorAll(".source.connectable")].map(port => port.dataset.handleid)),
        outputs: cards.filter(card => card.dataset.boundary === "pixel").length,
        edges: document.querySelectorAll(".react-flow__edge path.react-flow__edge-path").length,
      };
    });
    const before = await inspect();
    console.log("SHADER_SCENE", JSON.stringify(before));
    await run(() => {
      if (!document.querySelector("#inspector").hidden) document.querySelector("#details").click();
      if (!document.querySelector("#palette").hidden) document.querySelector("#close-palette").click();
    });
    // Give the graph a predictable width before fitting in the split.
    await vscode.window.showTextDocument(doc, { viewColumn: vscode.ViewColumn.One, preview: false });
    await vscode.commands.executeCommand("workbench.action.closeSidebar");
    await vscode.commands.executeCommand("workbench.action.closeAuxiliaryBar");
    await vscode.commands.executeCommand("vscode.setEditorLayout", {
      orientation: 0, groups: [{ size: 0.28 }, { size: 0.72 }],
    });
    await run(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true)))));
    await click("#fit");
    await waitFor(() => run(() => {
      const pane = document.querySelector(".react-flow").getBoundingClientRect();
      return [...document.querySelectorAll(".node")].every(card => {
        const box = card.getBoundingClientRect();
        return box.top >= pane.top && box.left >= pane.left && box.bottom <= pane.bottom && box.right <= pane.right;
      });
    }), "every calculation fits in the split");
    if (process.env.TUA_TEST_SHADER_SCREENSHOT) await captureEvidence(doc);
    assert.equal(before.outputs, 1);
    assert.deepEqual(before.orphan, []);
    assert.deepEqual(before.ports, ["out", "x", "y"]);
    assert.deepEqual(before.names, steps.filter(step => step[3]).map(step => step[0]).sort());
    assert(before.edges >= steps.length);
    assert.equal((shader.match(/vec4 tuaPresetWave\(/g) || []).length, 1);
    assert.equal((shader.match(/= tuaPresetWave\(/g) || []).length, 2);
    assert(await doc.save());
    const saved = await fs.readFile(doc.uri.fsPath, "utf8");
    assert.equal(saved, shader);
    const example = path.resolve(__dirname, "../../../../../examples/features/src/assets/astronaut.glsl");
    assert.equal(saved.replaceAll("\r\n", "\n"), (await fs.readFile(example, "utf8")).replaceAll("\r\n", "\n"));
    view.browser.dispose();
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    await openReference(reference, "wave.glsl");
    [view] = await graphViews("vec2(0.5, 0.39)");
    await waitFor(async () => (await inspect()).edges === before.edges, "all saved wires repainted");
    assert.deepEqual(await inspect(), before);
    const reopened = await vscode.workspace.openTextDocument(doc.uri);
    await run(() => {
      const field = [...document.querySelectorAll(".result-field")].find(input => input.value === "p");
      field.focus();
      field.value = "relativeUV";
      field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    });
    await waitFor(() => reopened.getText() === shader.replace(/\bp\b/g, "relativeUV"), "rename every read of p");
    assert.equal(await fs.readFile(doc.uri.fsPath, "utf8"), saved);
    await textHistory(reopened);
    await waitFor(() => reopened.getText() === shader, "undo one result rename");
    await waitFor(async () => (await inspect()).names.includes("p"), "restored p on the calculation");
    // An independently written shader has fewer parentheses and a different
    // declaration order. Its p, reflected, sky and reflection must route too.
    view.browser.dispose();
    await vscode.commands.executeCommand("workbench.action.closeAllEditors");
    const original = path.join(path.dirname(doc.uri.fsPath), "original.glsl");
    await fs.copyFile(path.join(path.dirname(example), "preset-layers.glsl"), original);
    const source = await vscode.workspace.openTextDocument(original);
    await vscode.window.showTextDocument(source);
    await vscode.commands.executeCommand("tua.openShaderGraph");
    [view] = await graphViews("vec2(0.5, 0.39)");
    const referenceGraph = await inspect();
    assert.deepEqual(referenceGraph.ports, before.ports);
    assert.deepEqual(referenceGraph.orphan, []);
    assert.deepEqual(referenceGraph.names, before.names);
    assert.equal(referenceGraph.outputs, 1);
    assert.equal(source.isDirty, false);
    if (process.env.TUA_TEST_ASTRONAUT_OUTPUT) await fs.writeFile(process.env.TUA_TEST_ASTRONAUT_OUTPUT, shader);
    console.log("SHADER_ASTRONAUT", steps.length, "palette cards produced", shader.length, "bytes");
  } catch (error) {
    console.log("SHADER_STATUS", await view.evaluate("document.querySelector('#status').textContent"), doc.getText().slice(-160));
    throw error;
  } finally {
    view.browser.dispose();
  }
};
